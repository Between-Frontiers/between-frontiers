//! The player's expedition to a colony in revolt, made of contingents (switch
//! `expedition_by_contingent`, off; it needs `theatre_goals`). Design in `docs/war.pt-BR.md`, "A
//! expedição por contingente".
//!
//! Without it the men landed in the colony are a number apart: the same men stand on the player's
//! fronts too. With it they are the men from the metropole of the contingents resting in the
//! colony's theatre, and the expedition's order is an order to the goals of the theatres.
//!
//! A colony in the capital's own theatre (Korea for Japan) is left to the rule without the
//! switch: the whole army at home rests in that theatre, and none of it crossed the sea.

use std::collections::BTreeMap;
use std::sync::Arc;

use laplace_schelling::Fixed;

use super::calc::apportion;
use super::catalogue::{Domain, Military};
use super::contingents::{Contingent, CountryContingents, Stand, Stock};
use super::fronts::CountryFronts;
use super::state::men;
use super::theatres::Theatres;
use crate::game::GameWorld;

/// What the week of the colonial wars reads of the map to count the contingents landed.
#[derive(Clone, Debug)]
pub struct ExpeditionMap {
    pub theatres: Arc<Theatres>,
    /// The capital's state, by country tag.
    pub capitals: BTreeMap<String, u16>,
}

impl ExpeditionMap {
    /// [`landed`] for every country with contingents.
    pub fn landed(&self, mil: &Military, world: &GameWorld) -> BTreeMap<u32, u64> {
        (world.contingents.countries.iter())
            .flat_map(|cc| {
                let tag = world.countries.iter().nth(usize::from(cc.country));
                let capital = tag.and_then(|(_, c)| self.capitals.get(&c.tag)).copied();
                landed(&self.theatres, capital, mil, world, cc)
            })
            .collect()
    }
}

/// The theatre of `country`'s capital, whose state is `capital`; without one, the first where it
/// has land, as [`super::contingents::Ground`] has it.
fn home(theatres: &Theatres, capital: Option<u16>, world: &GameWorld, country: u16) -> Option<u8> {
    capital.and_then(|s| theatres.of(s)).or_else(|| {
        (world.econ.regions.iter())
            .filter(|r| r.market == country)
            .filter_map(|r| theatres.of(r.state))
            .min()
    })
}

/// A colonial war under way the metropole reaches only by sea, in another theatre than its
/// capital's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overseas {
    pub war: u32,
    pub colony: u16,
    /// Where most of the people the metropole still has in the unit live.
    pub theatre: u8,
    /// Those people.
    pub people: i64,
}

/// The colonial wars overseas of `country`, whose capital is in the state `capital`.
pub fn wars(
    theatres: &Theatres,
    capital: Option<u16>,
    world: &GameWorld,
    country: u16,
) -> Vec<Overseas> {
    if world.war.colonial.is_empty() {
        return Vec::new();
    }
    let home = home(theatres, capital, world, country);
    let going = |id: u32| world.war.conflicts.wars.iter().any(|w| w.id == id);
    world
        .war
        .colonial
        .iter()
        .filter(|c| c.owner == country && !c.peace && !c.by_land && going(c.war))
        .filter_map(|c| {
            let by_theatre = |held: bool| {
                let mut by: BTreeMap<u8, i64> = BTreeMap::new();
                for &r in &c.regions {
                    let reg = &world.econ.regions[r as usize];
                    if (!held || reg.market == country)
                        && let Some(t) = theatres.of(reg.state)
                    {
                        *by.entry(t).or_default() += reg.population().max(0);
                    }
                }
                by
            };
            let held = by_theatre(true);
            let people = held.values().sum();
            // With nothing left there, where the whole of the unit is.
            let by = if held.is_empty() {
                by_theatre(false)
            } else {
                held
            };
            let theatre = by.iter().max_by_key(|&(t, n)| (*n, u8::MAX - *t))?;
            Some(Overseas {
                war: c.war,
                colony: c.colony,
                theatre: *theatre.0,
                people,
            })
        })
        .filter(|w| Some(w.theatre) != home)
        .collect()
}

/// Whether the men from the metropole in `c` serve in one of `wars`: at rest in its theatre, or
/// on the front against the colony. Those of another front, of the war's reserve, on their way or
/// held back do not.
pub fn serves(c: &Contingent, cf: Option<&CountryFronts>, wars: &[Overseas]) -> bool {
    if c.transit > 0 {
        return false;
    }
    match c.stand {
        Stand::Theatre => wars.iter().any(|w| w.theatre == c.theatre),
        Stand::Front(id) => cf.and_then(|cf| cf.front(id)).is_some_and(|f| {
            wars.iter()
                .any(|w| w.colony == f.enemy && w.theatre == c.theatre)
        }),
        Stand::Reserve | Stand::Idle => false,
    }
}

/// The men landed in each colonial war of the country of `cc`, by the war's id. Two wars in one
/// theatre share them by the people held.
pub fn landed(
    theatres: &Theatres,
    capital: Option<u16>,
    mil: &Military,
    world: &GameWorld,
    cc: &CountryContingents,
) -> BTreeMap<u32, u64> {
    let wars = wars(theatres, capital, world, cc.country);
    let Some(cw) = world.war.countries.get(usize::from(cc.country)) else {
        return BTreeMap::new();
    };
    if wars.is_empty() {
        return BTreeMap::new();
    }
    // Men and elements of each stock.
    let mut stocks: BTreeMap<Stock, (i64, Fixed)> = BTreeMap::new();
    for f in &cw.formations {
        if mil.types[f.unit as usize].domain == Domain::Land {
            let s = stocks.entry(Stock::of(f)).or_default();
            s.0 += men(mil, f);
            s.1 += f.elements;
        }
    }
    let cf = world.war.fronts.of(cc.country);
    let mut held: BTreeMap<u8, BTreeMap<Stock, Fixed>> = BTreeMap::new();
    for c in cc.list.iter().filter(|c| serves(c, cf, &wars)) {
        let by = held.entry(c.theatre).or_default();
        for (s, n) in c.parts.iter().filter(|p| !p.0.colonial) {
            *by.entry(*s).or_default() += *n;
        }
    }
    let mut out: BTreeMap<u32, u64> = wars.iter().map(|w| (w.war, 0)).collect();
    for (t, by) in held {
        let total: i64 = by
            .iter()
            .filter_map(|(s, n)| {
                let &(men, all) = stocks.get(s)?;
                all.is_positive().then(|| {
                    Fixed::from_int(men)
                        .mul_div((*n).min(all), all)
                        .to_int_trunc()
                })
            })
            .sum();
        let there: Vec<&Overseas> = wars.iter().filter(|w| w.theatre == t).collect();
        let weights: Vec<Fixed> = there.iter().map(|w| Fixed::from_int(w.people)).collect();
        for (w, n) in there.iter().zip(apportion(total.max(0) as u64, &weights)) {
            out.insert(w.war, n);
        }
    }
    out
}

/// The goals of the week with the expeditions' in them, for [`super::goals::serve`]: the theatre
/// of a colonial war wants the men it has and those its expedition is short of. Over its goal,
/// the men go home only when the player ordered a number; the rule of the cover only sends, and
/// gives way to a larger goal of the player's.
pub fn goals(
    theatres: &Theatres,
    capital: Option<u16>,
    mil: &Military,
    world: &GameWorld,
    cc: &CountryContingents,
) -> Vec<(u8, u32)> {
    let landed = landed(theatres, capital, mil, world, cc);
    let mut gaps: BTreeMap<u8, (i64, bool)> = BTreeMap::new();
    for w in wars(theatres, capital, world, cc.country) {
        let Some(c) = world.war.colonial.iter().find(|c| c.war == w.war) else {
            continue;
        };
        let have = landed.get(&w.war).copied().unwrap_or(0);
        let gap = gaps.entry(w.theatre).or_default();
        gap.0 += c.goal as i64 - have as i64;
        gap.1 |= c.wanted.is_some();
    }
    let mut out: BTreeMap<u8, u32> = cc.goals.iter().copied().collect();
    for (t, (gap, ordered)) in gaps {
        let there: Fixed = (cc.list.iter())
            .filter(|c| c.theatre == t && c.march.is_none())
            .map(Contingent::elements)
            .sum();
        let want = (there * 1000).to_int_round() + gap;
        let want = want.clamp(0, i64::from(u32::MAX)) as u32;
        if ordered {
            out.insert(t, want);
        } else if gap > 0 {
            let x = out.entry(t).or_default();
            *x = want.max(*x);
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::fronts::Front;

    /// Only who rests in the colony's theatre, or holds the front against it, is in the
    /// expedition: nobody of another front is.
    #[test]
    fn nobody_serves_in_two_places() {
        let wars = [Overseas {
            war: 1,
            colony: 9,
            theatre: 4,
            people: 100,
        }];
        let front = |id, enemy| Front {
            id,
            enemy,
            states: Vec::new(),
            attack: false,
            objective: None,
        };
        let cf = CountryFronts {
            fronts: vec![front(1, 9), front(2, 7)],
            ..Default::default()
        };
        let at = |theatre, stand, transit| Contingent {
            id: 0,
            name: None,
            parts: Vec::new(),
            full: Fixed::ONE,
            theatre,
            stand,
            transit,
            from: None,
            cohesion: Fixed::ONE,
            march: None,
            pinned: false,
        };
        let serves =
            |theatre, stand, transit| super::serves(&at(theatre, stand, transit), Some(&cf), &wars);
        assert!(serves(4, Stand::Theatre, 0));
        assert!(serves(4, Stand::Front(1), 0), "against the colony");
        assert!(!serves(4, Stand::Front(2), 0), "against another enemy");
        assert!(!serves(3, Stand::Theatre, 0), "in another theatre");
        assert!(!serves(4, Stand::Theatre, 3), "on its way");
        assert!(!serves(4, Stand::Reserve, 0));
        assert!(!serves(4, Stand::Idle, 0));
    }
}
