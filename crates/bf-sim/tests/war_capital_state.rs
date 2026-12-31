//! The capital the war reads is the state the scenario records (`CountryDef::capital_state`), not
//! the state whose centre lies nearest it: in seven countries of 1925 that one is a neighbour's.
//! Two rules read it, the fall of a country half overrun with its capital taken
//! (`war::support`, `capital_overrun`) and the base of the supply routes (`war::supply_path`).
//! Each test runs the scenario as it is and with the record taken out, as it was before.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::crisis::War;
use bf_sim::war::supply_path::fills;
use laplace_schelling::Date;

/// The seven countries and the state each capital stands in.
const SEVEN: [(&str, &str); 7] = [
    ("CAN", "CAN-ON"),
    ("YUG", "SRB"),
    ("GRC", "GRC-STEREA"),
    ("TUR", "TUR-BATI-ANADOLU"),
    ("SIA", "THA-CENTRAL-SIAM"),
    ("PER", "IRN-TEHRAN"),
    ("EGY", "EGY-CAIRO"),
];

/// The scenario with the recorded capitals, or with the nearest centre for every country.
fn data(recorded: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load_with(&root, "war,supply_path").unwrap_or_else(|e| panic!("{e}"));
    if !recorded {
        for c in &mut d.countries.countries {
            c.capital_state = None;
        }
    }
    // Only the overrun brings a government down here.
    let c = d.war.as_mut().unwrap().conduct.as_mut().unwrap();
    (c.support.collapse, c.support.peace) = (0, 0);
    d
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn state(d: &GameData, key: &str) -> u16 {
    d.border_rules.state_ids[key]
}

/// Whether Yugoslavia, at war with Hungary, falls in the two weeks after Hungary took `states`.
fn yugoslavia_falls(d: &GameData, states: &BTreeSet<u16>) -> bool {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "SOV".into() });
    s.sim.run_until(Date::new(1925, 1, 12));
    let w = s.sim.world_mut();
    let (hun, yug) = (index(w, "HUN"), index(w, "YUG"));
    w.war.conflicts.wars.push(War {
        id: 900,
        side_a: vec![hun],
        side_b: vec![yug],
        crisis: u32::MAX,
        demand: Proposal {
            side_a: vec!["HUN".into()],
            side_b: vec!["YUG".into()],
            clauses: vec![Clause {
                kind: ClauseKind::Union,
                giver: Side::Junior,
                receiver: Side::Senior,
                until: None,
                note: None,
            }],
            term_years: None,
            notice_years: 0,
        },
        since: (1925, 1, 12),
    });
    let taken: Vec<(u32, u16)> = (w.econ.regions.iter().enumerate())
        .filter(|(_, r)| r.market == yug && states.contains(&r.state))
        .map(|(ri, _)| (ri as u32, hun))
        .collect();
    w.war.fighting.control.extend(taken);
    w.war.fighting.control.sort_unstable();
    (0..14).any(|_| {
        s.sim.step();
        let f = &s.world().war.fighting;
        f.support_of(yug).is_some_and(|x| x.fallen.is_some())
    })
}

/// States of Yugoslavia with at least 60 % and at most 85 % of its people, with `with` and without
/// `without`: past `capital_overrun` (50 %) and short of `overrun` (90 %).
fn most_of_yugoslavia(d: &GameData, with: u16, without: u16) -> BTreeSet<u16> {
    let w = d.new_world();
    let yug = index(&w, "YUG");
    let mut people: BTreeMap<u16, i64> = BTreeMap::new();
    for r in w.econ.regions.iter().filter(|r| r.market == yug) {
        *people.entry(r.state).or_default() += r.population();
    }
    let all: i64 = people.values().sum();
    let mut held = BTreeSet::from([with]);
    let mut size = people[&with];
    for (&s, &n) in &people {
        if size * 100 < all * 60 && s != with && s != without {
            held.insert(s);
            size += n;
        }
    }
    let share = size * 100 / all;
    println!("{held:?}: {share} % of {people:?}");
    assert!((60..=85).contains(&share), "{share} %");
    held
}

#[test]
fn a_country_falls_with_its_own_capital_not_the_neighbours() {
    let (now, before) = (data(true), data(false));
    let belgrade = state(&now, "SRB");
    assert_eq!(now.capital_states()["YUG"], belgrade);
    let nearest = before.capital_states()["YUG"];
    assert_ne!(nearest, belgrade, "the record is needed");
    // Belgrade taken, the neighbour's state still free: it falls, and it did not before.
    let lost = most_of_yugoslavia(&now, belgrade, nearest);
    assert!(yugoslavia_falls(&now, &lost));
    assert!(!yugoslavia_falls(&before, &lost));
}

#[test]
fn the_supply_starts_at_the_capitals_own_state() {
    let (now, before) = (data(true), data(false));
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(now.new_world(), 1925, start, 2, Some(now.rules()));
    s.sim.run_until(Date::new(1925, 1, 15));
    let w = s.world();
    let men: BTreeMap<(u16, u16), u64> = SEVEN
        .iter()
        .map(|(tag, key)| ((index(w, tag), state(&now, key)), 100_000))
        .collect();
    // An army in the capital's own state needs no rails. From the neighbour's state, the same
    // army waited for what they carried.
    let supply = |d: &GameData| {
        let fight = d.rules().fight.unwrap();
        let sp = fight.supply_path.clone().unwrap();
        fills(&sp, &d.rules().war.unwrap().0.rules, &fight, w, &men)
    };
    let (new, old) = (supply(&now), supply(&before));
    for (tag, key) in SEVEN {
        let k = (index(w, tag), state(&now, key));
        let (n, o) = (&new.routes[&k], &old.routes[&k]);
        println!("{tag} {key}: now {n:?} | before {o:?}");
        assert_eq!(now.capital_states()[tag], k.1);
        assert_ne!(
            before.capital_states()[tag],
            k.1,
            "{tag}: the record is needed"
        );
        assert!(
            !n.cut && n.sea_km.is_none() && n.legs.is_empty(),
            "{tag}: {n:?}"
        );
        assert!(
            o.cut || o.sea_km.is_some() || !o.legs.is_empty(),
            "{tag}: {o:?}"
        );
        assert!(o.fill <= n.fill, "{tag}");
    }
}
