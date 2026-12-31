//! What a change of production method comes to a year ahead, for the page of a method and the card
//! of its symbol: the goods it uses or makes, the buildings that lose by it and its owners' profit.
//! The sums are the simulation's (`econ::method_ahead`), on the world as it stands; here they are
//! gathered by good and written by the year. A screen asks ([`want`]) and finds the answer in a
//! later frame ([`given`]).

use std::sync::Arc;

use bf_sim::econ::method_ahead::{Ahead, GoodAhead, Imports, Pair, Shift, ahead, whole};
use bf_sim::econ::plant_tfp;
use bf_sim::game::{GameWorld, Rules};
use egui::{Context, Id};
use laplace_schelling::calendar::Date;

/// A good that finds less than this share of what is asked for is short.
const FULL: f64 = 0.95;
/// A price that moves less than this share of itself stays about the same.
const STILL: f64 = 0.05;
const LITTLE: f64 = 0.25;
const DOUBLE: f64 = 1.0;
/// A building whose value falls by less than this share of itself is not among the losers.
const LOSS: f64 = 0.01;
const WEEKS: f64 = 52.0;

/// The change asked about: every plant of `kind` on `method`, or only those of a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub kind: u16,
    pub method: u8,
    /// Region of the simulation.
    pub region: Option<u32>,
}

/// As things are and with the change.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Figure {
    pub still: f64,
    pub then: f64,
}

impl Figure {
    fn of(p: Pair, by: f64) -> Self {
        Self {
            still: p.still.to_f64_lossy() * by,
            then: p.then.to_f64_lossy() * by,
        }
    }

    pub fn change(self) -> f64 {
        self.then - self.still
    }

    /// The change as a share of the figure without it.
    pub fn share(self) -> f64 {
        if self.still.abs() > 1e-9 {
            self.change() / self.still.abs()
        } else {
            0.0
        }
    }
}

/// How a price moves, in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    FallsMuch,
    Falls,
    Same,
    Rises,
    RisesMuch,
    Doubles,
}

impl Move {
    pub fn of(price: Figure) -> Self {
        match price.share() {
            x if x < -LITTLE => Self::FallsMuch,
            x if x < -STILL => Self::Falls,
            x if x <= STILL => Self::Same,
            x if x <= LITTLE => Self::Rises,
            x if x <= DOUBLE => Self::RisesMuch,
            _ => Self::Doubles,
        }
    }

    /// Dearer by enough to weigh on who buys it.
    pub fn dear(self) -> bool {
        matches!(self, Self::RisesMuch | Self::Doubles)
    }
}

/// A good in a market: the whole country's or a state's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// Map state id; `None` for the whole country.
    pub state: Option<u16>,
    /// 1 is the usual price.
    pub price: Figure,
    /// Share of what is asked for that is found.
    pub met: Figure,
    /// What is left over, or missing below zero, a year.
    pub left: Figure,
}

impl Place {
    pub fn short(&self) -> bool {
        self.met.then < FULL
    }

    /// Short with the change, and shorter than without it.
    pub fn runs_short(&self) -> bool {
        self.short() && self.met.then < self.met.still - 0.01
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoodLine {
    pub good: String,
    /// Clears state by state.
    pub local: bool,
    /// More of it used and made by the plants that change, a year.
    pub used: f64,
    pub made: f64,
    /// The country, or its states from the worst to the best.
    pub places: Vec<Place>,
    /// Buildings that make it, the first as its main product.
    pub makers: Vec<u16>,
}

impl GoodLine {
    pub fn worst(&self) -> Place {
        self.places.first().copied().unwrap_or_default()
    }

    /// Markets the change leaves short.
    pub fn runs_short(&self) -> usize {
        self.places.iter().filter(|p| p.runs_short()).count()
    }

    pub fn dear(&self) -> usize {
        (self.places.iter())
            .filter(|p| Move::of(p.price).dear())
            .count()
    }

    /// The worst first: what runs short, then what gets dearer.
    fn weight(&self) -> (usize, f64) {
        (self.runs_short(), self.worst().price.share())
    }
}

/// A building that earns less with the change, a year.
#[derive(Clone, Debug, PartialEq)]
pub struct Loser {
    pub kind: u16,
    pub key: String,
    /// Sales less inputs.
    pub value: Figure,
    /// Output at the usual prices.
    pub made: Figure,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AheadView {
    pub ask: Ask,
    /// First day of the week it was read in.
    pub week: Date,
    /// Levels that would change.
    pub levels: i64,
    /// States of the country.
    pub states: usize,
    /// The worst first.
    pub goods: Vec<GoodLine>,
    /// The one that loses most first.
    pub losers: Vec<Loser>,
    /// The building's own year: owners' profit, sales less inputs, output at the usual prices, and
    /// the output lost for want of inputs.
    pub profit: Figure,
    pub value: Figure,
    pub made: Figure,
    pub lost: Figure,
}

impl AheadView {
    /// The good that runs short first, if any does.
    pub fn short(&self) -> Option<&GoodLine> {
        self.goods.iter().find(|g| g.runs_short() > 0)
    }

    /// The good that gets much dearer, if any does.
    pub fn dear(&self) -> Option<&GoodLine> {
        self.goods.iter().find(|g| g.dear() > 0)
    }

    /// What the losers lose together, a year.
    pub fn lost_elsewhere(&self) -> f64 {
        self.losers.iter().map(|l| l.value.change()).sum()
    }
}

fn week(date: Date) -> Date {
    Date::from_days(date.to_days() - date.to_days().rem_euclid(7))
}

/// `last` is kept where neither the question nor the week changed.
pub fn read(
    world: &GameWorld,
    ci: usize,
    rules: &Rules,
    date: Date,
    ask: Ask,
    last: Option<&Arc<AheadView>>,
) -> Option<Arc<AheadView>> {
    let week = week(date);
    if let Some(l) = last.filter(|l| l.ask == ask && l.week == week) {
        return Some(Arc::clone(l));
    }
    let cat = &rules.catalogue;
    let building = cat.buildings.get(usize::from(ask.kind))?;
    building.methods.get(usize::from(ask.method))?;
    let shifts = whole(world, ci, ask.region, ask.kind, ask.method);
    let read = ahead(
        cat,
        rules.tree.as_deref(),
        world,
        ci,
        &shifts,
        Imports::Spare,
        rules.switches.wage_by_scarcity,
    );
    let goods = goods(world, ci, rules, ask, &shifts, &read);
    let year = |p: Pair| Figure::of(p, WEEKS);
    let own = read.kinds.iter().find(|k| k.kind == ask.kind);
    let mut losers: Vec<Loser> = (read.kinds.iter())
        .filter(|k| k.kind != ask.kind)
        .filter_map(|k| {
            let value = year(k.value);
            (value.change() < 0.0 && value.share() < -LOSS).then(|| Loser {
                kind: k.kind,
                key: cat.buildings[usize::from(k.kind)].key.clone(),
                value,
                made: year(k.made),
            })
        })
        .collect();
    losers
        .sort_by(|a, b| (a.value.change().total_cmp(&b.value.change())).then(a.kind.cmp(&b.kind)));
    let lost = (read.uses.iter())
        .filter(|u| u.kind == ask.kind)
        .map(|u| year(u.lost))
        .fold(Figure::default(), |a, b| Figure {
            still: a.still + b.still,
            then: a.then + b.then,
        });
    let regions = world.econ.regions.iter();
    Some(Arc::new(AheadView {
        ask,
        week,
        levels: shifts.iter().map(|s| s.levels).sum(),
        states: regions.filter(|r| usize::from(r.market) == ci).count(),
        goods,
        losers,
        profit: own.map_or_else(Figure::default, |k| year(k.profit)),
        value: own.map_or_else(Figure::default, |k| year(k.value)),
        made: own.map_or_else(Figure::default, |k| year(k.made)),
        lost,
    }))
}

/// The goods the plants that change use or make, and any other the change leaves short.
fn goods(
    world: &GameWorld,
    ci: usize,
    rules: &Rules,
    ask: Ask,
    shifts: &[Shift],
    read: &Ahead,
) -> Vec<GoodLine> {
    let cat = &rules.catalogue;
    let methods = &cat.buildings[usize::from(ask.kind)].methods;
    let mut out: Vec<GoodLine> = Vec::new();
    for (g, def) in cat.goods.iter().enumerate() {
        let of = |x: &&GoodAhead| usize::from(x.good) == g;
        let base = def.base_price.to_f64_lossy().max(1e-9);
        let mut places: Vec<Place> = (read.goods.iter().filter(of))
            // A state that neither asks for it nor has it is no market.
            .filter(|x| {
                let some = |p: Pair| p.still.max(p.then).to_f64_lossy() > 0.0;
                some(x.demand) || (x.region.is_none() && some(x.supply))
            })
            .map(|x| {
                let (d, s) = (Figure::of(x.demand, WEEKS), Figure::of(x.supply, WEEKS));
                Place {
                    state: (x.region)
                        .and_then(|r| world.econ.regions.get(r as usize))
                        .map(|r| r.state),
                    price: Figure::of(x.price, 1.0 / base),
                    met: Figure::of(x.met, 1.0),
                    left: Figure {
                        still: s.still - d.still,
                        then: s.then - d.then,
                    },
                }
            })
            .collect();
        places.sort_by(|a, b| {
            (b.runs_short().cmp(&a.runs_short()))
                .then(match a.runs_short() {
                    true => a.left.then.total_cmp(&b.left.then),
                    false => b.price.share().total_cmp(&a.price.share()),
                })
                .then(a.state.cmp(&b.state))
        });
        let (mut used, mut made) = (0.0, 0.0);
        for s in shifts {
            let Some(from) = s.from.and_then(|m| methods.get(usize::from(m))) else {
                continue;
            };
            let to = &methods[usize::from(s.to)];
            let per = |list: &[(u16, laplace_schelling::Fixed)]| {
                let of = list.iter().find(|(x, _)| usize::from(*x) == g);
                of.map_or(0.0, |(_, q)| q.to_f64_lossy())
            };
            let run = pace(world, ci, rules, s) * WEEKS;
            used += (per(&to.inputs) - per(&from.inputs)) * run;
            made += (per(&to.outputs) - per(&from.outputs)) * run;
        }
        let line = GoodLine {
            good: def.key.clone(),
            local: read.goods.iter().any(|x| of(&x) && x.region.is_some()),
            used,
            made,
            places,
            makers: makers(rules, g),
        };
        let touched = used.abs() > 1e-6 || made.abs() > 1e-6;
        if !line.places.is_empty() && (touched || line.runs_short() > 0) {
            out.push(line);
        }
    }
    out.sort_by(|a, b| {
        let ((an, ap), (bn, bp)) = (a.weight(), b.weight());
        (bn > 0).cmp(&(an > 0)).then(bp.total_cmp(&ap))
    });
    out
}

/// The levels of `s` as they run today: their hands, pace and productivity.
fn pace(world: &GameWorld, ci: usize, rules: &Rules, s: &Shift) -> f64 {
    let plant = || {
        let r = world.econ.regions.get(s.region as usize)?;
        let m = world.econ.markets.get(ci)?;
        let same = |p: &&bf_sim::econ::state::Plant| p.kind == s.kind && Some(p.method) == s.from;
        let p = r.plants.iter().find(same)?;
        let b = rules.catalogue.buildings.get(usize::from(s.kind))?;
        Some((p.staffing * p.utilization * plant_tfp(r, m, b)).to_f64_lossy())
    };
    plant().unwrap_or(0.0) * s.levels as f64
}

fn makers(rules: &Rules, good: usize) -> Vec<u16> {
    let at = |main: bool| {
        (rules.catalogue.buildings.iter().enumerate()).filter_map(move |(k, b)| {
            let first = |m: &bf_sim::econ::catalogue::Method| {
                let at = m.outputs.iter().position(|(g, _)| usize::from(*g) == good);
                at.is_some_and(|at| (at == 0) == main)
            };
            b.methods.iter().any(first).then_some(k as u16)
        })
    };
    let mut out: Vec<u16> = at(true).collect();
    for k in at(false) {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

fn asked_id() -> Id {
    Id::unique("method-ahead-asked")
}

fn given_id() -> Id {
    Id::unique("method-ahead-given")
}

/// Asks the simulation for `ask`, this frame.
pub fn want(ctx: &Context, ask: Ask) {
    ctx.data_mut(|d| d.insert_temp(asked_id(), ask));
}

/// What the screens asked for since the last call.
pub fn wanted(ctx: &Context) -> Option<Ask> {
    ctx.data_mut(|d| {
        let ask = d.get_temp::<Ask>(asked_id());
        d.remove::<Ask>(asked_id());
        ask
    })
}

/// Keeps the answer for the frame's screens.
pub fn keep(ctx: &Context, view: Option<&Arc<AheadView>>) {
    ctx.data_mut(|d| match view {
        Some(v) => {
            d.insert_temp(given_id(), Arc::clone(v));
        }
        None => d.remove::<Arc<AheadView>>(given_id()),
    });
}

/// The answer to `ask`, once it is here; asks for it.
pub fn given(ctx: &Context, ask: Ask) -> Option<Arc<AheadView>> {
    want(ctx, ask);
    let v: Option<Arc<AheadView>> = ctx.data(|d| d.get_temp(given_id()));
    v.filter(|v| v.ask == ask)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn price(still: f64, then: f64) -> Move {
        Move::of(Figure { still, then })
    }

    #[test]
    fn a_price_moves_against_what_it_would_be() {
        assert_eq!(price(1.0, 1.04), Move::Same);
        assert_eq!(price(2.0, 2.4), Move::Rises);
        assert_eq!(price(1.0, 1.8), Move::RisesMuch);
        assert_eq!(price(0.5, 1.2), Move::Doubles);
        assert_eq!(price(1.0, 0.8), Move::Falls);
        assert_eq!(price(1.0, 0.6), Move::FallsMuch);
    }

    #[test]
    fn a_market_short_already_does_not_run_short() {
        let at = |still, then| Place {
            met: Figure { still, then },
            ..Place::default()
        };
        assert!(at(1.0, 0.8).runs_short());
        assert!(
            !at(0.8, 0.8).runs_short(),
            "it was short without the change"
        );
        assert!(!at(1.0, 0.97).runs_short());
    }
}
