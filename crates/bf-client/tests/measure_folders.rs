//! Where every section of every folder falls: writes each node of the folder's window to
//! `target/measure/folders.tsv` (or `BF_MEASURE_DIR`), for Brazil at two sizes and for other
//! countries at the smaller one, ten years into the player's game. A section born out of sight
//! needs a reason to be in its folder (`docs/design-rules.md`).
//! `cargo test -p bf-client --test measure_folders -- --ignored`.

#[path = "common/build_case.rs"]
mod build_case;
mod common;
#[path = "common/pick_case.rs"]
mod pick_case;

use std::fmt::Write as _;

use bf_client::screens::folders_rail::Folder;
use bf_client::screens::government::Tab;
use bf_sim::data::GameData;
use bf_sim::game::GameCommand;
use common::layout::{app, nodes, root};
use egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use pick_case::{H, game, open, until};

const UNTIL: Date = Date {
    year: 1935,
    month: 3,
    day: 4,
};

/// Great powers, debtors, colonies' owners, small countries and dominions.
const OTHERS: [&str; 14] = [
    "USA", "GBR", "FRA", "GER", "ITA", "JPN", "ARG", "MEX", "POL", "TUR", "SWE", "CHL", "BEL",
    "GRE",
];

/// A folder: its key, its window, and the pages inside it by the name of their tab.
type Case = (Folder, Key, bool, &'static str, &'static [&'static str]);

const CASES: [Case; 13] = [
    (
        Folder::Government(Tab::Governing),
        Key::L,
        true,
        "government",
        &[],
    ),
    (
        Folder::Government(Tab::Laws),
        Key::L,
        false,
        "government",
        &[],
    ),
    (Folder::Agendas, Key::J, false, "journal", &[]),
    (
        Folder::Government(Tab::Budget),
        Key::B,
        false,
        "government",
        &[],
    ),
    (
        Folder::Government(Tab::Money),
        Key::M,
        false,
        "government",
        &[],
    ),
    (
        Folder::Government(Tab::Ledger),
        Key::M,
        true,
        "government",
        &[],
    ),
    (
        Folder::Economy,
        Key::N,
        false,
        "economy",
        &["economy-tab-states", "economy-tab-goods"],
    ),
    (
        Folder::Government(Tab::Works),
        Key::B,
        true,
        "government",
        &[],
    ),
    (
        Folder::Government(Tab::Trade),
        Key::T,
        true,
        "government",
        &[],
    ),
    (Folder::Research, Key::R, false, "research-panel", &[]),
    (Folder::Population, Key::Y, false, "population", &[]),
    (
        Folder::Government(Tab::Forces),
        Key::T,
        false,
        "government",
        &[
            "defence-page-people",
            "defence-page-supplies",
            "defence-page-doctrine",
            "defence-page-nuclear",
        ],
    ),
    (Folder::Influence, Key::I, false, "influence", &[]),
];

fn settle(h: &mut H) {
    for _ in 0..16 {
        std::thread::sleep(std::time::Duration::from_millis(15));
        h.run_steps(1);
    }
}

/// The nodes of the window `name`, one a line, after the columns of `head`.
fn write(h: &H, head: &str, name: &str, out: &mut String) {
    let all = nodes(h);
    let Some(window) = all.iter().find(|n| n.label == name).map(|n| n.rect) else {
        writeln!(out, "{head}\tnone").unwrap();
        return;
    };
    let mut line = |kind: &str, label: &str, r: egui::Rect, scrolled: bool| {
        let label: String = label.split_whitespace().collect::<Vec<_>>().join(" ");
        let (x, y, w, t) = (r.left(), r.top(), r.width(), r.height());
        writeln!(
            out,
            "{head}\t{kind}\t{x:.0}\t{y:.0}\t{w:.0}\t{t:.0}\t{scrolled}\t{label}"
        )
        .unwrap();
    };
    line("window", name, window, false);
    for n in &all {
        // What scrolls keeps its place across the window, and may lie above or below it.
        let inside = n.rect.left() >= window.left() - 1.0 && n.rect.right() <= window.right() + 1.0;
        let here = n.scrolled || window.contains(n.rect.center());
        if n.label.is_empty() || n.label == name || !inside || !here {
            continue;
        }
        let kind = if n.board {
            "board".to_owned()
        } else {
            format!("{:?}", n.role)
        };
        line(&kind, &n.label, n.rect, n.scrolled);
    }
}

fn measure(h: &mut H, tag: &str, size: egui::Vec2, out: &mut String) {
    let width = size.x;
    for (folder, key, shift, window, pages) in CASES {
        let with = if shift {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        h.key_press_modifiers(with, key);
        settle(h);
        let there = game(h).open_folder();
        if there != Some(folder) {
            writeln!(out, "{tag}\t{width}\t{folder:?}\t-\tclosed {there:?}").unwrap();
            continue;
        }
        write(h, &format!("{tag}\t{width}\t{folder:?}\t-"), window, out);
        for page in pages {
            let name = h.state().shared.i18n.tr(page);
            let found = h.query_all(by().label(name.as_str())).next();
            let Some(tab) = found else {
                writeln!(out, "{tag}\t{width}\t{folder:?}\t{page}\tno tab").unwrap();
                continue;
            };
            tab.click();
            settle(h);
            write(
                h,
                &format!("{tag}\t{width}\t{folder:?}\t{page}"),
                window,
                out,
            );
        }
        h.key_press_modifiers(with, key);
        h.run_steps(4);
    }
}

#[test]
#[ignore = "ten years of the game and every folder: a measure, run by hand"]
fn where_every_section_falls() {
    GameData::open_with_profile("play");
    let mut s = build_case::played(&root(), "BRA", 6);
    s.sim.run_until(UNTIL);
    let base = std::env::temp_dir().join(format!("bf-measure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (small, large) = (vec2(1280.0, 720.0), vec2(1920.0, 1080.0));
    let mut out = String::new();
    let brazil = [("BRA", small), ("BRA", large)];
    for (tag, size) in brazil.into_iter().chain(OTHERS.map(|t| (t, small))) {
        if s.world().player != s.world().country_by_tag(tag) {
            s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
            let day = s.clock().date.to_days() + 8;
            s.sim.run_until(Date::from_days(day));
        }
        let user = base.join(format!("{tag}-{}", size.x));
        let mut h = app(user.clone(), "pt-BR", size);
        open(&mut h, &user, &s, tag);
        assert!(
            until(&mut h, |h| game(h).snapshot().government.is_some()),
            "{tag}: no figures"
        );
        settle(&mut h);
        measure(&mut h, tag, size, &mut out);
    }
    let to = std::env::var_os("BF_MEASURE_DIR")
        .map_or_else(|| root().join("target/measure"), std::path::PathBuf::from);
    std::fs::create_dir_all(&to).unwrap();
    std::fs::write(to.join("folders.tsv"), out).unwrap();
    println!("{}", to.join("folders.tsv").display());
    let _ = std::fs::remove_dir_all(&base);
}
