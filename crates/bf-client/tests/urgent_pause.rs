//! The clock stops by itself when an answer with a price has seven days left: at full speed, on
//! the very day, once; not as a save opens with it, nor with the option off, nor for a common
//! proposal.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bf_client::sim::{Command, SimHandle, Snapshot};
use bf_client::{notices::Kind, urgent};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::third::{BOND, Call, CallSide};
use bf_sim::war::{Crisis, Stage, WarOn};
use laplace_schelling::Date;

const ME: &str = "BRA";
const FOE: &str = "URY";
const OTHER: &str = "ARG";

/// The day what waits for Brazil arrives.
fn arrival() -> Date {
    Date::new(1925, 2, 3)
}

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

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn war(w: &mut GameWorld, a: &str, b: &str) {
    let war = WarOn {
        id: 0,
        side_a: vec![index(w, a)],
        side_b: vec![index(w, b)],
        crisis: u32::MAX,
        demand: annexed(),
        since: (1925, 1, 1),
    };
    w.war.conflicts.wars.push(war);
}

/// Uruguay's proposal, on the table for four weeks.
fn proposal(w: &mut GameWorld) {
    let table = &mut w.treaties.table;
    let sent = table.propose(FOE, ME, annexed(), arrival());
    assert!(sent.is_some(), "not on the table");
}

/// Brazil at war with Uruguay, which surrendered.
fn surrender(w: &mut GameWorld) {
    war(w, ME, FOE);
    proposal(w);
}

/// A demand of Uruguay with two weeks to go.
fn demand(w: &mut GameWorld) {
    let crisis = Crisis {
        id: 7,
        by: index(w, FOE),
        target: index(w, ME),
        demand: annexed(),
        weeks_left: 2,
        stage: Stage::Waiting,
        casus_belli: true,
    };
    w.war.conflicts.crises.push(crisis);
}

/// Argentina declared on Uruguay, which calls Brazil and waits for two weeks.
fn call(w: &mut GameWorld) {
    war(w, OTHER, FOE);
    let call = Call {
        war: 0,
        party: index(w, ME),
        side: CallSide::Defender,
        agreement: BOND,
        clause: 0,
        weeks_left: 2,
    };
    w.war.conflicts.calls.push(call);
}

/// The last day of the four weeks of a proposal.
fn due() -> Date {
    let weeks = i64::from(bf_sim::treaty_table::DEADLINE_WEEKS);
    Date::from_days(arrival().to_days() + weeks * 7)
}

/// The campaign of Brazil with `what` put in it on [`arrival`], on `until`. `stays`:
/// `Switches::peace_request_stays`, without which a request keeps its four weeks.
fn campaign(what: fn(&mut GameWorld), until: Date, stays: bool) -> (Session, GameData) {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let play = GameData::profile(&root.join("data"), "play").unwrap();
    let mut data = GameData::load_with(&root, &play).unwrap();
    data.switches.peace_request_stays = stays;
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: ME.into() });
    s.sim.run_until(arrival());
    what(s.sim.world_mut());
    s.sim.run_until(until);
    (s, data)
}

/// [`campaign`], in the interface.
fn opened(what: fn(&mut GameWorld), until: Date, stays: bool) -> SimHandle {
    let (s, data) = campaign(what, until, stays);
    SimHandle::start(s, Some(data.rules()), Default::default(), || {})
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
    let (sim, due) = (opened(surrender, arrival(), false), due());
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

/// A request of peace in doubt is taken back before the table's deadline: the clock stops with the
/// week that is left, and says how many days those are.
#[test]
fn it_stops_a_week_before_a_request_in_doubt_is_taken_back() {
    let (mut s, _) = campaign(surrender, arrival(), true);
    let id = s.world().treaties.table.open[0].id;
    let there = |s: &Session| s.world().treaties.table.open.iter().any(|p| p.id == id);
    let key = format!("proposal.{id}");
    let mut first = None;
    while there(&s) && s.clock().date <= due() {
        let now = urgent::waiting(s.world(), ME, s.clock().date, true);
        if first.is_none()
            && let Some(u) = now.into_iter().find(|u| u.key == key)
        {
            first = Some((s.clock().date.to_days(), u.days.unwrap()));
        }
        s.sim.step();
    }
    assert!(!there(&s) && s.clock().date < due(), "not taken back");
    let (day, left) = first.expect("no warning");
    println!("on {day}, {left} days left, gone by {:?}", s.clock().date);
    assert!((6..=urgent::DAYS).contains(&left), "{left}");
    // The day it goes is the one told: the clock is on that day, or on the next, once it ran.
    let gone = s.clock().date.to_days() - (day + left);
    assert!((0..=1).contains(&gone), "told {left} days, {gone} off");

    let sim = opened(surrender, arrival(), true);
    run(&sim);
    let s = wait(&sim, |s| s.paused);
    assert_eq!((s.date.to_days(), s.stopped[0].days), (day, Some(left)));
}

#[test]
fn a_save_that_opens_with_it_does_not_stop_nor_does_the_option_off() {
    let late = Date::new(1925, 2, 27);
    for (until, off) in [(late, false), (arrival(), true)] {
        let (sim, due) = (opened(surrender, until, false), due());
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

/// Their weeks run by the step of the week: the last one is the one written as zero.
#[test]
fn a_demand_and_the_call_of_an_ally_stop_it_in_their_last_week() {
    for (what, kind) in [
        (demand as fn(&mut GameWorld), Kind::Answer),
        (call, Kind::Call),
    ] {
        let sim = opened(what, arrival(), true);
        run(&sim);
        let s = wait(&sim, |s| s.paused);
        let ran = s.date.to_days() - arrival().to_days();
        assert!(
            (8..=14).contains(&ran),
            "{kind:?}: stopped after {ran} days"
        );
        let why = &s.stopped[..];
        assert_eq!(why.len(), 1, "{why:?}");
        assert_eq!((why[0].kind, why[0].from.as_str()), (kind, FOE));
        // It still waits for the answer.
        let left = s.crises.as_deref().map(|v| match kind {
            Kind::Call => v.calls[0].weeks_left,
            _ => v.crises[0].weeks_left,
        });
        assert_eq!(left, Some(0));
        sim.send(Command::SetPaused(false));
        let after = Date::from_days(s.date.to_days() + 5);
        let s = wait(&sim, |s| s.paused || s.date > after);
        assert!(!s.paused, "{kind:?}: stopped twice");
    }
}

#[test]
fn a_common_proposal_does_not_stop_it() {
    let sim = opened(proposal, arrival(), true);
    run(&sim);
    let s = wait(&sim, |s| s.date > due());
    assert!(!s.paused && s.stopped.is_empty(), "{:?}", s.stopped);
}
