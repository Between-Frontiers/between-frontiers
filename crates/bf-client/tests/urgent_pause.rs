//! The clock stops by itself when the peace the enemy offered has seven days left: at full speed,
//! on the very day, once; not as a save opens with it, nor with the option off.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bf_client::sim::{Command, SimHandle, Snapshot};
use bf_client::urgent;
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::WarOn;
use laplace_schelling::Date;

const ME: &str = "BRA";
const FOE: &str = "URY";

fn annexed() -> Proposal {
    Proposal {
        side_a: vec![ME.into()],
        side_b: vec![FOE.into()],
        clauses: vec![Clause {
            kind: ClauseKind::Union,
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    }
}

/// Brazil at war with Uruguay, which surrendered on 3 February 1925 and waits for four weeks; the
/// campaign goes on until `until` before it is opened.
fn opened(until: Date) -> (SimHandle, Date) {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let play = GameData::profile(&root.join("data"), "play").unwrap();
    let data = GameData::load_with(&root, &play).unwrap();
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: ME.into() });
    let today = Date::new(1925, 2, 3);
    s.sim.run_until(today);
    let w = s.sim.world_mut();
    let index = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
    let war = WarOn {
        id: 0,
        side_a: vec![index(ME)],
        side_b: vec![index(FOE)],
        crisis: u32::MAX,
        demand: annexed(),
        since: (1925, 1, 1),
    };
    w.war.conflicts.wars.push(war);
    let table = &mut w.treaties.table;
    table.propose(FOE, ME, annexed(), today).expect("sent");
    let due = table.open.last().expect("on the table").deadline;
    s.sim.run_until(until);
    let sim = SimHandle::start(s, Some(data.rules()), Default::default(), || {});
    (sim, due)
}

/// The first snapshot with every command answered that `ok` accepts.
fn wait(sim: &SimHandle, ok: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(300) {
        let settled = sim.settled();
        let s = sim.snapshot();
        if settled && ok(&s) {
            return s;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!(
        "no such snapshot in five minutes: {:?}",
        sim.snapshot().date
    );
}

fn run(sim: &SimHandle) {
    sim.send(Command::SetSpeed(5));
    sim.send(Command::SetPaused(false));
}

#[test]
fn the_clock_stops_once_with_seven_days_left() {
    let (sim, due) = opened(Date::new(1925, 2, 3));
    run(&sim);
    let s = wait(&sim, |s| s.paused);
    assert_eq!(due.to_days() - s.date.to_days(), urgent::DAYS);
    assert_eq!(s.speed, 5, "the speed is what it was");
    let why = &s.stopped[..];
    assert_eq!(why.len(), 1, "{why:?}");
    assert_eq!(
        (why[0].from.as_str(), why[0].days),
        (FOE, Some(urgent::DAYS))
    );
    // Resumed, it goes on past the deadline.
    sim.send(Command::SetPaused(false));
    let s = wait(&sim, |s| s.paused || s.date > due);
    assert!(!s.paused && s.stopped.is_empty(), "{:?}", s.stopped);
}

#[test]
fn a_save_that_opens_with_it_does_not_stop_nor_does_the_option_off() {
    let late = Date::new(1925, 2, 27);
    for (until, off) in [(late, false), (Date::new(1925, 2, 3), true)] {
        let (sim, due) = opened(until);
        if off {
            sim.send(Command::PauseUrgent(false));
        }
        assert!(wait(&sim, |_| true).stopped.is_empty());
        run(&sim);
        let s = wait(&sim, |s| s.paused || s.date > due);
        // `paused` is also the opening's: only a date past the deadline proves it ran.
        assert!(s.date > due, "off {off}: stopped on {:?}", s.date);
    }
}
