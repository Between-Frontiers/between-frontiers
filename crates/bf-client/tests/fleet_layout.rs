//! The war window's "Navy" tab (MF1–MF5): Britain at war with Italy, two task forces listed with
//! their missions; a new task force's draft with the attack on trade; both fit from 960 × 540 to
//! 4K in both languages.

mod common;
use common::layout::*;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/sea_case.rs"]
mod sea_case;

use bf_client::app::Transition;
use bf_client::saves;
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;

fn click(h: &mut egui_kittest::Harness<'static, bf_client::App>, part: &str) -> bool {
    let found = match h
        .query_all(egui_kittest::kittest::by().label_contains(part))
        .next()
    {
        Some(n) => {
            n.click();
            true
        }
        None => false,
    };
    h.run_steps(4);
    found
}

#[test]
fn the_navy_tab_fits() {
    let env = rules_env::rules_env();
    env.set(sea_case::RULES);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = sea_case::at_sea(&data);
    let mut failures = Vec::new();
    for (locale, tab, forces, new, attack, blockade) in [
        (
            "pt-BR",
            "Marinha",
            "Força-tarefa 1",
            "Nova força-tarefa",
            "Atacar o comércio",
            "Missão: bloquear",
        ),
        (
            "en",
            "Navy",
            "Task force 1",
            "New task force",
            "Attack trade",
            "Mission: blockade",
        ),
    ] {
        let user = std::env::temp_dir().join(format!("bf-fleet-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut save =
            saves::create(&user.join("saves"), "Marinha", 7, Date::new(1925, 1, 1)).unwrap();
        save.meta.player = Some("GBR".into());
        std::fs::write(
            save.dir.join(saves::WORLD_FILE),
            s.save("test", "fleet").unwrap(),
        )
        .unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        h.key_press(egui::Key::K);
        h.run_steps(4);
        if !click(&mut h, tab) {
            failures.push(format!("{locale}: no navy tab"));
        }
        let labels: Vec<String> = nodes(&h).into_iter().map(|n| n.label).collect();
        if !labels.iter().any(|l| l.starts_with(forces)) {
            failures.push(format!("{locale}: no task force listed"));
        }
        if !labels.iter().any(|l| l.starts_with(blockade)) {
            failures.push(format!("{locale}: no blockade's mission line"));
        }
        // A new task force: the attack on trade asks for a zone and an enemy.
        let opened = click(&mut h, new);
        // Every ship of the first type that no other task force has, by the row's button.
        let all = if locale == "en" { "All" } else { "Todos" };
        let button = h.query_all(egui_kittest::kittest::by().label(all)).next();
        button.expect("the button that takes all").click();
        h.run_steps(4);
        {
            let bf_client::screens::Screen::Game(g) = &mut h.state_mut().screen else {
                panic!("not in a campaign");
            };
            let v = g.snapshot().fleet.unwrap();
            let d = g.war_window_mut().fleet.draft.clone().unwrap();
            let (key, n) = &d.ships[0];
            assert!(*n > 0);
            assert_eq!(*n, v.free_for(key, d.force), "{key}");
            // Half the battleships are in the first task force: they are not free.
            let total = v.ships.iter().find(|(k, _)| k == "battleship").unwrap().1;
            let free = v.free_for("battleship", d.force);
            assert_eq!(free, total - total / 2);
        }
        if !opened || !click(&mut h, attack) {
            failures.push(format!("{locale}: no draft of a new task force"));
        }
        for _ in 0..20 {
            h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::PageUp);
            h.run_steps(2);
        }
        for (w, hh) in [
            (960.0, 540.0),
            (1280.0, 720.0),
            (1600.0, 900.0),
            (3840.0, 2160.0),
        ] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            let case = format!("{locale} {w}×{hh} navy");
            failures.extend(check(&h, &case));
            // Over the HUD's panels, the war window's texts lie over theirs: there only cut
            // numbers count (as in `fronts_layout`).
            failures.extend(
                no_overlapping_text(&h, &case)
                    .into_iter()
                    .filter(|l| l.contains(" cut to ")),
            );
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A new war finds in port the task forces the last peace sent back: the overview says so and the
/// click opens the navy, where the mission is given; against a country without a coast, it says
/// what the navy can still do.
#[test]
fn a_new_war_asks_for_the_missions() {
    let env = rules_env::rules_env();
    env.set(sea_case::RULES);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let mut failures = Vec::new();
    for (enemy, locale, notice, line, tab) in [
        (
            "ITA",
            "pt-BR",
            "2 forças-tarefa estão no porto",
            "Sem missão desde a última paz.",
            "Missão: ficar no porto",
        ),
        (
            "PRY",
            "en",
            "2 task forces are in port",
            "The enemy has no coast: only trade to protect.",
            "The enemy has no coast: the navy cannot reach it",
        ),
    ] {
        let s = sea_case::new_war(&data, enemy);
        let user = std::env::temp_dir().join(format!("bf-idle-{enemy}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut save = saves::create(&user.join("saves"), "Porto", 7, s.clock().date).unwrap();
        save.meta.player = Some("GBR".into());
        let world = s.save("test", "idle").unwrap();
        std::fs::write(save.dir.join(saves::WORLD_FILE), world).unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        let has = |h: &_, part: &str| nodes(h).iter().any(|n| n.label.contains(part));
        assert!(until(&mut h, |h| has(h, notice)), "{enemy}: no notice");
        {
            let bf_client::screens::Screen::Game(g) = &mut h.state_mut().screen else {
                panic!("not in a campaign");
            };
            let v = g.snapshot().fleet.unwrap();
            assert_eq!(v.idle(), vec![1, 2]);
            assert_eq!(v.out_of_reach(), enemy == "PRY");
        }
        for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (1600.0, 900.0)] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            let case = format!("{locale} {w}×{hh} idle navy");
            failures.extend(check(&h, &case));
            failures.extend(no_overlapping_text(&h, &case));
        }
        // Its sheet says why; the click opens the navy.
        match h
            .query_all(egui_kittest::kittest::by().label_contains(notice))
            .next()
        {
            Some(n) => n.hover(),
            None => panic!("{enemy}: the notice is not on screen"),
        }
        if !until(&mut h, |h| has(h, line)) {
            failures.push(format!("{enemy}: no \"{line}\""));
        }
        assert!(
            click(&mut h, notice),
            "{enemy}: the notice is not on screen"
        );
        if !until(&mut h, |h| has(h, tab)) {
            failures.push(format!("{enemy}: no \"{tab}\""));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
