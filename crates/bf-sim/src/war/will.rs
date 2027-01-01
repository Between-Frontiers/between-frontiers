//! Who still wants the war, at the table of treaties (`Switches::war_will`; docs/treaties.pt-BR.md,
//! "Quem ainda quer a guerra"). A government that wants out answers a peace as before: the end of
//! the war is worth its forces' cost to it. One that does not want out:
//!
//! - declared on, and holding no land of the enemy: signs a peace that takes nothing from it, and
//!   the end of the war pays for no concession, of land above all;
//! - that declared, or that holds land of the enemy: signs only what gives it something, or its own
//!   demand (`treaty_table::own_victory`);
//! - once neither side has taken land for a year ([`WillRule::still_weeks`]), the second answers as
//!   the first.
//!
//! The wars of the colonies and the civil wars keep their own rules (`war::colonial`).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::catalogue::Military;
use super::crisis::War;
use crate::game::GameWorld;
use crate::treaty::{ClauseCatalogue, ClauseKind, Proposal};

/// `data/military/war.ron`, `support.will`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WillRule {
    /// Weeks without land taken after which who attacks accepts a peace at no loss.
    pub still_weeks: u32,
    /// Land taken in those weeks counts from this share of its owner's people, per mille.
    pub still_share: u32,
}

/// The rule with what says that a government wants out ([`super::support::SupportRules`]).
#[derive(Clone, Debug)]
pub struct WarWill {
    pub rule: WillRule,
    /// Below this support the AI wants out (`SupportRules::peace`).
    pub peace: i32,
    /// And below this share of the enemy's combat power, per mille; 0 off.
    pub peace_ratio: u32,
    /// `SupportRules::declarer_fights_on`.
    pub declarer_fights_on: bool,
    pub military: Arc<Military>,
    /// `Switches::land_price_in_war`: what the land asked of who wants out costs, and the first
    /// week of a war read as the others. `None` off.
    pub land: Option<super::ceded::LandRule>,
    /// `SupportRules::end_years`: what the end of the war is worth to who wants out.
    pub end_years: u32,
    /// The support a war starts with: declared on, declaring with a cause, and without one.
    pub start: [i32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    /// Its government fell, its support is spent, or its forces are far below the enemy's.
    WantsOut,
    /// Declared on, holding no land of the enemy.
    Holds,
    /// Declared the war, or holds land of the enemy.
    Fights,
    /// As [`Stance::Fights`], in a war where no land changed hands for a year.
    Stalled,
}

/// What a country's answer to a peace reads of its war, for the rule and for the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub war: u32,
    pub stance: Stance,
    /// Whether it is on the side that declared: the demand at stake (`War::demand`) is its own.
    pub declared: bool,
    /// Whether its side holds land of the enemy's.
    pub occupies: bool,
    /// Its war support, per mille, and the value below which it wants out.
    pub support: i32,
    pub peace: i32,
}

/// How `party` stands in its war against a party of the other side of `p`; `None` without such a
/// war, with the switch off, or in a colonial or civil war.
pub fn reading(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
) -> Option<Reading> {
    let will = cat.war_will.as_ref()?;
    let index = |t: &str| {
        let mut all = world.countries.iter();
        all.position(|(_, c)| c.tag == t).map(|i| i as u16)
    };
    let me = index(party)?;
    let others: Vec<u16> = if p.side_a.iter().any(|t| t == party) {
        &p.side_b
    } else {
        &p.side_a
    }
    .iter()
    .filter_map(|t| index(t))
    .collect();
    let (war, mine, theirs) = world.war.conflicts.wars.iter().find_map(|w| {
        let (mine, theirs) = sides(w, me)?;
        (others.iter().any(|o| theirs.contains(o))).then_some((w, mine, theirs))
    })?;
    if world.war.colonial.iter().any(|k| k.war == war.id) {
        return None;
    }
    let declared = war.side_a.contains(&me);
    let (support, wants_out) = match world.war.fighting.support_of(me) {
        Some(s) => {
            let weak = || {
                will.peace_ratio > 0
                    && power_ratio(&will.military, world, war, me) < will.peace_ratio
                    && !(will.declarer_fights_on && declared)
            };
            let out = s.fallen.is_some() || s.value < will.peace || weak();
            (s.value, out)
        }
        // The support is first counted at the end of the war's first week: until then nobody
        // wants out of it.
        None if will.land.is_some() => {
            let cause = || {
                let mut enemies = p.side_a.iter().chain(&p.side_b);
                enemies.any(|e| e != party && world.treaties.cause(party, e).is_positive())
            };
            let [attacked, with_cause, without] = will.start;
            let start = match declared {
                false => attacked,
                true if cause() => with_cause,
                true => without,
            };
            (start, false)
        }
        None => return None,
    };
    let occupies = holds_land(world, mine, theirs);
    let stance = if wants_out {
        Stance::WantsOut
    } else if !declared && !occupies {
        Stance::Holds
    } else if still(world, &will.rule, war) {
        Stance::Stalled
    } else {
        Stance::Fights
    };
    Some(Reading {
        war: war.id,
        stance,
        declared,
        occupies,
        support,
        peace: will.peace,
    })
}

/// Whether `party` is at war against the other side of `p` and does not want out of it.
pub fn fights_on(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal, party: &str) -> bool {
    reading(world, cat, p, party).is_some_and(|r| r.stance != Stance::WantsOut)
}

/// Whether `p` takes land without a price from `party` while its government does not want out of
/// the war. The land for sale in peace has its price here too (`treaty_table::land_sold`): the
/// account answers for it.
pub fn keeps_land(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal, party: &str) -> bool {
    p.clauses.iter().enumerate().any(|(i, c)| {
        moves_land(&c.kind)
            && crate::treaty::side_members(&c.giver, p).contains(&party)
            && crate::treaty_table::land_sold(world, cat, p, i).is_none()
    }) && fights_on(world, cat, p, party)
}

/// Whether `p` gives land to `party`: something for its war, though the account has no price
/// for it.
pub fn gains_land(p: &Proposal, party: &str) -> bool {
    p.clauses.iter().any(|c| {
        matches!(c.kind, ClauseKind::CedeStates { .. } | ClauseKind::Union)
            && crate::treaty::side_members(&c.receiver, p).contains(&party)
            && !crate::treaty::side_members(&c.giver, p).contains(&party)
    })
}

fn moves_land(kind: &ClauseKind) -> bool {
    matches!(
        kind,
        ClauseKind::CedeStates { .. } | ClauseKind::ReleaseCountry { .. } | ClauseKind::Union
    )
}

/// `m`'s side of `w` and the other.
fn sides(w: &War, m: u16) -> Option<(&[u16], &[u16])> {
    if w.side_a.contains(&m) {
        Some((&w.side_a, &w.side_b))
    } else if w.side_b.contains(&m) {
        Some((&w.side_b, &w.side_a))
    } else {
        None
    }
}

/// The combat power of `m`'s side of `w` over the other's, per mille (IA14).
pub fn power_ratio(mil: &Military, world: &GameWorld, w: &War, m: u16) -> u32 {
    let power = |side: &[u16]| -> i128 {
        side.iter()
            .map(|&x| {
                let p = super::crisis::combat_power(mil, &world.war, usize::from(x));
                i128::from(p.raw().max(0))
            })
            .sum()
    };
    let (mine, theirs) = if w.side_a.contains(&m) {
        (power(&w.side_a), power(&w.side_b))
    } else {
        (power(&w.side_b), power(&w.side_a))
    };
    (mine * 1000 / theirs.max(1)).min(1_000_000) as u32
}

/// Whether a country of `mine` holds a region of a country of `theirs`.
fn holds_land(world: &GameWorld, mine: &[u16], theirs: &[u16]) -> bool {
    world.war.fighting.control.iter().any(|&(r, by)| {
        mine.contains(&by)
            && (world.econ.regions.get(r as usize)).is_some_and(|x| theirs.contains(&x.market))
    })
}

/// Whether the war stands still: both leaders at war for [`WillRule::still_weeks`], and the
/// regions either side took from the other in that time, and still holds, have less than
/// [`WillRule::still_share`] of the people of each owner. Land won back leaves no trace
/// (`Fighting::occupied`) and does not count.
fn still(world: &GameWorld, rule: &WillRule, w: &War) -> bool {
    let f = &world.war.fighting;
    let weeks = |side: &[u16]| {
        let leader = side.first().and_then(|&m| f.support_of(m));
        leader.map_or(0, |s| s.weeks)
    };
    if weeks(&w.side_a).min(weeks(&w.side_b)) < rule.still_weeks {
        return false;
    }
    let mut lost: std::collections::BTreeMap<u16, i64> = Default::default();
    for o in f.occupied.iter().filter(|o| o.weeks < rule.still_weeks) {
        let Some(r) = world.econ.regions.get(o.region as usize) else {
            continue;
        };
        if sides(w, r.market).is_some_and(|(_, enemy)| enemy.contains(&o.by)) {
            *lost.entry(r.market).or_default() += r.population().max(0);
        }
    }
    lost.into_iter().all(|(owner, n)| {
        let own = world.econ.regions.iter().filter(|r| r.market == owner);
        let all: i64 = own.map(|r| r.population().max(0)).sum();
        i128::from(n) * 1000 < i128::from(all) * i128::from(rule.still_share)
    })
}
