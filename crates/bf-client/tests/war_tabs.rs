//! The war window with the fronts drawn (switch `fronts`), the Soviet Union at war with Poland and
//! its allies: the order for every front against an enemy is given there, and each front takes its
//! own on the troops' screen, which the window leads to; it says who asks what of whom, and that
//! the fronts disagree. Both fit from 960 × 540 to 4K, in both languages.

mod common;
use common::layout::*;
#[path = "common/rules_env.rs"]
mod rules_env;
use rules_env::rules_env;
#[path = "common/war_case.rs"]
mod war_case;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_client::screens::game::State;
use bf_client::screens::troops;
use bf_client::troops_view::Spot;
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;

const RULES: &str = "forces,crisis,war,fronts";

type App = egui_kittest::Harness<'static, bf_client::App>;

fn game(h: &App) -> &State {
    match &h.state().screen {
        Screen::Game(g) => g,
        _ => panic!("not in a campaign"),
    }
}

fn game_mut(h: &mut App) -> &mut State {
    match &mut h.state_mut().screen {
        Screen::Game(g) => g,
        _ => panic!("not in a campaign"),
    }
}

fn count(h: &App, label: &str) -> usize {
    h.query_all(egui_kittest::kittest::by().label(label))
        .count()
}

fn click(h: &mut App, label: &str, nth: usize) {
    let found = |h: &App, scroll: bool| {
        let n = h
            .query_all(egui_kittest::kittest::by().label(label))
            .nth(nth)
            .unwrap_or_else(|| panic!("no {label}"));
        if scroll {
            n.scroll_to_me();
        } else {
            n.click();
        }
    };
    // A click reaches only what is in sight.
    found(h, true);
    h.run_steps(6);
    found(h, false);
    h.run_steps(4);
}

#[test]
fn the_order_against_an_enemy_and_that_of_one_front() {
    let env = rules_env();
    env.set(RULES);
    let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
    data.switches = bf_sim::game::Switches::parse(RULES).expect("switches");
    let s = war_case::at_war(&data);
    let date = s.clock().date;
    let world = s.save("test", "war tabs").unwrap();
    let mut failures = Vec::new();
    for (locale, against, link, hold, attack, stake) in [
        (
            "pt-BR",
            "contra a Polônia",
            "Abrir as tropas no mapa ›",
            "Segurar",
            "Atacar",
            "União (da Polônia à União Soviética)",
        ),
        (
            "en",
            "against Poland",
            "Open the troops on the map ›",
            "Hold",
            "Attack",
            "Union (from Poland to the Soviet Union)",
        ),
    ] {
        let user =
            std::env::temp_dir().join(format!("bf-war-tabs-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut save =
            saves::create(&user.join("saves"), "Tabs", 7, Date::new(1925, 1, 1)).unwrap();
        save.meta.player = Some("SOV".into());
        save.meta.date = date;
        std::fs::write(save.dir.join(saves::WORLD_FILE), &world).unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 1400.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::W);
        assert!(until(&mut h, |h| count(h, link) > 0), "{locale}: no {link}");
        if !nodes(&h).iter().any(|n| n.label.contains(against)) {
            failures.push(format!("{locale}: the title lacks \"{against}\""));
        }
        if count(&h, stake) != 1 {
            failures.push(format!("{locale}: no \"{stake}\""));
        }
        // One order and one way to the troops for each enemy.
        let enemies = count(&h, link);
        if count(&h, attack) != enemies || count(&h, hold) != enemies {
            failures.push(format!("{locale}: not an order for each of {enemies}"));
        }
        sizes(&mut h, &format!("{locale} war"), &mut failures);

        // The order against the first enemy is that of all its fronts.
        let first = |h: &App| {
            let v = game(h).snapshot().war.clone().expect("the war");
            v.wars[0].fronts[0].clone()
        };
        let enemy = first(&h).enemy;
        let orders = |h: &App, enemy: &str| -> Vec<(u32, bool)> {
            let v = game(h).snapshot().fronts.clone().expect("the fronts");
            let of = v.fronts.iter().filter(|f| f.enemy == enemy);
            of.map(|f| (f.id, f.attack)).collect()
        };
        for (label, want) in [(hold, false), (attack, true)] {
            click(&mut h, label, 0);
            settle(&mut h);
            if !until(&mut h, |h| orders(h, &enemy).iter().all(|o| o.1 == want)) {
                failures.push(format!("{locale}: \"{label}\" is not that of the fronts"));
            }
        }

        // One front holds, on the troops' screen, and the window reads it.
        let (front, _) = orders(&h, &enemy)[0];
        click(&mut h, link, 0);
        if game(&h).troops().is_none() || game(&h).war_window().is_some() {
            failures.push(format!("{locale}: the link does not lead to the troops"));
        }
        let open = troops::Lens::new(Some(Spot::Front(front)));
        game_mut(&mut h).start_troops(open);
        settle(&mut h);
        sizes(&mut h, &format!("{locale} troops"), &mut failures);
        click(&mut h, hold, 0);
        if !until(&mut h, |h| orders(h, &enemy).contains(&(front, false))) {
            failures.push(format!("{locale}: the front does not hold"));
        }
        let one = orders(&h, &enemy).len() == 1;
        if !until(&mut h, |h| first(h).order() == one.then_some(false)) {
            failures.push(format!("{locale}: the window does not read the front"));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn sizes(h: &mut App, name: &str, failures: &mut Vec<String>) {
    for (w, hh) in [
        (960.0, 540.0),
        (1280.0, 720.0),
        (1920.0, 1080.0),
        (3840.0, 2160.0),
        (1600.0, 1400.0),
    ] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        let case = format!("{name} {w}×{hh}");
        failures.extend(check(h, &case));
        failures.extend(no_overlapping_text(h, &case));
    }
}
