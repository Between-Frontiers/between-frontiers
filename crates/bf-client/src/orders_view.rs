//! The player's orders of forces, for the forces tab: the simulation's reading
//! (`bf_sim::war::orders_view`) turned into what the screen shows: the queue with what each order
//! delivered and how far it is, and the types the country can equip with what one element costs
//! to build and, once it serves, a year.
//!
//! Read with the forces, once a month and when the queue changes length.

use bf_sim::econ::Catalogue;
use bf_sim::game::{GameCommand, GameWorld};
use bf_sim::war::refit::{self, Block, Pace};
use bf_sim::war::{Domain, Military, PeaceRules};
use laplace_schelling::Fixed;

/// Weeks in a year.
const WEEKS: f64 = 52.0;

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

/// An order of the queue kept from one snapshot to the next, known by its number. The number is
/// its country's own, so what does not change in the order is compared too (another country, an
/// earlier save), and what was delivered never goes back.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    id: u32,
    unit: String,
    colonial: bool,
    ordered: f64,
    delivered: f64,
}

impl Line {
    pub fn of(r: &OrderRow) -> Self {
        Self {
            id: r.id,
            unit: r.unit.clone(),
            colonial: r.colonial,
            ordered: r.ordered,
            delivered: r.delivered,
        }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    /// The same order in `rows`; `None` once it left the queue.
    pub fn still(&self, rows: &[OrderRow]) -> Option<Self> {
        let now = Self::of(rows.iter().find(|r| r.id == self.id)?);
        let same = now.unit == self.unit
            && now.colonial == self.colonial
            && now.ordered == self.ordered
            && now.delivered >= self.delivered;
        same.then_some(now)
    }
}

/// How far an order is, in the way it really advances.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    /// Land: the men report a class at a time; `reported` of the elements ordered, 0–1.
    Raising { reported: f64 },
    /// Ships, aircraft and strategic forces: built whole. `built` is the equipment on the
    /// slipway over the equipment of the elements not yet delivered, by value, 0–1.
    Building { built: f64 },
}

/// One order of the queue, in the order it is paid.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderRow {
    /// Position in the queue: the number of its shortcut.
    pub index: u32,
    /// The order's number in its country, as `CancelOrder` takes it.
    pub id: u32,
    pub unit: String,
    pub domain: Domain,
    /// Generation laid down, 1 for that of 1925; `None` until the first week paid.
    pub generation: Option<u8>,
    pub colonial: bool,
    pub ordered: f64,
    pub delivered: f64,
    pub progress: Progress,
    /// Weeks to deliver, from the type's offer.
    pub weeks: Option<u32>,
    /// Weeks in a row it got nothing for want of room in the military budget.
    pub waiting_weeks: u32,
    /// Where the equipment is bought, when the country does not make it (switch `equip_abroad`):
    /// the tags of the makers it trades with.
    pub abroad: Vec<String>,
    /// No generation of the type can be equipped: no one the country trades with makes it, or
    /// (with the switch off) its technology is not diffused anywhere.
    pub no_maker: bool,
    /// (year, month) of delivery at the pace so far: today plus the weeks of what is left.
    /// Later when the order waits for room in the budget.
    pub expected: Option<(i32, u8)>,
}

/// (year, month) `weeks` weeks after `date`.
pub fn weeks_after(date: laplace_schelling::Date, weeks: u32) -> (i32, u8) {
    let d = laplace_schelling::Date::from_days(date.to_days() + 7 * i64::from(weeks));
    (d.year, d.month)
}

/// A type the player can order, with the price of one element.
#[derive(Clone, Debug, PartialEq)]
pub struct Orderable {
    pub unit: String,
    pub domain: Domain,
    /// Generation it would be laid down at, 1 for that of 1925.
    pub generation: u8,
    /// Men per element (crew and ground staff for ships and aircraft).
    pub men: u32,
    /// Weeks to deliver: the men reporting on land, the build otherwise.
    pub weeks: u32,
    /// On land, the training that follows the reporting.
    pub training_weeks: Option<u32>,
    /// Equipment of one element at this week's prices, real dollars.
    pub build_cost: f64,
    /// A year of one element once it serves: consumption and wear of its equipment.
    pub upkeep_year: f64,
    /// A year of pay of its men.
    pub pay_year: f64,
    /// No generation of it can be equipped: the screen shows it with the reason, not the order.
    pub no_maker: bool,
    /// No country makes any generation of it yet: it is no choice to offer.
    pub unknown: bool,
    /// A treaty cap by type on it (`Switches::arms_by_type`, AL1–AL3), in the treaty's unit.
    pub cap: Option<ArmsCap>,
    /// The tags it would be bought from, when the country does not make it (`equip_abroad`).
    pub abroad: Vec<String>,
    /// Every generation of the type, in order.
    pub ladder: Vec<Rung>,
    /// The generation as a method of production (switch `generation_choice`, [`add_changes`]).
    pub change: Option<Change>,
}

/// The change of generation of a type: what the government chose and what else it could.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// The generation it changes to, from 0; `None`: always the newest.
    pub generation: Option<u8>,
    /// That is in force. At sea and in the air it is not until the government chooses: nothing
    /// is ordered in place of what retires.
    pub ruled: bool,
    /// Asked for and not in force yet: the simulation reads it in its next week.
    pub asked: bool,
    pub pace: Pace,
    /// Elements in the change now.
    pub moving: f64,
    /// What stops it now.
    pub blocked: Option<Block>,
    /// Always the newest, the generations it may choose and the first it cannot equip yet.
    pub ways: Vec<Way>,
}

/// A choice of [`Change`].
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// From 0; `None`: always the newest.
    pub generation: Option<u8>,
    /// What it would bring at the normal and at the fast pace; `None` where the country cannot
    /// equip it.
    pub brings: Option<[Brings; 2]>,
}

/// What a choice brings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brings {
    /// The generation it means today, from 0.
    pub target: Option<u8>,
    /// Elements still to enter the change.
    pub left: f64,
    /// Elements that enter it each week on land, or are ordered each January elsewhere.
    pub class: f64,
    /// Elements in it at once at the most, on land.
    pub together: f64,
    /// Equipment still to pay, real dollars at this week's prices.
    pub cost: f64,
    /// Nothing is left to change, and nothing is changing.
    pub done: bool,
    /// The year and month the last one is ready; `None` while it cannot end.
    pub ready: Option<(i32, u8)>,
}

impl Change {
    /// What the choice `generation` brings at `pace` (the normal one while it is on hold).
    pub fn brings(&self, generation: Option<u8>, pace: Pace) -> Option<&Brings> {
        let way = self.ways.iter().find(|w| w.generation == generation)?;
        way.brings
            .as_ref()
            .map(|b| &b[usize::from(pace == Pace::Fast)])
    }
}

/// Fills [`Orderable::change`] with the simulation's own account (`war::refit::plan`).
pub fn add_changes(v: &mut OrdersView, world: &GameWorld, ci: usize, s: refit::Setup<'_>) {
    let Some(c) = world
        .war
        .countries
        .get(ci)
        .filter(|_| s.peace.refit.is_some())
    else {
        return;
    };
    for o in &mut v.orderable {
        let Some(ty) = s.mil.unit(&o.unit) else {
            continue;
        };
        // One generation on land: there is nothing to change to.
        if o.domain == Domain::Land && o.ladder.len() < 2 {
            continue;
        }
        let of = |generation: Option<u8>, pace: Pace| {
            refit::plan(s, world, ci, ty, Some((generation, pace)))
        };
        let brings = |generation: Option<u8>| -> Option<[Brings; 2]> {
            let one = |pace| {
                let p = of(generation, pace).ok()?;
                let done = p.weeks == Some(0) && !p.left.is_positive();
                Some(Brings {
                    target: p.target,
                    left: f(p.left),
                    class: f(p.class),
                    together: f(p.together),
                    cost: f(p.cost),
                    done,
                    ready: p.weeks.filter(|_| !done).map(|w| weeks_after(s.date, w)),
                })
            };
            Some([one(Pace::Normal)?, one(Pace::Fast)?])
        };
        // Off, or a type that does not change generation.
        let Ok(newest) = of(None, Pace::Normal) else {
            continue;
        };
        let mut ways = vec![Way {
            generation: None,
            brings: brings(None),
        }];
        for rung in &newest.rungs {
            let generation = Some(rung.generation);
            match rung.may {
                Ok(()) => ways.push(Way {
                    generation,
                    brings: brings(generation),
                }),
                Err(refit::Refusal::CannotEquip) => {
                    ways.push(Way {
                        generation,
                        brings: None,
                    });
                    break;
                }
                // Gone by: nobody goes back to it.
                Err(_) => {}
            }
        }
        // It can equip none: the sheet says already what is lacking.
        if !(ways.iter()).any(|w| w.generation.is_some() && w.brings.is_some()) {
            continue;
        }
        let known = c.choice(&o.unit);
        let (generation, pace) = known.map_or((None, Pace::Normal), |k| {
            k.ask.unwrap_or((k.generation, k.pace))
        });
        let blocked = match refit::plan(s, world, ci, ty, None) {
            Ok(p) => p.blocked,
            Err(_) => Some(Block::CannotEquip),
        };
        o.change = Some(Change {
            generation,
            ruled: o.domain == Domain::Land || known.is_some_and(|k| k.chosen || k.ask.is_some()),
            asked: known.is_some_and(|k| k.ask.is_some()),
            pace,
            moving: newest.rungs.iter().map(|r| f(r.refit)).sum(),
            blocked,
            ways,
        });
    }
}

/// A generation of a type, with what one element of it costs at this week's prices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rung {
    /// The technologies that keep the country from it: neither industrial at home nor diffused
    /// anywhere. Empty when nothing is lacking.
    pub lacks: Vec<u16>,
    /// The keys of [`Self::lacks`], once the tree is read ([`name_techs`]).
    pub lacks_keys: Vec<String>,
    pub build_cost: f64,
    /// Consumption, wear and pay, a year.
    pub yearly_cost: f64,
    /// On land, the training that follows the reporting.
    pub training_weeks: Option<u32>,
    /// Elements of it in service.
    pub serving: f64,
}

/// Writes the keys of the technologies that are lacking.
pub fn name_techs(v: &mut OrdersView, tree: &bf_sim::research::TechTree) {
    for rung in v.orderable.iter_mut().flat_map(|o| &mut o.ladder) {
        rung.lacks_keys = (rung.lacks.iter())
            .filter_map(|t| tree.techs.get(usize::from(*t)))
            .map(|t| t.key.clone())
            .collect();
    }
}

/// The technologies `country` lacks for a generation that needs `requires`, by the rule of
/// `bf_sim::war::system::can_equip`.
fn lacking(world: &GameWorld, country: usize, requires: &[u16]) -> Vec<u16> {
    use bf_sim::research::Stage;
    let r = &world.research;
    let has = |t: usize| {
        let home = r.stage.get(country).and_then(|s| s.get(t));
        let diffused = r.firsts.get(t).map(|f| f[Stage::Diffused as usize] > 0);
        home.is_some_and(|s| *s >= Stage::Industrial) || diffused.unwrap_or(false)
    };
    let mut out = requires.to_vec();
    out.retain(|t| !has(usize::from(*t)));
    out
}

/// A treaty cap by type on a type the player may order, in the treaty's unit (tanks, aircraft,
/// submarines, guns): the cap, what the country holds and has on order, how many units an
/// element is, and whether the player confirmed passing it (`GameCommand::AllowArmsBreach`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmsCap {
    /// The agreement whose cap it is, the lowest of those in force.
    pub agreement: Option<u32>,
    pub category: bf_sim::treaty::ArmsCategory,
    pub cap: i64,
    pub held: i64,
    pub ordered: i64,
    pub per_element: i64,
    pub allowed: bool,
    /// AL5 (`Switches::arms_secret`): passing the cap in secret is offered.
    pub secret_offered: bool,
    /// The player passes it in secret (`ConcealArmsBreach`), with the secret's reading.
    pub secret: Option<Secret>,
}

/// A cap passed in secret (AL5, AL8, AL9): the evidence it left, the months hidden, the chance
/// of being found this month, the control commission at work, and who suspects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Secret {
    /// Evidence, 0–1.
    pub evidence: f64,
    pub months: u16,
    /// The chance of being found in a month at this evidence, 0–1.
    pub chance: f64,
    /// A control commission works under the agreement (the chance is many times higher).
    pub inspected: bool,
    /// AL11 (`Switches::commission_territory`): a commission works, but the breach is kept
    /// abroad, out of its sight (the chance is the intelligence's alone).
    pub blind: bool,
    /// How many of the agreement's other parties suspect (AL9).
    pub suspected_by: usize,
    /// The evidence a month at home at today's breach, 0–1 (elements above the cap times the
    /// evidence of one), and abroad under a military cooperation clause (AL10).
    pub home_month: f64,
    pub abroad_month: f64,
}

/// AL10 (`Switches::arms_abroad`): where the country keeps its secret breaches, and the partners
/// that give it a military cooperation clause in force.
#[derive(Clone, Debug, PartialEq)]
pub struct Abroad {
    /// The host now; `None`: at home.
    pub host: Option<String>,
    /// The host still gives the clause: without it, the breach grows as at home.
    pub host_cooperates: bool,
    /// Partners giving the clause, by tag; `true`: party to an agreement that caps the country,
    /// so the breach on its territory grows as at home.
    pub hosts: Vec<(String, bool)>,
    /// The evidence abroad, per mille of the evidence at home.
    pub per_mille: u32,
    /// AL11 (`Switches::commission_territory`): the control commission does not see abroad.
    pub commission_blind: bool,
}

impl ArmsCap {
    /// Whole elements of an order of `count` the cut leaves (AL3): all, when allowed.
    pub fn kept(&self, count: u32) -> u32 {
        if self.allowed {
            return count;
        }
        let room = (self.cap - self.held - self.ordered).max(0) / self.per_element.max(1);
        (room.min(i64::from(count))).max(0) as u32
    }
}

/// The secret of country `c` in category `cat` (AL5, AL8, AL9), if it passes the cap in secret.
fn secret_of(
    world: &GameWorld,
    rules: &bf_sim::war::arms::ArmsRules,
    military: &Military,
    c: u16,
    tag: &str,
    cat: bf_sim::treaty::ArmsCategory,
    date: &str,
) -> Option<Secret> {
    let s = rules.secret.as_ref()?;
    if !world.arms.is_secret(c, cat) {
        return None;
    }
    let (evidence, months) = world.arms.evidence_of(c, cat);
    // The month's evidence at the breach as it stands (`war::arms::secret_month`).
    let home = world.war.countries.get(usize::from(c)).map_or(0.0, |wc| {
        world
            .treaties
            .agreements
            .iter()
            .flat_map(|a| a.kept.iter())
            .filter_map(|k| match &k.kind {
                bf_sim::treaty::ClauseKind::ArmsLimit { caps } => {
                    caps.iter().find(|x| x.party == tag && x.category == cat)
                }
                _ => None,
            })
            .map(|x| i64::from(x.max))
            .min()
            .map_or(0.0, |max| {
                let have = bf_sim::war::arms::held(rules, military, wc, cat);
                if have <= max {
                    0.0
                } else {
                    (((have - max) / rules.units(cat)).max(1) as f64
                        * f64::from(s.evidence_per_element))
                    .min(1000.0)
                        / 1000.0
                }
            })
    });
    let abroad = s
        .abroad
        .as_ref()
        .map_or(1.0, |a| f64::from(a.evidence_per_mille) / 1000.0);
    // AL11: kept on a cooperating partner's territory, out of the agreement's sight, the
    // commission does not see it (`war::arms::secret_month`).
    let unseen_by = |a: &bf_sim::treaty::Agreement| {
        s.abroad.as_ref().is_some_and(|ab| ab.commission_blind)
            && world.arms_abroad.host_of(c).is_some_and(|h| {
                let host = world
                    .countries
                    .iter()
                    .nth(usize::from(h))
                    .map(|(_, x)| &x.tag);
                bf_sim::war::arms::cooperates(world, h, c)
                    && host.is_some_and(|t| !a.side_a.contains(t) && !a.side_b.contains(t))
            })
    };
    // A control commission at work under an agreement that caps the country: (it sees the
    // breach, it does not).
    let (inspected, blind) = world
        .treaties
        .agreements
        .iter()
        .filter(|a| {
            let caps_me = a.kept.iter().any(|k| match &k.kind {
                bf_sim::treaty::ClauseKind::ArmsLimit { caps } => {
                    caps.iter().any(|x| x.party == tag && x.category == cat)
                }
                _ => false,
            });
            caps_me
                && s.inspections
                    .iter()
                    .any(|(k, until)| *k == a.key && date <= until.as_str())
        })
        .fold((false, false), |(i, b), a| {
            if unseen_by(a) { (i, true) } else { (true, b) }
        });
    let factor = if inspected {
        f64::from(s.inspection_factor.max(1))
    } else {
        1.0
    };
    let e = evidence.to_f64_lossy().clamp(0.0, 1000.0);
    Some(Secret {
        evidence: e / 1000.0,
        months,
        chance: (e * f64::from(s.found_per_mille) * factor / 1_000_000.0).clamp(0.0, 1.0),
        inspected,
        blind: blind && !inspected,
        suspected_by: world
            .arms
            .suspected
            .iter()
            .filter(|(_, whom)| *whom == c)
            .count(),
        home_month: home,
        abroad_month: home * abroad,
    })
}

/// AL10: where country `c` keeps its secret breaches and who could host them; `None` with the
/// switch off.
pub fn abroad_of(
    world: &GameWorld,
    rules: &bf_sim::war::arms::ArmsRules,
    c: u16,
    tag: &str,
) -> Option<Abroad> {
    let a = rules.secret.as_ref()?.abroad.as_ref()?;
    // The parties of the agreements that cap the country by type.
    let capped_by: Vec<&str> = world
        .treaties
        .agreements
        .iter()
        .filter(|ag| {
            ag.kept.iter().any(|k| match &k.kind {
                bf_sim::treaty::ClauseKind::ArmsLimit { caps } => {
                    caps.iter().any(|x| x.party == tag && x.category.by_type())
                }
                _ => false,
            })
        })
        .flat_map(|ag| ag.side_a.iter().chain(ag.side_b.iter()))
        .map(String::as_str)
        .collect();
    let mut hosts: Vec<(String, bool)> = world
        .countries
        .iter()
        .enumerate()
        .filter(|(h, _)| bf_sim::war::arms::cooperates(world, *h as u16, c))
        .map(|(_, (_, s))| (s.tag.clone(), capped_by.contains(&s.tag.as_str())))
        .collect();
    hosts.sort();
    let host = world.arms_abroad.host_of(c);
    Some(Abroad {
        host: host.and_then(|h| {
            world
                .countries
                .iter()
                .nth(usize::from(h))
                .map(|(_, s)| s.tag.clone())
        }),
        host_cooperates: host.is_some_and(|h| bf_sim::war::arms::cooperates(world, h, c)),
        hosts,
        per_mille: a.evidence_per_mille,
        commission_blind: a.commission_blind,
    })
}

/// The agreement in force that holds `tag` to `max` in category `cat`.
fn capping(
    world: &GameWorld,
    tag: &str,
    cat: bf_sim::treaty::ArmsCategory,
    max: u32,
) -> Option<u32> {
    use bf_sim::treaty::ClauseKind;
    let caps = |k: &bf_sim::treaty::Clause| match &k.kind {
        ClauseKind::ArmsLimit { caps } => caps
            .iter()
            .any(|x| x.party == tag && x.category == cat && x.max == max),
        _ => false,
    };
    let mut agreements = world.treaties.agreements.iter();
    agreements.find(|a| a.kept.iter().any(caps)).map(|a| a.id)
}

/// The caps by type (AL1–AL3) on the country, and on the types the player may order; `arms` only with
/// `Switches::arms_by_type`.
pub fn add_caps(
    v: &mut OrdersView,
    world: &GameWorld,
    ci: usize,
    military: &Military,
    arms: Option<&bf_sim::war::arms::ArmsRules>,
    date: &str,
) {
    let (Some(rules), Some((_, country)), Some(c)) = (
        arms,
        world.countries.iter().nth(ci),
        world.war.countries.get(ci),
    ) else {
        return;
    };
    let cap_of = |cat: bf_sim::treaty::ArmsCategory, max: u32| {
        let per = rules.units(cat);
        let ordered: i64 = c
            .queue
            .iter()
            .filter(|q| {
                military.unit(&q.unit).is_some_and(|u| {
                    bf_sim::war::arms::order_category(
                        military,
                        world,
                        ci,
                        &world.war.countries[ci].choices,
                        u,
                        q.generation,
                    ) == Some(cat)
                })
            })
            .map(|q| {
                (q.ordered - q.delivered)
                    .max(laplace_schelling::Fixed::ZERO)
                    .to_int_floor()
            })
            .sum::<i64>()
            * per;
        ArmsCap {
            agreement: capping(world, &country.tag, cat, max),
            category: cat,
            cap: i64::from(max),
            held: bf_sim::war::arms::held(rules, military, c, cat),
            ordered,
            per_element: per,
            allowed: world.arms.allows(ci as u16, cat),
            secret_offered: rules.secret.is_some(),
            secret: secret_of(world, rules, military, ci as u16, &country.tag, cat, date),
        }
    };
    v.caps = bf_sim::war::ai_orders::caps(world, &country.tag)
        .iter()
        .filter(|(cat, _)| cat.by_type())
        .map(|&(cat, max)| cap_of(cat, max))
        .collect();
    for o in &mut v.orderable {
        let Some(ty) = military.unit(&o.unit) else {
            continue;
        };
        let cat =
            bf_sim::war::ai_orders::category_at(military, ty, Some(o.generation.saturating_sub(1)));
        o.cap = v.caps.iter().find(|x| Some(x.category) == cat).copied();
    }
    v.abroad = abroad_of(world, rules, ci as u16, &country.tag);
}

impl Orderable {
    pub fn yearly_cost(&self) -> f64 {
        self.upkeep_year + self.pay_year
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OrdersView {
    pub rows: Vec<OrderRow>,
    /// Orders in the simulation's queue, those of a type the catalogue lacks with them.
    pub queue: usize,
    pub orderable: Vec<Orderable>,
    /// The country holds colonies: colonial forces can be ordered.
    pub colonies: bool,
    /// The military budget, a year at this week's pace, real dollars.
    pub military_year: f64,
    /// What is left this week once the forces' needs are paid: what orders, modernization and
    /// the depot share.
    pub spare_week: f64,
    /// At war on land: the needs are the ammunition of combat (the waiting line says so).
    pub at_war: bool,
    /// The treaty caps by type on the country (AL1), whether or not it can order the type: the
    /// Agendas decide on them.
    pub caps: Vec<ArmsCap>,
    /// AL10: where the secret breaches are kept, with the switch on.
    pub abroad: Option<Abroad>,
    /// IU2: the orders by the threat, with FN17 (`threat_orders`) on.
    pub threat: Option<ThreatOrders>,
}

/// IU2: the player's government orders ships and aircraft each January by the threat ratio
/// (`GameCommand::SetThreatOrders`), as the AI does with FN17.
#[derive(Clone, Debug, PartialEq)]
pub struct ThreatOrders {
    /// The player asked for it (`WarLevers::threat_orders`).
    pub on: bool,
    /// The share of a year's room this January, and its parts (`threat_share`).
    pub share: ThreatShare,
    /// The share at a full ratio and the IA5 peace ceiling, per mille.
    pub full: u32,
    pub cap: u32,
    /// Mobilized, no one orders by the threat.
    pub mobilized: bool,
}

/// FN17: the share of a year's room (`spare_week`, the room over the needs, a week) ordered in
/// January, as `war::system` reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThreatShare {
    /// The room over the needs, a year, over GDP (0–1).
    pub room: f64,
    /// The threat ratio and the share ordered, per mille.
    pub ratio: u32,
    pub share: u32,
}

/// The share `rule` orders from a week's room over the needs, with FN17 on (`by_threat`).
pub fn threat_share(
    rule: &bf_sim::war::ai_orders::AiOrderRule,
    spare_week: Fixed,
    gdp_year: Fixed,
) -> Option<ThreatShare> {
    let cap = rule.by_threat?;
    if !gdp_year.is_positive() {
        return None;
    }
    let year = spare_week.max(Fixed::ZERO) * 52;
    let ceiling = gdp_year.mul_ratio(i64::from(cap.max(1)), 1000);
    let ratio = if !year.is_positive() || !ceiling.is_positive() {
        0
    } else if year >= ceiling {
        1000
    } else {
        (year / ceiling * 1000).to_int_floor().clamp(0, 1000) as u32
    };
    Some(ThreatShare {
        room: (year / gdp_year).to_f64_lossy(),
        ratio,
        share: if spare_week.is_positive() {
            rule.share_of(year, gdp_year)
        } else {
            0
        },
    })
}

/// Some country has at the industrial stage every technology a generation of the type needs.
fn made_somewhere(world: &GameWorld, military: &Military, ty: u16) -> bool {
    use bf_sim::research::Stage;
    let made = |stages: &Vec<Stage>, requires: &[u16]| {
        let industrial = |t: &u16| {
            let stage = stages.get(usize::from(*t));
            stage.is_some_and(|s| *s >= Stage::Industrial)
        };
        requires.iter().all(industrial)
    };
    let generations = &military.types[usize::from(ty)].generations;
    let mut countries = world.research.stage.iter();
    countries.any(|c| generations.iter().any(|g| made(c, &g.requires)))
}

/// The player's orders, or `None` without forces.
pub fn read(
    world: &GameWorld,
    date: laplace_schelling::Date,
    ci: usize,
    cat: &Catalogue,
    military: &Military,
    peace: &PeaceRules,
    wage_floor: bool,
) -> Option<OrdersView> {
    let v = bf_sim::war::orders_view(world, cat, military, peace, ci, wage_floor)?;
    let tag_of = |c: &u16| {
        let country = world.countries.iter().nth(usize::from(*c));
        country.map(|(_, c)| c.tag.clone())
    };
    let prices = &world.econ.markets.get(ci)?.price;
    let price = |list: &[(u16, Fixed)]| -> Fixed {
        (list.iter()).map(|(g, q)| *q * prices[*g as usize]).sum()
    };
    let formations = &world.war.countries.get(ci)?.formations;
    let key = |ty: u16| &military.types[ty as usize];
    let offer_weeks = |ty: u16| v.offers.iter().find(|o| o.unit == ty).map(|o| o.weeks);
    let rows = v
        .queue
        .iter()
        .enumerate()
        .filter_map(|(at, o)| {
            let ty = o.unit?;
            let t = key(ty);
            let progress = if t.domain == Domain::Land {
                Progress::Raising {
                    reported: if o.ordered.is_positive() {
                        f(o.delivered) / f(o.ordered)
                    } else {
                        0.0
                    },
                }
            } else {
                Progress::Building { built: f(o.built) }
            };
            Some(OrderRow {
                index: at as u32,
                id: o.id,
                unit: t.key.clone(),
                domain: t.domain,
                generation: o.generation.map(|g| g + 1),
                colonial: o.colonial,
                ordered: f(o.ordered),
                delivered: f(o.delivered),
                weeks: offer_weeks(ty),
                waiting_weeks: o.stalled,
                no_maker: o.generation.is_none()
                    && bf_sim::war::system::newest_generation(military, world, ci, ty).is_none(),
                abroad: o
                    .abroad
                    .iter()
                    .filter_map(|&c| world.countries.iter().nth(usize::from(c)))
                    .map(|(_, c)| c.tag.clone())
                    .collect(),
                // No room left this week: no date can be promised until the ceiling has some.
                expected: offer_weeks(ty).filter(|_| v.spare.is_positive()).map(|w| {
                    let done = match &progress {
                        Progress::Raising { reported } => *reported,
                        Progress::Building { built } => *built,
                    };
                    weeks_after(date, (f64::from(w) * (1.0 - done)).ceil().max(0.0) as u32)
                }),
                progress,
            })
        })
        .collect();
    let mut orderable: Vec<Orderable> = v
        .offers
        .iter()
        .map(|o| {
            let no_maker = o.generation.is_none();
            let g = o.generation.unwrap_or(0);
            let t = key(o.unit);
            // The soldier's pay, from the offer: the only place that reads the wage.
            let pay_man = if o.men > 0 {
                f(o.pay_year) / f64::from(o.men)
            } else {
                0.0
            };
            let ladder = (t.generations.iter().enumerate())
                .map(|(n, spec)| {
                    let build = price(&spec.equipment);
                    let consumed = price(&spec.upkeep) * peace.upkeep_scale;
                    let upkeep = (consumed + build * military.rules.maintenance) * 52;
                    let serving: Fixed = (formations.iter())
                        .filter(|x| x.unit == o.unit && usize::from(x.generation) == n)
                        .map(|x| x.elements)
                        .sum();
                    Rung {
                        lacks: lacking(world, ci, &spec.requires),
                        lacks_keys: Vec::new(),
                        build_cost: f(build),
                        yearly_cost: f(upkeep) + pay_man * f64::from(spec.men),
                        training_weeks: (t.domain == Domain::Land).then_some(spec.training_weeks),
                        serving: f(serving),
                    }
                })
                .collect();
            let abroad = match o.generation {
                Some(g) if military.equip_abroad => {
                    bf_sim::war::system::makers_abroad(military, world, ci, o.unit, g.into())
                }
                _ => Vec::new(),
            };
            Orderable {
                abroad: abroad.iter().filter_map(tag_of).collect(),
                ladder,
                unit: t.key.clone(),
                domain: t.domain,
                generation: g + 1,
                men: o.men,
                weeks: o.weeks,
                training_weeks: (t.domain == Domain::Land)
                    .then(|| military.spec(o.unit, g as usize).training_weeks),
                build_cost: f(o.equipment),
                upkeep_year: f(o.upkeep_year),
                pay_year: f(o.pay_year),
                no_maker,
                unknown: no_maker && !made_somewhere(world, military, o.unit),
                cap: None,
                change: None,
            }
        })
        .collect();
    orderable.sort_by_key(|o| o.domain);
    let colonies = world
        .econ
        .regions
        .iter()
        .any(|r| r.market as usize == ci && r.colony);
    Some(OrdersView {
        rows,
        queue: v.queue.len(),
        orderable,
        colonies,
        military_year: f(v.room) * WEEKS,
        spare_week: f(v.spare),
        at_war: v.combat,
        caps: Vec::new(),
        abroad: None,
        threat: peace.ai_orders.as_ref().and_then(|rule| {
            let m = world.econ.markets.get(ci)?;
            Some(ThreatOrders {
                on: world.war_levers.orders_by_threat(ci as u16),
                share: threat_share(rule, v.spare, m.gdp_last_year)?,
                full: rule.threat_share,
                cap: rule.by_threat?,
                mobilized: world.war.countries.get(ci).is_some_and(|c| c.mobilized),
            })
        }),
    })
}

/// Equal orders that follow one another in the queue, read as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// The orders together: its `index` is that of the first.
    pub row: OrderRow,
    /// The number of each, first to last in the queue.
    pub ids: Vec<u32>,
}

impl OrderRow {
    /// Nothing was paid, built or called up for it yet: taking it back leaves no trace.
    pub fn untouched(&self) -> bool {
        let begun = match self.progress {
            Progress::Raising { reported } => reported,
            Progress::Building { built } => built,
        };
        self.generation.is_none()
            && self.waiting_weeks == 0
            && self.delivered <= 0.0
            && begun <= 0.0
    }

    /// Whether `next` says the same but for how many: the same type, from the same place, as
    /// long stopped and for the same month.
    fn same(&self, next: &Self) -> bool {
        self.unit == next.unit
            && self.generation == next.generation
            && self.colonial == next.colonial
            && self.abroad == next.abroad
            && self.no_maker == next.no_maker
            && self.waiting_weeks == next.waiting_weeks
            && self.weeks == next.weeks
            && self.expected == next.expected
    }

    fn join(&mut self, next: &Self) {
        let left = [&*self, next].map(|r| (r.ordered - r.delivered).max(0.0));
        self.ordered += next.ordered;
        self.delivered += next.delivered;
        self.progress = match (&self.progress, &next.progress) {
            (Progress::Building { built: a }, Progress::Building { built: b }) => {
                let all = left[0] + left[1];
                let built = if all > 0.0 {
                    (a * left[0] + b * left[1]) / all
                } else {
                    0.0
                };
                Progress::Building { built }
            }
            _ => Progress::Raising {
                reported: if self.ordered > 0.0 {
                    self.delivered / self.ordered
                } else {
                    0.0
                },
            },
        };
    }
}

/// Orders to cancel, by their numbers and what the screen showed of them: the week may turn between
/// the click and the command, and one already delivered is left alone.
#[derive(Clone, Debug, PartialEq)]
pub struct Cancel {
    tag: String,
    orders: Vec<Line>,
}

impl Cancel {
    /// The orders of `rows`, the queue on show, with the numbers `ids`.
    pub fn of(tag: &str, rows: &[OrderRow], ids: &[u32]) -> Self {
        Self {
            tag: tag.to_owned(),
            orders: (rows.iter().filter(|r| ids.contains(&r.id)))
                .map(Line::of)
                .collect(),
        }
    }

    /// The commands that cancel those still in `queue`.
    pub fn commands(&self, queue: &[bf_sim::war::ForceOrder]) -> Vec<GameCommand> {
        let there = |l: &&Line| {
            queue.iter().any(|o| {
                o.id == l.id
                    && o.unit == l.unit
                    && o.colonial == l.colonial
                    && f(o.ordered) == l.ordered
            })
        };
        let cancel = |l: &Line| GameCommand::CancelOrder {
            tag: self.tag.clone(),
            order: l.id,
        };
        self.orders.iter().filter(there).map(cancel).collect()
    }
}

/// The queue with equal orders in a row added up.
pub fn batches(rows: &[OrderRow]) -> Vec<Batch> {
    let mut out: Vec<Batch> = Vec::new();
    for r in rows {
        match out.last_mut().filter(|b| b.row.same(r)) {
            Some(b) => {
                b.row.join(r);
                b.ids.push(r.id);
            }
            None => out.push(Batch {
                row: r.clone(),
                ids: vec![r.id],
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_follows_its_order_and_never_another_one() {
        let row = |id, unit: &str, ordered, delivered| OrderRow {
            index: id,
            id,
            unit: unit.into(),
            domain: Domain::Sea,
            generation: None,
            colonial: false,
            ordered,
            delivered,
            progress: Progress::Building { built: 0.0 },
            weeks: None,
            waiting_weeks: 0,
            abroad: Vec::new(),
            no_maker: false,
            expected: None,
        };
        let line = Line::of(&row(1, "cruiser", 6.0, 0.0));
        let moved = line.still(&[row(0, "carrier", 1.0, 0.0), row(1, "cruiser", 6.0, 2.0)]);
        let moved = moved.expect("a delivery keeps it");
        // The first order ended and all moved up a place: the line follows its own.
        let up = OrderRow {
            index: 0,
            ..row(1, "cruiser", 6.0, 2.0)
        };
        let next = OrderRow {
            index: 1,
            ..row(2, "cruiser", 6.0, 2.0)
        };
        assert_eq!(moved.still(&[up, next.clone()]), Some(moved.clone()));
        // It ended, and the next one took its place.
        assert_eq!(moved.still(&[next]), None);
        let others = [
            row(1, "submarine", 6.0, 2.0),
            row(1, "cruiser", 3.0, 2.0),
            row(1, "cruiser", 6.0, 0.0),
            OrderRow {
                colonial: true,
                ..row(1, "cruiser", 6.0, 2.0)
            },
        ];
        for r in others {
            assert_eq!(moved.still(std::slice::from_ref(&r)), None, "{r:?}");
        }
    }

    #[test]
    fn an_order_past_a_cap_keeps_what_fits() {
        let cap = ArmsCap {
            agreement: None,
            category: bf_sim::treaty::ArmsCategory::Armor,
            cap: 100,
            held: 0,
            ordered: 50,
            per_element: 50,
            allowed: false,
            secret_offered: false,
            secret: None,
        };
        assert_eq!(cap.kept(3), 1, "50 tanks of room: one element of 50");
        assert_eq!(ArmsCap { cap: 0, ..cap }.kept(3), 0, "a ban keeps nothing");
        assert_eq!(
            ArmsCap {
                allowed: true,
                ..cap
            }
            .kept(3),
            3,
            "confirmed: all"
        );
    }

    fn cruisers(id: u32, ordered: f64, built: f64) -> OrderRow {
        OrderRow {
            index: id,
            id,
            unit: "cruiser".into(),
            domain: Domain::Sea,
            generation: None,
            colonial: false,
            ordered,
            delivered: 0.0,
            progress: Progress::Building { built },
            weeks: Some(104),
            waiting_weeks: 0,
            abroad: Vec::new(),
            no_maker: false,
            expected: Some((1927, 1)),
        }
    }

    #[test]
    fn a_cancel_takes_the_orders_on_show_and_no_other() {
        let order = |id: u32, unit: &str, ordered: i64| bf_sim::war::ForceOrder {
            id,
            unit: unit.into(),
            generation: None,
            colonial: false,
            ordered: Fixed::from_int(ordered),
            delivered: Fixed::ZERO,
            built: Vec::new(),
            buying: Vec::new(),
            stalled: 0,
            replaces: false,
        };
        let mut second = cruisers(5, 2.0, 0.0);
        second.unit = "destroyer".into();
        let rows = [cruisers(4, 1.0, 0.0), second, cruisers(6, 1.0, 0.0)];
        let queue = [
            order(4, "cruiser", 1),
            order(5, "destroyer", 2),
            order(6, "cruiser", 1),
        ];
        let sent = |c: &Cancel, queue: &[bf_sim::war::ForceOrder]| -> Vec<u32> {
            (c.commands(queue).iter())
                .map(|c| match c {
                    GameCommand::CancelOrder { order, .. } => *order,
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        let both = Cancel::of("BRA", &rows, &[4, 5]);
        assert_eq!(sent(&both, &queue), [4, 5]);
        // The first was delivered as the week turned: the destroyers moved up, and leave alone.
        assert_eq!(sent(&both, &queue[1..]), [5]);
        // Laid down since: it is the same order.
        let mut laid = queue.clone();
        laid[1].generation = Some(0);
        assert_eq!(sent(&both, &laid), [4, 5]);
        // Another country's queue with the same numbers.
        for change in [
            |o: &mut bf_sim::war::ForceOrder| o.unit = "submarine".into(),
            |o: &mut bf_sim::war::ForceOrder| o.colonial = true,
            |o: &mut bf_sim::war::ForceOrder| o.ordered = Fixed::from_int(3),
        ] {
            let mut now = queue.clone();
            change(&mut now[1]);
            assert_eq!(sent(&both, &now), [4], "{:?}", now[1]);
        }
    }

    #[test]
    fn equal_orders_in_a_row_are_read_as_one() {
        let mut other = cruisers(2, 1.0, 0.0);
        other.expected = Some((1927, 3));
        let rows = [
            cruisers(0, 1.0, 0.4),
            cruisers(1, 3.0, 0.0),
            other,
            cruisers(3, 5.0, 0.0),
        ];
        let b = batches(&rows);
        let ids: Vec<_> = b.iter().map(|b| b.ids.clone()).collect();
        assert_eq!(ids, [vec![0, 1], vec![2], vec![3]]);
        assert_eq!(b[0].row.ordered, 4.0);
        // Four tenths of one of four ships.
        let Progress::Building { built } = b[0].row.progress else {
            panic!("ships are built")
        };
        assert!((built - 0.1).abs() < 1e-9, "{built}");
    }

    #[test]
    fn an_order_is_untouched_until_its_first_week() {
        assert!(cruisers(0, 1.0, 0.0).untouched());
        assert!(!cruisers(0, 1.0, 0.1).untouched());
        let mut laid = cruisers(0, 1.0, 0.0);
        laid.generation = Some(1);
        assert!(!laid.untouched());
        let mut stopped = cruisers(0, 1.0, 0.0);
        stopped.waiting_weeks = 1;
        assert!(!stopped.untouched());
    }

    fn hungary() -> (bf_sim::data::GameData, bf_sim::game::GameWorld, usize) {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let d = bf_sim::data::GameData::load(&root).expect("game data");
        let w = d.new_world();
        let ci = w
            .countries
            .iter()
            .position(|(_, c)| c.tag == "HUN")
            .unwrap();
        (d, w, ci)
    }

    /// A type no one can make is still offered, with `no_maker`, so the screen says why instead of
    /// a click that does nothing (Hungary's infantry of 1925, with `equip_abroad` off).
    #[test]
    fn a_type_without_a_maker_is_offered_with_its_reason() {
        let (d, w, ci) = hungary();
        let war = d.rules().war.expect("forces on");
        let peace = d.war.as_ref().unwrap().peace.clone().unwrap();
        let v = read(
            &w,
            laplace_schelling::Date::new(1925, 1, 1),
            ci,
            &d.catalogue,
            &war.0,
            &peace,
            false,
        )
        .unwrap();
        let infantry = v.orderable.iter().find(|o| o.unit == "infantry").unwrap();
        assert!(infantry.no_maker, "{infantry:?}");
        assert!(!infantry.unknown, "others make it: {infantry:?}");
        let missile = v.orderable.iter().find(|o| o.unit == "ballistic_missile");
        assert!(missile.unwrap().unknown, "nobody makes a missile in 1925");
        assert!(!v.at_war, "in peace the waiting line has no war in it");
    }

    /// The rung an order is laid down at costs what the offer says, and the next says what lacks.
    #[test]
    fn the_ladder_agrees_with_the_offer() {
        let (d, w, ci) = hungary();
        let war = d.rules().war.expect("forces on");
        let peace = d.war.as_ref().unwrap().peace.clone().unwrap();
        let date = laplace_schelling::Date::new(1925, 1, 1);
        let mut v = read(&w, date, ci, &d.catalogue, &war.0, &peace, false).unwrap();
        name_techs(&mut v, &d.rules().tree.expect("technologies"));
        for o in &v.orderable {
            let at = &o.ladder[usize::from(o.generation) - 1];
            let near = |a: f64, b: f64| (a - b).abs() <= 0.001 * b.abs().max(1.0);
            assert!(near(at.build_cost, o.build_cost), "{o:?}");
            assert!(near(at.yearly_cost, o.yearly_cost()), "{o:?}");
            assert_eq!(at.lacks.is_empty(), !o.no_maker, "{o:?}");
            assert_eq!(at.lacks.len(), at.lacks_keys.len());
        }
        let cruiser = v.orderable.iter().find(|o| o.unit == "cruiser").unwrap();
        assert_eq!(cruiser.ladder[1].lacks_keys, ["guided_missile"]);
    }

    /// With no room in the military budget the order promises no date.
    #[test]
    fn no_room_no_date() {
        let (d, mut w, ci) = hungary();
        let war = d.rules().war.expect("forces on");
        let peace = d.war.as_ref().unwrap().peace.clone().unwrap();
        w.war.countries[ci].queue.push(bf_sim::war::ForceOrder {
            id: 0,
            unit: "cavalry".into(),
            generation: Some(0),
            colonial: false,
            ordered: laplace_schelling::Fixed::from_int(5),
            delivered: laplace_schelling::Fixed::ZERO,
            built: Vec::new(),
            buying: Vec::new(),
            stalled: 10,
            replaces: false,
        });
        let date = laplace_schelling::Date::new(1925, 1, 1);
        let v = read(&w, date, ci, &d.catalogue, &war.0, &peace, false).unwrap();
        let row = &v.rows[0];
        if v.spare_week > 0.0 {
            assert!(row.expected.is_some());
        } else {
            assert!(row.expected.is_none(), "{row:?}");
        }
        // Take the room away: the ceiling at zero.
        w.econ.markets[ci].levers.military = Some(0);
        let v = read(&w, date, ci, &d.catalogue, &war.0, &peace, false).unwrap();
        assert!(v.spare_week <= 0.0, "{}", v.spare_week);
        assert!(v.rows[0].expected.is_none(), "{:?}", v.rows[0]);
    }
}
