//! DF10-A (switch `basic_training`, `war::instruction`): the recruits are out of the line while
//! they learn, in every country, and in nothing else: the army's men, needs and pay are the same.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::war::Domain;
use bf_sim::war::instruction::{line, standing, standing_men};
use bf_sim::war::state::men;
use bf_sim::war::third::{Call, CallSide, honour_account};
use laplace_schelling::{Date, Fixed};

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.reserve_cohorts = true;
    d.switches.basic_training = on;
    d
}

fn from(d: &GameData, w: GameWorld, date: Date) -> Session {
    Session::new(w, 1925, date, 2, Some(d.rules()))
}

fn start(d: &GameData) -> Session {
    from(d, d.new_world(), Date::new(1925, 1, 1))
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// Of a country: the standing men of the metropole, those learning, the line, the called up.
fn count(d: &GameData, w: &GameWorld, ci: usize) -> (i64, i64, i64, i64) {
    let mil = &d.war.as_ref().unwrap().military;
    let c = &w.war.countries[ci];
    let called = |f: &&bf_sim::war::Formation| f.called_up;
    (
        standing_men(mil, c),
        w.instruction.of(ci).map_or(0, |i| i.men()),
        standing_men(mil, &line(mil, w, ci, c)),
        c.formations
            .iter()
            .filter(called)
            .map(|f| men(mil, f))
            .sum(),
    )
}

/// The mean training of the standing army.
fn training(d: &GameData, w: &GameWorld, ci: usize) -> Fixed {
    let mil = &d.war.as_ref().unwrap().military;
    let list = w.war.countries[ci].formations.iter();
    let (sum, all) = list
        .filter(|f| standing(mil, f))
        .fold((Fixed::ZERO, Fixed::ZERO), |(s, a), f| {
            (s + f.training * f.elements, a + f.elements)
        });
    sum / all
}

/// The first weeks, from the one that knows the men of service age: every country has the same formations, orders, soldiers, workers of the state
/// and payroll either way, and its recruits are the army less the line.
#[test]
fn the_army_is_the_same_but_for_the_line() {
    let (on, off) = (data(true), data(false));
    let (mut a, mut b) = (start(&on), start(&off));
    let day = Date::new(1925, 1, 21);
    a.sim.run_until(day);
    b.sim.run_until(day);
    let (a, b) = (a.world(), b.world());
    assert!(b.instruction.is_empty());
    let mut some = 0;
    for ci in 0..b.war.countries.len() {
        let (x, y) = (&a.war.countries[ci], &b.war.countries[ci]);
        assert_eq!(x, y, "formations, reserve, orders and depot of {ci}");
        let (army, learning, line, _) = count(&on, a, ci);
        assert!((0..=army).contains(&learning), "{learning} of {army}");
        // The line rounds each formation.
        assert!(
            (army - learning - line).abs() <= 20,
            "{army} {learning} {line}"
        );
        some += i32::from(learning > 0);
        if let (Some(m), Some(n)) = (a.econ.markets.get(ci), b.econ.markets.get(ci)) {
            assert_eq!(m.budget.payroll, n.budget.payroll);
            assert_eq!(m.gov_workers, n.gov_workers);
        }
    }
    assert!(some > 20, "in every country with an army: {some}");
    assert_eq!(a.war.soldiers, b.war.soldiers);
    let mil = &on.war.as_ref().unwrap().military;
    for tag in ["FRA", "GBR", "GER", "ITA", "JAP", "POL", "SOV", "USA"] {
        let ci = index(a, tag);
        let (army, learning, _, _) = count(&on, a, ci);
        let share = learning * 1000 / army.max(1);
        println!(
            "{tag}: {learning} of {army}, {share} per mille, {:?} months",
            a.war.reserve.of(ci as u16).map(|r| r.serving_months)
        );
        // The shortest service there is, 20 weeks for all: under a third of the army.
        assert!((20..330).contains(&share), "{tag} {share}");
        // A year's class or two changes far more of the army than seven years' volunteers.
        let conscripts = a.war.reserve.of(ci as u16).unwrap().serving_months > 0;
        assert_eq!(share > 100, conscripts, "{tag} {share}");
    }
    assert!(mil.types.iter().any(|t| t.domain == Domain::Land));
}

/// The growth of January (1927: the size in peace is measured in 1926): off, they lower the training of those who were
/// there; on, they do not, and are out of the line instead. One penalty, never both.
#[test]
fn a_recruit_does_not_lower_the_training_of_the_others() {
    let run = |on: bool| {
        let d = data(on);
        let mut s = start(&d);
        s.sim.run_until(Date::new(1926, 2, 2));
        let mut w = s.world().clone();
        let ci = index(&w, "FRA");
        let share = w.war.countries[ci].peace_share;
        assert!(share.is_positive());
        w.war.countries[ci].peace_share = share.mul_ratio(6, 5);
        let before = (count(&d, &w, ci), training(&d, &w, ci));
        let mut s = from(&d, w, Date::new(1927, 1, 1));
        s.sim.run_until(Date::new(1927, 1, 6));
        let w = s.world();
        let after = (count(&d, w, ci), training(&d, w, ci));
        println!("on {on}: {before:?} -> {after:?}");
        (before, after, w.war.countries[ci].reserve)
    };
    let ((b_on, t_on), (a_on, u_on), r_on) = run(true);
    let ((b_off, t_off), (a_off, u_off), r_off) = run(false);
    assert_eq!((b_on.0, t_on, r_on), (b_off.0, t_off, r_off));
    assert_eq!(a_on.0, a_off.0, "the same army");
    let grown = a_on.0 - b_on.0;
    assert!(grown > b_on.0 / 10, "it grew: {grown}");
    assert!(u_on >= t_on, "on: {u_on:?} of {t_on:?}");
    assert!(u_off < t_off, "off: {u_off:?} of {t_off:?}");
    // The line is no longer than it was: the growth is all in instruction.
    assert!((a_on.2 - b_on.2).abs() < b_on.0 / 50, "{a_on:?} {b_on:?}");
}

/// An order of forces: its men are in instruction, and the formation is not untrained.
#[test]
fn the_men_of_an_order_learn_first() {
    let run = |on: bool| {
        let d = data(on);
        let mut s = start(&d);
        s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
        s.sim.run_until(Date::new(1925, 2, 2));
        let ci = index(s.world(), "FRA");
        let before = count(&d, s.world(), ci);
        s.submit(GameCommand::OrderForces {
            tag: "FRA".into(),
            unit: "infantry".into(),
            elements: 24,
            colonial: false,
        });
        s.sim.run_until(Date::new(1925, 3, 11));
        let w = s.world();
        let raised = w.war.countries[ci].formations.iter().find(|f| f.raised);
        let (n, t) = raised.map_or((Fixed::ZERO, Fixed::ZERO), |f| (f.elements, f.training));
        println!(
            "on {on}: raised {n:?} at {t:?}, {before:?} -> {:?}",
            count(&d, w, ci)
        );
        (before, count(&d, w, ci), n, t)
    };
    let (b_on, a_on, n_on, t_on) = run(true);
    let (_, a_off, n_off, t_off) = run(false);
    assert!(n_on.is_positive());
    assert_eq!((n_on, a_on.0), (n_off, a_off.0), "the same men");
    assert!(t_on > t_off, "{t_on:?} {t_off:?}");
    let came = (n_on * 1000).to_int_round();
    assert!(
        (a_on.1 - b_on.1 - came).abs() < came / 5,
        "{a_on:?} {b_on:?} {came}"
    );
}

/// A call-up and the way back (France, given the reserve the 1925 data lacks): the same men in the army, called up and in the reserve as with the
/// switch off; nobody called up learns; the classes finish and the line fills; in peace they
/// begin again, a week at a time. France has no reserve in the 1925 data: it is given one.
#[test]
fn nobody_is_lost_or_counted_twice() {
    let (on, off) = (data(true), data(false));
    let with_reserve = |d: &GameData| {
        let mut w = d.new_world();
        let ci = index(&w, "FRA");
        w.war.countries[ci].reserve = 400_000;
        from(d, w, Date::new(1925, 1, 1))
    };
    let (mut a, mut b) = (with_reserve(&on), with_reserve(&off));
    let step = |s: &mut Session, call: Option<bool>, to: Date| {
        if let Some(on) = call {
            s.submit(GameCommand::Mobilize {
                tag: "FRA".into(),
                on,
            });
        }
        s.sim.run_until(to);
    };
    for s in [&mut a, &mut b] {
        s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
    }
    let ci = index(a.world(), "FRA");
    let mut seen = Vec::new();
    for (call, to) in [
        (None, Date::new(1925, 2, 3)),
        (Some(true), Date::new(1925, 3, 3)),
        (None, Date::new(1925, 7, 7)),
        (Some(false), Date::new(1925, 7, 21)),
        (None, Date::new(1925, 12, 22)),
    ] {
        step(&mut a, call, to);
        step(&mut b, call, to);
        let (x, y) = (count(&on, a.world(), ci), count(&off, b.world(), ci));
        println!("{to:?}: on {x:?}, off {y:?}");
        assert_eq!((x.0, x.3), (y.0, y.3), "army and called up, {to:?}");
        assert_eq!(y.1, 0);
        assert!((x.0 - x.1 - x.2).abs() <= 20, "learning and line, {to:?}");
        assert_eq!(
            a.world().war.countries[ci].reserve,
            b.world().war.countries[ci].reserve,
            "reserve, {to:?}"
        );
        seen.push(x);
    }
    let [peace, called, long, home, again] = seen[..] else {
        unreachable!()
    };
    assert!(called.3 > 0 && long.3 > 0, "reservists report");
    assert!(called.1 < peace.1, "no new class: {called:?}");
    assert_eq!(long.1, 0, "the classes finished: {long:?}");
    assert_eq!(home.3, 0, "they went home");
    assert!(
        home.1 > 0 && home.1 < peace.1 / 3,
        "a week at a time: {home:?}"
    );
    assert!(
        (again.1 - peace.1).abs() < peace.1 / 20,
        "{again:?} {peace:?}"
    );
}

/// Readiness is of equipment and training: an army full and fully trained is as ready with its
/// recruits out of the line as without the switch, and answers a call the same.
#[test]
fn a_recruit_does_not_lower_the_readiness() {
    let run = |on: bool| {
        let d = data(on);
        let mut s = start(&d);
        s.sim.run_until(Date::new(1925, 1, 21));
        let mut w = s.world().clone();
        let setup = d.war.as_ref().unwrap();
        let mil = &setup.military;
        let rules = setup.crisis.as_ref().unwrap().ai_honour.as_ref().unwrap();
        for c in &mut w.war.countries {
            for f in &mut c.formations {
                let spec = mil.spec(f.unit, f.generation as usize);
                f.training = Fixed::ONE;
                f.equipment = spec
                    .equipment
                    .iter()
                    .map(|(g, q)| (*g, *q * f.elements))
                    .collect();
            }
        }
        ["BEL", "FRA", "GBR", "ITA", "SOV"].map(|tag| {
            let ci = index(&w, tag);
            let call = Call {
                war: u32::MAX,
                party: ci as u16,
                side: CallSide::Defender,
                agreement: 0,
                clause: 0,
                weeks_left: 1,
            };
            let h = honour_account(rules, mil, &w, &call);
            (count(&d, &w, ci).1, h.own, h.readiness)
        })
    };
    for (on, off) in run(true).into_iter().zip(run(false)) {
        println!("on {on:?}, off {off:?}");
        assert!(on.0 > 0 && off.0 == 0);
        assert!(on.1 < off.1, "the line is weaker");
        assert_eq!(off.2, Fixed::ONE);
        assert_eq!(on.2, off.2, "and as ready");
    }
}
