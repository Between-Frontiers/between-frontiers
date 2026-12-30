//! The window's bar the game draws where the system draws none (`bf_client::window_bar`): its
//! three buttons and its empty part ask the system for the right thing, everything else of the
//! game stays under it, and closing the window writes the campaign first.
//! Prints: `cargo test -p bf-client --release --test window_bar -- --ignored`; images in
//! `target/screenshots/window-bar/`.

mod common;
use common::layout::*;
#[path = "common/shots.rs"]
mod shots;

use bf_client::app::Transition;
use bf_client::{saves, window_bar};
use bf_ui_kit::window_bar::HEIGHT;
use egui::{ViewportCommand, ViewportEvent, ViewportId, pos2, vec2};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn folder(name: &str) -> std::path::PathBuf {
    let user = std::env::temp_dir().join(format!("bf-window-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    user
}

/// The bar on: the harness does not call the hook that gives egui its room.
fn with_bar(h: &mut H) {
    h.state_mut().own_bar = true;
    h.input_mut().safe_area_insets = Some(window_bar::insets(true));
    h.run_steps(4);
}

fn play(h: &mut H, user: &std::path::Path) -> std::path::PathBuf {
    let mut save = saves::create(&user.join("saves"), "Brasil", 7, Date::new(1925, 1, 1)).unwrap();
    save.meta.player = Some("BRA".into());
    saves::write(&save).unwrap();
    let world = save.dir.join(saves::WORLD_FILE);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(8);
    world
}

fn asked(h: &H) -> Vec<ViewportCommand> {
    h.output().viewport_output[&ViewportId::ROOT]
        .commands
        .clone()
}

/// Presses at `from` and lets go at `to`; everything asked of the window on the way.
fn press(h: &mut H, from: egui::Pos2, to: egui::Pos2) -> Vec<ViewportCommand> {
    let mut out = Vec::new();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for event in [
        egui::Event::PointerMoved(from),
        button(from, true),
        egui::Event::PointerMoved(to),
        button(to, false),
    ] {
        h.input_mut().events.push(event);
        h.run_steps(1);
        out.extend(asked(h));
    }
    out
}

#[test]
fn each_button_asks_for_its_own_thing() {
    let user = folder("buttons");
    let mut h = app(user.clone(), "pt-BR", vec2(1280.0, 720.0 + HEIGHT));
    with_bar(&mut h);
    let at = |h: &H, label: &str| {
        let all = nodes(h);
        let n = all.iter().find(|n| n.label == label);
        n.unwrap_or_else(|| panic!("no {label}")).rect.center()
    };
    for (label, wanted) in [
        ("Minimizar", ViewportCommand::Minimized(true)),
        ("Maximizar", ViewportCommand::Maximized(true)),
        ("Fechar o jogo", ViewportCommand::Close),
    ] {
        let p = at(&h, label);
        let got = press(&mut h, p, p);
        assert_eq!(got, [wanted], "{label}");
    }
    let mid = pos2(300.0, HEIGHT / 2.0);
    let got = press(&mut h, mid, mid + vec2(40.0, 0.0));
    assert_eq!(got, [ViewportCommand::StartDrag], "the empty part moves");
    let corner = pos2(1278.0, 718.0 + HEIGHT);
    let got = press(&mut h, corner, corner);
    let way = egui::ResizeDirection::SouthEast;
    assert_eq!(
        got,
        [ViewportCommand::BeginResize(way)],
        "the corner resizes"
    );
    let _ = std::fs::remove_dir_all(&user);
}

/// The menu and a campaign, on the smallest window and on a common one: all under the bar.
#[test]
fn the_game_stays_under_the_bar() {
    let user = folder("under");
    let mut h = app(user.clone(), "pt-BR", vec2(1280.0, 720.0 + HEIGHT));
    with_bar(&mut h);
    let mut wrong = Vec::new();
    let mut look = |h: &mut H, what: &str| {
        for (w, tall) in [(1280.0, 720.0), (960.0, 540.0)] {
            h.set_size(vec2(w, tall + HEIGHT));
            h.run_steps(6);
            // The bar and the edges that resize the window are over the game's own room.
            let own = [
                "Button \"Minimizar\"",
                "Button \"Maximizar\"",
                "Button \"Fechar o jogo\"",
                "Unknown \"\"",
            ];
            let faults = check(h, &format!("{what} {w}×{tall}")).into_iter();
            wrong.extend(faults.filter(|f| {
                !(f.ends_with("off the screen down")
                    && f.contains(" 0.0] - [")
                    && own.iter().any(|o| f.contains(o)))
            }));
            for n in nodes(h) {
                let ours = ["Minimizar", "Maximizar", "Fechar o jogo"].contains(&n.label.as_str());
                let named = !n.label.is_empty() && !n.scrolled;
                if named && !ours && n.rect.is_positive() && n.rect.top() < HEIGHT - 0.5 {
                    wrong.push(format!(
                        "{what} {w}: {} {:?} under the bar",
                        n.label, n.rect
                    ));
                }
            }
        }
    };
    look(&mut h, "menu");
    play(&mut h, &user);
    look(&mut h, "game");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&user);
}

/// The system says the window was asked to close; whether the game kept it open.
fn kept_open(h: &mut H) -> bool {
    let root = h.input_mut().viewports.entry(ViewportId::ROOT);
    root.or_default().events.push(ViewportEvent::Close);
    h.run_steps(1);
    asked(h).contains(&ViewportCommand::CancelClose)
}

fn click(h: &mut H, label: &str) -> Vec<ViewportCommand> {
    let all = nodes(h);
    let n = all.iter().find(|n| n.label == label);
    let p = n.unwrap_or_else(|| panic!("no {label}")).rect.center();
    press(h, p, p)
}

/// The window closes with the campaign written, whoever asked: the button or the system. Where
/// it cannot be written the player tries again, closes without it, or stays.
#[test]
fn closing_the_window_writes_the_campaign() {
    let user = folder("close");
    let mut h = app(user.clone(), "pt-BR", vec2(960.0, 540.0));
    let world = play(&mut h, &user);
    let _ = std::fs::remove_file(&world);
    assert!(!kept_open(&mut h), "the window was kept open");
    assert!(world.is_file(), "the campaign was not written");

    std::fs::remove_file(&world).unwrap();
    std::fs::create_dir(&world).unwrap();
    assert!(kept_open(&mut h), "it closed without the campaign");
    h.run_steps(2);
    let wrong = check(&h, "the question");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(click(&mut h, "Continuar jogando"), []);
    h.run_steps(2);
    assert!(!nodes(&h).iter().any(|n| n.label == "Tentar de novo"));

    // Again while it still fails: the question comes back. Then it can be written, and it closes.
    assert!(kept_open(&mut h));
    h.run_steps(2);
    assert_eq!(click(&mut h, "Tentar de novo"), [ViewportCommand::Close]);
    assert!(kept_open(&mut h), "it still cannot be written");
    h.run_steps(2);
    std::fs::remove_dir(&world).unwrap();
    assert_eq!(click(&mut h, "Tentar de novo"), [ViewportCommand::Close]);
    assert!(!kept_open(&mut h));
    assert!(world.is_file(), "the second try did not write it");

    // Without saving: it closes though it cannot be written.
    std::fs::remove_file(&world).unwrap();
    std::fs::create_dir(&world).unwrap();
    assert!(kept_open(&mut h));
    h.run_steps(2);
    assert_eq!(click(&mut h, "Fechar sem gravar"), [ViewportCommand::Close]);
    assert!(!kept_open(&mut h), "the player is held");
    let _ = std::fs::remove_dir_all(&user);
}

/// In the menu, and while a campaign loads, there is nothing to write: it closes at once.
#[test]
fn without_a_campaign_it_closes_at_once() {
    let user = folder("menu");
    let mut h = app(user.clone(), "pt-BR", vec2(1280.0, 720.0));
    h.run_steps(2);
    assert!(!kept_open(&mut h), "held in the menu");
    let mut save = saves::create(&user.join("saves"), "Brasil", 7, Date::new(1925, 1, 1)).unwrap();
    save.meta.player = Some("BRA".into());
    saves::write(&save).unwrap();
    let world = save.dir.join(saves::WORLD_FILE);
    let ctx = h.ctx.clone();
    h.state_mut().load(save, None, &ctx);
    let loading = |h: &H| matches!(h.state().screen, bf_client::screens::Screen::Loading(_));
    assert!(loading(&h));
    assert!(!kept_open(&mut h), "held while loading");
    assert!(!world.exists(), "a campaign half loaded was written");
    let _ = std::fs::remove_dir_all(&user);
}

/// Closed while the simulation writes another save: both end whole, the restore point is in the
/// list, nothing is left halfway and the campaign opens again.
#[test]
fn a_save_in_flight_ends_whole() {
    let user = folder("flight");
    let mut h = app(user.clone(), "pt-BR", vec2(1280.0, 720.0));
    let world = play(&mut h, &user);
    let app = h.state_mut();
    app.shared.settings.point_before_risk = true;
    let bf_client::screens::Screen::Game(game) = &mut app.screen else {
        panic!("no campaign");
    };
    let reason = bf_client::points::Reason::CloseFactory;
    game.restore_point_before(&app.shared, reason);
    assert!(!kept_open(&mut h));
    let dir = world.parent().unwrap();
    let save = saves::list(&user.join("saves")).remove(0);
    let points = bf_client::points::list(&save);
    assert_eq!(points.len(), 1, "the point is not in the list");
    assert!(bf_client::points::save_path(&save, &points[0].id).is_file());
    let mut folders = vec![dir.to_owned()];
    while let Some(d) = folders.pop() {
        for f in std::fs::read_dir(d).unwrap().map(|f| f.unwrap().path()) {
            assert!(f.extension().is_none_or(|e| e != "tmp"), "halfway: {f:?}");
            if f.is_dir() {
                folders.push(f);
            }
        }
    }
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    assert!(matches!(
        h.state().screen,
        bf_client::screens::Screen::Game(_)
    ));
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn prints() {
    let user = folder("prints");
    let mut h = shots::harness(user.clone(), "pt-BR", vec2(1280.0, 720.0 + HEIGHT));
    with_bar(&mut h);
    shots::shot(&mut h, "window-bar", "1-menu");
    play(&mut h, &user);
    shots::shot(&mut h, "window-bar", "2-game");
    h.input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .maximized = Some(true);
    h.set_size(vec2(1920.0, 1080.0));
    h.hover_at(pos2(1898.0, 15.0));
    shots::shot(&mut h, "window-bar", "3-maximized-close-hover");
    let _ = std::fs::remove_dir_all(&user);
}
