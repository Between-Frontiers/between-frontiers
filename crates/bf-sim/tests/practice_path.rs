//! The path of the practices (switch `practice_path`, docs/research.pt-BR.md, "Caminho da
//! prática") on the real scenario of 1925.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::demography::education::ENROLS;
use bf_sim::game::{GameWorld, Session};
use bf_sim::research::{Practice, Stage, TechTree};
use bf_sim::save_format::{decode_world, encode_world};
use laplace_schelling::{Date, Fixed};

const START: Date = Date::new(1925, 1, 1);
/// The day after the first month of research (the 22nd).
const FIRST: Date = Date::new(1925, 1, 23);

fn load(switches: &str) -> Result<GameData, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).map_err(|e| e.to_string())
}

fn on() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load("schooling,practice_path").unwrap())
}

fn off() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load("schooling").unwrap())
}

fn tree() -> &'static TechTree {
    on().tree.as_deref().unwrap()
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

fn run(data: &GameData, w: &GameWorld, from: Date, until: Date) -> GameWorld {
    let mut s = Session::new(w.clone(), 1925, from, 2, Some(data.rules()));
    s.sim.run_until(until);
    s.world().clone()
}

fn practices() -> impl Iterator<Item = usize> {
    (0..tree().techs.len()).filter(|&t| tree().is_practice(t))
}

fn no_prototype(w: &GameWorld) {
    for stages in &w.research.stage {
        assert!(practices().all(|t| stages[t] != Stage::Prototype));
    }
}

#[test]
fn it_needs_the_schooling_and_off_there_are_no_practices() {
    let Err(why) = load("practice_path") else {
        panic!("loaded without the schooling");
    };
    assert!(why.contains("needs schooling"), "{why}");
    assert!(!off().tree.as_deref().unwrap().has_practices());
    assert_eq!(practices().count(), 15);
    let schools: Vec<&str> = (tree().techs.iter())
        .filter(|t| t.practice.and_then(Practice::cuts).is_some())
        .map(|t| t.key.as_str())
        .collect();
    // Not the university yet: its simulated enrolment runs ahead of history (technologies.ron).
    assert_eq!(schools, ["mass_schooling"]);
}

#[test]
fn a_practice_skips_the_prototype_and_a_product_does_not() {
    assert_eq!(Stage::Science.next(true), Some(Stage::Industrial));
    assert_eq!(Stage::Science.next(false), Some(Stage::Prototype));
    let t = tree().tech("supermarket").unwrap();
    assert_eq!(tree().stage_key(t, Stage::Industrial), "innovation");
    let radio = tree().tech("radio").unwrap();
    assert_eq!(tree().stage_key(radio, Stage::Industrial), "industrial");
}

/// An old prototype goes back to the idea, with the part of the longer way it had done, and doing
/// it again changes nothing.
#[test]
fn the_old_prototype_is_read_once() {
    let tech = &tree().techs[tree().tech("water_chlorination").unwrap()];
    // Six years of history and three of the prototype: half of the six left are 3 of 9.
    let once = tech.without_prototype(Stage::Prototype, Fixed::from_ratio(1, 2));
    assert_eq!(once.0, Stage::Science);
    assert!((once.1 - Fixed::from_ratio(2, 3)).abs() < Fixed::from_ratio(1, 500));
    assert_eq!(tech.without_prototype(once.0, once.1), once);
    let radio = &tree().techs[tree().tech("radio").unwrap()];
    let kept = (Stage::Prototype, Fixed::from_ratio(1, 2));
    assert_eq!(radio.without_prototype(kept.0, kept.1), kept);
}

#[test]
fn the_school_is_read_from_the_enrolment_and_never_goes_back() {
    let cuts = Practice::PrimarySchool.cuts().unwrap();
    assert_eq!(cuts.read(Stage::Science, 2_499).0, Stage::Science);
    assert_eq!(
        cuts.read(Stage::Science, 2_500),
        (Stage::Industrial, Fixed::ZERO)
    );
    let half = cuts.read(Stage::Science, 5_250);
    assert_eq!(half, (Stage::Industrial, Fixed::from_ratio(1, 2)));
    assert_eq!(cuts.read(Stage::Science, 8_000).0, Stage::Diffused);
    assert_eq!(cuts.read(Stage::Industrial, 1_000).0, Stage::Industrial);
    assert_eq!(cuts.read(Stage::Diffused, 1_000).0, Stage::Diffused);

    let w = on().new_world();
    let t = tree().tech("mass_schooling").unwrap();
    let stage = |tag: &str| w.research.stage[index(&w, tag)][t];
    // 61.9 % of the Mexican children are at school, 28.9 % of the Brazilian.
    assert_eq!(stage("MEX"), Stage::Industrial);
    assert_eq!(stage("BRA"), Stage::Industrial);
    // Under 80 % in the data, but diffused in 1925 already.
    assert_eq!(stage("GER"), Stage::Diffused);
}

/// Switching the path on moves nobody's productivity on the first month: today and 1925 are counted
/// the same way, before the first school year is in the world and after it. What a school year does
/// to the enrolment is real, and counts.
#[test]
fn nobody_gains_or_loses_on_the_first_months() {
    let school = &tree().techs[tree().tech("mass_schooling").unwrap()];
    let cuts = Practice::PrimarySchool.cuts().unwrap();
    let gain = i64::from(school.productivity.iter().map(|p| p.1).max().unwrap());
    let (mut w, mut before) = (on().new_world(), off().new_world());
    let mut from = START;
    for until in [FIRST, Date::new(1925, 2, 23)] {
        w = run(on(), &w, from, until);
        before = run(off(), &before, from, until);
        from = until;
        no_prototype(&w);
        let read = !w.education.regions.is_empty();
        assert_eq!(
            read,
            until != FIRST,
            "the first school year comes after the research"
        );
        for (c, (_, country)) in w.countries.iter().enumerate() {
            let opened = (school.enrolment_1925.iter()).find(|(t, _)| *t == country.tag);
            let moved = opened
                .filter(|_| read)
                .map_or(0, |&(_, e)| (primary(&w, c) - i64::from(e)).abs());
            // The gain per mille over the way between the cuts, and two for the rounding.
            let most = 2 + gain * moved / i64::from(cuts.diffused - cuts.innovation);
            let (now, was) = (
                &w.econ.markets[c].tech_tfp,
                &before.econ.markets[c].tech_tfp,
            );
            for (a, b) in now.iter().zip(was) {
                assert!(
                    (*a - *b).abs() <= Fixed::from_ratio(most, 1000),
                    "{until:?} {}: {a:?} {b:?}, enrolment moved {moved}",
                    country.tag
                );
            }
        }
    }
}

/// Primary enrolment outside the colonies, per ten thousand of the ages.
fn primary(w: &GameWorld, c: usize) -> i64 {
    let (mut pupils, mut children) = (0, 0);
    for (r, _) in
        (w.econ.regions.iter().enumerate()).filter(|(_, r)| usize::from(r.market) == c && !r.colony)
    {
        let ages = &w.demography.ages[r];
        pupils += w.education.regions[r].pupils(ages)[0];
        children += ENROLS[0].clone().map(|g| ages[g].max(0)).sum::<i64>();
    }
    pupils * 10_000 / children.max(1)
}

/// The hospitals take the chlorination to people: with nobody served it goes at a quarter of the
/// pace, never at none.
#[test]
fn the_service_sets_the_pace() {
    let t = tree().tech("water_chlorination").unwrap();
    let hospital = on().catalogue.building("hospital").unwrap() as u16;
    let base = on().new_world();
    let c = index(&base, "MEX");
    let moved = |levels: Option<i64>| {
        let mut w = base.clone();
        for r in w
            .econ
            .regions
            .iter_mut()
            .filter(|r| usize::from(r.market) == c)
        {
            for p in r.plants.iter_mut().filter(|p| p.kind == hospital) {
                p.levels = levels.unwrap_or(p.levels * 100);
            }
        }
        let start = w.research.progress[c][t];
        let w = run(on(), &w, START, FIRST);
        assert_eq!(w.research.stage[c][t], Stage::Science);
        w.research.progress[c][t] - start
    };
    let (none, many) = (moved(Some(0)), moved(None));
    assert!(none > Fixed::ZERO && many > none * 2, "{none:?} {many:?}");
}

/// A campaign from before the switch opens with it: the prototypes are read in the first month, and
/// a save of the result goes on the same.
#[test]
fn an_old_campaign_opens_with_the_path() {
    let old = run(off(), &off().new_world(), START, FIRST);
    let w = run(on(), &old, FIRST, Date::new(1925, 2, 23));
    no_prototype(&w);
    assert!(practices().all(|t| w.research.firsts[t][Stage::Prototype as usize] == 0));
    let back = decode_world(&encode_world(&w, None).unwrap()).unwrap();
    assert_eq!(back.research, w.research);
    let end = Date::new(1925, 3, 23);
    let from = Date::new(1925, 2, 23);
    assert_eq!(
        run(on(), &back, from, end).research,
        run(on(), &w, from, end).research
    );
}

/// The screens give what is taught three stages with the switch off too, where the simulation still
/// makes a prototype of it: the way shown only goes forward, and a product is shown as it is.
#[test]
fn off_the_screens_still_show_three_stages() {
    let tree = off().tree.as_deref().unwrap();
    assert!(!tree.has_practices());
    let part = |p: i64| Fixed::from_ratio(p, 10);
    for (t, tech) in tree.techs.iter().enumerate() {
        assert_eq!(tech.taught, self::tree().is_practice(t), "{}", tech.key);
        if !tech.taught {
            let as_it_is = (Stage::Prototype, part(4));
            assert_eq!(tech.shown(as_it_is.0, as_it_is.1), as_it_is);
            assert_eq!(tree.stage_key(t, Stage::Prototype), "prototype");
            continue;
        }
        let way: Vec<Fixed> = [Stage::Science, Stage::Prototype]
            .into_iter()
            .flat_map(|s| (0..10).map(move |p| (s, part(p))))
            .map(|(s, p)| {
                let (stage, done) = tech.shown(s, p);
                assert_eq!(stage, Stage::Science, "{}", tech.key);
                done
            })
            .collect();
        assert!(way.is_sorted() && way[0] < way[19], "{}: {way:?}", tech.key);
        assert!(way[19] < Fixed::ONE, "{}: {way:?}", tech.key);
        assert_eq!(tree.stage_key(t, Stage::Prototype), "science");
        assert_eq!(tree.stage_key(t, Stage::Industrial), "innovation");
    }
}
