//! Who strings the power lines (`econ::power_lines`, docs/infrastructure.pt-BR.md, "Linhas de
//! energia"): once a month, in each country, the investment fund strings the lines that pay its
//! least return, and the government those that serve a state for less than a power plant there.
//!
//! What a line is worth: the switches of method that wait for power in the state it reaches, as
//! the plants found them in their last look (`Asked`), and the demand it left unmet last week. A
//! line joins two states that touch and brings what the neighbour has to spare. It goes up with
//! construction points, like the other works, and nothing goes through it until it is finished.

use std::sync::Arc;

use laplace_schelling::{Access, Cadence, Fixed, System, TickCtx};
use serde::{Deserialize, Serialize};

use super::catalogue::Catalogue;
use super::power_lines::{LineRequest, LineWork, PowerLinesRules, one_hand};
use super::{Market, milli};
use crate::game::GameWorld;
use crate::research::{Stage, TechTree};

/// The plant a line is weighed against, and whose price in points sets the line's.
pub(super) const PLANT: &str = "power_plant";
/// The least a line returns to the government, a year.
const PUBLIC_RETURN: Fixed = milli(50);
/// Hours of a week, to read a plant's megawatts from what it makes.
const HOURS: i64 = 168;

/// What the switches of method that wait for power in a region ask of the lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    /// Power they lack, MWh a week.
    pub lack: Fixed,
    /// What they would earn in a year beyond the least return on their machines.
    pub worth: Fixed,
}

impl Asked {
    /// What `power` a week is worth to them in a year.
    pub fn worth_of(&self, power: Fixed) -> Fixed {
        if self.lack.is_positive() {
            self.worth
                .mul_ratio(power.min(self.lack).raw(), self.lack.raw())
        } else {
            Fixed::ZERO
        }
    }

    /// Takes `power` out of what they lack, and its share of what it is worth.
    pub fn serve(&mut self, power: Fixed) {
        let rest = power.min(self.lack);
        if rest.is_positive() {
            let left = self.lack - rest;
            self.worth = self.worth_of(left);
            self.lack = left;
        }
    }
}

/// What the switches that wait still ask, region by region, and the plant that would serve them.
pub struct Unserved {
    pub kind: usize,
    /// What its smallest method makes a week: a country saves its pace up to one of these.
    pub block: Fixed,
    pub asked: Vec<Asked>,
    /// What each region has to spare once those are served.
    pub spare: Vec<Fixed>,
    /// What each market's plants make a week at full use.
    pub made: Vec<Fixed>,
}

fn smallest(cat: &Catalogue, kind: usize) -> Fixed {
    let makes = cat.buildings[kind].methods.iter().map(|m| m.outputs[0].1);
    makes.min().unwrap_or(Fixed::ZERO)
}

/// What the switches ask beyond what each region has to spare, the lines going up and the plants in
/// the queue; `None` without the lines.
pub fn unserved(cat: &Catalogue, world: &GameWorld) -> Option<Unserved> {
    let rules = cat.power_lines.as_deref()?;
    let (econ, state) = (&world.econ, &world.power_lines);
    let kind = cat.building(PLANT)?;
    let li = rules.local_index();
    let mut coming = vec![Fixed::ZERO; econ.regions.len()];
    for w in &state.works {
        coming[w.to as usize] += w.load;
    }
    for p in econ.markets.iter().flat_map(|m| &m.queue) {
        if usize::from(p.kind) == kind {
            coming[p.region as usize] +=
                cat.buildings[kind].methods[usize::from(p.method)].outputs[0].1;
        }
    }
    let mut made = vec![Fixed::ZERO; econ.markets.len()];
    let (asked, spare) = econ
        .regions
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut a = state.asked.get(i).copied().unwrap_or_default();
            let sent = state.sent.get(i).copied().unwrap_or(Fixed::ZERO);
            let m = &econ.markets[usize::from(r.market)];
            let own = super::yearly::own_spare(cat, r, m, li);
            made[usize::from(r.market)] += own + r.local.get(li).map_or(Fixed::ZERO, |l| l.demand);
            let own = (own - sent).max(Fixed::ZERO);
            let spare = (own - a.lack).max(Fixed::ZERO);
            a.serve(own + coming[i]);
            (a, spare)
        })
        .unzip();
    Some(Unserved {
        kind,
        block: smallest(cat, kind),
        asked,
        spare,
        made,
    })
}

/// The month's works of the lines (switch `power_lines`).
pub struct LineWorks {
    pub cat: Arc<Catalogue>,
    pub tree: Option<Arc<TechTree>>,
    pub loop_fix: bool,
    pub fear_keeps: bool,
}

/// The construction points of `class`'s circuits over a border `km` long: its dollars at what a
/// megawatt of steam plant costs in points.
pub fn line_points(
    cat: &Catalogue,
    rules: &PowerLinesRules,
    class: usize,
    circuits: i64,
    km: i64,
) -> Option<Fixed> {
    let kind = cat.building(PLANT)?;
    let level = super::public::level_points(cat, kind, cat.construction?, Fixed::ONE);
    let megawatts = cat.buildings[kind].methods[0].outputs.first()?.1 / HOURS;
    let plant = megawatts * 1000 * rules.plant_dollars_per_kw;
    let line = rules.classes[class].dollars_per_km * km * circuits;
    Some(level * Fixed::from_int(line) / plant)
}

/// The classes of line country `mi` may string.
pub fn open_classes(
    rules: &PowerLinesRules,
    tree: Option<&TechTree>,
    world: &GameWorld,
    mi: usize,
) -> Vec<bool> {
    rules
        .classes
        .iter()
        .map(|c| {
            tree.and_then(|t| t.tech(&c.tech))
                .and_then(|t| world.research.stage.get(mi)?.get(t))
                .is_some_and(|s| *s >= Stage::Industrial)
        })
        .collect()
}

/// A line worth stringing.
struct Offer {
    /// What it returns in a year over its cost.
    pays: Fixed,
    cost: Fixed,
    /// What it brings, and what it takes at the other end, a week.
    brings: Fixed,
    takes: Fixed,
    from: usize,
    /// Its cost over what it brings, against the same of a power plant.
    cheaper_than_plant: bool,
    work: LineWork,
}

impl LineWorks {
    /// The best line from `from` into `to`, one country's neighbours.
    #[allow(clippy::too_many_arguments)]
    fn offer(
        &self,
        rules: &PowerLinesRules,
        world: &GameWorld,
        classes: &[bool],
        (from, to): (usize, usize),
        spare: Fixed,
        (asked, unmet): (Asked, Fixed),
        price: Fixed,
    ) -> Option<Offer> {
        let econ = &world.econ;
        let (a, b) = (from.min(to) as u32, from.max(to) as u32);
        let state = &world.power_lines;
        if state.works.iter().any(|w| (w.a, w.b) == (a, b)) {
            return None;
        }
        let km = rules.km(econ.regions[from].state, econ.regions[to].state)?;
        let there = state
            .lines
            .binary_search_by_key(&(a, b), |l| (l.a, l.b))
            .ok()
            .map(|i| &state.lines[i]);
        let li = rules.local_index();
        let (here, far) = (
            econ.regions[to].local.get(li)?,
            econ.regions[from].local.get(li)?,
        );
        let need = asked.lack + unmet;
        let mut best: Option<Offer> = None;
        for class in (0..rules.classes.len()).filter(|&c| classes[c]) {
            // A border has one line: another class takes the place of the one there, whose power
            // it has to carry too.
            if there.is_some_and(|l| usize::from(l.class) > class) {
                continue;
            }
            let same = there.filter(|l| usize::from(l.class) == class);
            let kept = rules.kept(class as u8, km);
            if !kept.is_positive() {
                continue;
            }
            let load = spare.min(need / kept);
            let carried = there.map_or(Fixed::ZERO, |l| l.flow);
            let room = same.map_or(Fixed::ZERO, |l| rules.capacity(l) - l.flow);
            // The line there still has room for it: nothing to string.
            if there.is_some_and(|l| rules.capacity(l) - l.flow >= load) {
                return None;
            }
            let one = rules.classes[class].capacity;
            let more = load - room + if same.is_some() { Fixed::ZERO } else { carried };
            let full = i64::from(rules.circuits(class as u8, more));
            for circuits in [full, full - 1].into_iter().filter(|n| *n > 0) {
                let space =
                    room + one * circuits - if same.is_some() { Fixed::ZERO } else { carried };
                let takes = load.min(space);
                if !takes.is_positive() {
                    continue;
                }
                let brings = (takes * kept).min(need);
                // The demand unmet comes first, then the switches, by their share.
                let served = brings.min(unmet);
                let switched = brings - served;
                let mut worth =
                    (served * here.price - served / kept * far.price).max(Fixed::ZERO) * 52;
                worth += asked.worth_of(switched);
                let points = line_points(&self.cat, rules, class, circuits, km)?;
                let cost = points * price;
                if !cost.is_positive() {
                    continue;
                }
                let pays = worth / cost;
                if best.as_ref().is_some_and(|b| b.pays >= pays) {
                    continue;
                }
                best = Some(Offer {
                    pays,
                    cost,
                    brings,
                    takes,
                    from,
                    cheaper_than_plant: self.plant_points(brings).is_some_and(|p| points <= p),
                    work: LineWork {
                        a,
                        b,
                        class: class as u8,
                        circuits: circuits.min(i64::from(u16::MAX)) as u16,
                        to: to as u32,
                        load: brings,
                        public: false,
                        points,
                        left: points,
                    },
                });
            }
        }
        best
    }

    /// The points of the plants that would make `power` a week.
    fn plant_points(&self, power: Fixed) -> Option<Fixed> {
        let cat = &*self.cat;
        let kind = cat.building(PLANT)?;
        let level = super::public::level_points(cat, kind, cat.construction?, Fixed::ONE);
        let makes = cat.buildings[kind].methods[0].outputs.first()?.1;
        Some(level * power / makes)
    }

    /// What the government may still promise in infrastructure this month.
    fn public_money(&self, world: &GameWorld, mi: usize, m: &Market, price: Fixed) -> Fixed {
        let promised: Fixed = (m.queue.iter())
            .filter(|p| p.public)
            .map(|p| p.left)
            .sum::<Fixed>()
            + world.power_lines.promised(&world.econ, mi, true);
        let free = m.treasury - m.budget.revenue_avg * m.levers.reserve_weeks() - promised * price
            + super::money::borrowing_room(m);
        let total: i64 = m.budget.priority.iter().map(|p| i64::from(*p)).sum();
        if total == 0 || !free.is_positive() {
            return Fixed::ZERO;
        }
        let share = i64::from(m.budget.priority[super::public::INFRASTRUCTURE]);
        free.mul_ratio(share, total)
    }
}

impl System<GameWorld> for LineWorks {
    type Changes = (Vec<LineWork>, Vec<Fixed>);
    fn name(&self) -> &'static str {
        "economy-line-works"
    }
    /// The day before the investment's works, which take what is left of the fund and build the
    /// plants for what no line serves.
    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 7 }
    }
    fn access(&self) -> Access {
        Access::new()
            .read(super::week::ECON)
            .write(super::week::ECON)
            .read(crate::war::WAR)
    }
    fn compute(&self, _ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        let cat = &*self.cat;
        let (Some(rules), Some(cg)) = (cat.power_lines.as_deref(), cat.construction) else {
            return Default::default();
        };
        let econ = &world.econ;
        let state = &world.power_lines;
        if !state.opened {
            return Default::default();
        }
        let li = rules.local_index();
        let n = econ.regions.len();
        // What each region has to spare, or lacks, once the lines going up are finished.
        let Some(Unserved {
            mut asked,
            mut spare,
            made,
            block,
            ..
        }) = unserved(cat, world)
        else {
            return Default::default();
        };
        let mut unmet: Vec<Fixed> = (0..n).map(|i| unmet(world, li, i)).collect();
        for w in &state.works {
            let to = w.to as usize;
            let from = (if w.to == w.a { w.b } else { w.a }) as usize;
            spare[from] = (spare[from] - w.load).max(Fixed::ZERO);
            unmet[to] = (unmet[to] - w.load).max(Fixed::ZERO);
        }
        let fighting = &world.war.fighting;
        let hand = |i: usize| fighting.controller(i as u32, econ.regions[i].market);
        let mut by_market: Vec<Vec<usize>> = vec![Vec::new(); econ.markets.len()];
        for (i, r) in econ.regions.iter().enumerate() {
            let mi = usize::from(r.market);
            if hand(i) == r.market && (asked[i].lack + unmet[i]).is_positive() {
                by_market[mi].push(i);
            }
        }
        let mut out = Vec::new();
        for (mi, short) in by_market.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let classes = open_classes(rules, self.tree.as_deref(), world, mi);
            if !classes.contains(&true) {
                continue;
            }
            let m = &econ.markets[mi];
            let price = m.price[usize::from(cg)];
            let mut offers: Vec<Offer> = Vec::new();
            for &to in short {
                for &from in &econ.regions[to].neighbours {
                    let from = from as usize;
                    if econ.regions[from].market != econ.regions[to].market
                        || hand(from) != hand(to)
                        || !spare[from].is_positive()
                    {
                        continue;
                    }
                    offers.extend(self.offer(
                        rules,
                        world,
                        &classes,
                        (from, to),
                        spare[from],
                        (asked[to], unmet[to]),
                        price,
                    ));
                }
            }
            if offers.is_empty() {
                continue;
            }
            // The best paid first; ties by the border, so nothing depends on the threads.
            offers.sort_by(|x, y| {
                y.pays
                    .cmp(&x.pays)
                    .then((x.work.a, x.work.b).cmp(&(y.work.a, y.work.b)))
            });
            let free = m.pool
                - super::monthly::committed(cat, m, self.loop_fix)
                - state.owed(cat, econ, mi);
            let mut fund = if self.fear_keeps {
                super::confidence::open_to_works(m.confidence.as_ref(), free)
            } else {
                free
            };
            let mut public = self.public_money(world, mi, m, price);
            let least = super::monthly::hurdle(m);
            let mut due = state.due_of(mi);
            for o in offers {
                let to = o.work.to as usize;
                // An earlier line of the month took this power or served this need: the next
                // month weighs it again.
                if spare[o.from] < o.takes || asked[to].lack + unmet[to] < o.brings {
                    continue;
                }
                // The country strings lines and builds plants for those that wait at one pace.
                if due < o.brings.min(block) {
                    continue;
                }
                let by_fund = o.pays >= least && o.cost <= fund;
                let by_state = o.pays >= PUBLIC_RETURN && o.cheaper_than_plant && o.cost <= public;
                if by_fund {
                    fund -= o.cost;
                } else if by_state {
                    public -= o.cost;
                } else {
                    continue;
                }
                due -= o.brings;
                spare[o.from] -= o.takes;
                serve(&mut asked[to], &mut unmet[to], o.brings);
                out.push(LineWork {
                    public: !by_fund,
                    ..o.work
                });
            }
        }
        (out, made)
    }
    fn apply(&self, _ctx: &TickCtx, (works, made): Self::Changes, world: &mut GameWorld) {
        for w in &works {
            let market = usize::from(world.econ.regions[w.to as usize].market);
            if let Some(due) = world.power_lines.due.get_mut(market) {
                *due -= w.load;
            }
        }
        world.power_lines.works.extend(works);
        if let Some(rules) = self.cat.power_lines.as_deref()
            && let Some(kind) = self.cat.building(PLANT)
        {
            (world.power_lines).accrue(&made, rules.plant_growth, smallest(&self.cat, kind));
        }
    }
}

/// The demand for power region `ri` left unmet last week.
fn unmet(world: &GameWorld, li: usize, ri: usize) -> Fixed {
    (world.econ.regions[ri].local.get(li)).map_or(Fixed::ZERO, |l| l.demand * (Fixed::ONE - l.buy))
}

/// The work `q` asks for, if the country may string it now: its two regions touch and are in its
/// hands, it knows the class, no other line goes up there and none of a stronger class stands.
/// Whether it pays is the player's to judge.
pub fn order(
    cat: &Catalogue,
    tree: Option<&TechTree>,
    world: &GameWorld,
    q: &LineRequest,
) -> Option<LineWork> {
    let rules = cat.power_lines.as_deref()?;
    let state = &world.power_lines;
    let mi = usize::from(q.market);
    let (class, border) = (usize::from(q.class), (q.a, q.b));
    let regions = &world.econ.regions;
    let (ra, rb) = (regions.get(q.a as usize)?, regions.get(q.b as usize)?);
    let km = rules.km(ra.state, rb.state)?;
    if q.circuits == 0
        || !state.opened
        || q.a >= q.b
        || one_hand(world, q.a, q.b) != Some(mi)
        || world.war.fighting.controller(q.a, q.market) != q.market
        || open_classes(rules, tree, world, mi).get(class) != Some(&true)
        || state.works.iter().any(|w| (w.a, w.b) == border)
        || (state.lines.iter()).any(|l| (l.a, l.b) == border && l.class > q.class)
    {
        return None;
    }
    let li = rules.local_index();
    let asked = unserved(cat, world)?.asked;
    let need = |ri: u32| asked[ri as usize].lack + unmet(world, li, ri as usize);
    let (need_a, need_b) = (need(q.a), need(q.b));
    let (to, need) = if need_b >= need_a {
        (q.b, need_b)
    } else {
        (q.a, need_a)
    };
    let carries = rules.classes[class].capacity * i64::from(q.circuits) * rules.kept(q.class, km);
    let points = line_points(cat, rules, class, i64::from(q.circuits), km)?;
    Some(LineWork {
        a: q.a,
        b: q.b,
        class: q.class,
        circuits: q.circuits,
        to,
        load: carries.min(need),
        public: true,
        points,
        left: points,
    })
}

/// The lines the player asked for begin the day after, like the other works
/// (`monthly::WorkRequests`).
pub struct LineRequests {
    pub cat: Arc<Catalogue>,
    pub tree: Option<Arc<TechTree>>,
}

impl System<GameWorld> for LineRequests {
    type Changes = Vec<LineWork>;
    fn name(&self) -> &'static str {
        "economy-line-requests"
    }
    fn cadence(&self) -> Cadence {
        Cadence::Daily
    }
    fn access(&self) -> Access {
        Access::new()
            .read(super::week::ECON)
            .write(super::week::ECON)
            .read(crate::war::WAR)
    }
    fn compute(&self, _ctx: &TickCtx, world: &GameWorld) -> Vec<LineWork> {
        (world.power_lines.requests.iter())
            .filter_map(|q| order(&self.cat, self.tree.as_deref(), world, q))
            .collect()
    }
    fn apply(&self, _ctx: &TickCtx, works: Vec<LineWork>, world: &mut GameWorld) {
        let state = &mut world.power_lines;
        state.requests.clear();
        for w in works {
            // Asked twice in a day: one line by border.
            if !state.works.iter().any(|x| (x.a, x.b) == (w.a, w.b)) {
                state.works.push(w);
            }
        }
    }
}

/// Takes `power` out of what a region lacks: the demand unmet first, then the switches.
pub fn serve(asked: &mut Asked, unmet: &mut Fixed, power: Fixed) {
    let first = power.min(*unmet);
    *unmet -= first;
    asked.serve(power - first);
}
