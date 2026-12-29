//! What a component is drawn on. The whole game is on paper ([`crate::theme::install`]); the main
//! menu, written straight over the dark map, puts itself at [`set_night`]. The shared components,
//! and the screens through [`ink`], take their colours from the surface.
//!
//! The mark is `Visuals::dark_mode` of the [`Ui`]'s own style: child areas inherit it, and what
//! opens in a layer of its own (tooltips, popups, windows) starts from the global style, which is
//! paper. Nothing has to be put back.

use egui::{Color32, FontId, Stroke, Ui, Visuals, style::Selection};

use crate::theme::{typed_bold, widgets};
use crate::tokens::{dossier, night};

/// The colours of a surface, by role; the names are those of [`crate::tokens::color`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    /// What is picked.
    pub accent_soft: Color32,
    /// The one action a screen is about: at rest, under the pointer, pressed.
    pub primary: Color32,
    pub primary_hover: Color32,
    pub primary_pressed: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub positive: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub sunken: Color32,
}

pub static NIGHT: Ink = Ink {
    text: night::TEXT,
    text_muted: night::TEXT_MUTED,
    text_faint: night::TEXT_FAINT,
    accent: night::ACCENT,
    accent_hover: night::ACCENT_HOVER,
    on_accent: night::ON_ACCENT,
    accent_soft: night::ACCENT_SOFT,
    primary: night::ACCENT,
    primary_hover: night::ACCENT_HOVER,
    primary_pressed: night::ACCENT_PRESSED,
    danger: night::DANGER,
    danger_soft: night::DANGER_SOFT,
    positive: night::POSITIVE,
    border: night::BORDER,
    border_strong: night::BORDER_STRONG,
    raised: night::SURFACE_RAISED,
    hover: night::SURFACE_HOVER,
    sunken: night::SURFACE_SUNKEN,
};

pub static PAPER: Ink = Ink {
    text: dossier::INK,
    text_muted: dossier::INK_MUTED,
    // The sheet has no fainter ink that still reads.
    text_faint: dossier::INK_MUTED,
    accent: dossier::INK_HEADING,
    accent_hover: dossier::INK,
    on_accent: dossier::ON_ACTIVE,
    accent_soft: dossier::PAPER_PICKED,
    primary: dossier::ACTIVE,
    primary_hover: dossier::ACTIVE_HOVER,
    primary_pressed: dossier::ACTIVE,
    danger: dossier::STAMP,
    danger_soft: dossier::PAPER_DANGER,
    positive: dossier::INK_POSITIVE,
    border: dossier::SEPARATOR,
    border_strong: dossier::CONTROL_BORDER,
    raised: dossier::PAPER_RAISED,
    hover: dossier::PAPER_HOVER,
    sunken: dossier::PAPER_SUNKEN,
};

/// The colours of the surface `ui` draws on.
pub fn ink(ui: &Ui) -> &'static Ink {
    if on_paper(ui) { &PAPER } else { &NIGHT }
}

pub fn on_paper(ui: &Ui) -> bool {
    !ui.visuals().dark_mode
}

/// The font of a number: typed on paper, `today` elsewhere, at the same size.
pub fn figure(ui: &Ui, today: FontId) -> FontId {
    if on_paper(ui) {
        typed_bold(today.size)
    } else {
        today
    }
}

/// Puts `ui` and what is drawn in it from here straight over the dark map.
pub fn set_night(ui: &mut Ui) {
    dress(ui.visuals_mut(), &NIGHT, night::SURFACE, true);
}

/// egui's own visuals on a surface filled with `fill`.
pub(crate) fn dress(v: &mut Visuals, i: &Ink, fill: Color32, dark: bool) {
    v.dark_mode = dark;
    v.override_text_color = None;
    v.panel_fill = fill;
    v.window_fill = fill;
    v.window_stroke = Stroke::new(1.0, i.border);
    v.extreme_bg_color = i.raised;
    v.faint_bg_color = i.hover;
    v.hyperlink_color = i.accent;
    v.error_fg_color = i.danger;
    v.warn_fg_color = i.danger;
    v.selection = Selection {
        bg_fill: i.accent_soft,
        stroke: Stroke::new(1.0, i.accent),
    };
    v.text_cursor.stroke = Stroke::new(1.5, i.accent);
    v.widgets = widgets(i, fill);
}

/// Tag of a part of the screen with room to spare.
const ROOMY: &str = "bf.roomy";

/// Draws `add` with larger letters and taller rows where `on`: a sheet that grew with the screen
/// reads from as far as the small one did, instead of leaving the paper bare.
pub fn roomy<R>(ui: &mut egui::Ui, on: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if !on {
        return add(ui);
    }
    let tag = egui::UiStackInfo::default().with_tag(ROOMY);
    ui.scope_builder(egui::UiBuilder::new().ui_stack_info(tag), add)
        .inner
}

/// Tag of a part of the screen a step up the scale of letters.
const LARGER: &str = "bf.larger";

/// Draws `add` a step up the scale of letters where `on`: on a large screen, what is read from the
/// map. The rows and the boxes keep their size.
pub fn larger<R>(ui: &mut egui::Ui, on: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if !on {
        return add(ui);
    }
    let tag = egui::UiStackInfo::default().with_tag(LARGER);
    ui.scope_builder(egui::UiBuilder::new().ui_stack_info(tag), add)
        .inner
}

fn is_larger(ui: &egui::Ui) -> bool {
    ui.stack().iter().any(|level| level.tags().contains(LARGER))
}

/// A size of letter from the scale, as it is drawn here ([`larger`]).
pub fn lettered(ui: &egui::Ui, size: f32) -> f32 {
    if is_larger(ui) { size + 2.0 } else { size }
}

pub(crate) fn is_roomy(ui: &egui::Ui) -> bool {
    ui.stack().iter().any(|level| level.tags().contains(ROOMY))
}

/// A size of letter from the scale, as it is drawn here ([`roomy`] or [`larger`]).
pub fn sized(ui: &egui::Ui, size: f32) -> f32 {
    if is_roomy(ui) {
        size + 2.0
    } else {
        lettered(ui, size)
    }
}

/// The height of a row, as it is drawn here ([`roomy`]).
pub fn row_height(ui: &egui::Ui, height: f32) -> f32 {
    if is_roomy(ui) { height + 7.0 } else { height }
}

/// One line of text cut with an ellipsis at `width`.
pub fn one_line(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}
