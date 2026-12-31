//! The player's drawn fronts and divisions (switch `fronts`, the owner's FR1 to FR11;
//! `docs/war.pt-BR.md`, "Frentes desenhadas e divisões uma a uma"), read for the war window's
//! "Frentes" tab and the map's "Frentes" lens: each front with its states, km of line, men per
//! km, posture, objective and the enemy states it may aim at; each division with its kind, men,
//! place and weeks in transit; the line's states no front covers (FR8) and the weeks by rail
//! between every two places, so that the screen says them before the player sends anything.
//! Read again when the player's fronts change or a week goes by.
//!
//! With the switch `contingents` the player's army is in contingents (`war::contingents`) and the
//! fronts have no division: the rows are the contingents, the colonial troops too, and the weeks
//! of a journey are the simulation's own (`war::moves::Net`).

use std::collections::{BTreeMap, BTreeSet};

use bf_sim::game::GameWorld;
use bf_sim::war::contingents::{Contingent, CountryContingents, Ground, Stand, Stock};
use bf_sim::war::fight::FightSetup;
use bf_sim::war::fronts::{CountryFronts, Place};
use bf_sim::war::moves::{HORIZON, Net};
use bf_sim::war::theatres::Theatres;
use bf_sim::war::{Domain, Military};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::troops_view::Spot;

#[derive(Clone, Debug, PartialEq)]
pub struct FrontRow {
    pub id: u32,
    /// The enemy it was made for (tag).
    pub enemy: String,
    /// Its own states on the line (map state ids), sorted.
    pub states: Vec<u16>,
    /// Km of line it holds: the width of its segments.
    pub km: f64,
    /// Men of its divisions ready on it.
    pub men: u64,
    pub attack: bool,
    /// Its posture differs from the war tab's order against its enemy (`SetPosture`): set by
    /// hand after it, until the next order.
    pub exception: bool,
    pub objective: Option<u16>,
    /// Enemy states next to its states: what it may aim at, those of its own enemy first.
    pub targets: Vec<u16>,
    /// Of `targets`, the states another enemy holds, with its tag: a front fights every enemy its
    /// states touch.
    pub others: Vec<(u16, String)>,
    /// Its divisions, ready or on the way.
    pub divisions: usize,
    /// Divisions on the way to it, with when each arrives.
    pub incoming: Vec<(u32, Arrival)>,
    /// Index into `palette::map::FRONTS`.
    pub colour: usize,
}

impl FrontRow {
    pub fn men_per_km(&self) -> Option<f64> {
        (self.km > 0.0).then_some(self.men as f64 / self.km)
    }

    #[cfg(test)]
    pub fn sample(id: u32, enemy: &str, km: f64) -> Self {
        Self {
            id,
            enemy: enemy.to_owned(),
            states: vec![id as u16],
            km,
            men: 0,
            attack: false,
            exception: false,
            objective: None,
            targets: Vec::new(),
            others: Vec::new(),
            divisions: 0,
            incoming: Vec::new(),
            colour: 0,
        }
    }
}

/// When a division gets where it was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    There,
    In {
        weeks: u16,
        by_sea: bool,
    },
    /// No date to give: an enemy holds the sea on the way, or the weekly step has yet to tell it.
    Undated,
    /// No way there: the order will be taken back.
    NoWay,
}

/// The Monday the war was last read, on the morning of `date`: that day's own step is still ahead.
pub fn week_read(date: Date) -> Date {
    let day = date.to_days() - 1;
    Date::from_days(day - i64::from(Date::from_days(day).weekday() as u8))
}

/// Days from the morning of `date` until who has `weeks` weekly steps to go is there. The step runs
/// on Mondays, and what it did shows the morning after.
pub fn days_until(date: Date, weeks: u16) -> i64 {
    let next = week_read(date).to_days() + 7 * i64::from(weeks.max(1));
    next + 1 - date.to_days()
}

/// A division, or a contingent of the player's.
#[derive(Clone, Debug, PartialEq)]
pub struct DivisionRow {
    pub id: u32,
    /// The name the player gave the contingent.
    pub name: Option<String>,
    /// Unit key (`unit-<key>` in the Fluent files): of most of its men.
    pub unit: String,
    pub generation: u8,
    /// It has men of other types or generations too.
    pub mixed: bool,
    pub men: u64,
    pub place: Stand,
    /// The theatre a contingent stands in, or left (`theatre-<key>`).
    pub theatre: Option<String>,
    pub arrival: Arrival,
    /// Some of its men left already: it takes no order until it arrives.
    pub under_way: bool,
    /// Where a journey of its own would start: the theatre's number and what it does there.
    origin: Origin,
}

type Origin = (u8, Stand);

impl DivisionRow {
    pub fn moving(&self) -> bool {
        self.arrival != Arrival::There
    }

    /// Where it stands, or stood before an order still to be seen.
    pub fn came_from(&self) -> Spot {
        Spot::of(self.origin.1, self.origin.0)
    }

    #[cfg(test)]
    pub fn sample(id: u32, men: u64, place: Stand) -> Self {
        Self {
            id,
            name: None,
            unit: "infantry".into(),
            generation: 0,
            mixed: false,
            men,
            place,
            theatre: None,
            arrival: Arrival::There,
            under_way: false,
            origin: (0, place),
        }
    }
}

/// A state of the player's on the line of contact.
#[derive(Clone, Debug, PartialEq)]
pub struct LineState {
    pub state: u16,
    /// The enemies it touches (tags).
    pub enemies: Vec<String>,
    /// The front that covers it.
    pub front: Option<u32>,
    /// Km of line it holds.
    pub km: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrontsView {
    pub tag: String,
    /// What it was read from: read again when it changes.
    pub source: CountryFronts,
    /// The player's contingents it was read from; `None` where the army is in divisions.
    pub contingents: Option<CountryContingents>,
    /// The week it was read in (days / 7).
    pub week: i64,
    /// The enemies (tags), for a new front.
    pub enemies: Vec<String>,
    pub fronts: Vec<FrontRow>,
    pub divisions: Vec<DivisionRow>,
    pub line: Vec<LineState>,
    /// States of the line no front covers, with their km (FR8).
    pub uncovered: Vec<(u16, u32)>,
    /// The front the reserve reinforced last week.
    pub reinforced: Option<u32>,
    /// The theatres' keys (`theatre-<key>`), by number; empty where the army is in divisions.
    pub theatres: Vec<String>,
    /// Of the reserve, the part that goes each week where ground is lost, per mille.
    pub reserve_step: u32,
    /// The journey from each place to each front and to the reserve ([`Self::journey`]).
    journeys: BTreeMap<(Origin, Stand), Arrival>,
}

impl FrontsView {
    #[cfg(test)]
    pub fn sample(divisions: Vec<DivisionRow>) -> Self {
        Self {
            tag: "BRA".into(),
            source: CountryFronts::default(),
            contingents: None,
            week: 0,
            enemies: vec!["URY".into()],
            fronts: Vec::new(),
            divisions,
            line: Vec::new(),
            uncovered: Vec::new(),
            reinforced: None,
            theatres: Vec::new(),
            reserve_step: 500,
            journeys: BTreeMap::new(),
        }
    }

    pub fn uncovered_km(&self) -> u32 {
        self.uncovered.iter().map(|u| u.1).sum()
    }

    pub fn front(&self, id: u32) -> Option<&FrontRow> {
        self.fronts.iter().find(|f| f.id == id)
    }

    /// Whether the army is in contingents, for the texts to call them so.
    pub fn in_contingents(&self) -> bool {
        self.contingents.is_some()
    }

    /// The journey of `d`, sent alone to `to`; `None` where it stands, or where no journey is made.
    /// By sea it is the least it takes: the ports let so many men through a week, and the smallest
    /// contingent there was reckoned.
    pub fn journey(&self, d: &DivisionRow, to: Place) -> Option<Arrival> {
        let to = Stand::from(to);
        (d.place != to)
            .then(|| self.journeys.get(&(d.origin, to)).copied())
            .flatten()
    }

    /// Men of the divisions at `place`.
    pub fn men_at(&self, place: Stand) -> u64 {
        self.divisions
            .iter()
            .filter(|d| d.place == place)
            .map(|d| d.men)
            .sum()
    }

    /// Where the men of `f`, a front left with no state, have a line to defend: the front with most
    /// km against its enemy, or with most of all.
    pub fn heir(&self, f: &FrontRow) -> Option<&FrontRow> {
        let held = self.fronts.iter().filter(|o| !o.states.is_empty());
        held.filter(|o| o.id != f.id).max_by(|a, b| {
            let same = |x: &FrontRow| x.enemy == f.enemy;
            (same(a).cmp(&same(b)))
                .then(a.km.total_cmp(&b.km))
                .then(b.id.cmp(&a.id))
        })
    }

    /// Men of the fronts that `states`, drawn as `front`, would leave with no state at all: they
    /// stay on them, with no line to defend.
    pub fn stranded_men(&self, front: Option<u32>, states: &BTreeSet<u16>) -> u64 {
        (self.fronts.iter())
            .filter(|f| Some(f.id) != front && !f.states.is_empty())
            .filter(|f| f.states.iter().all(|s| states.contains(s)))
            .map(|f| self.men_at(Stand::Front(f.id)))
            .sum()
    }

    /// Km of line that sending `ids` away would leave without a division (FR8): the fronts that
    /// would have none left.
    pub fn bared_km(&self, ids: &BTreeSet<u32>, to: Place) -> f64 {
        self.fronts
            .iter()
            .filter(|f| to != Place::Front(f.id))
            .filter(|f| {
                let on = self
                    .divisions
                    .iter()
                    .filter(|d| d.place == Stand::Front(f.id));
                let mut any = false;
                let mut all_sent = true;
                for d in on {
                    any = true;
                    all_sent &= ids.contains(&d.id) && !d.under_way;
                }
                any && all_sent
            })
            .map(|f| f.km)
            .sum()
    }
}

/// Whether the view read for `tag` still holds.
pub fn fresh(v: &FrontsView, world: &GameWorld, tag: &str, days: i64) -> bool {
    let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == tag) else {
        return false;
    };
    v.tag == tag
        && v.week == days / 7
        && world
            .war
            .fronts
            .of(ci as u16)
            .is_some_and(|cf| *cf == v.source)
        && world.contingents.of(ci as u16) == v.contingents.as_ref()
}

pub fn read(
    world: &GameWorld,
    tag: &str,
    setup: &FightSetup,
    military: &Military,
    days: i64,
) -> Option<FrontsView> {
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)? as u16;
    let cf = world.war.fronts.of(ci)?;
    read_over(world, (tag, ci), cf, setup, military, days)
}

/// Whether the reading [`read_army`] made for `tag` still holds.
pub fn army_fresh(v: &FrontsView, world: &GameWorld, tag: &str, days: i64) -> bool {
    let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == tag) else {
        return false;
    };
    v.tag == tag
        && v.week == days / 7
        && world.war.fronts.of(ci as u16).is_none()
        && v.contingents.is_some()
        && world.contingents.of(ci as u16) == v.contingents.as_ref()
}

/// The contingents of a country with no fronts, at peace: a view with no front and no line, for
/// the Defence folder. `None` where the army is not in contingents, or has fronts ([`read`]).
pub fn read_army(
    world: &GameWorld,
    tag: &str,
    setup: &FightSetup,
    military: &Military,
    days: i64,
) -> Option<FrontsView> {
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)? as u16;
    setup.theatres.as_ref()?;
    world.contingents.of(ci)?;
    if world.war.fronts.of(ci).is_some() {
        return None;
    }
    let none = CountryFronts {
        country: ci,
        ..Default::default()
    };
    read_over(world, (tag, ci), &none, setup, military, days)
}

fn read_over(
    world: &GameWorld,
    (tag, ci): (&str, u16),
    cf: &CountryFronts,
    setup: &FightSetup,
    military: &Military,
    days: i64,
) -> Option<FrontsView> {
    let rules = setup.fronts.as_deref()?;
    let tag_of = |c: u16| {
        world
            .countries
            .iter()
            .nth(usize::from(c))
            .map_or_else(String::new, |(_, x)| x.tag.clone())
    };
    let line = bf_sim::war::fronts::contact(world, &world.war.fighting, &setup.neighbours, ci);
    // Who holds each state, for the enemy states next to a front.
    let regions = &world.econ.regions;
    let by_state: BTreeMap<u16, usize> = regions
        .iter()
        .enumerate()
        .map(|(i, r)| (r.state, i))
        .collect();
    let holder = |s: u16| {
        by_state
            .get(&s)
            .map(|&r| world.war.fighting.controller(r as u32, regions[r].market))
    };
    let enemies: BTreeSet<u16> = line.values().flatten().copied().collect();
    let width = |a: u16, b: u16| {
        setup
            .width_km
            .get(&(a.min(b), a.max(b)))
            .copied()
            .unwrap_or(Fixed::ONE)
            .to_f64_lossy()
    };
    // Km each own state of the line holds: its borders with enemy-held states.
    let state_km = |s: u16| -> f64 {
        setup.neighbours.get(&s).map_or(0.0, |near| {
            near.iter()
                .filter(|n| holder(**n).is_some_and(|h| enemies.contains(&h)))
                .map(|n| width(s, *n))
                .sum()
        })
    };
    // With who holds each, the front's own enemy first.
    let targets_of = |states: &[u16], enemy: u16| -> Vec<(u16, u16)> {
        let mut out: BTreeSet<(bool, u16, u16)> = BTreeSet::new();
        for s in states {
            for n in setup.neighbours.get(s).into_iter().flatten() {
                if let Some(h) = holder(*n).filter(|h| enemies.contains(h)) {
                    out.insert((h != enemy, *n, h));
                }
            }
        }
        out.into_iter().map(|(_, n, h)| (n, h)).collect()
    };
    let capital = setup.capitals.get(tag).copied();
    let army = Army {
        world,
        ci,
        cf,
        setup,
        military,
        capital,
    };
    let contingents = world.contingents.of(ci);
    let (divisions, journeys) = match contingents.zip(setup.theatres.as_deref()) {
        Some((cc, theatres)) => {
            let date = Date::from_days(days).to_string();
            let ground = Ground {
                theatres,
                rules,
                centre_km: &setup.centre_km,
                capital,
                moves: setup.moves.as_deref(),
            };
            army.contingents(cc, &ground, &date)
        }
        None => army.divisions(rules),
    };
    let fronts: Vec<FrontRow> = cf
        .fronts
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let on: Vec<&DivisionRow> = divisions
                .iter()
                .filter(|d| d.place == Stand::Front(f.id))
                .collect();
            let targets = targets_of(&f.states, f.enemy);
            FrontRow {
                id: f.id,
                enemy: tag_of(f.enemy),
                states: f.states.clone(),
                km: f.states.iter().map(|s| state_km(*s)).sum(),
                men: on.iter().filter(|d| !d.moving()).map(|d| d.men).sum(),
                attack: f.attack,
                exception: f.attack != world.war.fighting.posture(ci, f.enemy).unwrap_or(false),
                objective: f.objective,
                targets: targets.iter().map(|(s, _)| *s).collect(),
                others: targets
                    .iter()
                    .filter(|(_, h)| *h != f.enemy)
                    .map(|(s, h)| (*s, tag_of(*h)))
                    .collect(),
                divisions: on.len(),
                incoming: on
                    .iter()
                    .filter(|d| d.moving())
                    .map(|d| (d.id, d.arrival))
                    .collect(),
                colour: i % bf_ui_kit::palette::map::FRONTS.len(),
            }
        })
        .collect();
    let line_states: Vec<LineState> = line
        .iter()
        .map(|(s, es)| LineState {
            state: *s,
            enemies: es.iter().map(|e| tag_of(*e)).collect(),
            front: cf.front_of(*s),
            km: state_km(*s),
        })
        .collect();
    Some(FrontsView {
        tag: tag.to_owned(),
        source: cf.clone(),
        contingents: contingents.cloned(),
        week: days / 7,
        enemies: enemies.iter().map(|e| tag_of(*e)).collect(),
        fronts,
        divisions,
        line: line_states,
        uncovered: cf.uncovered.clone(),
        reinforced: cf.reinforced,
        theatres: (setup.theatres.iter().filter(|_| contingents.is_some()))
            .flat_map(|t| t.list.iter().map(|t| t.0.clone()))
            .collect(),
        reserve_step: rules.reserve_step,
        journeys,
    })
}

type Rows = (Vec<DivisionRow>, BTreeMap<(Origin, Stand), Arrival>);

/// What the rows of the army are read from.
struct Army<'a> {
    world: &'a GameWorld,
    ci: u16,
    cf: &'a CountryFronts,
    setup: &'a FightSetup,
    military: &'a Military,
    capital: Option<u16>,
}

impl Army<'_> {
    fn unit(&self, unit: u16) -> String {
        (self.military.types.get(usize::from(unit))).map_or_else(String::new, |t| t.key.clone())
    }

    /// Where men may be sent on a journey: the fronts and the reserve.
    fn goals(&self) -> impl Iterator<Item = Place> + '_ {
        let fronts = self.cf.fronts.iter().map(|f| Place::Front(f.id));
        fronts.chain([Place::Reserve])
    }

    fn divisions(&self, rules: &bf_sim::war::fronts::FrontRules) -> Rows {
        // Men of a division: its share of its kind's formations.
        let mut kind_men: BTreeMap<bf_sim::war::fronts::Kind, (i64, Fixed)> = BTreeMap::new();
        if let Some(cw) = self.world.war.countries.get(usize::from(self.ci)) {
            for f in &cw.formations {
                if self.military.types[f.unit as usize].domain != Domain::Land || f.colonial {
                    continue;
                }
                let e = kind_men
                    .entry(bf_sim::war::fronts::Kind::of(f))
                    .or_insert((0, Fixed::ZERO));
                e.0 += bf_sim::war::state::men(self.military, f);
                e.1 += f.elements;
            }
        }
        let men_of = |d: &bf_sim::war::fronts::Division| -> u64 {
            kind_men.get(&d.kind).map_or(0, |&(men, el)| {
                if el.is_positive() {
                    (Fixed::from_int(men) * (d.elements / el).min(Fixed::ONE))
                        .to_int_round()
                        .max(0) as u64
                } else {
                    0
                }
            })
        };
        let rows = (self.cf.divisions.iter())
            .map(|d| DivisionRow {
                id: d.id,
                name: None,
                unit: self.unit(d.kind.unit),
                generation: d.kind.generation,
                mixed: false,
                men: men_of(d),
                place: d.place.into(),
                theatre: None,
                // The weeks of a division sent are in the world from the click
                // (`SendDivisionsTimed`); a command logged before them waits for the weekly step.
                arrival: match d.transit {
                    0 => Arrival::There,
                    u16::MAX => Arrival::Undated,
                    weeks => Arrival::In {
                        weeks,
                        by_sea: false,
                    },
                },
                under_way: false,
                origin: (0, d.place.into()),
            })
            .collect();
        let mut journeys = BTreeMap::new();
        for from in self.goals().chain([Place::Idle]) {
            for to in self.goals().filter(|to| *to != from) {
                let weeks = bf_sim::war::fronts::transit_weeks(
                    rules,
                    self.cf,
                    &self.setup.centre_km,
                    self.capital,
                    // One sent nowhere leaves from the capital, as the reserve does.
                    if from == Place::Idle {
                        Place::Reserve
                    } else {
                        from
                    },
                    to,
                );
                // As the session counts them at the click: the weekly step takes one off at once.
                let weeks = weeks.saturating_add(1);
                let by_sea = false;
                journeys.insert(((0, from.into()), to.into()), Arrival::In { weeks, by_sea });
            }
        }
        (rows, journeys)
    }

    fn contingents(&self, cc: &CountryContingents, ground: &Ground, date: &str) -> Rows {
        let (world, ci) = (self.world, self.ci);
        let theatres: &Theatres = ground.theatres;
        let net = (ground.moves).map(|m| Net::of(m, theatres, world, ci, self.capital, date));
        let home = self.capital.and_then(|s| theatres.of(s)).unwrap_or(0);
        // The orders the weekly step has yet to see, as it will: what it does to a copy.
        let asked = cc.list.iter().any(|c| c.transit == u16::MAX);
        let next = net.as_ref().filter(|_| asked).map(|net| {
            let mut next = cc.clone();
            net.week(Some(self.cf), &mut next, home);
            next
        });
        let arrival = |c: &Contingent| match c.transit {
            0 => Arrival::There,
            u16::MAX => {
                (next.as_ref()).map_or(Arrival::Undated, |n| after_a_week(n, c.id, c.stand))
            }
            HORIZON => Arrival::Undated,
            weeks => Arrival::In {
                weeks,
                by_sea: c.march.is_some_and(|m| m.by_sea),
            },
        };
        let mut men = Men::of(self.military, world.war.countries.get(usize::from(ci)));
        let rows = (cc.list.iter())
            .map(|c| {
                let mut kinds: BTreeMap<(u16, u8), Fixed> = BTreeMap::new();
                for (s, n) in &c.parts {
                    *kinds.entry((s.kind.unit, s.kind.generation)).or_default() += *n;
                }
                let most = kinds.iter().max_by_key(|k| (k.1, std::cmp::Reverse(k.0)));
                let (unit, generation) = most.map_or((u16::MAX, 0), |k| *k.0);
                DivisionRow {
                    id: c.id,
                    name: c.name.clone(),
                    unit: self.unit(unit),
                    generation,
                    mixed: kinds.len() > 1,
                    men: men.take(c),
                    place: c.stand,
                    theatre: (theatres.list.get(usize::from(c.theatre))).map(|t| t.0.clone()),
                    arrival: arrival(c),
                    under_way: under_way(c),
                    origin: origin(c),
                }
            })
            .collect();
        // One journey for all that stand in one place: the smallest contingent's, sent alone
        // behind the journeys already open. By land every one takes as long; by sea none less.
        let mut first: BTreeMap<Origin, &Contingent> = BTreeMap::new();
        for c in cc.list.iter().filter(|c| !under_way(c)) {
            let e = first.entry(origin(c)).or_insert(c);
            if (c.elements(), c.id) < (e.elements(), e.id) {
                *e = c;
            }
        }
        let bases = ground.bases(world, ci);
        let mut open = cc.clone();
        open.list.retain(|c| c.march.is_some());
        let mut journeys = BTreeMap::new();
        for (from, c) in first {
            // As it stood before any order still to be seen.
            let rested = Contingent {
                stand: from.1,
                transit: 0,
                from: None,
                march: None,
                ..c.clone()
            };
            for to in self.goals() {
                let stand = Stand::from(to);
                let there = if from.1 == stand {
                    // Its order taken back: the step still counts a week.
                    Arrival::In {
                        weeks: 1,
                        by_sea: false,
                    }
                } else if let Some(net) = &net {
                    let mut sent = open.clone();
                    sent.list.retain(|x| x.id != c.id);
                    sent.list.push(rested.clone());
                    sent.order(&[c.id], to, &[]);
                    net.week(Some(self.cf), &mut sent, home);
                    after_a_week(&sent, c.id, stand)
                } else {
                    // As the session counts them at the click.
                    let weeks = ground.weeks(self.cf, &bases, &rested, from.1, stand);
                    Arrival::In {
                        weeks: weeks.saturating_add(1),
                        by_sea: false,
                    }
                };
                journeys.insert((from, stand), there);
            }
        }
        (rows, journeys)
    }
}

/// Where a journey of `c` starts: where it stands, or stood before an order still to be seen.
fn origin(c: &Contingent) -> Origin {
    (c.theatre, c.from.unwrap_or(c.stand))
}

fn under_way(c: &Contingent) -> bool {
    c.march.is_some_and(|m| m.under_way)
}

/// What the order that sent `id` to `to` comes to, read a week after it in `next`.
pub(crate) fn after_a_week(next: &CountryContingents, id: u32, to: Stand) -> Arrival {
    match next.get(id) {
        Some(c) if c.transit == HORIZON => Arrival::Undated,
        Some(c) if c.transit > 0 => Arrival::In {
            weeks: c.transit + 1,
            by_sea: c.march.is_some_and(|m| m.by_sea),
        },
        // It stayed: no way there.
        Some(c) if c.stand != to => Arrival::NoWay,
        // There, or joined to another there.
        _ => Arrival::In {
            weeks: 1,
            by_sea: false,
        },
    }
}

/// The men of the formations given out to the contingents by their parts, so that together they
/// are the formations' to the man.
struct Men {
    /// Men and elements of each stock.
    of: BTreeMap<Stock, (i64, Fixed)>,
    /// Elements of each stock given out.
    used: BTreeMap<Stock, Fixed>,
}

impl Men {
    fn of(military: &Military, cw: Option<&bf_sim::war::state::CountryWar>) -> Self {
        let mut of: BTreeMap<Stock, (i64, Fixed)> = BTreeMap::new();
        for f in cw.into_iter().flat_map(|cw| &cw.formations) {
            if military.types[f.unit as usize].domain == Domain::Land && f.elements.is_positive() {
                let e = of.entry(Stock::of(f)).or_default();
                e.0 += bf_sim::war::state::men(military, f);
                e.1 += f.elements;
            }
        }
        let used = BTreeMap::new();
        Self { of, used }
    }

    fn take(&mut self, c: &Contingent) -> u64 {
        let mut out = 0;
        for (s, n) in &c.parts {
            let Some(&(men, all)) = self.of.get(s) else {
                continue;
            };
            let used = self.used.entry(*s).or_default();
            let upto = |n: Fixed| i128::from(men) * i128::from(n.raw()) / i128::from(all.raw());
            let before = upto(*used);
            *used = (*used + *n).min(all);
            out += upto(*used) - before;
        }
        out.max(0) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_become_days_by_the_monday_step() {
        // 20 April 1925 is a Monday; its own step has not run that morning.
        let april = |day| Date::new(1925, 4, day);
        assert_eq!(week_read(april(20)), april(13));
        assert_eq!(week_read(april(21)), april(20));
        assert_eq!(days_until(april(20), 1), 1);
        assert_eq!(days_until(april(21), 1), 7);
        assert_eq!(days_until(april(15), 3), 20);
    }
}
