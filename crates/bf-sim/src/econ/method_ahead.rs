//! What prices, shortages and profits come to if plants change method, or new ones open: a
//! reading for the screens, before the order is given. Nothing here moves the world.
//!
//! The country's plants run [`WEEKS`] weeks twice, as they are and with the change, by the same
//! sums as the week (`week::region_orders`, `week::clear_market`, `local::clear`): what they buy
//! and make, the price, what goes missing, and how each one eases off or picks up with what it
//! sells. The difference between the two is what the change does.
//!
//! Held still: households' and the state's purchases, staffing, the owners' own changes of
//! method, new plants, wages and the other countries. A good short in the country may be bought
//! abroad up to what the world has to spare ([`Imports::Spare`]).

use laplace_schelling::Fixed;

use super::catalogue::{Catalogue, GoodIx};
use super::power_lines::PowerWeek;
use super::supply::Contracted;
use super::week::{input_loss_share, plant_run};
use super::{fill, local, plant_tfp, scarcity};
use crate::econ::state::Plant;
use crate::game::GameWorld;
use crate::research::TechTree;

/// Weeks each reading runs: a year.
pub const WEEKS: usize = 52;

/// Levels of `kind` in a state that change method or, without `from`, open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    pub region: u32,
    pub kind: u16,
    pub from: Option<u8>,
    pub to: u8,
    pub levels: i64,
}

/// Every level of `kind` in market `mi` that does not run `to` yet, or only those of `region`.
pub fn whole(world: &GameWorld, mi: usize, region: Option<u32>, kind: u16, to: u8) -> Vec<Shift> {
    let mut out = Vec::new();
    for (ri, r) in world.econ.regions.iter().enumerate() {
        let ri = ri as u32;
        if usize::from(r.market) != mi || region.is_some_and(|x| x != ri) {
            continue;
        }
        let of = |p: &&Plant| p.kind == kind && p.method != to && p.levels > 0;
        out.extend(r.plants.iter().filter(of).map(|p| Shift {
            region: ri,
            kind,
            from: Some(p.method),
            to,
            levels: p.levels,
        }));
    }
    out
}

/// Of [`whole`], what an order moves where it reaches only the levels the state owns
/// (`industry::state_split`).
pub fn of_the_state(
    world: &GameWorld,
    mi: usize,
    region: Option<u32>,
    kind: u16,
    to: u8,
) -> Vec<Shift> {
    let mut out = Vec::new();
    for (ri, r) in world.econ.regions.iter().enumerate() {
        if usize::from(r.market) != mi || region.is_some_and(|x| x as usize != ri) {
            continue;
        }
        let own = world.industry.state_level(ri, kind);
        let split = super::industry::state_split(&r.plants, kind, own, to, |p| p.levels);
        let moves = split.into_iter().filter(|&(i, _)| r.plants[i].method != to);
        out.extend(moves.map(|(i, levels)| Shift {
            region: ri as u32,
            kind,
            from: Some(r.plants[i].method),
            to,
            levels,
        }));
    }
    out
}

/// What the other countries sell this one beyond today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Imports {
    /// Nothing: the trade of last week goes on.
    AsToday,
    /// A new shortage takes what they made and did not sell and what their idle plants could make.
    Spare,
}

/// One figure as things are and with the change, both at the end of the run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pair {
    pub still: Fixed,
    pub then: Fixed,
}

/// A good in the country or, for one that clears state by state, in a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoodAhead {
    pub good: GoodIx,
    /// `None`: the whole country.
    pub region: Option<u32>,
    pub price: Pair,
    /// Share of what is asked for that is found.
    pub met: Pair,
    pub demand: Pair,
    /// What is at hand, with what comes from abroad or from other states.
    pub supply: Pair,
}

/// What one kind of building takes of a good, and the output it loses for the lack of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub good: GoodIx,
    pub kind: u16,
    pub asked: Pair,
    /// A week, at base prices.
    pub lost: Pair,
}

/// The plants of one kind in the country, a week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KindAhead {
    pub kind: u16,
    /// Output at base prices.
    pub made: Pair,
    /// Sales less inputs, at the prices of the end.
    pub value: Pair,
    /// What of `value` stays with the owners after the wages.
    pub profit: Pair,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ahead {
    pub goods: Vec<GoodAhead>,
    pub uses: Vec<Use>,
    pub kinds: Vec<KindAhead>,
}

/// A plant as the run moves it.
#[derive(Clone, Copy)]
struct Run {
    region: usize,
    kind: u16,
    method: u8,
    /// Levels × staffing × productivity.
    capacity: Fixed,
    utilization: Fixed,
    input_ratio: Fixed,
}

/// The method's flows with the fading inputs settled: good, quantity, share of the output lost
/// without it.
struct Flows {
    inputs: Vec<(usize, Fixed, Fixed)>,
    outputs: Vec<(usize, Fixed)>,
    output_value: Fixed,
}

struct Country<'a> {
    cat: &'a Catalogue,
    world: &'a GameWorld,
    mi: usize,
    /// The country's regions, in the order of the world.
    regions: Vec<usize>,
    /// Place of a region of the world among them.
    place: Vec<Option<usize>>,
    /// By building and method.
    flows: Vec<Vec<Flows>>,
    /// Goods that clear state by state here: good and place in `Catalogue::local`.
    local: Vec<(usize, usize)>,
    national: Vec<Vec<bool>>,
    /// By good: what is asked and offered beside the plants' part.
    rest: Vec<(Fixed, Fixed)>,
    /// By local good and region of the world, the same.
    rest_local: Vec<Vec<(Fixed, Fixed)>>,
    /// By local good, what the country-wide buyers ask for.
    wide: Vec<Fixed>,
    /// By good, what the others have to spare.
    spare: Vec<Fixed>,
    /// By region of the world, how much its lack of hands raises the wages' share; empty: nowhere.
    wages: Vec<Fixed>,
}

/// The plants and the markets as a run of weeks leaves them.
type Year = (Vec<Run>, Board);

/// Prices and shares, by good for the country and by local good and region for the states.
#[derive(Clone)]
struct Board {
    price: Vec<Fixed>,
    buy: Vec<Fixed>,
    sell: Vec<Fixed>,
    demand: Vec<Fixed>,
    supply: Vec<Fixed>,
    states: Vec<Vec<State>>,
}

#[derive(Clone, Copy, Default)]
struct State {
    price: Fixed,
    buy: Fixed,
    sell: Fixed,
    demand: Fixed,
    supply: Fixed,
}

/// Reads market `mi` a year from now with `shifts` and without them. `scarce_hands` is
/// `Switches::wage_by_scarcity`: the wages of a state short of hands take more of the plants'
/// value, as the week has it. The raises conceded to strikers are left out.
pub fn ahead(
    cat: &Catalogue,
    tree: Option<&TechTree>,
    world: &GameWorld,
    mi: usize,
    shifts: &[Shift],
    imports: Imports,
    scarce_hands: bool,
) -> Ahead {
    if mi >= world.econ.markets.len() {
        return Ahead::default();
    }
    let runs = runs(cat, world, mi);
    let mut c = Country::read(cat, tree, world, mi, &runs, imports);
    if scarce_hands {
        c.wages = scarcity::factors(cat, &world.econ);
    }
    let changed = shifted(cat, world, mi, &runs, shifts);
    let still = c.year(tree, runs);
    let then = c.year(tree, changed);
    c.report(&still, &then)
}

/// The plants of market `mi` as they stand.
fn runs(cat: &Catalogue, world: &GameWorld, mi: usize) -> Vec<Run> {
    let m = &world.econ.markets[mi];
    let mut out = Vec::new();
    for (ri, r) in world.econ.regions.iter().enumerate() {
        if usize::from(r.market) != mi {
            continue;
        }
        for p in r.plants.iter().filter(|p| p.levels > 0) {
            let tfp = plant_tfp(r, m, &cat.buildings[usize::from(p.kind)]);
            out.push(Run {
                region: ri,
                kind: p.kind,
                method: p.method,
                capacity: Fixed::from_int(p.levels) * p.staffing * tfp,
                utilization: p.utilization,
                input_ratio: p.input_ratio,
            });
        }
    }
    out
}

/// `runs` after `shifts`: the levels that change keep their hands and their pace; the new ones
/// take those of their twins in the state, or run full.
fn shifted(
    cat: &Catalogue,
    world: &GameWorld,
    mi: usize,
    runs: &[Run],
    shifts: &[Shift],
) -> Vec<Run> {
    let mut out = runs.to_vec();
    for s in shifts {
        let ri = s.region as usize;
        let Some(r) = world.econ.regions.get(ri) else {
            continue;
        };
        if usize::from(r.market) != mi || s.levels <= 0 {
            continue;
        }
        let of = |p: &&Plant| p.kind == s.kind && p.levels > 0;
        let twin = match s.from {
            Some(from) => r.plants.iter().filter(of).find(|p| p.method == from),
            None => r.plants.iter().find(of),
        };
        let levels = match (s.from, twin) {
            (Some(_), None) => continue,
            (Some(_), Some(p)) => s.levels.min(p.levels),
            (None, _) => s.levels,
        };
        let tfp = plant_tfp(
            r,
            &world.econ.markets[mi],
            &cat.buildings[usize::from(s.kind)],
        );
        let one = Fixed::ONE;
        let (staffing, pace, got) = twin.map_or((one, one, one), |p| {
            (p.staffing, p.utilization, p.input_ratio)
        });
        let moved = Fixed::from_int(levels) * staffing * tfp;
        if let Some(from) = s.from
            && let Some(old) =
                (out.iter_mut()).find(|x| (x.region, x.kind, x.method) == (ri, s.kind, from))
        {
            old.capacity = (old.capacity - moved).max(Fixed::ZERO);
        }
        out.push(Run {
            region: ri,
            kind: s.kind,
            method: s.to,
            capacity: moved,
            utilization: pace,
            input_ratio: got,
        });
    }
    out.retain(|x| x.capacity > Fixed::ZERO);
    out
}

impl<'a> Country<'a> {
    fn read(
        cat: &'a Catalogue,
        tree: Option<&TechTree>,
        world: &'a GameWorld,
        mi: usize,
        runs: &[Run],
        imports: Imports,
    ) -> Self {
        let econ = &world.econ;
        let nm = econ.markets.len();
        let national = local::national(cat, tree, &world.research, nm);
        let fade = super::week::fade_shares(cat, tree, &world.research, nm).swap_remove(mi);
        let flows = (cat.buildings.iter())
            .map(|b| {
                (b.methods.iter())
                    .map(|m| Flows {
                        inputs: (m.inputs.iter())
                            .map(|&(g, q)| {
                                let q = q * m.input_share(g, &fade);
                                let lost = match m.output_value > Fixed::ZERO {
                                    true => input_loss_share(cat, m, g, q),
                                    false => Fixed::ZERO,
                                };
                                (usize::from(g), q, lost)
                            })
                            .collect(),
                        outputs: (m.outputs.iter())
                            .map(|&(g, q)| (usize::from(g), q))
                            .collect(),
                        output_value: m.output_value,
                    })
                    .collect()
            })
            .collect();
        let regions: Vec<usize> = (0..econ.regions.len())
            .filter(|&ri| usize::from(econ.regions[ri].market) == mi)
            .collect();
        let mut place = vec![None; econ.regions.len()];
        for (i, &ri) in regions.iter().enumerate() {
            place[ri] = Some(i);
        }
        let local = (cat.local.iter().enumerate())
            .filter(|(li, _)| !national[mi][*li])
            .map(|(li, &g)| (usize::from(g), li))
            .collect();
        let mut c = Self {
            cat,
            world,
            mi,
            regions,
            place,
            flows,
            local,
            national,
            rest: Vec::new(),
            rest_local: Vec::new(),
            wide: Vec::new(),
            spare: vec![Fixed::ZERO; cat.goods.len()],
            wages: Vec::new(),
        };
        c.beside_the_plants(runs);
        if imports == Imports::Spare {
            c.spare_abroad();
        }
        c
    }

    /// What crosses the border under supply contracts (`econ::supply`): it goes on as last week.
    fn contracted(&self, g: usize) -> Option<&Contracted> {
        let m = &self.world.econ.markets[self.mi];
        m.contracted.iter().find(|c| usize::from(c.good) == g)
    }

    /// Last week's free imports of `g`, or exports below zero.
    fn free_net(&self, g: usize) -> Fixed {
        let net = self.world.econ.markets[self.mi].net_import[g];
        self.contracted(g).map_or(net, |c| net - c.came + c.left)
    }

    /// Last week's demand and supply of `g` without the trade in them.
    fn at_home(&self, g: usize) -> (Fixed, Fixed) {
        let m = &self.world.econ.markets[self.mi];
        let net = self.free_net(g);
        let (left, came) = (self.contracted(g)).map_or(Default::default(), |c| (c.left, c.came));
        (
            m.demand[g] - (-net).max(Fixed::ZERO) - left,
            m.supply[g] - net.max(Fixed::ZERO) - came,
        )
    }

    /// Fills `rest`, `rest_local` and `wide`: last week's figures less the plants' part.
    fn beside_the_plants(&mut self, runs: &[Run]) {
        let econ = &self.world.econ;
        let m = &econ.markets[self.mi];
        let (demand, supply) = self.orders(runs);
        self.rest = (0..self.cat.goods.len())
            .map(|g| {
                let (asked, offered) = self.at_home(g);
                let sum = |v: &[Vec<Fixed>]| v.iter().map(|r| r[g]).sum::<Fixed>();
                (asked - sum(&demand), offered - sum(&supply))
            })
            .collect();
        for &(g, li) in &self.local {
            let mut rest = vec![(Fixed::ZERO, Fixed::ZERO); econ.regions.len()];
            let mut here = Fixed::ZERO;
            for (ri, r) in econ.regions.iter().enumerate() {
                let asked = r.local.get(li).map_or(Fixed::ZERO, |l| l.demand);
                if let Some(i) = self.place[ri] {
                    here += asked;
                    rest[ri] = ((asked - demand[i][g]).max(Fixed::ZERO), Fixed::ZERO);
                } else if !self.national[usize::from(r.market)][li] {
                    // The other countries' states, whose power may cross the border, stay as
                    // they are.
                    let abroad = &econ.markets[usize::from(r.market)];
                    let mut made = Fixed::ZERO;
                    for p in &r.plants {
                        let (_, method, scale) = plant_run(self.cat, r, abroad, p);
                        for (o, q) in &method.outputs {
                            if usize::from(*o) == g {
                                made += *q * (scale * p.input_ratio);
                            }
                        }
                    }
                    rest[ri] = (asked, made);
                }
            }
            self.rest_local.push(rest);
            self.wide.push((m.demand[g] - here).max(Fixed::ZERO));
        }
    }

    /// By tradable good, what the other countries left unsold last week and what the idle part of
    /// their plants could make.
    fn spare_abroad(&mut self) {
        let econ = &self.world.econ;
        let trades = |g: usize| self.cat.goods[g].tradable;
        for (mi, m) in econ.markets.iter().enumerate() {
            if mi == self.mi {
                continue;
            }
            for g in (0..self.cat.goods.len()).filter(|&g| trades(g)) {
                self.spare[g] += m.supply[g] * (Fixed::ONE - m.sell_ratio[g]);
            }
        }
        for r in &econ.regions {
            if usize::from(r.market) == self.mi {
                continue;
            }
            let m = &econ.markets[usize::from(r.market)];
            for p in r.plants.iter().filter(|p| p.utilization < Fixed::ONE) {
                let (_, method, scale) = plant_run(self.cat, r, m, p);
                let full = super::week::plant_capacity(self.cat, r, m, p);
                let idle = (full - scale) * p.input_ratio;
                for (g, q) in &method.outputs {
                    if trades(usize::from(*g)) {
                        self.spare[usize::from(*g)] += *q * idle;
                    }
                }
            }
        }
    }

    /// What the plants of each region ask for and make this week.
    fn orders(&self, runs: &[Run]) -> (Vec<Vec<Fixed>>, Vec<Vec<Fixed>>) {
        let none = vec![vec![Fixed::ZERO; self.cat.goods.len()]; self.regions.len()];
        let (mut demand, mut supply) = (none.clone(), none);
        for x in runs {
            let Some(i) = self.place[x.region] else {
                continue;
            };
            let f = self.flows(x);
            let scale = x.capacity * x.utilization;
            for (g, q, _) in &f.inputs {
                demand[i][*g] += *q * scale;
            }
            for (g, q) in &f.outputs {
                supply[i][*g] += *q * (scale * x.input_ratio);
            }
        }
        (demand, supply)
    }

    fn flows(&self, x: &Run) -> &Flows {
        &self.flows[usize::from(x.kind)][usize::from(x.method)]
    }

    /// The figures of today.
    fn board(&self) -> Board {
        let m = &self.world.econ.markets[self.mi];
        let state = |ri: usize, g: usize, li: usize| {
            let l = self.world.econ.regions[ri].local.get(li);
            State {
                price: l.map_or(self.cat.goods[g].base_price, |l| l.price),
                buy: l.map_or(Fixed::ONE, |l| l.buy),
                sell: l.map_or(Fixed::ONE, |l| l.sell),
                demand: l.map_or(Fixed::ZERO, |l| l.demand),
                supply: Fixed::ZERO,
            }
        };
        Board {
            price: m.price.clone(),
            buy: m.buy_ratio.clone(),
            sell: m.sell_ratio.clone(),
            demand: m.demand.clone(),
            supply: m.supply.clone(),
            states: (self.local.iter())
                .map(|&(g, li)| self.regions.iter().map(|&ri| state(ri, g, li)).collect())
                .collect(),
        }
    }

    /// The plants after [`WEEKS`] weeks, and the figures of the last.
    fn year(&self, tree: Option<&TechTree>, mut runs: Vec<Run>) -> Year {
        let mut b = self.board();
        let mut power = PowerWeek::new(self.cat, tree, self.world);
        for _ in 0..WEEKS {
            let (demand, supply) = self.orders(&runs);
            self.clear(&mut b, &demand, &supply);
            for k in 0..self.local.len() {
                self.clear_states(&mut b, k, &demand, &supply, power.as_mut());
            }
            for x in &mut runs {
                self.settle(x, &b);
            }
        }
        (runs, b)
    }

    /// The country-wide goods, as `week::clear_market` does.
    fn clear(&self, b: &mut Board, demand: &[Vec<Fixed>], supply: &[Vec<Fixed>]) {
        for (g, def) in self.cat.goods.iter().enumerate() {
            if self.local.iter().any(|l| l.0 == g) {
                continue;
            }
            let (asked, offered) = self.rest[g];
            let own_d = (asked + demand.iter().map(|r| r[g]).sum::<Fixed>()).max(Fixed::ZERO);
            let own_s = (offered + supply.iter().map(|r| r[g]).sum::<Fixed>()).max(Fixed::ZERO);
            let net = self.net_import(g, own_d - own_s);
            let x = super::week::close_good(own_s, own_d, net, self.contracted(g));
            b.buy[g] = x.buy_ratio;
            b.sell[g] = fill(x.traded, x.supply);
            b.demand[g] = x.demand;
            b.supply[g] = x.supply;
            b.price[g] =
                super::week::PRICES.next(b.price[g], def.base_price, x.supply, x.demand, || {
                    x.tension()
                });
        }
    }

    /// Free imports (positive) or exports of `g` where the country lacks `gap` of its own: last week's,
    /// moved by what the gap grew or shrank.
    fn net_import(&self, g: usize, gap: Fixed) -> Fixed {
        let net = self.free_net(g);
        if self.spare[g] <= Fixed::ZERO {
            return net;
        }
        let (asked, offered) = self.at_home(g);
        let more = gap - (asked - offered);
        if more >= Fixed::ZERO {
            net + more.min((-net).max(Fixed::ZERO) + self.spare[g])
        } else {
            net + more.max(-net.max(Fixed::ZERO))
        }
    }

    /// The local good `k`, as `local::clear` does.
    fn clear_states(
        &self,
        b: &mut Board,
        k: usize,
        demand: &[Vec<Fixed>],
        supply: &[Vec<Fixed>],
        power: Option<&mut PowerWeek<'_>>,
    ) {
        let (g, li) = self.local[k];
        let econ = &self.world.econ;
        let nr = econ.regions.len();
        let mut flows = self.rest_local[k].clone();
        for (i, &ri) in self.regions.iter().enumerate() {
            flows[ri].0 += demand[i][g];
            flows[ri].1 += supply[i][g];
        }
        let surplus: Vec<Fixed> = (flows.iter())
            .map(|(d, s)| (*s - *d).max(Fixed::ZERO))
            .collect();
        let deficit: Vec<Fixed> = (flows.iter())
            .map(|(d, s)| (*d - *s).max(Fixed::ZERO))
            .collect();
        let skip = |ri: usize| self.national[usize::from(econ.regions[ri].market)][li];
        let moves = match power.filter(|p| p.local_index() == li) {
            Some(p) => p.moves(&surplus, &deficit),
            None => local::neighbour_moves(econ, skip, &surplus, &deficit),
        };
        let mut given = vec![Fixed::ZERO; nr];
        let mut received = vec![Fixed::ZERO; nr];
        for m in &moves {
            given[m.from as usize] += m.sent;
            received[m.to as usize] += m.arrives;
        }
        let left_all: Fixed = (self.regions.iter())
            .map(|&ri| surplus[ri] - given[ri])
            .sum();
        let sold_wide = fill(self.wide[k], left_all);
        let base = self.cat.goods[g].base_price;
        for (i, &ri) in self.regions.iter().enumerate() {
            let (d, s) = flows[ri];
            let own = d.min(s);
            let unmet = deficit[ri] - received[ri];
            let left = surplus[ri] - given[ri];
            let at_hand = s + received[ri];
            let was = b.states[k][i].price;
            b.states[k][i] = State {
                price: local::PRICES.next(was, base, at_hand, d, || {
                    (unmet - left) / d.min(at_hand).max(Fixed::EPSILON)
                }),
                buy: fill(own + received[ri], d),
                sell: fill(own + given[ri] + left * sold_wide, s),
                demand: d,
                supply: at_hand,
            };
        }
    }

    /// Price, share bought and share sold of `g` where the plant stands.
    fn seen(&self, b: &Board, region: usize, g: usize) -> (Fixed, Fixed, Fixed) {
        let k = self.local.iter().position(|l| l.0 == g);
        match k.zip(self.place[region]) {
            Some((k, i)) => {
                let s = &b.states[k][i];
                (s.price, s.buy, s.sell)
            }
            None => (b.price[g], b.buy[g], b.sell[g]),
        }
    }

    /// The plant's inputs found and its pace after the week, as `week::settle_region` does.
    fn settle(&self, x: &mut Run, b: &Board) {
        let f = self.flows(x);
        let mut lost = Fixed::ZERO;
        for (g, _, share) in &f.inputs {
            lost += *share * (Fixed::ONE - self.seen(b, x.region, *g).1);
        }
        let sold = |g: usize| self.seen(b, x.region, g).2;
        let fades = |g: usize| self.cat.fades.get(g).copied().unwrap_or(false);
        let sold = match f.outputs.first() {
            None => Fixed::ONE,
            Some((g, _)) if fades(*g) && f.outputs.len() > 1 => {
                let all = f.outputs.iter().map(|(g, _)| sold(*g));
                all.max().unwrap_or(Fixed::ONE)
            }
            Some((g, _)) => sold(*g),
        };
        x.input_ratio = (Fixed::ONE - lost).max(Fixed::ZERO);
        x.utilization = super::week::next_pace(x.utilization, sold);
    }

    fn report(&self, still: &Year, then: &Year) -> Ahead {
        let pair = |f: &dyn Fn(&Year) -> Fixed| Pair {
            still: f(still),
            then: f(then),
        };
        let mut goods = Vec::new();
        for g in 0..self.cat.goods.len() {
            if let Some(k) = self.local.iter().position(|l| l.0 == g) {
                for (i, &ri) in self.regions.iter().enumerate() {
                    goods.push(GoodAhead {
                        good: g as GoodIx,
                        region: Some(ri as u32),
                        price: pair(&|x| x.1.states[k][i].price),
                        met: pair(&|x| x.1.states[k][i].buy),
                        demand: pair(&|x| x.1.states[k][i].demand),
                        supply: pair(&|x| x.1.states[k][i].supply),
                    });
                }
            } else {
                goods.push(GoodAhead {
                    good: g as GoodIx,
                    region: None,
                    price: pair(&|x| x.1.price[g]),
                    met: pair(&|x| x.1.buy[g]),
                    demand: pair(&|x| x.1.demand[g]),
                    supply: pair(&|x| x.1.supply[g]),
                });
            }
        }
        let (a, b) = (self.plants(still), self.plants(then));
        let mut kinds = Vec::new();
        let mut uses = Vec::new();
        let made = |x: &[Fixed; 3]| x.iter().any(|v| *v != Fixed::ZERO);
        for kind in 0..self.cat.buildings.len() {
            let (p, q) = (&a.0[kind], &b.0[kind]);
            if made(p) || made(q) {
                let at = |i: usize| Pair {
                    still: p[i],
                    then: q[i],
                };
                kinds.push(KindAhead {
                    kind: kind as u16,
                    made: at(0),
                    value: at(1),
                    profit: at(2),
                });
            }
            for g in 0..self.cat.goods.len() {
                let (p, q) = (a.1[kind][g], b.1[kind][g]);
                if p.0 > Fixed::ZERO || q.0 > Fixed::ZERO {
                    uses.push(Use {
                        good: g as GoodIx,
                        kind: kind as u16,
                        asked: Pair {
                            still: p.0,
                            then: q.0,
                        },
                        lost: Pair {
                            still: p.1,
                            then: q.1,
                        },
                    });
                }
            }
        }
        Ahead { goods, uses, kinds }
    }

    /// By kind: output, value added and owners' profit; and by kind and good, what is asked for
    /// and the output lost for the lack of it.
    #[allow(clippy::type_complexity)]
    fn plants(&self, (runs, b): &Year) -> (Vec<[Fixed; 3]>, Vec<Vec<(Fixed, Fixed)>>) {
        let nk = self.cat.buildings.len();
        let none = (Fixed::ZERO, Fixed::ZERO);
        let mut kinds = vec![[Fixed::ZERO; 3]; nk];
        let mut uses = vec![vec![none; self.cat.goods.len()]; nk];
        for x in runs {
            let (k, f) = (usize::from(x.kind), self.flows(x));
            let scale = x.capacity * x.utilization;
            let mut value = Fixed::ZERO;
            for (g, q, share) in &f.inputs {
                let (price, buy, _) = self.seen(b, x.region, *g);
                let asked = *q * scale;
                value -= asked * buy * price;
                uses[k][*g].0 += asked;
                uses[k][*g].1 += f.output_value * scale * (*share * (Fixed::ONE - buy));
            }
            for (g, q) in &f.outputs {
                let made = *q * (scale * x.input_ratio);
                let (price, _, sell) = self.seen(b, x.region, *g);
                kinds[k][0] += made * self.cat.goods[*g].base_price;
                value += made * sell * price;
            }
            let building = &self.cat.buildings[k];
            let wages = match building.public || building.informal {
                true => value.max(Fixed::ZERO),
                false => {
                    let factor = self.wages.get(x.region).copied().unwrap_or(Fixed::ONE);
                    value.max(Fixed::ZERO) * scarcity::labor_share(building.labor_share, factor)
                }
            };
            kinds[k][1] += value;
            kinds[k][2] += value - wages;
        }
        (kinds, uses)
    }
}
