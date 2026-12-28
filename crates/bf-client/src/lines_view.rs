//! The power lines of the player's works (`screens::works_lines`): those going up, and those that
//! would bring power to a state that lacks it, as the country's own rule weighs them
//! (`bf_sim::econ::line_works::prospects`).

use bf_sim::econ::catalogue::Catalogue;
use bf_sim::econ::line_works::{Offer, prospects};
use bf_sim::econ::power_lines::{PowerLinesRules, hands};
use bf_sim::game::GameWorld;
use bf_sim::research::TechTree;

use crate::works_view::weeks_at;

/// The two ends of a line, by region, the lower index first: the name of its border.
pub type Border = (u32, u32);

/// A line going up.
#[derive(Clone, Debug, PartialEq)]
pub struct LineRow {
    pub border: Border,
    /// The map states it brings power from and to.
    pub from: u16,
    pub to: u16,
    /// Key of its class (`kv110`), and its circuits.
    pub class: String,
    pub circuits: u16,
    /// The government pays it, and the player may give it up; else the investment fund.
    pub public: bool,
    pub progress: f64,
    pub weeks: i64,
    pub cost_left: f64,
    /// It waits: its two ends are in different hands.
    pub stopped: bool,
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
    /// What it brings a week, and what the state lacks, MWh.
    pub brings: f64,
    pub lack: f64,
    /// Share of the power lost on the way.
    pub lost: f64,
    pub cost: f64,
    /// What power plants that make as much there cost.
    pub plant: Option<f64>,
    /// It adds circuits to a line that is up, or takes its place.
    pub reinforces: bool,
}

/// A line asked for, which begins the next day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    pub border: Border,
    /// Its two states.
    pub states: [u16; 2],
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
    pub going_up: Vec<LineRow>,
    pub asked: Vec<Asked>,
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
    let key = |class: u8| rules.classes[usize::from(class)].key.clone();
    let works = &world.power_lines.works;
    let going_up = (works.iter().zip(hands(world, works)))
        .filter(|(w, _)| usize::from(world.econ.regions[w.a as usize].market) == ci)
        .map(|(w, hand)| {
            let (points, left) = (w.points.to_f64_lossy(), w.left.to_f64_lossy());
            LineRow {
                border: (w.a, w.b),
                from: state(if w.to == w.a { w.b } else { w.a }),
                to: state(w.to),
                class: key(w.class),
                circuits: w.circuits,
                public: w.public,
                progress: if points > 0.0 {
                    1.0 - left / points
                } else {
                    1.0
                },
                weeks: weeks_at(w.points, w.left, pace),
                cost_left: left * price,
                stopped: hand.is_none(),
            }
        })
        .collect();
    let asked: Vec<Border> = (world.power_lines.requests.iter())
        .filter(|q| usize::from(q.market) == ci)
        .map(|q| (q.a, q.b))
        .collect();
    let lack = |region: usize| {
        (found.short.iter())
            .find(|s| s.0 == region)
            .map_or(0.0, |s| s.1.to_f64_lossy())
    };
    let written = |o: &Offer| offer(world, rules, o, price, lack(o.work.to as usize));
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
        asked: (asked.iter())
            .map(|&border| Asked {
                border,
                states: [state(border.0), state(border.1)],
            })
            .collect(),
        offers,
        all,
        short: found.short.iter().map(|s| state(s.0 as u32)).collect(),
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

fn offer(
    world: &GameWorld,
    rules: &PowerLinesRules,
    o: &Offer,
    price: f64,
    lack: f64,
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
        lack,
        lost: 1.0 - rules.kept(o.work.class, km).to_f64_lossy(),
        cost: o.cost.to_f64_lossy(),
        plant: o.plant.map(|p| p.to_f64_lossy() * price),
        reinforces: (world.power_lines.lines.iter()).any(|l| (l.a, l.b) == border),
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
