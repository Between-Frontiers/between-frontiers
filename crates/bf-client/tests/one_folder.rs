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
use egui::accesskit::Role;
use egui::{Key, Modifiers, Pos2, Rect, vec2};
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

/// The folders that ask for less width, and those that ask for more or for all there is.
const NARROW: [&str; 3] = ["Budget", "Economy", "Defence"];
const WIDER: [&str; 2] = ["Laws", "Research"];

/// The middle of the top.
fn top(r: Rect) -> Pos2 {
    Pos2::new(r.center().x, r.top())
}

/// What the folders may lie over: all the screen but the rack and its margin.
fn free(h: &Harness<'_, App>) -> Rect {
    let margin = bf_ui_kit::tokens::space::LG;
    let screen = h.ctx.content_rect();
    let left = rack(h).expect("the rack").right() + margin;
    Rect::from_min_max(
        Pos2::new(left, screen.top()),
        screen.max - vec2(margin, 0.0),
    )
}

fn mark(h: &Harness<'_, App>) -> Pos2 {
    let all = nodes(h);
    let mark = all.iter().find(|n| n.label == HANDLE);
    mark.expect("a mark").rect.center()
}

/// All with one middle, that of the room beside the rack; and with the one the player left the
/// last folder with, whatever their width: the wide ones are pushed into the screen, and the next
/// narrow one is back where the player left it.
#[test]
fn every_folder_opens_with_the_same_middle() {
    for size in [vec2(1280.0, 720.0), vec2(1920.0, 1080.0)] {
        let (mut h, user) = opened(&format!("middle-{}", size.x), size);
        let mut out = Vec::new();
        let room = free(&h);
        click(&mut h, NARROW[0]);
        let narrow = drawn(&h)[0].1;
        press(&mut h, ESCAPE);
        // How far a narrow one goes with its edge on that of the screen.
        let edge = room.right() - narrow.right();
        let home = Pos2::new(room.center().x, narrow.top());
        assert!(
            (top(narrow) - home).length() < 1.0,
            "{narrow:?} in {room:?}"
        );
        for by in [
            vec2(0.0, 0.0),
            vec2(-20.0, 12.0),
            vec2(edge - 4.0, 30.0),
            vec2(4.0 - edge, 30.0),
            vec2(edge + 90.0, 40.0),
        ] {
            if by != vec2(0.0, 0.0) {
                click(&mut h, NARROW[0]);
                let at = mark(&h);
                pen_case::drag(&mut h, &[at, at + by * 0.5, at + by]);
                press(&mut h, ESCAPE);
            }
            let want = home + by;
            for wide in WIDER {
                for first in NARROW {
                    click(&mut h, first);
                    let r = drawn(&h)[0].1;
                    if (top(r) - want).length() > 1.5 {
                        out.push(format!("{size} {by:?}: {first} at {r:?}, not {want:?}"));
                    }
                }
                click(&mut h, wide);
                let r = drawn(&h)[0].1;
                // Whole on the screen, but for as much as the player left the narrow one out.
                let (low, high) = (room.left(), room.right() + (by.x - edge).max(0.0));
                let x = want
                    .x
                    .min(high - r.width() / 2.0)
                    .max(low + r.width() / 2.0);
                if (top(r) - Pos2::new(x, want.y)).length() > 1.5 {
                    out.push(format!(
                        "{size} {by:?}: {wide} at {r:?}, not {x} {}",
                        want.y
                    ));
                }
                if r.left() < low - 0.5 {
                    out.push(format!("{size} {by:?}: {wide} over the rack, {r:?}"));
                }
            }
            press(&mut h, ESCAPE);
            h.state_mut()
                .shared
                .hud
                .layout
                .set_folder(FOLDER, WindowPlace::default());
            h.run_steps(2);
        }
        for (icon, ..) in RACK {
            click(&mut h, icon);
            let at = top(drawn(&h)[0].1);
            if (at - home).length() > 1.0 {
                out.push(format!("{size} {icon} at {at:?}, not {home:?}"));
            }
        }
        assert!(out.is_empty(), "{}", out.join("\n"));
        let _ = std::fs::remove_dir_all(&user);
    }
}

/// Made larger or smaller by its corner, a folder keeps its left and its top under the hand, and
/// the next one opens with the middle it was left with.
#[test]
fn a_folder_resized_keeps_its_left() {
    let (mut h, user) = opened("resized", vec2(1920.0, 1080.0));
    click(&mut h, "Economy");
    let mut was = drawn(&h)[0].1;
    for by in [vec2(-120.0, -60.0), vec2(90.0, 30.0), vec2(0.0, -20.0)] {
        let grip = was.max - vec2(6.0, 6.0);
        pen_case::drag(&mut h, &[grip, grip + by * 0.5, grip + by]);
        let now = drawn(&h)[0].1;
        assert!((now.min - was.min).length() < 1.0, "{was:?} to {now:?}");
        assert!(
            (now.max - was.max - by).length() < 2.0,
            "{was:?} to {now:?}"
        );
        was = now;
    }
    click(&mut h, "Defence");
    let next = drawn(&h)[0].1;
    assert!((top(next) - top(was)).length() < 1.0, "{next:?}, {was:?}");
    let _ = std::fs::remove_dir_all(&user);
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

const HANDLE: &str = "Move the folder";

/// A point of the window's bare paper, away from all that has a name.
fn paper(h: &Harness<'_, App>, window: Rect) -> Pos2 {
    let named: Vec<Rect> = nodes(h)
        .into_iter()
        .filter(|n| !n.label.is_empty() && n.rect.area() < window.area() * 0.5)
        .map(|n| n.rect.expand(3.0))
        .collect();
    let inside = window.intersect(h.ctx.content_rect()).shrink(24.0);
    (0..60)
        .flat_map(|y| (0..60).map(move |x| vec2(x as f32, y as f32) / 60.0))
        .map(|at| inside.min + at * inside.size())
        .filter(|p| p.y > window.top() + 60.0)
        .find(|p| !named.iter().any(|r| r.contains(*p)))
        .expect("bare paper")
}

/// The first control of `role` in sight in the window.
fn control(h: &Harness<'_, App>, window: Rect, role: Role) -> Option<Pos2> {
    nodes(h)
        .iter()
        .filter(|n| n.role == role && !n.scrolled && n.label != HANDLE)
        .map(|n| n.shown)
        .find(|r| r.is_positive() && window.contains_rect(*r))
        .map(|r| r.center())
}

/// Every folder moves by the mark at its top, by its edge, by its paper and by its page tabs, and
/// not by a button; a click on a tab only turns the page, and two on the mark put it back.
#[test]
fn a_folder_moves_by_all_but_its_controls() {
    let by = vec2(60.0, 40.0);
    for size in [vec2(1280.0, 720.0), vec2(1920.0, 1080.0)] {
        let (mut h, user) = opened(&format!("move-{}", size.x), size);
        // A step of the harness takes a quarter of a second: two clicks are a second and a half
        // apart.
        h.ctx
            .options_mut(|o| o.input_options.max_double_click_delay = 2.0);
        let mut out = Vec::new();
        let mut tabs = 0;
        for (icon, ..) in RACK {
            click(&mut h, icon);
            let home = drawn(&h)[0].1;
            let mark = |h: &Harness<'_, App>| {
                let all = nodes(h);
                let mark = all.iter().find(|n| n.label == HANDLE);
                mark.unwrap_or_else(|| panic!("{icon}: no mark"))
                    .rect
                    .center()
            };
            let mut from = vec![
                ("mark", mark(&h)),
                ("paper", paper(&h, home)),
                ("edge", Pos2::new(home.left() + 3.0, home.center().y)),
            ];
            if matches!(icon, "Economy" | "Defence") {
                let tab = control(&h, home, Role::RadioButton);
                from.push(("tab", tab.unwrap_or_else(|| panic!("{icon}: no tab"))));
                tabs += 1;
            }
            for (part, at) in from {
                pen_case::drag(&mut h, &[at, at + by * 0.5, at + by]);
                let moved = drawn(&h)[0].1.min - home.min;
                if (moved - by).length() > 1.5 {
                    out.push(format!("{size} {icon} by its {part} at {at:?}: {moved:?}"));
                }
                // Two clicks on the mark put it back.
                let at = mark(&h);
                for _ in 0..2 {
                    pen_case::drag(&mut h, &[at, at]);
                }
                let left = drawn(&h)[0].1.min - home.min;
                if left.length() > 0.5 {
                    out.push(format!(
                        "{size} {icon} after its {part}: {left:?} from home"
                    ));
                    h.state_mut()
                        .shared
                        .hud
                        .layout
                        .set_folder(FOLDER, WindowPlace::default());
                    h.run_steps(2);
                }
                // Not three clicks in a row with what comes next.
                h.run_steps(40);
            }
            let button = control(&h, home, Role::Button)
                .unwrap_or_else(|| panic!("{icon}: no button in sight"));
            pen_case::drag(&mut h, &[button, button + by * 0.5, button + by]);
            let all = drawn(&h);
            if all.len() != 1 || (all[0].1.min - home.min).length() > 0.5 {
                out.push(format!("{size} {icon} by a button at {button:?}: {all:?}"));
            }
            if matches!(icon, "Economy" | "Defence") {
                let tab = control(&h, home, Role::RadioButton).expect("a tab");
                pen_case::drag(&mut h, &[tab, tab]);
                let left = drawn(&h)[0].1.min - home.min;
                if left.length() > 0.5 {
                    out.push(format!("{size} {icon}: a click on a tab moved it {left:?}"));
                }
            }
            press(&mut h, ESCAPE);
        }
        assert_eq!(tabs, 2);
        assert!(out.is_empty(), "{}", out.join("\n"));
        let _ = std::fs::remove_dir_all(&user);
    }
}

/// Dragged far, a folder leaves the screen in part and can still be pulled back, also when the
/// screen shrinks; the place is written with the layout.
#[test]
fn a_folder_never_leaves_the_reach_of_the_pointer() {
    let (mut h, user) = opened("reach", vec2(1920.0, 1080.0));
    for (icon, ..) in RACK {
        click(&mut h, icon);
        let mark = |h: &Harness<'_, App>| {
            let all = nodes(h);
            all.iter().find(|n| n.label == HANDLE).expect("a mark").rect
        };
        let from = mark(&h).center();
        let far = Pos2::new(1910.0, 1070.0);
        pen_case::drag(&mut h, &[from, far - vec2(50.0, 50.0), far]);
        let out = drawn(&h)[0].1;
        let screen = h.ctx.content_rect();
        assert!(!screen.contains_rect(out), "{icon} held at {out:?}");
        for size in [vec2(1920.0, 1080.0), vec2(1280.0, 720.0)] {
            h.set_size(size);
            h.run_steps(4);
            let (screen, mark) = (h.ctx.content_rect(), mark(&h));
            assert!(screen.contains_rect(mark), "{icon} at {size}: {mark:?}");
            let was = drawn(&h)[0].1.min;
            let at = mark.center();
            pen_case::drag(
                &mut h,
                &[at, at - vec2(60.0, 60.0), at - vec2(120.0, 120.0)],
            );
            let moved = drawn(&h)[0].1.min - was;
            assert!(moved.x < -60.0 && moved.y < -60.0, "{icon}: {moved:?}");
        }
        h.set_size(vec2(1920.0, 1080.0));
        h.state_mut()
            .shared
            .hud
            .layout
            .set_folder(FOLDER, WindowPlace::default());
        press(&mut h, ESCAPE);
    }
    let _ = std::fs::remove_dir_all(&user);
}
