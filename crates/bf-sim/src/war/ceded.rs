//! What the land asked in a peace costs to a government that wants out of the war and has not
//! fallen (`Switches::land_price_in_war`; docs/treaties.pt-BR.md, "A terra cedida na paz").
//!
//! - Free: a state the enemy holds, or that who receives it claims (`data/diplomacy/claims.ron`),
//!   in the claim's dates. What the country itself offered is credited by the table
//!   (`treaty_table::respond_to`).
//! - Any other state has a price in years of its value added, that falls with the support for the
//!   war and with the share of the people under the enemy, and never reaches zero. A colony costs
//!   a share of it. The end of the war alone never pays for more than [`paid_share`] of the
//!   country's land, however dear its forces are: past that the price rises with what they cost.
//!
//! Who does not want out gives no land ([`super::will::keeps_land`]); a fallen government gives
//! what is asked.

use laplace_schelling::Fixed;
use serde::{Deserialize, Serialize};

use super::will::{Reading, Stance, reading};
use crate::game::GameWorld;
use crate::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, side_members};

/// `data/military/war.ron`, `support.land`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandRule {
    /// The price with no support left or the whole country occupied, thousandths of a year of the
    /// state's value added.
    pub floor: u32,
    /// The price at full support with nothing occupied, the same unit.
    pub full: u32,
    /// What a colony costs of it, per mille.
    pub colony: u32,
    /// The share of its land the end of the war pays for with no support left, per mille of what
    /// its states add in a year (a colony by `colony`).
    pub share: u32,
}

/// A state with a price: its owner does not give it for nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Priced {
    pub clause: usize,
    pub state: String,
    pub price: Fixed,
}

/// Thousandths of a year of value added a state costs, with the support and the occupied share of
/// the people per mille.
pub fn rate(rule: &LandRule, support: i32, occupied: i32, colony: bool) -> i64 {
    let part = |x: i32| i64::from(x.clamp(0, 1000));
    let slope = i64::from(rule.full.saturating_sub(rule.floor));
    let k = i64::from(rule.floor) + slope * part(support) * (1000 - part(occupied)) / 1_000_000;
    let k = if colony {
        k * i64::from(rule.colony) / 1000
    } else {
        k
    };
    k.max(1)
}

/// The share of its land, per mille, the end of the war pays for: `share` times the square of the
/// support lost, the people occupied counted as lost. The square keeps it small in a country that
/// only begins to tire.
pub fn paid_share(rule: &LandRule, support: i32, occupied: i32) -> i64 {
    let part = |x: i32| i64::from(x.clamp(0, 1000));
    let lost = 1000 - part(support) * (1000 - part(occupied)) / 1000;
    (i64::from(rule.share) * lost * lost / 1_000_000).max(1)
}

/// How `party` stands, when the land it gives in `p` has the price of this module.
fn sells(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
) -> Option<(LandRule, Reading, u16)> {
    let rule = cat.war_will.as_ref()?.land?;
    let r = reading(world, cat, p, party)?;
    let me = index(world, party)?;
    let fallen = (world.war.fighting.support_of(me)).is_some_and(|s| s.fallen.is_some());
    (r.stance == Stance::WantsOut && !fallen).then_some((rule, r, me))
}

/// The states `party` gives in `p` that have a price, by clause; empty when none has.
pub fn priced(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal, party: &str) -> Vec<Priced> {
    let gives = |c: &Clause| {
        matches!(
            c.kind,
            ClauseKind::CedeStates { .. } | ClauseKind::ReleaseCountry { .. } | ClauseKind::Union
        ) && side_members(&c.giver, p).contains(&party)
    };
    if !p.clauses.iter().any(gives) {
        return Vec::new();
    }
    let Some((rule, now, me)) = sells(world, cat, p, party) else {
        return Vec::new();
    };
    let Some(sale) = cat.land_lock.as_ref().and_then(|l| l.sale.as_ref()) else {
        return Vec::new();
    };
    let year = world.econ.history.last().map_or(i32::MIN, |h| h.year + 1);
    let held = |ri: usize| holder(world, me, ri).is_some();
    let occupied = occupied_share(world, me);
    let settled = |r: &crate::econ::Region| r.pops.iter().any(|p| p.size > 0);
    let added = |of: &[u32]| crate::borders::independence::value_added_year(&sale.goods, world, of);
    // What its whole land adds in a year, each colony by its share.
    let land = |colony: bool| -> Fixed {
        let own = world.econ.regions.iter().enumerate();
        let own = own.filter(|(_, r)| r.market == me && r.colony == colony && settled(r));
        added(&own.map(|(ri, _)| ri as u32).collect::<Vec<_>>())
    };
    let land = land(false) + land(true).mul_ratio(i64::from(rule.colony), 1000);
    let end_years = cat.war_will.as_ref().map_or(0, |w| w.end_years);
    let end = super::third::forces_cost_year(world, me).mul_ratio(i64::from(end_years), 1000);
    let paid = land.mul_ratio(paid_share(&rule, now.support, occupied), 1000);
    let mut out = Vec::new();
    for (clause, c) in p.clauses.iter().enumerate().filter(|(_, c)| gives(c)) {
        let to = side_members(&c.receiver, p);
        let claimed = |key: &String| {
            sale.claims.iter().any(|x| {
                x.holder == party
                    && to.contains(&x.claimant.as_str())
                    && x.from <= year
                    && x.until.is_none_or(|u| u >= year)
                    && x.states.contains(key)
            })
        };
        let named: Option<&Vec<String>> = match &c.kind {
            ClauseKind::CedeStates { states } | ClauseKind::ReleaseCountry { states, .. } => {
                Some(states)
            }
            _ => None,
        };
        for (key, id) in sale.ids.iter() {
            if named.is_some_and(|n| !n.contains(key)) || claimed(key) {
                continue;
            }
            let mut all = world.econ.regions.iter().enumerate();
            let Some((ri, r)) = all.find(|(_, r)| r.state == *id && r.market == me) else {
                continue;
            };
            if held(ri) || !settled(r) {
                continue;
            }
            let year = added(&[ri as u32]);
            if year > Fixed::ZERO {
                let k = rate(&rule, now.support, occupied, r.colony);
                let least = year.mul_ratio(k, 1000);
                // At this price the end of the war buys `paid` of the land and no more.
                let weight = if r.colony {
                    i64::from(rule.colony)
                } else {
                    1000
                };
                let by_end = if paid > Fixed::ZERO {
                    year.mul_ratio(weight, 1000).mul_div(end, paid)
                } else {
                    Fixed::ZERO
                };
                out.push(Priced {
                    clause,
                    state: key.clone(),
                    price: least.max(by_end).max(Fixed::EPSILON),
                });
            }
        }
    }
    out
}

/// What the land of each clause costs `party`, below zero.
pub fn lines(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
) -> Vec<(usize, Fixed)> {
    let mut out: Vec<(usize, Fixed)> = Vec::new();
    for s in priced(world, cat, p, party) {
        match out.last_mut() {
            Some((ci, sum)) if *ci == s.clause => *sum -= s.price,
            _ => out.push((s.clause, -s.price)),
        }
    }
    out
}

/// `p` without the priced states that keep `party` from signing, the fewest and cheapest that do;
/// `None` when no such change is enough. `short`: what its balance lacks to sign, zero when it
/// signs. A state of `own`, its own offer, stays.
pub fn trimmed(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
    own: Option<&Proposal>,
    short: impl Fn(&Proposal) -> Fixed,
) -> Option<Proposal> {
    let offered = |key: &String| {
        own.is_some_and(|o| {
            o.clauses.iter().any(|c| {
                matches!(&c.kind, ClauseKind::CedeStates { states } if states.contains(key))
                    && side_members(&c.giver, o).contains(&party)
            })
        })
    };
    let mut left = priced(world, cat, p, party);
    left.retain(|s| {
        matches!(p.clauses[s.clause].kind, ClauseKind::CedeStates { .. }) && !offered(&s.state)
    });
    left.sort_by(|a, b| a.price.cmp(&b.price).then(a.state.cmp(&b.state)));
    let without = |gone: &[Priced]| {
        let mut q = p.clone();
        for (i, c) in q.clauses.iter_mut().enumerate() {
            if let ClauseKind::CedeStates { states } = &mut c.kind {
                states.retain(|k| !gone.iter().any(|g| g.clause == i && g.state == *k));
            }
        }
        (q.clauses)
            .retain(|c| !matches!(&c.kind, ClauseKind::CedeStates { states } if states.is_empty()));
        q
    };
    let mut gone = Vec::new();
    let mut lack = short(p);
    while lack > Fixed::ZERO && !left.is_empty() {
        // The cheapest that covers what is missing; none does alone: the dearest, and go on.
        let mut need = lack;
        while need > Fixed::ZERO && !left.is_empty() {
            let at = (left.iter().position(|s| s.price >= need)).unwrap_or(left.len() - 1);
            let s = left.remove(at);
            need -= s.price;
            gone.push(s);
        }
        lack = short(&without(&gone));
    }
    let q = without(&gone);
    (lack <= Fixed::ZERO && !gone.is_empty() && !q.clauses.is_empty()).then_some(q)
}

fn index(world: &GameWorld, tag: &str) -> Option<u16> {
    (world.countries.iter().position(|(_, c)| c.tag == tag)).map(|i| i as u16)
}

/// The enemy of `me` that holds region `ri`, if one does.
fn holder(world: &GameWorld, me: u16, ri: usize) -> Option<u16> {
    let control = &world.war.fighting.control;
    let by = control.iter().find(|(r, _)| *r as usize == ri)?.1;
    world.war.conflicts.at_war(me, by).then_some(by)
}

/// The share of `me`'s people under an enemy, per mille.
pub fn occupied_share(world: &GameWorld, me: u16) -> i32 {
    let (mut all, mut under) = (0_i64, 0_i64);
    for (ri, r) in world.econ.regions.iter().enumerate() {
        if r.market == me {
            let n = r.population().max(0);
            all += n;
            if holder(world, me, ri).is_some() {
                under += n;
            }
        }
    }
    (i128::from(under) * 1000 / i128::from(all.max(1))) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_price_falls_with_support_and_occupation_and_never_reaches_zero() {
        let rule = LandRule {
            floor: 100,
            full: 1000,
            colony: 250,
            share: 150,
        };
        assert_eq!(paid_share(&rule, 0, 0), 150);
        assert_eq!(paid_share(&rule, 1000, 1000), 150);
        assert_eq!(paid_share(&rule, 300, 0), 73);
        assert_eq!(paid_share(&rule, 1000, 0), 1);
        let at = |s, o| rate(&rule, s, o, false);
        assert_eq!(at(1000, 0), 1000);
        assert_eq!(at(0, 0), 100);
        assert_eq!(at(1000, 1000), 100);
        for x in 1..=1000 {
            assert!(at(x, 0) >= at(x - 1, 0));
            assert!(at(700, x) <= at(700, x - 1));
        }
        assert!(rate(&rule, 700, 0, true) < at(700, 0));
        let none = LandRule {
            floor: 0,
            full: 0,
            colony: 0,
            share: 0,
        };
        assert_eq!(rate(&none, 0, 1000, true), 1);
    }
}
