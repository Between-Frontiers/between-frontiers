//! Prints of the panels with their notes under the pointer: the country's and the state's panel,
//! the budget with its levers, and a tip of each.
//! `cargo test -p bf-client --release --test shots_short_texts -- --ignored`; images in
//! `target/screenshots/texts/`.

#[path = "common/shots.rs"]
mod shots;

use bf_client::screens::Screen;
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "texts";

type H<'a> = egui_kittest::Harness<'a, bf_client::App>;

fn settle(h: &mut H<'_>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// The pointer on the first text with `key`, scrolled to it.
fn point(h: &mut H<'_>, key: &str) {
    let name = h.state().shared.i18n.tr(key);
    for part in [name.to_uppercase(), name] {
        if let Some(n) = h
            .query_all(egui_kittest::kittest::by().label_contains(&part))
            .next()
        {
            n.scroll_to_me();
            settle(h);
            let at = h
                .query_all(egui_kittest::kittest::by().label_contains(&part))
                .next()
                .expect("still there")
                .rect()
                .center();
            h.event(egui::Event::PointerMoved(at));
            settle(h);
            return;
        }
    }
    panic!("no {key}");
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_notes_under_the_pointer() {
    let user = std::env::temp_dir().join(format!("bf-shots-texts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let s = session(
        "FRA",
        Date::new(1926, 2, 1),
        bf_sim::data::GameData::load(&root())
            .expect("game data")
            .switches,
    );
    for (locale, size, tag) in [
        ("pt-BR", egui::vec2(1600.0, 900.0), "pt"),
        ("en", egui::vec2(1280.0, 720.0), "en-1280"),
    ] {
        let home = user.join(tag);
        let save = write_campaign(&home, &s, "Textos", "FRA");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        let world = h.state().shared.world.as_ref().expect("world");
        let fra = world.countries.iter().position(|c| c.tag() == "FRA");
        let state = world.countries[fra.expect("France")].states[0];
        if let Screen::Game(g) = &mut h.state_mut().screen {
            g.select(fra);
        }
        settle(&mut h);
        shot(&mut h, THEME, &format!("530-country-{tag}"));
        {
            let app = h.state_mut();
            let world = app.shared.world.as_ref().expect("world");
            if let Screen::Game(g) = &mut app.screen {
                g.select_state(world, state);
            }
        }
        settle(&mut h);
        shot(&mut h, THEME, &format!("531-state-{tag}"));
        point(&mut h, "state-panel-gdp");
        shot(&mut h, THEME, &format!("532-state-tip-{tag}"));
        h.key_press(egui::Key::B);
        settle(&mut h);
        shot(&mut h, THEME, &format!("533-budget-{tag}"));
        point(&mut h, "gov-budget-basis");
        shot(&mut h, THEME, &format!("534-budget-tip-{tag}"));
        point(&mut h, "lever-heading");
        shot(&mut h, THEME, &format!("535-levers-{tag}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
