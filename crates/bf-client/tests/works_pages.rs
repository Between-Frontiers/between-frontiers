//! The queue of public works with hundreds of them: every line starts where the first does, 25 to a
//! page, the page is turned or typed, and it goes with the work the player moves.

mod common;
use common::layout::*;
#[path = "common/many_works.rs"]
mod many_works;
use many_works::{TAG, campaign};

use bf_client::app::Transition;
use bf_client::saves;
use egui::Key;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn rects(h: &H, label: &str) -> Vec<egui::Rect> {
    h.query_all(by().label(label)).map(|n| n.rect()).collect()
}

fn says(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

fn click(h: &mut H, label: &str) {
    let n = h.query_all(by().label(label)).next();
    n.unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    h.run_steps(8);
    h.query_all(by().label(label)).next().unwrap().click();
    h.run_steps(4);
    settle(h);
}

#[test]
fn a_long_queue_goes_in_pages_and_its_lines_stay_in_line() {
    let s = campaign(430);
    let user = std::env::temp_dir().join(format!("bf-works-pages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Obras", 7, start).unwrap();
    save.meta.player = Some(TAG.into());
    let world = save.dir.join(saves::WORLD_FILE);
    std::fs::write(world, s.save("test", "works").unwrap()).unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    settle(&mut h);
    h.key_press(Key::G);
    h.run_steps(4);
    h.key_press_modifiers(egui::Modifiers::SHIFT, Key::B);
    h.run_steps(4);
    settle(&mut h);

    let total = nodes(&h)
        .iter()
        .find_map(|n| {
            n.label
                .strip_prefix("Obras públicas: ")?
                .parse::<usize>()
                .ok()
        })
        .expect("how many works");
    assert!(total >= 400, "{total} works");
    assert!(says(&h, &format!("1–25 de {total}")));

    // The last page, where the numbers are widest.
    click(&mut h, "»");
    let first = (total - 1) / 25 * 25 + 1;
    assert!(says(&h, &format!("{first}–{total} de {total}")));
    let crosses = rects(&h, "Cancelar a obra");
    assert_eq!(crosses.len(), total - first + 1, "a line for each work");
    for r in &crosses {
        assert_eq!(r.left(), crosses[0].left(), "the lines stay in line");
    }

    // To the top: the page goes with it, and nothing leaves the queue.
    click(&mut h, "↑↑");
    assert!(says(&h, &format!("1–25 de {total}")), "the page follows");
    assert_eq!(rects(&h, "Cancelar a obra").len(), 25);
    click(&mut h, "›");
    assert!(says(&h, &format!("26–50 de {total}")));

    let mut failures = Vec::new();
    for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        failures.extend(check(&h, &format!("{w}×{hh}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let _ = std::fs::remove_dir_all(&user);
}
