//! The power lines of the player's works (`screens::works_lines`): those going up, and those that
//! would bring power to a state that lacks it, as the country's own rule weighs them
//! (`bf_sim::econ::line_works::prospects`).

use bf_sim::econ::catalogue::Catalogue;
use bf_sim::econ::line_works::{Offer, Short, order, prospects};
use bf_sim::econ::power_lines::{LineWork, PowerLinesRules, hands};
use bf_sim::game::GameWorld;
use bf_sim::research::TechTree;

use crate::works_view::weeks_at;

/// The two ends of a line, by region, the lower index first: the name of its border.
pub type Border = (u32, u32);

/// A line going up, or asked for today, which begins the next day.
#[derive(Clone, Debug, PartialEq)]
pub struct LineRow {
    pub border: Border,
    /// The map states it brings power from and to.
    pub from: u16,
    pub to: u16,
    /// Key of its class (`kv110`), and its circuits.
    pub class: String,
    pub circuits: u16,
    pub km: i64,
    /// What it will bring, MWh a week.
    pub brings: f64,
    /// Asked for today: nothing of it is up.
    pub asked: bool,
    /// The government pays it, and the player may give it up; else the investment fund.
    pub public: bool,
    pub progress: f64,
    pub weeks: i64,
    /// What is still to pay and what giving it up throws away, at today's price of construction.
    pub cost_left: f64,
    pub paid: f64,
    /// It waits: its two ends are in different hands.
    pub stopped: bool,
    /// It adds to a line that is up, or takes its place.
    pub reinforces: bool,
}

/// A line the player could ask for.
#[derive(Clone, Debug, PartialEq)]
pub struct LineOffer {
    pub border: Border,
    pub from: u16,
    pub to: u16,
    /// Index of its class, to order it, and its key.
    pub class: u8,
    pub key: String,
    pub circuits: u16,
    pub km: i64,
    /// What it brings a week, net of what is lost on the way, MWh.
    pub brings: f64,
    /// What the state will lack a week once the works into it are up, MWh: the demand unmet, and
    /// what waits for power to change method, which is no demand yet.
    pub unmet: f64,
    pub waiting: f64,
    /// The demand left unmet there last week, before any work.
    pub today: f64,
    /// Another line on its way into the same state.
    pub also: Option<Also>,
    /// Share of the power lost on the way.
    pub lost: f64,
    pub cost: f64,
    /// What it returns in a year over its cost.
    pub pays: f64,
    /// Weeks to string it, from the day it begins.
    pub weeks: i64,
    /// What power plants that make as much there cost.
    pub plant: Option<f64>,
    /// It adds circuits to a line that is up, or takes its place.
    pub reinforces: bool,
}

/// Another line into the state an offer would serve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Also {
    pub weeks: i64,
    /// Going up, and so already out of what the state lacks; one asked for today is not yet.
    pub counted: bool,
}

impl LineOffer {
    pub fn lack(&self) -> f64 {
        self.unmet + self.waiting
    }

    /// The works on their way into the state take from what it lacks already.
    pub fn after_works(&self) -> bool {
        self.also.is_some_and(|a| a.counted) || self.unmet + 5.0 < self.today
    }

    /// The line's cost over that of plants for the same power.
    pub fn over_plant(&self) -> Option<f64> {
        self.plant.filter(|p| *p > 0.0).map(|p| self.cost / p)
    }
}

/// Why no line is offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nothing {
    /// The country knows no line yet.
    Unknown,
    /// No state lacks power.
    Served,
    /// The states that lack it have no neighbour with power to spare and room for a line.
    NoSpare,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinesView {
    /// Those asked for today first.
    pub going_up: Vec<LineRow>,
    /// For each state that lacks power, the line that pays best; the best paid first.
    pub offers: Vec<LineOffer>,
    /// The best line of every border that has one, for the choice on the map.
    pub all: Vec<LineOffer>,
    /// The map states that lack power.
    pub short: Vec<u16>,
    /// Why there is none.
    pub nothing: Option<Nothing>,
    /// The technology that opens the first line.
    pub tech: String,
}

/// The lines going up and asked for in country `ci`: a change reads the view again within the
/// month.
pub fn signature(world: &GameWorld, ci: usize) -> (usize, usize) {
    let of = |region: u32| {
        (world.econ.regions.get(region as usize)).is_some_and(|r| usize::from(r.market) == ci)
    };
    let lines = &world.power_lines;
    (
        lines.works.iter().filter(|w| of(w.a)).count(),
        (lines.requests.iter())
            .filter(|q| usize::from(q.market) == ci)
            .count(),
    )
}

pub fn read(
    world: &GameWorld,
    ci: usize,
    cat: &Catalogue,
    tree: Option<&TechTree>,
    pace: f64,
) -> Option<LinesView> {
    let rules = cat.power_lines.as_deref()?;
    let found = prospects(cat, tree, world, ci)?;
    let price = (world.econ.markets.get(ci)?.price)
        .get(usize::from(cat.construction?))?
        .to_f64_lossy();
    let state = |region: u32| world.econ.regions[region as usize].state;
    let row = |w: &LineWork, asked: bool, stopped: bool| {
        let (points, left) = (w.points.to_f64_lossy(), w.left.to_f64_lossy());
        let (from, to) = (state(if w.to == w.a { w.b } else { w.a }), state(w.to));
        LineRow {
            border: (w.a, w.b),
            from,
            to,
            class: rules.classes[usize::from(w.class)].key.clone(),
            circuits: w.circuits,
            km: rules.km(from, to).unwrap_or(0),
            brings: w.load.to_f64_lossy(),
            asked,
            public: w.public,
            progress: if points > 0.0 {
                1.0 - left / points
            } else {
                1.0
            },
            weeks: weeks_at(w.points, w.left, pace),
            cost_left: left * price,
            paid: (points - left) * price,
            stopped,
            reinforces: is_up(world, (w.a, w.b)),
        }
    };
    let requests = || (world.power_lines.requests.iter()).filter(|q| usize::from(q.market) == ci);
    let works = &world.power_lines.works;
    let going_up: Vec<LineRow> = (requests().filter_map(|q| order(cat, tree, world, q).ok()))
        .map(|w| row(&w, true, false))
        .chain(
            (works.iter().zip(hands(world, works)))
                .filter(|(w, _)| usize::from(world.econ.regions[w.a as usize].market) == ci)
                .map(|(w, hand)| row(w, false, hand.is_none())),
        )
        .collect();
    let asked: Vec<Border> = requests().map(|q| (q.a, q.b)).collect();
    let written = |o: &Offer| {
        let to = o.work.to as usize;
        let short = found.short.iter().find(|s| s.region == to);
        let mut out = offer(world, rules, o, (price, pace), short);
        // The first of the others that is ready.
        out.also = (going_up.iter())
            .filter(|r| r.to == out.to && r.border != out.border && !r.stopped)
            .map(|r| Also {
                weeks: r.weeks,
                counted: !r.asked,
            })
            .min_by_key(|a| a.weeks);
        out
    };
    let offers: Vec<LineOffer> = (best_by_state(&found.offers, &asked).into_iter())
        .map(written)
        .collect();
    let all = (best_by_border(&found.offers, &asked).into_iter())
        .map(written)
        .collect();
    let nothing = if !found.knows {
        Some(Nothing::Unknown)
    } else if found.short.is_empty() {
        Some(Nothing::Served)
    } else if offers.is_empty() && asked.is_empty() {
        Some(Nothing::NoSpare)
    } else {
        None
    };
    Some(LinesView {
        going_up,
        offers,
        all,
        short: found.short.iter().map(|s| state(s.region as u32)).collect(),
        nothing,
        tech: rules
            .classes
            .first()
            .map_or_else(String::new, |c| c.tech.clone()),
    })
}

/// The first offer into each state, which is the one that pays best, and one by border.
fn best_by_state<'a>(offers: &'a [Offer], asked: &[Border]) -> Vec<&'a Offer> {
    let mut out: Vec<&Offer> = Vec::new();
    for o in offers {
        let border = (o.work.a, o.work.b);
        let seen = |x: &&Offer| x.work.to == o.work.to || (x.work.a, x.work.b) == border;
        if !asked.contains(&border) && !out.iter().any(seen) {
            out.push(o);
        }
    }
    out
}

/// The first offer of each border not asked for yet, which is the one that pays best.
fn best_by_border<'a>(offers: &'a [Offer], asked: &[Border]) -> Vec<&'a Offer> {
    let mut seen: std::collections::BTreeSet<Border> = asked.iter().copied().collect();
    (offers.iter())
        .filter(|o| seen.insert((o.work.a, o.work.b)))
        .collect()
}

/// A line stands over the border already.
fn is_up(world: &GameWorld, border: Border) -> bool {
    (world.power_lines.lines.iter()).any(|l| (l.a, l.b) == border)
}

/// The demand region `ri` left unmet last week, MWh.
fn today(world: &GameWorld, rules: &PowerLinesRules, ri: usize) -> f64 {
    let local = world.econ.regions[ri].local.get(rules.local_index());
    local.map_or(0.0, |l| {
        l.demand.to_f64_lossy() * (1.0 - l.buy.to_f64_lossy())
    })
}

fn offer(
    world: &GameWorld,
    rules: &PowerLinesRules,
    o: &Offer,
    (price, pace): (f64, f64),
    short: Option<&Short>,
) -> LineOffer {
    let state = |region: usize| world.econ.regions[region].state;
    let (from, to) = (state(o.from), state(o.work.to as usize));
    let km = rules.km(from, to).unwrap_or(0);
    let border = (o.work.a, o.work.b);
    LineOffer {
        border,
        from,
        to,
        class: o.work.class,
        key: rules.classes[usize::from(o.work.class)].key.clone(),
        circuits: o.work.circuits,
        km,
        brings: o.brings.to_f64_lossy(),
        unmet: short.map_or(0.0, |s| s.unmet.to_f64_lossy()),
        waiting: short.map_or(0.0, |s| s.waiting.to_f64_lossy()),
        today: today(world, rules, o.work.to as usize),
        also: None,
        lost: 1.0 - rules.kept(o.work.class, km).to_f64_lossy(),
        cost: o.cost.to_f64_lossy(),
        pays: o.pays.to_f64_lossy(),
        weeks: weeks_at(o.work.points, o.work.points, pace),
        plant: o.plant.map(|p| p.to_f64_lossy() * price),
        reinforces: is_up(world, border),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bf_sim::econ::power_lines::LineWork;
    use laplace_schelling::Fixed;

    fn made(a: u32, b: u32, to: u32) -> Offer {
        let one = Fixed::ONE;
        Offer {
            pays: one,
            cost: one,
            brings: one,
            takes: one,
            from: (if to == a { b } else { a }) as usize,
            plant: None,
            work: LineWork {
                a,
                b,
                class: 0,
                circuits: 1,
                to,
                load: one,
                public: false,
                points: one,
                left: one,
            },
        }
    }

    /// Two lines to one state would both count on the same lack: only the best is offered, and
    /// one already asked for is not offered again.
    #[test]
    fn one_line_is_offered_to_each_state() {
        let offers = [made(1, 2, 2), made(2, 3, 2), made(3, 4, 4), made(3, 4, 3)];
        let borders = |asked: &[Border]| -> Vec<Border> {
            (best_by_state(&offers, asked).iter())
                .map(|o| (o.work.a, o.work.b))
                .collect()
        };
        assert_eq!(borders(&[]), [(1, 2), (3, 4)]);
        assert_eq!(borders(&[(1, 2)]), [(2, 3), (3, 4)]);
        let all: Vec<Border> = (best_by_border(&offers, &[(1, 2)]).iter())
            .map(|o| (o.work.a, o.work.b))
            .collect();
        assert_eq!(all, [(2, 3), (3, 4)], "one by border for the map");
    }
}
