//! The population panel with a month of figures: its scroll bar stays inside the panel, which a
//! table wider than the sheet would push out over the map, with every part closed and with every
//! part open. The terms of fertility say why one has no number. A name too long for its column ends
//! in "…". The bars of the states pick the one shown.

mod common;
use common::layout::*;
#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;

/// A state of the country the test plays, among its largest.
const STATE: &str = "ITA-LOMBARDIA";

/// The texts painted inside `panel` that run past the right edge they are clipped at.
fn cut_texts(h: &egui_kittest::Harness<'_, bf_client::App>, panel: egui::Rect) -> Vec<String> {
    fn walk(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Vec(all) => all.iter().for_each(|s| walk(s, clip, out)),
            egui::Shape::Text(t) => {
                let r = t.visual_bounding_rect();
                if clip.y_range().intersects(r.y_range())
                    && r.left() < clip.right()
                    && r.right() > clip.right() + 1.0
                {
                    out.push(t.galley.text().to_owned());
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &h.output().shapes {
        if panel.contains_rect(s.clip_rect) {
            walk(&s.shape, s.clip_rect, &mut out);
        }
    }
    out
}

#[test]
fn the_scroll_bar_stays_in_the_panel() {
    let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
    // The section of the schools shows only with it.
    data.switches.schooling = true;
    let s = shots::session("ITA", Date::new(1925, 3, 2), data.switches);
    let mut failures = Vec::new();
    for (locale, reason, parts, whole) in [
        (
            "pt-BR",
            "(sem medição líquida)",
            [
                "Escolher um estado",
                "Como vivem as famílias",
                "Ver números",
                "Comunidades",
                "Educação: ",
                "Taxas",
                "Por que nascem tantos ou tão poucos",
                "De onde vieram e para onde foram",
            ],
            "País inteiro",
        ),
        (
            "en",
            "(no net measurement)",
            [
                "Pick a state",
                "How households live",
                "See the numbers",
                "Communities",
                "Schooling: ",
                "Rates",
                "Why so many or so few are born",
                "Where they came from and went",
            ],
            "Whole country",
        ),
    ] {
        let user =
            std::env::temp_dir().join(format!("bf-population-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let save = shots::write_campaign(&user, &s, "População", "ITA");
        let mut h = app(user.clone(), locale, egui::vec2(1280.0, 720.0));
        h.run_steps(4);
        shots::open(&mut h, save);
        h.key_press(egui::Key::Y);
        assert!(
            until(&mut h, |h| starts(h, parts[1]).is_some()),
            "{locale}: no panel"
        );
        sound(&mut h, &format!("{locale} closed"), false, &mut failures);
        for name in parts {
            press(&mut h, name);
        }
        let told = h
            .query_all(egui_kittest::kittest::by().label_contains(reason))
            .count();
        assert!(told > 0, "{locale}: no {reason:?}");
        sound(&mut h, &format!("{locale} open"), true, &mut failures);
        // A bar of the list picks its state, and the link comes back to the country.
        let state = {
            let shared = &h.state().shared;
            let world = shared.world.as_ref().expect("a world");
            let states = &world.states;
            let state = states.iter().find(|s| s.def.key == STATE).expect(STATE);
            bf_client::text::state_name(&shared.i18n, &state.def)
        };
        press(&mut h, &format!("{state}: "));
        assert_eq!(starts(&h, &state).as_deref(), Some(state.as_str()));
        sound(&mut h, &format!("{locale} state"), true, &mut failures);
        press(&mut h, whole);
        let title = starts(&h, &state);
        assert_ne!(title.as_deref(), Some(state.as_str()), "{locale}");
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The first text of the panel that starts with `start`, whole.
fn starts(h: &egui_kittest::Harness<'_, bf_client::App>, start: &str) -> Option<String> {
    let all = nodes(h);
    let panel = all.iter().find(|n| n.label == "population")?.rect;
    all.iter()
        .filter(|n| panel.x_range().contains(n.rect.center().x))
        .find(|n| n.label.starts_with(start))
        .map(|n| n.label.clone())
}

fn press(h: &mut egui_kittest::Harness<'_, bf_client::App>, start: &str) {
    let label = starts(h, start).unwrap_or_else(|| panic!("no {start:?} in the panel"));
    let find = |h: &egui_kittest::Harness<'_, bf_client::App>, act: fn(&egui_kittest::Node<'_>)| {
        act(&h.get_all_by_label(&label).next().expect("the text"));
    };
    find(h, |n| n.scroll_to_me());
    h.run_steps(3);
    find(h, |n| n.click());
    h.run_steps(3);
}

/// The scroll bar within the panel, which `long` content must have, and no text cut.
fn sound(
    h: &mut egui_kittest::Harness<'_, bf_client::App>,
    case: &str,
    long: bool,
    failures: &mut Vec<String>,
) {
    for (w, hh) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        let all = nodes(h);
        let panel = all.iter().find(|n| n.label == "population").expect("panel");
        let bars: Vec<_> = all
            .iter()
            .filter(|n| {
                n.role == egui::accesskit::Role::ScrollBar
                    && n.rect.height() > n.rect.width()
                    && n.rect.left() > panel.rect.center().x
                    && n.rect.left() < panel.rect.right() + 100.0
            })
            .collect();
        assert!(!long || !bars.is_empty(), "{case} {w}: no bar");
        for text in cut_texts(h, panel.rect) {
            failures.push(format!("{case} {w}×{hh}: \"{text}\" is cut without \"…\""));
        }
        for b in bars {
            if b.rect.right() > panel.rect.right() {
                failures.push(format!(
                    "{case} {w}×{hh}: the bar ends at {} and the panel at {}",
                    b.rect.right(),
                    panel.rect.right()
                ));
            }
        }
    }
}
