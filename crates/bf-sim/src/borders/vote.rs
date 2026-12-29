//! The vote on a territory an organization governs for a term (`Switches::ward_vote`,
//! docs/borders.pt-BR.md, "O fim do prazo de uma tutela"): on the first of the month after the
//! term written in the treaty, its people choose between the countries the treaty names and the
//! regime they have. A country wins with more than half of the people, each counted by culture;
//! else the regime stays, with no term and no second vote.
//!
//! Nothing is saved: the vote falls on one month only, so a campaign loaded after it never votes.

use std::sync::Arc;

use laplace_schelling::Date;
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};

use super::op::{BORDERS, Operation};
use crate::demography::communities::CommunityTable;
use crate::diplomacy::{DiplomacyFile, WardKind};
use crate::game::GameWorld;
use crate::scenario::Tag;

/// A ward with a term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Term {
    pub ward: Tag,
    /// The day the term ends.
    pub ends: Date,
    /// The countries the treaty lets the people choose.
    pub options: Vec<Tag>,
}

#[derive(Clone)]
pub struct WardVotes {
    pub terms: Vec<Term>,
    pub table: Arc<CommunityTable>,
}

impl WardVotes {
    /// The governed wards of the data with a term; one without never votes.
    pub fn new(file: &DiplomacyFile, table: Arc<CommunityTable>) -> Self {
        let terms = (file.organizations.iter())
            .flat_map(|o| &o.wards)
            .filter(|w| w.kind == WardKind::Governs)
            .filter_map(|w| {
                let from = crate::history_entries::parse_date(&w.from)?;
                Some(Term {
                    ward: w.tag.clone(),
                    ends: Date::new(from.year + i32::from(w.term_years?), from.month, from.day),
                    options: w.options.clone(),
                })
            })
            .collect();
        Self { terms, table }
    }
}

/// Whether `today`, the first of a month, is the first one after `ends`.
fn due(ends: Date, today: Date) -> bool {
    let month = |d: Date| d.year * 12 + i32::from(d.month);
    month(today) == month(ends) + 1
}

/// The country the people of ward `t` choose; `None` when the regime stays or there is no vote:
/// the ward is gone, has an overlord, or another power holds part of it.
pub fn choice(v: &WardVotes, t: &Term, world: &GameWorld) -> Option<Tag> {
    let index = |tag: &str| {
        (world.countries.iter())
            .position(|(_, c)| c.tag == tag)
            .map(|i| i as u16)
    };
    let ward = index(&t.ward)?;
    let bound = world.borders.subjects.get(usize::from(ward));
    if bound.is_some_and(Option::is_some) {
        return None;
    }
    let mine = |r: usize| world.econ.regions.get(r).is_some_and(|r| r.market == ward);
    let held = &world.war.fighting.control;
    if held.iter().any(|&(r, by)| by != ward && mine(r as usize)) {
        return None;
    }
    let rows: Vec<(u16, i64)> = (world.demography.communities.iter().enumerate())
        .filter(|&(r, _)| mine(r))
        .flat_map(|(_, c)| c.by_community())
        .map(|(id, n)| (v.table.culture(id), n))
        .collect();
    let people: i64 = rows.iter().map(|r| r.1).sum();
    let cultures = crate::influence::main_cultures(world, &v.table);
    let for_it = |c: u16| -> i64 {
        let culture = cultures.get(usize::from(c)).copied().flatten();
        (rows.iter().filter(|r| Some(r.0) == culture))
            .map(|r| r.1)
            .sum()
    };
    let mut won = (t.options.iter())
        .filter_map(|o| Some((o, index(o)?)))
        .filter(|&(_, c)| for_it(c) * 2 > people);
    // Two options of one culture split nothing the data can tell apart: the regime stays.
    let (tag, c) = won.next().filter(|_| won.next().is_none())?;
    let alive = world.econ.regions.iter().any(|r| r.market == c);
    (alive && !world.war.conflicts.at_war(c, ward)).then(|| tag.clone())
}

/// The monthly step, before the borders run the operations of the day.
pub struct WardVoteMonth {
    pub votes: Arc<WardVotes>,
}

impl System<GameWorld> for WardVoteMonth {
    type Changes = Vec<Operation>;

    fn name(&self) -> &'static str {
        "ward_vote"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 1 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::demography::DEMOGRAPHY)
            .read(crate::war::state::WAR)
            .read(BORDERS)
            .write(BORDERS)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        (self.votes.terms.iter())
            .filter(|t| due(t.ends, ctx.date))
            .filter_map(|t| {
                Some(Operation::Annex {
                    from: t.ward.clone(),
                    into: choice(&self.votes, t, world)?,
                    colony: false,
                    terms: Default::default(),
                })
            })
            .collect()
    }

    fn apply(&self, _ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        world.borders.pending.extend(changes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_month_votes() {
        let ends = Date::new(1935, 1, 10);
        assert!(!due(ends, Date::new(1935, 1, 1)));
        assert!(due(ends, Date::new(1935, 2, 1)));
        assert!(!due(ends, Date::new(1935, 3, 1)));
        assert!(due(Date::new(1934, 12, 5), Date::new(1935, 1, 1)));
    }
}
