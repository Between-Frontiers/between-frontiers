//! The advantage of the other regime (`Switches::regime_contrast`, docs/regime-contrast.pt-BR.md):
//! how much better than one's own country the economies of the other kind, planned or market, do.
//!
//! One number for whoever needs it: the movement for a planned economy grows on it, and the fear
//! of that movement reads the same one. No country is named: the side is the ownership law's.

use laplace_schelling::Fixed;

use super::measure::{self, Facts};
use crate::econ::catalogue::Catalogue;
use crate::econ::prof::P;
use crate::foreign_stakes::PLANNED_OWNERSHIP;
use crate::game::GameWorld;

/// Years of growth compared: one good or bad harvest does not make a regime's name.
pub const WINDOW_YEARS: i32 = 3;

/// One country as the others see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub planned: bool,
    /// Weight among its side: last year's GDP, raw.
    pub gdp: i128,
    /// Who has no job, per mille of the workforce.
    pub jobless: i32,
    /// Yearly growth of the GDP per person over the window, per mille; it may be a fall. `None`
    /// without two years on record.
    pub growth: Option<i32>,
    /// Share of the people the news reaches, per mille.
    pub reach: i32,
}

/// GDP-weighted averages of one side.
#[derive(Clone, Copy, Debug, Default)]
struct Average {
    weight: i128,
    jobless: i128,
    growing: i128,
    growth: i128,
}

impl Average {
    fn add(&mut self, s: &Side) {
        let w = s.gdp.max(0);
        self.weight += w;
        self.jobless += w * i128::from(s.jobless);
        if let Some(g) = s.growth {
            self.growing += w;
            self.growth += w * i128::from(g);
        }
    }
}

/// The advantage of the other regime in each country, per mille (0 to 1000): the jobless here less
/// those over there, plus the growth over there less the growth here, times who hears of it. A
/// point worse on one count takes a point from the other; zero while the other side has nobody.
pub fn advantage(sides: &[Side]) -> Vec<i32> {
    let mut average = [Average::default(); 2];
    for s in sides {
        average[usize::from(s.planned)].add(s);
    }
    sides
        .iter()
        .map(|s| {
            let there = &average[usize::from(!s.planned)];
            if there.weight == 0 {
                return 0;
            }
            let jobs = i128::from(s.jobless) - there.jobless / there.weight;
            let growth = match s.growth {
                Some(here) if there.growing > 0 => there.growth / there.growing - i128::from(here),
                _ => 0,
            };
            ((jobs + growth) * i128::from(s.reach) / 1000).clamp(0, 1000) as i32
        })
        .collect()
}

/// Yearly growth of the GDP per person of every market over the last [`WINDOW_YEARS`] years on
/// record, per mille.
fn growth(world: &GameWorld) -> Vec<Option<i32>> {
    // (year, GDP, people), the newest and the oldest inside the window.
    type Year = (i32, i128, i128);
    let mut ends: Vec<Option<(Year, Year)>> = vec![None; world.econ.markets.len()];
    let history = &world.econ.history;
    let newest = history.last().map_or(0, |r| r.year);
    for r in (history.iter().rev()).take_while(|r| r.year >= newest - WINDOW_YEARS) {
        let Some(e) = ends.get_mut(usize::from(r.market)) else {
            continue;
        };
        let y = (r.year, i128::from(r.gdp.raw()), i128::from(r.population));
        *e = Some((e.map_or(y, |e| e.0), y));
    }
    ends.into_iter()
        .map(|e| {
            let ((y1, g1, p1), (y0, g0, p0)) = e?;
            let years = i128::from(y1 - y0);
            if years <= 0 || g0 <= 0 || p0 <= 0 || p1 <= 0 {
                return None;
            }
            let ratio = g1 * p0 * 1000 / (g0 * p1);
            Some(((ratio - 1000) / years).clamp(-1000, 1000) as i32)
        })
        .collect()
}

/// Every country as the others see it, in market order. The news reaches whom the media reach
/// (`Switches::media`); without that measure, who can read.
fn sides_of(facts: &[[Facts; 2]], cat: &Catalogue, world: &GameWorld) -> Vec<Side> {
    let jobless = measure::jobless(cat, world);
    let growth = growth(world);
    (world.econ.markets.iter().zip(facts).enumerate())
        .map(|(i, (m, f))| Side {
            planned: m.laws.effects[0].state_ownership >= PLANNED_OWNERSHIP,
            gdp: i128::from(m.gdp_last_year.raw()),
            jobless: jobless.get(i).map_or(0, |v: &Fixed| v.raw() as i32),
            growth: growth.get(i).copied().flatten(),
            reach: (f[0].media_reach)
                .or_else(|| f[0].indicator(measure::LITERACY, &[1000; P]))
                .unwrap_or(0),
        })
        .collect()
}

/// Every country as the others see it now, in market order, for whoever reads the measure outside
/// the month's politics ([`advantage`]).
pub fn sides(cat: &Catalogue, world: &GameWorld) -> Vec<Side> {
    let facts = measure::facts(cat, (None, None), &[], false, world);
    sides_of(&facts, cat, world)
}

/// Writes the advantage of the other regime in every metropole's facts.
pub fn add(facts: &mut [[Facts; 2]], cat: &Catalogue, world: &GameWorld) {
    let seen = advantage(&sides_of(facts, cat, world));
    for (f, v) in facts.iter_mut().zip(seen) {
        f[0].regime_contrast = Some(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(planned: bool, gdp: i128, jobless: i32, growth: i32) -> Side {
        Side {
            planned,
            gdp,
            jobless,
            growth: Some(growth),
            reach: 1000,
        }
    }

    #[test]
    fn the_crisis_here_and_the_growth_there_add_up() {
        let s = [side(false, 100, 220, -90), side(true, 30, 20, 50)];
        assert_eq!(advantage(&s), [340, 0]);
    }

    #[test]
    fn it_works_both_ways() {
        let s = [side(false, 100, 30, 40), side(true, 30, 50, -20)];
        assert_eq!(advantage(&s), [0, 80]);
    }

    #[test]
    fn a_planned_economy_as_bad_as_here_attracts_nobody() {
        let s = [side(false, 100, 220, -90), side(true, 30, 220, -90)];
        assert_eq!(advantage(&s), [0, 0]);
    }

    #[test]
    fn without_the_other_regime_there_is_nothing_to_look_at() {
        assert_eq!(advantage(&[side(false, 100, 300, -90)]), [0]);
    }

    #[test]
    fn who_does_not_hear_of_it_does_not_compare() {
        let mut s = [side(false, 100, 220, -90), side(true, 30, 20, 50)];
        s[0].reach = 500;
        assert_eq!(advantage(&s)[0], 170);
    }

    #[test]
    fn the_larger_economy_weighs_more() {
        let s = [
            side(false, 100, 100, 0),
            side(true, 90, 0, 0),
            side(true, 10, 100, 0),
        ];
        assert_eq!(advantage(&s)[0], 90);
    }
}
