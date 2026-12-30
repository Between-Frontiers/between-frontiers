//! The goal of the research on the technology tree: a click on a technology out of reach makes it
//! the goal, the line lists what comes first and stops at what only a nuclear programme opens, with
//! the way to the programme, a second click lets it go and another goal can be undone; all fits from
//! 960 × 540 to 4K in both languages.

mod common;
use common::layout::*;
#[path = "common/defence_folder.rs"]
mod defence_folder;
#[path = "common/rules_env.rs"]
mod rules_env;
use defence_folder::{RULES, TAG, campaign};
use rules_env::rules_env;

use bf_client::app::Transition;
use bf_client::saves;
use bf_sim::game::GameCommand;
use egui::Key;
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn says(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

fn fits(h: &mut H, what: &str, failures: &mut Vec<String>) {
    for (w, hh) in SIZES {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        let case = format!("{w}×{hh} {what}");
        failures.extend(check(h, &case));
        failures.extend(no_overlapping_text_on(h, "research-panel", &case));
    }
    h.set_size(egui::vec2(1600.0, 900.0));
    h.run_steps(4);
}

#[test]
fn a_far_technology_becomes_the_goal_with_its_queue() {
    let env = rules_env();
    env.set(RULES);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let rules = data.rules();
    let goal = rules
        .tree
        .as_ref()
        .and_then(|t| t.tech("production_reactor"))
        .expect("the production reactor") as u16;
    let mut s = campaign(&data);
    s.submit(GameCommand::SetResearch {
        tag: TAG.into(),
        tech: Some(goal),
    });
    let mut failures = Vec::new();
    for (locale, strip, programme, auto, name) in [
        (
            "pt-BR",
            "Meta: ",
            "Falta programa nuclear",
            "Sem meta: ",
            "tech-production_reactor",
        ),
        (
            "en",
            "Goal: ",
            "Needs nuclear programme",
            "No goal: ",
            "tech-production_reactor",
        ),
    ] {
        let user = std::env::temp_dir().join(format!("bf-queue-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let i18n = bf_i18n::I18n::load(
            &root().join("assets/i18n"),
            if locale == "en" {
                bf_i18n::Locale::En
            } else {
                bf_i18n::Locale::PtBr
            },
        )
        .unwrap();
        let name = i18n.tr(name);
        let mut save =
            saves::create(&user.join("saves"), "Fila", 7, Date::new(1925, 1, 1)).unwrap();
        save.meta.player = Some(TAG.into());
        std::fs::write(
            save.dir.join(saves::WORLD_FILE),
            s.save("test", "queue").unwrap(),
        )
        .unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        settle(&mut h);
        h.key_press(Key::R);
        h.run_steps(4);
        settle(&mut h);
        if !says(&h, strip) || !says(&h, programme) {
            failures.push(format!(
                "{locale}: the strip does not say goal and programme"
            ));
        }
        // The tree opens on the goal, whatever its era.
        let middle = egui::Rect::from_min_max(egui::pos2(200.0, 300.0), egui::pos2(1400.0, 880.0));
        if !h
            .query_all(egui_kittest::kittest::by().label(name.as_str()))
            .any(|n| middle.contains(n.rect().center()))
        {
            failures.push(format!("{locale}: the goal's card is not in view"));
        }
        fits(&mut h, &format!("{locale} goal"), &mut failures);
        // Found by the search, the goal's card: a click lets it go, another sets it again.
        h.query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput))
            .next()
            .expect("the search field")
            .click();
        h.run_steps(2);
        h.event(egui::Event::Text(name.clone()));
        h.run_steps(4);
        settle(&mut h);
        for gone in [true, false] {
            // On its name: the middle of the card is the link to the programme.
            let card = h
                .query_all(egui_kittest::kittest::by().label(name.as_str()))
                .next()
                .expect("the goal's card")
                .rect();
            let at = card.left_top() + card.size() * egui::vec2(0.4, 0.25);
            h.hover_at(at);
            h.run_steps(2);
            h.drag_at(at);
            h.drop_at(at);
            h.run_steps(4);
            if !until(&mut h, |h| says(h, strip) != gone && says(h, auto) == gone) {
                failures.push(format!(
                    "{locale}: goal let go {gone}: the strip did not follow"
                ));
            }
        }
        // Another technology takes its place, and the way back stands on the line for the month.
        let other = i18n.tr("tech-guided_missile");
        h.query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput))
            .next()
            .expect("the search field")
            .click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        h.event(egui::Event::Text(other.clone()));
        h.run_steps(4);
        settle(&mut h);
        h.query_all(egui_kittest::kittest::by().label(other.as_str()))
            .next()
            .expect("the other card")
            .click();
        h.run_steps(4);
        let (theirs, ours) = (format!("{strip}{other}"), format!("{strip}{name}"));
        if !until(&mut h, |h| says(h, &theirs)) {
            failures.push(format!("{locale}: the goal did not change"));
        }
        fits(&mut h, &format!("{locale} changed"), &mut failures);
        let undo = i18n.tr("research-undo");
        h.query_all(egui_kittest::kittest::by().label(undo.as_str()))
            .next()
            .expect("the way back")
            .click();
        h.run_steps(4);
        if !until(&mut h, |h| says(h, &ours) && !says(h, &undo)) {
            failures.push(format!("{locale}: the goal did not come back"));
        }
        // What stops the way opens the nuclear programme, in the defence folder.
        h.query_all(egui_kittest::kittest::by().label(programme))
            .next()
            .expect("the way to the programme")
            .click();
        h.run_steps(4);
        settle(&mut h);
        let page = i18n.tr("programme-title");
        if says(&h, &ours) || !says(&h, &page) {
            failures.push(format!("{locale}: the programme did not open"));
        }
        // And back to the research, from the top of the page.
        let back = format!("‹ {}", i18n.tr("research-title"));
        h.query_all(egui_kittest::kittest::by().label(back.as_str()))
            .next()
            .expect("the way back to the research")
            .click();
        h.run_steps(4);
        settle(&mut h);
        if !says(&h, &ours) {
            failures.push(format!("{locale}: the research did not come back"));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
