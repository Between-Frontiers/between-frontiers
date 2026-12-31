//! The battles of a front (switch `battles`, docs/war.pt-BR.md, "Batalhas"), under the player's
//! profile: the losses and the pace of the war stay, and who was in the line pays.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::WarOn;
use bf_sim::war::battles::{BattleEnd, KEPT};
use bf_sim::war::civil_any;
use bf_sim::war::fight::Fighting;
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

/// The battles of the week that ended `today` add up to their stretches, to the last man; how many
/// were fought.
fn add_up(f: &Fighting, today: i64, when: &str) -> usize {
    let mut fought = 0;
    for g in f.last_week.iter().filter(|g| g.outcome.engaged) {
        // Those that ended this week are in the past.
        let past = f.battles.past.iter().filter(|x| {
            x.end != Some(BattleEnd::BrokenOff) && x.since + 7 * i64::from(x.weeks - 1) > today - 7
        });
        let here: Vec<_> = (f.battles.open.iter().chain(past))
            .filter(|x| (x.from, x.into, x.a, x.b) == (g.from, g.into, g.a, g.b))
            .collect();
        if here.is_empty() {
            continue;
        }
        assert!(here.len() <= 4, "{when}: {here:?}");
        for i in 0..2 {
            let sum: u64 = here.iter().map(|x| x.lost_week[i]).sum();
            assert_eq!(sum, g.outcome.losses[i], "{when}: {here:?}");
        }
        assert!(here.iter().all(|x| x.km_week == g.outcome.advance_km));
        fought += here.len();
    }
    fought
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
            fought += add_up(f, today, &format!("{player} week {k}"));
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

/// A campaign saved with battles open and others ended goes on as the one that never stopped.
#[test]
fn a_reload_goes_on_the_same() {
    let d = data(true);
    let mut s = at_war(&d, "FRA", "GER");
    let saved = (1..=26).find(|&k| {
        week(&mut s, k);
        let b = &s.world().war.fighting.battles;
        !b.open.is_empty() && !b.past.is_empty()
    });
    let saved = saved.expect("no week with a battle open and another ended");
    let kept = s.world().war.fighting.battles.clone();
    println!(
        "ZZ week {saved}: {} open, {} past",
        kept.open.len(),
        kept.past.len()
    );
    let bytes = s.save("test", "").unwrap();
    let mut back = Session::load(&bytes, 2, Some(d.rules())).unwrap();
    assert_eq!(back.world().war.fighting.battles, kept);
    assert_eq!(back.state_hash(), s.state_hash());
    week(&mut s, saved + 6);
    week(&mut back, saved + 6);
    let after = &s.world().war.fighting.battles;
    assert_ne!(*after, kept);
    assert_eq!(back.world().war.fighting.battles, *after);
    assert_eq!(back.state_hash(), s.state_hash());
}

/// A civil war under its ceiling (`Switches::civil_war_any`), with the player on the side of the
/// government: the battles count the losses the ceiling left, and the war costs what it costs
/// without them.
#[test]
fn a_civil_war_keeps_its_ceiling_battle_by_battle() {
    let run = |on: bool| {
        let mut d = data(on);
        d.switches.civil_war_any = true;
        let civil = {
            let c = d.war.as_mut().unwrap().conduct.as_mut().unwrap();
            let c = c.colonial.as_mut().unwrap().civil.as_mut().unwrap();
            c.legitimacy_max = 1000;
            c.any.as_mut().unwrap().land.legitimacy_max = 1000;
            c.movement
        };
        let k = (d.rules().fight.as_ref())
            .and_then(|f| f.colonial.clone())
            .unwrap();
        let from = Date::new(1925, 1, 1);
        let mut s = Session::new(d.new_world(), 1925, from, 2, Some(d.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: "CHN".into() });
        s.sim.run_until(Date::new(1925, 2, 3));
        let chn = ix(s.world(), "CHN");
        s.sim.world_mut().politics.movements[usize::from(chn)][civil].support = 600;
        let mut days = 0;
        let rebels = loop {
            s.sim.step();
            let w = s.world();
            if let Some(x) = w.civil.wars.iter().find(|x| x.owner == chn && x.opened) {
                break ix(w, &x.rebels);
            }
            days += 1;
            assert!(days < 60, "no civil war: {:?}", w.civil.wars);
        };
        s.submit(GameCommand::SetPosture {
            tag: "CHN".into(),
            enemy: s
                .world()
                .countries
                .iter()
                .nth(rebels.into())
                .unwrap()
                .1
                .tag
                .clone(),
            attack: true,
        });
        let (mut lost, mut fought, mut bound) = (Vec::new(), 0, 0);
        for n in 1..=12 {
            let w = s.world();
            let Some(rec) = w.war.colonial.iter().find(|c| c.colony == rebels) else {
                break;
            };
            let cap = civil_any::loss_cap(&k, w, rec).expect("a ceiling");
            // To the day after the next Monday, when the week is fought.
            loop {
                s.sim.step();
                if s.sim.clock().date.to_days().rem_euclid(7) == TODAY.to_days().rem_euclid(7) {
                    break;
                }
            }
            let f = &s.world().war.fighting;
            let week: u64 = (f.last_week.iter())
                .filter(|g| [g.a, g.b].contains(&rebels))
                .map(|g| g.outcome.losses[0] + g.outcome.losses[1])
                .sum();
            // The people change a little in the week.
            assert!(week <= cap + cap / 50 + 2, "week {n}: {week} over {cap}");
            bound += usize::from(week + cap / 20 >= cap);
            let today = s.sim.clock().date.to_days();
            fought += add_up(f, today, &format!("civil week {n}"));
            lost.push(week);
        }
        println!("ZZ battles {on}: lost {lost:?}, {fought} battle-weeks, at the ceiling {bound}");
        (lost, fought, bound)
    };
    let (off, on) = (run(false), run(true));
    assert_eq!((off.1, on.1 > 0), (0, true));
    assert!(on.2 > 0, "the ceiling never held");
    assert_eq!(off.0[0], on.0[0]);
}

/// Ten years of `play` with the switch and without it, side by side: who died, which wars, how
/// long the run takes. France first at war with Germany, then at peace.
#[test]
#[ignore = "a measure of ten years, four times"]
fn ten_years_with_and_without() {
    for war in [true, false] {
        for on in [false, true, true, false] {
            let d = data(on);
            let mut s = if war {
                at_war(&d, "FRA", "GER")
            } else {
                let from = Date::new(1925, 1, 1);
                let mut s = Session::new(d.new_world(), 1925, from, 2, Some(d.rules()));
                s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
                s.sim.run_until(TODAY);
                s
            };
            let (mut all, mut mine, mut wars) = (0u64, 0u64, BTreeSet::new());
            let (mut most, mut battles) = (0, BTreeSet::new());
            let fra = ix(s.world(), "FRA");
            let clock = std::time::Instant::now();
            for k in 1..=520 {
                week(&mut s, k);
                let w = s.world();
                for g in &w.war.fighting.last_week {
                    all += g.outcome.losses[0] + g.outcome.losses[1];
                    mine += if g.a == fra { g.outcome.losses[0] } else { 0 };
                    mine += if g.b == fra { g.outcome.losses[1] } else { 0 };
                }
                wars.extend(w.war.conflicts.wars.iter().map(|x| {
                    let of = |c: &[u16]| {
                        (c.iter())
                            .map(|&c| w.countries.iter().nth(c.into()).unwrap().1.tag.clone())
                            .collect::<Vec<_>>()
                            .join("+")
                    };
                    (x.id, of(&x.side_a[..1]), of(&x.side_b[..1]), x.since)
                }));
                let b = &w.war.fighting.battles;
                most = most.max(b.open.len());
                battles.extend(b.open.iter().map(|x| x.id));
            }
            let took = clock.elapsed().as_secs_f64();
            println!(
                "ZZ war {war} battles {on}: {took:.1} s, lost {all} (France {mine}), {} wars, \
                 {} battles, at most {most} open, hash {:?}",
                wars.len(),
                battles.len(),
                s.state_hash()
            );
            println!("ZZ   {wars:?}");
        }
    }
}
