//! The Government's folders: each icon of the rack opens its own, everything written on the sheet is in a dark ink, and the other windows and the HUD are paper too.

mod common;
#[path = "common/pen_case.rs"]
mod pen_case;
use common::layout::{app, nodes};
use pen_case::{campaign, game, steps};

use bf_client::App;
use bf_client::screens::government::Tab;
use bf_ui_kit::tokens::dossier as d;
use egui::{Color32, Rect, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// The icons of the rack, and the folder each opens; the budget is last, open at the start.
const FOLDERS: [(&str, Tab); 8] = [
    ("Works", Tab::Works),
    ("Money and debt", Tab::Money),
    ("Debts between governments", Tab::Ledger),
    ("Trade", Tab::Trade),
    ("Laws", Tab::Laws),
    ("Government", Tab::Governing),
    ("Defence", Tab::Forces),
    ("Budget", Tab::Budget),
];

fn opened(name: &str) -> (Harness<'static, App>, std::path::PathBuf) {
    opened_at(name, egui::vec2(1280.0, 720.0))
}

fn opened_at(name: &str, size: egui::Vec2) -> (Harness<'static, App>, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!("bf-folder-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "en", size);
    steps(&mut h);
    campaign(&mut h, &user);
    h.key_press(egui::Key::G);
    steps(&mut h);
    (h, user)
}

fn frame(h: &Harness<'_, App>, label: &str) -> Rect {
    nodes(h)
        .iter()
        .find(|n| n.label == label)
        .unwrap_or_else(|| panic!("no {label}"))
        .rect
}

type Fills = Vec<(Color32, Rect)>;
type Texts = Vec<(Color32, Rect, String)>;

/// Every colour of a filled rectangle or a text on the screen, and where it is.
fn colours(h: &Harness<'_, App>) -> (Fills, Texts) {
    fn walk(shape: &Shape, clip: Rect, fills: &mut Fills, texts: &mut Texts) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| walk(s, clip, fills, texts)),
            Shape::Rect(r) => fills.push((r.fill, r.rect.intersect(clip))),
            Shape::Text(t) => {
                let at = t.visual_bounding_rect().intersect(clip);
                for s in &t.galley.job.sections {
                    let c = t.override_text_color.unwrap_or(s.format.color);
                    let c = if c == Color32::PLACEHOLDER {
                        t.fallback_color
                    } else {
                        c
                    };
                    texts.push((c, at, t.galley.text().to_owned()));
                }
            }
            _ => {}
        }
    }
    let (mut fills, mut texts) = (Vec::new(), Vec::new());
    for s in &h.output().shapes {
        walk(&s.shape, s.clip_rect, &mut fills, &mut texts);
    }
    fills.retain(|f| f.1.is_positive());
    texts.retain(|t| t.1.is_positive());
    (fills, texts)
}

fn light(c: Color32) -> bool {
    u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b()) > 3 * 0x90
}

#[test]
fn each_icon_opens_its_folder_written_in_ink() {
    let (mut h, user) = opened("tabs");
    for (label, tab) in FOLDERS {
        // The rack comes before the folder, whose name repeats the icon's.
        h.get_all_by_label(label).next().expect(label).click();
        steps(&mut h);
        assert_eq!(game(&h).government_tab(), Some(tab), "{label}");
        let window = frame(&h, "government");
        let (fills, texts) = colours(&h);
        assert!(
            fills
                .iter()
                .any(|f| f.0 == d::PAPER && window.contains_rect(f.1)),
            "{label}: the sheet"
        );
        // White on a pressed or primary button is the one light text of a sheet.
        let pale: Vec<_> = texts
            .iter()
            .filter(|t| window.contains_rect(t.1) && light(t.0) && t.0 != d::ON_ACTIVE)
            .collect();
        assert!(pale.is_empty(), "{label}: light text on paper: {pale:?}");
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// Every window of the campaign and the HUD around it are paper: nothing keeps the colours of the
/// main menu, and light text lies only on ink.
#[test]
fn every_window_is_on_paper() {
    use bf_ui_kit::tokens::night;
    let (mut h, user) = opened("everywhere");
    h.key_press(egui::Key::G);
    steps(&mut h);
    let dark = [
        night::SURFACE,
        night::SURFACE_RAISED,
        night::SURFACE_HOVER,
        night::SURFACE_SUNKEN,
    ];
    for (key, window) in [
        (egui::Key::Y, "population"),
        (egui::Key::R, "research-panel"),
        (egui::Key::N, "economy"),
        (egui::Key::J, "journal"),
    ] {
        h.key_press(key);
        steps(&mut h);
        let panels = [
            frame(&h, window),
            frame(&h, "country-figures"),
            frame(&h, "time"),
        ];
        let (fills, texts) = colours(&h);
        let left: Vec<_> = fills.iter().filter(|f| dark.contains(&f.0)).collect();
        assert!(left.is_empty(), "{window}: still dark: {left:?}");
        let pale: Vec<_> = texts
            .iter()
            .filter(|t| panels.iter().any(|p| p.contains_rect(t.1)))
            .filter(|t| [night::TEXT, night::TEXT_MUTED, night::ACCENT].contains(&t.0))
            .collect();
        assert!(pale.is_empty(), "{window}: light text on paper: {pale:?}");
        h.key_press(key);
        steps(&mut h);
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// Whether a page fades into the paper at the foot of the window: it goes on below.
fn fades_at_the_foot(h: &Harness<'_, App>, window: Rect) -> bool {
    fn meshes(shape: &Shape, out: &mut Vec<Rect>) {
        match shape {
            Shape::Vec(all) => all.iter().for_each(|s| meshes(s, out)),
            // The fade: bare paper at the edge, nothing at the other end.
            Shape::Mesh(m)
                if m.vertices.first().is_some_and(|v| v.color == d::PAPER)
                    && m.vertices
                        .last()
                        .is_some_and(|v| v.color == Color32::TRANSPARENT) =>
            {
                out.push(m.calc_bounds())
            }
            _ => {}
        }
    }
    let mut all = Vec::new();
    for s in &h.output().shapes {
        meshes(&s.shape, &mut all);
    }
    all.iter()
        .any(|r| window.contains_rect(*r) && window.bottom() - r.bottom() < 40.0)
}

/// Every folder opens with the same top, middle and size, whatever its page holds (rule J13), but
/// for the wider ones and for the Government's height on a tall screen; where the page goes on, it fades into the paper.
#[test]
fn every_folder_has_the_same_size() {
    let (mut h, user) = opened_at("size", egui::vec2(1280.0, 720.0));
    assert!(
        fades_at_the_foot(&h, frame(&h, "government")),
        "a page cut without a sign"
    );
    for screen in [
        egui::vec2(1280.0, 720.0),
        egui::vec2(1600.0, 900.0),
        egui::vec2(1920.0, 1080.0),
        egui::vec2(1920.0, 2400.0),
    ] {
        h.set_size(screen);
        steps(&mut h);
        let first = frame(&h, "government");
        assert!(
            first.bottom() <= screen.y && first.height() <= 940.0,
            "{first:?}"
        );
        for label in FOLDERS.map(|f| f.0) {
            h.get_all_by_label(label).next().expect(label).click();
            steps(&mut h);
            let now = frame(&h, "government");
            if label == "Government" && screen.y >= 900.0 {
                // On a tall screen it is as high as what it holds, from the same top.
                assert_eq!(now.top(), first.top(), "{label} at {screen:?}");
                assert!(now.bottom() <= first.bottom(), "{label} at {screen:?}");
                assert!(now.width() >= first.width(), "{label} at {screen:?}");
                assert!(!fades_at_the_foot(&h, now), "{label} cut at {screen:?}");
            } else if ["Laws", "Government"].contains(&label) {
                // Wider, with the same middle, top and foot.
                let aside = (now.center().x - first.center().x).abs();
                assert!(aside < 1.0, "{label} at {screen:?}: {now:?}, {first:?}");
                assert_eq!(now.y_range(), first.y_range(), "{label} at {screen:?}");
                assert!(now.width() >= first.width(), "{label} at {screen:?}");
            } else {
                assert_eq!(now, first, "{label} at {screen:?}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// The line under a tab's title gives the unit of its numbers, not a lesson on the pointer.
#[test]
fn the_tabs_do_not_teach_the_pointer() {
    let folder = common::layout::root().join("assets/i18n");
    for (locale, lesson) in [("pt-BR", "cursor"), ("en", "Hover")] {
        for (file, key) in [
            ("government.ftl", "gov-budget-basis"),
            ("government.ftl", "gov-money-basis"),
            ("tariffs.ftl", "tariff-line"),
        ] {
            let text = std::fs::read_to_string(folder.join(locale).join(file)).unwrap();
            let line = text
                .lines()
                .find(|l| l.starts_with(&format!("{key} =")))
                .unwrap_or_else(|| panic!("{locale} {key}"));
            assert!(!line.contains(lesson), "{locale}: {line}");
        }
    }
}

/// The rack of icons and the open folder never cover each other, and neither leaves the screen.
#[test]
fn the_rack_stands_beside_the_open_folder() {
    let (mut h, user) = opened("rack");
    for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        h.set_size(egui::vec2(w, hh));
        steps(&mut h);
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, hh));
        let (rack, window) = (frame(&h, "folders"), frame(&h, "government"));
        assert!(screen.contains_rect(rack), "{w}×{hh}: {rack:?}");
        assert!(screen.contains_rect(window), "{w}×{hh}: {window:?}");
        assert!(
            rack.right() < window.left(),
            "{w}×{hh}: the rack {rack:?} under the folder {window:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// The folders that were buttons of the clock's bar open the same windows, by their icon and by
/// their key, and the key of the government still opens it.
#[test]
fn the_folders_of_the_other_windows_open_them() {
    let (mut h, user) = opened_at("others", egui::vec2(1600.0, 900.0));
    let population = |h: &Harness<'_, App>| game(h).open_windows() == ["population"];
    h.key_press(egui::Key::G);
    steps(&mut h);
    assert!(game(&h).open_windows().is_empty(), "the government closed");
    for (label, key, window) in [
        ("Agendas", egui::Key::J, "journal"),
        ("Economy", egui::Key::N, "economy"),
        ("Research", egui::Key::R, "research-panel"),
    ] {
        let shown = |h: &Harness<'_, App>| nodes(h).iter().any(|n| n.label == window);
        assert!(!shown(&h), "{label} before");
        h.get_all_by_label(label).next().expect(label).click();
        steps(&mut h);
        assert!(shown(&h), "{label} by its folder");
        h.key_press(key);
        steps(&mut h);
        assert!(!shown(&h), "{label} closed by its key");
        h.key_press(key);
        steps(&mut h);
        assert!(shown(&h), "{label} by its key");
        h.key_press(egui::Key::Escape);
        steps(&mut h);
    }
    let was = population(&h);
    h.get_all_by_label("Population").next().unwrap().click();
    steps(&mut h);
    assert_ne!(population(&h), was, "the population by its folder");
    h.key_press(egui::Key::Y);
    steps(&mut h);
    assert_eq!(population(&h), was, "the population by its key");
    let _ = std::fs::remove_dir_all(&user);
}

/// The rack covers no other panel, from 960 × 540 to 1080p, at its place and where the player
/// moved it.
#[test]
fn the_rack_covers_nothing() {
    use bf_client::hud::{Anchor, PanelId, Placement};
    let (mut h, user) = opened("clear");
    h.key_press(egui::Key::G);
    steps(&mut h);
    let home = h.state().shared.hud.layout.place(PanelId::Folders);
    let moved = Placement {
        anchor: Anchor::TopRight,
        offset: [-40.0, 200.0],
        visible: true,
    };
    for place in [home, moved] {
        h.state_mut()
            .shared
            .hud
            .layout
            .set_place(PanelId::Folders, place);
        h.state_mut().shared.hud.changed();
        for (w, hh) in [
            (960.0, 540.0),
            (1280.0, 720.0),
            (1600.0, 900.0),
            (1920.0, 1080.0),
        ] {
            h.set_size(egui::vec2(w, hh));
            steps(&mut h);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, hh));
            let rack = frame(&h, "folders");
            assert!(screen.contains_rect(rack), "{w}×{hh}: {rack:?}");
            let all = nodes(&h);
            for n in &all {
                let panel = ["time", "country-figures", "overview", "country-panel"];
                if panel.contains(&n.label.as_str()) || n.label.starts_with("Map mode") {
                    assert!(
                        !rack.shrink(0.5).intersects(n.rect),
                        "{w}×{hh}: the rack {rack:?} over {} {:?}",
                        n.label,
                        n.rect
                    );
                }
            }
            assert!(
                all.iter().any(|n| n.label.starts_with("Map mode")),
                "{w}×{hh}: no map modes"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// A folder moved takes the others with it: the next one opens with the middle it was left with.
/// The screen is wide enough for the laws not to be pushed in by its edge.
#[test]
fn the_folders_share_the_place_the_player_gave() {
    let (mut h, user) = opened_at("places", egui::vec2(1920.0, 1080.0));
    let budget = frame(&h, "government");
    let from = budget.min + egui::vec2(300.0, d_head());
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    let to = from + egui::vec2(120.0, 0.0);
    h.hover_at(to);
    h.run_steps(1);
    h.drop_at(to);
    steps(&mut h);
    let moved = frame(&h, "government");
    assert!(moved.left() > budget.left() + 60.0, "{budget:?} {moved:?}");
    h.key_press(egui::Key::L);
    steps(&mut h);
    let laws = frame(&h, "government");
    assert!(
        (laws.center_top() - moved.center_top()).length() < 1.0,
        "the laws open where the budget was left: {laws:?}, {moved:?}"
    );
    h.key_press(egui::Key::B);
    steps(&mut h);
    assert_eq!(frame(&h, "government").left(), moved.left());
    let _ = std::fs::remove_dir_all(&user);
}

/// From the top of the window to the strip it is moved by.
fn d_head() -> f32 {
    bf_ui_kit::dossier::TABS_H + 10.0
}
