//! The figures of the bar are links: a click on each one opens the window that explains it, at
//! the section its tip names. Those no window explains yet do not answer to the pointer.

mod common;
use common::layout::*;
#[path = "common/shots.rs"]
mod shots;

use bf_client::App;
use bf_client::hud::PanelId;
use bf_client::screens::government::Tab;
use bf_client::screens::population::Section;
use bf_client::screens::tiles::{DEFAULT, Open, TILES};
use bf_client::screens::{Screen, game};
use egui_kittest::Harness;
use laplace_schelling::calendar::Date;

fn state<'a>(h: &'a Harness<'_, App>) -> &'a game::State {
    match &h.state().screen {
        Screen::Game(g) => g,
        _ => panic!("not in a campaign"),
    }
}

/// The figure of the bar whose name starts its label: the topmost, for the country's panel tells
/// the ranks too.
fn figure(h: &Harness<'_, App>, name: &str) -> Node {
    let start = format!("{name}: ");
    nodes(h)
        .into_iter()
        .filter(|n| n.figure && n.label.starts_with(&start))
        .min_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))
        .unwrap_or_else(|| panic!("no figure {name}"))
}

fn click(h: &mut Harness<'_, App>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
    }
    h.run_steps(4);
}

/// Whether a text starting with `start` shows inside the population panel, and how far under
/// the panel's top.
fn under_the_top(h: &Harness<'_, App>, start: &str) -> Option<f32> {
    let all = nodes(h);
    let panel = all.iter().find(|n| n.label == "population")?.rect;
    all.iter()
        .find(|n| !n.scrolled && n.label.starts_with(start) && panel.contains(n.rect.center()))
        .map(|n| n.rect.top() - panel.top())
}

/// What a click must have opened.
fn check_open(h: &Harness<'_, App>, open: Open) -> Result<(), String> {
    let s = state(h);
    let panel = h
        .state()
        .shared
        .hud
        .layout
        .place(PanelId::Population)
        .visible;
    let tab = |t: Tab| match s.government_tab() {
        Some(x) if x == t => Ok(()),
        x => Err(format!("the government window is at {x:?}")),
    };
    match open {
        Open::Budget => tab(Tab::Budget),
        Open::Works => tab(Tab::Works),
        Open::Money => tab(Tab::Money),
        Open::Laws => tab(Tab::Laws),
        Open::Journal => s.journal_window().map(|_| ()).ok_or("no journal".into()),
        Open::Research => nodes(h)
            .iter()
            .any(|n| n.label == "research-panel")
            .then_some(())
            .ok_or("no research".into()),
        Open::Country => {
            let player = h
                .state()
                .shared
                .world
                .as_ref()
                .and_then(|w| w.countries.iter().position(|c| c.tag() == "ITA"));
            (player.is_some() && s.selected_country() == player && s.government_tab().is_none())
                .then_some(())
                .ok_or(format!("the country picked is {:?}", s.selected_country()))
        }
        Open::States(sort) => (s.states_sort() == Some(sort))
            .then_some(())
            .ok_or(format!("the states are by {:?}", s.states_sort())),
        Open::Population(section) => {
            let start = match section {
                Section::Top => "Population",
                Section::Rates => "Rates",
            };
            match under_the_top(h, start) {
                _ if !panel => Err("the population panel is closed".into()),
                None => Err(format!("{start:?} is out of sight")),
                // The panel's title and the margin over it.
                Some(y) if section != Section::Top && y > 160.0 => {
                    Err(format!("{start:?} is {y} under the panel's top"))
                }
                Some(_) => Ok(()),
            }
        }
    }
}

#[test]
fn each_figure_opens_its_window() {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = shots::session("ITA", Date::new(1925, 3, 2), data.switches);
    let user = std::env::temp_dir().join(format!("bf-bar-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let save = shots::write_campaign(&user, &s, "Links", "ITA");
    let mut h = app(user.clone(), "en", egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    shots::open(&mut h, save);
    assert!(
        until(&mut h, |h| {
            h.state()
                .shared
                .world
                .as_ref()
                .is_some_and(|w| w.live.is_some())
                && matches!(&h.state().screen, Screen::Game(_))
        }),
        "the campaign never showed"
    );
    settle(&mut h);
    let i18n = |h: &Harness<'_, App>, key: &str| h.state().shared.i18n.tr(key);

    let mut failures = Vec::new();
    // Every block, twenty at a time (the most the bar takes).
    let keys: Vec<&str> = TILES.iter().map(|t| t.key).collect();
    for chosen in [
        DEFAULT.to_vec(),
        keys[15..].to_vec(),
        vec!["rank-population", "rank-quality"],
    ] {
        h.state_mut()
            .shared
            .hud
            .layout
            .set_tiles(chosen.iter().map(|k| (*k).to_owned()).collect());
        h.run_steps(4);
        for key in chosen {
            let def = TILES.iter().find(|t| t.key == key).expect("block");
            let name = i18n(&h, def.name);
            let at = figure(&h, &name);
            h.event(egui::Event::PointerMoved(at.rect.center()));
            h.run_steps(4);
            let cursor = h.output().platform_output.cursor_icon;
            let Some(open) = def.open else {
                assert_ne!(cursor, egui::CursorIcon::PointingHand, "{key}: the hand");
                assert_eq!(at.role, egui::accesskit::Role::Label, "{key}: not a button");
                continue;
            };
            assert_eq!(cursor, egui::CursorIcon::PointingHand, "{key}: no hand");
            assert_eq!(at.role, egui::accesskit::Role::Button, "{key}: a button");
            assert_ne!(i18n(&h, open.hint()), open.hint(), "{key}: no hint");
            click(&mut h, at.rect.center());
            settle(&mut h);
            if let Err(e) = check_open(&h, open) {
                failures.push(format!("{key}: {e}"));
            }
            // The research covers the screen, the bar too.
            if open == Open::Research {
                h.key_press(egui::Key::Escape);
                settle(&mut h);
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let _ = std::fs::remove_dir_all(&user);
}
