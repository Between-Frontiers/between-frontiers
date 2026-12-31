//! Prints of the economy window's goods tab, with the switches of the player's game.
//! `cargo test -p bf-client --test shots_goods -- --ignored`; images in
//! `target/screenshots/goods/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "goods";
const LARGE: egui::Vec2 = egui::vec2(1600.0, 900.0);
const SMALL: egui::Vec2 = egui::vec2(1280.0, 720.0);

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn press(h: &mut H, what: impl Fn(&str) -> bool) {
    let found = h
        .query_all(by().role(egui::accesskit::Role::Button))
        .find(|n| n.accesskit_node().label().is_some_and(|l| what(&l)));
    found.expect("the button").click();
    settle(h);
}

fn row(h: &mut H, name: &str) {
    h.get_by_label(name).scroll_to_me();
    settle(h);
    h.get_by_label(name).click();
    settle(h);
}

/// Britain and Brazil in February 1928: the tab as it opens, on what is short; what comes
/// from abroad; steel opened, and transport, short state by state.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn goods_tab() {
    let _env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let user = std::env::temp_dir().join(format!("bf-shots-goods-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for tag in ["GBR", "BRA"] {
        let data = bf_sim::data::GameData::load(&root()).expect("game data");
        let s = session(tag, Date::new(1928, 2, 1), data.switches);
        for (locale, size, end, words) in [
            (
                "pt-BR",
                LARGE,
                "pt",
                ["Bens", "Vem de fora", "Aço", "Transporte"],
            ),
            (
                "pt-BR",
                SMALL,
                "pt-1280",
                ["Bens", "Vem de fora", "Aço", "Transporte"],
            ),
            (
                "en",
                SMALL,
                "en-1280",
                ["Goods", "From abroad", "Steel", "Transportation"],
            ),
        ] {
            if tag == "BRA" && locale == "en" {
                continue;
            }
            let [tab, abroad, steel, transport] = words;
            let home = user.join(format!("{tag}-{end}"));
            let save = write_campaign(&home, &s, "Bens", tag);
            let mut h = harness(home, locale, size);
            open(&mut h, save);
            settle(&mut h);
            h.key_press(egui::Key::N);
            settle(&mut h);
            h.get_by_label(tab).click();
            settle(&mut h);
            let name = |what: &str| format!("{what}-{tag}-{end}").to_lowercase();
            shot(&mut h, THEME, &name("317-goods"));
            let start = format!("{abroad} (");
            press(&mut h, |l| l.starts_with(&start));
            shot(&mut h, THEME, &name("319-goods-abroad"));
            press(&mut h, |l| {
                l.starts_with("Todos (") || l.starts_with("All (")
            });
            row(&mut h, steel);
            shot(&mut h, THEME, &name("318-goods-steel"));
            row(&mut h, transport);
            shot(&mut h, THEME, &name("320-goods-transport"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
