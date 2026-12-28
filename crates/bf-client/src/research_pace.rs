//! How long the science of a queue takes at the pace of today's laboratories: the month's
//! arithmetic of `bf_sim::research_system`, read forward. The rule itself stays there and is
//! private; `tests/research_pace.rs` holds this reading against the months it really runs.
//!
//! Left out, and said in the tip: what is copied from abroad and a nuclear programme's money, which
//! only shorten it, and laboratories that grow or shrink on the way.

use bf_sim::game::GameWorld;
use bf_sim::research::{Stage, TechTree};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

/// Share of the month's points that goes to new science.
pub const SCIENCE_SHARE: f64 = 0.7;
/// How much cheaper it is to learn what the whole world already knows.
const SPILLOVER: f64 = 0.75;
/// No pace is worth telling past this.
pub const MOST_MONTHS: u32 = 100 * 12;

/// Points each technology still unknown to country `c` asks for, less what the world already
/// knows of it; before the penalty for being ahead of history ([`ahead`]). Zero for a known one.
pub fn costs(world: &GameWorld, tree: &TechTree, c: usize) -> Vec<f64> {
    let markets = &world.econ.markets;
    let gdp: Vec<f64> = markets
        .iter()
        .map(|m| m.gdp_last_year.max(Fixed::ZERO).to_f64_lossy())
        .collect();
    let all: f64 = gdp.iter().sum::<f64>().max(0.001);
    let channel = markets.get(c).map_or(1.0, |m| {
        let laws = &m.laws.effects[0];
        let imitation =
            bf_sim::foreign_capital::imitation_channel(laws.tariff, laws.foreign_investment);
        bf_sim::foreign_capital::science_channel(imitation).to_f64_lossy()
    });
    let stage = &world.research.stage;
    tree.techs
        .iter()
        .enumerate()
        .map(|(t, tech)| {
            if stage[c][t] != Stage::Unknown {
                return 0.0;
            }
            let known: f64 = stage
                .iter()
                .zip(&gdp)
                .filter(|(s, _)| s[t] >= Stage::Science)
                .map(|(_, g)| g)
                .sum();
            f64::from(tech.cost) * (1.0 - SPILLOVER * known / all * channel)
        })
        .collect()
}

/// Cost multiplier for being ahead of history: five years early doubles the cost.
pub fn ahead(year: i32, history: i32) -> f64 {
    let d = f64::from((history - year).max(0)) / 5.0;
    1.0 + d * d
}

/// One step of a queue, read forward.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub tech: usize,
    /// Points of new science it takes, with what being ahead of history adds.
    pub points: f64,
    pub months: u32,
    /// Months from today to its end.
    pub until: u32,
    /// It starts before the year its cost stops being raised ([`ahead`]): that year.
    pub early: Option<i32>,
}

/// The `steps` one after the other from `date`, with `points` a month. It ends at the first one
/// past [`MOST_MONTHS`], and is empty without points.
pub fn plan(
    tree: &TechTree,
    costs: &[f64],
    progress: &[f32],
    points: f64,
    date: Date,
    steps: &[usize],
) -> Vec<Step> {
    let mut out = Vec::new();
    if points <= 0.0 {
        return out;
    }
    let month = points * SCIENCE_SHARE;
    let mut until = 0;
    for &tech in steps {
        let from = tree.techs[tech].science_from();
        let start = until;
        let (mut done, mut spent) = (f64::from(progress[tech]), 0.0);
        while done < 1.0 {
            if until == MOST_MONTHS {
                return out;
            }
            let cost = (costs[tech] * ahead(year_after(date, until), from)).max(0.001);
            spent += month.min((1.0 - done) * cost);
            done += month / cost;
            until += 1;
        }
        out.push(Step {
            tech,
            points: spent,
            months: until - start,
            until,
            early: (year_after(date, start) < from).then_some(from),
        });
    }
    out
}

/// The year `months` after `date`.
pub fn year_after(date: Date, months: u32) -> i32 {
    (date.year * 12 + i32::from(date.month) - 1 + months as i32).div_euclid(12)
}

/// Months the whole [`plan`] takes. `None` without points, or past [`MOST_MONTHS`].
pub fn months(
    tree: &TechTree,
    costs: &[f64],
    progress: &[f32],
    points: f64,
    date: Date,
    steps: &[usize],
) -> Option<u32> {
    let plan = plan(tree, costs, progress, points, date, steps);
    (points > 0.0 && plan.len() == steps.len()).then(|| plan.last().map_or(0, |s| s.until))
}
