//! The occupied land of every war, state by state: who holds it and since when, the garrison it
//! asks for and the one it gets, the resistance and where it goes, and what the occupier takes.
//! For the political map's hatching and marks, the state's tip and panel, and the notices.
//!
//! The simulation measures the garrison by occupier, not by state: every region of one occupier
//! gets the same share of the men it asks for. The men by state are that share of its need, and
//! the texts say so. Read again when a week went by or the land changed hands.

use std::collections::BTreeMap;

use bf_sim::game::GameWorld;
use bf_sim::war::Military;
use bf_sim::war::fight::{FightSetup, posts};
use bf_sim::war::occupation::{extraction, garrison_need};
use bf_sim::war::resistance::extra_need;

/// Per mille of the garrison from which it counts as whole, and under which it is far too short.
const WHOLE: u64 = 950;
const HALF: u64 = 500;

/// How the garrison stands against the need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Garrisoned {
    /// Taken this week: the simulation posts its men in the next one.
    Coming,
    Whole,
    Short,
    VeryShort,
}

impl Garrisoned {
    pub fn of(kept: u64, need: u64) -> Self {
        match kept * 1000 {
            k if k >= need * WHOLE => Self::Whole,
            k if k >= need * HALF => Self::Short,
            _ => Self::VeryShort,
        }
    }

    pub fn short(self) -> bool {
        matches!(self, Self::Short | Self::VeryShort)
    }
}

/// One occupied state.
#[derive(Clone, Debug, PartialEq)]
pub struct StateOccupation {
    /// The map state (from 1).
    pub state: u16,
    /// Tags of the owner and of who holds it.
    pub owner: String,
    pub by: String,
    /// Full weeks of occupation; 0 until the first one closes.
    pub weeks: u32,
    /// Men it asks for, those it gets, and how many of them are garrison formations; the rest
    /// came out of the field army.
    pub need: u64,
    pub kept: u64,
    pub posts: u64,
    /// Hostility, per mille, and what a week like the last one adds to it.
    pub resistance: i32,
    pub trend: i32,
    /// What the occupier took last week, real dollars.
    pub taken: f64,
}

impl StateOccupation {
    pub fn garrisoned(&self) -> Garrisoned {
        match self.weeks {
            0 => Garrisoned::Coming,
            _ => Garrisoned::of(self.kept, self.need),
        }
    }

    /// Men out of the field army.
    pub fn field(&self) -> u64 {
        self.kept - self.posts
    }
}

/// One occupier, over all the land it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Occupier {
    pub by: String,
    pub need: u64,
    pub kept: u64,
    /// Men of the garrison formations it has, posted or not.
    pub posts: u64,
    /// The type of the garrison formations, the men of one element, and the elements ordered
    /// and not delivered yet.
    pub unit: Option<String>,
    pub per_element: u32,
    pub ordered: f64,
}

impl Occupier {
    /// Elements to order for the garrison formations to give the whole need, past those on order.
    pub fn missing(&self) -> u32 {
        let short = self.need.saturating_sub(self.posts);
        let elements = short.div_ceil(u64::from(self.per_element.max(1)));
        (elements as f64 - self.ordered).ceil().max(0.0) as u32
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OccupationView {
    /// The week it was read in (days / 7).
    pub week: i64,
    control: Vec<(u32, u16)>,
    /// Elements of garrison on order by occupier, for a new order to show at once.
    orders: Vec<f64>,
    /// By state.
    pub states: Vec<StateOccupation>,
    pub occupiers: Vec<Occupier>,
}

impl OccupationView {
    pub fn state(&self, state: u16) -> Option<&StateOccupation> {
        let i = self.states.binary_search_by_key(&state, |s| s.state).ok()?;
        self.states.get(i)
    }

    pub fn occupier(&self, tag: &str) -> Option<&Occupier> {
        self.occupiers.iter().find(|o| o.by == tag)
    }

    /// The states `tag` holds.
    pub fn held_by<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a StateOccupation> {
        self.states.iter().filter(move |s| s.by == tag)
    }
}

fn on_order(world: &GameWorld, unit: Option<&str>, by: u16) -> f64 {
    let Some((unit, c)) = unit.zip(world.war.countries.get(usize::from(by))) else {
        return 0.0;
    };
    let open = c.queue.iter().filter(|q| q.unit == unit);
    open.map(|q| (q.ordered - q.delivered).to_f64_lossy()).sum()
}

fn occupiers(world: &GameWorld) -> Vec<u16> {
    let mut by: Vec<u16> = (world.war.fighting.control.iter())
        .map(|(_, by)| *by)
        .collect();
    by.sort_unstable();
    by.dedup();
    by
}

/// Whether `v` still says what the world holds.
pub fn fresh(v: &OccupationView, world: &GameWorld, setup: &FightSetup, days: i64) -> bool {
    let unit = (setup.conduct.as_ref()).and_then(|c| c.rules.occupation.garrison_unit.as_deref());
    v.week == days.div_euclid(7)
        && v.control == world.war.fighting.control
        && (occupiers(world).iter())
            .map(|by| on_order(world, unit, *by))
            .eq(v.orders.iter().copied())
}

/// Every occupied state; `None` with no land occupied.
pub fn read(
    world: &GameWorld,
    setup: &FightSetup,
    mil: &Military,
    days: i64,
) -> Option<OccupationView> {
    let r = &setup.conduct.as_ref()?.rules.occupation;
    let fighting = &world.war.fighting;
    if fighting.control.is_empty() {
        return None;
    }
    let tag_of = |i: u16| {
        let c = world.countries.iter().nth(usize::from(i));
        c.map(|(_, c)| c.tag.clone())
    };
    let unit_key = r.garrison_unit.as_deref();
    let unit = unit_key.and_then(|k| mil.unit(k));
    let mut states: BTreeMap<u16, StateOccupation> = BTreeMap::new();
    let mut list = Vec::new();
    let mut orders = Vec::new();
    for by in occupiers(world) {
        let Some(tag) = tag_of(by) else {
            continue;
        };
        let country = world.war.countries.get(usize::from(by));
        let formed = country.map_or(0, |c| posts(mil, c, unit).0);
        let (mut need, mut kept) = (0, 0);
        // (state, need, kept), to split the garrison formations by the men each state keeps.
        for &(region, _) in fighting.control.iter().filter(|(_, b)| *b == by) {
            let Some(reg) = world.econ.regions.get(region as usize) else {
                continue;
            };
            let known = fighting.occupied.iter().find(|o| o.region == region);
            let known = known.filter(|o| o.by == by);
            let resistance = known.map_or(r.resistance_start, |o| o.resistance);
            let asked =
                garrison_need(r, reg.population(), resistance) + extra_need(r, world, region, by);
            let share = known.map_or(0, |o| o.garrison.clamp(0, 1000));
            let held = asked * u64::from(share.unsigned_abs()) / 1000;
            need += asked;
            kept += held;
            let trend = known.map_or(0, |o| {
                // As `occupation::occupation_week` moves it.
                let (g, taken) = (i64::from(share), i64::from(extraction(r, o.weeks)));
                let up = i64::from(r.resistance_per_extraction) * (taken * g / 1000) / 1000
                    + i64::from(r.resistance_per_shortfall) * (1000 - g) / 1000;
                (up - i64::from(r.resistance_calm) * g / 1000) as i32
            });
            let one = StateOccupation {
                state: reg.state,
                owner: tag_of(reg.market).unwrap_or_default(),
                by: tag.clone(),
                weeks: known.map_or(0, |o| o.weeks),
                need: asked,
                kept: held,
                posts: 0,
                resistance,
                trend,
                taken: known.map_or(0.0, |o| o.taken.to_f64_lossy()),
            };
            // A state in several regions: the sums, with the hostility of the one that asks most.
            match states.entry(reg.state) {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(one);
                }
                std::collections::btree_map::Entry::Occupied(mut e) => {
                    let s = e.get_mut();
                    if one.need > s.need {
                        (s.resistance, s.trend) = (one.resistance, one.trend);
                    }
                    s.weeks = s.weeks.max(one.weeks);
                    s.need += one.need;
                    s.kept += one.kept;
                    s.taken += one.taken;
                }
            }
        }
        for s in states.values_mut().filter(|s| s.by == tag) {
            s.posts = (s.kept * formed.min(kept)).checked_div(kept).unwrap_or(0);
        }
        let ordered = on_order(world, unit_key, by);
        orders.push(ordered);
        list.push(Occupier {
            by: tag,
            need,
            kept,
            posts: formed,
            unit: unit_key.map(str::to_owned),
            per_element: unit.map_or(1000, |k| mil.spec(k, 0).men),
            ordered,
        });
    }
    Some(OccupationView {
        week: days.div_euclid(7),
        control: fighting.control.clone(),
        orders,
        states: states.into_values().collect(),
        occupiers: list,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_garrison_is_whole_short_or_very_short() {
        use Garrisoned::*;
        for (kept, need, is) in [
            (0, 0, Whole),
            (1000, 1000, Whole),
            (950, 1000, Whole),
            (949, 1000, Short),
            (500, 1000, Short),
            (499, 1000, VeryShort),
        ] {
            assert_eq!(Garrisoned::of(kept, need), is, "{kept} of {need}");
        }
    }

    #[test]
    fn the_order_counts_the_formations_and_what_is_on_order() {
        let of = |need, posts, ordered| Occupier {
            by: "BRA".into(),
            need,
            kept: need,
            posts,
            unit: Some("garrison".into()),
            per_element: 1000,
            ordered,
        };
        assert_eq!(of(4200, 0, 0.0).missing(), 5);
        assert_eq!(of(4200, 3000, 0.0).missing(), 2);
        assert_eq!(of(4200, 3000, 1.0).missing(), 1);
        assert_eq!(of(4200, 0, 9.0).missing(), 0);
    }
}
