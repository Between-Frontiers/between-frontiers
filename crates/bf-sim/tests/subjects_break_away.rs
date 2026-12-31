//! The subject countries ask to leave too (`Switches::subjects_break_away`,
//! docs/borders.pt-BR.md, "O súdito também pede"): who is a unit, why a dominion never asks, what
//! ends with the bond and what stays.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use bf_sim::borders::independence::{self, Answer, Demand, How, IndependenceSetup, units_of};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Rules, Session, Switches};
use bf_sim::scenario::SubjectKind;
use laplace_schelling::{Date, Fixed};

const DOMINIONS: [&str; 6] = ["AUS", "CAN", "IRL", "NFL", "NZL", "SAF"];
const OTHERS: [&str; 6] = ["BHU", "IRQ", "KUW", "OMA", "RAJ", "TRJ"];

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn rules(subjects: bool) -> Rules {
    data().rules_with(Switches {
        independence: true,
        self_rule_literacy: true,
        subjects_break_away: subjects,
        ..Default::default()
    })
}

fn setup(subjects: bool) -> Arc<IndependenceSetup> {
    rules(subjects).independence.expect("independence rules")
}

fn ix(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// The world of 1925 with `key`'s people all in the movement and its last demand answered.
fn forced(key: &str, answer: Answer) -> GameWorld {
    let mut w = data().new_world();
    let mut units = units_of(&setup(true), &w, &[]);
    let u = units.iter_mut().find(|u| u.key == key).expect(key);
    u.movement.support = 1000;
    u.mobilized = 1000;
    u.demand = Some(Demand {
        since: Date::new(1925, 1, 2),
        answer,
        account: Default::default(),
    });
    w.independence.units = units;
    w
}

/// From January 1st, 1926, to the day `day`.
fn run(w: GameWorld, subjects: bool, day: u8) -> Session {
    let start = Date::new(1926, 1, 1);
    let mut s = Session::new(w, 1925, start, 2, Some(rules(subjects)));
    s.sim.run_until(Date::new(1926, 1, day));
    s
}

#[test]
fn the_subjects_of_1925_with_a_colonial_law_are_units() {
    let w = data().new_world();
    let of = |subjects: bool| -> Vec<String> {
        let units = units_of(&setup(subjects), &w, &[]);
        let mut keys: Vec<String> = (units.iter())
            .filter(|u| independence::country_of(&w, u).is_some())
            .map(|u| u.key.clone())
            .collect();
        keys.sort();
        keys
    };
    assert!(of(false).is_empty(), "off, only colonies");
    let mut expected: Vec<&str> = DOMINIONS.into_iter().chain(OTHERS).collect();
    expected.sort_unstable();
    // Mongolia and Tuva are not here: their overlord has no colonial law.
    assert_eq!(of(true), expected);
    // The colonies are the same units, in the same order, before the subjects.
    let (off, on) = (
        units_of(&setup(false), &w, &[]),
        units_of(&setup(true), &w, &[]),
    );
    assert_eq!(on[..off.len()], off[..]);
}

#[test]
fn a_dominion_never_has_the_cause_and_a_literate_colony_of_the_crown_does() {
    let mut w = data().new_world();
    for r in &mut w.econ.regions {
        r.literacy = Fixed::ONE;
    }
    let s = run(w, true, 4);
    let units = &s.world().independence.units;
    let pressure = |k: &str| {
        units
            .iter()
            .find(|u| u.key == k)
            .expect(k)
            .movement
            .pressure
    };
    for k in DOMINIONS {
        assert_eq!(pressure(k), 0, "{k}");
    }
    for k in OTHERS {
        assert!(pressure(k) > 0, "{k}");
    }
}

#[test]
fn a_subject_weighs_its_people_and_leaves_the_colonies_account_alone() {
    let w = data().new_world();
    let with = |subjects: bool| {
        data()
            .rules_with(Switches {
                independence: true,
                account_by_people: true,
                subjects_break_away: subjects,
                ..Default::default()
            })
            .independence
            .unwrap()
    };
    let (off, on) = (with(false), with(true));
    let stance = independence::stances(&on.rules, &w);
    let account = |s: &IndependenceSetup, key: &str| {
        let mut u = (units_of(s, &w, &[]).into_iter())
            .find(|u| u.key == key)
            .expect(key);
        u.movement.support = 1000;
        u.mobilized = 1000;
        independence::account(s, &w, &u, &stance, Fixed::ZERO).0
    };
    assert_eq!(account(&off, "NGA"), account(&on, "NGA"));
    let raj = account(&on, "RAJ");
    assert_eq!(raj.value, Fixed::ZERO, "a subject pays no colonial tribute");
    assert!(raj.legitimacy > Fixed::ZERO && raj.international > Fixed::ZERO);
}

/// Refused and with its people in the street, the subject breaks the bond; against the same world
/// without the rule, its debts, army, currency and treaties are the same on that day. In the world
/// the player opens (`play`), where there are debts, armies and treaties to keep.
#[test]
fn a_refused_subject_breaks_the_bond_and_keeps_the_rest() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let play = GameData::profile(&root.join("data"), "play").unwrap();
    let mut d = GameData::load_with(&root, &play).unwrap();
    for n in play.split(',').filter(|n| !n.is_empty()) {
        d.switches.switch_on(n).unwrap();
    }
    // The support by community starts at zero in its first January: the forced movement needs the
    // unit's own.
    d.switches.community_support = false;
    let mut run = |subjects: bool| {
        d.switches.subjects_break_away = subjects;
        let rules = d.rules();
        let setup = rules.independence.clone().unwrap();
        let mut w = d.new_world();
        let mut units = units_of(&setup, &w, &[]);
        for u in units.iter_mut().filter(|u| u.key == "RAJ") {
            u.movement.support = 1000;
            u.mobilized = 1000;
            u.demand = Some(Demand {
                since: Date::new(1925, 1, 2),
                answer: Answer::Refused,
                account: Default::default(),
            });
        }
        w.independence.units = units;
        let start = Date::new(1926, 1, 1);
        let mut s = Session::new(w, 1925, start, 2, Some(rules));
        s.sim.run_until(Date::new(1926, 1, 4));
        (s, setup)
    };
    let ((on, setup), (off, _)) = (run(true), run(false));
    let (w, base) = (on.world(), off.world());
    let (raj, gbr) = (ix(w, "RAJ"), ix(w, "GBR"));
    assert_eq!(setup.borders.overlord_of(base, raj), Some(gbr));
    assert_eq!(setup.borders.overlord_of(w, raj), None);
    let left = w.independence.history.last().expect("the Raj left");
    assert_eq!((left.unit.as_str(), left.how), ("RAJ", How::Revolt));
    assert!(w.independence.units.iter().all(|u| u.key != "RAJ"));

    assert!(!base.econ.ledger.debts.is_empty());
    assert_eq!(w.econ.ledger, base.econ.ledger, "debts between governments");
    assert!(!base.treaties.agreements.is_empty());
    assert_eq!(w.treaties.agreements, base.treaties.agreements);
    assert_eq!(w.econ.markets[raj].money, base.econ.markets[raj].money);
    let army = |w: &GameWorld| w.war.countries[raj].formations.clone();
    assert!(!army(base).is_empty());
    assert_eq!(army(w), army(base));
    // No war comes of it, and the old overlord does not recognise it as sovereign.
    assert!(w.war.colonial.is_empty());
    let known = |a: usize, b: usize| w.treaties.recognition.recognises(a as u16, b as u16);
    assert!(!known(gbr, raj) && known(raj, gbr) && known(ix(w, "USA"), raj));
}

#[test]
fn the_answers_change_the_bond() {
    let by = |answer: Answer| {
        let mut w = forced("IRQ", Answer::Pending);
        w.independence.answers = vec![("IRQ".into(), answer)];
        run(w, true, 4)
    };
    let borders = &setup(true).borders;
    let s = by(Answer::Independence);
    let w = s.world();
    let (irq, gbr) = (ix(w, "IRQ"), ix(w, "GBR"));
    assert_eq!(borders.overlord_of(w, irq), None);
    assert!(w.treaties.recognition.recognises(gbr as u16, irq as u16));
    assert_eq!(w.independence.history[0].how, How::Agreement);

    let s = by(Answer::Dominion);
    let w = s.world();
    let bond = borders.subject_of(w, irq).expect("still under the crown");
    assert_eq!(bond.kind, SubjectKind::Dominion);
    assert_eq!(usize::from(bond.overlord), gbr);
    assert_eq!(w.independence.history[0].how, How::Dominion);
}

/// A colony let go as a dominion is born with that bond, and so does not ask again as a subject.
#[test]
fn a_colony_made_a_dominion_does_not_ask_again() {
    let mut w = forced("NGA", Answer::Pending);
    w.independence.answers = vec![("NGA".into(), Answer::Dominion)];
    let s = run(w, true, 5);
    let w = s.world();
    let nga = ix(w, "NGA");
    let bond = (setup(true).borders.subject_of(w, nga).cloned()).expect("under the crown");
    assert_eq!(bond.kind, SubjectKind::Dominion, "{:?}", w.borders.refused);
    assert_eq!(usize::from(bond.overlord), ix(w, "GBR"));
}
