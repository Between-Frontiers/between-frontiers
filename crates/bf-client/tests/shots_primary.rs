//! Prints of the week's primary result in the country figures, its tip and the budget's chart:
//! a surplus, a deficit, and a surplus the interest eats, with the switches of the player's game.
//! `cargo test -p bf-client --test shots_primary -- --ignored`; images in
//! `target/screenshots/primary/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::budget_weeks::Week;
use bf_client::screens::Screen;
use bf_sim::game::{GameCommand, Session};
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "primary";
const TAG: &str = "GBR";
const SMALL: egui::Vec2 = egui::vec2(1280.0, 720.0);
const LARGE: egui::Vec2 = egui::vec2(1600.0, 900.0);

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn week(world: &bf_sim::game::GameWorld) -> (f64, f64) {
    let ci = world.countries.iter().position(|(_, c)| c.tag == TAG);
    let ci = ci.expect("the country");
    let b = &world.econ.markets[ci].budget;
    let primary = bf_client::government::primary(b);
    (primary, primary - b.interest.to_f64_lossy())
}

/// The first campaign, over income taxes from low to high, whose accounts settle as `want` asks.
fn campaign(want: impl Fn(f64, f64) -> bool) -> Session {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut said = Vec::new();
    for tax in (0..=12).map(|k| k * 40) {
        let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
        s.submit(GameCommand::SetTaxRates {
            tag: TAG.into(),
            rates: Some([tax / 2, tax, tax + 100]),
        });
        s.sim.run_until(Date::new(1925, 5, 1));
        let (primary, after) = week(s.world());
        said.push((tax, primary, after));
        if want(primary, after) {
            println!("tax {tax}: primary {primary:.0}, after interest {after:.0}");
            return s;
        }
    }
    panic!("no such accounts: {said:?}");
}

fn weeks(h: &H) -> Vec<Week> {
    match &h.state().screen {
        Screen::Game(g) => g.snapshot().weeks.shown().to_vec(),
        _ => Vec::new(),
    }
}

/// Lets the game run until `n` weeks are on the chart and the last is as `want` asks.
fn play(h: &mut H, n: usize, want: impl Fn(&Week) -> bool) {
    h.key_press(egui::Key::Num5);
    h.run_steps(2);
    h.key_press(egui::Key::Space);
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(240) {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
        let seen = weeks(h);
        if seen.len() >= n && seen.last().is_some_and(&want) {
            break;
        }
    }
    h.key_press(egui::Key::Space);
    settle(h);
    println!("{} weeks, the last {:?}", weeks(h).len(), weeks(h).last());
}

fn block(h: &H, name: &str) -> egui::Pos2 {
    let start = format!("{name}: ");
    let all = h.query_all(by().label_contains(&start));
    let mut found: Vec<egui::Rect> = all.map(|n| n.rect()).collect();
    found.sort_by(|a, b| a.top().total_cmp(&b.top()));
    found.first().expect("the block").center()
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_week_in_the_country_figures() {
    let _env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let user = std::env::temp_dir().join(format!("bf-shots-primary-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    type Want = fn(f64, f64) -> bool;
    let cases: [(&str, Want); 3] = [
        ("surplus", |_, after| after > 0.0),
        ("deficit", |primary, _| primary < 0.0),
        ("eaten", |primary, after| primary > 0.0 && after < 0.0),
    ];
    let mut missed = Vec::new();
    for (case, want) in cases {
        let session = campaign(want);
        for (locale, size, name) in [
            ("pt-BR", LARGE, "Resultado primário da semana"),
            ("pt-BR", SMALL, "Resultado primário da semana"),
            ("en", SMALL, "Primary result of the week"),
        ] {
            let (wide, tall) = (size.x as i32, size.y as i32);
            let dir = user.join(format!("{case}-{locale}-{wide}"));
            let save = write_campaign(&dir, &session, case, TAG);
            let mut h = harness(dir, locale, size);
            open(&mut h, save);
            settle(&mut h);
            let print = |h: &mut H, what: &str| {
                shot(h, THEME, &format!("{case}-{what}-{locale}-{wide}x{tall}"));
            };
            // One size sees the chart grow whole; the others, the start of it.
            if size == LARGE {
                print(&mut h, "opened");
                play(&mut h, 26, |w| want(w.primary, w.balance()));
            } else {
                play(&mut h, 8, |w| want(w.primary, w.balance()));
            }
            let last = weeks(&h).last().copied().expect("a week");
            if !want(last.primary, last.balance()) {
                missed.push(format!("{case} {locale} {wide}: {last:?}"));
            }
            print(&mut h, "bar");
            let at = block(&h, name);
            h.hover_at(at);
            settle(&mut h);
            print(&mut h, "tip");
            h.drag_at(at);
            h.drop_at(at);
            h.run_steps(4);
            h.hover_at(egui::pos2(4.0, size.y - 4.0));
            settle(&mut h);
            print(&mut h, "budget");
        }
    }
    unsafe { std::env::remove_var("BF_PROFILE") };
    let _ = std::fs::remove_dir_all(&user);
    assert!(missed.is_empty(), "{missed:?}");
}
