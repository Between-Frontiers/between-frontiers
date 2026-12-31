//! Schooling of 1925 (`data/scenario/1925/education.ron`, from Lee and Lee 2016): the data are
//! whole, and the start the simulation grows from the enrolment of 1865–1925 lands near the
//! attainment Lee and Lee give for 1925 (`cargo test -p bf-sim --test education_1925 --
//! --nocapture` prints the table).

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::demography::AGE_GROUPS;
use bf_sim::demography::education::initial;
use bf_sim::game::Session;
use laplace_schelling::calendar::Date;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A pyramid of 1925's poorer world: each group 8 % smaller than the one below.
fn pyramid() -> [i64; AGE_GROUPS] {
    let mut a = [0i64; AGE_GROUPS];
    let mut n = 1_000_000i64;
    for g in a.iter_mut() {
        *g = n;
        n = n * 92 / 100;
    }
    a
}

#[test]
fn units_are_whole_and_the_grown_start_meets_lee_and_lee() {
    let data = GameData::load(&root()).unwrap();
    let file = data.education_1925.as_ref().expect("education.ron");
    let campaign = data
        .literacy_campaign
        .as_ref()
        .expect("literacy_campaign.ron");
    assert!(campaign.yearly() > 0 && campaign.years > 0);
    assert_eq!((file.first_year, file.step), (1865, 5));
    let tags: Vec<&str> = data
        .countries
        .countries
        .iter()
        .map(|c| c.tag.as_str())
        .collect();
    let ages = pyramid();
    let (mut sum, mut n) = (0.0, 0);
    println!(
        "unit             schooled 15–64: grown / Lee and Lee (primary, secondary, tertiary %)"
    );
    for u in &file.units {
        assert!(tags.contains(&u.tag.as_str()), "{} not a country", u.tag);
        assert_eq!(u.enrolment.len(), 13, "{}", u.tag);
        for &(p, s, t) in &u.enrolment {
            for v in [p, s, t] {
                assert!((0.0..=100.0).contains(&v), "{} {v}", u.tag);
            }
        }
        let path = file.path(&u.tag, u.colonies).unwrap();
        // Literacy only sets those who read without school; Lee and Lee count them unschooled.
        let (_, lp, ls, lh) = u.attainment_15_64;
        let per = |v: f32| (f64::from(v) * 100.0).round() as u32;
        let attained = [per(lp + ls + lh), per(ls + lh), per(lh)];
        let raw = initial(&ages, &path, None, 0);
        let s = initial(&ages, &path, Some(attained), 0);
        let young_ahead = |x: &bf_sim::demography::education::Schooling| {
            let at = |g: usize| x.levels[g][1..].iter().map(|&v| u32::from(v)).sum::<u32>();
            at(3) >= at(12)
        };
        assert!(
            young_ahead(&s) || !young_ahead(&raw),
            "{}: gradient kept",
            u.tag
        );
        let people = s.people(&ages);
        let (mut adults, mut by) = (0i64, [0i64; 3]);
        for row in &people[3..=12] {
            adults += row.iter().sum::<i64>();
            for k in 0..3 {
                by[k] += row[k + 2];
            }
        }
        let grown: Vec<f64> = by
            .iter()
            .map(|&v| v as f64 * 100.0 / adults as f64)
            .collect();
        let lee = [f64::from(lp), f64::from(ls), f64::from(lh)];
        let schooled_grown: f64 = grown.iter().sum();
        let schooled_lee: f64 = lee.iter().sum();
        sum += (schooled_grown - schooled_lee).abs();
        n += 1;
        if [
            "USA", "GBR", "FRA", "GER", "ITA", "JAP", "RAJ", "CHN", "BRA", "SOV",
        ]
        .contains(&u.tag.as_str())
            && !u.colonies
        {
            println!(
                "{:4} {:9} {:5.1} {:5.1} {:5.1} / {:5.1} {:5.1} {:5.1}",
                u.tag,
                if u.colonies { "colonies" } else { "metropole" },
                grown[0],
                grown[1],
                grown[2],
                lee[0],
                lee[1],
                lee[2]
            );
        }
    }
    let mean = sum / f64::from(n);
    println!("mean absolute gap in the schooled share of 15–64: {mean:.1} points over {n} units");
    assert!(mean < 1.0, "{mean}");
}

/// A unit without a line starts its schooling from nothing, whatever its literacy: Ireland and
/// Greenland did, whose population the series does not give for 1925.
#[test]
fn every_unit_with_people_has_a_line() {
    let data = GameData::load(&root()).unwrap();
    let file = data.education_1925.as_ref().expect("education.ron");
    let has = |tag: &str, colonies: bool| {
        file.units
            .iter()
            .any(|u| u.colonies == colonies && u.tag == tag)
    };
    let mut missing = Vec::new();
    for c in &data.countries.countries {
        if !has(&c.tag, false) {
            missing.push(format!("{} metropole", c.tag));
        }
        if c.colonies.as_ref().is_some_and(|k| k.population > 0) && !has(&c.tag, true) {
            missing.push(format!("{} colonies", c.tag));
        }
    }
    assert!(missing.is_empty(), "no schooling of 1925 for {missing:?}");
}

/// The literacy asked is reached, with Lee and Lee's attainment and without it, in the metropole of
/// each of the countries where it came out lower, and nobody enters or leaves the schooled for it.
#[test]
fn matching_the_attainment_leaves_the_literacy_of_the_start() {
    let data = GameData::load(&root()).unwrap();
    let file = data.education_1925.as_ref().unwrap();
    let ages = pyramid();
    for tag in ["GBR", "GER", "SWE", "AUS"] {
        let u = (file.units.iter())
            .find(|u| u.tag == tag && !u.colonies)
            .unwrap();
        let path = file.path(tag, false).unwrap();
        let (_, p, s, t) = u.attainment_15_64;
        let per = |v: f32| (f64::from(v) * 100.0).round() as u32;
        let attained = [per(p + s + t), per(s + t), per(t)];
        let of = |a| f64::from(initial(&ages, &path, a, 9_680).literacy(&ages)) / 100.0;
        let (raw, matched) = (of(None), of(Some(attained)));
        println!("{tag}: literacy asked 96.8, enrolment alone {raw:.1}, matched {matched:.1}");
        let schooled = |x: u32| {
            let s = initial(&ages, &path, Some(attained), x);
            (s.levels.iter())
                .map(|g| g[1..].to_vec())
                .collect::<Vec<_>>()
        };
        assert!(
            schooled(0) == schooled(9_680),
            "{tag}: the schooled do not move"
        );
        assert!((raw - 96.8).abs() < 1.0, "{tag} {raw}");
        assert!((matched - 96.8).abs() < 1.0, "{tag} {matched}");
    }
}

/// Share of the adults who read, per cent, by country: metropole and colonies.
fn literacy_by_country(s: &Session) -> Vec<[Option<f64>; 2]> {
    let w = s.sim.world();
    let mut sums = vec![[(0.0, 0.0); 2]; w.econ.markets.len()];
    for (r, ages) in w.econ.regions.iter().zip(&w.demography.ages) {
        let adults = ages[3..].iter().sum::<i64>() as f64;
        let (n, reads) = &mut sums[usize::from(r.market)][usize::from(r.colony)];
        *n += adults;
        *reads += adults * r.literacy.raw() as f64 / 10.0;
    }
    sums.iter()
        .map(|c| c.map(|(n, reads)| (n > 0.0).then(|| reads / n)))
        .collect()
}

/// Units whose literacy still moves more than five points the day the schooling is born, all up:
/// in Lee and Lee more of the adults went to school than read in 1925's data, and everyone schooled
/// reads. Which source is right is a question of calibration. One that leaves the list is a gain;
/// one that enters it is not.
const KNOWN: [&str; 16] = [
    "POR colonies",
    "ITA colonies",
    "YUG metropole",
    "AND metropole",
    "GUA metropole",
    "HON metropole",
    "SAL metropole",
    "NIC metropole",
    "DOM metropole",
    "MGL metropole",
    "TUV metropole",
    "BHU metropole",
    "ETH metropole",
    "LBR metropole",
    "SAF metropole",
    "AUS colonies",
];

/// The schooling is grown to the literacy the economy starts with, so the day it is born no unit
/// forgets to read. One learns only where the schooled alone are more than those who read, and by
/// more than five points only if it is of [`KNOWN`].
#[test]
fn the_start_keeps_each_country_s_literacy() {
    let play = GameData::profile(&root().join("data"), "play").unwrap();
    let data = GameData::load_with(&root(), &play).unwrap();
    let mut s = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    let by_state = |s: &Session| -> Vec<i64> {
        let regions = &s.sim.world().econ.regions;
        regions.iter().map(|r| r.literacy.raw()).collect()
    };
    let mut before = literacy_by_country(&s);
    let mut states = by_state(&s);
    while s.sim.world().education.regions.is_empty() {
        assert!(s.clock().date < Date::new(1925, 3, 1), "never born");
        before = literacy_by_country(&s);
        states = by_state(&s);
        s.sim.step();
    }
    let born = s.clock().date;
    while s.clock().date < Date::new(1925, 2, 16) {
        s.sim.step();
    }
    let after = literacy_by_country(&s);
    println!("born {born:?}; literacy of the adults, eve -> 16 February 1925");
    let mut far = Vec::new();
    for (((_, c), b), a) in s.sim.world().countries.iter().zip(&before).zip(&after) {
        for (part, (b, a)) in ["metropole", "colonies"].iter().zip(b.iter().zip(a)) {
            let (Some(b), Some(a)) = (b, a) else { continue };
            println!("all {} {part} {b:.2} {a:.2}", c.tag);
            assert!(a - b > -0.1, "{} {part} forgets: {b:.2} -> {a:.2}", c.tag);
            if a - b > 5.0 {
                let unit = format!("{} {part}", c.tag);
                println!("{unit} {b:.1} -> {a:.1}");
                if !KNOWN.contains(&unit.as_str()) {
                    far.push(format!("{unit} {b:.1} -> {a:.1}"));
                }
            }
        }
    }
    assert!(far.is_empty(), "{far:?}");
    let schools = &s.sim.world().education.regions;
    for (i, (b, a)) in states.iter().zip(by_state(&s)).enumerate() {
        let adults: i64 = s.sim.world().demography.ages[i][3..].iter().sum();
        if adults == 0 {
            // Nobody to read: the schooling of an empty state says zero.
            println!("state {i} has no adults: {b} -> {a}");
            continue;
        }
        // In thousandths, one of them from rounding.
        assert!(
            a >= b - 1,
            "state {i} ({adults} adults) forgets: {b} -> {a}"
        );
        let unschooled_read = schools[i].levels.iter().any(|g| g[0] > 0);
        assert!(
            a <= b + 1 || !unschooled_read,
            "state {i} learns with readers out of school to spare: {b} -> {a}"
        );
    }
}
