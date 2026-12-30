//! Factories side by side (switch `plant_scale`, off; docs/economy.pt-BR.md, "O polo industrial").

use std::collections::BTreeMap;
use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::plant_scale::{FULL, PlantScale, covers};
use bf_sim::econ::{level_tfp, plant_tfp};
use bf_sim::game::{GameWorld, Session};
use bf_sim::save_format::{WORLD_MAGIC, decode_world, encode_world};
use laplace_schelling::Date;
use laplace_schelling::Fixed;
use laplace_schelling::hash::hash_of;

fn data(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

/// The version of the saves without the factories that count.
const BEFORE: u32 = 128;

fn factors(w: &GameWorld) -> Vec<Vec<Fixed>> {
    (w.econ.regions.iter())
        .map(|r| r.plant_scale.clone())
        .collect()
}

/// Off, nothing is kept. On, no factor until the count begins; then, by the levels at work, each
/// country's factories make what they made, a cluster more than a plant alone, and nothing but
/// factories changes.
#[test]
fn the_start_keeps_each_countrys_output() {
    let d = data("plant_scale");
    let (off, on) = (data("").new_world(), d.new_world());
    assert!(off.plant_scale.is_empty() && !on.plant_scale.is_empty());
    assert_eq!(off.econ, on.econ);
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(on, 1925, start, 2, Some(d.rules()));
    let from = d.plant_scale.count_from;
    assert!(from > start && from.day == 1, "{from:?}");
    // The rule runs every month before it too: it still waits.
    s.sim.run_until(from);
    assert!(s.world().plant_scale.levels.is_empty());
    assert!(factors(s.world()).iter().all(Vec::is_empty));
    // The levels at work the count begins with: those of that morning.
    let work = |r: &bf_sim::econ::state::Region| -> BTreeMap<u16, f64> {
        let mut by = BTreeMap::new();
        for p in &r.plants {
            *by.entry(p.kind).or_default() +=
                p.levels as f64 * (p.staffing * p.utilization).to_f64_lossy();
        }
        by
    };
    let before: Vec<_> = s.world().econ.regions.iter().map(work).collect();
    s.sim.run_until(Date::new(from.year, from.month, 2));
    let w = s.world();
    let mut sums: BTreeMap<(u16, bool, u16), (f64, f64)> = BTreeMap::new();
    let (mut least, mut most, mut idle) = (f64::MAX, 0.0f64, 0.0);
    for (r, work) in w.econ.regions.iter().zip(&before) {
        for (kind, n) in work {
            let factor = r.plant_scale.get(usize::from(*kind));
            let factor = factor.map_or(1.0, |x| x.to_f64_lossy());
            let b = &d.catalogue.buildings[usize::from(*kind)];
            if !covers(b) {
                assert_eq!(factor, 1.0, "{}", b.key);
                continue;
            }
            idle += r.levels_of(*kind) as f64 - n;
            (least, most) = (least.min(factor), most.max(factor));
            let sum = sums.entry((r.market, r.colony, *kind)).or_default();
            sum.0 += n;
            sum.1 += n * factor;
        }
        let m = &w.econ.markets[usize::from(r.market)];
        for p in &r.plants {
            let b = &d.catalogue.buildings[usize::from(p.kind)];
            let factor = r.plant_scale.get(usize::from(p.kind));
            assert_eq!(
                plant_tfp(r, m, b),
                factor.map_or(level_tfp(r, m, b), |f| level_tfp(r, m, b) * *f)
            );
        }
    }
    assert!(idle > 0.0, "the count has to begin below every level");
    for (who, (levels, made)) in sums {
        assert!(
            levels == 0.0 || (made / levels - 1.0).abs() < 0.002,
            "{who:?}: {made} {levels}"
        );
    }
    assert!(least < 0.98 && most > 1.02, "{least} {most}");
}

/// A campaign saved before the count begins goes on as it would have.
#[test]
fn a_save_from_before_the_count_still_waits() {
    let d = data("plant_scale");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 1, 20));
    let mut back = Session::load(&s.save("test", "").unwrap(), 2, Some(d.rules())).unwrap();
    assert!(back.world().plant_scale.levels.is_empty());
    let from = d.plant_scale.count_from;
    for x in [&mut s, &mut back] {
        x.sim.run_until(Date::new(from.year, from.month, 3));
    }
    assert!(!s.world().plant_scale.levels.is_empty());
    assert_eq!(hash_of(back.world()), hash_of(s.world()));
}

/// A save of before the rule moves no factory on the day it opens with it, nor when the count
/// begins; from there a state that grows gains, and one that empties loses.
#[test]
fn a_campaign_under_way_starts_level() {
    let d = data("plant_scale");
    let start = Date::new(1925, 1, 1);
    let mut old = Session::new(data("").new_world(), 1925, start, 2, Some(data("").rules()));
    old.sim.run_until(Date::new(1925, 2, 10));
    // The version before lacks the three lists, empty here: a zero each.
    let mut bytes = encode_world(old.world(), None).unwrap();
    assert_eq!(bytes.split_off(bytes.len() - 3), [0; 3]);
    let at = WORLD_MAGIC.len();
    bytes[at..at + 4].copy_from_slice(&BEFORE.to_le_bytes());
    let level = |w: &GameWorld| factors(w).iter().flatten().all(|f| *f == Fixed::ONE);
    let opened = decode_world(&bytes).unwrap();
    // By hash: the save leaves out what the first week works out again.
    assert_eq!(hash_of(&opened), hash_of(old.world()));
    let mut s = Session::new(opened, 1925, Date::new(1925, 2, 10), 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 2, 11));
    assert!(level(s.world()));
    s.sim.run_until(Date::new(1925, 3, 2));
    let w = s.world();
    assert!(!w.plant_scale.is_empty() && level(w));
    let kind = d.catalogue.building("steel_mill").unwrap() as u16;
    let at = |w: &GameWorld, n: std::ops::Range<i64>| {
        (w.econ.regions.iter())
            .position(|r| n.contains(&r.levels_of(kind)))
            .expect("a state with that many steel mills")
    };
    let (small, big) = (at(w, 1..3), at(w, 5..10_000));
    let mut econ = w.econ.clone();
    econ.regions[small].plant_mut(kind).levels = 30;
    econ.regions[small].plant_mut(kind).staffing = Fixed::ONE;
    econ.regions[small].plant_mut(kind).utilization = Fixed::ONE;
    econ.regions[big].plants.retain(|p| p.kind != kind);
    let read = |ri: usize| {
        (w.plant_scale)
            .reading(&d.catalogue, &econ, ri, kind, 5)
            .unwrap()
    };
    let (grown, emptied) = (read(small), read(big));
    assert!(grown.factor == 1.0 && emptied.factor == 1.0);
    assert!(grown.coming > 0.09 && grown.coming < 0.128, "{grown:?}");
    assert_eq!(
        grown.with_more, grown.coming,
        "past {FULL} levels one more adds nothing"
    );
    assert!(emptied.coming < -0.03 && emptied.with_more > emptied.coming);
    let farm = d.catalogue.buildings.iter().position(|b| b.farm.is_some());
    let farm = farm.unwrap() as u16;
    assert!((w.plant_scale.reading(&d.catalogue, &econ, small, farm, 1)).is_none());
    assert!((PlantScale::default().reading(&d.catalogue, &econ, small, kind, 1)).is_none());
}

/// The save keeps the levels that count, and the regions get their factors back.
#[test]
fn a_save_keeps_the_factories_that_count() {
    let d = data("plant_scale");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 9, 2));
    let w = s.world();
    let back = decode_world(&encode_world(w, None).unwrap()).unwrap();
    assert_eq!(back.plant_scale, w.plant_scale);
    assert_eq!(hash_of(&back), hash_of(w));
    assert_eq!(factors(&back), factors(w));
    assert_ne!(w.plant_scale, d.new_world().plant_scale);
}
