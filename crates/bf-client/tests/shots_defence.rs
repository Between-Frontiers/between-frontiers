//! Prints of the defence folder: Britain in 1925, at peace, on each tab, and the Soviet Union at war, at
//! 1280 × 720 and 1920 × 1080. `cargo test -p bf-client --test shots_defence -- --ignored`;
//! images in `target/screenshots/defence/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/war_rules.rs"]
mod war_rules;

use bf_client::screens::forces::{self, Page};
use egui_kittest::kittest::{NodeT, Queryable};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "defence";

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_defence_folder() {
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-defence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let sizes = [
        (egui::vec2(1280.0, 720.0), "1280"),
        (egui::vec2(1920.0, 1080.0), "1920"),
    ];
    // Peace with the rules a campaign is played with.
    env.set(&bf_sim::data::GameData::profile(&root().join("data"), "rd1").expect("rd1"));
    let switches = bf_sim::data::GameData::switches_in(&root().join("data")).expect("switches");
    let peace = session("GBR", Date::new(1925, 5, 2), switches);
    for (locale, lang) in [("pt-BR", "pt"), ("en", "en")] {
        for (size, tag) in sizes {
            let home = user.join(format!("peace-{lang}-{tag}"));
            let save = write_campaign(&home, &peace, "Defesa", "GBR");
            let mut h = harness(home, locale, size);
            open(&mut h, save);
            settle(&mut h);
            for key in [egui::Key::G, egui::Key::T] {
                h.key_press(key);
                settle(&mut h);
            }
            // The drawer of the reserve.
            let reserve = if lang == "en" {
                "Trained reserve: "
            } else {
                "Reserva treinada: "
            };
            for name in [Some(format!("609-peace-reserve-{lang}-{tag}")), None] {
                h.query_all(egui_kittest::kittest::by().label_contains(reserve))
                    .next()
                    .unwrap()
                    .click();
                h.run_steps(4);
                h.event(egui::Event::PointerGone);
                h.run_steps(4);
                if let Some(name) = name {
                    shot(&mut h, THEME, &name);
                }
            }
            // The table open on an origin with a type marked, one domain, and the steps.
            let click = |h: &mut egui_kittest::Harness<'_, bf_client::App>, part: &str| {
                let found = h
                    .query_all(egui_kittest::kittest::by().label_contains(part))
                    .find(|n| n.accesskit_node().role() != egui::accesskit::Role::Label)
                    .unwrap_or_else(|| panic!("no {part:?}"));
                found.click();
                h.run_steps(4);
                h.event(egui::Event::PointerGone);
                settle(h);
            };
            let [home, marked, sea, all, ask] = if lang == "en" {
                [
                    "Land, in the metropole:",
                    "Armour, ",
                    "Sea",
                    "All",
                    "Disband 1 type",
                ]
            } else {
                [
                    "Terra, na metrópole:",
                    "Blindados, ",
                    "Mar",
                    "Todos",
                    "Dissolver 1 tipo",
                ]
            };
            click(&mut h, home);
            click(&mut h, marked);
            shot(&mut h, THEME, &format!("605-peace-open-{lang}-{tag}"));
            click(&mut h, sea);
            shot(&mut h, THEME, &format!("606-peace-sea-{lang}-{tag}"));
            click(&mut h, all);
            click(&mut h, ask);
            shot(&mut h, THEME, &format!("607-peace-disband-{lang}-{tag}"));
            forces::open_orders(&h.ctx);
            settle(&mut h);
            shot(&mut h, THEME, &format!("608-peace-orders-{lang}-{tag}"));
            for (i, page) in Page::ALL.into_iter().enumerate() {
                forces::open_page(&h.ctx, page);
                settle(&mut h);
                shot(
                    &mut h,
                    THEME,
                    &format!("{}-peace-{page:?}-{lang}-{tag}", 600 + i),
                );
            }
        }
    }
    env.set(war_rules::ON);
    let mut war = war_rules::at_war(war_rules::ON);
    war_rules::ammunition(&mut war, 400, 550);
    for (size, tag) in sizes {
        let home = user.join(format!("war-{tag}"));
        let save = write_campaign(&home, &war, "Guerra", war_rules::TAG);
        let mut h = harness(home, "pt-BR", size);
        open(&mut h, save);
        settle(&mut h);
        for key in [egui::Key::G, egui::Key::T] {
            h.key_press(key);
            settle(&mut h);
        }
        for (i, page) in [Page::Strength, Page::Supplies].into_iter().enumerate() {
            forces::open_page(&h.ctx, page);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-war-{page:?}-pt-{tag}", 610 + i));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
