//! The government's folders standing in a rack at the left edge: an icon for each, which opens its
//! folder alone over the map.

use bf_i18n::I18n;
use bf_ui_kit::dossier;
use egui::{Rect, Ui, Vec2, pos2, vec2};

use super::government::Tab;
use crate::keys;

const FOLDER: Vec2 = vec2(44.0, 40.0);
const GAP: f32 = 4.0;

/// The rack's size, with the room the open folder is pulled out into.
pub const SIZE: Vec2 = vec2(
    FOLDER.x + dossier::RACK_PULL,
    (FOLDER.y + GAP) * Tab::ALL.len() as f32 - GAP,
);

/// Draws the rack at `rect`; the folder asked for, if any.
pub fn show(ui: &mut Ui, rect: Rect, i18n: &I18n, open: Option<Tab>) -> Option<Tab> {
    super::mark_frame(ui, rect, "folders");
    let mut asked = None;
    for (i, tab) in Tab::ALL.into_iter().enumerate() {
        let y = rect.top() + (FOLDER.y + GAP) * i as f32;
        let at = Rect::from_min_size(pos2(rect.left(), y), FOLDER);
        let name = i18n.tr(tab.label_key());
        let button = dossier::rack_folder(ui, at, tab.icon(), &name, open == Some(tab));
        let tip = format!(
            "{}\n{}",
            keys::tip(ui.ctx(), &name, tab.command()),
            i18n.tr(tab.tip_key())
        );
        let button = button.on_hover_text(bf_ui_kit::tooltip_text(&tip));
        if keys::pressed(ui, tab.command(), &button) {
            asked = Some(tab);
        }
    }
    asked
}
