//! The generation as a method of production (switch `generation_choice`, `war::refit`) in the
//! game: the command, the save in the middle of a change, and the countries without a player.
//! The weeks of the change themselves are in `src/war/refit/tests.rs`. Here too the number of an
//! order, by which `CancelOrder` finds it.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::research::Stage;
use bf_sim::save_format::{WORLD_MAGIC, decode_world, encode_world, encode_world_postcard};
use bf_sim::war::refit::{Block, Pace, Setup, plan};
use laplace_schelling::hash::hash_of;
use laplace_schelling::{Date, Fixed};

fn load(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    d.enable_forces();
    d
}

fn session(d: &GameData, w: GameWorld) -> Session {
    Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()))
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// Brazil with 20,000 infantry of the first generation, the second within reach and its
/// equipment in the depot.
fn brazil(d: &GameData, player: bool) -> GameWorld {
    let mut w = d.new_world();
    if player {
        w.player = Some(w.country_by_tag("BRA").unwrap());
    }
    let bra = index(&w, "BRA");
    let mil = &d.war.as_ref().unwrap().military;
    let infantry = mil.unit("infantry").unwrap();
    for &t in &mil.spec(infantry, 1).requires {
        w.research.stage[bra][t as usize] = Stage::Industrial;
    }
    let c = &mut w.war.countries[bra];
    c.formations.retain(|f| f.unit == infantry && !f.colonial);
    c.formations.truncate(1);
    c.formations[0].elements = Fixed::from_int(20);
    for (g, _) in &mil.spec(infantry, 1).equipment {
        bf_sim::war::add_goods(&mut c.depot, *g, Fixed::from_int(100_000));
    }
    w
}

fn choose(s: &mut Session) {
    s.submit(GameCommand::SetGeneration {
        tag: "BRA".into(),
        unit: "infantry".into(),
        generation: Some(1),
        pace: Pace::Fast,
    });
}

#[test]
fn the_command_opens_classes_and_a_save_goes_on_with_them() {
    let d = load("generation_choice");
    let mut s = session(&d, brazil(&d, true));
    choose(&mut s);
    s.sim.run_until(Date::new(1925, 2, 10));
    let c = &s.world().war.countries[index(s.world(), "BRA")];
    let k = c.choice("infantry").expect("the choice is kept");
    println!("{k:?}");
    assert!(k.chosen && k.run.is_some());
    let classes: usize = c.formations.iter().map(|f| f.refit.len()).sum();
    assert!(classes >= 3, "{classes} classes");
    let bytes = s.save("test", "").unwrap();
    let mut back = Session::load(&bytes, 2, Some(d.rules())).unwrap();
    assert_eq!(back.state_hash(), s.state_hash());
    s.sim.run_until(Date::new(1925, 4, 10));
    back.sim.run_until(Date::new(1925, 4, 10));
    assert_eq!(back.state_hash(), s.state_hash());
}

/// A save of version 126 ends before the laws taking hold, an empty list: it opens with the
/// classes and the choice it had.
#[test]
fn a_save_of_126_opens_with_its_classes() {
    let d = load("generation_choice");
    let mut s = session(&d, brazil(&d, true));
    choose(&mut s);
    s.sim.run_until(Date::new(1925, 2, 10));
    let w = &mut s.world().clone();
    // The player's decisions came later, with the saves by names.
    w.decisions = Default::default();
    let now = encode_world(w, None).unwrap();
    let mut old = encode_world_postcard(w, None).unwrap();
    assert_eq!(old.pop(), Some(0), "the empty laws taking hold");
    let at = WORLD_MAGIC.len();
    old[at..at + 4].copy_from_slice(&126u32.to_le_bytes());
    let back = decode_world(&old).unwrap();
    assert!(encode_world(&back, None).unwrap() == now);
    assert_eq!(hash_of(&back), hash_of(w));
    let bra = index(w, "BRA");
    assert!(back.war.countries[bra].choice("infantry").is_some());
    assert!(back.rollouts.is_empty());
}

/// Brazil's infantry, but for the men called up: the elements still in the first generation and
/// those in a class.
fn infantry(d: &GameData, w: &GameWorld) -> (Fixed, Fixed) {
    let infantry = d.war.as_ref().unwrap().military.unit("infantry").unwrap();
    let of = |refit: bool| -> Fixed {
        (w.war.countries[index(w, "BRA")].formations.iter())
            .filter(|f| f.unit == infantry && !f.called_up)
            .filter(|f| f.refit.is_empty() != refit && (refit || f.generation == 0))
            .map(|f| f.elements)
            .sum()
    };
    (of(false), of(true))
}

/// The whole game around it (purchases, losses, the size in peace), a change ends on the date
/// the screen gave when it was chosen.
#[test]
fn the_last_man_is_ready_on_the_date_of_the_preview() {
    let d = load("generation_choice");
    let mut w = brazil(&d, true);
    let bra = index(&w, "BRA");
    w.war.countries[bra].formations[0].elements = Fixed::ONE;
    let rules = d.war.as_ref().unwrap();
    let setup = Setup {
        mil: &rules.military,
        peace: rules.peace.as_ref().unwrap(),
        arms: None,
        date: Date::new(1925, 1, 1),
    };
    let ty = rules.military.unit("infantry").unwrap();
    let promised = plan(setup, &w, bra, ty, Some((Some(1), Pace::Fast)))
        .unwrap()
        .weeks
        .expect("the change has a date");
    let mut s = session(&d, w);
    choose(&mut s);
    let start = Date::new(1925, 1, 1);
    let mut ready = 0;
    loop {
        ready += 1;
        assert!(ready <= promised + 4, "not over after {ready} weeks");
        s.sim
            .run_until(Date::from_days(start.to_days() + 7 * i64::from(ready)));
        let (older, changing) = infantry(&d, s.world());
        if !older.is_positive() && !changing.is_positive() {
            break;
        }
    }
    println!("ready after {ready} weeks, promised {promised}");
    assert!(ready.abs_diff(promised) <= 2, "{ready} against {promised}");
}

/// A mobilization opens no new class, and those under way end; in peace again the change goes on.
#[test]
fn a_mobilization_stops_the_change_and_peace_takes_it_up_again() {
    let d = load("generation_choice");
    let mut s = session(&d, brazil(&d, true));
    let blocked = |s: &Session| {
        let c = &s.world().war.countries[index(s.world(), "BRA")];
        c.choice("infantry").expect("the choice is kept").blocked
    };
    let mobilize = |s: &mut Session, on| {
        s.submit(GameCommand::Mobilize {
            tag: "BRA".into(),
            on,
        });
    };
    choose(&mut s);
    s.sim.run_until(Date::new(1925, 2, 10));
    let (older, changing) = infantry(&d, s.world());
    assert!(changing.is_positive() && blocked(&s).is_none());
    mobilize(&mut s, true);
    s.sim.run_until(Date::new(1925, 2, 24));
    let (stopped, _) = infantry(&d, s.world());
    assert_eq!(blocked(&s), Some(Block::Mobilized));
    // The training of a class takes 16 weeks: by then every one of them is over.
    s.sim.run_until(Date::new(1925, 7, 1));
    let (later, changing) = infantry(&d, s.world());
    println!("older: {older} chosen, {stopped} mobilized, {later} in July");
    assert!(later >= stopped, "nobody entered a class");
    assert!(!changing.is_positive(), "the classes under way ended");
    assert_eq!(blocked(&s), Some(Block::Mobilized));
    mobilize(&mut s, false);
    s.sim.run_until(Date::new(1925, 7, 22));
    let (_, changing) = infantry(&d, s.world());
    assert_eq!(blocked(&s), None);
    assert!(changing.is_positive(), "the change goes on");
}

#[test]
fn off_the_command_does_nothing() {
    let d = load("");
    let mut s = session(&d, brazil(&d, true));
    let mut still = session(&d, brazil(&d, true));
    choose(&mut s);
    s.sim.run_until(Date::new(1925, 3, 10));
    still.sim.run_until(Date::new(1925, 3, 10));
    assert_eq!(s.state_hash(), still.state_hash());
}

#[test]
fn the_countries_without_a_player_change_as_before() {
    let (on, off) = (load("generation_choice"), load(""));
    let mut hashes = Vec::new();
    for d in [&on, &off] {
        let mut s = session(d, brazil(d, false));
        choose(&mut s);
        s.sim.run_until(Date::new(1925, 3, 10));
        assert!(s.world().war.countries.iter().all(|c| c.choices.is_empty()));
        hashes.push(s.state_hash());
    }
    assert_eq!(hashes[0], hashes[1]);
}

/// The queue moves between the screen and the click: the order named leaves, not the one now in
/// its place, and one already gone takes nobody with it.
#[test]
fn the_order_named_is_the_one_cancelled() {
    let d = load("");
    let mut s = session(&d, d.new_world());
    for unit in ["cruiser", "destroyer", "submarine"] {
        s.submit(GameCommand::OrderForces {
            tag: "GBR".into(),
            unit: unit.into(),
            elements: 2,
            colonial: false,
        });
    }
    s.sim.step();
    let queue = |s: &Session| -> Vec<(u32, String)> {
        let w = s.world();
        (w.war.countries[index(w, "GBR")].queue.iter())
            .map(|o| (o.id, o.unit.clone()))
            .collect()
    };
    let start = queue(&s);
    assert_eq!(start.len(), 3);
    let cancel = |s: &mut Session, order| {
        s.submit(GameCommand::CancelOrder {
            tag: "GBR".into(),
            order,
        });
        s.sim.step();
    };
    cancel(&mut s, start[0].0);
    assert_eq!(queue(&s), start[1..]);
    // The first is gone: asking again takes nobody.
    cancel(&mut s, start[0].0);
    assert_eq!(queue(&s), start[1..]);
    cancel(&mut s, start[2].0);
    assert_eq!(queue(&s), start[1..2]);
    // A number is never used again.
    s.submit(GameCommand::OrderForces {
        tag: "GBR".into(),
        unit: "cruiser".into(),
        elements: 1,
        colonial: false,
    });
    s.sim.step();
    let last = queue(&s).pop().unwrap().0;
    assert!(start.iter().all(|(id, _)| *id != last));
    // The numbers move nothing: two worlds that differ only in them have the same hash.
    let hash = s.state_hash();
    let mut w = s.world().clone();
    let gbr = index(&w, "GBR");
    for o in &mut w.war.countries[gbr].queue {
        o.id += 40;
    }
    w.war.countries[gbr].next_order += 40;
    use laplace_schelling::hash::{HashState, StateHasher};
    let of = |w: &GameWorld| {
        let mut h = StateHasher::new();
        w.war.countries[gbr].hash_state(&mut h);
        h.finish()
    };
    assert_eq!(of(&w), of(s.world()));
    assert_eq!(hash, s.state_hash());
}
