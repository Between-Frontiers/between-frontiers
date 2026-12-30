//! The tension of each state (`Switches::state_tension`; docs/politics.pt-BR.md, "Tensão por
//! estado"): how near its people are to a revolt, 0 to 1000, and why.
//!
//! - Every month each cause gives a part, from nothing at its `from` to its whole `weight` at its
//!   `full`; the sum, at most 1000, is the target;
//! - the tension goes towards the target by a share of the distance a month, slower down than up:
//!   people forget later than they take offence;
//! - the cause and the chance are kept apart: the tension says how much there is to rise for, the
//!   control ([`StateReading::control`]) how much of the garrison that would hold the state is
//!   there.
//!
//! Only a reading: nothing in the simulation acts on it. A colony has no second account, its
//! movement for independence is shown on the same scale ([`of_unit`]). Integer arithmetic, no
//! randomness.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::schedule::{Access, Cadence, ResourceId, System, TickCtx};
use serde::{Deserialize, Serialize};

use crate::demography::communities::CommunityTable;
use crate::econ::Catalogue;
use crate::econ::prof::{self, P};
use crate::game::GameWorld;
use crate::politics::{Politics, Scope, effect_index};
use crate::polity::effects_in_force;
use crate::polity::measure::{self, Facts};

pub const TENSION: ResourceId = ResourceId(21);

/// The most a state's tension reaches.
pub const WHOLE: i32 = 1000;

/// What a state may rise for, in the order of [`Tension::parts`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Cause {
    /// The basic needs of the people unmet.
    Hunger,
    /// The landowners' part of the income of the land, where the people live off it.
    Land,
    /// The people of the communities the laws target, by how hard the laws are on them.
    Discrimination,
    /// The country's government without legitimacy.
    Government,
    /// The taxes over the GDP.
    Taxes,
    /// A war going badly, the state under the enemy, the memory of an occupation.
    War,
    /// The men under arms over the country's people.
    CallUp,
    /// Neighbours in revolt or near it.
    Neighbours,
}

pub const CAUSES: [Cause; 8] = [
    Cause::Hunger,
    Cause::Land,
    Cause::Discrimination,
    Cause::Government,
    Cause::Taxes,
    Cause::War,
    Cause::CallUp,
    Cause::Neighbours,
];

/// From nothing at `from` to `weight` at `full`, in a straight line (`full` below `from`: the
/// lower the worse). The measures are per mille.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slope {
    pub from: i32,
    pub full: i32,
    pub weight: i32,
}

impl Slope {
    pub fn at(self, v: i32) -> i32 {
        let span = i64::from(self.full) - i64::from(self.from);
        if span == 0 {
            return 0;
        }
        let gone = (i64::from(v) - i64::from(self.from)) * span.signum();
        (gone.clamp(0, span.abs()) * i64::from(self.weight) / span.abs()) as i32
    }
}

/// `data/politics/tension.ron`. DESIGN VALUES, all of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TensionRules {
    /// Share of the distance to the target covered in a month, up and down, per mille.
    pub rise: u16,
    pub fall: u16,
    /// Basic needs met.
    pub hunger: Slope,
    /// Landowners' part of the income of the land, and the part of the state's people living off
    /// the land at which it weighs whole.
    pub land: Slope,
    pub land_people: u16,
    /// Hardness of the laws × the part of the state's people they target.
    pub discrimination: Slope,
    pub government: Slope,
    pub taxes: Slope,
    /// Support for a war under way; the memory of an occupation and the part of the state under
    /// the enemy weigh in proportion.
    pub war: Slope,
    /// Soldiers over the country's people.
    pub call_up: Slope,
    /// The tension of the worst neighbour; one in open revolt counts as 1000.
    pub neighbours: Slope,
    /// The marks of the rungs: unrest, uprising, insurgency.
    pub marks: [u16; 3],
}

impl TensionRules {
    /// A value that would divide by zero or turn a cause upside down.
    pub fn check(&self) -> Option<&'static str> {
        let slopes = [
            self.hunger,
            self.land,
            self.discrimination,
            self.government,
            self.taxes,
            self.war,
            self.call_up,
            self.neighbours,
        ];
        if slopes.iter().any(|s| s.from == s.full || s.weight < 0) {
            return Some("a slope needs two ends and a weight of zero or more");
        }
        if !(1..=1000).contains(&self.rise) || !(1..=1000).contains(&self.fall) {
            return Some("rise and fall are between 1 and 1000");
        }
        if self.land_people == 0 {
            return Some("land_people is above zero");
        }
        let [a, b, c] = self.marks;
        (a == 0 || a >= b || b >= c || c > 1000).then_some("the marks go up, between 1 and 1000")
    }
}

/// How near a state is to a revolt, by the marks of its tension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rung {
    Calm,
    Unrest,
    Uprising,
    Insurgency,
}

/// The tension of one state of a country's own land.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tension {
    pub country: u16,
    pub state: u16,
    /// 0 to 1000.
    pub value: u16,
    /// What each of [`CAUSES`] adds to the target.
    pub parts: [u16; CAUSES.len()],
}

impl Tension {
    /// Where the tension is going.
    pub fn target(&self) -> u16 {
        let sum: u32 = self.parts.iter().map(|&p| u32::from(p)).sum();
        sum.min(WHOLE as u32) as u16
    }

    /// The causes that weigh, the heaviest first.
    pub fn causes(&self) -> Vec<(Cause, u16)> {
        let mut out: Vec<(Cause, u16)> = (CAUSES.into_iter().zip(self.parts))
            .filter(|(_, p)| *p > 0)
            .collect();
        out.sort_by_key(|&(c, p)| (std::cmp::Reverse(p), c));
        out
    }
}

/// Every state's tension, sorted by (country, state); empty with the switch off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TensionState {
    pub states: Vec<Tension>,
}

impl TensionState {
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    pub fn of(&self, country: u16, state: u16) -> Option<&Tension> {
        self.states
            .binary_search_by_key(&(country, state), |t| (t.country, t.state))
            .ok()
            .map(|i| &self.states[i])
    }
}

impl HashState for TensionState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.states.len());
        for t in &self.states {
            h.write_u16(t.country);
            h.write_u16(t.state);
            h.write_u16(t.value);
            for &p in &t.parts {
                h.write_u16(p);
            }
        }
    }
}

/// What the tension reads besides the world.
#[derive(Clone, Debug)]
pub struct TensionSetup {
    pub rules: TensionRules,
    pub politics: Arc<Politics>,
    pub cat: Arc<Catalogue>,
    pub communities: Option<Arc<CommunityTable>>,
    /// Land neighbours of every map state.
    pub neighbours: Arc<BTreeMap<u16, Vec<u16>>>,
    /// Soldiers per thousand people that hold a calm state and one wholly hostile
    /// (`war.ron`, `occupation`); `None` without the war's data.
    pub garrison: Option<(i32, i32)>,
    /// The mobilization of a colony at which it demands an answer and at which it breaks away
    /// (`independence.ron`); `None` without them.
    pub colony: Option<(u16, u16)>,
}

/// `v` a month later, on its way to `target`: at least one step while there is a distance.
pub fn next(r: &TensionRules, v: u16, target: u16) -> u16 {
    let gap = i64::from(target) - i64::from(v);
    let pace = i64::from(if gap > 0 { r.rise } else { r.fall });
    let step = gap * pace / 1000;
    let step = if step == 0 { gap.signum() } else { step };
    (i64::from(v) + step).clamp(0, i64::from(WHOLE)) as u16
}

/// `v` after `months` with the same causes.
pub fn after(r: &TensionRules, v: u16, target: u16, months: u32) -> u16 {
    (0..months).fold(v, |v, _| next(r, v, target))
}

pub fn rung(r: &TensionRules, v: u16) -> Rung {
    let [unrest, uprising, insurgency] = r.marks;
    match v {
        v if v >= insurgency => Rung::Insurgency,
        v if v >= uprising => Rung::Uprising,
        v if v >= unrest => Rung::Unrest,
        _ => Rung::Calm,
    }
}

/// A colony's movement on the scale of the tension: the mark of an uprising where it demands an
/// answer, the whole where it breaks away.
pub fn of_unit(setup: &TensionSetup, mobilized: u16) -> u16 {
    let Some((demand, revolt)) = setup.colony else {
        return 0;
    };
    let (m, d, r) = (i64::from(mobilized), i64::from(demand), i64::from(revolt));
    let mark = i64::from(setup.rules.marks[1]);
    let v = if m < d {
        m * mark / d
    } else if r > d {
        mark + (m - d).min(r - d) * (i64::from(WHOLE) - mark) / (r - d)
    } else {
        i64::from(WHOLE)
    };
    v as u16
}

/// Per mille of `num` over `den`; zero with nobody to measure.
fn share(num: i64, den: i64) -> i32 {
    if den <= 0 {
        return 0;
    }
    (i128::from(num.max(0)) * 1000 / i128::from(den)).min(1000) as i32
}

/// The sums of one state.
#[derive(Default)]
struct Ground {
    facts: Facts,
    /// People of the communities the laws target.
    targeted: i64,
    /// People under an enemy.
    occupied: i64,
}

/// What is the same all over a country.
struct Country {
    legitimacy: i32,
    taxes: i32,
    /// Hardness of the targeted laws, per mille.
    hard: i32,
    /// The communities they target, sorted.
    targeted: Vec<u16>,
    /// What the war adds to every state, of the war's weight.
    war: i32,
    called: i32,
}

/// The tension in open revolt and in the states of `before`, by state: what the neighbours feel.
fn heat(setup: &TensionSetup, world: &GameWorld, before: &TensionState) -> BTreeMap<u16, u16> {
    let mut out: BTreeMap<u16, u16> = BTreeMap::new();
    let mut raise = |state: u16, v: u16| {
        let e = out.entry(state).or_default();
        *e = (*e).max(v);
    };
    for t in &before.states {
        raise(t.state, t.value);
    }
    let region_state = |r: u32| world.econ.regions.get(r as usize).map(|r| r.state);
    for u in &world.independence.units {
        let v = of_unit(setup, u.mobilized);
        for s in u.regions.iter().filter_map(|&r| region_state(r)) {
            raise(s, v);
        }
    }
    for k in world.war.colonial.iter().filter(|k| !k.peace) {
        for s in k.regions.iter().filter_map(|&r| region_state(r)) {
            raise(s, WHOLE as u16);
        }
    }
    out
}

fn countries(setup: &TensionSetup, world: &GameWorld) -> Vec<Country> {
    let n = world.econ.markets.len();
    let mut people = vec![0i64; n];
    let mut men = vec![0i64; n];
    for (i, r) in world.econ.regions.iter().enumerate() {
        let m = usize::from(r.market);
        if m >= n {
            continue;
        }
        if !r.colony {
            people[m] += r.population();
        }
        men[m] += world.war.soldiers.get(i).copied().unwrap_or(0).max(0);
    }
    let hardness = effect_index("discrimination");
    (0..n)
        .map(|c| {
            let m = &world.econ.markets[c];
            let (gdp, revenue) = (m.gdp_last_year.raw(), m.budget.revenue_avg.raw());
            let mut hard = 0;
            let mut targeted = Vec::new();
            if let (Some(e), Some(table)) = (hardness, &setup.communities)
                && c < world.politics.laws.len()
            {
                let fx = effects_in_force(&setup.politics, &world.politics, c, Scope::Targeted);
                hard = fx[e].clamp(0, 1000);
                for (_, ids) in world.politics.targets.get(c).into_iter().flatten() {
                    targeted.extend(
                        (ids.iter())
                            .filter_map(|k| table.keys.iter().position(|x| x == k))
                            .map(|i| i as u16),
                    );
                }
                targeted.sort_unstable();
                targeted.dedup();
            }
            let w = setup.rules.war;
            let losing = (world.war.fighting.support_of(c as u16)).map_or(0, |s| w.at(s.value));
            let memory = world.war_memory.occupation(c as u16).clamp(0, 1000) * w.weight / 1000;
            Country {
                legitimacy: i32::from(world.politics.legitimacy(c)),
                taxes: share(revenue.saturating_mul(52), gdp),
                hard,
                targeted,
                war: losing.max(memory),
                called: share(men[c], people[c]),
            }
        })
        .collect()
}

/// The causes of every state today, sorted by (country, state), with its tension in `before`: a
/// state measured for the first time starts at its target, one that changed hands keeps what it
/// had.
fn measured(setup: &TensionSetup, world: &GameWorld, before: &TensionState) -> Vec<Tension> {
    let r = &setup.rules;
    let all = countries(setup, world);
    let under: BTreeSet<u32> = (world.war.fighting.occupied.iter())
        .map(|o| o.region)
        .collect();
    let mut grounds: BTreeMap<(u16, u16), Ground> = BTreeMap::new();
    for (i, region) in world.econ.regions.iter().enumerate() {
        let Some(country) = all.get(usize::from(region.market)) else {
            continue;
        };
        if region.colony {
            continue;
        }
        let g = grounds.entry((region.market, region.state)).or_default();
        g.facts.add_region(&setup.cat, (None, None), region);
        if under.contains(&(i as u32)) {
            g.occupied += region.population();
        }
        if country.hard > 0
            && !country.targeted.is_empty()
            && let Some(rows) = world.demography.communities.get(i)
        {
            g.targeted += (rows.by_community().iter())
                .filter(|(id, _)| country.targeted.binary_search(id).is_ok())
                .map(|(_, n)| *n)
                .sum::<i64>();
        }
    }
    let heat = heat(setup, world, before);
    let held: BTreeMap<u16, u16> = before.states.iter().map(|t| (t.state, t.value)).collect();
    let everyone = [1000u16; P];
    let mut out = Vec::with_capacity(grounds.len());
    for ((c, state), g) in &grounds {
        let people = g.facts.population();
        if people <= 0 {
            continue;
        }
        let k = &all[usize::from(*c)];
        let met = (g.facts.indicator(measure::NEEDS_MET, &everyone)).unwrap_or(WHOLE);
        let lords = (g
            .facts
            .indicator(measure::LANDOWNER_INCOME_SHARE, &everyone))
        .unwrap_or(0);
        let on_land = share(
            g.facts.size[prof::PEASANT] + g.facts.size[prof::FARM_LABORER],
            people,
        );
        let land_people = i32::from(r.land_people);
        let hit = k.hard * share(g.targeted, people) / 1000;
        let worst = (setup.neighbours.get(state).into_iter().flatten())
            .filter_map(|s| heat.get(s))
            .max()
            .copied()
            .unwrap_or(0);
        let occupied = share(g.occupied, people) * r.war.weight / 1000;
        let parts = [
            r.hunger.at(met),
            r.land.at(lords) * on_land.min(land_people) / land_people,
            r.discrimination.at(hit),
            r.government.at(k.legitimacy),
            r.taxes.at(k.taxes),
            k.war.max(occupied),
            r.call_up.at(k.called),
            r.neighbours.at(i32::from(worst)),
        ]
        .map(|p| p.clamp(0, WHOLE) as u16);
        let mut t = Tension {
            country: *c,
            state: *state,
            value: 0,
            parts,
        };
        t.value = (before.of(*c, *state).map(|x| x.value))
            .or_else(|| held.get(state).copied())
            .unwrap_or_else(|| t.target());
        out.push(t);
    }
    out
}

/// A month of the tension everywhere.
pub fn month(setup: &TensionSetup, world: &GameWorld) -> TensionState {
    let mut states = measured(setup, world, &world.tension);
    for t in &mut states {
        t.value = next(&setup.rules, t.value, t.target());
    }
    TensionState { states }
}

/// A state as the lens, the state's window and the notices show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateReading {
    pub state: u16,
    pub value: u16,
    pub target: u16,
    pub rung: Rung,
    /// The causes that weigh, the heaviest first; none for a colony, whose causes are its
    /// movement's (`borders::independence::demands_of`).
    pub causes: Vec<(Cause, u16)>,
    /// The candidate of the colonial unit whose movement this is.
    pub unit: Option<String>,
    pub people: i64,
    pub soldiers: i64,
    /// The soldiers that would hold the state at this tension; `None` without the war's data.
    pub needed: Option<i64>,
}

impl StateReading {
    /// Soldiers there over those that would hold the state, per mille; `None` with no measure.
    pub fn control(&self) -> Option<i32> {
        match self.needed? {
            n if n <= 0 => Some(WHOLE),
            n => Some(share(self.soldiers, n)),
        }
    }
}

/// Every state `country` holds, its colonies included, sorted by state. Before the first month is
/// reckoned (the opening, a save of before the switch) the causes are measured on the spot, so no
/// screen opens empty.
pub fn reading(setup: &TensionSetup, world: &GameWorld, country: u16) -> Vec<StateReading> {
    let fresh;
    let states: &[Tension] = if world.tension.is_empty() {
        fresh = measured(setup, world, &world.tension);
        &fresh
    } else {
        &world.tension.states
    };
    let mut there: BTreeMap<(u16, bool), (i64, i64)> = BTreeMap::new();
    for (i, r) in world.econ.regions.iter().enumerate() {
        if r.market == country {
            let e = there.entry((r.state, r.colony)).or_default();
            e.0 += r.population();
            e.1 += world.war.soldiers.get(i).copied().unwrap_or(0).max(0);
        }
    }
    let needed = |people: i64, v: u16| {
        let (calm, hostile) = setup.garrison?;
        let per_mille = i64::from(calm) + i64::from(hostile - calm) * i64::from(v) / 1000;
        Some(people.max(0) * per_mille / 1000)
    };
    let mut out = Vec::new();
    for t in states.iter().filter(|t| t.country == country) {
        let Some(&(people, soldiers)) = there.get(&(t.state, false)) else {
            continue;
        };
        out.push(StateReading {
            state: t.state,
            value: t.value,
            target: t.target(),
            rung: rung(&setup.rules, t.value),
            causes: t.causes(),
            unit: None,
            people,
            soldiers,
            needed: needed(people, t.value),
        });
    }
    for u in (world.independence.units.iter()).filter(|u| u.owner == country) {
        let states: BTreeSet<u16> = (u.regions.iter())
            .filter_map(|&r| world.econ.regions.get(r as usize).map(|r| r.state))
            .collect();
        let v = of_unit(setup, u.mobilized);
        for state in states {
            let Some(&(people, soldiers)) = there.get(&(state, true)) else {
                continue;
            };
            out.push(StateReading {
                state,
                value: v,
                target: v,
                rung: rung(&setup.rules, v),
                causes: Vec::new(),
                unit: Some(u.key.clone()),
                people,
                soldiers,
                needed: needed(people, v),
            });
        }
    }
    out.sort_by(|a, b| (a.state, &a.unit).cmp(&(b.state, &b.unit)));
    out
}

/// The monthly reckoning.
pub struct TensionMonth {
    pub setup: Arc<TensionSetup>,
}

impl System<GameWorld> for TensionMonth {
    type Changes = TensionState;

    fn name(&self) -> &'static str {
        "state_tension"
    }

    /// After the demography's month (day 15), which builds the communities of each state.
    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 20 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .read(crate::demography::DEMOGRAPHY)
            .read(crate::borders::independence::INDEPENDENCE)
            .read(crate::war::state::WAR)
            .write(TENSION)
    }

    fn compute(&self, _ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        month(&self.setup, world)
    }

    fn apply(&self, _ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        world.tension = changes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> TensionRules {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/politics/tension.ron"
        );
        ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn the_file_holds() {
        assert_eq!(rules().check(), None);
    }

    #[test]
    fn a_slope_runs_either_way_and_stops_at_its_ends() {
        let down = Slope {
            from: 650,
            full: 250,
            weight: 200,
        };
        assert_eq!(
            [700, 650, 450, 250, 0].map(|v| down.at(v)),
            [0, 0, 100, 200, 200]
        );
        let up = Slope {
            from: 100,
            full: 300,
            weight: 100,
        };
        assert_eq!(
            [0, 100, 200, 300, 900].map(|v| up.at(v)),
            [0, 0, 50, 100, 100]
        );
    }

    #[test]
    fn it_rises_faster_than_it_falls_and_arrives() {
        let r = rules();
        let months = |from: u16, to: u16| {
            let half = (from + to) / 2;
            (1..200)
                .find(|&n| {
                    let v = after(&r, from, to, n);
                    if to > from { v >= half } else { v <= half }
                })
                .unwrap()
        };
        let (up, down) = (months(0, 1000), months(1000, 0));
        assert!((13..=15).contains(&up), "{up}");
        assert!((21..=25).contains(&down), "{down}");
        assert_eq!(after(&r, 0, 700, 600), 700);
        assert_eq!(after(&r, 700, 0, 600), 0);
    }

    #[test]
    fn the_heaviest_cause_comes_first() {
        let t = Tension {
            country: 0,
            state: 1,
            value: 0,
            parts: [10, 200, 0, 150, 0, 0, 10, 0],
        };
        assert_eq!(t.target(), 370);
        assert_eq!(
            t.causes(),
            vec![
                (Cause::Land, 200),
                (Cause::Government, 150),
                (Cause::Hunger, 10),
                (Cause::CallUp, 10),
            ]
        );
    }
}
