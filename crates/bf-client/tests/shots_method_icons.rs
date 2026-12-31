//! Prints of the symbols of the production methods, with the rules of the player's game: the
//! buildings of the economy window, the card under the pointer and in place, the public services
//! and the state panel. `cargo test -p bf-client --release --test shots_method_icons --
//! --ignored`; images in `target/screenshots/methods/`.

#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Brazil in February 1926, its shops fixed by the government.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn method_icons() {
    let user = std::env::temp_dir().join(format!("bf-shots-icons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let names = bf_sim::data::GameData::profile(&root().join("data"), "play").expect("play");
    let data = bf_sim::data::GameData::load_with(&root(), &names).expect("game data");
    // SAFETY: the client takes its switches from `BF_RULES`; one thread.
    unsafe { std::env::set_var("BF_RULES", &names) };
    let kind = (data.catalogue.buildings.iter())
        .position(|b| b.key == "trade_center")
        .expect("trade_center") as u16;
    let mut s = session("BRA", Date::new(1925, 1, 8), data.switches);
    s.submit(bf_sim::game::GameCommand::SetMethod {
        tag: "BRA".into(),
        kind,
        method: Some(0),
    });
    while s.clock().date < Date::new(1926, 2, 2) {
        s.sim.step();
    }
    for (size, at) in [
        (egui::vec2(1280.0, 720.0), "1280"),
        (egui::vec2(1920.0, 1080.0), "1920"),
    ] {
        for (locale, see, shops, school) in [
            ("pt-BR", "ver", "comércio", "universidade"),
            ("en", "see", "commerce", "university"),
        ] {
            let name = format!("{}-{at}", &locale[..2]);
            let home = user.join(&name);
            let save = write_campaign(&home, &s, "Métodos", "BRA");
            let mut h = harness(home.clone(), locale, size);
            open(&mut h, save);
            settle(&mut h);
            h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::E);
            h.run_steps(4);
            shot(&mut h, "methods", &format!("170-icons-{name}"));
            search(&mut h, shops);
            let word = |h: &egui_kittest::Harness<'_, bf_client::App>| {
                h.query_all(by().label(see)).next().map(|n| n.rect())
            };
            // The first symbol stands at the left of the word that opens the page.
            let see_at = word(&h).expect("the word that opens the card");
            h.hover_at(see_at.left_center() - egui::vec2(24.0, 0.0));
            h.run_steps(12);
            settle(&mut h);
            shot(&mut h, "methods", &format!("171-card-{name}"));
            assert!(click_label(&mut h, see), "no word that opens the page");
            shot(&mut h, "methods", &format!("172-in-use-{name}"));
            let other = match locale {
                "en" => "Department stores",
                _ => "Grandes lojas",
            };
            assert!(click_label(&mut h, other), "no {other}");
            settle(&mut h);
            shot(&mut h, "methods", &format!("172-ahead-{name}"));
            let numbers = if locale == "en" {
                "See numbers"
            } else {
                "Ver números"
            };
            wheel(&mut h, (size * 0.5).to_pos2());
            click_containing(&mut h, numbers);
            settle(&mut h);
            wheel(&mut h, (size * 0.5).to_pos2());
            shot(&mut h, "methods", &format!("173-numbers-{name}"));
            h.key_press(egui::Key::Escape);
            h.run_steps(4);
            search(&mut h, school);
            click_label(&mut h, see);
            shot(&mut h, "methods", &format!("174-public-{name}"));
            let close = if locale == "en" { "Close" } else { "Fechar" };
            assert!(click_label(&mut h, close), "the window does not close");
            capital_state(&mut h, "BRA");
            settle(&mut h);
            // The buildings stand far down the panel.
            if let Some(n) = h.query_all(by().label(see)).next() {
                n.scroll_to_me();
            }
            settle(&mut h);
            shot(&mut h, "methods", &format!("175-state-{name}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// Turns the wheel over `at` to the end of what scrolls there.
fn wheel(h: &mut egui_kittest::Harness<'_, bf_client::App>, at: egui::Pos2) {
    h.hover_at(at);
    h.event(egui::Event::MouseWheel {
        source: egui::MouseWheelSource::Wheel,
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -4000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    settle(h);
}

/// Selects the state that holds `tag`'s capital, as a click on it does.
fn capital_state(h: &mut egui_kittest::Harness<'_, bf_client::App>, tag: &str) {
    let app = h.state_mut();
    let world = app.shared.world.as_ref().expect("the map");
    let c = (world.countries.iter().find(|c| c.tag() == tag)).expect("the country");
    let capital = usize::from(c.capital_province.expect("a capital"));
    let state = world.provinces[capital - 1].state.expect("its state");
    if let bf_client::screens::Screen::Game(g) = &mut app.screen {
        g.select_state(world, state);
    }
    h.run_steps(4);
}
