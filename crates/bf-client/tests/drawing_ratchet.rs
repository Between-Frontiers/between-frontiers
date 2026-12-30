//! Screens put components of `bf-ui-kit` together and draw nothing themselves
//! (`docs/design-rules.md`, G2 and G3). What is left from before is counted here, and the count only
//! goes down: a screen that comes over to the kit lowers [`LEFT`] in the same change.

use std::path::{Path, PathBuf};

/// Direct drawing and literal colours still in `src/screens/`.
const LEFT: usize = 321;

/// They draw on the map, not on a sheet.
const ON_THE_MAP: [&str; 3] = ["fronts.rs", "map_pick.rs", "pen.rs"];

/// Calls that paint, and colours written by hand.
const DRAWING: [&str; 26] = [
    ".rect_filled(",
    ".rect_stroke(",
    ".rect(",
    ".galley(",
    ".galley_with_override_text_color(",
    ".hline(",
    ".vline(",
    ".line_segment(",
    ".circle(",
    ".circle_filled(",
    ".circle_stroke(",
    ".arrow(",
    "painter().text(",
    "painter.text(",
    "Shape::line",
    "Shape::dashed_line",
    "Shape::dotted_line",
    "Shape::convex_polygon",
    "Shape::closed_line",
    "Shape::mesh",
    "Shape::rect_",
    "Shape::circle_",
    "hatched_bar(",
    "Color32::from_",
    "Color32::WHITE",
    "Color32::BLACK",
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// How many times `source` draws, without its comments and its tests. Line breaks inside a chain of
/// calls do not hide one.
fn drawn(source: &str) -> usize {
    let code: String = source
        .split("#[cfg(test)]")
        .next()
        .unwrap()
        .lines()
        .map(|l| l.split("//").next().unwrap().trim())
        .collect();
    DRAWING.iter().map(|d| code.matches(d).count()).sum()
}

#[test]
fn direct_drawing_only_goes_down() {
    let mut files = Vec::new();
    let screens = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/screens");
    sources(&screens, &mut files);
    let mut by_file: Vec<(usize, String)> = files
        .iter()
        .map(|p| {
            let name = p.strip_prefix(&screens).unwrap().display().to_string();
            (drawn(&std::fs::read_to_string(p).unwrap()), name)
        })
        .filter(|(_, name)| !ON_THE_MAP.contains(&name.as_str()))
        .collect();
    by_file.sort_by(|a, b| b.cmp(a));
    let total: usize = by_file.iter().map(|f| f.0).sum();
    let most: Vec<String> = by_file
        .iter()
        .take(12)
        .map(|(n, name)| format!("{name} {n}"))
        .collect();
    println!("{total} in all: {}", most.join(", "));
    assert!(
        total <= LEFT,
        "{total} direct drawings in the screens, {LEFT} before: compose components of bf-ui-kit \
         (docs/design-rules.md). The files with the most: {}",
        most.join(", ")
    );
    assert!(
        total == LEFT,
        "{total} direct drawings, fewer than the {LEFT} kept: lower LEFT to {total}"
    );
}

#[test]
fn the_count_sees_through_line_breaks_and_not_into_comments() {
    let s = "ui.painter()\n    .rect_filled(r, 0, c);\n// p.vline(x)\nlet c = Color32::from_rgb(1, 2, 3);\n#[cfg(test)]\np.vline(x)";
    assert_eq!(drawn(s), 2);
}
