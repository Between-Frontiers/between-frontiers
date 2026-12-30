//! The bar of the game's own window, on the systems that leave it to the program to draw one: the
//! edge of a manila folder with the game's name and the three buttons every window has.

use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::icons::close_mark;
use crate::theme::stamp;
use crate::tokens::{color, dossier as d, size};

/// Height of the bar.
pub const HEIGHT: f32 = 30.0;
/// Width of each button: as tall as the bar, a little wider, so that the corner is easy to hit.
const BUTTON_W: f32 = 44.0;
/// Side of the drawing on a button.
const MARK: f32 = 10.0;

/// What the player asked of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Minimize,
    /// Fills the screen, or goes back to its size.
    Maximize,
    Close,
    /// Took the bar to move the window.
    Move,
}

/// What the buttons say on hover and to a screen reader.
pub struct Words<'a> {
    pub minimize: &'a str,
    /// "Maximize", or "Restore" while the window fills the screen.
    pub maximize: &'a str,
    pub close: &'a str,
}

/// Draws the bar in `rect`. Its empty part moves the window, and two clicks there maximize it.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    title: &str,
    maximized: bool,
    words: &Words<'_>,
) -> Option<Act> {
    let bar = ui.interact(
        rect,
        ui.scope_id().with("window-bar"),
        Sense::click_and_drag(),
    );
    let p = ui.painter();
    p.rect_filled(rect, 0.0, d::FOLDER);
    let edge = Stroke::new(1.0, d::FOLDER_EDGE);
    p.hline(rect.x_range(), rect.bottom() - 0.5, edge);
    let name = p.layout_no_wrap(title.to_owned(), stamp(size::BODY), d::INK_MUTED_ON_FOLDER);
    p.galley(
        rect.center() - name.size() / 2.0,
        name,
        d::INK_MUTED_ON_FOLDER,
    );

    let mut out = None;
    if bar.drag_started_by(egui::PointerButton::Primary) {
        out = Some(Act::Move);
    }
    if bar.double_clicked() {
        out = Some(Act::Maximize);
    }
    let acts = [
        (Act::Close, words.close),
        (Act::Maximize, words.maximize),
        (Act::Minimize, words.minimize),
    ];
    for (i, (act, label)) in acts.into_iter().enumerate() {
        let right = rect.right() - BUTTON_W * i as f32;
        let at = Rect::from_min_max(
            pos2(right - BUTTON_W, rect.top()),
            pos2(right, rect.bottom() - 1.0),
        );
        if button(ui, at, act, label, maximized).clicked() {
            out = Some(act);
        }
    }
    out
}

fn button(ui: &mut Ui, rect: Rect, act: Act, label: &str, maximized: bool) -> Response {
    let r = ui.interact(
        rect,
        ui.scope_id().with(("window-bar", act as u8)),
        Sense::click(),
    );
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let danger = act == Act::Close && r.hovered();
    if r.hovered() {
        let fill = if danger {
            color::DANGER
        } else {
            d::FOLDER_HOVER
        };
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    let tint = if danger {
        d::PAPER
    } else {
        d::INK_MUTED_ON_FOLDER
    };
    draw(ui, rect.center(), act, maximized, tint);
    r.on_hover_text(crate::components::tooltip_text(label))
}

/// The three drawings every window has: a line at the foot, a frame (two, one behind the other,
/// to go back to the size), and a cross.
fn draw(ui: &Ui, c: Pos2, act: Act, maximized: bool, tint: Color32) {
    let p = ui.painter();
    let line = Stroke::new(1.5, tint);
    let h = MARK / 2.0;
    match act {
        Act::Minimize => {
            p.hline(c.x - h..=c.x + h, c.y + h - 1.0, line);
        }
        Act::Maximize if maximized => {
            let front = Rect::from_center_size(c + vec2(-1.0, 1.0), Vec2::splat(MARK - 2.0));
            p.rect_stroke(front, 0.0, line, StrokeKind::Middle);
            let (top, right) = (front.top() - 2.5, front.right() + 2.5);
            p.line(
                vec![
                    pos2(front.left() + 2.5, top),
                    pos2(right, top),
                    pos2(right, front.bottom() - 2.5),
                ],
                line,
            );
        }
        Act::Maximize => {
            let frame = Rect::from_center_size(c, Vec2::splat(MARK));
            p.rect_stroke(frame, 0.0, line, StrokeKind::Middle);
        }
        Act::Close => close_mark(p, c, MARK, Stroke::new(1.8, tint)),
        Act::Move => {}
    }
}
