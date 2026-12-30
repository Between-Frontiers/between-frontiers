//! One folder at a time, all in the same place: from the rack and from the keys, a folder takes
//! the place of the one that is open, and its own icon or key closes it. What was being made in
//! the one that leaves is there when it opens again.

mod common;
#[path = "common/pen_case.rs"]
mod pen_case;
use common::layout::{app, nodes};
use pen_case::{campaign, game, steps};

use bf_client::App;
use bf_client::hud::{FOLDER, Layout, PanelId, WindowPlace};
use bf_client::screens::Screen;
use bf_client::screens::folders_rail::{Folder, GROUPS};
use bf_client::screens::government::Tab;
use egui::{Key, Modifiers, Rect, vec2};
use egui_kittest::Harness;

/// The names every folder's window may have on the screen.
const WINDOWS: [&str; 7] = [
    "government",
    "journal",
    "economy",
    "research-panel",
    "population",
    "war",
    "influence",
];

/// A key, and whether with Shift.
type Asked = (Key, bool);

/// The folders of the rack from top to bottom: icon, key and the window each opens.
const RACK: [(&str, Asked, Folder, &str); 12] = [
    (
        "Government",
        (Key::L, true),
        Folder::Government(Tab::Governing),
        "government",
    ),
    (
        "Laws",
        (Key::L, false),
        Folder::Government(Tab::Laws),
        "government",
    ),
    ("Agendas", (Key::J, false), Folder::Agendas, "journal"),
    (
        "Budget",
        (Key::B, false),
        Folder::Government(Tab::Budget),
        "government",
    ),
    (
        "Money and debt",
        (Key::M, false),
        Folder::Government(Tab::Money),
        "government",
    ),
    (
        "Debts between governments",
        (Key::M, true),
        Folder::Government(Tab::Ledger),
        "government",
    ),
    ("Economy", (Key::N, false), Folder::Economy, "economy"),
    (
        "Works",
        (Key::B, true),
        Folder::Government(Tab::Works),
        "government",
    ),
    (
        "Trade",
        (Key::T, true),
        Folder::Government(Tab::Trade),
        "government",
    ),
    (
        "Research",
        (Key::R, false),
        Folder::Research,
        "research-panel",
    ),
    (
        "Population",
        (Key::Y, false),
        Folder::Population,
        "population",
    ),
    (
        "Defence",
        (Key::T, false),
        Folder::Government(Tab::Forces),
        "government",
    ),
];

const ESCAPE: Asked = (Key::Escape, false);

fn opened(name: &str, size: egui::Vec2) -> (Harness<'static, App>, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!("bf-one-folder-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "en", size);
    steps(&mut h);
    campaign(&mut h, &user);
    (h, user)
}

/// The windows of folders drawn, and where.
fn drawn(h: &Harness<'_, App>) -> Vec<(String, Rect)> {
    nodes(h)
        .into_iter()
        .filter(|n| WINDOWS.contains(&n.label.as_str()))
        .map(|n| (n.label, n.rect))
        .collect()
}

fn rack(h: &Harness<'_, App>) -> Option<Rect> {
    nodes(h)
        .iter()
        .find(|n| n.label == "folders")
        .map(|n| n.rect)
}

fn click(h: &mut Harness<'_, App>, icon: &str) {
    let rack = rack(h).unwrap_or_else(|| panic!("no rack to find {icon} in"));
    let at = nodes(h)
        .iter()
        .find(|n| n.label == icon && rack.contains(n.rect.center()))
        .unwrap_or_else(|| panic!("no icon {icon}"))
        .rect
        .center();
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(4);
}

fn press(h: &mut Harness<'_, App>, (key, shift): Asked) {
    let with = if shift {
        Modifiers::SHIFT
    } else {
        Modifiers::NONE
    };
    h.key_press_modifiers(with, key);
    h.run_steps(4);
}

/// Only `folder` is open and drawn, in the room beside the rack, which still shows.
fn alone(h: &Harness<'_, App>, folder: Folder, window: &str, case: &str, out: &mut Vec<String>) {
    let open = game(h).open_folder();
    if open != Some(folder) {
        out.push(format!("{case}: {open:?} is open"));
    }
    let all = drawn(h);
    if all.len() != 1 || all[0].0 != window {
        out.push(format!("{case}: drawn {all:?}"));
        return;
    }
    let screen = h.ctx.content_rect();
    match rack(h) {
        None => out.push(format!("{case}: no rack")),
        Some(r) if !screen.contains_rect(r) || r.intersects(all[0].1) => {
            out.push(format!(
                "{case}: the rack {r:?} and the folder {:?}",
                all[0].1
            ));
        }
        Some(_) => {}
    }
    if !screen.contains_rect(all[0].1) {
        out.push(format!("{case}: {:?} off the screen", all[0].1));
    }
}

#[test]
fn the_table_is_the_rack() {
    let all: Vec<Folder> = GROUPS.iter().flat_map(|g| g.iter().copied()).collect();
    assert_eq!(all, RACK.map(|r| r.2));
}

/// Every pair of the twelve: open one, ask for the other, ask for it again.
fn pairs(name: &str, ask: impl Fn(&mut Harness<'_, App>, usize)) {
    let (mut h, user) = opened(name, vec2(1280.0, 720.0));
    let mut out = Vec::new();
    for (a, first) in RACK.iter().enumerate() {
        for (b, second) in RACK.iter().enumerate() {
            if a == b {
                continue;
            }
            ask(&mut h, a);
            alone(&h, first.2, first.3, first.0, &mut out);
            ask(&mut h, b);
            let case = format!("{} then {}", first.0, second.0);
            alone(&h, second.2, second.3, &case, &mut out);
            ask(&mut h, b);
            let (open, left) = (game(&h).open_folder(), drawn(&h));
            if open.is_some() || !left.is_empty() {
                out.push(format!("{case}, asked again: {open:?} {left:?}"));
            }
            assert!(out.len() < 12, "{}", out.join("\n"));
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn every_pair_by_the_rack() {
    pairs("rack", |h, i| click(h, RACK[i].0));
}

#[test]
fn every_pair_by_the_keys() {
    pairs("keys", |h, i| press(h, RACK[i].1));
}

#[test]
fn escape_and_the_key_of_the_government_close() {
    let (mut h, user) = opened("close", vec2(1280.0, 720.0));
    let g = (Key::G, false);
    for (icon, _, folder, _) in RACK {
        click(&mut h, icon);
        press(&mut h, ESCAPE);
        assert_eq!(game(&h).open_folder(), None, "{icon} by Escape");
        assert!(drawn(&h).is_empty(), "{icon} by Escape");
        // The key of the government closes any of its folders, and takes the place of the others.
        click(&mut h, icon);
        press(&mut h, g);
        let was = matches!(folder, Folder::Government(_));
        assert_eq!(game(&h).open_folder().is_none(), was, "{icon} by G");
        press(&mut h, ESCAPE);
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// All from one corner, and from where the player left the last one moved.
#[test]
fn every_folder_opens_at_the_same_corner() {
    for size in [vec2(1280.0, 720.0), vec2(1920.0, 1080.0)] {
        let (mut h, user) = opened(&format!("corner-{}", size.x), size);
        let mut corner = None;
        for moved in [false, true] {
            if moved {
                let layout = &mut h.state_mut().shared.hud.layout;
                let place = WindowPlace {
                    offset: [40.0, 20.0],
                    size: None,
                };
                layout.set_folder(FOLDER, place);
                h.run_steps(2);
                corner = corner.map(|c: egui::Pos2| c + vec2(40.0, 20.0));
            }
            for (icon, ..) in RACK {
                click(&mut h, icon);
                let at = drawn(&h)[0].1.min;
                let want = *corner.get_or_insert(at);
                // The room left may be less than the smallest a folder takes: it then steps back.
                let short = moved && size.x < 1300.0;
                assert!(
                    (at - want).length() < 1.0 || (short && at.x <= want.x && at.y <= want.y),
                    "{icon} at {at:?}, not {want:?}"
                );
            }
            press(&mut h, ESCAPE);
        }
        let _ = std::fs::remove_dir_all(&user);
    }
}

/// A demand half written comes back after another folder took its place, and after a link opened
/// the Agendas on something else.
#[test]
fn what_was_being_made_is_kept() {
    let (mut h, user) = opened("kept", vec2(1280.0, 720.0));
    let half_made = |h: &Harness<'_, App>| game(h).journal_window().is_some_and(|w| w.half_made());
    click(&mut h, "Agendas");
    let Screen::Game(g) = &mut h.state_mut().screen else {
        panic!("not in a campaign");
    };
    g.journal_window_mut().service = Some(1);
    h.run_steps(1);
    assert!(half_made(&h));
    click(&mut h, "Budget");
    click(&mut h, "Agendas");
    assert!(half_made(&h), "lost when the budget took its place");
    click(&mut h, "Agendas");
    assert_eq!(game(&h).open_folder(), None);
    click(&mut h, "Agendas");
    assert!(half_made(&h), "lost when its icon closed it");
    let _ = std::fs::remove_dir_all(&user);
}

/// A folder opened by its key ends the lens of works.
#[test]
fn a_folder_ends_the_lens_of_works() {
    let (mut h, user) = opened("lens", vec2(1280.0, 720.0));
    for (_, key, folder, window) in RACK {
        let Screen::Game(g) = &mut h.state_mut().screen else {
            panic!("not in a campaign");
        };
        g.start_build(None);
        h.run_steps(4);
        assert!(game(&h).build_lens().is_some(), "the lens");
        press(&mut h, key);
        assert!(game(&h).build_lens().is_none(), "{folder:?} over the lens");
        assert_eq!(drawn(&h).len(), 1, "{window}");
        press(&mut h, ESCAPE);
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// A layout written when the population was a panel of the HUD, left open, and each window had a
/// place of its own.
#[test]
fn an_older_layout_opens_with_no_panel_left_over() {
    let mut old = ron::to_string(&Layout::default()).expect("a layout");
    let places = r#""population":(anchor:TopLeft,offset:(316.0,120.0),visible:true),"#;
    let at = old.find("panels:{").expect("the panels") + "panels:{".len();
    old.insert_str(at, places);
    let old = old.replace(
        "windows:{",
        r#"windows:{"economy":(offset:(300.0,90.0),size:None),"#,
    );
    let read: Layout = ron::from_str(&old).expect("an older layout");
    let new = read.migrate();
    assert!(!new.panels.contains_key("population"));
    assert_eq!(new.folder(FOLDER), WindowPlace::default());
    assert_eq!(PanelId::from_key("population"), None);
}
