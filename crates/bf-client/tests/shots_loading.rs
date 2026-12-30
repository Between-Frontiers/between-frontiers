//! Prints of a campaign being opened and of the budget on its first day, and where the time of the
//! opening goes. `cargo test --release -p bf-client --test shots_loading -- --ignored --nocapture`;
//! images in `target/screenshots/loading/`.

#[path = "common/shots.rs"]
mod shots;

use std::time::{Duration, Instant};

use bf_client::app::Transition;
use bf_client::saves::{self, Save};
use bf_client::screens::{Screen, loading};
use egui::accesskit::Role;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

type H = egui_kittest::Harness<'static, bf_client::App>;

const THEME: &str = "loading";

fn campaign(user: &std::path::Path, tag: &str) -> Save {
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Ordem e Progresso", 7, start).unwrap();
    save.meta.player = Some(tag.into());
    saves::write(&save).unwrap();
    save
}

fn home(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bf-shots-loading-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn load(h: &mut H, save: Save) {
    let ctx = h.ctx.clone();
    h.state_mut().load(save, None, &ctx);
}

/// The loading screen as it stands at a stage after a time, whatever the machine takes.
fn held(h: &mut H, name: &str, stage: usize, ms: u64) {
    let Screen::Loading(state) = &mut h.state_mut().screen else {
        panic!("not loading");
    };
    state.held = Some((stage, Duration::from_millis(ms)));
    h.run_steps(2);
    shot(h, THEME, name);
}

fn go_on(h: &mut H) {
    if let Screen::Loading(state) = &mut h.state_mut().screen {
        state.held = None;
    }
    let since = Instant::now();
    while matches!(h.state().screen, Screen::Loading(_)) {
        assert!(since.elapsed().as_secs() < 120, "never loaded");
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn a_campaign_opening() {
    for (locale, budget) in [("pt-BR", "Orçamento"), ("en", "Budget")] {
        for (w, height) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            let dir = home(&format!("{locale}-{w}"));
            let mut h = harness(dir.clone(), locale, egui::vec2(w, height));
            h.run_steps(4);
            let save = campaign(&dir, "BRA");
            load(&mut h, save.clone());
            let name = |what: &str| format!("{what}-{w}-{locale}");
            held(&mut h, &name("700-short"), 0, 300);
            held(&mut h, &name("701-loading"), 1, 1500);
            held(&mut h, &name("702-long"), 2, 6200);
            go_on(&mut h);
            let ctx = h.ctx.clone();
            let point = if locale == "en" {
                "Before the crisis"
            } else {
                "Antes da crise"
            };
            h.state_mut().load(save.clone(), Some(point.into()), &ctx);
            held(&mut h, &name("703-point"), 1, 1500);
            go_on(&mut h);
            // A saved world that cannot be read, one that is gone, then a campaign made anew.
            let world = save.dir.join(saves::WORLD_FILE);
            std::fs::write(&world, b"not a world").unwrap();
            load(&mut h, save.clone());
            go_on(&mut h);
            h.run_steps(4);
            shot(&mut h, THEME, &name("704-not-opened"));
            std::fs::remove_file(&world).unwrap();
            load(&mut h, save.clone());
            go_on(&mut h);
            h.run_steps(4);
            shot(&mut h, THEME, &name("706-world-missing"));
            assert!(!world.exists(), "a world took the lost one's place");
            // As just created: the first opening marked the file, not this copy.
            saves::write(&save).unwrap();
            load(&mut h, save);
            go_on(&mut h);
            h.run_steps(8);
            h.key_press(egui::Key::G);
            h.run_steps(6);
            // The tab: another part of the page has the same name.
            let tab = h.query_all(by().role(Role::Button).label(budget)).next();
            tab.expect("the tab of the budget").click();
            h.run_steps(8);
            shot(&mut h, THEME, &name("705-first-day"));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// The time of each stage, and of the frames before, during and after the opening.
#[test]
#[ignore = "a measure: needs a GPU (or software Vulkan) and a quiet machine"]
fn where_the_time_goes() {
    let dir = home("times");
    let mut h = harness(dir.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    h.render().expect("render");
    let ctx = h.ctx.clone();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let frame = |h: &mut H| {
        let t = Instant::now();
        h.run_steps(1);
        let ui = t.elapsed();
        h.render().expect("render");
        (ms(ui), ms(t.elapsed()))
    };
    for kind in ["new", "saved"] {
        for round in 0..3 {
            let save = if kind == "new" {
                campaign(&dir.join(format!("{round}")), "BRA")
            } else {
                let mut all = saves::list(&dir.join(format!("{round}/saves")));
                all.pop().expect("the campaign of the first pass")
            };
            // What the old way kept the frame for, stage by stage.
            if kind == "saved" {
                let paths = &h.state().shared.paths;
                let ready = loading::prepare(&paths.data, save.clone(), &ctx, |_| {}).unwrap();
                for (stage, took) in &ready.took {
                    println!("{kind} {round} {stage:?}: {:.0} ms", ms(*took));
                }
                let t = Instant::now();
                h.state_mut().apply(Transition::Game(save.clone()), &ctx);
                println!(
                    "{kind} {round} at once, one frame: {:.0} ms",
                    ms(t.elapsed())
                );
                h.state_mut().apply(Transition::Menu, &ctx);
                h.run_steps(2);
            } else {
                let fresh = campaign(&dir.join(format!("{round}-stages")), "BRA");
                let paths = &h.state().shared.paths;
                let ready = loading::prepare(&paths.data, fresh, &ctx, |_| {}).unwrap();
                for (stage, took) in &ready.took {
                    println!("{kind} {round} {stage:?}: {:.0} ms", ms(*took));
                }
            }
            let t = Instant::now();
            load(&mut h, save);
            println!("{kind} {round} the click: {:.1} ms", ms(t.elapsed()));
            let mut worst = (0.0f64, 0.0f64);
            let mut frames = 0;
            while matches!(h.state().screen, Screen::Loading(_)) {
                let (ui, all) = frame(&mut h);
                worst = (worst.0.max(ui), worst.1.max(all));
                frames += 1;
            }
            println!(
                "{kind} {round} loading: {:.0} ms, {frames} frames, worst {:.1} ms (ui), {:.1} ms (drawn)",
                ms(t.elapsed()),
                worst.0,
                worst.1
            );
            for k in 0..4 {
                let (ui, all) = frame(&mut h);
                println!("{kind} {round} game frame {k}: {ui:.1} ms (ui), {all:.1} ms (drawn)");
            }
            let t = Instant::now();
            h.state_mut().apply(Transition::Menu, &ctx);
            println!("{kind} {round} leaving: {:.1} ms", ms(t.elapsed()));
            h.run_steps(2);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
