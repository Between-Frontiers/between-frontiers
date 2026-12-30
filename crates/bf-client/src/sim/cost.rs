//! What each reading of the simulation costs. The ones read when a week closes must stay short:
//! at the fastest speed the weeks close eight times a second, between two frames.

use std::hint::black_box;
use std::time::Instant;

use laplace_schelling::calendar::Date;

use super::*;

/// Longest a reading of every week may take, in milliseconds.
const LONGEST: f64 = 4.0;

/// The shortest of several readings, in milliseconds: the machine runs other work.
fn cost<T>(read: impl Fn() -> T) -> f64 {
    let once = |_| {
        let start = Instant::now();
        black_box(read());
        start.elapsed().as_secs_f64() * 1000.0
    };
    (0..9).map(once).fold(f64::INFINITY, f64::min)
}

fn campaign() -> (Session, Rules) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = bf_sim::data::GameData::load(&root).expect("game data");
    let (day, rules) = (Date::new(1925, 1, 1), Some(data.rules()));
    let mut session = Session::new(data.new_world(), 1, day, 0, rules);
    session.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    (session, Some(data.rules()))
}

/// What a decision moves shows when the market's week closes, not at the turn of the month; and
/// between two weeks nothing is read again.
#[test]
fn the_screens_are_read_when_the_week_closes() {
    let (mut session, rules) = campaign();
    let extras = Extras::default();
    let mut last = Monthly::default();
    let (mut weeks, mut turns) = (0, 0);
    while session.clock().date < Date::new(1925, 2, 12) {
        session.sim.step();
        let day = session.clock().date;
        let seen = Seen::of(&session, None);
        let now = Monthly::read(&seen, &rules, &extras, Arc::default(), &last);
        // The morning after the Monday the market ran.
        let closed = day.weekday() == laplace_schelling::calendar::Weekday::Tuesday;
        fn again<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
            !matches!((a, b), (Some(a), Some(b)) if Arc::ptr_eq(a, b))
        }
        let read = [
            again(&now.figures, &last.figures),
            again(&now.goods, &last.goods),
            again(&now.works, &last.works),
            again(&now.buildings, &last.buildings),
            again(&now.states, &last.states),
            again(&now.methods, &last.methods),
        ];
        if closed {
            assert_eq!(read, [true; 6], "{day:?}");
            weeks += 1;
        } else if last.week != 0 && day.day != 1 {
            // A change in the queue also reads the works and the buildings.
            let [figures, goods, _, _, states, methods] = read;
            assert_eq!([figures, goods, states, methods], [false; 4], "{day:?}");
        }
        if let (Some(a), Some(b)) = (&now.figures, &last.figures) {
            // The map draws its zones and its cities again only with the month.
            let same = Arc::ptr_eq(&a.traded, &b.traded);
            assert_eq!(same, day.day != 1, "{day:?}");
            turns += usize::from(!same);
        }
        last = now;
    }
    assert_eq!((weeks, turns), (6, 1));
}

/// `BF_COST_YEARS` (`1925,1950`) says the years, in order; each one is read in mid March. With
/// `BF_PROFILE=play` it runs the rules the player's game runs.
#[test]
#[ignore = "runs years of the game; run with --ignored --nocapture"]
fn each_reading_costs() {
    let (mut session, rules) = campaign();
    let extras = Extras::default();
    let years = std::env::var("BF_COST_YEARS").unwrap_or_else(|_| "1925".into());
    let mut slow = Vec::new();
    for year in years.split(',').map(|y| y.parse::<i32>().expect("a year")) {
        while session.clock().date < Date::new(year, 3, 18) {
            session.sim.step();
        }
        let seen = Seen::of(&session, None);
        let weeks = Arc::default();
        let last = Monthly::read(&seen, &rules, &extras, weeks, &Monthly::default());
        let mut told = |name: &str, weekly: bool, ms: f64| {
            println!("CUSTO {year} {name} {ms:.2} ms");
            if weekly && ms > LONGEST {
                slow.push(format!("{name} in {year}: {ms:.2} ms"));
            }
        };
        let s = &seen;
        let r = &rules;
        let figures = || figures_of(s, r, &last.figures, true);
        told("figures", true, cost(figures));
        told(
            "figures-month",
            false,
            cost(|| figures_of(s, r, &None, true)),
        );
        let trade = last.works_trade;
        told(
            "works",
            true,
            cost(|| works_of(s, r, &last.works, trade, true)),
        );
        told(
            "works-month",
            false,
            cost(|| works_of(s, r, &None, None, true)),
        );
        told("goods", true, cost(|| goods_of(s, r, &last.goods, true)));
        told(
            "buildings",
            true,
            cost(|| buildings_of(s, r, &last.buildings, true)),
        );
        told("states", true, cost(|| states_of(s, r, &last.states, true)));
        told(
            "methods",
            true,
            cost(|| methods_of(s, r, &last.methods, true)),
        );
        told("population", false, cost(|| population_of(s, r, &None)));
        told("power", false, cost(|| power_of(s, r, &None)));
        told("influence", false, cost(|| influence_of(s, r, &None)));
        told("ledger", false, cost(|| ledger_of(s, &None)));
        told("trade", false, cost(|| trade_of(s, r, &None)));
        told("blocs", false, cost(|| blocs_of(s, r, &extras, &None)));
        told("journal", false, cost(|| journal_of(s, r, &None, trade)));
        told("history", false, cost(|| history_of(s, r, &None)));
        told("agreements", false, cost(|| agreements_of(s, r, &None)));
        told("liberation", false, cost(|| liberation_of(s, r, &None)));
        let same = || Monthly::read(s, r, &extras, Arc::default(), &last);
        told("nothing-new", false, cost(same));
        let week = || {
            let before = Monthly {
                week: 0,
                ..last.clone()
            };
            Monthly::read(s, r, &extras, Arc::default(), &before)
        };
        told("whole-week", false, cost(week));
    }
    assert!(slow.is_empty(), "read by the month instead: {slow:?}");
}
