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
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "defence";

/// The campaign opened on the defence folder.
fn folder(
    home: std::path::PathBuf,
    s: &bf_sim::game::Session,
    player: &str,
    locale: &str,
    size: egui::Vec2,
) -> egui_kittest::Harness<'static, bf_client::App> {
    let save = write_campaign(&home, s, "Defesa", player);
    let mut h = harness(home, locale, size);
    open(&mut h, save);
    settle(&mut h);
    for key in [egui::Key::G, egui::Key::T] {
        h.key_press(key);
        settle(&mut h);
    }
    h
}

fn country(s: &bf_sim::game::Session, tag: &str) -> usize {
    let mut all = s.world().countries.iter();
    all.position(|(_, c)| c.tag == tag).expect("the country")
}

/// Puts purchases for the depot in until each good the reserve lacks arms more men a week, and
/// types trained apart. For the screen, not a result of the game.
fn arming(s: &mut bf_sim::game::Session, rules: &str) {
    let data = bf_sim::data::GameData::load_with(&root(), rules).expect("game data");
    let war = data.war.as_ref().expect("war data");
    let mut peace = war.peace.clone().expect("the rules of peace");
    peace.call_up_by_kit = true;
    let me = country(s, war_rules::TAG);
    for f in &mut s.sim.world_mut().war.countries[me].formations {
        f.training = Fixed::from_ratio(55 + 9 * i64::from(f.unit % 6), 100);
    }
    let mut more = Fixed::from_int(1);
    loop {
        let short = bf_sim::war::system::kit_short(s.world(), &war.military, &peace, me);
        assert!(!short.is_empty(), "the reserve lacks arms");
        let behind: Vec<u16> = short
            .iter()
            .filter(|k| k.week <= 0)
            .map(|k| k.good)
            .collect();
        if behind.is_empty() {
            break;
        }
        more *= Fixed::from_int(2);
        let w = s.sim.world_mut();
        for g in behind {
            let c = &mut w.war.countries[me];
            c.upgrade.retain(|(x, _)| *x != g);
            c.upgrade.push((g, more));
            c.upgrade.sort_by_key(|e| e.0);
            w.econ.markets[me].buy_ratio[usize::from(g)] = Fixed::ONE;
        }
    }
}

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
    /// The button that disbands every unit of a type.
    whole: &'static str,
    forming: &'static str,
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
    whole: "Todas as ",
    forming: "Em formação",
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
    whole: "All ",
    forming: "In formation",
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
            click(&mut h, t.whole);
            shot(
                &mut h,
                THEME,
                &format!("667-peace-disband-all-{lang}-{tag}"),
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
    // A long queue, one type found from the table, and the military share fixed.
    for (unit, elements) in [
        ("submarine", 8),
        ("cruiser", 3),
        ("battleship", 1),
        ("artillery", 10),
        ("patrol", 24),
    ] {
        ordered.submit(GameCommand::OrderForces {
            tag: "GBR".into(),
            unit: unit.into(),
            elements,
            colonial: false,
        });
    }
    ordered.submit(GameCommand::SetStatePurchases {
        tag: "GBR".into(),
        goods: None,
        military: Some(300),
    });
    ordered.sim.run_until(Date::new(1925, 10, 2));
    for (locale, lang, (size, tag)) in both(sizes) {
        let home = user.join(format!("queue-{lang}-{tag}"));
        let mut h = folder(home, &ordered, "GBR", locale, size);
        shot(&mut h, THEME, &format!("665-fixed-share-{lang}-{tag}"));
        let t = if lang == "en" { &EN } else { &PT };
        click(&mut h, t.air);
        click(&mut h, t.forming);
        shot(&mut h, THEME, &format!("666-long-queue-{lang}-{tag}"));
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
    // The depot gaining on the reserve, and types trained apart.
    arming(&mut war, &rules);
    for (locale, lang, (size, tag)) in both(sizes) {
        let home = user.join(format!("arming-{lang}-{tag}"));
        let mut h = folder(home, &war, war_rules::TAG, locale, size);
        click(&mut h, if lang == "en" { EN.home } else { PT.home });
        shot(&mut h, THEME, &format!("663-war-training-{lang}-{tag}"));
        forces::open_page(&h.ctx, Page::Supplies);
        settle(&mut h);
        shot(&mut h, THEME, &format!("662-war-arming-{lang}-{tag}"));
    }
    // No one left to call.
    let me = country(&war, war_rules::TAG);
    war.sim.world_mut().war.countries[me].reserve = 0;
    for (locale, lang, (size, tag)) in both(sizes) {
        let home = user.join(format!("called-{lang}-{tag}"));
        let mut h = folder(home, &war, war_rules::TAG, locale, size);
        shot(&mut h, THEME, &format!("664-war-all-called-{lang}-{tag}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
