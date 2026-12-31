//! The war window's "Frentes" tab (switch `fronts`): the Soviet Union, played, at war with Poland
//! and its allies. The tab opens on the fronts the game laid down at the start (one per enemy,
//! every division on one, the line covered), and a division sent to the reserve while paused
//! shows there in the next snapshot, with its weeks by rail, the tick unchanged. And the same with
//! the rules the player's own game opens with, whose army is in contingents: Brazil at war with
//! Uruguay.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bf_client::fronts_view::{Arrival, FrontsView};
use bf_client::sim::{Command, SimHandle, Snapshot};
use bf_sim::game::{GameCommand, Session};
use bf_sim::war::contingents::Stand;
use bf_sim::war::fronts::Place;

#[path = "common/war_case.rs"]
mod war_case;
use war_case::at_war;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data() -> bf_sim::data::GameData {
    let mut d = bf_sim::data::GameData::load(&root()).expect("game data");
    d.enable_crisis();
    d.switches.war = true;
    d.switches.fronts = true;
    d
}

fn wait(sim: &SimHandle, ok: impl Fn(&Snapshot) -> bool) -> Option<Snapshot> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(120) {
        let s = sim.snapshot();
        if ok(&s) {
            return Some(s);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

#[test]
fn the_tab_reads_the_fronts_and_a_division_sent_shows_at_once() {
    let d = data();
    let rules = d.rules();
    let s = at_war(&d);
    let sim = SimHandle::start(s, Some(rules), Default::default(), || {});
    let before = wait(&sim, |s| s.fronts.is_some()).expect("the fronts' view");
    let v = before.fronts.as_ref().unwrap();
    assert!(v.fronts.len() >= 2, "a front per enemy: {:?}", v.fronts);
    assert!(v.uncovered.is_empty(), "the line covered at the start");
    assert!(!v.divisions.is_empty());
    assert!(!v.line.is_empty());
    assert!(!v.in_contingents());
    // Every journey the screen offers says when it ends.
    for d in &v.divisions {
        let to = (v.fronts.iter().map(|f| Place::Front(f.id))).chain([Place::Reserve]);
        for to in to.filter(|to| d.place != (*to).into()) {
            let j = v.journey(d, to);
            assert!(matches!(j, Some(Arrival::In { weeks: 1.., .. })), "{j:?}");
        }
    }
    for f in &v.fronts {
        assert!(f.km > 0.0, "{f:?}");
        assert!(f.men > 0, "{f:?}");
        assert!(!f.targets.is_empty(), "{f:?}");
        // Its own enemy's states first, then the other enemies', each with who holds it.
        let own = f.targets.len() - f.others.len();
        let rest: Vec<u16> = f.others.iter().map(|(s, _)| *s).collect();
        assert_eq!(f.targets[own..], rest[..], "{f:?}");
        assert!(f.others.iter().all(|(_, tag)| *tag != f.enemy), "{f:?}");
    }
    assert!(
        v.fronts.iter().any(|f| !f.others.is_empty()),
        "a front next to a second enemy: {:?}",
        v.fronts
    );
    let d0 = v
        .divisions
        .iter()
        .find(|d| matches!(d.place, Stand::Front(_)) && !d.moving())
        .expect("a division on a front")
        .clone();
    sim.send(Command::Issue(GameCommand::SendDivisions {
        tag: "SOV".into(),
        divisions: vec![d0.id],
        to: Place::Reserve,
    }));
    let after = wait(&sim, |s| {
        s.fronts
            .as_ref()
            .and_then(|v| v.divisions.iter().find(|d| d.id == d0.id))
            .is_some_and(|d| d.place == Stand::Reserve)
    })
    .expect("the division in the reserve while paused");
    assert_eq!(after.tick, before.tick, "paused: no tick ran");
    let moved = after
        .fronts
        .as_ref()
        .unwrap()
        .divisions
        .iter()
        .find(|d| d.id == d0.id)
        .unwrap()
        .clone();
    let foretold = v.journey(&d0, Place::Reserve);
    assert!(
        matches!(moved.arrival, Arrival::In { weeks: 1.., .. }),
        "its weeks by rail, worked out at once: {moved:?}"
    );
    assert_eq!(Some(moved.arrival), foretold, "as the button said");
}

/// The view of a session, as the simulation's thread reads it.
fn read(s: &Session, d: &bf_sim::data::GameData) -> FrontsView {
    let r = d.rules();
    let (military, _) = r.war.as_ref().expect("the forces");
    let days = s.clock().date.to_days();
    let setup = r.fight.as_deref().expect("the war's setup");
    bf_client::fronts_view::read(s.world(), "BRA", setup, military, days).expect("the view")
}

/// No number the screen would write is a placeholder of the simulation's.
fn sane(v: &FrontsView) {
    let ok = |a: Arrival| match a {
        Arrival::In { weeks, .. } => (1..=520).contains(&weeks),
        _ => true,
    };
    for d in &v.divisions {
        assert!(ok(d.arrival), "{d:?}");
        assert!(!d.unit.is_empty() && d.theatre.is_some(), "{d:?}");
        for to in (v.fronts.iter().map(|f| Place::Front(f.id))).chain([Place::Reserve]) {
            assert!(v.journey(d, to).is_none_or(ok), "{d:?} to {to:?}");
        }
    }
}

/// With the rules the player's game opens with the army is in contingents: the rows, the men and
/// the orders are theirs.
#[test]
fn with_the_players_rules_the_rows_are_the_contingents() {
    let d = war_case::played(&root());
    let mut s = war_case::brazil_at_war(&d);
    let started = Instant::now();
    let v = read(&s, &d);
    eprintln!("read in {:?}", started.elapsed());
    assert!(v.in_contingents());
    sane(&v);
    let ury = |v: &FrontsView| -> Vec<bf_client::fronts_view::FrontRow> {
        let mine = v.fronts.iter().filter(|f| f.enemy == "URY");
        mine.filter(|f| !f.states.is_empty()).cloned().collect()
    };
    eprintln!("{:#?}", v.fronts);
    for x in &v.divisions {
        eprintln!("{x:?}");
    }
    assert!(!v.divisions.is_empty());
    let fronts = ury(&v);
    assert!(!fronts.is_empty(), "no front against Uruguay");
    assert!(fronts.iter().any(|f| f.men > 0), "{fronts:?}");
    let r = d.rules();
    let (military, _) = r.war.as_ref().unwrap();
    let ci = (s.world().countries.iter())
        .position(|(_, c)| c.tag == "BRA")
        .unwrap();
    // Each front says the men the fighting counts on it, but for the rounding of a share.
    let cc = s.world().contingents.of(ci as u16).expect("contingents");
    let cw = &s.world().war.countries[ci];
    let forces = bf_sim::war::contingents::forces(military, cw, cc);
    for f in &v.fronts {
        let on = cc.list.iter().filter(|c| c.stand == Stand::Front(f.id));
        assert_eq!(f.divisions, on.count(), "{f:?}");
        let men = forces.get(&f.id).map_or(0, |x| x.men);
        eprintln!("front {}: {} contingents, {} men", f.id, f.divisions, f.men);
        assert!(f.men.abs_diff(men) <= 10, "{men} fight, {f:?}");
    }
    // To the man, the land formations.
    let land: i64 = (s.world().war.countries[ci].formations.iter())
        .filter(|f| military.types[f.unit as usize].domain == bf_sim::war::Domain::Land)
        .map(|f| bf_sim::war::state::men(military, f))
        .sum();
    let rows: u64 = v.divisions.iter().map(|d| d.men).sum();
    assert_eq!(rows as i64, land, "the men of the rows are the formations'");

    // One on a front, sent to the reserve, shows there while paused.
    let sent = (v.divisions.iter())
        .find(|d| matches!(d.place, Stand::Front(_)) && !d.moving())
        .expect("a contingent on a front")
        .clone();
    let foretold = v.journey(&sent, Place::Reserve).expect("a journey");
    let order = GameCommand::SendDivisions {
        tag: "BRA".into(),
        divisions: vec![sent.id],
        to: Place::Reserve,
    };
    let bytes = s.save("test", "fronts").expect("the save");
    let copy = Session::load(&bytes, 2, Some(d.rules())).expect("the save reads");
    let sim = SimHandle::start(copy, Some(d.rules()), Default::default(), || {});
    let before = wait(&sim, |s| s.fronts.is_some()).expect("the fronts' view");
    sim.send(Command::Issue(order.clone()));
    let row = |v: &FrontsView| v.divisions.iter().find(|d| d.id == sent.id).cloned();
    let after = wait(&sim, |s| {
        let v = s.fronts.as_ref();
        v.and_then(|v| row(v))
            .is_some_and(|d| d.place == Stand::Reserve)
    })
    .expect("the contingent sent to the reserve while paused");
    assert_eq!(after.tick, before.tick, "paused: no tick ran");
    let v = after.fronts.as_ref().unwrap();
    sane(v);
    assert_eq!(row(v).unwrap().arrival, foretold, "as the button said");

    // A week on, one week less.
    s.submit(order);
    for _ in 0..7 {
        s.sim.step();
    }
    let v = read(&s, &d);
    sane(&v);
    let now = row(&v).map(|d| (d.place, d.arrival));
    eprintln!("{foretold:?}, a week on {now:?}");
    match foretold {
        Arrival::In { weeks: 1, .. } => {
            assert!(
                now.is_none_or(|n| n == (Stand::Reserve, Arrival::There)),
                "{now:?}"
            );
        }
        Arrival::In { weeks, by_sea } => {
            let weeks = weeks - 1;
            assert_eq!(now, Some((Stand::Reserve, Arrival::In { weeks, by_sea })));
        }
        other => panic!("no date for a journey at home: {other:?}"),
    }
}

fn front_against<'a>(s: &'a Snapshot, enemy: &str) -> Option<&'a bf_client::war_view::Front> {
    s.war
        .as_ref()?
        .wars
        .iter()
        .flat_map(|w| &w.fronts)
        .find(|f| f.enemy == enemy)
}

/// One posture in sight: "Atacar" in the war tab sets every front against the enemy at once,
/// paused, and both tabs say so; a front set by hand after it is an exception, and the war tab
/// reads the order the fronts hold.
#[test]
fn the_war_tabs_order_shows_on_both_tabs_at_once() {
    let d = data();
    let rules = d.rules();
    let sim = SimHandle::start(at_war(&d), Some(rules), Default::default(), || {});
    let before = wait(&sim, |s| {
        s.fronts.is_some() && front_against(s, "POL").is_some()
    })
    .expect("the views");
    let f = front_against(&before, "POL").unwrap();
    let (_, m) = f.drawn.expect("the drawn fronts against Poland");
    assert!(m >= 1);
    sim.send(Command::Issue(GameCommand::SetPosture {
        tag: "SOV".into(),
        enemy: "POL".into(),
        attack: f.order() != Some(true),
    }));
    let want = f.order() != Some(true);
    let after = wait(&sim, |s| {
        front_against(s, "POL").is_some_and(|f| f.order() == Some(want))
    })
    .expect("the war tab's order, while paused");
    assert_eq!(after.tick, before.tick, "paused: no tick ran");
    let pol = |s: &Snapshot| -> Vec<bf_client::fronts_view::FrontRow> {
        s.fronts
            .as_ref()
            .unwrap()
            .fronts
            .iter()
            .filter(|f| f.enemy == "POL")
            .cloned()
            .collect()
    };
    let rows = wait(&sim, |s| {
        s.fronts.is_some() && pol(s).iter().all(|f| f.attack == want)
    })
    .map(|s| pol(&s))
    .expect("every front against Poland takes it");
    assert!(rows.iter().all(|f| !f.exception), "{rows:?}");
    // One front set by hand: an exception, and the war tab reads the fronts.
    let one = rows[0].id;
    sim.send(Command::Issue(GameCommand::SetFrontPosture {
        tag: "SOV".into(),
        front: one,
        attack: !want,
    }));
    let set = wait(&sim, |s| {
        s.fronts.is_some() && pol(s).iter().any(|f| f.id == one && f.attack == !want)
    })
    .expect("the front set by hand");
    assert!(pol(&set).iter().any(|f| f.id == one && f.exception));
    let order = wait(&sim, |s| {
        front_against(s, "POL").is_some_and(|f| f.order() != Some(want))
    })
    .map(|s| front_against(&s, "POL").unwrap().order())
    .expect("the war tab reads the fronts");
    if rows.len() == 1 {
        assert_eq!(order, Some(!want));
    } else {
        assert_eq!(order, None, "mixed");
    }
}

/// Without the drawn fronts the war tab reads its own posture, as before.
#[test]
fn off_the_war_tab_reads_its_posture() {
    let mut d = data();
    d.switches.fronts = false;
    let rules = d.rules();
    let sim = SimHandle::start(at_war(&d), Some(rules), Default::default(), || {});
    let s = wait(&sim, |s| front_against(s, "POL").is_some()).expect("the war view");
    let f = front_against(&s, "POL").unwrap();
    assert!(f.drawn.is_none());
    assert_eq!(f.order(), Some(f.attack));
}

/// A front drawn over another takes its states and not its men: the tab says so, knows where they
/// belong, and the draft that would do it is told beforehand.
#[test]
fn a_front_with_no_states_shows_its_men_and_where_they_belong() {
    let d = war_case::played(&root());
    let s = war_case::brazil_at_war(&d);
    let v = read(&s, &d);
    let f = (v.fronts.iter().find(|f| f.men > 0)).expect("a front with men");
    let states = f.states.iter().copied().collect();
    let men = v.men_at(Stand::Front(f.id));
    assert_eq!(v.stranded_men(None, &states), men, "a new one over it");
    assert_eq!(v.stranded_men(Some(f.id), &states), 0, "itself redrawn");

    let mut s = war_case::brazil_drawn_over(&d);
    let v = read(&s, &d);
    sane(&v);
    let empty = (v.fronts.iter())
        .find(|f| f.states.is_empty() && f.divisions > 0)
        .unwrap_or_else(|| panic!("no front left with men and no state: {:?}", v.fronts));
    assert!(v.men_at(Stand::Front(empty.id)) > 0);
    let heir = v.heir(empty).expect("the front with the territory");
    assert!(heir.enemy == "URY" && !heir.states.is_empty(), "{heir:?}");
    let ids: Vec<u32> = (v.divisions.iter())
        .filter(|d| d.place == Stand::Front(empty.id))
        .map(|d| d.id)
        .collect();

    // Left alone, the front closes when the week turns and its men are in the reserve.
    let mut left = war_case::brazil_drawn_over(&d);
    for _ in 0..7 {
        left.sim.step();
    }
    let after = read(&left, &d);
    assert!(after.front(empty.id).is_none(), "{:?}", after.fronts);
    for d in after.divisions.iter().filter(|d| ids.contains(&d.id)) {
        assert_eq!(d.place, Stand::Reserve, "{d:?}");
    }

    s.submit(GameCommand::SendDivisions {
        tag: "BRA".into(),
        divisions: ids,
        to: Place::Front(heir.id),
    });
    for _ in 0..21 {
        s.sim.step();
    }
    let v = read(&s, &d);
    let there = v.front(heir.id).expect("still there");
    assert!(there.men > 0, "the men on the line again: {:?}", v.fronts);
}
