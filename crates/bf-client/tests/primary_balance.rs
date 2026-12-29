//! The week's primary result: every week that closes is kept once, whatever the speed, with the
//! same balance the budget shows; a decision does not erase the record, and a save opens with the
//! one week it holds.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bf_client::budget_weeks::SHOWN;
use bf_client::sim::{Command, SimHandle, Snapshot};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::{Date, Weekday};

const TAG: &str = "FRA";

fn france(until: Date) -> (GameData, Session) {
    GameData::open_with_profile("play");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = GameData::load(&root).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 7, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
    s.sim.run_until(until);
    (data, s)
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
    panic!("no such snapshot in five minutes");
}

/// The Mondays from `from` to the day before `to`, whose own day has not run.
fn mondays(from: Date, to: Date) -> Vec<Date> {
    (from.to_days()..to.to_days())
        .map(Date::from_days)
        .filter(|d| d.weekday() == Weekday::Monday)
        .collect()
}

fn same_balance(s: &Snapshot) {
    let week = s.weeks.last().expect("a week");
    let shown = s.government.as_ref().expect("the budget").balance();
    let off = (week.balance() - shown).abs();
    assert!(off <= 1e-6 * shown.abs().max(1.0), "{week:?} and {shown}");
}

#[test]
fn every_week_is_kept_once_from_the_first_day() {
    let first = Date::new(1925, 1, 1);
    let (data, session) = france(first);
    let sim = SimHandle::start(session, Some(data.rules()), Default::default(), || {});
    let opening = wait(&sim, |_| true);
    assert_eq!(opening.weeks.last(), None, "no week has closed");
    sim.send(Command::SetSpeed(5));
    sim.send(Command::SetPaused(false));
    wait(&sim, |s| s.weeks.shown().len() >= 6);
    // A decision reads every view again, and the record stays.
    sim.send(Command::Issue(GameCommand::SetTaxRates {
        tag: TAG.into(),
        rates: Some([100, 200, 300]),
    }));
    wait(&sim, |s| s.weeks.shown().len() >= 10);
    sim.send(Command::SetPaused(true));
    let now = wait(&sim, |s| s.paused);
    let days: Vec<Date> = now.weeks.shown().iter().map(|w| w.day).collect();
    let all = mondays(first, now.date);
    assert_eq!(days, all[all.len().saturating_sub(SHOWN)..]);
    same_balance(&now);
    let year = now.weeks.year().expect("the year");
    assert_eq!(year.since, None, "the whole year was seen");
}

#[test]
fn a_save_opens_with_the_week_it_holds() {
    let until = Date::new(1925, 3, 18);
    let (data, session) = france(until);
    let sim = SimHandle::start(session, Some(data.rules()), Default::default(), || {});
    let s = wait(&sim, |_| true);
    let days: Vec<Date> = s.weeks.shown().iter().map(|w| w.day).collect();
    assert_eq!(days, [Date::new(1925, 3, 16)]);
    same_balance(&s);
    assert_eq!(s.weeks.year().unwrap().since, Some(days[0]));
}
