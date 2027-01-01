//! A war wakes the colonies (`Switches::war_wakes_colonies`, docs/borders.pt-BR.md, "A guerra
//! acorda a colônia"): each part of the push alone, and nothing without a cause.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::borders::independence::{How, Push, Record, Unit, push, units_of};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Rules, Session, Switches};
use bf_sim::treaty::Proposal;
use bf_sim::war::crisis::War;
use bf_sim::war::memory::Memory;
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn rules(wake: bool) -> Rules {
    data().rules_with(Switches {
        independence: true,
        self_rule_literacy: true,
        subjects_break_away: true,
        war_wakes_colonies: wake,
        ..Default::default()
    })
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// The world of 1925 with its units.
fn world() -> GameWorld {
    let mut w = data().new_world();
    w.independence.units = units_of(&rules(true).independence.unwrap(), &w, &[]);
    w
}

fn unit<'a>(w: &'a GameWorld, key: &str) -> &'a Unit {
    let units = &w.independence.units;
    units.iter().find(|u| u.key == key).expect(key)
}

fn push_on(w: &GameWorld, key: &str) -> Push {
    let setup = rules(true).independence.unwrap();
    push(&setup, w, unit(w, key), 1926)
}

/// War 1, of `a` against `b`.
fn war(a: u16, b: u16) -> War {
    War {
        id: 1,
        side_a: vec![a],
        side_b: vec![b],
        crisis: 1,
        demand: Proposal {
            side_a: Vec::new(),
            side_b: Vec::new(),
            clauses: Vec::new(),
            term_years: None,
            notice_years: 0,
        },
        since: (1925, 9, 1),
    }
}

/// The world on January 4th, 1926.
fn january(w: GameWorld, wake: bool) -> Session {
    let start = Date::new(1926, 1, 1);
    let mut s = Session::new(w, 1925, start, 2, Some(rules(wake)));
    s.sim.run_until(Date::new(1926, 1, 4));
    s
}

/// Every overlord remembers a whole occupation.
fn spent(mut w: GameWorld) -> GameWorld {
    let ger = ix(&w, "GER");
    let mut owners: Vec<u16> = w.independence.units.iter().map(|u| u.owner).collect();
    owners.sort_unstable();
    owners.dedup();
    w.war_memory.pairs = owners
        .into_iter()
        .map(|country| Memory {
            country,
            against: ger,
            losses: 400_000,
            occupation: 1_000_000,
        })
        .collect();
    w
}

#[test]
fn a_quiet_world_pushes_no_one_and_the_rule_changes_nothing() {
    let w = world();
    for u in &w.independence.units {
        assert_eq!(push_on(&w, &u.key), Push::default(), "{}", u.key);
    }
    let (on, off) = (january(w.clone(), true), january(w, false));
    assert_eq!(
        on.world().independence.units,
        off.world().independence.units
    );
}

#[test]
fn a_spent_metropole_wakes_the_units_with_a_cause_only() {
    let w = spent(world());
    assert_eq!(push_on(&w, "IDN").spent, 1000);
    let (on, off) = (january(w.clone(), true), january(w, false));
    let (mut woken, mut still) = (0, 0);
    for (a, b) in (on.world().independence.units.iter()).zip(&off.world().independence.units) {
        assert_eq!((&a.key, a.owner), (&b.key, b.owner));
        let more = a.movement.support - b.movement.support;
        if b.movement.pressure > 0 {
            assert_eq!(more, 25, "{}", a.key);
            woken += 1;
        } else {
            assert_eq!(more, 0, "{}", a.key);
            still += 1;
        }
    }
    assert!(woken > 0 && still >= 6, "{woken} woken, {still} not");
}

#[test]
fn a_dominion_is_not_woken_even_when_all_its_people_read() {
    let mut w = spent(world());
    for r in &mut w.econ.regions {
        r.literacy = Fixed::ONE;
    }
    let s = january(w, true);
    for k in ["AUS", "CAN", "IRL", "NFL", "NZL", "SAF"] {
        assert_eq!(unit(s.world(), k).movement.support, 0, "{k}");
    }
    assert!(unit(s.world(), "RAJ").movement.support >= 25);
}

#[test]
fn the_unit_remembers_its_own_occupation() {
    let mut w = world();
    let jap = ix(&w, "JAP");
    let mut held: Vec<(u32, u16)> = unit(&w, "IDN").regions.iter().map(|&r| (r, jap)).collect();
    held.sort_unstable();
    w.war.fighting.control = held;
    let nld = ix(&w, "NLD");
    // Land in the hands of a country at peace with the metropole is not under an enemy.
    assert_eq!(unit(january(w.clone(), true).world(), "IDN").seized, 0);
    w.war.conflicts.wars.push(war(jap, nld));
    let mut s = january(w, true);
    assert_eq!(unit(s.world(), "IDN").seized, 1000);
    // The land comes back: the memory stays and fades by the half-life of the movement.
    s.sim.world_mut().war.fighting.control.clear();
    s.sim.world_mut().war.conflicts.wars.clear();
    s.sim.run_until(Date::new(1927, 1, 4));
    let seized = unit(s.world(), "IDN").seized;
    assert!((980..1000).contains(&seized), "{seized}");
    assert_eq!(push_on(s.world(), "IDN").spent, seized);
}

#[test]
fn the_promise_is_the_reserve_called_up_in_a_war_between_states() {
    let mut w = world();
    let (gbr, ger) = (ix(&w, "GBR"), ix(&w, "GER"));
    let c = &mut w.war.countries[usize::from(gbr)];
    assert!(!c.formations.is_empty());
    for f in &mut c.formations {
        f.called_up = true;
    }
    c.reserve = 0;
    assert_eq!(push_on(&w, "NGA").promise, 0, "in peace");
    w.war.conflicts.wars.push(war(gbr, ger));
    assert_eq!(push_on(&w, "NGA").promise, 500);
    assert_eq!(push_on(&w, "NGA").spent, 0);
    assert_eq!(push_on(&w, "IDN").promise, 0, "another metropole's");
}

#[test]
fn the_example_stays_in_its_theatre_and_lasts_ten_years() {
    let mut w = world();
    let idn = unit(&w, "IDN").regions.clone();
    for ri in idn {
        w.econ.regions[ri as usize].colony = false;
    }
    let setup = rules(true).independence.unwrap();
    w.independence.units = units_of(&setup, &w, &[]);
    let nld = ix(&w, "NLD");
    let mut at = |year: i32, how: How| {
        w.independence.history = vec![Record {
            date: Date::new(year, 1, 2),
            unit: "IDN".into(),
            owner: nld,
            how,
        }];
        (push_on(&w, "VNM").example, push_on(&w, "NGA").example)
    };
    let (near, far) = at(1925, How::Revolt);
    assert!(near > 0 && near < 300, "{near}");
    assert_eq!(far, 0);
    assert_eq!(at(1916, How::Agreement).0, near);
    assert_eq!(at(1915, How::Agreement).0, 0);
    // A colony let go as a dominion still has its bond.
    assert_eq!(at(1925, How::Dominion).0, 0);
}

/// The land its own rebels hold and the dead of a colonial war push no colony.
#[test]
fn the_metropoles_memory_of_its_own_colony_does_not_count() {
    let mut w = world();
    let (nld, ger) = (ix(&w, "NLD"), ix(&w, "GER"));
    let memory = Memory {
        country: nld,
        against: ger,
        losses: 400_000,
        occupation: 1_000_000,
    };
    w.war_memory.pairs = vec![memory];
    assert_eq!(push_on(&w, "IDN").spent, 1000);
    // The same memory, against a country that broke away from the metropole; Britain, that fought
    // it too, remembers it as any other war.
    let gbr = ix(&w, "GBR");
    w.war_memory.pairs.insert(
        0,
        Memory {
            country: gbr,
            ..memory
        },
    );
    w.war_memory.apart = vec![(nld, ger)];
    assert_eq!(push_on(&w, "IDN").spent, 0);
    assert_eq!(push_on(&w, "NGA").spent, 1000);
}
