//! Wars with land taken, in the game the player opens (`data/profiles/play.ron`): Brazil, played,
//! against Uruguay (`tests/occupied_land.rs`, `tests/shots_occupied_land.rs`).
#![allow(dead_code)]

use super::war_case::{brazil_at_war, played};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};

pub fn index(w: &GameWorld, tag: &str) -> u16 {
    let mut all = w.countries.iter();
    all.position(|(_, c)| c.tag == tag).expect("the country") as u16
}

/// The map states (1-based ids) of `owner`: those with land held by `by`, and all.
pub fn states(w: &GameWorld, owner: &str, by: &str) -> (Vec<u16>, Vec<u16>) {
    let (owner, by) = (index(w, owner), index(w, by));
    let mut held: Vec<u16> = (w.war.fighting.control.iter())
        .filter(|(r, c)| *c == by && w.econ.regions[*r as usize].market == owner)
        .map(|(r, _)| w.econ.regions[*r as usize].state)
        .collect();
    let mut all: Vec<u16> = (w.econ.regions.iter())
        .filter(|r| r.market == owner)
        .map(|r| r.state)
        .collect();
    for v in [&mut held, &mut all] {
        v.sort_unstable();
        v.dedup();
    }
    (held, all)
}

/// Runs by weeks until `ok`, at most `weeks`; whether it came.
pub fn until(s: &mut Session, weeks: u32, ok: impl Fn(&GameWorld) -> bool) -> bool {
    for _ in 0..weeks {
        if ok(s.world()) {
            return true;
        }
        for _ in 0..7 {
            s.sim.step();
        }
    }
    ok(s.world())
}

/// Brazil on the attack.
pub fn attacking(d: &GameData) -> Session {
    let mut s = brazil_at_war(d);
    s.submit(GameCommand::SetPosture {
        tag: "BRA".into(),
        enemy: "URY".into(),
        attack: true,
    });
    s
}

/// The played data with a tenth of Brazil's men and twenty times Uruguay's, for a war Brazil loses.
pub fn weak_brazil(root: &std::path::Path) -> GameData {
    let mut d = played(root);
    let forces = (d.war.as_mut()).and_then(|w| w.forces_1925.as_mut());
    for c in &mut forces.expect("the forces of 1925").countries {
        for row in &mut c.rows {
            match c.tag.as_str() {
                "BRA" => row.count = row.count.div_ceil(10),
                "URY" => row.count *= 20,
                _ => {}
            }
        }
    }
    d
}
