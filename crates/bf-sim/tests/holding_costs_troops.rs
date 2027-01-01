//! Holding costs troops (`Switches::holding_costs_troops`, docs/borders.pt-BR.md, "Segurar
//! custa"): the men that hold a people in the street, to a metropole tired of war.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::borders::independence::{IndependenceSetup, Unit, troops, units_of};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Rules, Session, Switches};
use bf_sim::treaty::Proposal;
use bf_sim::war::colonial::Colonial;
use bf_sim::war::crisis::War;
use bf_sim::war::memory::{PeaceMemory, at_peace};
use bf_sim::war::support::Support;
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn rules(hold: bool, memory: bool) -> Rules {
    data().rules_with(Switches {
        independence: true,
        subjects_break_away: true,
        war: true,
        war_memory: true,
        peace_memory: memory,
        holding_costs_troops: hold,
        ..Default::default()
    })
}

fn setup() -> IndependenceSetup {
    IndependenceSetup::clone(&rules(true, true).independence.unwrap())
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// The world of 1925 with its units, a tenth of the people of each in the street.
fn world() -> GameWorld {
    let mut w = data().new_world();
    w.independence.units = units_of(&setup(), &w, &[]);
    for u in &mut w.independence.units {
        u.mobilized = 100;
    }
    w
}

/// `country` left a war against Germany on the first day of 1925 with `support` of its people.
fn peace(w: &mut GameWorld, country: &str, support: i32) {
    let p = PeaceMemory {
        country: ix(w, country),
        against: ix(w, "GER"),
        until: Date::new(1925, 1, 1),
        support,
        weeks: 313,
        killed_per_million: 12_000,
    };
    w.war_memory.peaces.get_or_insert_default().push(p);
}

fn unit(w: &GameWorld, key: &str) -> Unit {
    let units = &w.independence.units;
    units.iter().find(|u| u.key == key).expect(key).clone()
}

fn cost(w: &GameWorld, key: &str, year: i32) -> Fixed {
    troops(&setup(), w, &unit(w, key), year)
}

#[test]
fn without_a_war_or_without_people_in_the_street_it_costs_nothing() {
    let mut w = world();
    for u in w.independence.units.clone() {
        assert_eq!(cost(&w, &u.key, 1925), Fixed::ZERO, "{}", u.key);
    }
    peace(&mut w, "GBR", 375);
    assert!(cost(&w, "RAJ", 1925) > Fixed::ZERO);
    assert_eq!(cost(&w, "IDN", 1925), Fixed::ZERO, "another metropole's");
    for u in &mut w.independence.units {
        u.mobilized = 0;
    }
    assert_eq!(cost(&w, "RAJ", 1925), Fixed::ZERO);
}

#[test]
fn it_grows_with_the_street_and_the_tiredness_and_fades_in_twenty_years() {
    let mut w = world();
    peace(&mut w, "GBR", 375);
    let at = |w: &GameWorld, y: i32| cost(w, "RAJ", y).to_f64_lossy();
    let whole = at(&w, 1925);
    assert!((at(&w, 1935) / whole - 0.5).abs() < 0.05);
    assert_eq!(at(&w, 1945), 0.0);
    for u in &mut w.independence.units {
        u.mobilized = 200;
    }
    assert!((at(&w, 1925) / whole - 2.0).abs() < 0.05);
    // Past the mark of the revolt no more men are asked.
    for u in &mut w.independence.units {
        u.mobilized = 900;
    }
    assert!((at(&w, 1925) / whole - 2.0).abs() < 0.05);
    w.war_memory.peaces = None;
    peace(&mut w, "GBR", 1000);
    assert_eq!(at(&w, 1925), 0.0, "a war its people still wanted");
}

#[test]
fn a_metropole_without_an_army_does_not_hold_for_nothing() {
    let mut w = world();
    peace(&mut w, "GBR", 375);
    let gbr = usize::from(ix(&w, "GBR"));
    w.war.countries[gbr].formations.clear();
    w.econ.markets[gbr].levers.military = Some(0);
    assert!(cost(&w, "RAJ", 1925) > Fixed::ZERO);
}

#[test]
fn a_peace_with_who_broke_away_does_not_tire() {
    let mut w = world();
    peace(&mut w, "GBR", 375);
    peace(&mut w, "NLD", 375);
    w.war_memory.apart = vec![(ix(&w, "GBR"), ix(&w, "GER"))];
    assert_eq!(cost(&w, "RAJ", 1925), Fixed::ZERO);
    // A third country that fought it is as tired as of any other war.
    assert!(cost(&w, "IDN", 1925) > Fixed::ZERO);
}

/// A metropole signs the peace of a war between states with a colonial war still open, and that of
/// the colony a year later: it stays as tired as the first peace left it.
#[test]
fn a_colonial_war_left_open_does_not_erase_the_tiredness_of_the_first_peace() {
    let mut w = world();
    let (gbr, ger, colony) = (ix(&w, "GBR"), ix(&w, "GER"), ix(&w, "TUR"));
    let war = |id: u32, enemy: u16| War {
        id,
        side_a: vec![gbr],
        side_b: vec![enemy],
        crisis: 0,
        demand: Proposal {
            side_a: vec!["GBR".into()],
            side_b: Vec::new(),
            clauses: Vec::new(),
            term_years: None,
            notice_years: 0,
        },
        since: (1919, 1, 1),
    };
    w.war_memory.peaces = Some(Vec::new());
    w.war.colonial = vec![Colonial {
        war: 2,
        owner: gbr,
        colony,
        ..Default::default()
    }];
    let support = |value: i32| Support {
        country: gbr,
        value,
        groups: Vec::new(),
        weeks: 313,
        killed_before: 0,
        basic_before: Fixed::ZERO,
        momentum: Fixed::ZERO,
        terms: Default::default(),
        countdown: None,
        fallen: None,
        asked: 0,
    };
    w.war.fighting.support = vec![support(375)];
    let still = |c: u16| c == gbr || c == colony;
    at_peace(&mut w, &[war(1, ger)], &still, Date::new(1925, 1, 1));
    let first = cost(&w, "RAJ", 1926);
    assert!(first > Fixed::ZERO, "the peace between states is kept");
    w.war.fighting.support = vec![support(900)];
    at_peace(&mut w, &[war(2, colony)], &|_| false, Date::new(1926, 1, 1));
    w.war.colonial.clear();
    assert_eq!(cost(&w, "RAJ", 1926), first);
}

/// The world's hash and the account of British India on January 4th, 1926.
fn january(hold: bool, memory: bool, tired: bool) -> (String, Fixed) {
    let mut w = world();
    if tired {
        peace(&mut w, "GBR", 375);
    }
    // Enough of its people in the movement to ask on the day of the measure.
    for u in &mut w.independence.units {
        u.movement.support = 700;
    }
    let start = Date::new(1926, 1, 1);
    let mut s = Session::new(w, 1925, start, 2, Some(rules(hold, memory)));
    s.sim.run_until(Date::new(1926, 1, 4));
    let u = unit(s.world(), "RAJ");
    let cost = u.demand.map_or(Fixed::ZERO, |d| d.account.troops);
    (format!("{:?}", s.state_hash()), cost)
}

#[test]
fn without_the_memory_of_the_peace_the_world_is_the_same() {
    let (on, off) = (january(true, false, false), january(false, false, false));
    assert_eq!(on, off);
    // The same call with a peace to remember does change the account.
    assert!(january(true, true, true).1 > Fixed::ZERO);
    assert_eq!(january(false, true, true).1, Fixed::ZERO);
}
