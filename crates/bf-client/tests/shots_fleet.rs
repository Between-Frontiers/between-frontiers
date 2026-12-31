//! Prints of the war window's "Navy" tab (MF1–MF5): Britain at war with Italy, two task forces,
//! then a new one's draft attacking Italy's trade.
//! `cargo test -p bf-client --release --test shots_fleet -- --ignored`; images in
//! `target/screenshots/fleet/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/sea_case.rs"]
mod sea_case;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/war_case.rs"]
mod war_case;

use egui_kittest::kittest::{NodeT, Queryable};
use laplace_schelling::calendar::Date;
use shots::*;

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn navy_tab() {
    let env = rules_env::rules_env();
    env.set(sea_case::RULES);
    let user = std::env::temp_dir().join(format!("bf-shots-fleet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = sea_case::at_sea(&data);
    let _ = Date::new(1925, 1, 1);
    for (locale, size, name, tab, new, attack, italy, against, zone) in [
        (
            "pt-BR",
            egui::vec2(1600.0, 900.0),
            "pt",
            "Marinha",
            "Nova força-tarefa",
            "Atacar o comércio",
            "Itália",
            "CONTRA QUEM",
            "ZONA",
        ),
        (
            "en",
            egui::vec2(1280.0, 720.0),
            "en-1280",
            "Navy",
            "New task force",
            "Attack trade",
            "Italy",
            "AGAINST WHOM",
            "ZONE",
        ),
    ] {
        let home = user.join(name);
        let save = write_campaign(&home, &s, "Marinha", "GBR");
        let mut h = harness(home.clone(), locale, size);
        open(&mut h, save);
        h.key_press(egui::Key::K);
        h.run_steps(4);
        assert!(click_containing(&mut h, tab), "{locale}: no navy tab");
        shot(&mut h, "fleet", &format!("250-fleet-{name}"));
        click_containing(&mut h, new);
        // A button by its exact words, once on screen (a click reaches only what is visible).
        let press = |h: &mut egui_kittest::Harness<'static, bf_client::App>,
                     label: &str,
                     then: &str| {
            for _ in 0..8 {
                let target = h
                    .query_all(egui_kittest::kittest::by().label(label))
                    .find(|n| {
                        let a = n.accesskit_node();
                        a.role() == egui::accesskit::Role::Button
                            && a.bounding_box()
                                .is_some_and(|b| b.y0 > 240.0 && b.y1 < f64::from(size.y) - 60.0)
                    })
                    .is_some();
                if target {
                    if let Some(n) =
                        h.query_all(egui_kittest::kittest::by().label(label))
                            .find(|n| {
                                let a = n.accesskit_node();
                                a.role() == egui::accesskit::Role::Button
                                    && a.bounding_box().is_some_and(|b| {
                                        b.y0 > 240.0 && b.y1 < f64::from(size.y) - 60.0
                                    })
                            })
                    {
                        n.click();
                    }
                    h.run_steps(4);
                    if h.query_all(egui_kittest::kittest::by().label_contains(then))
                        .next()
                        .is_some()
                    {
                        return true;
                    }
                }
                h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::PageDown);
                h.run_steps(2);
            }
            false
        };
        assert!(
            press(&mut h, attack, against),
            "{locale}: the attack on trade did not open"
        );
        assert!(press(&mut h, italy, zone), "{locale}: no enemy to pick");
        shot(&mut h, "fleet", &format!("251-fleet-draft-{name}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// The player's own game: Brazil, its battleships sent against Uruguay, at peace for a week and at
/// war again, with Uruguay and with Paraguay, which has no coast.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn a_new_war_finds_them_in_port() {
    use bf_sim::game::GameCommand;
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-idle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = war_case::played(&root());
    let names = bf_sim::data::GameData::profile(&root().join("data"), "play").expect("play");
    env.set(&names);
    for (enemy, size, name) in [
        ("URY", egui::vec2(1600.0, 900.0), "ury-1600"),
        ("PRY", egui::vec2(1280.0, 720.0), "pry-1280"),
    ] {
        let mut s = war_case::brazil_at_war(&data);
        s.submit(GameCommand::SetFleetMission {
            tag: "BRA".into(),
            force: 1,
            share: vec![("battleship".into(), 1000)],
            mission: bf_sim::war::sea::FleetOrder::Blockade {
                enemy: "URY".into(),
            },
        });
        for _ in 0..21 {
            s.sim.step();
        }
        sea_case::again(&mut s, enemy);
        let home = user.join(name);
        let save = write_campaign(&home, &s, "Porto", "BRA");
        let mut h = harness(home.clone(), "pt-BR", size);
        open(&mut h, save);
        h.run_steps(8);
        shot(&mut h, "fleet", &format!("252-idle-{name}"));
        assert!(
            click_containing(&mut h, "Força-tarefa 1 está no porto"),
            "{enemy}: no notice"
        );
        h.run_steps(8);
        shot(&mut h, "fleet", &format!("253-idle-navy-{name}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
