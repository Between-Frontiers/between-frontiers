//! The lens of works on the map of a campaign: a click on a state puts a work in the queue, a
//! short right click takes it out, and a state that refuses the building gets nothing.

#[path = "common/build_case.rs"]
mod build_case;
mod common;
#[path = "common/pick_case.rs"]
mod pick_case;

use bf_sim::data::GameData;
use build_case::*;
use common::layout::{app, root};
use egui::PointerButton;
use pick_case::*;

#[test]
fn a_click_adds_a_work_and_a_right_click_takes_it_out() {
    GameData::open_with_profile("play");
    let s = played(&root(), "BRA", 0);
    let user = std::env::temp_dir().join(format!("bf-build-clicks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    let view = choose(&mut h, None);
    let kind = split_kind(&mut h, &view);
    let view = choose(&mut h, Some(kind));
    let (takes, refuses) = (states(&view, true)[0], states(&view, false)[0]);
    let before = queued(&h);

    let at = inside(&h, takes);
    click_texel(&mut h, at, PointerButton::Primary);
    assert!(until(&mut h, |h| queued(h) == before + 1), "no work put in");
    let place = |h: &H| lens(h).and_then(|v| Some(v.place(takes)?.queued));
    assert!(
        until(&mut h, |h| place(h) > Some(0)),
        "the map did not follow"
    );

    click_texel(&mut h, at, PointerButton::Secondary);
    assert!(until(&mut h, |h| queued(h) == before), "not taken out");
    assert!(game(&h).build_lens().is_some(), "the lens closed");

    let at = inside(&h, refuses);
    click_texel(&mut h, at, PointerButton::Primary);
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
    assert_eq!(queued(&h), before, "a state that refuses took a work");
    let _ = std::fs::remove_dir_all(&user);
}
