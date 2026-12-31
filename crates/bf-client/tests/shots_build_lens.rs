//! Prints of the lens of works, with the switches of the player's game.
//! `cargo test -p bf-client --test shots_build_lens -- --ignored`; images in
//! `target/screenshots/build-lens/`.

#[path = "common/build_case.rs"]
mod build_case;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use build_case::*;
use egui::{Event, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use pick_case::{H, button, game, inside, until, view};
use shots::{click_label, harness, root, shot, write_campaign};

const THEME: &str = "build-lens";
const LARGE: egui::Vec2 = egui::vec2(1600.0, 900.0);
const SMALL: egui::Vec2 = egui::vec2(1280.0, 720.0);

/// Where one of `states` lies on the map left between the panels, the camera as the lens put it.
fn spot(h: &H, states: &[u16]) -> Option<Pos2> {
    let screen = h.ctx.content_rect();
    let size = screen.size();
    let clear = egui::Rect::from_min_max(
        (size * egui::vec2(0.28, 0.14)).to_pos2(),
        (size * egui::vec2(0.71, 0.60)).to_pos2(),
    );
    let camera = view(h).1;
    (states.iter())
        .map(|id| camera.to_screen(screen, inside(h, *id)))
        .find(|p| clear.contains(*p))
}

/// The pointer over one of `states`, once the lens answers for it.
fn hover(h: &mut H, states: &[u16]) -> Option<Pos2> {
    let at = spot(h, states)?;
    h.event(Event::PointerMoved(at));
    settle(h);
    Some(at)
}

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// A click on the map at `at`; whether it put works in. `room`: the state is known to take them,
/// and the answer is waited for.
fn click(h: &mut H, at: Pos2, room: bool) -> bool {
    let before = queued(h);
    button(h, at, PointerButton::Primary, true);
    button(h, at, PointerButton::Primary, false);
    if room {
        assert!(until(h, |h| queued(h) > before), "no work put in");
    }
    for _ in 0..4 {
        settle(h);
    }
    queued(h) > before
}

/// The lens from its opening to the queue put in another order.
fn walk(h: &mut H, end: &str, urgent: &str) {
    let seen = choose(h, None);
    settle(h);
    shot(h, THEME, &format!("a-open-{end}"));
    let kind = split_kind(h, &seen);
    let seen = choose(h, Some(kind));
    settle(h);
    let (takes, refuses) = (states(&seen, true), states(&seen, false));
    if hover(h, &refuses).is_some() {
        shot(h, THEME, &format!("g-refused-{end}"));
    }
    let Some(at) = hover(h, &takes) else {
        println!("{end}: no state that takes it lies clear of the panels");
        return;
    };
    shot(h, THEME, &format!("b-state-{end}"));
    assert!(click_label(h, "×5"));
    // A small state fills up with the first five: the next click has no room, and the lens says so.
    for i in 0..2 {
        h.event(Event::PointerMoved(at));
        click(h, at, i == 0);
    }
    shot(h, THEME, &format!("c-five-{end}"));
    assert!(click_label(h, urgent));
    h.event(Event::PointerMoved(at));
    settle(h);
    if !click(h, at, false) {
        println!("{end}: the state is full, nothing urgent went in");
    }
    shot(h, THEME, &format!("d-urgent-{end}"));
    // The first row of the queue, open.
    let works = game(h).snapshot().works.expect("the works");
    let name = h
        .state()
        .shared
        .i18n
        .tr(&format!("building-{}", works.rows[0].building));
    let row = |l: &str| l.starts_with("1º, ") || l.starts_with("1, ");
    let found = (h.query_all(egui_kittest::kittest::by().label_contains(&name)))
        .find(|n| {
            use egui_kittest::kittest::NodeT;
            n.accesskit_node().label().is_some_and(|l| row(&l))
        })
        .map(|n| n.click());
    assert!(found.is_some(), "no first row in the queue");
    settle(h);
    shot(h, THEME, &format!("e-row-{end}"));
    // The building that gives the states what they are short of, then the list again.
    let en = end.contains("-en-");
    if shots::click_containing(h, if en { "Choose " } else { "Escolher " }) {
        settle(h);
        shot(h, THEME, &format!("h-mend-{end}"));
    }
    if click_label(
        h,
        if en {
            "Change building"
        } else {
            "Trocar de prédio"
        },
    ) {
        settle(h);
        shot(h, THEME, &format!("i-list-{end}"));
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn lens_of_works() {
    let _env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let user = std::env::temp_dir().join(format!("bf-shots-build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (tag, queue, cases) in [
        (
            "BRA",
            5,
            &[("pt-BR", LARGE), ("pt-BR", SMALL), ("en", SMALL)][..],
        ),
        ("BRA", 100, &[("pt-BR", SMALL)][..]),
        ("SOV", 5, &[("pt-BR", SMALL)][..]),
        ("BEL", 0, &[("en", LARGE)][..]),
        ("URY", 0, &[("pt-BR", SMALL)][..]),
    ] {
        let s = played(&root(), tag, queue);
        for (locale, size) in cases {
            let en = *locale == "en";
            let lang = if en { "en" } else { "pt" };
            let end = format!("{tag}-{queue}-{lang}-{}", size.x).to_lowercase();
            let home = user.join(&end);
            let save = write_campaign(&home, &s, "Lente", tag);
            let mut h = harness(home, locale, *size);
            shots::open(&mut h, save);
            let ready = |h: &H| {
                let map = &h.state().shared.map_view;
                map.as_ref().is_some_and(|v| v.camera.is_some())
            };
            assert!(until(&mut h, ready), "the campaign did not open");
            h.state_mut().shared.keys.set_hint_mode(false);
            settle(&mut h);
            walk(&mut h, &end, if en { "Urgent" } else { "Urgente" });
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// Buildings whose good stays in its state: what they make, how many a state lacks, and what
/// serves where they do not fit.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn local_goods() {
    let _env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let user = std::env::temp_dir().join(format!("bf-shots-local-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let s = played(&root(), "BRA", 5);
    for (locale, size) in [("pt-BR", LARGE), ("pt-BR", SMALL), ("en", SMALL)] {
        let end = format!("{locale}-{}", size.x).to_lowercase();
        let home = user.join(&end);
        let save = write_campaign(&home, &s, "Lente", "BRA");
        let mut h = harness(home, locale, size);
        shots::open(&mut h, save);
        let ready = |h: &H| {
            let map = &h.state().shared.map_view;
            map.as_ref().is_some_and(|v| v.camera.is_some())
        };
        assert!(until(&mut h, ready), "the campaign did not open");
        h.state_mut().shared.keys.set_hint_mode(false);
        let view = choose(&mut h, None);
        for name in ["port", "railway", "road_transport", "power_plant"] {
            let Some(k) = view.kinds.iter().find(|k| k.building == name) else {
                println!("no {name}");
                continue;
            };
            let view = choose(&mut h, Some(k.kind));
            h.event(Event::PointerMoved(Pos2::ZERO));
            settle(&mut h);
            shot(&mut h, THEME, &format!("local-{name}-a-all-{end}"));
            for (what, open) in [("b-takes", true), ("c-refuses", false)] {
                let short: Vec<u16> = (view.places.iter())
                    .filter(|p| p.short.is_some() && p.refusal.is_none() == open)
                    .map(|p| p.state)
                    .collect();
                let Some(at) = hover(&mut h, &short) else {
                    println!("{end}, {name}: no state for {what}");
                    continue;
                };
                shot(&mut h, THEME, &format!("local-{name}-{what}-{end}"));
                if !open {
                    click(&mut h, at, false);
                    shot(&mut h, THEME, &format!("local-{name}-d-pinned-{end}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
