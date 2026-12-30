//! Factories of a kind side by side (`game::Switches::plant_scale`, off; docs/economy.pt-BR.md, "O
//! polo industrial"): the more levels of a factory a state has at work, the more each of them
//! makes, up to [`FULL`] levels. The gain comes over years, and goes the same way.
//!
//! What counts is the change since the day the count begins ([`PlantScaleRule::count_from`]). That
//! day, by the levels at work, each state's gain is divided by the mean of its country (the
//! metropole and the colonies apart): the country makes what it made and only the split between the
//! states moves. Until then every factor is one. A campaign that begins to count later divides each
//! state's gain by itself: no factory makes more or less on that day.
//!
//! What a level costs does not follow the gain ([`super::level_tfp`]): the capital of a level grows
//! with what it makes, and half of the reason to build side by side would go with it.

use std::sync::Arc;

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Date, Fixed};
use serde::{Deserialize, Serialize};

use super::Economy;
use super::catalogue::{Building, Catalogue};
use super::state::Region;
use super::week::ECON;
use crate::game::GameWorld;

/// `data/economy/plant_scale.ron`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantScaleRule {
    /// The levels at work begin to count on the first of the month on or after this day.
    pub count_from: Date,
}

/// Levels past which one more adds nothing.
pub const FULL: i64 = 20;

/// One, in the units of this file: a millionth of a level and of a gain.
const ONE: i64 = 1_000_000;

/// What each level of a state makes with 1, 2, … [`FULL`] of them at work: levels^0.04.
const GAIN: [i64; FULL as usize] = [
    1_000_000, 1_028_114, 1_044_924, 1_057_018, 1_066_495, 1_074_301, 1_080_946, 1_086_735,
    1_091_867, 1_096_478, 1_100_666, 1_104_504, 1_108_046, 1_111_335, 1_114_407, 1_117_287,
    1_120_000, 1_122_563, 1_124_994, 1_127_304,
];

/// A month's part of the way to the levels at work: a fifth of it in a year.
const MONTH: i64 = 18_423;

/// Whether factories of this building gain from their number: heavy, light and military industry.
/// Farms and mines have their land and ore, and the services their customers.
pub fn covers(b: &Building) -> bool {
    matches!(
        b.group.as_str(),
        "heavy_industry" | "light_industry" | "military_industry"
    )
}

/// What a level makes with `levels` (millionths) at work, in millionths of what it makes alone.
fn gain(levels: i64) -> i64 {
    let over = levels.clamp(ONE, FULL * ONE) - ONE;
    let i = (over / ONE) as usize;
    match GAIN.get(i + 1) {
        Some(next) => GAIN[i] + (next - GAIN[i]) * (over % ONE) / ONE,
        None => GAIN[i],
    }
}

/// Levels of `kind` in the state with people and in use, in millionths; all its methods together.
fn at_work(r: &Region, kind: u16) -> i64 {
    let levels: Fixed = r
        .plants
        .iter()
        .filter(|p| p.kind == kind)
        .map(|p| Fixed::from_int(p.levels) * p.staffing * p.utilization)
        .sum();
    levels.raw().saturating_mul(ONE / Fixed::SCALE)
}

/// The levels at work that the gain follows: between one and [`FULL`], so a state far past the
/// last level that counts loses its gain as soon as it falls below it.
fn sought(r: &Region, kind: u16) -> i64 {
    at_work(r, kind).clamp(ONE, FULL * ONE)
}

fn find(list: &[(u16, i64)], kind: u16) -> i64 {
    list.binary_search_by_key(&kind, |x| x.0)
        .map_or(ONE, |i| list[i].1)
}

/// The levels that count in each state and what their gain is measured against; empty with the
/// switch off. The regions carry the factor that comes out of them (`Region::plant_scale`), not
/// saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlantScale {
    /// By region: the building and the levels that count, in millionths, by building; one where
    /// it is not listed.
    pub levels: Vec<Vec<(u16, i64)>>,
    /// By region: its place in `base`. Kept when the state changes hands. Alone, without `levels`,
    /// until the count begins.
    pub unit: Vec<u16>,
    /// By unit: the building and the gain that makes no difference, in millionths, by building;
    /// one where it is not listed.
    pub base: Vec<Vec<(u16, i64)>>,
}

/// What the screen says of one kind of factory in a state ([`PlantScale::reading`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Levels at work today.
    pub at_work: f64,
    /// What a level makes today over what it would without the rule, which counts from the start of
    /// the campaign: 1.02 is 2 % more.
    pub factor: f64,
    /// How much more each level will make than today if the state keeps today's levels: 0.03 is 3 %
    /// more, a negative one a loss.
    pub coming: f64,
    /// The same with the levels asked about at work too.
    pub with_more: f64,
}

/// Years in which nine tenths of a [`Reading`]'s change have come (0.8 of it is left each year).
pub const YEARS: i64 = 10;

impl PlantScale {
    pub fn is_empty(&self) -> bool {
        self.unit.is_empty()
    }

    /// The start of a campaign: who is measured with whom. The levels wait for
    /// the day the count begins ([`Self::first_count`]).
    pub fn at_start(econ: &Economy) -> Self {
        Self {
            unit: (econ.regions.iter())
                .map(|r| r.market * 2 + u16::from(r.colony))
                .collect(),
            ..Self::default()
        }
    }

    /// The count begins with the levels at work, and each country's industry makes what it made. A
    /// kind that nobody in the country works starts at one level, with no gain to divide by.
    fn first_count(&self, cat: &Catalogue, regions: &[Region]) -> Self {
        let units = self.unit.iter().max().map_or(0, |u| usize::from(*u) + 1);
        let mut out = Self {
            levels: levels_by(cat, regions, sought),
            unit: self.unit.clone(),
            base: vec![Vec::new(); units],
        };
        for kind in kinds(cat) {
            // By unit: levels at work, and those levels × gain.
            let mut sums = vec![(0i128, 0i128); units];
            for (r, (unit, levels)) in regions.iter().zip(out.unit.iter().zip(&out.levels)) {
                let n = i128::from(at_work(r, kind));
                let sum = &mut sums[usize::from(*unit)];
                sum.0 += n;
                sum.1 += n * i128::from(gain(find(levels, kind)));
            }
            for (base, (n, made)) in out.base.iter_mut().zip(sums) {
                let mean = if n > 0 { (made / n) as i64 } else { ONE };
                if mean != ONE {
                    base.push((kind, mean));
                }
            }
        }
        out
    }

    /// A campaign that did not count it until today: each state is measured against itself.
    pub fn from_today(cat: &Catalogue, econ: &Economy) -> Self {
        let levels = levels_by(cat, &econ.regions, sought);
        Self {
            unit: (0..levels.len() as u16).collect(),
            base: levels
                .iter()
                .map(|l| l.iter().map(|&(k, n)| (k, gain(n))).collect())
                .collect(),
            levels,
        }
    }

    /// A month nearer to the levels at work.
    fn month(&self, cat: &Catalogue, regions: &[Region]) -> Vec<Vec<(u16, i64)>> {
        regions
            .iter()
            .zip(&self.levels)
            .map(|(r, before)| {
                kinds(cat)
                    .filter_map(|kind| {
                        let n = find(before, kind);
                        let n = n + (sought(r, kind) - n) * MONTH / ONE;
                        (n > ONE).then_some((kind, n))
                    })
                    .collect()
            })
            .collect()
    }

    fn base_of(&self, region: usize, kind: u16) -> i64 {
        self.unit
            .get(region)
            .and_then(|u| self.base.get(usize::from(*u)))
            .map_or(ONE, |b| find(b, kind))
    }

    /// Gives the regions their factors, by building; after a month and after a load.
    pub fn sync(&self, regions: &mut [Region]) {
        for (ri, (r, levels)) in regions.iter_mut().zip(&self.levels).enumerate() {
            let last = |l: &[(u16, i64)]| l.last().map_or(0, |x| usize::from(x.0) + 1);
            let base = (self.unit.get(ri)).and_then(|u| self.base.get(usize::from(*u)));
            let len = last(levels).max(base.map_or(0, |b| last(b)));
            r.plant_scale.clear();
            r.plant_scale.extend((0..len as u16).map(|kind| {
                Fixed::from_ratio(gain(find(levels, kind)), self.base_of(ri, kind).max(1))
            }));
        }
    }

    /// What the factories of `kind` in a state gain, today and with `more` levels at work;
    /// `None` with the switch off and for what the rule does not cover.
    pub fn reading(
        &self,
        cat: &Catalogue,
        econ: &Economy,
        region: usize,
        kind: u16,
        more: i64,
    ) -> Option<Reading> {
        let (r, levels) = (econ.regions.get(region)?, self.levels.get(region)?);
        if !cat.buildings.get(usize::from(kind)).is_some_and(covers) {
            return None;
        }
        let (work, now) = (at_work(r, kind), gain(find(levels, kind)));
        let over = |to: i64, from: i64| to as f64 / from.max(1) as f64;
        Some(Reading {
            at_work: over(work, ONE),
            factor: over(now, self.base_of(region, kind)),
            coming: over(gain(work), now) - 1.0,
            with_more: over(gain(work.saturating_add(more.saturating_mul(ONE))), now) - 1.0,
        })
    }
}

fn kinds(cat: &Catalogue) -> impl Iterator<Item = u16> + '_ {
    (cat.buildings.iter().enumerate())
        .filter(|(_, b)| covers(b))
        .map(|(kind, _)| kind as u16)
}

fn levels_by(
    cat: &Catalogue,
    regions: &[Region],
    of: impl Fn(&Region, u16) -> i64,
) -> Vec<Vec<(u16, i64)>> {
    regions
        .iter()
        .map(|r| {
            kinds(cat)
                .map(|kind| (kind, of(r, kind)))
                .filter(|x| x.1 > ONE)
                .collect()
        })
        .collect()
}

impl HashState for PlantScale {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.unit.len());
        for u in &self.unit {
            h.write_u16(*u);
        }
        for lists in [&self.levels, &self.base] {
            h.write_len(lists.len());
            for list in lists {
                h.write_len(list.len());
                for (kind, x) in list {
                    h.write_u16(*kind);
                    h.write_i64(*x);
                }
            }
        }
    }
}

/// The first of each month: the levels that count move toward those at work.
pub struct PlantScaleMonth {
    pub cat: Arc<Catalogue>,
    pub rule: PlantScaleRule,
}

impl System<GameWorld> for PlantScaleMonth {
    type Changes = PlantScale;
    fn name(&self) -> &'static str {
        "economy-plant-scale"
    }
    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 1 }
    }
    fn access(&self) -> Access {
        Access::new().read(ECON).write(ECON)
    }
    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> PlantScale {
        let now = &world.plant_scale;
        if now.is_empty() {
            return PlantScale::from_today(&self.cat, &world.econ);
        }
        if now.levels.is_empty() {
            // On the first day nobody is hired yet and every factory counts as in full use.
            return if ctx.tick == 0 || ctx.date < self.rule.count_from {
                now.clone()
            } else {
                now.first_count(&self.cat, &world.econ.regions)
            };
        }
        PlantScale {
            levels: now.month(&self.cat, &world.econ.regions),
            ..now.clone()
        }
    }
    fn apply(&self, _ctx: &TickCtx, changes: PlantScale, world: &mut GameWorld) {
        world.plant_scale = changes;
        world.plant_scale.sync(&mut world.econ.regions);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_the_power() {
        for (i, x) in GAIN.iter().enumerate() {
            let want = ((i + 1) as f64).powf(0.04) * ONE as f64;
            assert!((*x as f64 - want).abs() <= 1.0, "{}: {x} {want}", i + 1);
        }
        assert_eq!(gain(0), ONE);
        assert_eq!(gain(400 * ONE), GAIN[19]);
        assert_eq!(gain(3 * ONE / 2), (GAIN[0] + GAIN[1]) / 2);
    }

    #[test]
    fn a_year_goes_a_fifth_of_the_way() {
        let mut n = ONE;
        for _ in 0..12 {
            n += (11 * ONE - n) * MONTH / ONE;
        }
        assert!((n - 3 * ONE).abs() < 200, "{n}");
    }
}
