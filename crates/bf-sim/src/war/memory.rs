//! The memory of war (switch `war_memory`, the owner's FN8; `docs/war.pt-BR.md`, "A memória da
//! guerra (FN8)"): what a country's people remember of a war against another, its dead and the
//! land the enemy held. Gradual by cohort, as in life: the people who lived the war keep it and
//! take it with them when they die; those born after do not bring it (no part handed down in this
//! first version). So the memory falls each month by the share of the country's people who died
//! that month, the death rate the demography measures.
//!
//! - While a country is at war, its memory against the leader of the other side is at least what
//!   the war has done to it so far: its dead of the war per million of its people (whole at
//!   `killed_full`) and the share of its people under the enemy (whole at all of them).
//! - The memory enters the relations as its own term (`relations.ron`, `weights.memory`): the
//!   hostility of the pair grows with the larger memory of either against the other.
//! - The memory of occupation feeds revisionism: the year's lost territory the politics reads
//!   (`polity`, `lost_territory`) is at least the country's largest memory of occupation.

use std::collections::BTreeMap;

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::schedule::{Cadence, TickCtx};
use serde::{Deserialize, Serialize};

use crate::access::{Rule, view};
use crate::demography::DemographyState;
use crate::econ::Economy;

use super::state::WarState;

/// A whole memory, in the state's unit (per million).
pub const WHOLE: u32 = 1_000_000;

/// `data/diplomacy/relations.ron`, `war_memory`. DESIGN VALUE.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryRules {
    /// The dead of a war per million of the country's people that give a whole memory of
    /// losses.
    pub killed_full: u32,
    /// Keeps who broke away from whom ([`WarMemory::apart`]); written by `GameData::rules_with`
    /// for `Switches::war_wakes_colonies`, never read from the data.
    #[serde(default)]
    pub keeps_apart: bool,
}

/// What `country` remembers of its wars against `against`, each per million of a whole memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    pub country: u16,
    pub against: u16,
    /// Of its dead.
    pub losses: u32,
    /// Of its people under the enemy.
    pub occupation: u32,
}

impl Memory {
    /// The memory as one term, 0 to 1000: the larger of its two parts.
    pub fn term(&self) -> i32 {
        (self.losses.max(self.occupation) / 1000) as i32
    }
}

/// The memories, sorted by (country, against); empty with the switch off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarMemory {
    pub pairs: Vec<Memory>,
    /// (country, who broke away from it): the wars of a metropole against its colony and of a
    /// government against its rebels, kept after the war is over. Sorted; empty without
    /// [`MemoryRules::keeps_apart`].
    #[serde(default)]
    pub apart: Vec<(u16, u16)>,
}

impl WarMemory {
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty() && self.apart.is_empty()
    }

    /// Whether `against` broke away from `country` in a war.
    pub fn broke_away(&self, country: u16, against: u16) -> bool {
        self.apart.binary_search(&(country, against)).is_ok()
    }

    /// The memory of `country` against `against`.
    pub fn of(&self, country: u16, against: u16) -> Option<&Memory> {
        self.pairs
            .binary_search_by_key(&(country, against), |m| (m.country, m.against))
            .ok()
            .map(|i| &self.pairs[i])
    }

    /// The hostility term of a pair, 0 to 1000: the larger memory of either against the other.
    pub fn term(&self, a: u16, b: u16) -> i32 {
        self.of(a, b)
            .map_or(0, Memory::term)
            .max(self.of(b, a).map_or(0, Memory::term))
    }

    /// `country`'s largest memory of occupation, per mille of a whole one.
    pub fn occupation(&self, country: u16) -> i32 {
        self.pairs
            .iter()
            .filter(|m| m.country == country)
            .map(|m| (m.occupation / 1000) as i32)
            .max()
            .unwrap_or(0)
    }
}

impl HashState for WarMemory {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.pairs.len());
        for m in &self.pairs {
            h.write_u16(m.country);
            h.write_u16(m.against);
            h.write_u32(m.losses);
            h.write_u32(m.occupation);
        }
        // Worlds without the record keep their hash.
        if !self.apart.is_empty() {
            h.write_len(self.apart.len());
            for (c, x) in &self.apart {
                h.write_u16(*c);
                h.write_u16(*x);
            }
        }
    }
}

/// Each market's deaths last month per million of its people: the regions' yearly death rates
/// (`demography::Vital::deaths`, per thousand) weighted by their people, over twelve.
pub fn deaths_per_million(econ: &Economy, demography: &DemographyState) -> Vec<u32> {
    let n = econ.markets.len();
    let mut dead = vec![0i128; n];
    let mut people = vec![0i128; n];
    for (ri, r) in econ.regions.iter().enumerate() {
        let m = usize::from(r.market);
        let Some(v) = demography.vital.get(ri) else {
            continue;
        };
        if m >= n {
            continue;
        }
        let p = i128::from(r.population().max(0));
        // deaths per thousand a year (Fixed, raw per million) × people.
        dead[m] += i128::from(v.deaths.raw().max(0)) * p;
        people[m] += p;
    }
    dead.iter()
        .zip(&people)
        .map(|(&d, &p)| {
            if p > 0 {
                // raw per thousand × 1000 (Fixed) → per million a year: d / p; a month: / 12.
                (d / p / 12).clamp(0, i128::from(WHOLE)) as u32
            } else {
                0
            }
        })
        .collect()
}

/// The enemy whose war `c` remembers: the leader of the other side of its first war.
fn enemy(war: &WarState, c: u16, states_only: bool) -> Option<u16> {
    let mut wars = war.conflicts.wars.iter();
    wars.find_map(|w| {
        if states_only && war.colonial.iter().any(|k| k.war == w.id) {
            return None;
        }
        if w.side_a.contains(&c) {
            w.side_b.first().copied()
        } else if w.side_b.contains(&c) {
            w.side_a.first().copied()
        } else {
            None
        }
    })
}

/// A month: the memories fall by the month's deaths, then the wars under way leave theirs.
pub fn month(rules: &MemoryRules, world: MemoryReads<'_>) -> WarMemory {
    let deaths = deaths_per_million(world.econ, world.demography);
    let mut out: BTreeMap<(u16, u16), (u32, u32)> = BTreeMap::new();
    for m in &world.war_memory.pairs {
        let d = u64::from(deaths.get(usize::from(m.country)).copied().unwrap_or(0));
        let fall = |v: u32| (u64::from(v) - u64::from(v) * d / u64::from(WHOLE)) as u32;
        out.insert((m.country, m.against), (fall(m.losses), fall(m.occupation)));
    }
    for (c, i) in &world.war.record.inputs {
        // The dead are of all its wars: with the record of who broke away, a war between states
        // takes them before a colonial or a civil one.
        let state = if rules.keeps_apart {
            enemy(world.war, *c, true)
        } else {
            None
        };
        let Some(against) = state.or_else(|| enemy(world.war, *c, false)) else {
            continue;
        };
        let losses = (u128::from(i.killed_per_million) * u128::from(WHOLE)
            / u128::from(rules.killed_full.max(1)))
        .min(u128::from(WHOLE)) as u32;
        let occupation = (i64::from(i.occupied.clamp(0, 1000)) * 1000) as u32;
        let e = out.entry((*c, against)).or_default();
        e.0 = e.0.max(losses);
        e.1 = e.1.max(occupation);
    }
    let mut apart = world.war_memory.apart.clone();
    if rules.keeps_apart {
        apart.extend(world.war.colonial.iter().map(|k| (k.owner, k.colony)));
        apart.sort_unstable();
        apart.dedup();
    }
    WarMemory {
        apart,
        pairs: out
            .into_iter()
            .filter(|(_, (l, o))| *l > 0 || *o > 0)
            .map(|((country, against), (losses, occupation))| Memory {
                country,
                against,
                losses,
                occupation,
            })
            .collect(),
    }
}

view! {
    /// What the month of the memories reads.
    pub struct MemoryReads reads { econ, demography, war, war_memory }
}

view! {
    /// What it writes.
    pub struct MemoryWrites writes { war_memory } reads {}
}

/// The monthly step (`Switches::war_memory`).
pub struct MemoryMonth {
    pub rules: MemoryRules,
}

impl Rule for MemoryMonth {
    type Reads<'a> = MemoryReads<'a>;
    type Writes<'a> = MemoryWrites<'a>;
    type Changes = Option<WarMemory>;

    fn name(&self) -> &'static str {
        "war_memory"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 8 }
    }

    fn compute(&self, _ctx: &TickCtx, world: MemoryReads<'_>) -> Self::Changes {
        let next = month(&self.rules, world);
        (next != *world.war_memory).then_some(next)
    }

    fn apply(&self, _ctx: &TickCtx, changes: Self::Changes, world: MemoryWrites<'_>) {
        if let Some(m) = changes {
            *world.war_memory = m;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The access the views give is the one this system declared by hand.
    #[test]
    fn the_scheduler_gets_the_access_of_the_views() {
        use laplace_schelling::schedule::{Access, System};
        let rules = MemoryRules {
            killed_full: 1,
            keeps_apart: false,
        };
        let by_hand = Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::demography::DEMOGRAPHY)
            .read(crate::war::state::WAR)
            .write(crate::war::state::WAR);
        let typed = crate::access::Typed(MemoryMonth { rules }).access();
        assert_eq!(typed.reads(), by_hand.reads());
        assert_eq!(typed.writes(), by_hand.writes());
    }

    #[test]
    fn the_term_is_the_larger_memory_of_either() {
        let w = WarMemory {
            apart: Vec::new(),
            pairs: vec![
                Memory {
                    country: 1,
                    against: 2,
                    losses: 300_000,
                    occupation: 600_000,
                },
                Memory {
                    country: 2,
                    against: 1,
                    losses: 100_000,
                    occupation: 0,
                },
            ],
        };
        assert_eq!(w.term(1, 2), 600);
        assert_eq!(w.term(2, 1), 600);
        assert_eq!(w.term(1, 3), 0);
        assert_eq!(w.occupation(1), 600);
        assert_eq!(w.occupation(2), 0);
    }
}
