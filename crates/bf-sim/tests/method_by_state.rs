//! The method fixed state by state (`GameCommand::FixMethod`, `econ::industry::StateMethods`) on
//! the real scenario: the state's order goes ahead of the country's, the country's clears those of
//! its states, a public building obeys under any ownership law, a state that changes hands leaves
//! its order behind, and a save keeps it all.

use std::path::PathBuf;

use bf_sim::borders::{Operation, Terms};
use bf_sim::data::GameData;
use bf_sim::econ::industry::{may_fix, ordered_method};
use bf_sim::game::{GameCommand, GameWorld, Session};
use laplace_schelling::Date;

fn data() -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.fixed_methods = true;
    d.switches.state_industry = true;
    d
}

fn session(d: &GameData) -> Session {
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.sim.step();
    s
}

fn tag(w: &GameWorld, mi: usize) -> String {
    w.countries.iter().nth(mi).unwrap().1.tag.clone()
}

fn country(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

fn regions(w: &GameWorld, mi: usize) -> Vec<u32> {
    (w.econ.regions.iter().enumerate())
        .filter(|(_, r)| usize::from(r.market) == mi)
        .map(|(i, _)| i as u32)
        .collect()
}

fn fix(s: &mut Session, tag: &str, region: Option<u32>, kind: u16, method: Option<u8>) {
    s.submit(GameCommand::FixMethod {
        tag: tag.into(),
        region,
        kind,
        method,
        // The session says what the catalogue says, whatever is sent.
        public: true,
    });
    s.sim.step();
}

/// The levels of `kind` in `r` on the first method, and all of them.
fn on_first(w: &GameWorld, r: u32, kind: u16) -> (i64, i64) {
    (w.econ.regions[r as usize].plants.iter())
        .filter(|p| p.kind == kind)
        .fold((0, 0), |(a, b), p| {
            (a + if p.method == 0 { p.levels } else { 0 }, b + p.levels)
        })
}

/// A country that may fix, one of its private kinds, and two states whose plants all left the
/// kind's first method, which some level of the country still runs (its inputs are at hand).
fn case(d: &GameData, w: &GameWorld) -> (usize, u16, u32, u32) {
    for (mi, m) in w.econ.markets.iter().enumerate() {
        if !may_fix(&m.laws.effects[0]) {
            continue;
        }
        for (k, b) in d.catalogue.buildings.iter().enumerate() {
            if b.public || b.informal || b.traditional || b.methods.len() < 2 {
                continue;
            }
            let levels: Vec<_> = (regions(w, mi).into_iter())
                .map(|r| (r, on_first(w, r, k as u16)))
                .collect();
            let first: i64 = levels.iter().map(|x| x.1.0).sum();
            let left: Vec<u32> = (levels.iter())
                .filter(|x| x.1.0 == 0 && x.1.1 > 0)
                .map(|x| x.0)
                .collect();
            if let (true, [a, b, ..]) = (first > 0, &left[..]) {
                return (mi, k as u16, *a, *b);
            }
        }
    }
    panic!("no country has a kind that left its first method in two states");
}

#[test]
fn only_the_state_fixed_changes_method() {
    let d = data();
    let mut s = session(&d);
    let mut plain = session(&d);
    let (mi, kind, a, b) = case(&d, s.world());
    let t = tag(s.world(), mi);
    fix(&mut s, &t, Some(a), kind, Some(0));
    plain.sim.step();
    assert_eq!(s.world().state_methods.rows, [(a, kind, 0)]);
    assert_eq!(s.world().industry.fixed(mi, kind), None);
    let at = |r: u32| ordered_method(&d.catalogue, s.world(), r as usize, kind);
    assert_eq!((at(a), at(b)), (Some(0), None));
    for x in [&mut s, &mut plain] {
        x.sim.run_until(Date::new(1927, 1, 8));
    }
    let (first, all) = on_first(s.world(), a, kind);
    assert!(all > 0 && first == all, "{t} {kind}: {first} of {all}");
    assert_eq!(on_first(plain.world(), a, kind).0, 0, "without the order");
    assert_eq!(on_first(s.world(), b, kind).0, 0, "the other state");
}

#[test]
fn the_state_goes_ahead_of_the_country_whose_order_clears_it() {
    let d = data();
    let mut s = session(&d);
    let before = s.world().clone();
    let (mi, kind, a, b) = case(&d, s.world());
    let t = tag(s.world(), mi);
    let at = |s: &Session, r: u32| ordered_method(&d.catalogue, s.world(), r as usize, kind);
    fix(&mut s, &t, None, kind, Some(0));
    fix(&mut s, &t, Some(a), kind, Some(1));
    assert_eq!((at(&s, a), at(&s, b)), (Some(1), Some(0)));
    // Handed back, the state follows the country again.
    fix(&mut s, &t, Some(a), kind, None);
    assert_eq!((at(&s, a), at(&s, b)), (Some(0), Some(0)));
    // An order for the country, by either command, leaves none of its states apart.
    for by_set in [false, true] {
        fix(&mut s, &t, Some(a), kind, Some(1));
        if by_set {
            s.submit(GameCommand::SetMethod {
                tag: t.clone(),
                kind,
                method: Some(0),
            });
            s.sim.step();
        } else {
            fix(&mut s, &t, None, kind, Some(0));
        }
        assert!(s.world().state_methods.is_empty());
        assert_eq!((at(&s, a), at(&s, b)), (Some(0), Some(0)));
    }
    fix(&mut s, &t, Some(a), kind, Some(1));
    fix(&mut s, &t, None, kind, None);
    assert_eq!((at(&s, a), at(&s, b)), (None, None));
    assert_eq!(s.world().state_methods, before.state_methods);
    assert_eq!(s.world().industry.methods, before.industry.methods);
    // Another country's state, or a method the building does not have: dropped.
    let other = regions(s.world(), (mi + 1) % s.world().econ.markets.len());
    if let Some(&r) = other.first() {
        fix(&mut s, &t, Some(r), kind, Some(0));
    }
    fix(&mut s, &t, Some(a), kind, Some(200));
    assert!(s.world().state_methods.is_empty());
}

#[test]
fn a_public_building_obeys_under_laissez_faire_and_a_mill_does_not() {
    let d = data();
    let mut s = session(&d);
    let lf = country(s.world(), "BRA");
    assert!(!may_fix(&s.world().econ.markets[lf].laws.effects[0]));
    let t = tag(s.world(), lf);
    let r = regions(s.world(), lf)[0];
    let kind = |key: &str| d.catalogue.building(key).unwrap() as u16;
    let (university, mill) = (kind("university"), kind("steel_mill"));
    for region in [Some(r), None] {
        fix(&mut s, &t, region, mill, Some(0));
        let at = |s: &Session, k: u16| ordered_method(&d.catalogue, s.world(), r as usize, k);
        assert_eq!(at(&s, mill), None);
        fix(&mut s, &t, region, university, Some(0));
        assert_eq!(at(&s, university), Some(0));
        fix(&mut s, &t, region, university, None);
        assert_eq!(at(&s, university), None);
    }
    // The command of before does the same for a public building.
    s.submit(GameCommand::SetMethod {
        tag: t,
        kind: university,
        method: Some(0),
    });
    s.sim.step();
    assert_eq!(s.world().industry.fixed(lf, university), Some(0));
    assert_eq!(s.world().industry.fixed(lf, mill), None);
}

#[test]
fn a_state_that_changes_hands_leaves_its_order_and_a_save_keeps_the_rest() {
    let d = data();
    let mut s = session(&d);
    let university = d.catalogue.building("university").unwrap() as u16;
    let (aut, ger) = (country(s.world(), "AUT"), country(s.world(), "GER"));
    let (lost, kept) = (regions(s.world(), aut)[0], regions(s.world(), ger)[0]);
    let unfixed = s.state_hash();
    fix(&mut s, "AUT", Some(lost), university, Some(0));
    fix(&mut s, "GER", Some(kept), university, Some(0));
    assert_ne!(s.state_hash(), unfixed);
    let bytes = s.save("test", "mid").unwrap();
    let mut again = Session::load(&bytes, 2, Some(d.rules())).unwrap();
    assert_eq!(again.state_hash(), s.state_hash());
    assert_eq!(again.world().state_methods, s.world().state_methods);
    for x in [&mut s, &mut again] {
        x.submit(GameCommand::Borders {
            op: Operation::Annex {
                from: "AUT".into(),
                into: "GER".into(),
                colony: false,
                terms: Terms::default(),
            },
        });
        x.sim.run_until(Date::new(1925, 3, 1));
        assert_eq!(x.world().state_methods.rows, [(kept, university, 0)]);
    }
    assert_eq!(again.state_hash(), s.state_hash());
}

/// On the first day no law is in force yet. An order for a factory waits for the next, and the
/// last choice made for the same place is the one that counts, handing it back included; one for a
/// public building asks no law and counts at once.
#[test]
fn an_order_of_the_first_day_waits_for_the_laws() {
    let d = data();
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    let kind = |key: &str| d.catalogue.building(key).unwrap() as u16;
    let (university, mill) = (kind("university"), kind("steel_mill"));
    let r = regions(s.world(), country(s.world(), "SOV"));
    let order = |region, kind, method| GameCommand::FixMethod {
        tag: "SOV".into(),
        region,
        kind,
        method,
        public: false,
    };
    let next = Some(start.next_day());
    assert_eq!(s.counts_from(&order(Some(r[0]), mill, Some(0))), next);
    assert_eq!(s.counts_from(&order(None, university, Some(0))), None);
    for (region, method) in [
        (Some(r[0]), Some(1)),
        (Some(r[0]), Some(0)),
        (Some(r[1]), Some(0)),
        (Some(r[1]), None),
    ] {
        s.submit(order(region, mill, method));
    }
    assert_eq!(s.waiting().len(), 2, "one for each state");
    s.submit(order(Some(r[1]), university, Some(0)));
    s.sim.step();
    assert_eq!(s.world().state_methods.rows, [(r[1], university, 0)]);
    s.sim.step();
    let mut both = [(r[0], mill, 0), (r[1], university, 0)];
    both.sort_unstable();
    assert_eq!(s.world().state_methods.rows, both);
    assert!(may_fix(
        &s.world().econ.markets[country(s.world(), "SOV")]
            .laws
            .effects[0]
    ));
}
