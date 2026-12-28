//! The folder of who governs, open in a campaign, for its layout test and its prints.
#![allow(dead_code)]

use bf_client::App;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

/// The rules that make the whole folder: without them it goes on with fewer parts.
pub const RULES: &str = "who_governs,characters";

/// Presses the button whose name starts with `part`, which ends in ": ", or is `part`: the last
/// one, as the rail of folders comes first.
pub fn press(h: &mut Harness<'_, App>, part: &str) {
    let find = |h: &Harness<'_, App>, act: fn(&egui_kittest::Node<'_>)| {
        let button = by()
            .role(egui::accesskit::Role::Button)
            .label_contains(part);
        let found = h.query_all(button).filter(|n| {
            let label = n.accesskit_node().label();
            label.is_some_and(|l| l == part || part.ends_with(": ") && l.starts_with(part))
        });
        act(&found.last().unwrap_or_else(|| panic!("no button {part:?}")));
    };
    // Where it is once the list stopped scrolling.
    find(h, |n| n.scroll_to_me());
    h.run_steps(20);
    find(h, |n| n.click());
    h.run_steps(8);
}

/// Opens the folder from its key.
pub fn open_folder(h: &mut Harness<'_, App>) {
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::L);
    h.run_steps(8);
}
