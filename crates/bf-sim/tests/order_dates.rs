//! The orders of the first weeks that wait for the state they change to be born: each counts on
//! the day the session says, once, whether the campaign was saved in between or not; it can be
//! taken back until then; and the campaign replayed from its record gives the same world.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::demography::education;
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

const START: Date = Date::new(1925, 1, 1);

fn data() -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let names = GameData::profile(&root.join("data"), "play").expect("the play profile");
    GameData::load_with(&root, &names).expect("game data")
}

fn opened(data: &GameData) -> Session {
    let mut s = Session::new(data.new_world(), 7, START, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s
}

fn until(s: &mut Session, day: Date) {
    while s.clock().date < day {
        s.sim.step();
    }
}

fn reopened(data: &GameData, s: &Session) -> Session {
    let bytes = s.save("test", "").expect("save");
    Session::load(&bytes, 2, Some(data.rules())).expect("load")
}

fn index(s: &Session) -> usize {
    let mut all = s.world().countries.iter();
    all.position(|(_, c)| c.tag == "BRA").expect("Brazil")
}

fn controls(on: bool) -> GameCommand {
    GameCommand::SetCapitalControls {
        tag: "BRA".into(),
        on,
    }
}

fn literacy(on: bool) -> GameCommand {
    GameCommand::LiteracyCampaign {
        tag: "BRA".into(),
        on,
    }
}

fn chosen(s: &Session) -> Option<bool> {
    let ci = index(s);
    s.world().capital.chosen.get(ci).copied().flatten()
}

fn campaign(s: &Session) -> bool {
    let ci = index(s);
    let all = &s.world().education.campaigns;
    all.get(ci).is_some_and(|c| *c != 0)
}

/// Given on 3 January, saved and reopened: in force from its day, once, and the same world as
/// without the save and as replayed from the record.
#[test]
fn an_order_given_early_counts_on_its_day_once() {
    let data = data();
    let mut s = opened(&data);
    until(&mut s, Date::new(1925, 1, 3));
    let (week, count) = (Date::new(1925, 1, 6), Date::new(1925, 2, 16));
    assert_eq!(s.counts_from(&controls(true)), Some(week));
    assert_eq!(s.counts_from(&literacy(true)), Some(count));
    s.submit(controls(true));
    s.submit(literacy(true));
    let days: Vec<Date> = s.waiting().iter().map(|d| d.from).collect();
    assert_eq!(days, [week, count]);
    let mut r = reopened(&data, &s);
    let days: Vec<Date> = r.waiting().iter().map(|d| d.from).collect();
    assert_eq!(days, [week, count], "the save lost an order");
    for (name, s) in [("straight", &mut s), ("reopened", &mut r)] {
        until(s, week);
        assert_eq!(chosen(s), None, "{name}: before its day");
        s.sim.step();
        assert_eq!(chosen(s), Some(true), "{name}: on its day");
        assert_eq!(
            s.counts_from(&controls(false)),
            None,
            "{name}: it takes orders"
        );
        until(s, count);
        assert!(!campaign(s), "{name}: before its day");
        s.sim.step();
        assert!(campaign(s), "{name}: on its day");
        assert!(s.waiting().is_empty(), "{name}");
        let given = s.history();
        let given = given.entries().iter();
        let given = given.filter(|e| e.command == controls(true) || e.command == literacy(true));
        assert_eq!(given.count(), 2, "{name}: once each");
    }
    assert_eq!(s.state_hash(), r.state_hash());
    let mut again = Session::new(data.new_world(), 7, START, 2, Some(data.rules()));
    again.sim.replay(&s.history());
    until(&mut again, s.clock().date);
    assert_eq!(again.state_hash(), s.state_hash(), "the record replayed");
}

/// Taken back before its day, also after a save, an order leaves the world as if never given; and
/// of two on the same choice the last counts.
#[test]
fn an_order_is_taken_back_and_the_last_counts() {
    let data = data();
    let end = Date::new(1925, 1, 8);
    let mut never = opened(&data);
    until(&mut never, end);
    for saved in [false, true] {
        let mut s = opened(&data);
        s.submit(controls(true));
        if saved {
            s = reopened(&data, &s);
        }
        let seq = s.waiting()[0].seq;
        assert!(s.undo(seq));
        assert!(!s.undo(seq), "taken back twice");
        assert!(s.waiting().is_empty());
        until(&mut s, end);
        assert_eq!(s.state_hash(), never.state_hash(), "saved: {saved}");
    }
    for orders in [[true, true], [true, false], [false, true]] {
        let mut s = opened(&data);
        for on in orders {
            s.submit(controls(on));
        }
        assert_eq!(s.waiting().len(), 1, "{orders:?}");
        until(&mut s, end);
        assert_eq!(chosen(&s), Some(orders[1]), "{orders:?}");
    }
}

/// Saved with nothing waiting and reopened, the campaign numbers its next order as it would have
/// without the save, even when the last one was taken back and left no trace in the record: the
/// number names the order to take back and feeds its draws, so none is used twice.
#[test]
fn the_numbers_of_the_orders_go_on_after_a_load() {
    let data = data();
    let mut s = opened(&data);
    s.submit(literacy(true));
    let taken_back = s.waiting()[0].seq;
    assert!(s.undo(taken_back));
    until(&mut s, Date::new(1925, 1, 3));
    assert!(s.sim.pending().is_empty(), "nothing waits for the save");
    let mut r = reopened(&data, &s);
    assert_eq!(r.sim.next_seq(), s.sim.next_seq());
    // Reopened and saved again, too.
    r = reopened(&data, &r);
    for (name, s) in [("straight", &mut s), ("reopened", &mut r)] {
        s.submit(controls(false));
        let seq = s.waiting()[0].seq;
        assert!(seq > taken_back, "{name}: a number used twice");
        assert!(s.undo(seq), "{name}");
        assert!(
            s.waiting().is_empty(),
            "{name}: another order was taken back"
        );
        s.submit(controls(true));
        until(s, Date::new(1925, 1, 8));
        assert_eq!(chosen(s), Some(true), "{name}");
        let given = s.history();
        let mut numbers: Vec<u64> = given.entries().iter().map(|e| e.seq).collect();
        numbers.sort_unstable();
        let all = numbers.len();
        numbers.dedup();
        assert_eq!(numbers.len(), all, "{name}: a number used twice");
    }
    assert_eq!(s.history(), r.history());
    assert_eq!(s.state_hash(), r.state_hash());
}

/// The schooling read before the schools are born, from the ages of a copy that ran the first
/// count, against the one born on 15 February: the literacy of ten countries. It writes nothing.
#[test]
fn the_schooling_read_on_the_first_day_is_the_one_born() {
    let data = data();
    let rules = data.rules();
    let rules = rules.education.as_deref().expect("the schooling");
    let s = opened(&data);
    let mut copy = reopened(&data, &s);
    until(&mut copy, Date::new(1925, 1, 16));
    // The day of the first count, as the screen reads it: the year's rule raised the literacy on the
    // first of January, before anyone was counted.
    let first = copy.world().clone();
    let hash = laplace_schelling::hash::hash_of(&first);
    let read = education::at_the_start(&first, rules, 1).expect("the ages are there");
    assert_eq!(laplace_schelling::hash::hash_of(&first), hash);
    assert!(copy.world().education.regions.is_empty());
    until(&mut copy, Date::new(1925, 2, 16));
    let born = &copy.world().education.regions;
    let figures = |w: &bf_sim::game::GameWorld, all: &[education::Schooling], tag: &str| {
        let ci = w.countries.iter().position(|(_, c)| c.tag == tag);
        let ci = ci.expect(tag);
        let (mut read, mut adults, mut gap) = (0i64, 0i64, [0i64; 3]);
        let regions = w.econ.regions.iter().zip(all).zip(&w.demography.ages);
        for ((_, sc), ages) in regions.filter(|((r, _), _)| usize::from(r.market) == ci) {
            for row in &sc.people(ages)[education::ADULT..] {
                adults += row.iter().sum::<i64>();
                read += row[1..].iter().sum::<i64>();
            }
            let n = ages.iter().sum::<i64>();
            for (g, own) in gap.iter_mut().zip(sc.gap) {
                *g += i64::from(own) * n;
            }
        }
        let people: i64 = (w.econ.regions.iter().zip(&w.demography.ages))
            .filter(|(r, _)| usize::from(r.market) == ci)
            .map(|(_, a)| a.iter().sum::<i64>())
            .sum();
        let gap = gap.map(|g| g as f64 / people as f64 / 100.0);
        (read as f64 / adults as f64 * 100.0, gap)
    };
    for tag in [
        "BRA", "USA", "GBR", "FRA", "GER", "SOV", "CHN", "MEX", "JAP", "URY",
    ] {
        let (a, gap_a) = figures(&first, &read, tag);
        let (b, gap_b) = figures(copy.world(), born, tag);
        println!("ESCOLA {tag} lida {a:.3} nascida {b:.3} falta {gap_a:.2?} {gap_b:.2?}");
        assert!((a - b).abs() < 1.0, "{tag}: {a:.2} read, {b:.2} born");
    }
}
