//! A land law that takes hold little by little (switch `laws_take_hold`), read in the folder of
//! the laws: the part of the country it already holds in, the parts still under the former laws
//! and what slows it, with no text over another at 1280 × 720 and 1600 × 900 in both languages.

mod common;
use common::layout::*;
#[path = "common/law_hold_case.rs"]
mod law_hold_case;
#[path = "common/rules_env.rs"]
mod rules_env;

use bf_client::app::Transition;
use bf_client::saves;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn open(s: &bf_sim::game::Session, locale: &str) -> (H, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!("bf-law-hold-{locale}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut save = saves::create(&user.join("saves"), "Leis", 7, Date::new(1925, 1, 1)).unwrap();
    save.meta.player = Some("BRA".into());
    let world = s.save("test", "law hold").unwrap();
    std::fs::write(save.dir.join(saves::WORLD_FILE), world).unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    settle(&mut h);
    (h, user)
}

/// Clicks the button whose name starts with `part`, brought into sight.
fn press(h: &mut H, part: &str) {
    let find = |h: &H, act: fn(&egui_kittest::Node<'_>)| {
        let button = by()
            .role(egui::accesskit::Role::Button)
            .label_contains(part);
        let found = h.query_all(button).find(|n| {
            let label = n.accesskit_node().label();
            label.is_some_and(|l| l.starts_with(part))
        });
        act(&found.unwrap_or_else(|| panic!("no button {part:?}")));
    };
    find(h, |n| n.scroll_to_me());
    h.run_steps(20);
    find(h, |n| n.click());
    h.run_steps(8);
    settle(h);
}

#[test]
fn a_law_that_takes_hold_reads_its_parts() {
    let env = rules_env::rules_env();
    env.set(law_hold_case::RULES);
    let data = law_hold_case::data(&root());
    // Changed halfway: the country lives under three laws at once.
    let parts = [
        ("great_estates", 50),
        ("freehold_farming", 27),
        ("land_reform", 23),
    ];
    let s = law_hold_case::brazil(&data, &parts);
    let mut failures = Vec::new();
    for (locale, group, other, reads, title) in [
        (
            "pt-BR",
            "Posse da terra: ",
            "Latifúndio",
            [
                "Já vale em",
                "Ainda sob Latifúndio",
                "Ainda sob Propriedade livre da terra",
                "No país inteiro",
                "O que atrasa",
            ],
            "Se entrasse em vigor hoje",
        ),
        (
            "en",
            "Land tenure: ",
            "Great estates",
            [
                "Already holds in",
                "Still under Great estates",
                "Still under Freehold farming",
                "In the whole country",
                "What slows it",
            ],
            "If it came into force today",
        ),
    ] {
        let (mut h, user) = open(&s, locale);
        h.key_press(egui::Key::L);
        h.run_steps(8);
        settle(&mut h);
        press(&mut h, group);
        // The captions are drawn in capitals.
        let has = |h: &H, part: &str| {
            let part = part.to_lowercase();
            nodes(h)
                .iter()
                .any(|n| n.label.to_lowercase().contains(&part))
        };
        let look = |h: &mut H, what: &str, failures: &mut Vec<String>| {
            for (w, hh) in [(1280.0, 720.0), (1600.0, 900.0)] {
                h.set_size(egui::vec2(w, hh));
                h.run_steps(4);
                let c = format!("{locale} {what} {w}×{hh}");
                failures.extend(check(h, &c));
                failures.extend(no_overlapping_text(h, &c));
            }
        };
        for part in reads {
            if !has(&h, part) {
                failures.push(format!("{locale}: no \"{part}\""));
            }
        }
        look(&mut h, "law in force", &mut failures);
        // A law only looked at says so, and has no part of the country yet.
        press(&mut h, other);
        if !has(&h, title) || has(&h, reads[0]) {
            failures.push(format!("{locale}: {other} reads as in force"));
        }
        look(&mut h, "law looked at", &mut failures);
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
