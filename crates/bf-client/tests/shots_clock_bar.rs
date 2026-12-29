//! Prints of the clock's bar and of the rack with every window's folder: closed, with a window
//! open, the longest date, on a small screen, and with the lens of the power systems.
//! `cargo test -p bf-client --release --test shots_clock_bar -- --ignored`; images in
//! `target/screenshots/clock-bar/`.

#[path = "common/shots.rs"]
mod shots;

use bf_sim::data::GameData;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "clock-bar";

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_bar_and_the_rack() {
    let user = std::env::temp_dir().join(format!("bf-shots-clock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    GameData::open_with_profile("play");
    let data = GameData::load(&root()).expect("game data");
    let now = session("BRA", Date::new(1925, 2, 4), data.switches);
    // The world of 1925 under the longest dates.
    let on = |date: Date| {
        let mut s = bf_sim::game::Session::new(data.new_world(), 1925, date, 2, Some(data.rules()));
        s.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: "BRA".into() });
        s
    };
    let (september, february) = (on(Date::new(1959, 9, 28)), on(Date::new(1959, 2, 28)));
    let small = egui::vec2(1280.0, 720.0);
    let full = egui::vec2(1920.0, 1080.0);
    let none = || vec![(None, "closed")];
    for (s, locale, size, tag, prints) in [
        (
            &now,
            "pt-BR",
            small,
            "pt-1280",
            vec![
                (None, "closed"),
                (Some(egui::Key::N), "economy"),
                (Some(egui::Key::G), "budget"),
            ],
        ),
        (
            &now,
            "pt-BR",
            full,
            "pt-1920",
            vec![
                (None, "closed"),
                (Some(egui::Key::J), "agendas"),
                (Some(egui::Key::G), "budget"),
            ],
        ),
        (&now, "en", egui::vec2(960.0, 540.0), "en-960", none()),
        (&september, "pt-BR", small, "pt-1959-09", none()),
        (&september, "en", small, "en-1959-09", none()),
        (&february, "pt-BR", small, "pt-1959-02", none()),
    ] {
        let home = user.join(tag);
        let save = write_campaign(&home, s, "Barra", "BRA");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        for (key, name) in prints {
            if let Some(key) = key {
                h.key_press(key);
                settle(&mut h);
            }
            shot(&mut h, THEME, &format!("{name}-{tag}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
