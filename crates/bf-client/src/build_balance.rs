//! What a building ordered in a state changes: the balance of the goods it makes and takes, today,
//! with the works already in the queue and with the order; the transport and the electricity of the
//! state in the same three; the works the state accepts, and why it accepts no more.
//!
//! The counts are nominal: each level to come runs at full staff, with all its inputs, at the
//! productivity of its state, against last week's demand. Prices, wages and the demand the new
//! incomes bring are not guessed. What the state accepts is not a guess: it is the simulation's own
//! check (`monthly::accept_one`), one work after the other.

use std::collections::BTreeMap;

use bf_sim::econ::levers::WorkRequest;
use bf_sim::econ::monthly::{StateRule, accept_one};
use bf_sim::econ::refusal::of_work;
use bf_sim::econ::{Catalogue, Market, Project, Region, Unlocks};
use bf_sim::game::{GameWorld, Switches};
use bf_sim::research::TechTree;
use laplace_schelling::Fixed;

use crate::good_situation::{Figures, Situation, Why, capacity, figures, limits};

/// The local goods shown of every state, by key.
pub(crate) const INFRASTRUCTURE: [&str; 2] = ["transportation", "electricity"];

/// Units a week that levels to come would make and take, by good.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    made: BTreeMap<u16, f64>,
    taken: BTreeMap<u16, f64>,
}

impl Change {
    /// `levels` of building `kind` running `method` at productivity `tfp`; `fade`: the market's
    /// `week::fade_shares`.
    pub fn add(
        &mut self,
        cat: &Catalogue,
        (kind, method): (u16, u8),
        tfp: f64,
        levels: f64,
        fade: &[Fixed],
    ) {
        let Some(method) = cat
            .buildings
            .get(usize::from(kind))
            .and_then(|b| b.methods.get(usize::from(method)))
        else {
            return;
        };
        let scale = levels * tfp;
        for (g, q) in &method.outputs {
            *self.made.entry(*g).or_default() += q.to_f64_lossy() * scale;
        }
        for (g, q) in &method.inputs {
            let share = method.input_share(*g, fade).to_f64_lossy();
            *self.taken.entry(*g).or_default() += q.to_f64_lossy() * share * scale;
        }
    }

    pub fn made(&self, g: u16) -> f64 {
        self.made.get(&g).copied().unwrap_or(0.0)
    }

    pub fn taken(&self, g: u16) -> f64 {
        self.taken.get(&g).copied().unwrap_or(0.0)
    }

    pub fn net(&self, g: u16) -> f64 {
        self.made(g) - self.taken(g)
    }
}

/// A good left over (+) or missing (−), in units a week.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Balance {
    pub today: f64,
    /// Once the works in the queue are ready.
    pub queue: f64,
    /// Once those of the order are too.
    pub order: f64,
}

impl Balance {
    fn new(today: f64, queue: f64, order: f64) -> Self {
        Self {
            today,
            queue: today + queue,
            order: today + queue + order,
        }
    }

    /// The first of the three where the good is missing, by more than `slack`.
    pub fn short_from(&self, slack: f64) -> Option<When> {
        [
            (self.today, When::Today),
            (self.queue, When::Queue),
            (self.order, When::Order),
        ]
        .into_iter()
        .find(|(x, _)| *x < -slack)
        .map(|(_, w)| w)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    Today,
    Queue,
    Order,
}

/// What is missing of a good that new plants here could make: what nobody met and, of a good that
/// comes from abroad, what is imported too.
pub fn gap(w: &Figures) -> f64 {
    match w.situation() {
        Situation::Short => w.short(),
        Situation::Abroad => w.short() + w.imports,
        Situation::Plenty | Situation::Even => 0.0,
    }
}

/// What is left over of a good today, less what is missing: what was made and not sold and what
/// the idle plants could make, less what nobody met.
fn left_over(w: &Figures) -> f64 {
    w.unsold + w.capacity.idle - w.short()
}

/// How far the queue goes towards what is missing of a good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    /// Nothing is missing.
    Nothing,
    /// The works in the queue leave a part of it.
    Part,
    /// They make it all.
    Whole,
    /// They would, but this input goes missing because of the queue.
    Starved(u16),
}

/// One good of the building, made or taken.
#[derive(Clone, Debug, PartialEq)]
pub struct GoodLine {
    pub good: u16,
    /// Units a week of one level, + made and − taken.
    pub per_level: f64,
    pub balance: Balance,
    /// Missing by less than this is nothing ([`limits::SHORT`] of what is asked for).
    pub slack: f64,
    pub situation: Situation,
    pub gap: f64,
    /// What already holds the plants that make it back, or the buyers it lacks: to be said before
    /// another is built.
    pub held: Option<Why>,
}

/// A local good in the state of the order.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalLine {
    pub good: u16,
    /// Units a week of one level, + made and − taken; zero of a good the building has no part in.
    pub per_level: f64,
    pub balance: Balance,
    /// Units a week its buyers ask for in the same three.
    pub asked: Balance,
}

impl LocalLine {
    fn at(b: &Balance, when: When) -> f64 {
        match when {
            When::Today => b.today,
            When::Queue => b.queue,
            When::Order => b.order,
        }
    }

    /// What is asked for and what the state can have of it, in units a week.
    pub fn use_of(&self, when: When) -> (f64, f64) {
        let asked = Self::at(&self.asked, when);
        (asked, (asked + Self::at(&self.balance, when)).max(0.0))
    }

    /// Units a week missing then.
    pub fn missing(&self, when: When) -> f64 {
        (-Self::at(&self.balance, when)).max(0.0)
    }

    /// Whether it is short then, by more than nothing.
    pub fn short(&self, when: When) -> bool {
        let slack = Self::at(&self.asked, when) * limits::STATE;
        Self::at(&self.balance, when) < -slack.max(1e-6)
    }
}

/// Why a state takes no work of a building, as the simulation says.
pub use bf_sim::econ::refusal::WorkRefusal as Refusal;

/// An order of `kind`, read against the country and one of its states.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub region: u32,
    pub kind: u16,
    /// The works the simulation would take now, in the order it would: fewer than asked for where
    /// the state has less room.
    pub works: Vec<Project>,
    /// Why there are fewer.
    pub refusal: Option<Refusal>,
    /// The goods the building makes, main one first, then those it takes. The local ones are in
    /// `local`, the transport and the electricity of the state always.
    pub goods: Vec<GoodLine>,
    pub cover: Cover,
    pub local: Vec<LocalLine>,
    /// Levels the transport and the electricity of the state still serve after the queue; `None`
    /// for a building that takes neither.
    pub fits: Option<i64>,
}

/// The country the orders are for, read once for as many buildings and states as are asked about.
pub struct Country<'a> {
    cat: &'a Catalogue,
    world: &'a GameWorld,
    switches: &'a Switches,
    market: &'a Market,
    index: usize,
    year: i32,
    unlocks: Unlocks<'a>,
    stopped: Option<Vec<bool>>,
    regions: Vec<&'a Region>,
    /// By local good, whether it flows across the country.
    grid: Vec<bool>,
    fade: Vec<Fixed>,
    /// What the queue changes, in all and by state.
    queue: Change,
    by_state: BTreeMap<u32, Change>,
}

impl<'a> Country<'a> {
    pub fn read(
        world: &'a GameWorld,
        index: usize,
        cat: &'a Catalogue,
        tree: Option<&'a TechTree>,
        year: i32,
        switches: &'a Switches,
    ) -> Option<Self> {
        let market = world.econ.markets.get(index)?;
        let n = world.econ.markets.len();
        let mut out = Self {
            cat,
            world,
            switches,
            market,
            index,
            year,
            unlocks: Unlocks::new(cat, year, tree, &world.research),
            stopped: switches
                .occupied_works
                .then(|| bf_sim::econ::construction::stopped(world))
                .flatten(),
            regions: (world.econ.regions.iter())
                .filter(|r| usize::from(r.market) == index)
                .collect(),
            grid: bf_sim::econ::local::national(cat, tree, &world.research, n).swap_remove(index),
            fade: bf_sim::econ::week::fade_shares(cat, tree, &world.research, n).swap_remove(index),
            queue: Change::default(),
            by_state: BTreeMap::new(),
        };
        // Private works too: their plants sell and buy in the same market.
        for p in &market.queue {
            out.count(p.region, (p.kind, p.method));
        }
        Some(out)
    }

    fn count(&mut self, region: u32, what: (u16, u8)) {
        let tfp = self.tfp(region, what.0);
        self.queue.add(self.cat, what, tfp, 1.0, &self.fade);
        let here = self.by_state.entry(region).or_default();
        here.add(self.cat, what, tfp, 1.0, &self.fade);
    }

    fn tfp(&self, region: u32, kind: u16) -> f64 {
        let r = self.world.econ.regions.get(region as usize);
        let b = self.cat.buildings.get(usize::from(kind));
        r.zip(b).map_or(0.0, |(r, b)| {
            let m = self.world.econ.markets.get(usize::from(r.market));
            bf_sim::econ::plant_tfp(r, m.unwrap_or(self.market), b).to_f64_lossy()
        })
    }

    /// Index of `g` among the goods that clear state by state here.
    fn local(&self, g: u16) -> Option<usize> {
        let li = self.cat.local.iter().position(|l| *l == g)?;
        (!self.grid.get(li).copied().unwrap_or(false)).then_some(li)
    }

    pub fn figures(&self, g: u16) -> Figures {
        let grid = self.cat.local.contains(&g) && self.local(g).is_none();
        figures(self.cat, self.market, &self.regions, g, grid)
    }

    /// How far the queue goes towards what is missing of `g`.
    pub fn cover(&self, g: u16) -> Cover {
        self.cover_of(g, &self.figures(g))
    }

    fn cover_of(&self, g: u16, w: &Figures) -> Cover {
        let gap = gap(w);
        if gap <= 0.0 {
            return Cover::Nothing;
        }
        if self.queue.net(g) < gap {
            return Cover::Part;
        }
        // The inputs of the works in the queue that make it.
        let makers = self.market.queue.iter().filter_map(|p| {
            let b = self.cat.buildings.get(usize::from(p.kind))?;
            let m = b.methods.get(usize::from(p.method))?;
            m.outputs.iter().any(|(o, _)| *o == g).then_some(m)
        });
        let inputs: std::collections::BTreeSet<u16> = makers
            .flat_map(|m| m.inputs.iter().map(|(i, _)| *i))
            .filter(|i| self.local(*i).is_none())
            .collect();
        let worst = inputs
            .into_iter()
            .filter_map(|i| {
                let w = self.figures(i);
                let b = Balance::new(left_over(&w), self.queue.net(i), 0.0);
                (b.short_from(slack(&w)) == Some(When::Queue)).then(|| {
                    let price = self.cat.goods[usize::from(i)].base_price.to_f64_lossy();
                    (i, b.queue * price)
                })
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        worst.map_or(Cover::Whole, |(i, _)| Cover::Starved(i))
    }

    /// An order of `n` levels of `kind` in `region`.
    pub fn order(&self, region: u32, kind: u16, n: usize) -> Order {
        let (works, refusal) = self.accepted(region, kind, n);
        let mut change = Change::default();
        for p in &works {
            let tfp = self.tfp(region, kind);
            change.add(self.cat, (kind, p.method), tfp, 1.0, &self.fade);
        }
        // Without a work accepted the lines are those of the plants the country has.
        let method = works.first().map_or_else(|| self.usual(kind), |p| p.method);
        let mut level = Change::default();
        let tfp = self.tfp(region, kind);
        level.add(self.cat, (kind, method), tfp, 1.0, &self.fade);
        let m = self
            .cat
            .buildings
            .get(usize::from(kind))
            .and_then(|b| b.methods.get(usize::from(method)));
        let mut listed: Vec<u16> = Vec::new();
        for (g, _) in m.iter().flat_map(|m| m.outputs.iter().chain(&m.inputs)) {
            if !listed.contains(g) {
                listed.push(*g);
            }
        }
        let (mut goods, mut local) = (Vec::new(), Vec::new());
        for g in listed {
            let per_level = level.net(g);
            if let Some(li) = self.local(g) {
                local.push(self.local_line(region, (g, li), per_level, &change));
                continue;
            }
            let w = self.figures(g);
            goods.push(GoodLine {
                good: g,
                per_level,
                balance: Balance::new(left_over(&w), self.queue.net(g), change.net(g)),
                slack: slack(&w),
                situation: w.situation(),
                gap: gap(&w),
                held: held(self.cat, &w),
            });
        }
        for (g, li) in self.infrastructure() {
            if !local.iter().any(|l| l.good == g) {
                local.push(self.local_line(region, (g, li), 0.0, &change));
            }
        }
        let main = m.and_then(|m| m.outputs.first()).map(|(g, _)| *g);
        Order {
            region,
            kind,
            cover: main.map_or(Cover::Nothing, |g| self.cover(g)),
            fits: fits(&local),
            works,
            refusal,
            goods,
            local,
        }
    }

    /// The transport, and the electricity where no grid joins the states, with their places among
    /// the local goods.
    fn infrastructure(&self) -> impl Iterator<Item = (u16, usize)> + '_ {
        INFRASTRUCTURE.iter().filter_map(|key| {
            let g = self.cat.goods.iter().position(|d| d.key == *key)? as u16;
            Some((g, self.local(g)?))
        })
    }

    fn local_line(
        &self,
        region: u32,
        (g, li): (u16, usize),
        per_level: f64,
        change: &Change,
    ) -> LocalLine {
        let queue = self.by_state.get(&region);
        let demand = (self.world.econ.regions.get(region as usize))
            .and_then(|r| r.local.get(li))
            .map_or(0.0, |l| l.demand.to_f64_lossy());
        LocalLine {
            good: g,
            per_level,
            balance: Balance::new(
                self.state_left_over(region, g, li),
                queue.map_or(0.0, |c| c.net(g)),
                change.net(g),
            ),
            asked: Balance::new(demand, queue.map_or(0.0, |c| c.taken(g)), change.taken(g)),
        }
    }

    /// The transport or the electricity a state is short of, today or once the queue is built:
    /// `first` where it is one of them, then the sooner.
    pub fn shortage(&self, region: u32, first: Option<u16>) -> Option<(When, LocalLine)> {
        let none = Change::default();
        let mut lines: Vec<LocalLine> = (self.infrastructure())
            .map(|g| self.local_line(region, g, 0.0, &none))
            .collect();
        lines.sort_by_key(|l| Some(l.good) != first);
        let when = |l: &LocalLine| {
            let of = [When::Today, When::Queue];
            of.into_iter().find(|w| l.short(*w))
        };
        let mine = lines.iter().position(|l| Some(l.good) == first);
        let at = (mine.filter(|i| when(&lines[*i]).is_some())).or_else(|| {
            let short = (0..lines.len()).filter(|i| when(&lines[*i]).is_some());
            short.min_by_key(|i| when(&lines[*i]))
        })?;
        let line = lines.swap_remove(at);
        Some((when(&line)?, line))
    }

    /// The states of the country where the local good `g` is short today; `None` of a good of the
    /// whole country.
    pub fn states_short(&self, g: u16) -> Option<Vec<u32>> {
        let li = self.local(g)?;
        let none = Change::default();
        let regions = (self.world.econ.regions.iter().enumerate())
            .filter(|(_, r)| usize::from(r.market) == self.index)
            .map(|(i, _)| i as u32);
        let short = regions.filter(|r| {
            let line = self.local_line(*r, (g, li), 0.0, &none);
            line.short(When::Today)
        });
        Some(short.collect())
    }

    /// Units a week one level of `kind` makes of its main good at the country's own productivity,
    /// with the good; `None` when it makes nothing sold.
    pub fn makes(&self, kind: u16, region: u32) -> Option<(u16, f64)> {
        let method = (self.cat.buildings.get(usize::from(kind))?.methods)
            .get(usize::from(self.usual(kind)))?;
        let (g, q) = method.outputs.first()?;
        Some((*g, q.to_f64_lossy() * self.tfp(region, kind)))
    }

    /// What holds the plants that make `g` back, to be said before another is built.
    pub fn held(&self, g: u16) -> Option<Why> {
        held(self.cat, &self.figures(g))
    }

    /// The first `n` works the simulation would take, each counting those before it, and why there
    /// are fewer.
    fn accepted(&self, region: u32, kind: u16, n: usize) -> (Vec<Project>, Option<Refusal>) {
        let state = self.switches.state_industry.then_some(StateRule {
            fixed_methods: self.switches.fixed_methods,
            wage_floor: self.switches.small_market_wage_floor,
            tractor: self.switches.tractor_pace_by_gain,
            state_levels: self.switches.state_levels_on(),
        });
        let is_stopped = |ri: usize| {
            let s = self.stopped.as_ref().and_then(|s| s.get(ri));
            s.copied().unwrap_or(false)
        };
        let ask = WorkRequest {
            market: self.index as u16,
            region,
            kind,
        };
        let mut works: Vec<Project> = Vec::new();
        while works.len() < n {
            let next = accept_one(
                self.cat,
                self.world,
                &self.unlocks,
                self.year,
                &is_stopped,
                &[],
                &works,
                &ask,
                state.as_ref(),
                self.switches.occupied_works && self.switches.occupier_works,
            );
            match next {
                Ok((p, _)) => works.push(p),
                Err(why) => return (works, Some(why)),
            }
        }
        (works, None)
    }

    /// Why the state takes no work of `kind`, where the simulation offers none.
    pub fn refusal(&self, region: u32, kind: u16) -> Refusal {
        let stopped = self.stopped.as_ref().and_then(|s| s.get(region as usize));
        let ask = WorkRequest {
            market: self.index as u16,
            region,
            kind,
        };
        let stopped = stopped.copied().unwrap_or(false);
        let econ = &self.world.econ;
        of_work(self.cat, econ, &self.unlocks, self.year, stopped, &ask, 0)
    }

    /// The method most of the country's levels of `kind` run, else the first.
    fn usual(&self, kind: u16) -> u8 {
        let mut levels: BTreeMap<u8, i64> = BTreeMap::new();
        for p in self.regions.iter().flat_map(|r| &r.plants) {
            if p.kind == kind {
                *levels.entry(p.method).or_default() += p.levels;
            }
        }
        let most = levels
            .into_iter()
            .max_by_key(|(me, n)| (*n, std::cmp::Reverse(*me)));
        most.map_or(0, |(me, _)| me)
    }

    /// [`left_over`] of the local good `g` (the `li`th) in one state: what its own idle plants
    /// could make, less what its buyers did not get.
    fn state_left_over(&self, region: u32, g: u16, li: usize) -> f64 {
        let Some(r) = self.world.econ.regions.get(region as usize) else {
            return 0.0;
        };
        let missing = r.local.get(li).map_or(0.0, |l| {
            l.demand.to_f64_lossy() * (1.0 - l.buy.to_f64_lossy()).max(0.0)
        });
        let own = capacity(self.cat, self.market, std::iter::once(r), g, |i| {
            self.cat.local.iter().position(|l| *l == i)
        });
        own.idle - missing
    }
}

fn slack(w: &Figures) -> f64 {
    w.asked * limits::SHORT
}

/// What to say of the plants there are before another is built.
fn held(cat: &Catalogue, w: &Figures) -> Option<Why> {
    w.why(cat, 1.0).filter(|y| match y {
        Why::NoWorkers(_) | Why::NoInput(..) | Why::Idle(_) | Why::Unsold | Why::NobodyAsks => true,
        Why::NobodyMakes | Why::AtLimit | Why::Dear => false,
    })
}

/// Levels the local goods still serve after the queue: the scarcest decides.
fn fits(local: &[LocalLine]) -> Option<i64> {
    local
        .iter()
        .filter(|l| l.per_level < 0.0)
        .map(|l| (l.balance.queue.max(0.0) / -l.per_level + 1e-9).floor() as i64)
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::good_situation::Capacity;
    use bf_sim::econ::Building;
    use bf_sim::econ::catalogue::Method;

    const SHIPS: u16 = 0;
    const STEEL: u16 = 1;
    const TRANSPORT: u16 = 2;

    fn yard() -> Catalogue {
        Catalogue {
            buildings: vec![Building {
                key: "yard".into(),
                methods: vec![Method {
                    outputs: vec![(SHIPS, Fixed::from_int(2))],
                    inputs: vec![(STEEL, Fixed::ONE), (TRANSPORT, Fixed::from_int(4))],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_level_makes_and_takes_at_the_productivity_of_its_state() {
        let mut c = Change::default();
        c.add(&yard(), (0, 0), 1.5, 2.0, &[]);
        assert_eq!(c.net(SHIPS), 6.0);
        assert_eq!(c.net(STEEL), -3.0);
        assert_eq!(c.net(TRANSPORT), -12.0);
        // A building or a method the catalogue lacks changes nothing.
        let before = c.clone();
        c.add(&yard(), (0, 9), 1.0, 1.0, &[]);
        c.add(&yard(), (7, 0), 1.0, 1.0, &[]);
        assert_eq!(c, before);
    }

    #[test]
    fn a_shortage_is_said_of_the_first_that_causes_it() {
        let from = |today, queue, order| Balance::new(today, queue, order).short_from(1.0);
        assert_eq!(from(-40.0, 44.0, 10.0), Some(When::Today));
        assert_eq!(from(21.0, -23.0, -5.0), Some(When::Queue));
        assert_eq!(from(30.0, -22.0, -10.0), Some(When::Order));
        assert_eq!(from(30.0, -22.0, -5.0), None);
        assert_eq!(from(0.0, -0.5, 0.0), None, "within the slack");
    }

    #[test]
    fn imports_are_missing_only_of_a_good_that_comes_from_abroad() {
        let w = |imports, used| Figures {
            asked: 100.0,
            used,
            made: 100.0 - imports,
            imports,
            capacity: Capacity {
                full: 100.0,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(gap(&w(40.0, 100.0)), 40.0);
        assert_eq!(gap(&w(10.0, 100.0)), 0.0);
        assert_eq!(gap(&w(10.0, 80.0)), 20.0);
    }

    #[test]
    fn the_scarcest_local_good_says_how_many_fit() {
        let line = |per_level, today, queue| LocalLine {
            good: TRANSPORT,
            per_level,
            balance: Balance::new(today, queue, 0.0),
            asked: Balance::default(),
        };
        assert_eq!(fits(&[]), None);
        assert_eq!(fits(&[line(3.0, 0.0, 0.0)]), None, "it makes it");
        let room = [line(-12.0, 140.0, -120.0), line(-4.0, 100.0, -80.0)];
        assert_eq!(fits(&room), Some(1));
        assert_eq!(fits(&[line(-4.0, -10.0, 0.0)]), Some(0));
    }
}
