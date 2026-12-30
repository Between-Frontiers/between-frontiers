//! What the laws screen reads of a law that takes hold little by little (`laws_view::Holding`):
//! the simulation's own reading, kept until a month turns or a law changes.

use std::path::PathBuf;
use std::sync::Arc;

use bf_client::laws_view::Holding;
use bf_sim::data::GameData;
use bf_sim::rollout::{Rollout, WHOLE};
use laplace_schelling::calendar::Date;

#[test]
fn the_reading_stays_until_the_month_turns_or_the_law_changes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap();
    let mut w = d.new_world();
    let brazil = |w: &bf_sim::game::GameWorld| {
        let mut all = w.countries.iter();
        all.position(|(_, c)| c.tag == "BRA").unwrap()
    };
    let c = brazil(&w);
    let day = |month, day| Date::new(1925, month, day);
    let off = Holding::read(&w, Some(&d.rules()), Some("BRA"), day(1, 5), None);
    assert!(off.is_none(), "read with the switch off");

    d.switches = d.switches.with("laws_take_hold").unwrap();
    let rules = d.rules();
    let p = d.politics.as_deref().unwrap();
    let g = p.group("land_tenure").unwrap();
    let law = |k: &str| p.law(k).unwrap() as u16;
    let (old, reform) = (law("great_estates"), law("land_reform"));
    w.politics.laws[c][g] = Some(reform);
    let mut parts = vec![(old, WHOLE / 4 * 3), (reform, WHOLE / 4)];
    parts.sort_unstable();
    w.rollouts.running = vec![Rollout::new(c as u16, g as u16, reform, parts, day(1, 2))];

    let read = |w: &_, date, last: Option<&Arc<Holding>>| {
        Holding::read(w, Some(&rules), Some("BRA"), date, last).unwrap()
    };
    let first = read(&w, day(1, 5), None);
    let of = |h: &Holding, l: u16| h.readings.iter().find(|r| r.law == l).cloned().unwrap();
    let r = of(&first, reform);
    assert!(r.in_force && r.since == Some(day(1, 2)));
    assert!(r.parts.contains(&(reform, WHOLE / 4)));
    assert!(!of(&first, old).in_force);
    // A law that holds at once has no reading.
    let trade = law("free_trade");
    assert!(first.readings.iter().all(|r| r.law != trade));

    assert!(Arc::ptr_eq(&first, &read(&w, day(1, 31), Some(&first))));
    // The first of the month and the day after, when the laws have moved.
    let turned = read(&w, day(2, 1), Some(&first));
    assert!(!Arc::ptr_eq(&first, &turned));
    assert!(!Arc::ptr_eq(&turned, &read(&w, day(2, 2), Some(&turned))));
    w.politics.laws[c][g] = Some(old);
    let back = read(&w, day(1, 5), Some(&first));
    assert!(of(&back, old).in_force && !of(&back, reform).in_force);
}
