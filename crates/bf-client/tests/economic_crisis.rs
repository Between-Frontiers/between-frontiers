//! The entry of the economic crisis in the journal, read from a state written by hand: what is
//! lit, the answers with their folders and their groups, and what is left for it to close.
#[path = "common/rules_env.rs"]
mod rules_env;

use bf_client::journal::{Entry, Kind, Rules, Screen, Tone, Value};
use bf_sim::slump::{CALM_MONTHS, Crisis, Slump};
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

    let since = Date::new(1931, 6, 1);
    w.slump.countries[usa] = Slump {
        profit: Fixed::from_int(70),
        fall: 300,
        weak: 4,
        jobless: Fixed::from_ratio(15, 100),
        trend: Some(Fixed::from_ratio(8, 100)),
        lit: [false, true, true, false],
        open: Some(Crisis {
            since,
            opened_by: [false, true, true, false],
            profit: Fixed::from_int(100),
            jobless: Fixed::from_ratio(8, 100),
            calm: 0,
        }),
    };
    let e = read(&w, &r).expect("the entry");
    assert_eq!((e.id.as_str(), e.tone), ("slump", Tone::Warning));
    assert_eq!(e.kind, Kind::Slump { since });
    let holds = |id: &str| {
        (e.enter.iter().chain(&e.exit))
            .find(|c| c.label.id == id)
            .and_then(|c| c.holds)
    };
    assert_eq!(holds("slump-sign-run"), Some(false));
    assert_eq!(holds("slump-sign-profit"), Some(true));
    assert_eq!(holds("slump-sign-jobless"), Some(true));
    // 70 against 80 (a fifth under 100), 15 % against 13 %.
    for id in ["slump-exit-calm", "slump-exit-profit", "slump-exit-jobless"] {
        assert_eq!(holds(id), Some(false), "{id}");
    }

    let answer = |e: &Entry, k: &str| e.answers.iter().find(|a| a.key == k).cloned();
    let deposits = answer(&e, "deposits").expect("the banking law");
    assert_eq!((deposits.screen, deposits.taken), (Screen::Laws, None));
    for (k, screen) in [
        ("rate", Screen::Money),
        ("works", Screen::Works),
        ("deficit", Screen::Budget),
        ("tariff", Screen::Trade),
    ] {
        assert_eq!(answer(&e, k).expect(k).screen, screen, "{k}");
    }

    // The run turns it red; the answers taken say so; the levels of before close it.
    let p = r.politics.as_deref().unwrap();
    let law = p.law("deposit_insurance").unwrap();
    w.politics.laws[usa][usize::from(p.laws[law].group)] = Some(law as u16);
    w.econ.markets[usa].levers.deficit_cap = Some(40);
    let now = &mut w.slump.countries[usa];
    now.lit = [true, false, false, false];
    now.profit = Fixed::from_int(80);
    now.jobless = Fixed::from_ratio(13, 100);
    now.open.as_mut().unwrap().calm = CALM_MONTHS;
    let e = read(&w, &r).expect("the entry");
    assert_eq!(e.tone, Tone::Danger);
    assert!(e.exit.iter().all(|c| c.holds == Some(true)));
    assert_eq!(
        answer(&e, "deposits").unwrap().taken.unwrap().id,
        "slump-taken-law"
    );
    let cap = answer(&e, "deficit").unwrap().taken.unwrap();
    assert!(matches!(
        cap.args[0].1,
        bf_client::journal::Arg::Value(Value::Share(v)) if (v - 0.04).abs() < 1e-9
    ));
}
