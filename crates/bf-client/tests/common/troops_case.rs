//! Armies to show the troops' screen with, under the rules the player's own game opens with.
#![allow(dead_code)]

use std::path::Path;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::war::contingents::{CountryContingents, Stand};
use bf_sim::war::fronts::Place;
use bf_sim::war::third::{CallSide, join};
use laplace_schelling::calendar::Date;

/// The client takes its switches from `BF_RULES`: those of the player's own game.
pub fn play() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let names = GameData::profile(&root.join("data"), "play").expect("the play profile");
        // SAFETY: once, before any test of the binary opens a campaign; all set the same.
        unsafe { std::env::set_var("BF_RULES", &names) };
    });
}

pub fn of<'a>(s: &'a Session, tag: &str) -> &'a CountryContingents {
    let w = s.world();
    let at = w.countries.iter().position(|(_, c)| c.tag == tag);
    let of = w.contingents.of(at.expect("the country") as u16);
    of.expect("the contingents")
}

/// `tag`, played, in peace on 2 February 1925.
pub fn peace(tag: &str, root: &Path) -> Session {
    let data = super::war_case::played(root);
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 7, start, 1, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    s.sim.run_until(Date::new(1925, 2, 2));
    s
}

/// Steps until every contingent of `tag` is where it was sent, for eight weeks at most.
#[allow(dead_code)]
pub fn arrived(s: &mut Session, tag: &str) {
    for _ in 0..56 {
        if of(s, tag)
            .list
            .iter()
            .all(|c| c.march.is_none() && c.transit == 0)
        {
            return;
        }
        s.sim.step();
    }
}

/// Cuts or disbands contingents until there are `n`, or as near as the rules let; how many there
/// are then.
pub fn crowd(s: &mut Session, tag: &str, n: usize) -> usize {
    for _ in 0..12 {
        let cc = of(s, tag);
        let now = cc.list.len();
        if now == n {
            break;
        }
        let command = if now > n {
            let mut ids: Vec<u32> = cc.list.iter().map(|c| c.id).collect();
            ids.truncate(now - n);
            GameCommand::DisbandContingents {
                tag: tag.into(),
                contingents: ids,
            }
        } else {
            let can = |id: &u32| cc.check_split(&[*id], 2).is_ok();
            let mut ids: Vec<u32> = cc.list.iter().map(|c| c.id).filter(can).collect();
            ids.truncate(n - now);
            if ids.is_empty() {
                break;
            }
            GameCommand::SplitContingents {
                tag: tag.into(),
                contingents: ids,
                parts: 2,
            }
        };
        s.submit(command);
        s.sim.step();
    }
    of(s, tag).list.len()
}

/// Sends `ids` to `to` by the player's order.
fn send(s: &mut Session, tag: &str, ids: Vec<u32>, to: Place) {
    s.submit(GameCommand::SendDivisions {
        tag: tag.into(),
        divisions: ids,
        to,
    });
    s.sim.step();
}

/// Brazil at war with Uruguay, Argentina and Paraguay: a front for each, and men on all of them.
pub fn three_fronts(root: &Path) -> Session {
    let mut s = super::war_case::brazil_at_war(&super::war_case::played(root));
    let index = |s: &Session, t: &str| {
        let mut all = s.world().countries.iter();
        all.position(|(_, c)| c.tag == t).expect("the country") as u16
    };
    let (bra, ury) = (index(&s, "BRA"), index(&s, "URY"));
    // Three contingents are all the men there are: off the front they are cut into more.
    let all = |s: &Session| -> Vec<u32> { of(s, "BRA").list.iter().map(|c| c.id).collect() };
    let ids = all(&s);
    send(&mut s, "BRA", ids, Place::Idle);
    crowd(&mut s, "BRA", 12);

    let wars = &s.world().war.conflicts.wars;
    let war = (wars.iter()).find(|w| w.side_a.contains(&bra) && w.side_b.contains(&ury));
    let war = war.expect("the war").id;
    for tag in ["ARG", "PRY"] {
        let with = index(&s, tag);
        join(s.sim.world_mut(), war, with, CallSide::Defender);
    }
    // An enemy that comes in later only lengthens the front beside it: the line is laid down again,
    // with the three of them there. A state that faces two goes to one of them, so the player draws
    // the front against Uruguay.
    let fronts = s.sim.world_mut().war.fronts.of_mut(bra);
    let fronts = fronts.expect("the fronts");
    let first = fronts.fronts.iter().find(|f| f.enemy == ury);
    let facing = first.expect("the front against Uruguay").states.clone();
    fronts.fronts.clear();
    fronts.started = false;
    for _ in 0..7 {
        s.sim.step();
    }
    s.submit(GameCommand::DrawFront {
        tag: "BRA".into(),
        front: None,
        enemy: "URY".into(),
        states: facing,
    });
    s.sim.step();
    let fronts = |s: &Session| -> Vec<u32> {
        let of = s.world().war.fronts.of(bra).expect("the fronts");
        of.fronts.iter().map(|f| f.id).collect()
    };
    let (to, ids) = (fronts(&s), all(&s));
    assert!(to.len() >= 3, "{:?}", s.world().war.fronts.of(bra));
    for (k, front) in to.iter().enumerate() {
        let some = ids.iter().copied().skip(k).step_by(to.len()).collect();
        send(&mut s, "BRA", some, Place::Front(*front));
    }
    arrived(&mut s, "BRA");
    for front in fronts(&s) {
        let list = &of(&s, "BRA").list;
        let there = list.iter().filter(|c| c.stand == Stand::Front(front));
        assert!(there.count() > 1, "front {front}: {list:?}");
    }
    s
}
