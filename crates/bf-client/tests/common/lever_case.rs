//! The levers that once stood on the "historical rule" of the player's own game (AV1 to AV5): the
//! income tax, the war economy, the composition, the officers' school, the army's freight and the
//! expedition, each a lever of a government folder (`tests/levers_by_folder.rs`,
//! `tests/shots_levers.rs`).
#![allow(dead_code)]

use bf_client::App;
use bf_client::screens::Screen;
use bf_client::screens::forces;
use bf_client::screens::game::State;
use bf_client::screens::government::Tab;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

pub type H = Harness<'static, App>;

/// Where a lever is.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Folder(Tab),
    Doctrine,
    War,
}

/// The levers of Brazil at war with Uruguay: the place and the key of the name.
pub const BRAZIL: [(Place, &str); 4] = [
    (Place::Folder(Tab::Budget), "gov-taxes"),
    (Place::Folder(Tab::Budget), "war-economy"),
    (Place::Doctrine, "school-lever"),
    (Place::War, "war-requisition-lever"),
];
/// Those of Britain at war in Malaya: Brazil makes no equipment to set a composition by, and only a
/// colonial war has an expedition.
pub const BRITAIN: [(Place, &str); 2] = [
    (Place::Doctrine, "composition-target"),
    (Place::War, "war-expedition-goal"),
];

pub fn game(h: &H) -> &State {
    match &h.state().screen {
        Screen::Game(g) => g,
        _ => panic!("not in a campaign"),
    }
}

pub fn tr(h: &H, key: &str) -> String {
    h.state().shared.i18n.tr(key)
}

/// Runs a few frames, and then until the simulation answered every order sent, however busy the
/// machine is.
pub fn settle(h: &mut H) {
    let started = std::time::Instant::now();
    let mut frames = 0;
    while frames < 12 || matches!(&h.state().screen, Screen::Game(g) if !g.settled()) {
        assert!(
            started.elapsed().as_secs() < 120,
            "the simulation did not answer"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
        frames += 1;
    }
    // The answer may be newer than the last frame.
    h.run_steps(2);
}

/// Opens `place` from wherever the screen is.
pub fn go(h: &mut H, place: Place) {
    if place == Place::War {
        if game(h).government_tab().is_some() {
            h.key_press(egui::Key::G);
            settle(h);
        }
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::W);
        settle(h);
        return;
    }
    if game(h).government_tab().is_none() {
        h.key_press(egui::Key::G);
        settle(h);
    }
    let tab = match place {
        Place::Folder(tab) => tab,
        _ => Tab::Forces,
    };
    if place == Place::Doctrine {
        forces::open_page(&h.ctx, forces::Page::Doctrine);
    }
    if game(h).government_tab() != Some(tab) {
        let label = tr(h, tab.label_key());
        h.get_all_by_label(&label).next().expect(&label).click();
        settle(h);
    }
    assert_eq!(game(h).government_tab(), Some(tab));
    if place == Place::Doctrine {
        forces::open_page(&h.ctx, forces::Page::Doctrine);
        settle(h);
    }
}

/// The button of the lever named by `name`: "Assumir: …" or "Devolver à pasta: …".
pub fn button(h: &H, name: &str, take: bool) -> String {
    let act = if take {
        "folder-take"
    } else {
        "folder-give-back"
    };
    format!("{}: {}", tr(h, act), tr(h, name))
}

/// Whether a widget has exactly this label.
pub fn has(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// Scrolls to the widget with this label and clicks it.
pub fn press(h: &mut H, label: &str) {
    for _ in 0..2 {
        h.get_all_by_label(label)
            .next()
            .expect(label)
            .scroll_to_me();
        settle(h);
    }
    h.get_all_by_label(label).next().expect(label).click();
    settle(h);
}

/// Every text on the screen with one of `words`, whatever its case.
pub fn told(h: &H, words: &[&str]) -> Vec<String> {
    h.query_all(egui_kittest::kittest::by())
        .filter_map(|n| {
            let n = n.accesskit_node();
            n.label().or_else(|| n.value())
        })
        .filter(|l| {
            let l = l.to_lowercase();
            words.iter().any(|w| l.contains(w))
        })
        .collect()
}
