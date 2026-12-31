//! The method the government fixed takes effect every week (`Switches::orders_on_monday`,
//! `econ::yearly::OrderedMethods`), on the real scenario in the first year, when no state looks at
//! its methods: the plants start on the Monday after the order, nothing is paid twice, and a world
//! without orders is the same with the switch on.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use laplace_schelling::Date;

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.fixed_methods = true;
    d.switches.gradual_switches = true;
    d.switches.switch_by_level = true;
    d.switches.orders_on_monday = on;
    d
}

/// A game on Tuesday, 3 March 1925, the day after the week's market.
fn session(d: &GameData) -> Session {
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.sim.run_until(Date::new(1925, 3, 3));
    s
}

/// Levels of `kind` in market `mi`: all, on its first method, and waiting for its machines.
fn levels(w: &GameWorld, mi: usize, kind: u16) -> (i64, i64, i64) {
    let ours = |r: usize| usize::from(w.econ.regions[r].market) == mi;
    let plants = || {
        (w.econ.regions.iter())
            .filter(|r| usize::from(r.market) == mi)
            .flat_map(|r| &r.plants)
            .filter(|p| p.kind == kind)
    };
    let waiting = (w.switching.orders.iter())
        .filter(|o| ours(o.region as usize) && o.kind == kind && o.to == 0)
        .map(|o| o.levels - o.done)
        .sum();
    (
        plants().map(|p| p.levels).sum(),
        plants().filter(|p| p.method == 0).map(|p| p.levels).sum(),
        waiting,
    )
}

/// A country that may fix, and a kind most of whose levels there left the first method.
fn case(d: &GameData, w: &GameWorld) -> (usize, String, u16) {
    for (mi, m) in w.econ.markets.iter().enumerate() {
        if !bf_sim::econ::industry::may_fix(&m.laws.effects[0]) {
            continue;
        }
        for (kind, b) in d.catalogue.buildings.iter().enumerate() {
            if b.public || b.informal || b.traditional || b.methods.len() < 2 {
                continue;
            }
            let (all, first, _) = levels(w, mi, kind as u16);
            if all >= 20 && first * 4 < all && first > 0 {
                let tag = w.countries.iter().nth(mi).unwrap().1.tag.clone();
                return (mi, tag, kind as u16);
            }
        }
    }
    panic!("no country with state ownership has a kind that left its first method");
}

#[test]
fn a_fixed_method_starts_on_the_monday_after_the_order() {
    let run = |on: bool| {
        let d = data(on);
        let mut s = session(&d);
        let (mi, tag, kind) = case(&d, s.world());
        let before = levels(s.world(), mi, kind);
        s.submit(GameCommand::SetMethod {
            tag,
            kind,
            method: Some(0),
        });
        let mut seen = vec![before];
        for day in [9, 10, 17, 24, 31] {
            s.sim.run_until(Date::new(1925, 3, day));
            seen.push(levels(s.world(), mi, kind));
        }
        seen
    };
    let off = run(false);
    let on = run(true);
    println!("(levels, on the method, waiting) off {off:?}, on {on:?}");
    // Nobody looks at the methods in the first year without the switch.
    assert!(off.iter().all(|x| x.2 == 0));
    // On: not before Monday the 9th has run, and then at once.
    assert_eq!(on[1].2, 0, "before Monday");
    assert!(on[2].1 + on[2].2 > on[0].1, "on Monday");
    // Asked again each week, no level is paid twice.
    for (all, first, waiting) in on {
        assert!(first + waiting <= all, "{first} + {waiting} of {all}");
    }
}

#[test]
fn without_an_order_nothing_changes() {
    let hash = |on: bool| {
        let d = data(on);
        let mut s = session(&d);
        s.sim.run_until(Date::new(1926, 2, 15));
        s.state_hash()
    };
    assert_eq!(hash(true), hash(false));
}
