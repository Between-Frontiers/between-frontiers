//! Countries that hold no land (docs/borders.pt-BR.md, "O país que deixou de existir").
//!
//! A country is never taken out of the tables: annexed or dissolved, it keeps its row, and may
//! be born again in it. [`exists`] is the one test of whether it still is a country: it holds at
//! least one region. A region occupied in a war still belongs to its owner ([`Region::market`]),
//! so a country wholly occupied exists until a peace or an annexation says otherwise.
//!
//! With `Switches::gone_countries_leave`, [`sweep`] takes a country without land out of what
//! only a country can do: it neither makes nor receives a proposal, its agreements end, and it
//! is in no crisis, no war and no call to war. The relations stop measuring it
//! ([`crate::relations::measure`]), so it is nobody's enemy, rival or claimant.
//!
//! [`Region::market`]: crate::econ::Region::market

use laplace_schelling::Date;

use crate::borders::Why;
use crate::game::GameWorld;
use crate::scenario::Tag;
use crate::treaty::{AgreementStatus, Side};
use crate::treaty_table::{Closed, Outcome};

/// Whether each country exists: it holds a region. In a world without an economy nobody holds
/// any, and all exist.
pub fn existing(world: &GameWorld) -> Vec<bool> {
    let n = world.countries.len();
    let regions = &world.econ.regions;
    let mut out = vec![regions.is_empty(); n];
    for r in regions {
        if let Some(x) = out.get_mut(usize::from(r.market)) {
            *x = true;
        }
    }
    out
}

/// Whether country `c` exists ([`existing`]).
pub fn exists(world: &GameWorld, c: u16) -> bool {
    let regions = &world.econ.regions;
    regions.is_empty() || regions.iter().any(|r| r.market == c)
}

/// The first of `tags` that names no country that exists.
pub fn first_gone<'a>(
    world: &GameWorld,
    tags: impl IntoIterator<Item = &'a String>,
) -> Option<Tag> {
    let here = existing(world);
    let gone = |t: &String| {
        let i = world.countries.iter().position(|(_, c)| c.tag == *t);
        i.is_none_or(|i| !here[i])
    };
    tags.into_iter().find(|t| gone(t)).cloned()
}

/// Takes the countries without land out of the table, the agreements, the crises and the wars.
/// Does nothing where there are none, or where they left already.
pub fn sweep(world: &mut GameWorld, date: Date) {
    let here = existing(world);
    if here.iter().all(|&x| x) {
        return;
    }
    let gone: Vec<Tag> = (world.countries.iter().zip(&here))
        .filter(|(_, here)| !**here)
        .map(|((_, c), _)| c.tag.clone())
        .collect();
    leave_table(world, &gone, date);
    leave_agreements(world, &gone, date.year);
    let alive = |c: u16| here.get(usize::from(c)).copied().unwrap_or(false);
    let c = &mut world.war.conflicts;
    c.crises.retain(|k| alive(k.by) && alive(k.target));
    c.calls.retain(|k| alive(k.party));
    crate::war::system::gone_leave_wars(world, &alive, date);
}

/// Their open proposals close with the reason; the answers and denunciations they had given fall.
fn leave_table(world: &mut GameWorld, gone: &[Tag], date: Date) {
    let t = &mut world.treaties.table;
    t.answers.retain(|(_, tag, _)| !gone.contains(tag));
    t.denounce.retain(|(_, tag)| !gone.contains(tag));
    for p in std::mem::take(&mut t.open) {
        let ends = [&p.from, &p.to].into_iter();
        let sides = p.proposal.side_a.iter().chain(&p.proposal.side_b);
        let lost: Option<Tag> = ends.chain(sides).find(|x| gone.contains(x)).cloned();
        let Some(country) = lost else {
            t.open.push(p);
            continue;
        };
        t.closed.push(Closed {
            id: p.id,
            from: p.from,
            to: p.to,
            proposal: p.proposal,
            date,
            outcome: Outcome::Failed(Why::Gone { country }),
        });
    }
}

/// An agreement ends when it loses a whole side, or when fewer than two parties are left; one
/// among several goes on without the country that is gone. The clauses keep their places: the
/// breaches and the calls to war name them by position.
fn leave_agreements(world: &mut GameWorld, gone: &[Tag], year: i32) {
    let here = |t: &Tag| !gone.contains(t);
    for mut a in std::mem::take(&mut world.treaties.agreements) {
        if a.side_a.iter().chain(&a.side_b).all(here) {
            world.treaties.agreements.push(a);
            continue;
        }
        let left = |side: &[Tag]| side.iter().filter(|t| here(t)).count();
        let (x, y) = (left(&a.side_a), left(&a.side_b));
        let side_lost = (x == 0 && !a.side_a.is_empty()) || (y == 0 && !a.side_b.is_empty());
        if side_lost || x + y < 2 {
            // Kept whole: the record says who the parties were.
            a.status = AgreementStatus::Ended { year };
            world.treaties.ended.push(a);
            continue;
        }
        a.side_a.retain(here);
        a.side_b.retain(here);
        for c in &mut a.kept {
            for s in [&mut c.giver, &mut c.receiver] {
                if let Side::Parties(t) = s {
                    t.retain(here);
                }
            }
        }
        world.treaties.agreements.push(a);
    }
}

/// A country born again under an old tag starts with nothing refused: what it asked, or was
/// asked, in its former life no longer blocks the same proposal.
pub fn born_again(world: &mut GameWorld, tag: &str) {
    let blocks = |c: &Closed| matches!(c.outcome, Outcome::Refused(_) | Outcome::Lapsed);
    let closed = &mut world.treaties.table.closed;
    closed.retain(|c| !(blocks(c) && (c.from == tag || c.to == tag)));
}
