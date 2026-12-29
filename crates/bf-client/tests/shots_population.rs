//! Prints of the population panel (`docs/design-rules.md`): the country as it opens, a state picked
//! from the list, with the outline of its country, and each folded part open. Prints 582 to 590.
//! `cargo test -p bf-client --release --test shots_population -- --ignored`; images in
//! `target/screenshots/population/`.

#[path = "common/shots.rs"]
mod shots;

#[path = "common/rules_env.rs"]
mod rules_env;

use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

fn settle(h: &mut Harness<'_, bf_client::App>) {
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Clicks the first text that contains `text`, scrolled into sight.
fn press(h: &mut Harness<'_, bf_client::App>, text: &str) {
    let find = |h: &Harness<'_, bf_client::App>, act: fn(&egui_kittest::Node<'_>)| {
        let mut all = h.get_all(by().label_contains(text));
        act(&all.next().expect("the text"));
    };
    find(h, |n| n.scroll_to_me());
    settle(h);
    find(h, |n| n.click());
    settle(h);
    find(h, |n| n.scroll_to_me());
    settle(h);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn population_in_figures() {
    let user = std::env::temp_dir().join(format!("bf-shots-population-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    // The rules of the owner's profile, with the schooling, which it leaves off.
    let env = rules_env::rules_env();
    let rd1 = bf_sim::data::GameData::profile(&root().join("data"), "rd1").expect("the profile");
    env.set(&format!("{rd1},schooling"));
    let switches = bf_sim::data::GameData::load(&root())
        .expect("game data")
        .switches;
    let s = session("BRA", Date::new(1925, 3, 13), switches);
    for (size, tag) in [
        (egui::vec2(1280.0, 720.0), "1280"),
        (egui::vec2(1920.0, 1080.0), "1920"),
    ] {
        let home = user.join(tag);
        let save = write_campaign(&home, &s, "População", "BRA");
        let mut h = harness(home, "pt-BR", size);
        open(&mut h, save);
        settle(&mut h);
        h.key_press(egui::Key::Y);
        settle(&mut h);
        // The rates by class are not saved: the 15th writes them again.
        h.key_press(egui::Key::Space);
        let waiting = |h: &Harness<'_, bf_client::App>| {
            let mut all = h.query_all(by().label_contains("Dado ausente no jogo salvo"));
            all.next().is_some()
        };
        for _ in 0..2400 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            h.run_steps(1);
            if !waiting(&h) {
                break;
            }
        }
        h.key_press(egui::Key::Space);
        settle(&mut h);
        assert!(!waiting(&h), "the rates by class");
        shot(&mut h, "population", &format!("582-population-{tag}"));
        for (n, name, part) in [
            (583, "households", "Como vivem as famílias"),
            (584, "communities", "Comunidades"),
            (585, "schooling", "Educação: "),
            (586, "rates", "Taxas"),
            (587, "why", "Por que nascem tantos ou tão poucos"),
            (588, "roads", "De onde vieram e para onde foram"),
        ] {
            press(&mut h, part);
            shot(&mut h, "population", &format!("{n}-{name}-{tag}"));
            press(&mut h, part);
        }
        press(&mut h, "Escolher um estado");
        shot(&mut h, "population", &format!("589-states-{tag}"));
        press(&mut h, "Minas Gerais: ");
        press(&mut h, "Escolher um estado");
        shot(&mut h, "population", &format!("590-state-{tag}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
