//! The entry of the economic crisis in the journal, read from a state written by hand: what is
//! lit, the answers with their folders and how each stands, and what is left for it to close.
#[path = "common/rules_env.rs"]
mod rules_env;

use bf_client::journal::{Entry, Kind, Rules, Screen, State, Tone, months_between};
use bf_sim::slump::{CALM_MONTHS, OpenSlump, Slump};
use laplace_schelling::{Date, Fixed};

fn read(world: &bf_sim::game::GameWorld, r: &bf_sim::game::Rules) -> Option<Entry> {
    let rules = Rules {
        catalogue: &r.catalogue,
        tree: r.tree.as_deref(),
        politics: r.politics.as_deref(),
        military: None,
        programme: None,
        gold: r.gold.as_deref(),
        peace: None,
        wage_floor: false,
        civil: None,
        conduct: None,
        slow: None,
        switches: &r.switches,
        trade: None,
        crisis_works: r.switches.crisis_works,
        risk_band: None,
    };
    let day = Date::new(1931, 6, 1);
    let j = bf_client::journal::read(world, Some("USA"), day, rules).expect("journal");
    (j.entries.into_iter()).find(|e| matches!(e.kind, Kind::Slump { .. }))
}

#[test]
fn the_entry_reads_the_crisis_and_what_can_be_done() {
    let env = rules_env::rules_env();
    env.set("confidence,banking_law");
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = bf_sim::data::GameData::load(&root).expect("game data");
    let r = data.rules();
    let s = bf_sim::game::Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    let mut w = s.world().clone();
    drop(s);
    let usa = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "USA")
        .unwrap();
    w.confidence.markets = vec![Default::default(); w.econ.markets.len()];
    assert!(read(&w, &r).is_none(), "no state, no entry");

    w.slump.countries = vec![Slump::default(); w.econ.markets.len()];
    assert!(read(&w, &r).is_none(), "nothing open, no entry");

    let level = |x: i64| Fixed::from_int(x);
    let since = Date::new(1931, 3, 1);
    w.slump.countries[usa] = Slump {
        output: (0..15).map(|k| level(100 - k)).collect(),
        drop: 80,
        fall: 300,
        weak: 4,
        jobless: Fixed::from_ratio(15, 100),
        lit: [true, false, true],
        open: Some(OpenSlump {
            since,
            opened_by: [true, false, false],
            jobless: Fixed::from_ratio(8, 100),
            calm: 0,
        }),
        ..Slump::default()
    };
    let e = read(&w, &r).expect("the entry");
    assert_eq!((e.id.as_str(), e.tone), ("slump", Tone::Danger));
    assert_eq!(e.kind, Kind::Slump { since });
    let v = e.slump.as_ref().expect("its page");
    assert_eq!((v.since, v.month, v.calm), (since, 4, 0));
    assert_eq!(
        (v.lit, v.opened_by),
        ([true, false, true], [true, false, false])
    );
    // A fall is negative.
    assert_eq!((v.output, v.profit), (-0.08, -0.3));
    assert_eq!(v.months.len(), 15);
    assert_eq!(
        (v.months[0], v.months[14]),
        (100.0, 86.0),
        "the oldest first"
    );
    assert!((v.jobless - 0.15).abs() < 1e-6 && (v.jobless_then - 0.08).abs() < 1e-6);

    let answer = |e: &Entry, k: &str| {
        let v = e.slump.as_ref().unwrap();
        v.answers.iter().find(|a| a.key == k).cloned().expect(k)
    };
    // By the sign each works against.
    let keys: Vec<_> = v.answers.iter().map(|a| a.key).collect();
    assert_eq!(
        keys[..4],
        ["deposits", "works", "deficit", "rate"],
        "the banking law, then the output"
    );
    assert_eq!(answer(&e, "deposits").against, 1);
    for (k, screen) in [
        ("deposits", Screen::Laws),
        ("rate", Screen::Money),
        ("works", Screen::Works),
        ("deficit", Screen::Budget),
        ("tariff", Screen::Trade),
    ] {
        assert_eq!(answer(&e, k).folder, Some(screen), "{k}");
    }
    for k in ["deposits", "works", "deficit"] {
        let a = answer(&e, k);
        assert_eq!(a.state, State::Open, "{k}");
        assert!(a.today.is_some(), "{k} says today's number");
    }

    // The orders against it are a decision of the journal's own window, and say how they stand.
    assert!(v.orders.is_none(), "the switch is off");
    let mut on = r.clone();
    on.switches.crisis_works = true;
    let mut ordered = w.clone();
    let hold = bf_sim::slump::Orders {
        works: 10,
        hold_taxes: false,
    };
    ordered.crisis_orders.set(usa, hold);
    let with = read(&ordered, &on).expect("the entry");
    let o = with.slump.as_ref().unwrap().orders.clone().expect("orders");
    assert_eq!((o.works, o.hold_taxes), (10, false));
    assert!(o.room[0] == 0.0 && o.room[1] < o.room[3], "{:?}", o.room);
    assert!(o.room[3] <= o.gdp * 0.0201);
    assert_eq!(o.cover, None, "no gold rule, no cover");
    let works = answer(&with, "works");
    assert_eq!(works.folder, None);
    assert_eq!(works.state, State::Fixed { folder: false });
    assert_eq!(answer(&with, "tax").state, State::Open);

    // Nothing lit warns less; the answers given say so; the quiet months are counted.
    let p = r.politics.as_deref().unwrap();
    let law = p.law("deposit_insurance").unwrap();
    w.politics.laws[usa][usize::from(p.laws[law].group)] = Some(law as u16);
    w.econ.markets[usa].levers.deficit_cap = Some(40);
    let now = &mut w.slump.countries[usa];
    now.lit = [false; 3];
    now.open.as_mut().unwrap().calm = CALM_MONTHS / 2;
    let e = read(&w, &r).expect("the entry");
    assert_eq!(e.tone, Tone::Warning);
    assert_eq!(e.progress.as_ref().map(|p| p.0), Some(0.5));
    assert_eq!(answer(&e, "deposits").state, State::InForce(None));
    assert!(matches!(answer(&e, "deficit").state, State::Fixed { .. }));
}

#[test]
fn the_months_are_counted_across_the_year() {
    assert_eq!(months_between((1926, 11), (1927, 2)), 3);
    assert_eq!(months_between((1926, 2), (1926, 2)), 0);
}
