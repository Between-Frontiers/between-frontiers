//! The legitimacy of the metropole's own people (switch `legitimacy_at_home`,
//! docs/politics.pt-BR.md, "Legitimidade em casa").

use std::path::Path;

use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::politics::{Among, GoalRef};
use laplace_schelling::calendar::Date;

fn load(switches: &str) -> GameData {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).expect("game data")
}

fn ix(w: &GameWorld, tag: &str) -> usize {
    (w.countries.iter())
        .position(|(_, c)| c.tag == tag)
        .unwrap_or_else(|| panic!("{tag}"))
}

/// The world on 2 January 1926, with every movement of the colonies at `support` the day before.
fn measured(data: &GameData, support: u16) -> GameWorld {
    let rules = data.rules();
    let politics = rules.politics.clone().expect("politics");
    let mut s = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(rules),
    );
    s.sim.run_until(Date::new(1925, 12, 31));
    for row in &mut s.sim.world_mut().politics.movements {
        for (kind, m) in politics.movements.iter().zip(row) {
            if kind.among == Among::Colonies {
                m.support = support;
            }
        }
    }
    s.sim.run_until(Date::new(1926, 1, 2));
    s.world().clone()
}

#[test]
fn it_ships_off() {
    assert!(!load("").rules().switches.legitimacy_at_home);
}

#[test]
fn the_colonies_movements_weigh_on_the_metropole_only_with_the_switch_off() {
    let (off, on) = (load(""), load("legitimacy_at_home"));
    let gbr = ix(&off.new_world(), "GBR");
    let at = |d: &GameData, support| i32::from(measured(d, support).politics.legitimacy(gbr));
    // 10 % of the colonies' people in the street cost the metropole 30 points for each movement.
    assert!(at(&off, 0) - at(&off, 100) >= 25);
    assert_eq!(at(&on, 0), at(&on, 100));
}

#[test]
fn the_movements_of_the_colonies_grow_as_before() {
    let (off, on) = (load(""), load("legitimacy_at_home"));
    let (a, b) = (measured(&off, 100), measured(&on, 100));
    let politics = off.rules().politics.expect("politics");
    let mut seen = 0;
    for (k, kind) in politics.movements.iter().enumerate() {
        if kind.goal != GoalRef::Independence {
            continue;
        }
        for (x, y) in a.politics.movements.iter().zip(&b.politics.movements) {
            assert_eq!((x[k].support, x[k].pressure), (y[k].support, y[k].pressure));
            seen += usize::from(x[k].support > 0);
        }
    }
    assert!(seen > 0);
}
