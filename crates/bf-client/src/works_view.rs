//! The works' queue of the player's country (D8, `docs/state.pt-BR.md`), for the government's
//! works tab: each public work in the order the points go to it, with its progress, the weeks
//! left by the order of the queue and last week's points (`works_forecast`) and the money still
//! to pay (`bf_sim::econ::levers::works`); the
//! private works of the same queue, read only (owner's decision O2: the government has no hand
//! on them, but they take points from the same builders); what holds the whole queue back; and
//! what the state could put in the queue, building by building and region by region, with its
//! cost and the levels the region has already (`levers::buildable`).
//!
//! The order the player fixed shows at once: the simulation puts its queue in it only when the
//! week delivers the points, so the view puts a copy in it first. Read once a week and when the
//! queue or its order changes; what the state could put in the queue, once a month and when the
//! works in the queue are others.

use std::sync::Arc;

use bf_sim::econ::Catalogue;
use bf_sim::econ::construction::{MIN_WEEKS, Slow, Waiting, holders, stopped as held_by_others};
use bf_sim::econ::levers::{Bottleneck, WorkKey};
use bf_sim::game::{GameWorld, Switches};
use bf_sim::research::TechTree;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::lines_view::LinesView;
use crate::works_forecast::{Forecast, Trade};

/// One public work of the queue.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkRow {
    pub key: WorkKey,
    /// Building key (`building-<key>` in the Fluent files).
    pub building: String,
    /// Map state id of the region (1-based, `World::states[id - 1]`).
    pub state: u16,
    /// Public category (`econ::public::INFRASTRUCTURE`…), when the state builds this building.
    pub category: Option<usize>,
    pub progress: f64,
    /// Construction points delivered, and all it takes.
    pub points: (f64, f64),
    /// Weeks left, with the works before it taking their points first; `None` past
    /// `works_forecast::HORIZON` and for a work that waits.
    pub weeks: Option<i64>,
    /// Weeks left once the bottleneck clears, at the full weekly share.
    pub weeks_full: i64,
    /// What the points still missing cost at today's price of construction.
    pub cost_left: f64,
    /// Placed by the government's order rather than by arrival.
    pub fixed: bool,
    /// The region is held by an enemy (switch `occupied_works`): the work waits, taking no
    /// points, until it comes back.
    pub stopped: bool,
}

/// A private work of the queue: an investor's, shown and not touched.
#[derive(Clone, Debug, PartialEq)]
pub struct PrivateRow {
    pub building: String,
    pub state: u16,
    pub progress: f64,
    /// As [`WorkRow::weeks`].
    pub weeks: Option<i64>,
    /// As [`WorkRow::stopped`].
    pub stopped: bool,
}

/// A building the state may ask for in one region.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildOption {
    pub region: u32,
    pub state: u16,
    pub cost: f64,
    /// Construction points it takes.
    pub points: f64,
    /// Levels of the building the region has already.
    pub levels: i64,
    /// Levels of it already in the queue there.
    pub queued: i64,
}

/// A building the state may ask for, with the regions that may take it, cheapest first.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildKind {
    pub kind: u16,
    pub building: String,
    /// Sector (`economy::BUILDING_GROUPS` index), for the list by sector.
    pub group: u8,
    pub category: Option<usize>,
    pub regions: Vec<BuildOption>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorksView {
    /// Month read in.
    pub month: (i32, u8),
    pub rows: Vec<WorkRow>,
    /// Works asked for (`AddWork`) that enter the queue at the next day's tick
    /// (`monthly::WorkRequests`): shown at once, even paused.
    pub asked: Vec<AskedRow>,
    pub private: Vec<PrivateRow>,
    /// What holds the whole queue back this week, how tight (0–1, `WorkLine::met`), and with
    /// `Cash` the money the treasury lacks to pay in full again.
    pub bottleneck: Bottleneck,
    pub met: f64,
    pub short: Option<f64>,
    /// Share of the points the queue asked for that it got last week, 0–1.
    pub pace: f64,
    /// The dates of the queue, and of a work put at its end ([`Self::new_weeks`]).
    pub forecast: Forecast,
    /// Last week's construction points, for the next reading in the same week.
    pub trade: Trade,
    /// Buildings the state could ask for, by name of the building key.
    pub buildable: Arc<Vec<BuildKind>>,
    /// Factories the state could order as its own (`Switches::state_industry`, E0 to E4);
    /// empty with the rule off.
    pub factories: Arc<Vec<BuildKind>>,
    /// What the two lists were read from.
    offered: Offered,
    /// The government fixed the order (D8).
    pub ordered: bool,
    /// What the view was read from.
    pub signature: Signature,
    /// The power lines; `None` with `power_lines` off.
    pub lines: Option<LinesView>,
}

impl WorksView {
    /// Money the public works still need, at today's price of construction.
    pub fn cost_left(&self) -> f64 {
        self.rows.iter().map(|r| r.cost_left).sum()
    }

    /// Weeks a work of `points` asked for now would take, at the end of the queue; `None` past
    /// `works_forecast::HORIZON`.
    pub fn new_weeks(&self, points: f64) -> Option<i64> {
        self.forecast.new_work(points)
    }
}

/// The points left in the queue and its length, those of the order, of the land held, of the
/// works asked for, and those of the power lines (`lines_view::signature`).
pub type Signature = ((i64, usize), usize, usize, usize, (usize, usize));

/// The month, the land held, the works asked for and those in the queue, whatever their order.
type Offered = ((i32, u8), usize, usize, usize, u64);

fn offered(world: &GameWorld, ci: usize, date: Date) -> Offered {
    let queue = world.econ.markets.get(ci).map_or(&[][..], |m| &m.queue);
    // Which works, not in which order.
    let works = queue.iter().fold(0u64, |sum, p| {
        let work = (u64::from(p.region) << 16) | u64::from(p.kind);
        sum.wrapping_add(
            (work + 1)
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left(29),
        )
    });
    (
        (date.year, date.month),
        world.war.fighting.control.len(),
        world.levers.requests.len(),
        queue.len(),
        works,
    )
}

/// A change reads the view again: each week's points leave fewer in the queue.
pub fn signature(world: &GameWorld, ci: usize) -> Signature {
    let queue = world.econ.markets.get(ci).map_or(&[][..], |m| &m.queue);
    let left = (queue.iter()).fold(0i64, |sum, p| sum.wrapping_add(p.left.raw()));
    (
        (left, queue.len()),
        world.levers.order(ci).map_or(0, <[WorkKey]>::len),
        world.war.fighting.control.len(),
        world.levers.requests.len(),
        crate::lines_view::signature(world, ci),
    )
}

/// A work asked for that has not entered the queue yet.
#[derive(Clone, Debug, PartialEq)]
pub struct AskedRow {
    pub building: String,
    pub state: u16,
}

/// Weeks to finish `left` of `points` at `pace` of the full weekly share.
pub fn weeks_at(points: Fixed, left: Fixed, pace: f64) -> i64 {
    let full = points.to_f64_lossy() / MIN_WEEKS as f64;
    if full <= 0.0 {
        return 0;
    }
    (left.to_f64_lossy() / (full * pace.max(0.01)))
        .ceil()
        .max(1.0) as i64
}

/// `last`: the view before, for what is not read again; `trade`: that of the last reading, kept
/// when the view is not.
#[allow(clippy::too_many_arguments)]
pub fn read(
    world: &GameWorld,
    tag: &str,
    cat: &Catalogue,
    tree: Option<&TechTree>,
    date: Date,
    switches: &Switches,
    slow: Slow<'_>,
    last: Option<&WorksView>,
    trade: Option<Trade>,
) -> Option<WorksView> {
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)?;
    // A work waits on land the country does not hold: its own the enemy holds, or (OC1, the
    // occupier's works) foreign land it no longer holds.
    let stopped =
        |region: u32| {
            switches.occupied_works
                && world.econ.regions.get(region as usize).is_some_and(|r| {
                    usize::from(world.war.fighting.controller(region, r.market)) != ci
                })
        };
    let order = world.levers.order(ci);
    let mut ordered = world.econ.markets.get(ci)?.clone();
    if let Some(order) = order {
        bf_sim::econ::levers::order_queue(&mut ordered, order);
    }
    let m = &ordered;
    let held = (switches.occupied_works && !switches.occupier_works)
        .then(|| held_by_others(world))
        .flatten();
    let by = (switches.occupied_works && switches.occupier_works)
        .then(|| holders(world))
        .flatten();
    let waiting = Waiting {
        stopped: held.as_deref(),
        holders: by.as_deref().map(|h| (h, ci as u16)),
        slow,
    };
    let building = |kind: u16| {
        cat.buildings
            .get(usize::from(kind))
            .map_or_else(String::new, |b| b.key.clone())
    };
    let state_of = |region: u32| {
        world
            .econ
            .regions
            .get(region as usize)
            .map_or(0, |r| r.state)
    };
    let construction = cat.construction.map(usize::from);
    let price = construction
        .and_then(|g| m.price.get(g))
        .map_or(0.0, |p| p.to_f64_lossy());
    let lines = bf_sim::econ::levers::works(cat, m, order, slow);
    let first = lines.first().copied();
    let pace = first.map_or_else(
        || {
            construction
                .and_then(|g| m.buy_ratio.get(g))
                .map_or(1.0, |r| r.to_f64_lossy())
        },
        |w| w.pace,
    );
    let trade = construction.map_or_else(Trade::default, |g| Trade::read(m, g, waiting, trade));
    let forecast = Forecast::of(&m.queue, trade, waiting);
    let dated = || m.queue.iter().zip(forecast.weeks.iter().copied());
    // The lines are the public works, in the order of the queue.
    let rows = lines
        .into_iter()
        .zip(dated().filter(|(p, _)| p.public))
        .map(|(w, (p, weeks))| {
            let (left, points) = (p.left.to_f64_lossy(), p.points.to_f64_lossy());
            (w, left, points, weeks)
        })
        .map(|(w, left, points, weeks)| WorkRow {
            key: w.key,
            building: building(w.key.kind),
            state: state_of(w.key.region),
            category: w.category,
            progress: w.progress,
            points: (points - left, points),
            weeks,
            weeks_full: w.weeks_full,
            cost_left: left * price,
            fixed: w.fixed,
            stopped: stopped(w.key.region),
        })
        .collect();
    let private = dated()
        .filter(|(p, _)| !p.public)
        .map(|(p, weeks)| PrivateRow {
            building: building(p.kind),
            state: state_of(p.region),
            progress: if p.points > Fixed::ZERO {
                1.0 - p.left.to_f64_lossy() / p.points.to_f64_lossy()
            } else {
                1.0
            },
            weeks,
            stopped: stopped(p.region),
        })
        .collect();
    let asks = || {
        world
            .levers
            .requests
            .iter()
            .filter(|q| usize::from(q.market) == ci)
    };
    let queued = |region: u32, kind: u16| {
        (m.queue
            .iter()
            .filter(|p| p.region == region && p.kind == kind)
            .count()
            + asks()
                .filter(|q| q.region == region && q.kind == kind)
                .count()) as i64
    };
    let levels = |region: u32, kind: u16| {
        world
            .econ
            .regions
            .get(region as usize)
            .and_then(|r| r.plants.iter().find(|p| p.kind == kind))
            .map_or(0, |p| p.levels)
    };
    let kinds_public = bf_sim::econ::public::PublicKinds::new(cat);
    let gather = |source: Vec<(u32, Vec<(u16, Fixed)>)>| {
        let mut buildable: Vec<BuildKind> = Vec::new();
        for (region, kinds) in source {
            // The simulation starts no work there.
            if stopped(region) {
                continue;
            }
            for (kind, cost) in kinds {
                let option = BuildOption {
                    region,
                    state: state_of(region),
                    cost: cost.to_f64_lossy(),
                    points: if price > 0.0 {
                        cost.to_f64_lossy() / price
                    } else {
                        0.0
                    },
                    levels: levels(region, kind),
                    queued: queued(region, kind),
                };
                match buildable.iter_mut().find(|b| b.kind == kind) {
                    Some(b) => b.regions.push(option),
                    None => buildable.push(BuildKind {
                        kind,
                        building: building(kind),
                        group: cat
                            .buildings
                            .get(usize::from(kind))
                            .map_or(0, |b| b.group_ix),
                        category: kinds_public.category_of(usize::from(kind)),
                        regions: vec![option],
                    }),
                }
            }
        }
        for b in &mut buildable {
            b.regions.sort_by(|a, b| {
                a.cost
                    .partial_cmp(&b.cost)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.region.cmp(&b.region))
            });
        }
        buildable
    };
    let offer = offered(world, ci, date);
    let read_lists = || {
        let mut source = bf_sim::econ::levers::buildable(cat, world, tree, date.year, ci);
        // What an order also accepts on the foreign land the country holds (OC1).
        if switches.occupier_works {
            source.extend(bf_sim::econ::occupier::buildable(
                cat, world, tree, date.year, ci,
            ));
        }
        let mut buildable = gather(source);
        let mut factories = if switches.state_industry {
            gather(bf_sim::econ::levers::state_buildable(
                cat, world, tree, date.year, ci,
            ))
        } else {
            Vec::new()
        };
        factories.sort_by(|a, b| a.building.cmp(&b.building));
        buildable.sort_by_key(|b| (b.category.unwrap_or(usize::MAX), b.kind));
        (Arc::new(buildable), Arc::new(factories))
    };
    let (buildable, factories) = match last.filter(|v| v.offered == offer) {
        Some(v) => (Arc::clone(&v.buildable), Arc::clone(&v.factories)),
        None => read_lists(),
    };
    let asked = asks()
        .map(|q| AskedRow {
            building: building(q.kind),
            state: state_of(q.region),
        })
        .collect();
    Some(WorksView {
        month: (date.year, date.month),
        rows,
        asked,
        private,
        bottleneck: first.map_or(Bottleneck::None, |w| w.bottleneck),
        met: first.map_or(1.0, |w| w.met),
        short: first.and_then(|w| w.short),
        pace,
        forecast,
        trade,
        buildable,
        factories,
        offered: offer,
        lines: crate::lines_view::read(world, ci, cat, tree, pace),
        ordered: order.is_some(),
        signature: signature(world, ci),
    })
}
