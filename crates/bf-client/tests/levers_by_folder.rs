//! In the player's own game (`data/profiles/play.ron`) no lever stands on a "historical rule": the
//! income tax, the war economy, the composition, the officers' school, the army's freight and the
//! expedition say which folder decides them, are taken and handed back, and the old words are on no
//! folder of the government and not in the war window, in either language.

mod common;
use common::layout::{app, root};
#[path = "common/colonial_case.rs"]
mod colonial_case;
#[path = "common/lever_case.rs"]
mod lever_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/war_case.rs"]
mod war_case;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::forces;
use bf_client::screens::government::Tab;
use bf_sim::game::Session;
use laplace_schelling::calendar::Date;
use lever_case::*;

/// What the levers of old said.
const OLD: [&str; 3] = [
    "regra histórica",
    "historical rule",
    "pela regra, o exército",
];

fn open(s: &Session, tag: &str, locale: &str) -> (H, std::path::PathBuf) {
    let user =
        std::env::temp_dir().join(format!("bf-levers-{tag}-{locale}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Alavancas", 7, start).unwrap();
    save.meta.player = Some(tag.into());
    save.meta.date = s.clock().date;
    std::fs::write(
        save.dir.join(saves::WORLD_FILE),
        s.save("test", "levers").unwrap(),
    )
    .unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    common::layout::settle(&mut h);
    (h, user)
}

/// Takes and hands back the levers; no old word on the way.
fn levers(h: &mut H, which: &[(Place, &str)], case: &str, failures: &mut Vec<String>) {
    for (place, name) in which {
        go(h, *place);
        let (take, back) = (button(h, name, true), button(h, name, false));
        if !has(h, &take) || has(h, &back) {
            failures.push(format!("{case}: no \"{take}\""));
            continue;
        }
        for (press_it, then) in [(&take, &back), (&back, &take)] {
            press(h, press_it);
            if !has(h, then) || has(h, press_it) {
                failures.push(format!("{case}: \"{press_it}\" did not lead to \"{then}\""));
            }
            for t in told(h, &OLD) {
                failures.push(format!("{case}, {name}: {t}"));
            }
        }
    }
}

#[test]
fn no_lever_of_the_players_game_stands_on_the_historical_rule() {
    let _env = rules_env::rules_env();
    // SAFETY: the only test of this binary; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let data = war_case::played(&root());
    let brazil = war_case::brazil_at_war(&data);
    let (britain, _) = colonial_case::malaya(&data);
    let mut failures = Vec::new();
    for locale in ["pt-BR", "en"] {
        let (mut h, user) = open(&brazil, "BRA", locale);
        for tab in Tab::ALL {
            go(&mut h, Place::Folder(tab));
            for t in told(&h, &OLD) {
                failures.push(format!("{locale} {tab:?}: {t}"));
            }
        }
        for page in forces::Page::ALL {
            go(&mut h, Place::Folder(Tab::Forces));
            forces::open_page(&h.ctx, page);
            settle(&mut h);
            for t in told(&h, &OLD) {
                failures.push(format!("{locale} {page:?}: {t}"));
            }
        }
        // The tip of the customs revenue, seen only under the pointer.
        let tip = tr(&h, "gov-tip-customs").to_lowercase();
        if OLD.iter().any(|w| tip.contains(w)) {
            failures.push(format!("{locale}: {tip}"));
        }
        levers(&mut h, &BRAZIL, locale, &mut failures);
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
        let (mut h, user) = open(&britain, "GBR", locale);
        levers(&mut h, &BRITAIN, locale, &mut failures);
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
