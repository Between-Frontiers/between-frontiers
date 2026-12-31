//! What stops the clock by itself: a peace offered by the enemy, a demand or the call of an ally
//! about to lapse without the player's answer. Each one stops it once. The simulation's thread
//! asks day by day: at full speed weeks go by between two snapshots, and an answer due in seven
//! days would be lost before the interface saw it.

use std::collections::HashSet;

use bf_sim::game::GameWorld;
use bf_sim::treaty_table;
use bf_sim::war::Stage;
use bf_sim::war::third::CallSide;
use laplace_schelling::calendar::Date;

use crate::notices::Kind;

/// Days left from which an answer is urgent.
pub const DAYS: i64 = 7;

/// An answer due within [`DAYS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Urgent {
    /// The group of its notice.
    pub key: String,
    /// One of those that lapse with a price ([`Kind::costly`]).
    pub kind: Kind,
    /// Who waits for the answer.
    pub from: String,
    /// Days left, where the game counts them; the others are due this week.
    pub days: Option<i64>,
}

/// Everything urgent that waits for `me`, the peace first. `stays`: `Switches::peace_request_stays`,
/// with which a request of peace in doubt goes before the table's deadline.
pub fn waiting(world: &GameWorld, me: &str, date: Date, stays: bool) -> Vec<Urgent> {
    let c = &world.war.conflicts;
    let table = &world.treaties.table.open;
    if table.is_empty() && c.crises.is_empty() && c.calls.is_empty() {
        return Vec::new();
    }
    let Some(mine) = world.countries.iter().position(|(_, k)| k.tag == me) else {
        return Vec::new();
    };
    let tag = |i: u16| {
        let country = world.countries.iter().nth(usize::from(i));
        country.map(|(_, k)| k.tag.clone()).unwrap_or_default()
    };
    let is_me = |i: Option<&u16>| i.is_some_and(|i| usize::from(*i) == mine);
    let mut out = Vec::new();
    for p in table.iter().filter(|p| p.to == me) {
        let back = stays.then(|| treaty_table::taken_back(world, p, date));
        let last = back.flatten().unwrap_or(p.deadline);
        let days = last.to_days() - date.to_days();
        // Only the leaders of the two sides sign the peace.
        let ends_war = c.wars.iter().any(|w| {
            let (a, b) = (w.side_a.first(), w.side_b.first());
            let them = |i: Option<&u16>| i.is_some_and(|i| tag(*i) == p.from);
            (is_me(a) && them(b)) || (is_me(b) && them(a))
        });
        if days <= DAYS && ends_war {
            out.push(Urgent {
                key: format!("proposal.{}", p.id),
                kind: Kind::PeaceOffer,
                from: p.from.clone(),
                days: Some(days.max(0)),
            });
        }
    }
    // The week's step lapses what it finds at zero: with one week written, two are left.
    for k in &c.crises {
        if usize::from(k.target) == mine && k.stage == Stage::Waiting && k.weeks_left == 0 {
            out.push(Urgent {
                key: format!("answer.{}", k.id),
                kind: Kind::Answer,
                from: tag(k.by),
                days: None,
            });
        }
    }
    for k in &c.calls {
        if usize::from(k.party) != mine || k.weeks_left != 0 {
            continue;
        }
        let Some(w) = c.wars.iter().find(|w| w.id == k.war) else {
            continue;
        };
        let beside = match k.side {
            CallSide::Defender => &w.side_b,
            CallSide::Attacker => &w.side_a,
        };
        out.push(Urgent {
            key: format!("call.{}", k.war),
            kind: Kind::Call,
            from: beside.first().map(|i| tag(*i)).unwrap_or_default(),
            days: None,
        });
    }
    out
}

/// Remembers what was already urgent, so that nothing stops the clock twice.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    me: Option<String>,
    known: HashSet<String>,
}

impl Watch {
    /// What became urgent since the last look. The first look at a campaign, or at another
    /// country, only remembers.
    pub fn look(&mut self, me: Option<&str>, now: &[Urgent]) -> bool {
        let first = me.is_none() || self.me.as_deref() != me;
        if first {
            self.me = me.map(str::to_owned);
            self.known.clear();
        }
        let mut new = false;
        for u in now {
            new |= !self.known.contains(&u.key) && self.known.insert(u.key.clone());
        }
        new && !first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urgent(key: &str) -> Urgent {
        Urgent {
            key: key.into(),
            kind: Kind::Answer,
            from: "ARG".into(),
            days: None,
        }
    }

    #[test]
    fn each_one_stops_the_clock_once_and_never_as_the_save_opens() {
        let mut w = Watch::default();
        let (a, b) = (urgent("answer.1"), urgent("answer.2"));
        assert!(!w.look(Some("BRA"), std::slice::from_ref(&a)), "opening");
        assert!(!w.look(Some("BRA"), std::slice::from_ref(&a)));
        assert!(w.look(Some("BRA"), &[a.clone(), b.clone()]), "a new one");
        assert!(!w.look(Some("BRA"), &[a.clone(), b.clone()]));
        assert!(!w.look(Some("BRA"), &[]));
        assert!(!w.look(Some("BRA"), std::slice::from_ref(&b)), "once only");
        // Another country: what waits for it is there already.
        assert!(!w.look(Some("URY"), &[urgent("answer.3")]));
        assert!(!w.look(None, &[]));
    }
}
