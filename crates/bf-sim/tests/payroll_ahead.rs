//! The payroll ahead (`econ::payroll`): the reading against what the world then did, and against
//! the week's own sums.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::levers::Levers;
use bf_sim::econ::monthly::market_wages;
use bf_sim::econ::{payroll, prof, public};
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use laplace_schelling::hash::hash_of;

fn start(payroll: Option<[u16; 2]>) -> Session {
    let d = GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let day = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, day, 2, Some(d.rules()));
    s.submit(GameCommand::SetPayroll {
        tag: "BRA".into(),
        per_mille: payroll,
    });
    until(&mut s, Date::new(1925, 2, 3));
    s
}

fn until(s: &mut Session, day: Date) {
    while s.clock().date < day {
        s.sim.step();
    }
}

fn brazil(s: &Session) -> usize {
    let world = s.sim.world();
    let mut all = world.countries.iter();
    all.position(|(_, c)| c.tag == "BRA").unwrap()
}

fn read(s: &Session, ci: usize, levers: &Levers, months: &[u16]) -> Vec<payroll::Ahead> {
    let econ = &s.sim.world().econ;
    let wage = market_wages(econ, false)[ci];
    payroll::ahead(econ, ci, levers, wage, Fixed::ONE, months)
}

/// Within `mille` per thousand of each other.
fn close(what: &str, told: i64, was: i64, mille: i64) {
    println!("{what}: told {told}, was {was}");
    assert!(
        (told - was).abs() * 1000 <= was.abs() * mille,
        "{what}: told {told}, was {was}"
    );
}

/// Hiring under the rule, hiring to a larger payroll and shrinking to a smaller one: the people
/// told for one, three and twelve months are the ones the world then has. What the reading holds
/// still (births, migration) is the tolerance.
#[test]
fn the_world_does_what_the_reading_told() {
    for (name, lever) in [
        ("rule", None),
        ("more", Some([24, 8])),
        ("fewer", Some([5, 1])),
    ] {
        let mut s = start(lever);
        let ci = brazil(&s);
        let levers = s.sim.world().econ.markets[ci].levers;
        assert_eq!(levers.payroll, lever);
        let told = read(&s, ci, &levers, &[0, 1, 3, 12]);
        for (a, day) in told.iter().zip([
            Date::new(1925, 2, 3),
            Date::new(1925, 3, 3),
            Date::new(1925, 5, 3),
            Date::new(1926, 2, 3),
        ]) {
            until(&mut s, day);
            let now = read(&s, ci, &levers, &[0])[0];
            let room = if a.months == 0 {
                0
            } else {
                5 + i64::from(a.months) * 3
            };
            let at = format!("{name}, month {}", a.months);
            close(&format!("{at}, servants"), a.servants, now.servants, room);
            close(&format!("{at}, clergy"), a.clergy, now.clergy, room);
        }
        match name {
            "more" => assert!(told[3].servants > told[0].servants),
            "fewer" => assert!(told[3].servants < told[0].servants),
            _ => {}
        }
    }
}

/// The money told for today is what the next week pays, soldiers added.
#[test]
fn the_week_pays_what_the_reading_told() {
    let mut s = start(None);
    let ci = brazil(&s);
    let mut weeks = 0;
    for _ in 0..14 {
        let econ = &s.sim.world().econ;
        let m = &econ.markets[ci];
        let (before, share) = (m.budget.payroll, public::pay_share(m));
        let a = read(&s, ci, &m.levers, &[0])[0];
        // The soldiers' weight against the servants', at the same pay.
        let men = |p: usize| -> i64 {
            let here = econ.regions.iter().filter(|r| usize::from(r.market) == ci);
            here.map(|r| r.pops[p].size).sum()
        };
        let weight = |p: usize| bf_sim::econ::WAGE_WEIGHT[p].raw() * men(p);
        let state = weight(prof::CIVIL_SERVANT) + weight(prof::CLERGY);
        let all = i128::from(state + weight(prof::SOLDIER));
        let told = (i128::from(a.paid.raw()) * all / i128::from(state)) as i64;
        assert!(a.paid <= a.full && (share == Fixed::ONE) == (a.paid == a.full));
        s.sim.step();
        let after = s.sim.world().econ.markets[ci].budget.payroll;
        if after != before {
            weeks += 1;
            close("week's pay", told, after.raw(), 20);
        }
    }
    assert!(weeks >= 1, "no week paid");
}

/// Asking what another payroll would do leaves the world as it was, and a lever not taken yet can
/// be asked about.
#[test]
fn a_question_is_not_an_order() {
    let s = start(None);
    let ci = brazil(&s);
    let hash = hash_of(s.sim.world());
    let mut asked = s.sim.world().econ.markets[ci].levers;
    let rule = read(&s, ci, &asked, &[0, 12]);
    asked.payroll = Some([4, 5]);
    asked.public_pay = Some(1400);
    let less = read(&s, ci, &asked, &[0, 12]);
    assert_eq!(less[0].servants, rule[0].servants);
    assert!(less[0].full > rule[0].full, "dearer servants");
    assert!(less[1].servants < rule[1].servants);
    assert!(less[1].collects < less[0].collects);
    assert_eq!(hash_of(s.sim.world()), hash);
}

/// What the screen keeps answers as the world's own reading, soldiers included, and says how many
/// servants are missing for every tax.
#[test]
fn the_kept_payroll_answers_alone() {
    let s = start(Some([5, 1]));
    let ci = brazil(&s);
    let econ = &s.sim.world().econ;
    let levers = econ.markets[ci].levers;
    let wage = market_wages(econ, false)[ci];
    let kept = payroll::Payroll::read(econ, ci, wage, Fixed::ONE).unwrap();
    let months = [0, 1, 3, 12, 120];
    let told = kept.ahead(&levers, &months);
    assert_eq!(told, read(&s, ci, &levers, &months));
    let here = econ.regions.iter().filter(|r| usize::from(r.market) == ci);
    let soldiers: i64 = here.map(|r| r.pops[prof::SOLDIER].size).sum();
    assert_eq!(kept.soldiers.iter().sum::<i64>(), soldiers);
    let last = told.last().unwrap();
    assert!(last.missing > 0 && last.collects < Fixed::ONE, "{last:?}");
    assert!(kept.target(5) < kept.needed() && last.servants >= kept.target(5));
    // Twice as good at it, half as many are enough.
    let better = payroll::Payroll::read(econ, ci, wage, Fixed::from_int(2)).unwrap();
    assert!((better.needed() * 2 - kept.needed()).abs() <= 2 * econ.regions.len() as i64);
}
