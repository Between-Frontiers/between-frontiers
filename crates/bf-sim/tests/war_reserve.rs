//! The trained reserve by cohort (item 9, switch `reserve_cohorts`, off): the 1925 reserve split
//! into cohorts sums to the same men, each country's reserve is the sum of its cohorts every
//! week, and a January moves a class in and the old ones out. The ignored test prints France's
//! reserve by cohort in 1925, 1935 and 1939 and what it could mobilize, against the 1939
//! conference figures (measured, not a target: docs/war.pt-BR.md, "Reserva por coorte").

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::war::Formation;
use bf_sim::war::catalogue::Domain;
use bf_sim::war::contingents::{Contingent, CountryContingents, Stand, Stock};
use laplace_schelling::{Date, Fixed};

fn load() -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.forces = true;
    d.switches.reserve_cohorts = true;
    d
}

fn session(d: &GameData) -> Session {
    Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    )
}

#[test]
fn the_reserve_is_the_sum_of_its_cohorts() {
    // The same week with the switch off: the reserve of 1925, unsplit.
    let mut off = load();
    off.switches.reserve_cohorts = false;
    let mut o = session(&off);
    o.sim.run_until(Date::new(1925, 1, 9));
    let before: Vec<u64> = o.world().war.countries.iter().map(|c| c.reserve).collect();
    assert!(o.world().war.reserve.is_empty());
    let d = load();
    let mut s = session(&d);
    s.sim.run_until(Date::new(1925, 1, 9));
    let w = s.world();
    assert!(!w.war.reserve.is_empty(), "the switch is on and no reserve");
    for r in &w.war.reserve.countries {
        let i = usize::from(r.country);
        assert_eq!(
            r.men(),
            before[i],
            "country {i}: the 1925 split changed the men"
        );
        assert_eq!(w.war.countries[i].reserve, r.men());
    }
    // GBR has a reserve in the 1925 data (Territorial Army and Army Reserve) and no
    // conscription: 15 cohorts (the design value) and no class comes in.
    let gbr = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "GBR")
        .unwrap();
    let r = w.war.reserve.of(gbr as u16).unwrap();
    assert_eq!(r.service_months, 0);
    assert_eq!(r.cohorts.len(), 15);
    let gbr_1925 = r.cohorts.clone();
    // France has no reserve row in the 1925 data (a dependency, docs/war.pt-BR.md): it starts
    // empty and fills class by class.
    let fra = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "FRA")
        .unwrap();
    let r = w.war.reserve.of(fra as u16).unwrap();
    assert_eq!(r.service_months, 18);
    assert_eq!(r.men(), 0);
    s.sim.run_until(Date::new(1926, 1, 15));
    let w = s.world();
    for r in &w.war.reserve.countries {
        assert_eq!(w.war.countries[usize::from(r.country)].reserve, r.men());
    }
    // January 1926: France's class of 1925 came in; GBR's oldest cohort left and the rest
    // lost training.
    let r = w.war.reserve.of(fra as u16).unwrap();
    assert_eq!(r.cohorts.len(), 1);
    assert_eq!(r.cohorts[0].year, 1925);
    assert!(r.cohorts[0].men > 0);
    let r = w.war.reserve.of(gbr as u16).unwrap();
    assert_eq!(r.cohorts.len(), 14);
    assert!(
        r.cohorts
            .iter()
            .all(|c| c.year > gbr_1925.last().unwrap().year)
    );
    assert!(r.cohorts[0].training < gbr_1925[0].training);
}

/// A longer service keeps more men under arms in peace, a year at a time (the classes it keeps
/// stay on); the command is kept within its bounds.
#[test]
fn a_longer_service_grows_the_peace_army_a_year_at_a_time() {
    let d = load();
    let mil = d.war.as_ref().unwrap().military.clone();
    let land = |s: &Session, tag: &str| -> (i64, u16, u16) {
        let w = s.world();
        let ci = w.countries.iter().position(|(_, c)| c.tag == tag).unwrap();
        let men = w.war.countries[ci]
            .formations
            .iter()
            .filter(|f| {
                mil.types[f.unit as usize].domain == Domain::Land && !f.colonial && !f.called_up
            })
            .map(|f| bf_sim::war::state::men(&mil, f))
            .sum();
        let r = w.war.reserve.of(ci as u16).unwrap();
        (men, r.service_months, r.serving_months)
    };
    let mut a = session(&d);
    let mut b = session(&d);
    a.sim.run_until(Date::new(1926, 3, 1));
    b.sim.run_until(Date::new(1926, 3, 1));
    b.submit(GameCommand::SetServiceMonths {
        tag: "FRA".into(),
        months: 99,
    });
    let mut ratios = Vec::new();
    for year in [1927, 1928] {
        a.sim.run_until(Date::new(year, 2, 1));
        b.sim.run_until(Date::new(year, 2, 1));
        let (men_a, _, _) = land(&a, "FRA");
        let (men_b, months, serving) = land(&b, "FRA");
        assert_eq!(months, 36, "the command is kept within 6 and 36");
        println!(
            "FRA land under arms, February {year}: 18 months {men_a}, 36 by law ({serving} in effect) {men_b}"
        );
        ratios.push(men_b as f64 / men_a as f64);
    }
    // 30 months in effect after a year, 36 after two.
    assert!((ratios[0] - 30.0 / 18.0).abs() < 0.1, "{ratios:?}");
    assert!((ratios[1] - 2.0).abs() < 0.1, "{ratios:?}");
}

#[test]
#[ignore = "15 years; run in the slot"]
fn france_by_cohort_1925_to_1939() {
    let d = load();
    let mil = d.war.as_ref().unwrap().military.clone();
    let mut s = session(&d);
    for year in [1925, 1935, 1939] {
        s.sim.run_until(Date::new(year, 2, 1));
        let w = s.world();
        for tag in ["FRA", "GER", "ITA", "POL", "SOV"] {
            let Some(ci) = w.countries.iter().position(|(_, c)| c.tag == tag) else {
                continue;
            };
            let c = &w.war.countries[ci];
            let under_arms: f64 = c
                .formations
                .iter()
                .filter(|f| mil.types[f.unit as usize].domain == Domain::Land && !f.colonial)
                .map(|f| bf_sim::war::state::men(&mil, f) as f64)
                .sum();
            let Some(r) = w.war.reserve.of(ci as u16) else {
                continue;
            };
            println!(
                "{year} {tag}: service {} months | reserve {} in {} cohorts | land under arms {:.0} | mobilizable {:.0}",
                r.service_months,
                r.men(),
                r.cohorts.len(),
                under_arms,
                under_arms + r.men() as f64
            );
            if tag == "FRA" {
                for k in &r.cohorts {
                    println!(
                        "  FRA cohort {}: {} men, training {:.3}",
                        k.year,
                        k.men,
                        k.training.to_f64_lossy()
                    );
                }
            }
        }
    }
}

/// RV4, a peace of six years: the reserve of 1925 is the same in all; the Territorial Army keeps
/// its size and the British regulars their five classes, Germany has none, and the countries of
/// conscription read as with the switch off the first January.
#[test]
fn the_volunteers_renew_their_reserve() {
    let mut off = load();
    let mut on = load();
    on.switches.volunteer_reserve = true;
    // With the class of a conscript army bounded by the law, as in the rd1 profile: the law of a
    // volunteer army takes few men, and that does not bound the regulars whose contract ends.
    off.switches.call_up_from_all = true;
    on.switches.call_up_from_all = true;
    let (mut o, mut s) = (session(&off), session(&on));
    let index = |s: &Session, tag: &str| {
        let mut all = s.world().countries.iter();
        all.position(|(_, c)| c.tag == tag).unwrap()
    };
    let reserves = |s: &Session| -> Vec<u64> {
        let w = s.world();
        for c in &w.war.reserve.countries {
            let part = w.part_time.of(c.country).map_or(0, |p| p.men);
            assert_eq!(
                w.war.countries[usize::from(c.country)].reserve,
                c.men() + part
            );
        }
        w.war.countries.iter().map(|c| c.reserve).collect()
    };
    o.sim.run_until(Date::new(1925, 1, 9));
    s.sim.run_until(Date::new(1925, 1, 9));
    assert_eq!(reserves(&o), reserves(&s));
    assert!(o.world().part_time.is_empty());
    let part = |s: &Session, tag: &str| s.world().part_time.of(index(s, tag) as u16).unwrap().men;
    let regulars = |s: &Session, tag: &str| {
        let r = s.world().war.reserve.of(index(s, tag) as u16).unwrap();
        (r.cohorts.len(), r.men())
    };
    assert_eq!(part(&s, "GBR"), 187_419);
    assert_eq!(regulars(&s, "GBR"), (5, 92_000));
    assert_eq!(part(&s, "USA"), 160_784);
    assert_eq!(part(&s, "CAN"), 34_085);
    o.sim.run_until(Date::new(1926, 1, 15));
    s.sim.run_until(Date::new(1926, 1, 15));
    let rows = ["GBR", "USA", "GER", "NZL", "CAN"].map(|t| index(&s, t));
    for (ci, (a, b)) in reserves(&o).into_iter().zip(reserves(&s)).enumerate() {
        assert!(rows.contains(&ci) || a == b, "country {ci}: {a} and {b}");
    }
    let mut classes = Vec::new();
    for year in 1926..=1931 {
        s.sim.run_until(Date::new(year, 1, 15));
        reserves(&s);
        let r = s.world().war.reserve.of(index(&s, "GBR") as u16).unwrap();
        assert_eq!(r.cohorts[0].year, year - 1);
        let ci = index(&s, "GBR");
        let mil = &on.war.as_ref().unwrap().military;
        let regular: i64 = (s.world().war.countries[ci].formations.iter())
            .filter(|f| {
                let land = mil.types[f.unit as usize].domain == Domain::Land;
                land && !f.colonial && !f.called_up && !f.raised
            })
            .map(|f| bf_sim::war::state::men(mil, f))
            .sum();
        // A seventh of the army, up to what it grew in the week the class left.
        let (class, seventh) = (r.cohorts[0].men as f64, regular as f64 / 7.0);
        assert!(
            (class / seventh - 1.0).abs() < 0.02,
            "{year}: {class} of {seventh}"
        );
        classes.push(r.cohorts[0].men);
        assert_eq!(part(&s, "GBR"), 187_419, "{year}");
        assert_eq!(part(&s, "USA"), 160_784, "{year}");
        assert_eq!(part(&s, "CAN"), 34_085, "{year}");
        assert_eq!(regulars(&s, "GER"), (0, 0), "{year}");
    }
    assert_eq!(regulars(&s, "GBR"), (5, classes[1..].iter().sum()));
    let bytes = bf_sim::save_format::encode_world(s.world(), None).unwrap();
    let back = bf_sim::save_format::decode_world(&bytes).unwrap();
    assert_eq!(back.part_time, s.world().part_time);
}

/// `disbanded_to_cohorts`: men of an ordered formation, disbanded by the player. On, the reserve
/// grows by them the week after, at the training they had, in the youngest class; a formation of
/// 1925 leaves it as it was. Off, they are in no cohort and the week after they are gone.
#[test]
fn the_men_disbanded_reach_the_reserve() {
    const MEN: u64 = 20_000;
    // The reserve of `tag` before and the week after `elements` of a formation are disbanded.
    let run = |on: bool, volunteers: bool, tag: &str, raised: bool, contingent: bool| {
        let mut d = load();
        d.switches.disbanded_to_cohorts = on;
        d.switches.volunteer_reserve = volunteers;
        let mil = d.war.as_ref().unwrap().military.clone();
        let mut w = session(&d);
        w.sim.run_until(Date::new(1925, 3, 9));
        let mut world = w.world().clone();
        let ci = (world.countries.iter())
            .position(|(_, c)| c.tag == tag)
            .unwrap();
        // Half trained, on an unarmed kit: the test is of the men.
        world.war.countries[ci].formations.push(Formation {
            unit: mil.unit("infantry").unwrap(),
            generation: 0,
            elements: Fixed::from_int(20),
            colonial: false,
            called_up: false,
            equipment: Vec::new(),
            training: Fixed::from_ratio(1, 2),
            raised,
            refit: Vec::new(),
        });
        let formation = world.war.countries[ci].formations.len() as u16 - 1;
        if contingent {
            let stock = Stock::of(world.war.countries[ci].formations.last().unwrap());
            let mut cc = CountryContingents::new(ci as u16);
            cc.list.push(Contingent {
                id: 900,
                name: None,
                parts: vec![(stock, Fixed::from_int(20))],
                full: Fixed::from_int(20),
                theatre: 0,
                stand: Stand::Idle,
                transit: 0,
                from: None,
                cohesion: Fixed::ONE,
                march: None,
                pinned: false,
            });
            world.contingents.countries = vec![cc];
        }
        let start = world.war.reserve.of(ci as u16).unwrap().clone();
        let part = world.part_time.of(ci as u16).copied();
        let mut s = Session::new(world, 1925, Date::new(1925, 3, 9), 2, Some(d.rules()));
        s.submit(if contingent {
            GameCommand::DisbandContingents {
                tag: tag.into(),
                contingents: vec![900],
            }
        } else {
            GameCommand::DisbandForces {
                tag: tag.into(),
                formation: formation.into(),
                elements: 20,
            }
        });
        s.sim.run_until(Date::new(1925, 3, 24));
        let w = s.world();
        assert!(w.discharged.is_empty(), "the week takes them");
        let end = w.war.reserve.of(ci as u16).unwrap().clone();
        let after = w.part_time.of(ci as u16).copied();
        let sum = end.men() + after.map_or(0, |p| p.men);
        assert_eq!(w.war.countries[ci].reserve, sum);
        ((start, part), (end, after))
    };
    let ((a, _), (b, _)) = run(true, false, "GBR", true, false);
    assert_eq!(b.men(), a.men() + MEN);
    assert_eq!(b.cohorts[0].men, a.cohorts[0].men + MEN);
    let (was, joined) = (a.cohorts[0].men as i64, MEN as i64);
    let mean = (a.cohorts[0].training * was + Fixed::from_ratio(1, 2) * joined)
        / Fixed::from_int(was + joined);
    assert_eq!(b.cohorts[0].training, mean);
    assert_eq!(b.cohorts[1..], a.cohorts[1..]);
    let by_formation = b;
    let (_, (b, _)) = run(true, false, "GBR", true, true);
    assert_eq!(b, by_formation, "by contingent, the same");
    let ((a, _), (b, _)) = run(false, false, "GBR", true, false);
    assert_eq!(b, a, "off, they are lost");
    let ((a, _), (b, _)) = run(true, false, "GBR", false, false);
    assert_eq!(b, a, "an army of 1925 leaves no reservist");
    // The volunteers: the National Guard is whole, and no regular of the United States owes a
    // reserve; the British join the regulars.
    let ((a, p), (b, q)) = run(true, true, "USA", true, false);
    assert_eq!((b, q), (a, p));
    let ((a, p), (b, q)) = run(true, true, "GBR", true, false);
    assert_eq!(q, p);
    assert_eq!(b.men(), a.men() + MEN);
}
