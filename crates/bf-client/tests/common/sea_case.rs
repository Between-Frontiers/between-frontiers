//! A war at sea to show the navy's tab with (`tests/fleet_layout.rs`, `tests/shots_fleet.rs`):
//! Britain, played, at war with Italy, two task forces given (half the battleships blockading
//! Italy, the submarines attacking its trade at its gateway), as in `bf-sim`'s
//! `tests/fleet_missions.rs`. The data must be loaded with `crisis,war,fleet_missions`.
#![allow(dead_code)]

use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::sea::FleetOrder;
use laplace_schelling::calendar::Date;

/// The rules the case needs, for `BF_RULES`.
pub const RULES: &str = "crisis,war,fleet_missions";

pub fn at_sea(d: &bf_sim::data::GameData) -> Session {
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    s.submit(GameCommand::Demand {
        tag: "GBR".into(),
        target: "ITA".into(),
        demand: Proposal {
            side_a: vec!["GBR".into()],
            side_b: vec!["ITA".into()],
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
        weeks: None,
    });
    s.sim.run_until(Date::new(1925, 3, 20));
    let id = s.world().war.conflicts.crises[0].id;
    s.submit(GameCommand::Declare {
        tag: "GBR".into(),
        crisis: id,
        war: true,
    });
    s.sim.run_until(Date::new(1925, 3, 30));
    s.submit(GameCommand::SetFleetMission {
        tag: "GBR".into(),
        force: 1,
        share: vec![("battleship".into(), 500)],
        mission: FleetOrder::Blockade {
            enemy: "ITA".into(),
        },
    });
    s.submit(GameCommand::SetFleetMission {
        tag: "GBR".into(),
        force: 2,
        share: vec![("submarine".into(), 1000)],
        mission: FleetOrder::InPort,
    });
    s.sim.run_until(Date::new(1925, 4, 7));
    s
}

/// [`at_sea`], the war over for a week and a new one just declared on `enemy`: the peace sent the
/// task forces back to port.
pub fn new_war(d: &bf_sim::data::GameData, enemy: &str) -> Session {
    let mut s = at_sea(d);
    again(&mut s, enemy);
    s
}

/// Ends every war, and a week later declares a new one from the first one's leader on `enemy`.
pub fn again(s: &mut Session, enemy: &str) {
    let mut war = s.world().war.conflicts.wars[0].clone();
    s.sim.world_mut().war.conflicts.wars.clear();
    for _ in 0..8 {
        s.sim.step();
    }
    let day = s.clock().date;
    let world = s.world();
    let index = world.countries.iter().position(|(_, c)| c.tag == enemy);
    war.side_a.truncate(1);
    war.side_b = vec![index.expect("the enemy") as u16];
    war.since = (day.year, day.month, day.day);
    let conflicts = &mut s.sim.world_mut().war.conflicts;
    war.id = conflicts.next_id;
    conflicts.next_id += 1;
    conflicts.wars.push(war);
}
