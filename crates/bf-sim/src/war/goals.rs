//! The player's goals of men by theatre (switch `theatre_goals`, off; it needs
//! `contingent_moves`; the owner's DF of 2026-12-27). Design in `docs/war.pt-BR.md`, "A meta de
//! homens por teatro".
//!
//! Each week, after the journeys: a theatre short of its goal by a whole contingent is sent men
//! from the theatre with the most to spare, and what a goal leaves over goes back to the
//! capital's theatre. Theatres without a goal lose nobody, but the capital's, which gives and
//! takes. The orders are those a player gives by hand ([`super::moves`]).
//!
//! It never moves a contingent of a front or of the war's reserve, one held back, one on its way,
//! nor one pinned by the player.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use laplace_schelling::Fixed;

use super::contingents::{Contingent, CountryContingents, SIZES, Stand};
use super::moves::{Destination, Net};

/// The fewest men of a goal, and of a contingent cut to close one: the smallest size.
pub const LEAST_MEN: u32 = SIZES[0] * 1000;

/// How a goal goes, for the screens. In elements, thousands of men.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoalView {
    pub theatre: u8,
    /// What the player asked.
    pub asked: Fixed,
    /// The same, cut in proportion when the goals together pass the army.
    pub want: Fixed,
    pub there: Fixed,
    pub coming: Fixed,
}

impl CountryContingents {
    /// The goal of a theatre in men; `None` takes it off. Zero empties it; fewer than
    /// [`LEAST_MEN`] counts as that.
    pub fn set_goal(&mut self, theatre: u8, men: Option<u32>) {
        let men = men.map(|m| if m == 0 { 0 } else { m.max(LEAST_MEN) });
        match (self.goals.binary_search_by_key(&theatre, |g| g.0), men) {
            (Ok(i), Some(m)) => self.goals[i].1 = m,
            (Err(i), Some(m)) => self.goals.insert(i, (theatre, m)),
            (Ok(i), None) => {
                self.goals.remove(i);
            }
            (Err(_), None) => {}
        }
    }

    /// Keeps `ids` out of the goals' orders, or lets them in again.
    pub fn pin(&mut self, ids: &[u32], on: bool) {
        for c in self.list.iter_mut().filter(|c| ids.contains(&c.id)) {
            c.pinned = on;
        }
    }

    /// The goals by theatre.
    pub fn goals(&self) -> Vec<GoalView> {
        let army: Fixed = self.list.iter().map(Contingent::elements).sum();
        let men = |m: u32| Fixed::from_ratio(i64::from(m), 1000);
        let all: Fixed = self.goals.iter().map(|g| men(g.1)).sum();
        let sum = |t: u8, coming: bool| -> Fixed {
            let at = |c: &&Contingent| match c.march {
                Some(m) => coming && m.to == t,
                None => !coming && c.theatre == t,
            };
            self.list.iter().filter(at).map(Contingent::elements).sum()
        };
        self.goals
            .iter()
            .map(|&(theatre, m)| GoalView {
                theatre,
                asked: men(m),
                want: if all > army {
                    men(m).mul_div(army, all)
                } else {
                    men(m)
                },
                there: sum(theatre, false),
                coming: sum(theatre, true),
            })
            .collect()
    }

    /// The numbers of those the goals may send from `theatre`, with their elements.
    fn free(&self, theatre: u8) -> impl Iterator<Item = (Fixed, &Contingent)> {
        self.list
            .iter()
            .filter(move |c| {
                c.theatre == theatre
                    && c.stand == Stand::Theatre
                    && c.transit == 0
                    && c.march.is_none()
                    && !c.pinned
            })
            .map(|c| (c.elements(), c))
    }
}

/// The week of the goals of `cc`. `home` is the capital's theatre.
pub fn serve(net: &Net, cc: &mut CountryContingents, home: u8) {
    if cc.goals.is_empty() {
        return;
    }
    let least = Fixed::from_int(i64::from(SIZES[0]));
    let size = cc.size();
    let view = cc.goals();
    // What each theatre that gives has over its goal; the capital's gives all without one.
    let mut spare: BTreeMap<u8, Fixed> = view
        .iter()
        .map(|g| (g.theatre, g.there + g.coming - g.want))
        .collect();
    let home_free = !spare.contains_key(&home);
    if home_free {
        spare.insert(home, cc.free(home).map(|x| x.0).sum());
    }
    let mut short: Vec<(Fixed, u8)> = view
        .iter()
        .map(|g| (g.want - g.there - g.coming, g.want, g.theatre))
        // A whole contingent short, or the whole of a smaller goal: men come and go every week.
        .filter(|(need, want, _)| *need >= size.min(*want).max(least))
        .map(|(need, _, t)| (need, t))
        .collect();
    short.sort_by_key(|&(need, t)| (Reverse(need), t));
    for (mut need, to) in short {
        let mut sources: BTreeMap<u8, u16> = spare
            .iter()
            .filter(|(t, n)| **t != to && n.is_positive())
            .filter_map(|(t, _)| net.between(*t, to).map(|w| (*t, w)))
            .collect();
        while need >= least {
            let next = sources
                .iter()
                .max_by_key(|&(t, w)| (spare[t], Reverse(*w), Reverse(*t)));
            let Some((&from, _)) = next else { break };
            let take = need.min(spare[&from]);
            // The largest that fits; to close the last difference, one cut from the smallest
            // that leaves a contingent behind. With none so large, the largest gives what it can.
            let whole = cc
                .free(from)
                .filter(|x| x.0 <= take)
                .max_by_key(|x| (x.0, Reverse(x.1.id)))
                .map(|x| (x.1.id, x.0));
            let cut = || {
                let enough = cc
                    .free(from)
                    .filter(|x| take == need && x.0 >= take + least)
                    .min_by_key(|x| (x.0, x.1.id))
                    .map(|x| (x.1.id, take));
                let part = || {
                    cc.free(from)
                        .filter(|x| take >= least && x.0 >= least * 2)
                        .max_by_key(|x| (x.0, Reverse(x.1.id)))
                        .map(|x| (x.1.id, (x.0 - least).min(take)))
                };
                enough.or_else(part)
            };
            let sent = match (whole, whole.is_none().then(cut).flatten()) {
                (Some(x), _) => Some(x),
                (None, Some((id, n))) => cc.detach(id, n).map(|id| (id, n)),
                (None, None) => None,
            };
            let Some((id, n)) = sent else {
                sources.remove(&from);
                continue;
            };
            if cc.send(&[id], Destination::Theatre(to)).is_err() {
                sources.remove(&from);
                continue;
            }
            need -= n;
            *spare.get_mut(&from).expect("one of them") -= n;
        }
    }
    if !home_free {
        return;
    }
    // What a goal leaves over goes home, whole contingents only; those raised in the colonies
    // stay where they are.
    for g in view.iter().filter(|g| g.theatre != home) {
        let mut over = spare[&g.theatre];
        if over < least || net.between(g.theatre, home).is_none() {
            continue;
        }
        while let Some((n, id)) = cc
            .free(g.theatre)
            .filter(|x| x.0 <= over && !x.1.colonial())
            .max_by_key(|x| (x.0, Reverse(x.1.id)))
            .map(|x| (x.0, x.1.id))
        {
            if cc.send(&[id], Destination::Theatre(home)).is_err() {
                break;
            }
            over -= n;
        }
    }
}
