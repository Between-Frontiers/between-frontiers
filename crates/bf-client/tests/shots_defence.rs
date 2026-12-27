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
use bf_sim::game::GameCommand;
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

struct Texts {
    reserve: &'static str,
    equipment: &'static str,
    home: &'static str,
    armour: &'static str,
    air: &'static str,
    sea: &'static str,
    strategic: &'static str,
    all: &'static str,
    ask: &'static str,
    keep: &'static str,
    navy: &'static str,
    ships: &'static str,
    aviation: &'static str,
    planes: &'static str,
}
const PT: Texts = Texts {
    reserve: "Reserva treinada: ",
    equipment: "Equipamento: ",
    home: "Terra, na metrópole:",
    armour: "Blindados",
    air: "Ar",
    sea: "Mar",
    strategic: "Estratégico",
    all: "Todos",
    ask: "Dissolver… · ",
    keep: "Manter",
    navy: "Marinha:",
    ships: "Contratorpedeiros",
    aviation: "Aviação:",
    planes: "Caças",
};
const EN: Texts = Texts {
    reserve: "Trained reserve: ",
    equipment: "Equipment: ",
    home: "Land, at home:",
    armour: "Armour",
    air: "Air",
    sea: "Sea",
    strategic: "Strategic",
    all: "All",
    ask: "Disband… · ",
    keep: "Keep",
    navy: "Navy:",
    ships: "Destroyers",
    aviation: "Air force:",
    planes: "Fighters",
};

/// Every size in both languages.
fn both<S: Copy>(sizes: [S; 2]) -> impl Iterator<Item = (&'static str, &'static str, S)> {
    [("pt-BR", "pt"), ("en", "en")]
        .into_iter()
        .flat_map(move |(locale, lang)| sizes.map(|s| (locale, lang, s)))
}

/// Clicks what is not plain text and starts with `part`, scrolled to first.
fn click(h: &mut egui_kittest::Harness<'_, bf_client::App>, part: &str) {
    for scroll in [true, false] {
        let node = h
            .query_all(egui_kittest::kittest::by().label_contains(part))
            .find(|n| {
                let node = n.accesskit_node();
                node.role() != egui::accesskit::Role::Label
                    && node.label().is_some_and(|l| l.starts_with(part))
            })
            .unwrap_or_else(|| panic!("no {part:?}"));
        if scroll {
            node.scroll_to_me();
            h.run_steps(8);
        } else {
            node.click();
            h.run_steps(4);
        }
    }
    h.event(egui::Event::PointerGone);
    settle(h);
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
            // As the folder opens: no mark, no drawer, the origins closed.
            shot(&mut h, THEME, &format!("640-peace-opening-{lang}-{tag}"));
            let t = if lang == "en" { &EN } else { &PT };
            click(&mut h, t.reserve);
            shot(&mut h, THEME, &format!("641-peace-reserve-{lang}-{tag}"));
            click(&mut h, t.reserve);
            // Straight into a domain, with nothing marked and nothing opened.
            click(&mut h, t.air);
            shot(&mut h, THEME, &format!("642-peace-air-{lang}-{tag}"));
            // The gauge of the equipment leads to the worst type from under the filter.
            click(&mut h, t.equipment);
            shot(
                &mut h,
                THEME,
                &format!("643-peace-worst-from-air-{lang}-{tag}"),
            );
            // Marked, then with its origin closed over the mark.
            click(&mut h, t.armour);
            shot(&mut h, THEME, &format!("644-peace-marked-{lang}-{tag}"));
            click(&mut h, t.home);
            shot(
                &mut h,
                THEME,
                &format!("645-peace-marked-closed-{lang}-{tag}"),
            );
            click(&mut h, t.sea);
            shot(&mut h, THEME, &format!("646-peace-sea-{lang}-{tag}"));
            click(&mut h, t.strategic);
            shot(&mut h, THEME, &format!("647-peace-strategic-{lang}-{tag}"));
            click(&mut h, t.all);
            click(&mut h, t.ask);
            shot(&mut h, THEME, &format!("648-peace-disband-{lang}-{tag}"));
            // The same step with marks of three origins.
            click(&mut h, t.keep);
            for part in [
                t.home, t.armour, t.navy, t.ships, t.aviation, t.planes, t.ask,
            ] {
                click(&mut h, part);
            }
            shot(
                &mut h,
                THEME,
                &format!("649-peace-disband-many-{lang}-{tag}"),
            );
            forces::open_orders(&h.ctx);
            settle(&mut h);
            shot(&mut h, THEME, &format!("650-peace-orders-{lang}-{tag}"));
            for (i, page) in Page::ALL.into_iter().enumerate().skip(1) {
                forces::open_page(&h.ctx, page);
                settle(&mut h);
                shot(
                    &mut h,
                    THEME,
                    &format!("{}-peace-{page:?}-{lang}-{tag}", 650 + i),
                );
            }
        }
    }
    // Orders half delivered: the men in service by order, and what is still in formation.
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let mut ordered = bf_sim::game::Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    ordered.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    for (unit, elements) in [("infantry", 60), ("destroyer", 12), ("fighter", 40)] {
        ordered.submit(GameCommand::OrderForces {
            tag: "GBR".into(),
            unit: unit.into(),
            elements,
            colonial: false,
        });
    }
    ordered.sim.run_until(Date::new(1925, 9, 2));
    for (locale, lang, (size, tag)) in both(sizes) {
        let home = user.join(format!("ordered-{lang}-{tag}"));
        let save = write_campaign(&home, &ordered, "Encomendas", "GBR");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        for key in [egui::Key::G, egui::Key::T] {
            h.key_press(key);
            settle(&mut h);
        }
        shot(&mut h, THEME, &format!("656-ordered-Strength-{lang}-{tag}"));
        forces::open_orders(&h.ctx);
        settle(&mut h);
        shot(&mut h, THEME, &format!("657-ordered-orders-{lang}-{tag}"));
    }
    // At war with the ten gauges of the strip.
    let rules = format!("{},call_up_by_kit,mobilization_levels", war_rules::ON);
    env.set(&rules);
    let mut war = war_rules::at_war(&rules);
    war_rules::ammunition(&mut war, 400, 550);
    for (locale, lang, (size, tag)) in both(sizes) {
        let home = user.join(format!("war-{lang}-{tag}"));
        let save = write_campaign(&home, &war, "Guerra", war_rules::TAG);
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        for key in [egui::Key::G, egui::Key::T] {
            h.key_press(key);
            settle(&mut h);
        }
        let pages = [Page::Strength, Page::Supplies, Page::People];
        for (i, page) in pages.into_iter().enumerate() {
            forces::open_page(&h.ctx, page);
            settle(&mut h);
            let name = format!("{}-war-{page:?}-{lang}-{tag}", 658 + i);
            shot(&mut h, THEME, &name);
        }
        // The drawer where the men at work and the depot keep part of the reserve at home.
        click(&mut h, if lang == "en" { EN.reserve } else { PT.reserve });
        shot(&mut h, THEME, &format!("661-war-reserve-{lang}-{tag}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
