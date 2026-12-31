//! FN16: the pacts other countries left read in the agreements screen, and the overview warns
//! when one was with the player's country: Romania, played, after Yugoslavia broke their pact in
//! January 1925 (`common/exit_case.rs`). The click opens the agreements screen, where the ended
//! agreement's line tells the exit, once (UD3). Without the switch, no warning. Both languages, 960 × 540 to 4K.

mod common;
use common::layout::*;
#[path = "common/exit_case.rs"]
mod exit_case;
#[path = "common/rules_env.rs"]
mod rules_env;

use bf_client::app::Transition;
use bf_client::saves;
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn has(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

fn open(s: &bf_sim::game::Session, locale: &str) -> (H, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!("bf-exit-{locale}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut save = saves::create(&user.join("saves"), "Romênia", 7, Date::new(1925, 2, 1)).unwrap();
    save.meta.player = Some("ROM".into());
    std::fs::write(
        save.dir.join(saves::WORLD_FILE),
        s.save("test", "exit").unwrap(),
    )
    .unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    (h, user)
}

/// Runs frames until `part` shows; true when it did.
fn wait(h: &mut H, part: &str) -> bool {
    until(h, |h| has(h, part))
}

/// The sheet of the notice with the folder moved `right` of the rack: on the `side` of it that has room, whole
/// on the screen; with room on neither it lies over the folder and Escape folds it. It ends out in
/// the first two cases and folded in the last.
fn beside_the_folder(h: &mut H, warning: &str, right: f32, side: &str) -> Result<(), String> {
    use bf_client::hud::{FOLDER, Moved, WindowPlace};
    use egui::accesskit::Role;
    let find = |h: &H, ok: &dyn Fn(&Node) -> bool| nodes(h).into_iter().find(ok).map(|n| n.rect);
    // From the left of the room beside the rack; the places count from its middle.
    let margin = bf_ui_kit::tokens::space::LG;
    let rack = find(h, &|n| n.label == "folders").ok_or("no rack")?;
    let room = h.ctx.content_rect().right() - rack.right() - 2.0 * margin;
    let place = WindowPlace {
        moved: Some(Moved::of(egui::vec2(right - room / 2.0, 0.0), 1040.0)),
        size: None,
    };
    h.state_mut().shared.hud.layout.set_folder(FOLDER, place);
    h.event(egui::Event::PointerGone);
    h.run_steps(8);
    let sheet = |h: &H| find(h, &|n| n.role == Role::Window && n.label == "notice");
    if let Some(s) = sheet(h) {
        return Err(format!("a sheet with the pointer away: {s:?}"));
    }
    let disc =
        |n: &Node| n.role == Role::Button && n.label.contains(warning) && n.rect.top() < 80.0;
    let disc = find(h, &disc).ok_or("no disc")?;
    let folder = |n: &Node| {
        matches!(n.role, Role::Window | Role::Pane) && (n.rect.width() - 1040.0).abs() < 1.0
    };
    let folder = find(h, &folder).ok_or("no folder")?;
    h.event(egui::Event::PointerMoved(disc.center()));
    h.run_steps(4);
    let out = sheet(h).ok_or("the disc shows no sheet")?;
    if !h.ctx.content_rect().contains_rect(out) {
        return Err(format!("{out:?} off the screen"));
    }
    let lies = if out.left() >= folder.right() {
        "right"
    } else if out.right() <= folder.left() {
        "left"
    } else {
        "over"
    };
    if lies != side {
        return Err(format!("{out:?} lies {lies}, folder {folder:?}"));
    }
    if side == "over" {
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        if let Some(s) = sheet(h) {
            return Err(format!("Escape does not fold {s:?}"));
        }
        if find(h, &|n| n.rect == folder).is_none() {
            return Err("Escape closed the folder too".into());
        }
        return Ok(());
    }
    // The way from the disc to a sheet that lies aside does not fold it.
    let to = out.center_top() + egui::vec2(0.0, 12.0);
    for k in 1..=4 {
        let at = disc.center().lerp(to, k as f32 / 4.0);
        h.event(egui::Event::PointerMoved(at));
        h.run_steps(2);
        if sheet(h).is_none() {
            return Err(format!(
                "the sheet folds with the pointer on its way, at {at:?}"
            ));
        }
    }
    Ok(())
}

/// The view: with the switch, Yugoslavia's exit, the player's among the partners; seen from
/// Poland, the same exit not its own; off, nothing read.
#[test]
fn the_exits_are_read_with_the_switch() {
    let env = rules_env::rules_env();
    for (player, ours) in [("ROM", true), ("POL", false)] {
        env.set(exit_case::RULES);
        let data = bf_sim::data::GameData::load(&root()).expect("game data");
        let s = exit_case::exit(&data, player);
        let v = bf_client::agreements_view::read(s.world(), player, (1925, 1), false, true)
            .expect("the view");
        let exits = v.exits.expect("read with the switch");
        println!("{player}: {exits:?}");
        let x = exits
            .iter()
            .find(|x| x.by == "YUG" && x.agreement == "rom_yug_alliance")
            .expect("Yugoslavia left the pact");
        assert_eq!(x.ours, ours, "{player}");
        assert!(x.value > 0.0, "valued");
        assert!(x.partners.iter().any(|p| p == "ROM"));
    }
    env.set(exit_case::OFF);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = exit_case::exit(&data, "ROM");
    let v = bf_client::agreements_view::read(s.world(), "ROM", (1925, 1), false, false)
        .expect("the view");
    assert!(v.exits.is_none());
}

#[test]
fn the_exit_reads_in_the_overview_and_the_agreements() {
    let env = rules_env::rules_env();
    let mut failures = Vec::new();
    env.set(exit_case::RULES);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = exit_case::exit(&data, "ROM");
    for (locale, warning, section, line) in [
        (
            "pt-BR",
            "Pacto rompido",
            "Encerrados",
            "saiu sem aviso, contra",
        ),
        ("en", "Pact broken", "Ended", "left without notice, against"),
    ] {
        let (mut h, user) = open(&s, locale);
        if !wait(&mut h, warning) {
            failures.push(format!("{locale}: no warning \"{warning}\""));
        }
        for (w, hh) in [
            (960.0, 540.0),
            (1280.0, 720.0),
            (1600.0, 900.0),
            (3840.0, 2160.0),
        ] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            let c = format!("{locale} {w}×{hh} partner left");
            failures.extend(check(&h, &c));
            failures.extend(no_overlapping_text(&h, &c));
        }
        h.set_size(egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        let clicked = h
            .query_all(egui_kittest::kittest::by().label_contains(warning))
            .next()
            .map(|n| n.click())
            .is_some();
        h.run_steps(6);
        if !clicked || !wait(&mut h, section) || !has(&h, line) {
            failures.push(format!(
                "{locale}: the click did not open the exits (clicked {clicked})"
            ));
        }
        // UD3: told once, on the agreement's line, and not again clause by clause.
        for again in ["Iugoslávia quebrou", "Yugoslavia broke"] {
            if has(&h, again) {
                failures.push(format!("{locale}: the exit again among the breaches"));
            }
        }
        for (w, hh) in [(960.0, 540.0), (1600.0, 900.0), (3840.0, 2160.0)] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            let c = format!("{locale} {w}×{hh} agreements exits");
            failures.extend(check(&h, &c));
            failures.extend(no_overlapping_text(&h, &c));
        }
        h.set_size(egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        for (right, side) in [(0.0, "right"), (466.0, "left"), (200.0, "over")] {
            if let Err(e) = beside_the_folder(&mut h, warning, right, side) {
                failures.push(format!("{locale} folder moved {right} right: {e}"));
            }
            let c = format!("{locale} folder moved {right} right");
            failures.extend(check(&h, &c));
            failures.extend(no_overlapping_text(&h, &c));
        }
        // A clause's own end reads as a date, not as the data keeps it.
        if has(&h, "1929-08-06") {
            failures.push(format!("{locale}: a date as in the data"));
        }
        let _ = std::fs::remove_dir_all(&user);
    }
    // Off: no warning.
    env.set(exit_case::OFF);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = exit_case::exit(&data, "ROM");
    let (mut h, user) = open(&s, "pt-BR");
    // A fixed time on purpose: it proves that the warning never comes.
    for _ in 0..80 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
    if has(&h, "Pacto rompido") {
        failures.push("off: the warning shows".into());
    }
    let _ = std::fs::remove_dir_all(&user);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
