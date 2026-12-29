//! Pieces of the lens of works: the rows of its catalogue and of its queue, the mark of where a row
//! being dragged will land, the table that compares today, the queue and the order, and the samples
//! of its legend.

use egui::{Color32, Rangef, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::theme::{sans, sans_semibold};
use crate::tokens::{radius, size, space};
use crate::{Icon, figure, ink, one_line, paint_icon, paint_row_rule, picked_row};

/// Side of the mark of a warning before a line.
const MARK: f32 = 14.0;

/// A building of the catalogue: its name and cost, and under them how the country stands of what it
/// makes.
pub struct KindRow<'a> {
    pub name: &'a str,
    pub cost: &'a str,
    pub line: &'a str,
    /// The line is a warning: a mark and the ink of what goes wrong.
    pub alarm: bool,
    /// It cannot be ordered now.
    pub closed: bool,
    pub picked: bool,
}

impl KindRow<'_> {
    pub const HEIGHT: f32 = 48.0;

    pub fn show(self, ui: &mut Ui) -> Response {
        let size_of = vec2(ui.available_width(), Self::HEIGHT);
        let (row, response) = ui.allocate_exact_size(size_of, Sense::click());
        if !ui.is_rect_visible(row) {
            return response;
        }
        let words = format!("{}, {}, {}", self.name, self.cost, self.line);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, self.picked, &words)
        });
        ground(ui, row, &response, self.picked);
        let inks = ink(ui);
        let tint = if self.closed {
            inks.text_muted
        } else {
            inks.text
        };
        let (left, right) = (row.left() + space::MD, row.right() - space::MD);
        let font = figure(ui, sans_semibold(size::BODY));
        let cost = one_line(ui, self.cost, font, tint, 96.0);
        let end = right - cost.size().x;
        let top = row.top() + 6.0;
        ui.painter().galley(pos2(end, top), cost, tint);
        let font = sans_semibold(size::BODY);
        let name = one_line(ui, self.name, font, tint, end - left - space::SM);
        ui.painter().galley(pos2(left, top), name, tint);
        let at = pos2(left, top + 19.0);
        under(ui, at, right, self.line, self.alarm);
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

/// The second line of a row, with the mark where it is a warning.
fn under(ui: &Ui, at: egui::Pos2, right: f32, line: &str, alarm: bool) {
    let inks = ink(ui);
    let (mut x, mut tint) = (at.x, inks.text_muted);
    if alarm {
        tint = inks.danger;
        let mark = Rect::from_min_size(at + vec2(0.0, 1.0), Vec2::splat(MARK));
        paint_icon(ui, Icon::Alert, mark, tint);
        x += MARK + space::XS;
    }
    let text = one_line(ui, line, sans(size::SMALL), tint, right - x);
    ui.painter().galley(pos2(x, at.y), text, tint);
}

/// What lies under a row: the one picked, the one under the pointer, the one with the keyboard.
fn ground(ui: &Ui, row: Rect, response: &Response, picked: bool) {
    if picked {
        picked_row(ui, row);
    } else if response.hovered() {
        ui.painter().rect_filled(row, 0.0, ink(ui).hover);
    }
    if response.has_focus() {
        let line = Stroke::new(1.5, ink(ui).accent);
        ui.painter().rect_stroke(row, 0.0, line, StrokeKind::Inside);
    }
    paint_row_rule(ui, row);
}

/// Works that follow one another in the queue, of the same building in the same state.
pub struct QueueRow<'a> {
    /// Its place among the public works.
    pub place: &'a str,
    pub name: &'a str,
    pub detail: &'a str,
    /// When the last of them is ready.
    pub end: &'a str,
    pub open: bool,
    /// It can be dragged to another place.
    pub grip: bool,
}

/// A row of the queue as drawn.
pub struct QueueShown {
    pub row: Response,
    /// The grip, where the row has one.
    pub grip: Option<Response>,
}

/// Width of the grip and of the place.
const GRIP: f32 = 20.0;
const PLACE: f32 = 32.0;

impl QueueRow<'_> {
    pub const HEIGHT: f32 = 44.0;

    pub fn show(self, ui: &mut Ui, tip: &str) -> QueueShown {
        let size_of = vec2(ui.available_width(), Self::HEIGHT);
        let (rect, row) = ui.allocate_exact_size(size_of, Sense::click());
        let handle = Rect::from_min_size(rect.min, vec2(GRIP, rect.height()));
        let grip = self.grip.then(|| {
            let id = row.id.with("grip");
            ui.interact(handle, id, Sense::drag())
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text(crate::tooltip_text(tip))
        });
        if !ui.is_rect_visible(rect) {
            return QueueShown { row, grip };
        }
        let words = format!(
            "{}, {}, {}, {}",
            self.place, self.name, self.detail, self.end
        );
        row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.open, &words));
        ground(ui, rect, &row, self.open);
        let inks = ink(ui);
        if self.grip {
            for (i, j) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2)] {
                let off = vec2(i as f32 * 5.0 - 2.5, j as f32 * 5.0 - 5.0);
                ui.painter()
                    .circle_filled(handle.center() + off, 1.2, inks.text_muted);
            }
        }
        let top = rect.top() + 5.0;
        let left = rect.left() + GRIP;
        let font = figure(ui, sans_semibold(size::SMALL));
        let place = one_line(ui, self.place, font, inks.text, PLACE);
        let x = left + (PLACE - space::XS - place.size().x).max(0.0) / 2.0;
        ui.painter().galley(pos2(x, top), place, inks.text);
        let right = rect.right() - space::MD;
        let end = one_line(ui, self.end, sans(size::SMALL), inks.text, 110.0);
        let limit = right - end.size().x;
        ui.painter().galley(pos2(limit, top), end, inks.text);
        let left = left + PLACE;
        let font = sans_semibold(size::BODY);
        let name = one_line(ui, self.name, font, inks.text, limit - left - space::SM);
        ui.painter().galley(pos2(left, top), name, inks.text);
        under(ui, pos2(left, top + 18.0), right, self.detail, false);
        QueueShown {
            row: row.on_hover_cursor(egui::CursorIcon::PointingHand),
            grip,
        }
    }
}

/// Where the row being dragged will land.
pub fn landing(ui: &Ui, x: Rangef, y: f32) {
    let tint = ink(ui).accent;
    ui.painter().hline(x, y, Stroke::new(3.0, tint));
    ui.painter().circle_filled(pos2(x.min + 3.0, y), 5.0, tint);
}

/// A line of [`table`].
pub struct TableRow<'a> {
    pub name: &'a str,
    /// Each figure, and whether it is a shortage.
    pub cells: [(&'a str, bool); 3],
}

/// A name and three figures: today, with the queue, with the order.
pub fn table(ui: &mut Ui, heads: [&str; 4], rows: &[TableRow<'_>]) {
    const ROW: f32 = 20.0;
    let width = ui.available_width();
    let col = (width * 0.22).clamp(56.0, 120.0);
    let first = width - col * 3.0;
    let line = |ui: &mut Ui, name: &str, cells: [(&str, bool); 3], head: bool| {
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
        let words = cells.iter().fold(name.to_owned(), |w, c| w + ", " + c.0);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        let inks = ink(ui);
        let quiet = if head { inks.text_muted } else { inks.text };
        let put = |text: &str, font, tint, x: f32, w: f32, end: bool| {
            let g = one_line(ui, text, font, tint, w);
            let x = if end { x + w - g.size().x } else { x };
            let at = pos2(x, rect.center().y - g.size().y / 2.0);
            ui.painter().galley(at, g, tint);
        };
        let small = sans(size::SMALL);
        put(
            name,
            small.clone(),
            quiet,
            rect.left(),
            first - space::SM,
            false,
        );
        for (i, (text, short)) in cells.into_iter().enumerate() {
            let tint = if short { inks.danger } else { quiet };
            let font = if head {
                small.clone()
            } else {
                figure(ui, sans_semibold(size::SMALL))
            };
            let x = rect.left() + first + col * i as f32;
            put(text, font, tint, x + space::XS, col - space::XS, true);
        }
        paint_row_rule(ui, rect);
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let [name, a, b, c] = heads;
        line(ui, name, [(a, false), (b, false), (c, false)], true);
        for r in rows {
            line(ui, r.name, r.cells, false);
        }
    });
}

/// A colour of the map in the legend; `hatched` as on the map.
pub fn sample(ui: &Ui, rect: Rect, [r, g, b]: crate::palette::Rgb, hatched: bool) {
    let fill = Color32::from_rgb(r, g, b);
    if hatched {
        crate::dossier::hatched_bar(ui, rect, fill);
    } else {
        ui.painter().rect_filled(rect, radius::XS, fill);
    }
    let edge = Stroke::new(1.0, ink(ui).border_strong);
    ui.painter()
        .rect_stroke(rect, radius::XS, edge, StrokeKind::Inside);
}

/// The words of an empty field, in the ink of what is not written yet.
pub fn field_hint(ui: &Ui, field: Rect, words: &str) {
    let tint = ink(ui).text_muted;
    let g = one_line(ui, words, sans(size::BODY), tint, field.width());
    let at = pos2(field.left(), field.center().y - g.size().y / 2.0);
    ui.painter().galley(at, g, tint);
}
