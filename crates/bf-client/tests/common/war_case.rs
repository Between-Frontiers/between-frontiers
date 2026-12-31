//! A war to show the war screens with: the Soviet Union, played, at war with Poland and its
//! allies (`tests/fronts_view.rs`, `tests/shots_troops.rs`); and the game the player opens
//! ([`played`]), Brazil at war with Uruguay.

use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use laplace_schelling::calendar::Date;

/// [`at_war`], the player having sent the reserve home (the declaration called it up).
#[allow(dead_code)]
pub fn demobilized(d: &bf_sim::data::GameData) -> Session {
    let mut s = at_war(d);
    s.submit(GameCommand::Mobilize {
        tag: "SOV".into(),
        on: false,
    });
    s.sim.step();
    s
}

/// The Soviet Union, played, demands Poland whole, hears the refusal and declares.
pub fn at_war(d: &bf_sim::data::GameData) -> Session {
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.submit(GameCommand::ChoosePlayer { tag: "SOV".into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    s.submit(GameCommand::Demand {
        tag: "SOV".into(),
        target: "POL".into(),
        demand: Proposal {
            side_a: vec!["SOV".into()],
            side_b: vec!["POL".into()],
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
        tag: "SOV".into(),
        crisis: id,
        war: true,
    });
    s.sim.run_until(Date::new(1925, 4, 1));
    s
}

/// The game data with the switches the player's own game opens with (`data/profiles/play.ron`).
#[allow(dead_code)]
pub fn played(root: &std::path::Path) -> bf_sim::data::GameData {
    use bf_sim::data::GameData;
    let names = GameData::profile(&root.join("data"), "play").expect("the play profile");
    GameData::load_with(root, &names).expect("game data")
}

/// [`brazil_at_war`], with a new front drawn over the first one a day ago: the new one has the
/// states, the first keeps the men until the week turns (Monday), when it closes.
#[allow(dead_code)]
pub fn brazil_drawn_over(d: &bf_sim::data::GameData) -> Session {
    let mut s = brazil_at_war(d);
    let states: Vec<u16> = {
        let w = s.world();
        let bra = w.countries.iter().position(|(_, c)| c.tag == "BRA");
        let fronts = w.war.fronts.of(bra.expect("Brazil") as u16);
        let fronts = &fronts.expect("the fronts").fronts;
        fronts.iter().flat_map(|f| f.states.clone()).collect()
    };
    s.submit(GameCommand::DrawFront {
        tag: "BRA".into(),
        front: None,
        enemy: "URY".into(),
        states,
    });
    s.sim.step();
    s
}

/// Brazil, played, at war with Uruguay on 15 April 1925: it demands Uruguay whole and declares once
/// refused.
#[allow(dead_code)]
pub fn brazil_at_war(d: &bf_sim::data::GameData) -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    let index = |s: &Session, t: &str| {
        let mut all = s.world().countries.iter();
        all.position(|(_, c)| c.tag == t).expect("the country") as u16
    };
    let (bra, ury) = (index(&s, "BRA"), index(&s, "URY"));
    s.submit(GameCommand::Demand {
        tag: "BRA".into(),
        target: "URY".into(),
        demand: Proposal {
            side_a: vec!["BRA".into()],
            side_b: vec!["URY".into()],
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
    for _ in 0..120 {
        s.sim.step();
        let conflicts = &s.world().war.conflicts;
        if conflicts.at_war(bra, ury) {
            break;
        }
        let refused = conflicts.crises.iter().find(|c| {
            (c.by, c.target) == (bra, ury) && c.stage == bf_sim::war::crisis::Stage::Refused
        });
        if let Some(crisis) = refused.map(|c| c.id) {
            s.submit(GameCommand::Declare {
                tag: "BRA".into(),
                crisis,
                war: true,
            });
        }
    }
    assert!(
        s.world().war.conflicts.at_war(bra, ury),
        "Brazil is not at war with Uruguay: {:?}",
        s.world().war.conflicts.crises
    );
    s.sim.run_until(Date::new(1925, 4, 15));
    s
}
