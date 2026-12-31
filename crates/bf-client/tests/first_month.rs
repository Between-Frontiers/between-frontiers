//! A campaign opens with its accounts worked out: a copy runs the first month behind the loading
//! screen (`bf_client::forecast`). What it foresees is what the campaign's own first week says,
//! nothing of the month but the accounts reaches the player, the campaign's hash is the same with
//! it and without, and no screen of figures opens empty.

mod common;
#[path = "common/lever_case.rs"]
mod lever_case;
#[path = "common/pick_case.rs"]
mod pick_case;

use std::time::{Duration, Instant};

use bf_client::forecast::Forecast;
use bf_client::government::{Accounts, payments_so_far, payments_view};
use bf_client::screens::government::Tab;
use bf_client::sim::{Command, Extras, SimHandle, Snapshot};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use common::layout::{app, no_overlapping_text, nodes, root};
use egui::accesskit::Role;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use lever_case::{H, Place, game, go, settle, tr};

const START: Date = Date::new(1925, 1, 1);
const TAGS: [&str; 4] = ["BRA", "USA", "URY", "CAN"];

fn data() -> GameData {
    GameData::open_with_profile("play");
    GameData::load(&root()).expect("game data")
}

fn new(data: &GameData, tag: &str) -> Session {
    let mut s = Session::new(data.new_world(), 7, START, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    s
}

fn foresee(data: &GameData, s: &Session) -> Forecast {
    let forecast = Forecast::of(s, &data.rules()).expect("the copy runs");
    forecast.expect("the first week has not closed")
}

fn sim(data: &GameData, s: Session, forecast: Option<Forecast>) -> SimHandle {
    let extras = Extras {
        forecast,
        ..Extras::default()
    };
    SimHandle::start(s, Some(data.rules()), extras, || {})
}

/// The first snapshot with every command answered that `ok` accepts.
fn wait(sim: &SimHandle, mut ok: impl FnMut(&Snapshot) -> bool) -> Snapshot {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(600) {
        let settled = sim.settled();
        let s = sim.snapshot();
        if settled && ok(&s) {
            return s;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("no such snapshot in ten minutes");
}

/// What the month costs, for the report.
#[test]
fn the_copy_leaves_the_campaign_where_it_was() {
    let data = data();
    let s = new(&data, "BRA");
    let before = s.state_hash();
    // The rules take longer to read than the month to run, and the game reads them before it.
    let rules = data.rules();
    let at = Instant::now();
    let f = (Forecast::of(&s, &rules).expect("the copy runs")).expect("nothing has closed");
    println!("month: {} ms", at.elapsed().as_millis());
    assert_eq!((s.state_hash(), s.clock().date), (before, START));
    let at = Instant::now();
    let over = f.over(s.world()).expect("nothing is closed");
    println!("over the world: {} us", at.elapsed().as_micros());

    // Whatever is not an account of the week, of the people or of the confidence is the
    // campaign's own.
    let mut rest = over.clone();
    let own = s.world();
    rest.econ.clone_from(&own.econ);
    rest.demography.clone_from(&own.demography);
    rest.education.clone_from(&own.education);
    rest.tariffs.revenue.clone_from(&own.tariffs.revenue);
    rest.payments.clone_from(&own.payments);
    rest.sales.received.clone_from(&own.sales.received);
    rest.gold.clone_from(&own.gold);
    rest.reserves.clone_from(&own.reserves);
    rest.capital.clone_from(&own.capital);
    rest.power_lines.clone_from(&own.power_lines);
    rest.confidence.clone_from(&own.confidence);
    rest.confidence_series.clone_from(&own.confidence_series);
    rest.mood.clone_from(&own.mood);
    assert!(rest == *own, "the copy tells more than accounts");
    assert!(over.demography.waves == own.demography.waves);
    // The regimes are those the campaign opens with, and none of the week's news of them.
    let start = &rules.gold.as_ref().expect("the gold standard").start;
    let regimes = over.gold.countries.iter().map(|s| (s.regime, s.parity));
    assert!(regimes.eq(start.iter().copied()) && over.gold.events.is_empty());
    let settle = rules.settle.as_ref().expect("the settlement");
    for (mi, r) in over.reserves.markets.iter().enumerate() {
        let at = |v: &[laplace_schelling::Fixed]| v.get(mi).copied().unwrap_or_default();
        assert_eq!(r.gold, at(&settle.start), "the gold of market {mi}");
        assert_eq!(Some(&r.fx), settle.start_fx.get(mi).or(Some(&Vec::new())));
    }
    assert!(!over.reserves.is_empty() && !over.capital.is_empty() && over.power_lines.opened);
    let going =
        |w: &bf_sim::game::GameWorld| (w.power_lines.works.clone(), w.power_lines.requests.clone());
    assert_eq!(going(&over), going(own));
    for (o, w) in over.econ.markets.iter().zip(&own.econ.markets) {
        assert_eq!((o.treasury, &o.queue), (w.treasury, &w.queue));
    }
    for (o, w) in over.econ.regions.iter().zip(&own.econ.regions) {
        assert_eq!(o.population(), w.population());
        let levels = |r: &bf_sim::econ::state::Region| -> Vec<(u16, i64, u8)> {
            let plants = r.plants.iter();
            plants.map(|p| (p.kind, p.levels, p.method)).collect()
        };
        assert_eq!(levels(o), levels(w));
    }
}

/// Without orders the first week closes as it was foreseen, and each view takes the campaign's own
/// figures without going empty in between.
#[test]
fn the_week_closes_as_foreseen() {
    let data = data();
    // The copy runs by the switches of the player's game, this one among them.
    let floor = data.rules().catalogue.works_in_fear;
    assert!(
        floor > laplace_schelling::Fixed::ZERO,
        "not the player's rules"
    );
    let s = new(&data, "BRA");
    let f = foresee(&data, &s);
    let sim = sim(&data, s, Some(f));
    let first = wait(&sim, |_| true);
    let on = first.foreseen.expect("a forecast");
    assert!(on.laws && on.accounts && on.people && on.readings);
    let board = first.government.as_ref().expect("the budget");
    let confidence = board.confidence.as_ref().expect("the confidence");
    assert!(confidence.reading.is_some() && board.mood.is_some());
    let accounts = |s: &Snapshot| s.government.as_ref().expect("the budget").accounts;
    assert_eq!(accounts(&first), Accounts::Foreseen);
    let ahead: Vec<Date> = first.weeks.ahead().iter().map(|w| w.day).collect();
    assert_eq!(ahead, [5, 12, 19, 26].map(|d| Date::new(1925, 1, d)));
    assert!(first.weeks.shown().is_empty() && first.weeks.foreseen());
    assert!(first.trade.is_some() && first.journal.is_some());

    sim.send(Command::PauseUrgent(false));
    sim.send(Command::SetSpeed(1));
    sim.send(Command::SetPaused(false));
    let now = wait(&sim, |s| {
        assert!(s.trade.is_some() && s.journal.is_some() && s.goods.is_some());
        assert!(s.weeks.last().is_some(), "the week went empty");
        !s.foreseen.is_some_and(|f| f.accounts)
    });
    assert_eq!(now.date, Date::new(1925, 1, 6));
    assert_eq!(accounts(&now), Accounts::Settled);
    assert_eq!(now.weeks.shown(), &first.weeks.ahead()[..1]);
    assert_eq!(now.weeks.ahead(), &first.weeks.ahead()[1..]);
    let budget = |s: &Snapshot| s.government.as_ref().unwrap().budget.clone();
    let (a, b) = (budget(&first), budget(&now));
    assert_eq!(
        [
            a.revenue, a.payroll, a.goods, a.services, a.works, a.interest
        ],
        [
            b.revenue, b.payroll, b.goods, b.services, b.works, b.interest
        ]
    );
    assert!(first.goods == now.goods, "the goods of the first week");
    sim.send(Command::SetSpeed(5));
    let later = wait(&sim, |s| s.date >= Date::new(1925, 2, 1));
    // Only the schooling is not the campaign's own yet: it is born on 15 February.
    let on = later.foreseen.expect("the schooling of the start");
    assert!(on.schools && !on.laws && !on.accounts && !on.people && !on.readings);
    assert!(later.weeks.ahead().is_empty());
    // The snapshot may come after the first Monday of February.
    let closed = later.weeks.shown().iter();
    let january: Vec<_> = closed.filter(|w| w.day < Date::new(1925, 2, 1)).collect();
    assert_eq!(january, first.weeks.ahead().iter().collect::<Vec<_>>());
}

/// The rates and the customs revenue as each screen tells them: the budget's taxes and duties, the
/// tariff screen's mean and revenue, the country panel's own tariff.
fn told(s: &Snapshot, ci: usize) -> ([i64; 4], [f64; 2], [f64; 2]) {
    let g = s.government.as_ref().expect("the budget");
    let t = s.tariffs.as_ref().expect("the tariffs");
    let trade = s.trade.as_ref().expect("the trade");
    let [a, b, c] = g.budget.tax_rates.map(|r| r.raw());
    let taxes = [a, b, c, g.budget.indirect_rate.raw()];
    let rule = t.rule.to_f64_lossy();
    (
        taxes,
        [rule, trade.countries[ci].tariff],
        [g.customs, t.revenue],
    )
}

/// The laws reach the economy when the first day runs. Before it every screen tells the rates that
/// day charges, and the budget and the trade folder never tell two rates or two revenues: on the
/// first day, after it, and after each week that closes.
#[test]
fn no_two_screens_tell_two_rates() {
    let data = data();
    for tag in TAGS {
        let s = new(&data, tag);
        let own = s.world();
        assert!(!bf_client::forecast::laws_read(own), "the laws were read");
        let mut run = new(&data, tag);
        run.sim.run_until(Date::new(1925, 1, 2));
        let ci = (own.countries.iter())
            .position(|(_, c)| c.tag == tag)
            .unwrap();
        let ran = &run.world().econ.markets[ci];
        let f = foresee(&data, &s);
        let over = f.over(own).expect("nothing is closed");
        let shown = &over.econ.markets[ci];
        assert_eq!(shown.laws.effects, ran.laws.effects, "{tag}");
        let taxes = |m: &bf_sim::econ::state::Market| (m.budget.tax_rates, m.budget.indirect_rate);
        assert_eq!(
            taxes(shown),
            taxes(ran),
            "{tag}: the rates of the first day"
        );

        let sim = sim(&data, s, Some(f));
        let first = wait(&sim, |_| true);
        sim.send(Command::PauseUrgent(false));
        sim.send(Command::SetSpeed(1));
        sim.send(Command::SetPaused(false));
        let mut seen = std::collections::BTreeSet::new();
        wait(&sim, |s| {
            let (taxes, [rule, own], [budget, customs]) = told(s, ci);
            assert_eq!(rule, own, "{tag} {:?}: two tariffs", s.date);
            assert_eq!(budget, customs, "{tag} {:?}: two revenues", s.date);
            if s.date < Date::new(1925, 1, 12) {
                let was = told(&first, ci);
                assert_eq!(
                    (taxes, rule, budget),
                    (was.0, was.1[0], was.2[0]),
                    "{tag} {:?}",
                    s.date
                );
            }
            seen.insert(s.date);
            s.date >= Date::new(1925, 1, 20)
        });
        assert!(seen.len() > 5, "{tag}: the days went by unseen");
        assert!(told(&first, ci).2[0] > 0.0, "{tag}: no customs revenue");
    }
}

/// The campaign that opened with the forecast is, a year on, the one that opened without it.
#[test]
fn a_year_on_the_hash_is_the_same() {
    let data = data();
    let end = Date::new(1926, 1, 1);
    let mut plain = new(&data, "BRA");
    plain.sim.run_until(end);
    let s = new(&data, "BRA");
    let f = foresee(&data, &s);
    let sim = sim(&data, s, Some(f));
    sim.send(Command::PauseUrgent(false));
    sim.send(Command::SetSpeed(5));
    sim.send(Command::SetPaused(false));
    wait(&sim, |s| s.date >= Date::new(1925, 12, 1));
    sim.send(Command::SetSpeed(2));
    let last = wait(&sim, |s| s.date >= end);
    assert_eq!(last.date, end, "the first of January went by");
    let plain = plain.state_hash().to_string();
    assert!(plain.starts_with(&last.hash), "{plain} and {}", last.hash);
}

/// The external accounts of the year so far are the lines the closed year shows: with its last
/// week they add up to it, they start again in January, and a save opened in the year keeps them.
#[test]
fn the_year_so_far_adds_up_to_the_closed_year() {
    let data = data();
    let mut s = new(&data, "BRA");
    let ci = (s.world().countries.iter())
        .position(|(_, c)| c.tag == "BRA")
        .unwrap();
    let lines = |s: &Session| s.world().payments.markets[ci].clone();
    let so_far = |s: &Session, year| payments_so_far(s.world(), ci, year);
    assert_eq!(so_far(&s, 1925), None);

    // The last Monday of 1925 has not run.
    s.sim.run_until(Date::new(1925, 12, 28));
    let before = lines(&s).year;
    let shown = so_far(&s, 1925).expect("the year so far");
    let bytes = s.save("test", "").unwrap();
    let opened = Session::load(&bytes, 2, Some(data.rules())).unwrap();
    assert_eq!(so_far(&opened, 1925), Some(shown));

    s.sim.run_until(Date::new(1926, 1, 1));
    let mut sum = before;
    sum += lines(&s).week;
    let whole = payments_view(&sum, 1925);
    assert!(
        whole != payments_view(&before, 1925),
        "the last week is blank"
    );
    // The closed year, before the first Monday of the next and after it.
    for day in [Date::new(1926, 1, 1), Date::new(1926, 1, 5)] {
        s.sim.run_until(day);
        let mut closed = bf_sim::econ::payments::view(s.world(), ci, 1926);
        assert!(closed.gdp > laplace_schelling::Fixed::ZERO);
        closed.gdp = whole.gdp;
        assert_eq!(closed, whole, "{day:?}");
    }
    let first = payments_view(&lines(&s).week, 1926);
    assert_eq!(so_far(&s, 1926), Some(first));
}

/// Saved, closed and opened again, the chart has the weeks it had, on the campaign's save and on a
/// point gone back to; without the file beside it the save opens all the same.
#[test]
fn a_save_keeps_the_weeks_of_the_chart() {
    use bf_client::watched::{Watched, beside};
    let data = data();
    let dir = std::env::temp_dir().join(format!("bf-first-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut save = bf_client::saves::create(&dir, "Semanas", 7, START).unwrap();
    let world = save.dir.join(bf_client::saves::WORLD_FILE);
    let point = bf_client::points::save_path(&save, "p1");

    let run = sim(&data, new(&data, "BRA"), None);
    run.send(Command::PauseUrgent(false));
    run.send(Command::SetSpeed(5));
    run.send(Command::SetPaused(false));
    wait(&run, |s| s.weeks.shown().len() >= 8);
    run.send(Command::SetPaused(true));
    let then = wait(&run, |s| s.paused);
    let flight = bf_client::save_writer::InFlight::to(vec![world.clone(), point.clone()]);
    let answer = run.save_to(flight, "Semanas".into());
    answer.recv().unwrap().unwrap();

    let open = |watched: bool| {
        let bytes = std::fs::read(&world).unwrap();
        let s = Session::load(&bytes, 2, Some(data.rules())).unwrap();
        let extras = Extras {
            watched: Watched::read(s.state_hash(), &world).filter(|_| watched),
            ..Extras::default()
        };
        let sim = SimHandle::start(s, Some(data.rules()), extras, || {});
        wait(&sim, |_| true)
    };
    assert_eq!(open(true).weeks.shown(), then.weeks.shown());
    assert_eq!(open(false).weeks.shown().len(), 1);

    std::fs::remove_file(beside(&world)).unwrap();
    let kept = bf_client::points::Point {
        id: "p1".into(),
        kind: bf_client::points::Kind::Manual,
        name: None,
        date: then.date,
        written: 1,
        bytes: 0,
    };
    let bytes = std::fs::read(&point).unwrap();
    bf_client::points::put_back(&mut save, &bytes, &kept).unwrap();
    assert_eq!(open(true).weeks.shown(), then.weeks.shown());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The words a screen says for a figure it has not.
const WAITS: [&str; 11] = [
    "economy-waiting",
    "journal-not-ready",
    "population-no-data",
    "population-waiting",
    "population-by-class-wait",
    "population-communities-wait",
    "primary-none",
    "trade-none",
    "tariff-partners-none",
    "gov-waiting",
    "gov-first-week",
];

/// What the screen in front leaves empty.
fn empty(h: &H, place: &str) -> Vec<String> {
    let i18n = &h.state().shared.i18n;
    let waits: Vec<String> = (WAITS.iter())
        .map(|k| i18n.tr(k))
        .filter(|t| t.len() > 6)
        .map(|t| t.split('{').next().unwrap_or_default().trim().to_owned())
        .collect();
    let all = nodes(h);
    let mut out = Vec::new();
    for (k, n) in all.iter().enumerate() {
        let waits = waits.iter().any(|w| n.label.contains(w.as_str()));
        if n.label.trim() == "—" || waits {
            let before = (all[..k].iter().rev())
                .map(|n| n.label.as_str())
                .filter(|l| !l.is_empty())
                .take(2);
            let near: Vec<&str> = before.collect();
            out.push(format!("{place}: {:?} after {near:?}", n.label));
        }
    }
    out
}

/// Every tab of figures on the first day, the clock stopped.
#[test]
fn no_screen_opens_empty() {
    let data = data();
    let mut found = Vec::new();
    for tag in TAGS {
        let user = std::env::temp_dir().join(format!("bf-first-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
        pick_case::open(&mut h, &user, &new(&data, tag), tag);
        assert_eq!(game(&h).snapshot().date, START);
        found.extend(empty(&h, &format!("{tag} bar")));
        for tab in Tab::ALL {
            go(&mut h, Place::Folder(tab));
            let place = format!("{tag} {tab:?}");
            found.extend(empty(&h, &place));
            found.extend(no_overlapping_text(&h, &place));
        }
        h.key_press(egui::Key::Escape);
        settle(&mut h);
        for (key, tabs) in [
            (egui::Key::N, vec!["Prédios", "Estados", "Bens"]),
            (egui::Key::Y, vec![]),
            (egui::Key::J, vec![]),
            (egui::Key::R, vec![]),
        ] {
            h.key_press(key);
            settle(&mut h);
            found.extend(empty(&h, &format!("{tag} {key:?}")));
            for tab in tabs {
                pick_case::press(&mut h, tab);
                settle(&mut h);
                found.extend(empty(&h, &format!("{tag} {key:?} {tab}")));
            }
            h.key_press(key);
            settle(&mut h);
        }
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The exchange and the capital are shown on the first day, but the simulation has nowhere to write
/// an order about them before the first week closes: one given before waits for its day in the
/// session, the screen says which and takes it back.
#[test]
fn an_order_of_the_first_days_waits_and_can_be_undone() {
    let data = data();
    for days in [0, 5] {
        let (mut h, _) = after(&data, "USA", days);
        let gold = |h: &H| {
            let g = game(h).snapshot().government.clone().expect("the budget");
            g.gold.clone().expect("the exchange")
        };
        assert!(gold(&h).gold > 0.0 && gold(&h).capital.is_some());
        go(&mut h, Place::Folder(Tab::Money));
        let from = "Ordem dada agora vale a partir de 6 de janeiro de 1925";
        assert_eq!(said(&h, from), days == 0, "day {days}");
        for name in ["gold-posture", "gold-controls"] {
            let lever = lever_case::button(&h, name, true);
            assert!(said(&h, &lever), "day {days}: {lever}");
            if days > 0 {
                continue;
            }
            let given = "Ordem dada, vale a partir de 6 de janeiro de 1925";
            lever_case::press(&mut h, &lever);
            let kept = &game(&h).snapshot().waiting.given;
            assert!(said(&h, given), "{lever}: the order is not told: {kept:?}");
            assert!(!said(&h, &lever), "{lever}: it can be given twice");
            assert_eq!(game(&h).snapshot().waiting.given.len(), 1);
            let row = |n: &common::layout::Node| n.label.contains(given);
            assert!(nodes(&h).iter().any(row));
            lever_case::press(&mut h, "Desfazer");
            assert!(!said(&h, given), "{lever}: it was not taken back");
            assert!(said(&h, &lever), "{lever}: the lever did not come back");
            assert!(game(&h).snapshot().waiting.given.is_empty());
        }
    }
}

/// An order given on the first day is in force on its day, once, and leaves the list.
#[test]
fn an_order_given_early_comes_into_force() {
    let data = data();
    let s = new(&data, "USA");
    let f = foresee(&data, &s);
    let sim = sim(&data, s, Some(f));
    wait(&sim, |_| true);
    sim.send(Command::Issue(GameCommand::SetCapitalControls {
        tag: "USA".into(),
        on: true,
    }));
    let on = |s: &Snapshot| {
        let g = s.government.as_ref().and_then(|g| g.gold.as_ref());
        g.and_then(|g| g.capital.as_ref())
            .is_some_and(|c| c.controls)
    };
    let given = wait(&sim, |s| !s.waiting.given.is_empty());
    assert_eq!(given.waiting.given[0].from, Date::new(1925, 1, 6));
    assert!(!on(&given), "in force before its day");
    sim.send(Command::PauseUrgent(false));
    sim.send(Command::SetSpeed(1));
    sim.send(Command::SetPaused(false));
    let then = wait(&sim, |s| {
        let early = s.date < Date::new(1925, 1, 6);
        assert!(
            !early || !s.waiting.given.is_empty(),
            "lost on {:?}",
            s.date
        );
        s.waiting.given.is_empty()
    });
    assert!(then.date >= Date::new(1925, 1, 6));
    wait(&sim, on);
}

fn after(data: &GameData, tag: &str, days: u32) -> (H, Session) {
    let mut s = new(data, tag);
    for _ in 0..days {
        s.sim.step();
    }
    // Its own folder: the tests run side by side, and a campaign whose world another one took away
    // opens anew on the first day.
    static OPENED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let nth = OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let user = std::env::temp_dir().join(format!("bf-wait-{}-{nth}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    pick_case::open(&mut h, &user, &s, tag);
    assert_eq!(game(&h).snapshot().date, s.clock().date);
    let _ = std::fs::remove_dir_all(&user);
    (h, s)
}

fn said(h: &H, text: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(text))
}

/// The schools are born at the second count of the people, on 15 February. The schooling of the
/// start is read from the data until then: the Agendas offer the campaign from the first day, and
/// an order given before waits for the schools.
#[test]
fn the_literacy_campaign_is_offered_from_the_first_day() {
    const TITLE: &str = "Campanha de alfabetização de adultos";
    let data = data();
    // 1 January, 16 January (after the first count), 15 and 16 February.
    for days in [0, 15, 45, 46] {
        let (mut h, s) = after(&data, "BRA", days);
        h.key_press(egui::Key::J);
        settle(&mut h);
        assert!(said(&h, TITLE), "day {days}: no campaign in the Agendas");
        lever_case::press(&mut h, TITLE);
        let from = "Ordem dada agora vale a partir de 16 de fevereiro de 1925";
        assert_eq!(said(&h, from), days < 46, "day {days}");
        lever_case::press(&mut h, "Começar campanha…");
        lever_case::press(&mut h, "Começar");
        let given = "Ordem dada, vale a partir de 16 de fevereiro de 1925";
        assert_eq!(said(&h, given), days < 46, "day {days}");
        // The screen and the simulation agree on the day.
        let order = GameCommand::LiteracyCampaign {
            tag: "BRA".into(),
            on: true,
        };
        let day = (days < 46).then_some(Date::new(1925, 2, 16));
        assert_eq!(s.counts_from(&order), day, "day {days}");
    }
}

/// The population tells its schooling from the first day, and says from when it is counted.
#[test]
fn the_schooling_is_told_from_the_first_day() {
    let data = data();
    for days in [0, 20, 46] {
        let (mut h, _) = after(&data, "BRA", days);
        h.key_press(egui::Key::Y);
        settle(&mut h);
        let mut titles = nodes(&h).into_iter().map(|n| n.label);
        let title = titles.find(|l| l.starts_with("Educação: "));
        let title = title.unwrap_or_else(|| panic!("day {days}: no schooling"));
        let reached = tr(&h, "population-schooling-short");
        if !said(&h, &reached) {
            lever_case::press(&mut h, &title);
        }
        assert!(said(&h, &reached), "day {days}: the board stayed closed");
        let start = "Escolaridade de partida";
        assert_eq!(said(&h, start), days < 46, "day {days}");
    }
}

/// A method fixed by the government waits for the laws, read on the first day: its page says the
/// day the order counts from while it would have to wait.
#[test]
fn a_fixed_method_waits_for_its_day() {
    let data = data();
    // Switzerland's market is regulated: its government may fix a method.
    for days in [0, 1] {
        let (mut h, s) = after(&data, "CHE", days);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::E);
        settle(&mut h);
        let search = |h: &H| h.query_all(by().role(Role::TextInput)).next().is_some();
        assert!(search(&h), "no search in the buildings");
        let field = || by().role(Role::TextInput);
        h.query_all(field()).next().unwrap().focus();
        h.run_steps(2);
        h.query_all(field()).next().unwrap().type_text("comércio");
        settle(&mut h);
        let see = h.query_all(by().label("ver")).next();
        see.expect("the word that opens the page").click();
        settle(&mut h);
        assert_eq!(
            said(&h, "a partir de 2 de janeiro"),
            days == 0,
            "day {days}"
        );
        let shops = (data.catalogue.buildings.iter()).position(|b| b.key == "trade_center");
        let kind = shops.expect("trade_center") as u16;
        let order = GameCommand::SetMethod {
            tag: "CHE".into(),
            kind,
            method: Some(0),
        };
        let day = (days == 0).then_some(Date::new(1925, 1, 2));
        assert_eq!(s.counts_from(&order), day, "day {days}");
    }
}

/// The names of the boards of each tab of figures, their numbers left out.
fn boards(h: &mut H) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    fn read(h: &H) -> std::collections::BTreeSet<String> {
        let named = nodes(h).into_iter().filter(|n| n.board);
        let bare = |t: String| -> String { t.chars().filter(|c| !c.is_ascii_digit()).collect() };
        named.map(|n| bare(n.label)).collect()
    }
    let mut out = std::collections::BTreeMap::new();
    // The Agendas are left out: their boards are the news of the day.
    for tab in Tab::ALL {
        go(h, Place::Folder(tab));
        out.insert(format!("{tab:?}"), read(h));
    }
    h.key_press(egui::Key::Escape);
    settle(h);
    for (key, tabs) in [
        (egui::Key::N, vec!["Prédios", "Estados", "Bens"]),
        (egui::Key::Y, vec![]),
        (egui::Key::R, vec![]),
    ] {
        h.key_press(key);
        settle(h);
        out.insert(format!("{key:?}"), read(h));
        for tab in tabs {
            pick_case::press(h, tab);
            settle(h);
            out.insert(format!("{key:?} {tab}"), read(h));
        }
        h.key_press(key);
        settle(h);
    }
    out
}

/// Boards that only the passing days make: what the trade folder changed since the campaign began,
/// and the budget's readings against an earlier date and of the last closed week.
const RUNNING: [&str; 3] = ["O QUE A PASTA MUDOU", "DESDE ", "SEMANA FECHADA EM "];

/// The lines of the reserves by currency, not their board: the first day shows the holdings of the
/// data, and each week's settlement (`econ::payments::settle`) pays the creditors in the currencies
/// of the debtors, so a country holds in February currencies it did not hold in January. The number
/// of "Em 4 outras moedas" is dropped by [`boards`].
const CURRENCIES: [&str; 2] = ["Em divisas: ", "Em  outras moedas"];

/// A board that hides while it has no figure leaves no blank behind: the first day shows every
/// board the same tabs have once a month of the campaign's own and the second count of the people,
/// which bears the schools, have closed. What waits
/// for a year (the external accounts, the curves by year) keeps its board and says when it comes.
#[test]
fn no_board_is_missing_on_the_first_day() {
    let data = data();
    let mut missing = Vec::new();
    for tag in ["BRA", "USA"] {
        // A month closed, and the second count of the people.
        let [first, month, count] = [0, 32, 46].map(|days| {
            let (mut h, _) = after(&data, tag, days);
            let on = game(&h).snapshot().foreseen;
            assert_eq!(on.is_some(), days < 46, "{tag} day {days}: {on:?}");
            boards(&mut h)
        });
        for (days, then) in [(32, month), (46, count)] {
            assert!(then.values().any(|b| !b.is_empty()), "no board was read");
            for (tab, names) in then {
                let gone = names.difference(&first[&tab]);
                let gone = gone.filter(|name| {
                    let passing: &[&str] = match tab.as_str() {
                        "Trade" | "Budget" => &RUNNING,
                        "Money" => &CURRENCIES,
                        _ => &[],
                    };
                    !passing.iter().any(|r| name.starts_with(r))
                });
                missing.extend(gone.map(|name| format!("{tag} {tab} day {days}: {name:?}")));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
