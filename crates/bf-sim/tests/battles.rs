//! The battles of a front (switch `battles`, docs/war.pt-BR.md, "Batalhas"), under the player's
//! profile: the losses and the pace of the war stay, and who was in the line pays.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::WarOn;
use bf_sim::war::battles::{BattleEnd, KEPT};
use laplace_schelling::{Date, Fixed};

/// A Tuesday: the war's first week is fought on the 19th.
const TODAY: Date = Date::new(1925, 1, 13);

fn data(on: bool) -> GameData {
    let root = std::env::var("BF_ROOT").map_or_else(
        |_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    );
    let play = GameData::profile(&root.join("data"), "play").unwrap();
    let mut d = GameData::load_with(&root, &play).unwrap();
    d.switches.battles = on;
    d
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// `player` at war with `enemy`, attacking.
fn at_war(d: &GameData, player: &str, enemy: &str) -> Session {
    let from = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, from, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: player.into() });
    s.sim.run_until(TODAY);
    let w = s.sim.world_mut();
    let (a, b, id) = (ix(w, player), ix(w, enemy), w.war.conflicts.next_id);
    w.war.conflicts.next_id += 1;
    w.war.conflicts.wars.push(WarOn {
        id,
        side_a: vec![a],
        side_b: vec![b],
        crisis: 0,
        demand: Proposal {
            side_a: vec![player.into()],
            side_b: vec![enemy.into()],
            clauses: vec![Clause {
                kind: ClauseKind::Tribute { yearly: Fixed::ONE },
                giver: Side::Junior,
                receiver: Side::Senior,
                until: None,
                note: None,
            }],
            term_years: None,
            notice_years: 0,
        },
        since: (TODAY.year, TODAY.month, TODAY.day),
    });
    s.submit(GameCommand::SetPosture {
        tag: player.into(),
        enemy: enemy.into(),
        attack: true,
    });
    s
}

fn week(s: &mut Session, k: i64) {
    s.sim.run_until(Date::from_days(TODAY.to_days() + 7 * k));
}

/// Every week, the battles of a stretch add up to the stretch, to the last man.
#[test]
fn the_battles_add_up_to_the_front() {
    let d = data(true);
    for (player, enemy) in [("FRA", "GER"), ("PRY", "BRA")] {
        let mut s = at_war(&d, player, enemy);
        let mut fought = 0;
        for k in 1..=10 {
            week(&mut s, k);
            let w = s.world();
            let f = &w.war.fighting;
            let today = Date::from_days(TODAY.to_days() + 7 * k).to_days();
            for g in f.last_week.iter().filter(|g| g.outcome.engaged) {
                // Those that ended this week are in the past.
                let past = f.battles.past.iter().filter(|x| {
                    x.end != Some(BattleEnd::BrokenOff)
                        && x.since + 7 * i64::from(x.weeks - 1) > today - 7
                });
                let here: Vec<_> = (f.battles.open.iter().chain(past))
                    .filter(|x| (x.from, x.into, x.a, x.b) == (g.from, g.into, g.a, g.b))
                    .collect();
                if here.is_empty() {
                    continue;
                }
                assert!(here.len() <= 4, "week {k}: {here:?}");
                for i in 0..2 {
                    let sum: u64 = here.iter().map(|x| x.lost_week[i]).sum();
                    assert_eq!(sum, g.outcome.losses[i], "{player} week {k}: {here:?}");
                }
                assert!(here.iter().all(|x| x.km_week == g.outcome.advance_km));
                fought += here.len();
            }
        }
        let b = &s.world().war.fighting.battles;
        println!("ZZ {player} {enemy}: {fought} battle-weeks");
        for x in b.open.iter().chain(&b.past) {
            println!(
                "ZZ   {:?} place {} slot {} nth {} weeks {} men {:?} lost {:?} km {:?} div {} {:?}",
                x.kind,
                x.place,
                x.slot,
                x.nth,
                x.weeks,
                x.men,
                x.lost,
                x.km,
                x.divisions.len(),
                x.end
            );
        }
        assert!(fought > 0);
        assert!(b.past.len() <= KEPT);
    }
}

/// The first week of the war costs and moves the same with the switch on or off; what the
/// contingents lose together too. Who was in no battle lost nothing.
#[test]
fn the_same_losses_on_fewer_divisions() {
    for (player, enemy) in [("FRA", "GER"), ("PRY", "BRA"), ("URY", "BRA")] {
        let run = |on: bool| {
            let d = data(on);
            let mut s = at_war(&d, player, enemy);
            // Up to the first week someone is lost.
            for k in 1..=8 {
                let c = ix(s.world(), player);
                // What each has, and what it is short of: the guard of the border is cut off a
                // contingent the week the front opens, which takes from both and is no loss.
                let of = |w: &GameWorld| -> BTreeMap<u32, (Fixed, Fixed)> {
                    (w.contingents.of(c).unwrap().list.iter())
                        .map(|x| (x.id, (x.elements(), x.full - x.elements())))
                        .collect()
                };
                let before = of(s.world());
                week(&mut s, k);
                let f = &s.world().war.fighting;
                if f.losses.iter().any(|(x, l)| *x == c && *l > 0) {
                    let after = of(s.world());
                    let b = &f.battles;
                    let inside: BTreeSet<u32> = (b.open.iter().chain(&b.past))
                        .flat_map(|x| x.divisions.iter().copied())
                        .collect();
                    return (
                        k,
                        f.losses.clone(),
                        f.advance.clone(),
                        before,
                        after,
                        inside,
                    );
                }
            }
            panic!("{player} fought no one in eight weeks");
        };
        let (off, on) = (run(false), run(true));
        assert_eq!((off.0, &off.1, &off.2), (on.0, &on.1, &on.2), "{player}");
        assert!(off.5.is_empty());
        let total = |m: &BTreeMap<u32, (Fixed, Fixed)>| m.values().map(|x| x.0).sum::<Fixed>();
        // The stocks the losses come from differ, and so does the rounding of the refill.
        let apart = (total(&off.4) - total(&on.4)).abs();
        assert!(apart <= Fixed::from_ratio(20, 1000), "{player}: {apart:?}");
        let mut hit = 0;
        for (id, (n, short)) in &on.3 {
            let now = on.4.get(id).map_or(*n, |x| x.1);
            if now > *short {
                assert!(on.5.contains(id), "{player}: {id} lost men in no battle");
                hit += 1;
            }
        }
        println!(
            "ZZ {player}: week {}, lost {:?}, {hit} of {} lost men, {} in battles, apart {apart:?}",
            on.0,
            on.1,
            on.3.len(),
            on.5.len()
        );
    }
}

/// The same war twice is the same world.
#[test]
fn nothing_is_drawn_by_lot() {
    let d = data(true);
    let run = || {
        let mut s = at_war(&d, "FRA", "GER");
        week(&mut s, 6);
        assert!(!s.world().war.fighting.battles.is_empty());
        s.state_hash()
    };
    assert_eq!(run(), run());
}

/// A campaign saved with battles open goes on as the one that never stopped.
#[test]
fn a_reload_goes_on_the_same() {
    let d = data(true);
    let mut s = at_war(&d, "FRA", "GER");
    week(&mut s, 4);
    let kept = s.world().war.fighting.battles.clone();
    assert!(!kept.open.is_empty(), "nothing open to save");
    let bytes = s.save("test", "").unwrap();
    let mut back = Session::load(&bytes, 2, Some(d.rules())).unwrap();
    assert_eq!(back.world().war.fighting.battles, kept);
    assert_eq!(back.state_hash(), s.state_hash());
    week(&mut s, 10);
    week(&mut back, 10);
    assert_eq!(
        back.world().war.fighting.battles,
        s.world().war.fighting.battles
    );
    assert_eq!(back.state_hash(), s.state_hash());
}
