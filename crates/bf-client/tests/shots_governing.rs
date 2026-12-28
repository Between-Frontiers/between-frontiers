//! Prints of the Government folder: the page, a group, a movement and the head of government,
//! with its rules on and off, at three sizes.
//! `cargo test -p bf-client --release --test shots_governing -- --ignored`; images in
//! `target/screenshots/governing/`.

#[path = "common/governing_case.rs"]
mod governing_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use governing_case::{RULES, open_folder, press};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "governing";

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_folder_of_who_governs() {
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-governing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let pt = [
        ("", "672-page"),
        ("Trabalhadores: ", "673-group"),
        ("Movimentos", ""),
        ("Fim do trabalho forçado colonial: ", "674-movement"),
    ];
    let wide = pt.map(|(b, n)| (if b == "Movimentos" { "" } else { b }, n));
    let narrow = pt.map(|(b, n)| (if b == "Movimentos" { "Governo" } else { b }, n));
    let head = [("", "672-page"), ("Chefe de governo: ", "675-head")];
    let en = [("", "676-page"), ("Workers: ", "677-group")];
    let off = [("", "678-off"), ("Trabalhadores: ", "679-off-group")];
    for (rules, runs) in [
        (
            RULES,
            &[
                ("GBR", "pt-BR", 1280.0, 720.0, &pt[..]),
                ("GBR", "pt-BR", 1920.0, 1080.0, &wide[..]),
                ("GBR", "pt-BR", 960.0, 540.0, &narrow[..]),
                ("GBR", "en", 1280.0, 720.0, &en[..]),
                ("ITA", "pt-BR", 1280.0, 720.0, &head[..]),
                ("ITA", "pt-BR", 1920.0, 1080.0, &head[..]),
                ("BRA", "pt-BR", 1280.0, 720.0, &pt[..1]),
            ][..],
        ),
        (
            "",
            &[
                ("GBR", "pt-BR", 1280.0, 720.0, &off[..]),
                ("GBR", "pt-BR", 1920.0, 1080.0, &off[..1]),
                ("GBR", "pt-BR", 960.0, 540.0, &off[..1]),
            ][..],
        ),
    ] {
        env.set(rules);
        let switches = bf_sim::data::GameData::load(&root())
            .expect("game data")
            .switches;
        let mut last: Option<(&str, bf_sim::game::Session)> = None;
        for (tag, locale, w, hh, steps) in runs {
            if last.as_ref().is_none_or(|l| l.0 != *tag) {
                last = Some((tag, session(tag, Date::new(1926, 2, 1), switches)));
            }
            let s = &last.as_ref().expect("the campaign").1;
            let home = user.join(format!("{tag}-{locale}-{w}-{}", rules.len()));
            let save = write_campaign(&home, s, "Governo", tag);
            let mut h = harness(home, locale, egui::vec2(*w, *hh));
            open(&mut h, save);
            settle(&mut h);
            open_folder(&mut h);
            settle(&mut h);
            for (button, name) in *steps {
                if !button.is_empty() {
                    press(&mut h, button);
                    settle(&mut h);
                }
                if !name.is_empty() {
                    shot(&mut h, THEME, &format!("{name}-{tag}-{w}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
