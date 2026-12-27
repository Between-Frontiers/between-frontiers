//! The player's contingents (switch `contingents`, docs/war.pt-BR.md, "Contingentes e teatros") on
//! the real scenario.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::save_format::{decode_world, encode_world};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::contingents::{CountryContingents, Stand, stocks};
use bf_sim::war::fronts::Place;
use laplace_schelling::{Date, Fixed};

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.enable_crisis();
    d.switches.war = true;
    d.switches.fronts = true;
    d.switches.contingents = on;
    if let Some(c) = d.war.as_mut().and_then(|w| w.conduct.as_mut()) {
        c.support.overrun = 2000;
        c.support.capital_overrun = 2000;
        c.support.collapse = 0;
        c.support.peace = 0;
    }
    d
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn start(d: &GameData, player: Option<&str>) -> Session {
    let from = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, from, 2, Some(d.rules()));
    if let Some(tag) = player {
        s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    }
    s
}

fn mine<'a>(w: &'a GameWorld, tag: &str) -> &'a CountryContingents {
    w.contingents.of(index(w, tag)).expect("the player's layer")
}

/// The parts are the formations, stock by stock, and no number is there twice.
fn whole(d: &GameData, w: &GameWorld, tag: &str) {
    let mil = &d.war.as_ref().unwrap().military;
    let cc = mine(w, tag);
    let have = stocks(mil, &w.war.countries[index(w, tag) as usize]);
    assert_eq!(cc.held(), have, "{tag} on {:?}", w.countries.len());
    let mut ids: Vec<u32> = cc.list.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), cc.list.len());
}

/// France: its army in peace over Europe and the colonies, through the orders, a January and a
/// save.
#[test]
fn the_army_in_peace() {
    let d = data(true);
    let mut s = start(&d, Some("FRA"));
    s.sim.run_until(Date::new(1925, 1, 13));
    whole(&d, s.world(), "FRA");
    let theatres = d.theatres.clone().unwrap();
    let key = |t: u8| theatres.list[t as usize].0.as_str();
    let cc = mine(s.world(), "FRA");
    assert!(cc.estimated && cc.list.iter().all(|c| c.stand == Stand::Theatre));
    let at = |colonial: bool| {
        let mut v: Vec<&str> = cc
            .list
            .iter()
            .filter(|c| c.colonial() == colonial)
            .map(|c| key(c.theatre))
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    assert_eq!(at(false), ["europe"]);
    assert!(
        at(true).contains(&"north_africa") && !at(true).contains(&"europe"),
        "{:?}",
        at(true)
    );

    let europe: Vec<u32> = cc
        .list
        .iter()
        .filter(|c| !c.colonial())
        .map(|c| c.id)
        .collect();
    let n = cc.list.len();
    let tag = || "FRA".to_string();
    s.submit(GameCommand::RegroupContingents {
        tag: tag(),
        contingents: europe[..6].to_vec(),
        parts: 4,
    });
    s.submit(GameCommand::NameContingent {
        tag: tag(),
        contingent: europe[7],
        name: Some("  Rhin ".into()),
    });
    s.submit(GameCommand::SplitContingents {
        tag: tag(),
        contingents: vec![europe[7]],
        parts: 3,
    });
    s.submit(GameCommand::MergeContingents {
        tag: tag(),
        contingents: vec![europe[8], europe[9]],
        into: europe[8],
    });
    s.sim.run_until(Date::new(1925, 1, 14));
    whole(&d, s.world(), "FRA");
    let cc = mine(s.world(), "FRA");
    assert_eq!(cc.list.len(), n - 2 + 2 - 1);
    assert_eq!(cc.get(europe[7]).unwrap().name.as_deref(), Some("Rhin"));
    let tired =
        |cc: &CountryContingents| cc.list.iter().filter(|c| c.cohesion < Fixed::ONE).count();
    assert!(tired(cc) > 0);

    let men = |w: &GameWorld| -> Fixed { mine(w, "FRA").held().values().copied().sum() };
    let before = men(s.world());
    let gone = mine(s.world(), "FRA").get(europe[10]).unwrap().elements();
    s.submit(GameCommand::DisbandContingents {
        tag: tag(),
        contingents: vec![europe[10]],
    });
    s.sim.run_until(Date::new(1925, 1, 15));
    whole(&d, s.world(), "FRA");
    assert_eq!(men(s.world()), before - gone);

    let bytes = encode_world(s.world(), None).unwrap();
    assert_eq!(
        decode_world(&bytes).unwrap().contingents,
        s.world().contingents
    );

    for (y, m, day) in [(1925, 4, 1), (1926, 1, 20), (1927, 2, 1)] {
        s.sim.run_until(Date::new(y, m, day));
        whole(&d, s.world(), "FRA");
    }
    assert_eq!(tired(mine(s.world(), "FRA")), 0);
}

/// The Soviet Union, played, demands the union of Poland and declares the war: the first of April.
fn attack_poland(s: &mut Session) {
    let tag = || "SOV".to_string();
    s.sim.run_until(Date::new(1925, 3, 2));
    s.submit(GameCommand::Demand {
        tag: tag(),
        target: "POL".into(),
        demand: Proposal {
            side_a: vec![tag()],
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
    let crisis = s.world().war.conflicts.crises[0].id;
    s.submit(GameCommand::Declare {
        tag: tag(),
        crisis,
        war: true,
    });
    s.sim.run_until(Date::new(1925, 4, 1));
}

/// The Soviet Union declares on Poland: the front takes the European contingents and leaves the
/// Asian ones, refuses to mix those on it, and its losses come off them and the formations alike.
#[test]
fn the_army_at_war() {
    let d = data(true);
    let mut s = start(&d, Some("SOV"));
    let tag = || "SOV".to_string();
    attack_poland(&mut s);
    whole(&d, s.world(), "SOV");
    let me = index(s.world(), "SOV");
    let cf = s.world().war.fronts.of(me).expect("fronts").clone();
    assert!(cf.divisions.is_empty());
    let cc = mine(s.world(), "SOV").clone();
    let on = |c: &&bf_sim::war::contingents::Contingent| matches!(c.stand, Stand::Front(_));
    let fighting: Vec<u32> = cc.list.iter().filter(on).map(|c| c.id).collect();
    assert!(!fighting.is_empty());
    let asia: Vec<u32> = cc
        .list
        .iter()
        .filter(|c| c.stand == Stand::Theatre)
        .map(|c| c.id)
        .collect();
    assert!(!asia.is_empty(), "the men beyond the Urals stay there");

    // One from Asia to the front takes weeks, known at the click; those on it do not mix.
    let front = cf.fronts[0].id;
    s.submit(GameCommand::SendDivisions {
        tag: tag(),
        divisions: vec![asia[0]],
        to: Place::Front(front),
    });
    s.submit(GameCommand::MergeContingents {
        tag: tag(),
        contingents: fighting[..2].to_vec(),
        into: fighting[0],
    });
    s.sim.run_until(Date::new(1925, 4, 2));
    let cc = mine(s.world(), "SOV");
    let sent = cc.get(asia[0]).unwrap();
    assert_eq!(sent.stand, Stand::Front(front));
    assert!(sent.transit > 1 && sent.transit < 20, "{}", sent.transit);
    assert!(!cc.estimated && cc.get(fighting[1]).is_some());

    s.sim.run_until(Date::new(1925, 7, 1));
    whole(&d, s.world(), "SOV");
    let cc = mine(s.world(), "SOV");
    assert_eq!(cc.get(asia[0]).map(|c| c.transit), Some(0));
    s.submit(GameCommand::DeleteFront { tag: tag(), front });
    s.sim.run_until(Date::new(1925, 7, 2));
    let cc = mine(s.world(), "SOV");
    assert!(cc.list.iter().all(|c| c.stand != Stand::Front(front)));

    // The country left goes back to the AI's rule, its men in the formations; the new one gets
    // contingents of its own.
    let men = |s: &Session| {
        let mil = &d.war.as_ref().unwrap().military;
        let w = s.world();
        stocks(mil, &w.war.countries[me as usize])
    };
    let before = men(&s);
    s.submit(GameCommand::SwitchCountry { tag: "FRA".into() });
    s.sim.run_until(Date::new(1925, 7, 3));
    assert_eq!(men(&s), before);
    // The layer follows in the forces' next week.
    s.sim.run_until(Date::new(1925, 7, 14));
    assert!(s.world().contingents.of(me).is_none());
    whole(&d, s.world(), "FRA");
}

/// The war over, every contingent is of the theatre it stands in again, and none is lost.
#[test]
fn the_army_after_the_war() {
    let mut s = start(&data(true), Some("SOV"));
    attack_poland(&mut s);
    let me = index(s.world(), "SOV");
    let on = |w: &GameWorld| {
        let front = |s: Stand| matches!(s, Stand::Front(_));
        mine(w, "SOV")
            .list
            .iter()
            .filter(|c| front(c.stand))
            .count()
    };
    assert!(on(s.world()) > 0);
    // The same war under rules by which Poland falls at the first steps into it.
    let mut d = data(true);
    if let Some(c) = d.war.as_mut().and_then(|w| w.conduct.as_mut()) {
        c.support.overrun = 1;
    }
    let world = decode_world(&encode_world(s.world(), None).unwrap()).unwrap();
    let mut s = Session::new(world, 1925, Date::new(1925, 4, 1), 2, Some(d.rules()));
    let mut weeks = 0;
    while s.world().war.fronts.of(me).is_some() {
        weeks += 1;
        assert!(weeks < 26, "the war goes on");
        for _ in 0..7 {
            s.sim.step();
        }
    }
    whole(&d, s.world(), "SOV");
    let cc = mine(s.world(), "SOV");
    let home = |c: &bf_sim::war::contingents::Contingent| c.stand == Stand::Theatre;
    assert!(cc.list.iter().all(|c| home(c) && c.transit == 0));
}

/// Nobody plays: the switch changes nothing at all.
#[test]
fn without_a_player_the_switch_changes_nothing() {
    let run = |on| {
        let mut s = start(&data(on), None);
        s.sim.run_until(Date::new(1925, 6, 1));
        assert!(s.world().contingents.is_empty());
        s.state_hash()
    };
    assert_eq!(run(true), run(false));
}
