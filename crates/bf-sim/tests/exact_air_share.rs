//! `exact_air_share` (`docs/war.pt-BR.md`, "Ar em terra"): every aircraft of a country flies over
//! one of the segments of its fronts, also with fewer aircraft than segments.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::Domain;
use laplace_schelling::{Date, Fixed};

fn root() -> PathBuf {
    // `BF_ROOT`: the long report runs from a copy of the binary, on another worktree's data.
    std::env::var_os("BF_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    )
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// Germany, played and without an air arm (Versailles), at war with a Poland of `planes` fighters:
/// their border has many segments.
fn war(on: bool, planes: i64) -> Session {
    let mut d = GameData::load(&root()).unwrap();
    d.enable_crisis();
    d.switches.war = true;
    d.switches.exact_air_share = on;
    // The war lasts whatever the front does: only the division of the aircraft is under test.
    let support = &mut d.war.as_mut().unwrap().conduct.as_mut().unwrap().support;
    support.overrun = 2000;
    support.capital_overrun = 2000;
    support.collapse = 0;
    support.peace = 0;
    let mut world = d.new_world();
    let mil = &d.war.as_ref().unwrap().military;
    let fighter = mil.unit("fighter").unwrap();
    // The scenario has no source for the Polish aircraft: they are of the French model.
    let fra = index(&world, "FRA") as usize;
    let mut one = world.war.countries[fra]
        .formations
        .iter()
        .find(|f| f.unit == fighter)
        .expect("French fighters in 1925")
        .clone();
    let pol = index(&world, "POL") as usize;
    let forces = &mut world.war.countries[pol].formations;
    forces.retain(|f| mil.types[f.unit as usize].domain != Domain::Air);
    let keep = Fixed::from_int(planes) / one.elements;
    one.elements = Fixed::from_int(planes);
    for e in &mut one.equipment {
        e.1 *= keep;
    }
    forces.push(one);
    let mut s = Session::new(world, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "GER".into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    s.submit(GameCommand::Demand {
        tag: "GER".into(),
        target: "POL".into(),
        demand: Proposal {
            side_a: vec!["GER".into()],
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
        tag: "GER".into(),
        crisis: id,
        war: true,
    });
    s.sim.step();
    s
}

/// The air types `tag` has, whole aircraft.
fn planes(s: &Session, tag: &str) -> i64 {
    let w = s.world();
    let d = GameData::load(&root()).unwrap();
    let mil = &d.war.as_ref().unwrap().military;
    w.war.countries[usize::from(index(w, tag))]
        .formations
        .iter()
        .filter(|f| mil.types[f.unit as usize].domain == Domain::Air)
        .map(|f| f.elements.to_int_floor())
        .sum()
}

/// The segments of the week where Poland holds the air and those it has, by place in the week.
fn covered(s: &Session) -> (Vec<(u32, u32)>, usize) {
    let w = s.world();
    let (ger, pol) = (index(w, "GER"), index(w, "POL"));
    let front: Vec<_> = w
        .war
        .fighting
        .last_week
        .iter()
        .filter(|g| (g.a, g.b) == (ger, pol) || (g.a, g.b) == (pol, ger))
        .collect();
    let held = front
        .iter()
        .filter(|g| {
            let own = usize::from(g.b == pol);
            g.outcome.terms[own].air > g.outcome.terms[1 - own].air
        })
        .map(|g| (g.from, g.into))
        .collect();
    (held, front.len())
}

/// The weeks of a war against `planes` Polish fighters: the segments they hold each week, of how
/// many.
fn weeks_of(planes: i64) -> Vec<(Vec<(u32, u32)>, usize)> {
    let mut s = war(true, planes);
    (0..4)
        .map(|_| {
            let have = self::planes(&s, "POL");
            assert_eq!(have, planes, "nothing but those fighters");
            for _ in 0..7 {
                s.sim.step();
            }
            let w = s.world();
            assert_eq!(w.war.conflicts.wars.len(), 1, "{:?}", w.records.wars);
            covered(&s)
        })
        .collect()
}

/// One fighter over a longer front: each week one segment has it, and not always the same. Off,
/// the division gives none to any segment.
#[test]
fn a_handful_of_aircraft_flies() {
    let mut seen = std::collections::BTreeSet::new();
    let weeks = weeks_of(1);
    println!("one fighter: {weeks:?}");
    for (held, all) in weeks {
        assert!(all > 1, "the front has {all} segments");
        assert_eq!(held.len(), 1, "of {all}");
        seen.extend(held);
    }
    assert!(seen.len() > 1, "always over {seen:?}");
    // One more aircraft, one more segment.
    for (held, all) in weeks_of(2) {
        assert_eq!(held.len(), all.min(2), "of {all}");
    }
    let mut s = war(false, 1);
    for _ in 0..7 {
        s.sim.step();
    }
    let (held, all) = covered(&s);
    assert!(all > 1 && held.is_empty(), "{held:?} of {all}");
}

/// The measure of the docs: the wars and the air arms of ten years of the player's profile, nobody
/// playing. `BF_ON=0` runs with the switch off.
#[test]
#[ignore = "report: ten years of the player's profile"]
fn ten_years() {
    let on = std::env::var("BF_ON").as_deref() != Ok("0");
    let names: Vec<String> = GameData::profile(&root().join("data"), "play")
        .unwrap()
        .split(',')
        .filter(|n| on || n.trim() != "exact_air_share")
        .map(str::to_owned)
        .collect();
    let d = GameData::load_with(&root(), &names.join(",")).unwrap();
    assert_eq!(d.switches.exact_air_share, on);
    let mil = &d.war.as_ref().unwrap().military;
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    let years: i32 = std::env::var("BF_YEARS").map_or(10, |y| y.parse().unwrap());
    let tag = |w: &GameWorld, i: u16| w.countries.iter().nth(i.into()).unwrap().1.tag.clone();
    let side = |w: &GameWorld, v: &[u16]| -> String {
        v.iter().map(|&c| tag(w, c)).collect::<Vec<_>>().join("+")
    };
    // Segments at war, summed over the weeks, and those where one side holds the air.
    let (mut segments, mut uneven) = (0u64, 0u64);
    let mut day = start;
    for y in 1925..1925 + years {
        let end = Date::new(y + 1, 1, 1);
        while day < end {
            day = Date::from_days(day.to_days() + 7).min(end);
            s.sim.run_until(day);
            for g in &s.world().war.fighting.last_week {
                segments += 1;
                uneven += u64::from(g.outcome.terms[0].air != g.outcome.terms[1].air);
            }
        }
        let w = s.world();
        let air: i64 = w
            .war
            .countries
            .iter()
            .flat_map(|c| &c.formations)
            .filter(|f| mil.types[f.unit as usize].domain == Domain::Air)
            .map(|f| f.elements.to_int_floor())
            .sum();
        let men: u64 = w.war.fighting.losses.iter().map(|x| x.1).sum();
        println!(
            "ZZ {} on={on} segments {segments} uneven air {uneven} aircraft {air} men lost {men} \
             wars {}",
            y + 1,
            w.war.conflicts.wars.len()
        );
    }
    let w = s.world();
    for x in &w.records.wars {
        let (a, b) = (side(w, &x.side_a), side(w, &x.side_b));
        println!("ZZ ended {a} x {b} {} to {}: {:?}", x.since, x.until, x.end);
    }
    for x in &w.war.conflicts.wars {
        println!("ZZ war {} x {}", side(w, &x.side_a), side(w, &x.side_b));
    }
}
