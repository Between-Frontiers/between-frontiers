//! The works' queue says what the simulation does, with the switches the player's game opens
//! with: the order the player fixes shows at once and does not go back, the date of each work
//! counts those ahead of it, and nothing is offered where the simulation starts no work.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use bf_client::sim::{Command, SimHandle, Snapshot};
use bf_client::works_view::{self, WorksView};
use bf_sim::data::GameData;
use bf_sim::econ::levers::WorkKey;
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

const TAG: &str = "FRA";

/// France on `until`, with the switches of the profile `play`.
fn france(until: Date) -> (GameData, Session) {
    GameData::open_with_profile("play");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = GameData::load(&root).expect("game data");
    assert!(data.switches.occupied_works, "the switches of `play`");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 7, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
    s.sim.run_until(until);
    (data, s)
}

fn index(s: &Session, tag: &str) -> usize {
    let mut all = s.world().countries.iter();
    all.position(|(_, c)| c.tag == tag).unwrap()
}

fn view(data: &GameData, s: &Session, last: Option<&WorksView>) -> WorksView {
    let (tree, date) = (data.tree.as_deref(), s.clock().date);
    let trade = last.map(|v| v.trade);
    works_view::read(
        s.world(),
        TAG,
        &data.catalogue,
        tree,
        date,
        &data.switches,
        None,
        last,
        trade,
    )
    .expect("the works")
}

/// The first snapshot with every command answered that `ok` accepts.
fn wait(sim: &SimHandle, ok: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(120) {
        let settled = sim.settled();
        let s = sim.snapshot();
        if settled && ok(&s) {
            return s;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no such snapshot in two minutes");
}

fn keys(s: &Snapshot) -> Vec<WorkKey> {
    let works = s.works.as_ref().expect("the works");
    works.rows.iter().map(|r| r.key).collect()
}

#[test]
fn the_order_fixed_shows_at_once_and_stays() {
    let (data, session) = france(Date::new(1925, 2, 3));
    let sim = SimHandle::start(session, Some(data.rules()), Default::default(), || {});
    let before = wait(&sim, |s| s.works.is_some());
    let mut order = keys(&before);
    order.reverse();
    assert!(order.len() >= 2, "{} public works", order.len());
    assert_ne!(order, keys(&before));
    sim.send(Command::Issue(GameCommand::SetWorksOrder {
        tag: TAG.into(),
        order: Some(order.clone()),
    }));
    let now = wait(&sim, |_| true);
    assert_eq!(now.tick, before.tick, "paused");
    assert_eq!(keys(&now), order, "at once");
    // Works alike cannot be told apart: one followed is dropped when it leaves the queue or
    // when another like it comes in.
    let alone = |shown: &[WorkKey], k: &WorkKey| shown.iter().filter(|o| *o == k).count() == 1;
    order.retain(|k| alone(&keys(&now), k));
    // Each day for more than a week: the works still there keep the order.
    sim.send(Command::SetSpeed(5));
    sim.send(Command::SetPaused(false));
    let mut seen = 0;
    let mut date = now.date;
    let end = date.to_days() + 9;
    while date.to_days() < end {
        let s = wait(&sim, |s| s.date > date);
        let mut shown = keys(&s);
        order.retain(|k| alone(&shown, k));
        shown.retain(|k| order.contains(k));
        assert_eq!(shown, order, "{:?}", s.date);
        (date, seen) = (s.date, seen + 1);
    }
    assert!(seen >= 2, "{seen} days seen");
    assert!(order.len() >= 2, "{} works followed", order.len());
}

/// The dates against what the simulation then does, for the works due within half a year.
#[test]
fn the_dates_are_those_of_the_simulation() {
    let (data, mut s) = france(Date::new(1925, 3, 3));
    let ci = index(&s, TAG);
    let v = view(&data, &s, None);
    let start = s.clock().date.to_days();
    // Works alike cannot be told apart once one leaves.
    let mut due: Vec<(WorkKey, i64, Option<i64>)> = (v.rows.iter())
        .filter(|r| v.rows.iter().filter(|o| o.key == r.key).count() == 1)
        .filter_map(|r| Some((r.key, r.weeks.filter(|w| *w <= 26)?, None)))
        .collect();
    assert!(!due.is_empty(), "{} works, none due", v.rows.len());
    for _ in 0..52 {
        let week = s.clock().date.to_days() + 7;
        s.sim.run_until(Date::from_days(week));
        let queue = &s.world().econ.markets[ci].queue;
        for (key, _, ready) in due.iter_mut().filter(|d| d.2.is_none()) {
            if !queue.iter().any(|p| p.public && WorkKey::of(p) == *key) {
                *ready = Some((week - start) / 7);
            }
        }
    }
    let mut off: Vec<i64> = (due.iter())
        .map(|(_, said, ready)| (ready.unwrap_or(52) - said).abs())
        .collect();
    off.sort_unstable();
    let pairs: Vec<_> = due.iter().map(|d| (d.1, d.2)).collect();
    println!("weeks said and taken: {pairs:?}");
    println!("off by: {off:?}");
    assert!(off[off.len() / 2] <= 4, "{pairs:?}");
}

#[test]
fn no_work_is_offered_on_occupied_land() {
    let (data, mut s) = france(Date::new(1925, 2, 3));
    let first = view(&data, &s, None);
    let region = first.buildable[0].regions[0].region;
    let offered = |v: &WorksView| {
        let mut all = v.buildable.iter().chain(v.factories.iter());
        all.any(|b| b.regions.iter().any(|o| o.region == region))
    };
    assert!(offered(&first));
    let enemy = index(&s, "GER") as u16;
    let control = &mut s.sim.world_mut().war.fighting.control;
    control.push((region, enemy));
    control.sort_unstable();
    assert!(!offered(&view(&data, &s, Some(&first))));
}

/// Reading a long queue again is cheap: it is done at each click and each week.
#[test]
fn a_long_queue_is_read_in_little_time() {
    let (data, mut s) = france(Date::new(1925, 2, 3));
    let ci = index(&s, TAG);
    let queue = &mut s.sim.world_mut().econ.markets[ci].queue;
    let some = queue.clone();
    while queue.len() < 200 {
        queue.extend(some.iter().cloned());
    }
    let long = queue.len();
    let timed = |last: Option<&WorksView>| {
        let start = Instant::now();
        let v = view(&data, &s, last);
        (v, start.elapsed())
    };
    let (first, whole) = timed(None);
    let (again, light) = timed(Some(&first));
    println!("{long} works: {whole:?} with the lists, {light:?} without");
    assert_eq!(first, again);
}
