//! The road to the line (switch `march_to_the_line`, docs/war.pt-BR.md, "A viagem até a frente"),
//! under the player's profile.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::WarOn;
use bf_sim::war::contingents::Stand;
use bf_sim::war::crisis::land_men;
use bf_sim::war::opening::{Roads, forecast, plan, there};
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
    d.switches.march_to_the_line = on;
    d
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn start(d: &GameData, player: &str) -> Session {
    let from = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, from, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: player.into() });
    s.sim.run_until(TODAY);
    s
}

fn declare(s: &mut Session, by: &str, on: &str, since: Date) {
    let w = s.sim.world_mut();
    let (a, b, id) = (ix(w, by), ix(w, on), w.war.conflicts.next_id);
    w.war.conflicts.next_id += 1;
    w.war.conflicts.wars.push(WarOn {
        id,
        side_a: vec![a],
        side_b: vec![b],
        crisis: 0,
        demand: Proposal {
            side_a: vec![by.into()],
            side_b: vec![on.into()],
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
        since: (since.year, since.month, since.day),
    });
}

/// Per mille of the army of `c` on the line with `e` after each of the first weeks.
fn arrived(d: &GameData, w: &GameWorld, c: &str, e: &str) -> Vec<u64> {
    let rules = d.rules();
    let setup = rules.fight.as_deref().unwrap();
    let roads = Roads::of(setup, w, &w.war.fighting, &[], TODAY.to_days()).expect("the switch");
    (0..5)
        .map(|k| there(&roads.army(ix(w, c), ix(w, e), k), 1000))
        .collect()
}

/// Each army comes at the pace of its country: Brazil in three weeks, France in one; the one
/// state of Paraguay is all on the border.
#[test]
fn an_army_comes_from_where_its_people_live() {
    let d = data(true);
    let w = d.new_world();
    for (c, e) in [
        ("BRA", "PRY"),
        ("PRY", "BRA"),
        ("BRA", "URY"),
        ("ARG", "BRA"),
        ("GER", "FRA"),
        ("FRA", "GER"),
        ("SOV", "POL"),
    ] {
        println!("ZZ {c} {e} {:?}", arrived(&d, &w, c, e));
    }
    let bra = arrived(&d, &w, "BRA", "PRY");
    assert!((10..100).contains(&bra[0]), "{bra:?}");
    assert!(bra.windows(2).all(|x| x[0] <= x[1]), "{bra:?}");
    assert!(bra[1] < 500 && bra[4] == 1000, "{bra:?}");
    assert_eq!(arrived(&d, &w, "PRY", "BRA"), [1000; 5]);
    let fra = arrived(&d, &w, "FRA", "GER");
    assert!(fra[0] < 200 && fra[1] > 900, "{fra:?}");
}

/// The contingents of the player arrive whole, each in its week, and together as the curve; the
/// declaration said so.
#[test]
fn the_contingents_arrive_as_the_forecast_said() {
    let d = data(true);
    let rules = d.rules();
    let mil = &d.war.as_ref().unwrap().military;
    let mut s = start(&d, "BRA");
    let (bra, pry) = (ix(s.world(), "BRA"), ix(s.world(), "PRY"));
    let men = |w: &GameWorld, c: u16| land_men(mil, &w.war, usize::from(c)) as u64;
    let told = {
        let w = s.world();
        let setup = rules.fight.as_deref().unwrap();
        let sides = ((bra, men(w, bra)), (pry, men(w, pry)));
        forecast(setup, w, TODAY.to_days(), sides.0, sides.1).expect("a border")
    };
    println!("ZZ told {told:?}");
    assert!(told.here > 0 && told.here * 10 < told.on_the_way());
    assert_eq!(told.elsewhere, 0);
    let paraguay = men(s.world(), pry);
    assert!(
        told.enemy.abs_diff(paraguay) <= 1,
        "one state, all of it on the line"
    );

    declare(&mut s, "BRA", "PRY", TODAY);
    let before: Fixed = (s.world().contingents.of(bra).unwrap().list.iter())
        .map(|c| c.elements())
        .sum();
    let mut seen = Vec::new();
    for week in 0..=u32::from(told.last()) {
        // Monday's week of war, then the look of the player on Tuesday.
        s.sim
            .run_until(Date::from_days(TODAY.to_days() + 7 * i64::from(week) + 7));
        let cc = s.world().contingents.of(bra).unwrap();
        let here: Fixed = (cc.list.iter())
            .filter(|c| c.transit == 0 && matches!(c.stand, Stand::Front(_)))
            .map(|c| c.elements())
            .sum();
        seen.push(here);
        if week == 0 {
            let all: Fixed = cc.list.iter().map(|c| c.elements()).sum();
            // An element is a thousand men: who is missing fell in the week's fighting.
            let book = &s.world().war.fighting.losses;
            let fell = book.iter().find(|l| l.0 == bra).map_or(0, |l| l.1);
            let gap = all + Fixed::from_ratio(fell as i64, 1000) - before;
            println!("ZZ before {before:?} after {all:?} fell {fell}");
            assert!(
                gap.abs() <= Fixed::from_ratio(2, 1000),
                "a guard detached is no new man: {before:?}, {all:?} and {fell} fallen"
            );
        }
    }
    println!("ZZ seen {seen:?} of {before:?}");
    assert!(seen[0].is_positive() && seen[0] * 2 < before, "{seen:?}");
    assert!(seen.windows(2).all(|x| x[1] >= x[0] * 9 / 10), "{seen:?}");
    assert!(
        *seen.last().unwrap() * 10 > before * 7,
        "{seen:?} of {before:?}"
    );
}

/// The owner's case: at war with Uruguay, Brazil declares war on Paraguay. The contingents on
/// Uruguay's front stay there, and the declaration says so.
#[test]
fn who_is_on_another_front_does_not_show_up_on_the_new_one() {
    let d = data(true);
    let rules = d.rules();
    let mil = &d.war.as_ref().unwrap().military;
    let mut s = start(&d, "BRA");
    declare(&mut s, "BRA", "URY", TODAY);
    let later = Date::from_days(TODAY.to_days() + 35);
    s.sim.run_until(later);
    let w = s.world();
    let (bra, pry) = (ix(w, "BRA"), ix(w, "PRY"));
    if w.war.conflicts.wars.is_empty() {
        panic!("the war with Uruguay ended within five weeks: the case needs another date");
    }
    let men = |c: u16| land_men(mil, &w.war, usize::from(c)) as u64;
    let setup = rules.fight.as_deref().unwrap();
    let told = forecast(setup, w, later.to_days(), (bra, men(bra)), (pry, men(pry))).unwrap();
    println!("ZZ second war {told:?}");
    assert!(told.elsewhere > 0);
    assert!(told.here + told.on_the_way() < told.elsewhere);
    // The rule of the AI, on the same map: nobody of Brazil's is there on the first day.
    let roads = Roads::of(setup, w, &w.war.fighting, &[], later.to_days()).unwrap();
    assert_eq!(there(&roads.army(bra, pry, 0), 1000), 0);

    declare(&mut s, "BRA", "PRY", later);
    s.sim.run_until(Date::from_days(later.to_days() + 7));
    let w = s.world();
    let cc = w.contingents.of(bra).unwrap();
    let cf = w.war.fronts.of(bra).unwrap();
    let on = |enemy: u16| -> Fixed {
        (cc.list.iter())
            .filter(|c| c.transit == 0)
            .filter(|c| {
                matches!(c.stand, Stand::Front(f) if cf.front(f).is_some_and(|f| f.enemy == enemy))
            })
            .map(|c| c.elements())
            .sum()
    };
    assert!(
        on(ix(w, "URY")) > on(pry) * 4,
        "{:?} {:?}",
        on(ix(w, "URY")),
        on(pry)
    );
}

/// A front with nobody on it: the enemy walks in at the pace of an empty stretch, and no state
/// falls on the first week, whichever side is the big one.
#[test]
fn an_empty_front_is_walked_into_not_lost_at_once() {
    let d = data(true);
    for (me, by, on) in [
        ("BRA", "PRY", "BRA"),
        ("PRY", "BRA", "PRY"),
        ("SOV", "POL", "SOV"),
    ] {
        let mut s = start(&d, me);
        // Everyone of the player's is held far from the line.
        let c = ix(s.world(), me);
        for x in &mut s.sim.world_mut().contingents.of_mut(c).unwrap().list {
            x.stand = Stand::Front(9_999);
        }
        declare(&mut s, by, on, TODAY);
        s.sim.run_until(Date::from_days(TODAY.to_days() + 7));
        let f = &s.world().war.fighting;
        assert!(f.control.is_empty(), "{by} on {on}: {:?}", f.control);
        for g in &f.last_week {
            println!("ZZ {by} on {on}: {:?} km", g.outcome.advance_km);
        }
    }
}

/// With the switch off the whole army of peace is on the line on the first day, and nothing is
/// told.
#[test]
fn off_everyone_is_there() {
    let d = data(false);
    let rules = d.rules();
    let mut s = start(&d, "BRA");
    let (bra, pry) = (ix(s.world(), "BRA"), ix(s.world(), "PRY"));
    let setup = rules.fight.as_deref().unwrap();
    assert!(forecast(setup, s.world(), TODAY.to_days(), (bra, 1), (pry, 1)).is_none());
    declare(&mut s, "BRA", "PRY", TODAY);
    s.sim.run_until(Date::from_days(TODAY.to_days() + 7));
    let cc = s.world().contingents.of(bra).unwrap();
    assert!(cc.list.iter().all(|c| c.transit == 0));
}

/// The plan alone: the guard is cut out of the contingent it is part of, the others come whole.
#[test]
fn the_guard_is_cut_and_the_rest_come_whole() {
    let d = data(true);
    let s = start(&d, "BRA");
    let cc = s.world().contingents.of(ix(s.world(), "BRA")).unwrap();
    let ids: Vec<u32> = cc.list.iter().map(|c| c.id).collect();
    let all: Fixed = cc.list.iter().map(|c| c.elements()).sum();
    let (weeks, cut) = plan(cc, &ids, &vec![(0, 30), (1, 170), (2, 800)]);
    let (id, n) = cut.expect("a guard");
    assert_eq!(id, ids[0]);
    assert!((n - all * 30 / 1000).abs() <= Fixed::from_ratio(2, 1000));
    assert!(weeks.iter().all(|w| w.1 > 0));
    assert_eq!(weeks.last().unwrap().1, 2);
    let (weeks, cut) = plan(cc, &ids, &vec![(0, 1000)]);
    assert!(cut.is_none() && weeks.iter().all(|w| w.1 == 0));
    // Nobody of the line's own: no guard, and nobody on the first day.
    let (weeks, cut) = plan(cc, &ids, &vec![(2, 10), (3, 10)]);
    assert!(cut.is_none() && weeks.iter().all(|w| w.1 >= 2));
}

/// The measure before the switch goes on in `play`: Brazil attacks Paraguay in 1925 with the
/// army it has, the switch on and off.
/// `cargo test --release -p bf-sim --test march_to_the_line -- --ignored --nocapture brazil`
#[test]
#[ignore = "a measure"]
fn brazil_against_paraguay() {
    let on = std::env::var("BF_ON").is_ok_and(|v| v == "1");
    let me = std::env::var("BF_ME").unwrap_or_else(|_| "BRA".into());
    let d = data(on);
    let mil = &d.war.as_ref().unwrap().military;
    let mut s = start(&d, &me);
    let (bra, pry) = (ix(s.world(), "BRA"), ix(s.world(), "PRY"));
    declare(&mut s, "BRA", "PRY", TODAY);
    if me == "BRA" {
        s.submit(GameCommand::SetPosture {
            tag: "BRA".into(),
            enemy: "PRY".into(),
            attack: true,
        });
    }
    for week in 0..104i64 {
        s.sim
            .run_until(Date::from_days(TODAY.to_days() + 7 * week + 7));
        let w = s.world();
        let men = |c: u16| land_men(mil, &w.war, usize::from(c));
        let km: Vec<String> = (w.war.fighting.last_week.iter())
            .map(|g| format!("{:?}", g.outcome.advance_km))
            .collect();
        println!(
            "ZZ on={on} me={me} week={week} bra={} pry={} held={:?} km={km:?}",
            men(bra),
            men(pry),
            w.war.fighting.control
        );
        if w.war.conflicts.wars.is_empty() {
            println!("ZZ on={on} me={me} ended week={week}");
            break;
        }
    }
}
