//! The player's task forces at sea (switch `fleet_missions`, off; docs/war.pt-BR.md, "Comando da
//! frota pelo jogador"; the owner's MF1 to MF6): a share of each type of ship with a mission,
//! weeks of voyage to a new zone, the escort, the bombardment of the coast and the attack on
//! trade by submarines; the ships no task force takes, and the AI, follow the natural rule.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::sea::{
    FleetMission, FleetOrder, TaskForce, mission_of, port_zones, share_for, ships_of_forces,
};
use laplace_schelling::{Date, Fixed};

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load_with(&root, if on { "fleet_missions" } else { "" })
        .unwrap_or_else(|e| panic!("{e}"));
    d.enable_crisis();
    d.switches.war = true;
    d
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// Britain, played, demands Italy whole and declares; then gives its navy a mission.
fn at_war(d: &GameData, mission: Option<FleetOrder>) -> Session {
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
    if let Some(m) = mission {
        s.submit(GameCommand::SetFleetMission {
            tag: "GBR".into(),
            force: 0,
            share: whole(d),
            mission: m,
        });
    }
    s.sim.run_until(Date::new(1925, 4, 7));
    s
}

/// The whole navy as one task force: every sea type at 1,000 per mille.
fn whole(d: &GameData) -> Vec<(String, u16)> {
    let mil = d.rules().war.unwrap().0;
    mil.types
        .iter()
        .filter(|t| t.domain == bf_sim::war::catalogue::Domain::Sea)
        .map(|t| (t.key.clone(), 1000))
        .collect()
}

fn fleet(w: &GameWorld, tag: &str) -> Option<bf_sim::war::sea::Fleet> {
    let c = index(w, tag);
    w.war.sea.fleets.iter().find(|f| f.country == c).cloned()
}

/// In port, the navy takes no station: no battle and no control; held at a zone, it stands
/// there; the natural rule is the default and taking the mission off brings it back.
#[test]
fn the_navy_takes_the_mission_given() {
    let d = data(true);
    let natural = at_war(&d, None);
    let nat = fleet(natural.world(), "GBR").expect("the natural station");
    let w = natural.world();
    assert_eq!(mission_of(w, index(w, "GBR")), FleetMission::Natural);

    let port = at_war(&d, Some(FleetOrder::InPort));
    assert!(fleet(port.world(), "GBR").is_none(), "in port, no station");

    // MF2: a far zone takes weeks; on the way the task force takes no station.
    let w = natural.world();
    let graph = d.seas.as_ref().unwrap();
    let home = port_zones(graph, w, index(w, "GBR"));
    let far = (1..=graph.file.zones.len() as u16)
        .rev()
        .find(|z| !home.contains(z) && *z != nat.zone)
        .unwrap();
    let mut held = at_war(&d, Some(FleetOrder::Control { zone: far }));
    let t = held.world().war.fleet_missions[0].clone();
    assert!(t.sailing.is_some_and(|(z, _)| z == far), "{t:?}");
    assert!(
        fleet(held.world(), "GBR").is_none(),
        "no station on the way"
    );
    let weeks = u64::from(t.sailing.unwrap().1);
    let start = Date::new(1925, 4, 7).to_days();
    held.sim
        .run_until(Date::from_days(start + (weeks * 7 + 7) as i64));
    let f = fleet(held.world(), "GBR").expect("arrived");
    assert_eq!(f.zone, far);
    assert_eq!(f.against, None);

    let mut back = at_war(&d, Some(FleetOrder::InPort));
    back.submit(GameCommand::SetFleetMission {
        tag: "GBR".into(),
        force: 0,
        share: Vec::new(),
        mission: FleetOrder::Natural,
    });
    back.sim.run_until(Date::new(1925, 4, 8));
    assert!(back.world().war.fleet_missions.is_empty());
}

/// The number of ships asked for is the number the task force has, whatever the generations they
/// are of; and two task forces never have the same ship.
#[test]
fn a_task_force_has_the_ships_asked_for() {
    let d = data(true);
    let mut w = d.new_world();
    let mil = d.rules().war.unwrap().0;
    let mut mixed = 0;
    for tag in ["BRA", "GBR", "USA", "ITA", "CHL"] {
        let c = index(&w, tag);
        // The navies of 1925 have one generation of each type: a third of the ships is of the
        // next one, as after some years of building.
        let forces = &mut w.war.countries[usize::from(c)].formations;
        let newer: Vec<_> = forces
            .iter_mut()
            .filter(|f| {
                let t = &mil.types[usize::from(f.unit)];
                t.domain == bf_sim::war::Domain::Sea
                    && usize::from(f.generation) + 1 < t.generations.len()
            })
            .filter_map(|f| {
                let new = f.elements.to_int_floor() / 3;
                let mut g = f.clone();
                g.generation += 1;
                g.elements = Fixed::from_int(new);
                f.elements -= g.elements;
                (new > 0).then_some(g)
            })
            .collect();
        forces.extend(newer);
        for t in mil
            .types
            .iter()
            .filter(|t| t.domain == bf_sim::war::Domain::Sea)
        {
            let of: Vec<u64> = w.war.countries[usize::from(c)]
                .formations
                .iter()
                .filter(|f| mil.types[usize::from(f.unit)].key == t.key)
                .map(|f| f.elements.to_int_floor() as u64)
                .collect();
            let total: u64 = of.iter().sum();
            mixed += usize::from(of.iter().filter(|n| **n > 0).count() > 1);
            for n in 1..=total {
                let force = |id, ships| TaskForce {
                    country: c,
                    id,
                    share: vec![(t.key.clone(), share_for(ships, total))],
                    ..TaskForce::default()
                };
                w.war.fleet_missions = vec![force(1, n), force(2, total - n)];
                let ships = ships_of_forces(&mil, &w, c);
                assert_eq!(ships[0].1[0].1, n, "{tag}: {n} of {of:?} {}", t.key);
                assert_eq!(ships[1].1[0].1, total - n, "{tag}: the rest of {of:?}");
            }
        }
    }
    assert!(mixed > 0, "a type in more than one generation");
}

/// MF1: a task force takes its share; the ships left follow the natural rule. Half the
/// battleships in port, the other half and the rest at the natural station.
#[test]
fn a_task_force_takes_its_share_and_the_rest_stays_natural() {
    let d = data(true);
    let natural = at_war(&d, None);
    let all = fleet(natural.world(), "GBR").unwrap();
    let mut s = at_war(&d, None);
    s.submit(GameCommand::SetFleetMission {
        tag: "GBR".into(),
        force: 1,
        share: vec![("battleship".into(), 500)],
        mission: FleetOrder::InPort,
    });
    s.sim.run_until(Date::new(1925, 4, 21));
    let w = s.world();
    let c = index(w, "GBR");
    let left: Vec<_> = w.war.sea.fleets.iter().filter(|f| f.country == c).collect();
    assert_eq!(left.len(), 1, "the task force in port takes no station");
    assert!(
        left[0].ships < all.ships,
        "{} of {}",
        left[0].ships,
        all.ships
    );
}

/// MF5: Italy's submarines raiding Britain's gateway cut British pairs without surface control,
/// while they are left after the escort.
#[test]
fn submarines_raiding_cut_pairs_without_control() {
    let d = data(true);
    let natural = at_war(&d, None);
    let w = natural.world();
    let gbr = index(w, "GBR");
    let gate = fleet(w, "GBR").unwrap().zone;
    let cut_before = w
        .war
        .sea
        .cut
        .iter()
        .filter(|(a, b)| *a == gbr || *b == gbr)
        .count();
    let mut s = at_war(&d, None);
    s.submit(GameCommand::SetFleetMission {
        tag: "ITA".into(),
        force: 0,
        share: vec![("submarine".into(), 1000)],
        mission: FleetOrder::AttackTrade {
            zone: gate,
            enemy: "GBR".into(),
        },
    });
    s.sim.run_until(Date::new(1925, 6, 2));
    let w = s.world();
    let ita = index(w, "ITA");
    let raider = w
        .war
        .fleet_missions
        .iter()
        .find(|t| t.country == ita)
        .unwrap();
    assert_eq!(raider.mission.zone(), Some(gate));
    let cut_after = w
        .war
        .sea
        .cut
        .iter()
        .filter(|(a, b)| *a == gbr || *b == gbr)
        .count();
    let blockaders: Vec<_> = w
        .war
        .sea
        .blockades
        .iter()
        .filter(|(_, b)| *b == gbr)
        .collect();
    // The boats are left after the British at the gateway, and they cut British pairs that the
    // surface, British there, does not.
    assert!(cut_after > cut_before, "{cut_after} > {cut_before}");
    assert!(blockaders.iter().any(|(a, _)| *a == ita));
    assert!(
        blockaders.iter().all(|(a, _)| *a != gbr),
        "no one blockades itself"
    );
}

/// Off, a mission given is kept and the navy follows the natural rule, as before.
#[test]
fn off_the_natural_rule_holds() {
    let (off, on) = (data(false), data(true));
    let a = at_war(&off, None);
    let b = at_war(&off, Some(FleetOrder::InPort));
    assert!(b.world().war.bombard.is_empty());
    assert_eq!(fleet(a.world(), "GBR"), fleet(b.world(), "GBR"));
    let c = at_war(&on, None);
    assert_eq!(fleet(a.world(), "GBR"), fleet(c.world(), "GBR"));
}

/// MF4: the whole British navy bombarding an Italian coastal state from the zone of its port:
/// once there and holding the zone, its guns join that state's land segments.
#[test]
fn a_bombarding_force_adds_fire_to_the_coast() {
    let d = data(true);
    let natural = at_war(&d, None);
    let w = natural.world();
    let graph = d.seas.as_ref().unwrap();
    let ita = index(w, "ITA");
    let (state, zone) = w
        .econ
        .regions
        .iter()
        .filter(|r| r.market == ita && !r.colony)
        .find_map(|r| graph.ports_of(r.state).first().map(|(z, _)| (r.state, *z)))
        .expect("an Italian port");
    let mut s = at_war(&d, Some(FleetOrder::Bombard { zone, state }));
    s.sim.run_until(Date::new(1925, 7, 7));
    let w = s.world();
    let gbr = index(w, "GBR");
    assert_eq!(w.war.sea.holder(zone), Some(gbr), "Britain holds the zone");
    let fire = w
        .war
        .bombard
        .iter()
        .find(|(c, st, _)| *c == gbr && *st == state)
        .map(|x| x.2)
        .expect("the bombardment");
    assert!(fire.is_positive());
}

/// Every war ends, as a peace leaves the world.
fn peace(s: &mut Session) {
    s.sim.world_mut().war.conflicts.wars.clear();
}

fn weeks_later(s: &mut Session, weeks: i64) {
    let days = s.clock().date.to_days() + weeks * 7;
    s.sim.run_until(Date::from_days(days));
}

/// A zone that takes Britain's navy several weeks to reach.
fn far_zone(d: &GameData) -> u16 {
    let s = at_war(d, None);
    let home = port_zones(d.seas.as_ref().unwrap(), s.world(), index(s.world(), "GBR"));
    let zones = d.seas.as_ref().unwrap().file.zones.len() as u16;
    (1..=zones).rev().find(|z| !home.contains(z)).unwrap()
}

fn force(s: &Session) -> TaskForce {
    s.world().war.fleet_missions[0].clone()
}

/// The peace ends the mission and not the task force: it keeps its ships, sails back to its own
/// gateway for the weeks of the distance, and waits in port.
#[test]
fn a_peace_brings_the_task_force_home() {
    let d = data(true);
    let far = far_zone(&d);
    let mut s = at_war(&d, Some(FleetOrder::Control { zone: far }));
    let out = force(&s);
    let way = out.sailing.expect("on its way").1;
    assert!(way > 2, "the zone is far: {way} weeks");
    weeks_later(&mut s, i64::from(way) + 1);
    assert_eq!((force(&s).at, force(&s).sailing), (Some(far), None));

    peace(&mut s);
    weeks_later(&mut s, 1);
    let t = force(&s);
    assert_eq!(t.share, out.share, "the task force stays as it was formed");
    assert_eq!(t.mission, FleetMission::InPort);
    let (home, left) = t.sailing.expect("sailing home");
    assert_eq!(t.at, None);
    assert_ne!(home, far);
    assert!(left > 2, "the way back takes weeks: {left}");
    assert!(s.world().war.sea.is_empty(), "no station in peace");
    weeks_later(&mut s, i64::from(left) - 1);
    assert_eq!(force(&s).sailing, Some((home, 1)));
    weeks_later(&mut s, 1);
    assert_eq!((force(&s).at, force(&s).sailing), (None, None), "in port");
}

/// Recalled half way, a task force sails back only the weeks it sailed: with those it still had to
/// go they make the whole voyage, which is the way back of one that had arrived.
#[test]
fn a_peace_half_way_brings_it_back_the_way_it_went() {
    let d = data(true);
    let far = far_zone(&d);
    // The weeks it still had to go when the peace came, and those back.
    let recalled = |weeks: i64| {
        let mut s = at_war(&d, Some(FleetOrder::Control { zone: far }));
        weeks_later(&mut s, weeks);
        let ahead = force(&s).sailing.map_or(0, |(_, w)| w);
        peace(&mut s);
        weeks_later(&mut s, 1);
        (ahead, force(&s).sailing.map_or(0, |(_, w)| w))
    };
    let (first, second) = (recalled(1), recalled(2));
    let (_, whole) = recalled(i64::from(first.0) + 2);
    assert!(first.0 > 1 && first.1 > 0, "on its way: {first:?}");
    assert_eq!(second, (first.0 - 1, first.1 + 1));
    assert_eq!(first.0 + first.1, whole);
}

/// What is ordered in peace waits for the war it is ordered for.
#[test]
fn an_order_given_in_peace_waits_for_the_war() {
    let d = data(true);
    let far = far_zone(&d);
    let mut s = at_war(&d, None);
    let wars = s.world().war.conflicts.wars.clone();
    peace(&mut s);
    s.submit(GameCommand::SetFleetMission {
        tag: "GBR".into(),
        force: 1,
        share: whole(&d),
        mission: FleetOrder::Control { zone: far },
    });
    weeks_later(&mut s, 3);
    let t = force(&s);
    assert_eq!(t.mission, FleetMission::Control { zone: far });
    assert_eq!((t.at, t.sailing), (None, None));
    s.sim.world_mut().war.conflicts.wars = wars;
    weeks_later(&mut s, 1);
    assert!(force(&s).sailing.is_some_and(|(z, _)| z == far));
}

/// At war with two enemies, the peace with one ends the missions that name it, and only those.
#[test]
fn a_peace_with_one_enemy_ends_the_missions_against_it() {
    let d = data(true);
    for (order, stays) in [
        (
            FleetOrder::Blockade {
                enemy: "ITA".into(),
            },
            false,
        ),
        (FleetOrder::Control { zone: far_zone(&d) }, true),
    ] {
        let mut s = at_war(&d, Some(order.clone()));
        let before = force(&s).mission;
        let tur = index(s.world(), "TUR");
        let wars = &mut s.sim.world_mut().war.conflicts.wars;
        wars[0].side_b = vec![tur];
        weeks_later(&mut s, 1);
        let now = force(&s).mission;
        let expected = if stays { before } else { FleetMission::InPort };
        assert_eq!(now, expected, "{order:?}");
    }
}

/// Paraguay has no coast: no zone to blockade it at.
#[test]
fn a_country_without_a_coast_has_no_gateway() {
    let d = data(true);
    let mut s = at_war(&d, None);
    let (gbr, pry) = (index(s.world(), "GBR"), index(s.world(), "PRY"));
    s.sim.world_mut().war.conflicts.wars[0].side_b = vec![pry];
    let rules = d.rules();
    let sea = rules.fight.as_deref().unwrap().sea.as_deref().unwrap();
    let v = bf_sim::war::sea::fleet_view(sea, s.world(), gbr, "1925-04-07");
    assert_eq!(v.gateways, vec![(pry, None)]);
}
