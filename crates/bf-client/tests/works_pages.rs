//! The queue of public works with hundreds of them: works alike are one line, every line starts
//! where the first does, 25 to a page, and the page goes with the line the player moves.

mod common;
use common::layout::*;
#[path = "common/many_works.rs"]
mod many_works;
use many_works::{TAG, campaign_alike};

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

/// Clicks the button `label`: the places of the queue are numbers too, as "10" is.
fn click(h: &mut H, label: &str) {
    let button = || by().role(egui::accesskit::Role::Button).label(label);
    let n = h.query_all(button()).next();
    n.unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    h.run_steps(8);
    h.query_all(button()).next().unwrap().click();
    h.run_steps(4);
    settle(h);
}

fn total(h: &H) -> usize {
    let n = nodes(h).iter().find_map(|n| {
        let n = n.label.strip_prefix("Obras públicas: ")?;
        n.parse::<usize>().ok()
    });
    n.expect("how many works")
}

/// How many lines the pages count: the "430" of "1–25 de 430".
fn lines(h: &H) -> usize {
    let n = nodes(h).iter().find_map(|n| {
        let (range, all) = n.label.split_once(" de ")?;
        range.contains('–').then(|| all.parse::<usize>().ok())?
    });
    n.expect("the bar of pages")
}

/// Opens `s` in the Works tab.
fn works(s: &bf_sim::game::Session, name: &str) -> (H, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!("bf-works-{name}-{}", std::process::id()));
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
    (h, user)
}

#[test]
fn a_long_queue_goes_in_pages_and_its_lines_stay_in_line() {
    let (mut h, user) = works(&campaign_alike(60, 430), "pages");
    let all = total(&h);
    let n = lines(&h);
    assert!(all >= 400, "{all} works");
    assert!(n > 50 && n + 59 <= all, "{n} lines for {all} works");
    assert!(says(&h, &format!("1–25 de {n}")));

    // The last page, where the numbers are widest.
    click(&mut h, "»");
    let first = (n - 1) / 25 * 25 + 1;
    let crosses = rects(&h, "Cancelar a obra");
    assert_eq!(crosses.len(), n - first + 1, "a line for each run of works");
    for r in &crosses {
        assert_eq!(r.left(), crosses[0].left(), "the lines stay in line");
    }

    // To the top: the page goes with it, and nothing leaves the queue.
    click(&mut h, "↑↑");
    assert!(says(&h, "1–25 de "), "the page follows");
    assert_eq!(rects(&h, "Cancelar a obra").len(), 25);
    assert_eq!(total(&h), all);
    click(&mut h, "›");
    assert!(says(&h, "26–50 de "));

    let mut failures = Vec::new();
    for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        failures.extend(check(&h, &format!("{w}×{hh}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let _ = std::fs::remove_dir_all(&user);
}

/// Works alike are one line: it opens on them, and as many leave as the player says, no more.
#[test]
fn works_alike_are_one_line_and_leave_by_number() {
    let (mut h, user) = works(&campaign_alike(60, 100), "alike");
    let all = total(&h);
    let line = || by().label_contains(", × 60");
    let found = h.query_all(line()).next();
    found.expect("the sixty are one line").scroll_to_me();
    h.run_steps(8);
    h.query_all(line()).next().unwrap().click();
    h.run_steps(4);
    settle(&mut h);
    assert!(says(&h, "1–25 de 60"), "its works, a page at a time");

    // The search leaves the line alone, so its cross is the first.
    let search = || by().role(egui::accesskit::Role::TextInput);
    let field = h.query_all(search()).next();
    field.expect("the search").scroll_to_me();
    h.run_steps(8);
    h.query_all(search()).next().unwrap().click();
    h.run_steps(4);
    h.event(egui::Event::Text("comercio".into()));
    h.run_steps(8);
    assert_eq!(rects(&h, "Cancelar a obra").len(), 1, "the line alone");
    click(&mut h, "Cancelar a obra");
    assert!(says(&h, "Cancelar 1 obra"), "one, unless more are asked");
    click(&mut h, "10");
    click(&mut h, "Cancelar 10 obras");
    for _ in 0..200 {
        if total(&h) != all {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(2);
    }
    assert_eq!(total(&h), all - 10);
    let _ = std::fs::remove_dir_all(&user);
}

/// What a frame of the tab costs with a queue of hundreds: prints `QUADRO`.
#[test]
fn a_frame_of_a_long_queue_is_short() {
    let (mut h, user) = works(&campaign_alike(424, 500), "frame");
    let all = total(&h);
    let mut ms: Vec<f64> = (0..60)
        .map(|_| {
            let t = std::time::Instant::now();
            h.run_steps(1);
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    println!(
        "QUADRO {all} obras: mediana {:.2} ms, pior {:.2} ms",
        ms[30], ms[59]
    );
    let _ = std::fs::remove_dir_all(&user);
}
