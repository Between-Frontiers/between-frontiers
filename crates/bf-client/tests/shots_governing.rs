//! Prints of the Government folder: the page, a group, a movement and the head of government,
//! with its rules on and off, at three sizes, and a legitimacy close to a civil war.
//! `cargo test -p bf-client --release --test shots_governing -- --ignored`; images in
//! `target/screenshots/governing/`.

#[path = "common/governing_case.rs"]
mod governing_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::{NodeT, Queryable, by};
use governing_case::{DECREE, RULES, WAR, alarm, decree, open_folder, press, unsettle};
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

/// Rests the pointer on the last text that starts with `part`, once it is in view.
fn rest_on(h: &mut H, part: &str) {
    let last = |h: &H, scroll: bool| {
        let node = (h.query_all(by().label_contains(part)))
            .rfind(|n| {
                // A text tells itself as its value, a control as its label.
                let node = n.accesskit_node();
                let told = node.label().or_else(|| node.value());
                told.is_some_and(|l| l.starts_with(part))
            })
            .unwrap_or_else(|| panic!("no text {part:?}"));
        if scroll {
            node.scroll_to_me();
        }
        node.rect().center()
    };
    last(h, true);
    h.run_steps(20);
    let at = last(h, false);
    h.hover_at(at);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_folder_of_who_governs() {
    let env = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-governing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    // A step that starts with "?" rests the pointer on the text instead of pressing it.
    let pt = [
        ("", "672-page"),
        ("?Legitimidade: ", "672-legitimacy-tip"),
        ("?Chefe de governo: ", "672-no-head-tip"),
        ("Trabalhadores: ", "673-group"),
        ("?Não entra na legitimidade.", "673-points-tip"),
        ("Trabalhadores: ", ""),
        ("Fim do trabalho forçado colonial: ", "674-movement"),
    ];
    let head = [("", "672-page"), ("Chefe de governo: ", "675-head")];
    let en = [("", "676-page"), ("Workers: ", "677-group")];
    let off = [("", "678-off"), ("Trabalhadores: ", "679-off-group")];
    // A legitimacy a little over the point where a civil war is possible.
    let near = [
        ("", "555-near"),
        ("?Legitimidade: ", "555-near-tip"),
        ("Troca de regime: ", "559-near-movement"),
    ];
    // All the support it asks for, and the legitimacy still over its limit.
    let warn = [("", "560-warn"), ("Troca de regime: ", "560-warn-movement")];
    let decreed = [
        ("", "956-decree"),
        ("?Legitimidade: ", "956-decree-legitimacy-tip"),
        ("?Decreto", "956-decree-tip"),
    ];
    let wide = (1920.0, 1080.0);
    let usual = (1280.0, 720.0);
    let slim = (960.0, 540.0);
    for (rules, runs) in [
        (
            RULES,
            &[
                ("GBR", "pt-BR", usual, &pt[..]),
                ("GBR", "pt-BR", wide, &pt[..]),
                ("GBR", "pt-BR", slim, &pt[..]),
                ("GBR", "en", usual, &en[..]),
                ("GBR", "en", wide, &en[..]),
                ("GBR", "en", slim, &en[..]),
                ("ITA", "pt-BR", usual, &head[..]),
                ("ITA", "pt-BR", wide, &head[..]),
                ("ITA", "pt-BR", slim, &head[..]),
                ("BRA", "pt-BR", usual, &pt[..1]),
                ("BRA", "pt-BR", wide, &pt[..1]),
                ("BRA", "pt-BR", slim, &pt[..1]),
            ][..],
        ),
        (
            WAR,
            &[
                ("ESP", "pt-BR", usual, &near[..]),
                ("ESP", "pt-BR", wide, &near[..]),
                ("ESP", "pt-BR", slim, &near[..]),
            ][..],
        ),
        (
            WAR,
            &[
                ("ESP", "pt-BR", usual, &warn[..]),
                ("ESP", "pt-BR", wide, &warn[..]),
                ("ESP", "pt-BR", slim, &warn[..]),
            ][..],
        ),
        (
            DECREE,
            &[
                ("GBR", "pt-BR", usual, &decreed[..]),
                ("GBR", "pt-BR", wide, &decreed[..]),
                ("GBR", "pt-BR", slim, &decreed[..]),
            ][..],
        ),
        (
            "",
            &[
                ("GBR", "pt-BR", usual, &off[..]),
                ("GBR", "pt-BR", wide, &off[..]),
                ("GBR", "pt-BR", slim, &off[..]),
            ][..],
        ),
    ] {
        env.set(rules);
        let switches = bf_sim::data::GameData::load(&root())
            .expect("game data")
            .switches;
        let mut last: Option<(&str, bf_sim::game::Session)> = None;
        for (tag, locale, (w, hh), steps) in runs {
            if last.as_ref().is_none_or(|l| l.0 != *tag) {
                let mut s = session(tag, Date::new(1926, 2, 1), switches);
                if *tag == "ESP" {
                    let warns = steps[0].1 == warn[0].1;
                    let shake = if warns { alarm } else { unsettle };
                    shake(&mut s, tag);
                }
                if rules == DECREE {
                    decree(&mut s, tag);
                }
                last = Some((tag, s));
            }
            let s = &last.as_ref().expect("the campaign").1;
            let home = user.join(format!("{tag}-{locale}-{w}-{}-{}", rules.len(), steps[0].1));
            let save = write_campaign(&home, s, "Governo", tag);
            let mut h = harness(home, locale, egui::vec2(*w, *hh));
            open(&mut h, save);
            settle(&mut h);
            open_folder(&mut h);
            settle(&mut h);
            for (button, name) in *steps {
                h.remove_cursor();
                if let Some(text) = button.strip_prefix('?') {
                    rest_on(&mut h, text);
                    settle(&mut h);
                } else if !button.is_empty() {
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
