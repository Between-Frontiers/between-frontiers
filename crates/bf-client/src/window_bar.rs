//! The window's bar where the system leaves it to the game: GNOME on Wayland draws none, and the
//! one the window library puts in its place is a sketch whose buttons are bare squares. The game
//! asks for a window without a bar and draws its own (`bf_ui_kit::window_bar`): minimize,
//! maximize, close, move by the bar and resize by the edges.
//!
//! The room of the bar is given to egui as the safe area's top inset, so every screen, window and
//! notice, which are placed inside `content_rect`, stays under it.

use bf_i18n::I18n;
use bf_ui_kit::window_bar::{self, Act, HEIGHT, Words};
use egui::{CursorIcon, Order, Rect, ResizeDirection, Sense, Ui, ViewportCommand, pos2};

/// How far into the window an edge can be taken, and a corner along each of its two edges.
const EDGE: f32 = 5.0;
const CORNER: f32 = 16.0;

/// Whether the system leaves the bar to the program: GNOME, and only on Wayland.
pub fn left_to_us() -> bool {
    crate::display::wayland() && std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| is_gnome(&d))
}

/// `XDG_CURRENT_DESKTOP` is a list of names, as in "ubuntu:GNOME".
fn is_gnome(desktop: &str) -> bool {
    desktop.split(':').any(|d| d.eq_ignore_ascii_case("gnome"))
}

/// The room the bar takes from a window that has it.
pub fn insets(shown: bool) -> egui::SafeAreaInsets {
    egui::SafeAreaInsets(egui::epaint::MarginF32 {
        top: if shown { HEIGHT } else { 0.0 },
        ..Default::default()
    })
}

/// Draws the bar over everything, and the edges that resize the window. True when the system took
/// the pointer, to move or to resize: it keeps the release of the button to itself.
pub fn show(ui: &mut Ui, i18n: &I18n) -> bool {
    let whole = ui.ctx().viewport_rect();
    let maximized = ui.input(|i| i.viewport().maximized).unwrap_or(false);
    let bar = Rect::from_min_max(whole.min, pos2(whole.right(), whole.top() + HEIGHT));
    let act = layer(ui, 0, bar, |ui| {
        let maximize = if maximized {
            "window-restore"
        } else {
            "window-maximize"
        };
        let words = Words {
            minimize: &i18n.tr("window-minimize"),
            maximize: &i18n.tr(maximize),
            close: &i18n.tr("window-close"),
        };
        window_bar::show(ui, bar, "Between Frontiers", maximized, &words)
    });
    let ctx = ui.ctx().clone();
    match act {
        Some(Act::Minimize) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
        Some(Act::Maximize) => ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized)),
        Some(Act::Close) => ctx.send_viewport_cmd(ViewportCommand::Close),
        Some(Act::Move) => {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            return true;
        }
        None => {}
    }
    !maximized && resize(ui, whole)
}

/// The eight parts of the window's edge. True when one was taken.
fn resize(ui: &mut Ui, whole: Rect) -> bool {
    let mut taken = false;
    for (i, (rect, way, cursor)) in edges(whole).into_iter().enumerate() {
        let pressed = layer(ui, i + 1, rect, |ui| {
            ui.interact(rect, ui.scope_id().with("edge"), Sense::drag())
                .on_hover_cursor(cursor)
                .is_pointer_button_down_on()
                && ui.input(|i| i.pointer.primary_pressed())
        });
        if pressed {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(way));
            taken = true;
        }
    }
    taken
}

/// The edges first and the corners last, so that a corner wins over the edges it is made of.
fn edges(w: Rect) -> [(Rect, ResizeDirection, CursorIcon); 8] {
    use CursorIcon as C;
    use ResizeDirection as D;
    let at = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    let (l, t, r, b) = (w.left(), w.top(), w.right(), w.bottom());
    // A corner is a square; its inner part would cover what is under it, so it stays small.
    let c = CORNER / 2.0;
    [
        (at(l, t, r, t + EDGE), D::North, C::ResizeVertical),
        (at(l, b - EDGE, r, b), D::South, C::ResizeVertical),
        (at(l, t, l + EDGE, b), D::West, C::ResizeHorizontal),
        (at(r - EDGE, t, r, b), D::East, C::ResizeHorizontal),
        (at(l, t, l + c, t + c), D::NorthWest, C::ResizeNwSe),
        (at(r - c, t, r, t + c), D::NorthEast, C::ResizeNeSw),
        (at(l, b - c, l + c, b), D::SouthWest, C::ResizeNeSw),
        (at(r - c, b - c, r, b), D::SouthEast, C::ResizeNwSe),
    ]
}

/// A layer over the game's windows, its shades and its tips.
fn layer<R>(ui: &Ui, n: usize, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Area::new(egui::Id::NULL.with(("bf-window", n)))
        .order(Order::Tooltip)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ui.ctx(), |ui| {
            ui.set_clip_rect(rect);
            ui.allocate_rect(rect, Sense::hover());
            add(ui)
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_is_told_by_its_name_in_the_list() {
        for (desktop, gnome) in [
            ("GNOME", true),
            ("ubuntu:GNOME", true),
            ("KDE", false),
            ("", false),
        ] {
            assert_eq!(is_gnome(desktop), gnome, "{desktop}");
        }
    }

    /// Every edge is inside the window, and the close button keeps most of itself.
    #[test]
    fn the_edges_leave_the_corner_button_free() {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(960.0, 570.0));
        for (r, way, _) in edges(whole) {
            assert!(whole.contains_rect(r), "{way:?}");
            assert!(
                !r.contains(pos2(938.0, 15.0)),
                "{way:?} covers the close button"
            );
        }
    }
}
