//! Choices side by side ([`sides`]): what each one is, in columns, over the same rows. The one in
//! force and the one picked stand out by more than their paper; what a choice breaks has the mark
//! beside its words. The heads are the caller's, usually a name and its [`option`]s.

use egui::{Color32, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::figures::told;
use crate::theme::{sans, sans_semibold};
use crate::tokens::{radius, size, space};
use crate::{Icon, ink, paint_icon};

/// Side of the mark of an alarm, and of the ring of an option.
const MARK: f32 = 14.0;
/// What the names of the rows take: a share of the width, between two bounds.
const NAMES: (f32, f32, f32) = (0.15, 96.0, 168.0);
/// Over and under the words of a row.
const PAD: f32 = 4.0;

/// How a column stands.
#[derive(Clone, Copy, Default)]
pub struct Side {
    /// The one in force.
    pub now: bool,
    pub picked: bool,
}

/// What a row says of one column.
#[derive(Clone, Default)]
pub struct SideCell {
    pub text: String,
    pub tip: String,
    /// It goes wrong here: the mark, and the ink of a loss.
    pub alarm: bool,
    pub strong: bool,
}

impl SideCell {
    pub fn new(text: String) -> Self {
        Self {
            text,
            ..Self::default()
        }
    }

    pub fn tip(mut self, tip: String) -> Self {
        self.tip = tip;
        self
    }

    pub fn alarm(mut self, alarm: bool) -> Self {
        self.alarm = alarm;
        self
    }

    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }
}

pub struct SideRow {
    pub name: String,
    pub tip: String,
    /// One for each column.
    pub cells: Vec<SideCell>,
}

/// Draws the columns: `head` draws the top of each, by its place, and under them the rows. Words
/// that pass the width of a column wrap; nothing is cut.
pub fn sides(
    ui: &mut Ui,
    columns: &[Side],
    mut head: impl FnMut(&mut Ui, usize),
    rows: &[SideRow],
) {
    let i = ink(ui);
    let full = ui.available_rect_before_wrap();
    let names = (full.width() * NAMES.0).clamp(NAMES.1, NAMES.2);
    let wide = (full.width() - names) / columns.len().max(1) as f32;
    let left = |k: usize| full.left() + names + wide * k as f32;
    let under: Vec<_> = (columns.iter())
        .map(|_| ui.painter().add(Shape::Noop))
        .collect();
    let mut y = full.top() + space::SM;
    let mut bottom = y;
    for k in 0..columns.len() {
        let room = Rect::from_min_max(
            pos2(left(k) + space::SM, y),
            pos2(left(k) + wide - space::SM, full.bottom().max(y + 1.0)),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(room).id_salt(("side", k)));
        head(&mut child, k);
        bottom = bottom.max(child.min_rect().bottom());
    }
    y = bottom + space::SM;
    let rule = Stroke::new(1.0, i.border);
    let font = sans(size::SMALL);
    for (r, row) in rows.iter().enumerate() {
        ui.painter().hline(full.x_range(), y, rule);
        let name = ui.painter().layout(
            row.name.clone(),
            sans_semibold(size::SMALL),
            i.text_muted,
            names - space::SM,
        );
        let mut high = name.size().y;
        let cells: Vec<_> = (row.cells.iter())
            .map(|c| {
                let tint = if c.alarm { i.danger } else { i.text };
                let mark = if c.alarm { MARK + space::XS } else { 0.0 };
                let font = if c.strong || c.alarm {
                    sans_semibold(size::SMALL)
                } else {
                    font.clone()
                };
                let room = wide - space::SM * 2.0 - mark;
                let words = ui.painter().layout(c.text.clone(), font, tint, room);
                high = high.max(words.size().y);
                (words, mark, tint)
            })
            .collect();
        let line = Rect::from_min_max(full.left_top(), full.right_top())
            .translate(vec2(0.0, y - full.top()))
            .with_max_y(y + high + PAD * 2.0);
        let at = |x: f32, h: f32| pos2(x, line.center().y - h / 2.0);
        let of_name = line.with_max_x(full.left() + names);
        let h = name.size().y;
        ui.painter().galley(at(full.left(), h), name, i.text_muted);
        let id = ui.scope_id().with(("sides", r));
        told(
            ui.interact(of_name, id, Sense::hover()),
            false,
            row.name.clone(),
            &row.tip,
        );
        for (k, ((words, mark, tint), c)) in cells.into_iter().zip(&row.cells).enumerate() {
            let x = left(k) + space::SM;
            if c.alarm {
                let of = Rect::from_min_size(at(x, MARK), vec2(MARK, MARK));
                paint_icon(ui, Icon::Alert, of, i.danger);
            }
            let h = words.size().y;
            ui.painter().galley(at(x + mark, h), words, tint);
            let cell = line.with_min_x(left(k)).with_max_x(left(k) + wide);
            told(
                ui.interact(cell, id.with(k), Sense::hover()),
                false,
                format!("{}: {}", row.name, c.text),
                &c.tip,
            );
        }
        y = line.bottom();
    }
    ui.painter().hline(full.x_range(), y, rule);
    for (k, (column, under)) in columns.iter().zip(under).enumerate() {
        let of = Rect::from_min_max(pos2(left(k), full.top()), pos2(left(k) + wide, y));
        let fill = if column.now {
            i.raised
        } else if column.picked {
            i.sunken
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().set(under, Shape::rect_filled(of, 0.0, fill));
        if k > 0 || !column.now {
            ui.painter().vline(of.left(), of.y_range(), rule);
        }
        if column.picked {
            let line = Stroke::new(2.0, i.text);
            ui.painter().rect_stroke(of, 0.0, line, StrokeKind::Inside);
        }
    }
    ui.allocate_rect(full.with_max_y(y), Sense::hover());
}

/// A choice to pick in the head of a column: its name and, under it, what comes of it. The ring is
/// filled once picked.
pub struct Pick<'a> {
    pub name: &'a str,
    pub line: &'a str,
    pub alarm: bool,
    pub on: bool,
    /// Why it cannot be picked; empty where it can.
    pub closed: &'a str,
}

impl Pick<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        let i = ink(ui);
        let open = self.closed.is_empty();
        let tint = match (open, self.on) {
            (false, _) => i.text_muted,
            (true, true) => i.on_accent,
            (true, false) => i.text,
        };
        let line = if open { self.line } else { self.closed };
        let inner = ui.available_width() - space::SM * 2.0 - MARK - space::SM;
        let name =
            (ui.painter()).layout(self.name.to_owned(), sans_semibold(size::BODY), tint, inner);
        let alarm = self.alarm && open;
        let mark = if alarm { MARK + space::XS } else { 0.0 };
        // On the dark of a picked one the red does not read: the mark is enough there.
        let quiet = match (alarm, self.on) {
            (true, false) => i.danger,
            _ => tint,
        };
        let words = (!line.is_empty()).then(|| {
            (ui.painter()).layout(line.to_owned(), sans(size::SMALL), quiet, inner - mark)
        });
        let high = name.size().y + words.as_ref().map_or(0.0, |w| w.size().y);
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), high + space::XS * 2.0),
            if open { Sense::click() } else { Sense::hover() },
        );
        response.widget_info(|| {
            let text = format!("{}, {line}", self.name);
            egui::WidgetInfo::selected(egui::Role::RadioButton, open, self.on, text)
        });
        let fill = match (open, self.on, response.hovered()) {
            (false, ..) => i.sunken,
            (true, true, _) => i.primary,
            (true, false, true) => i.hover,
            (true, false, false) => i.raised,
        };
        let edge = if response.has_focus() {
            Stroke::new(2.0, i.accent)
        } else {
            Stroke::new(1.0, i.border_strong)
        };
        ui.painter()
            .rect(rect, radius::SM, fill, edge, StrokeKind::Inside);
        let ring = Rect::from_center_size(
            pos2(
                rect.left() + space::SM + MARK / 2.0,
                rect.top() + space::XS + name.size().y / 2.0,
            ),
            vec2(MARK, MARK),
        );
        if self.on {
            paint_icon(ui, Icon::Check, ring, tint);
        } else {
            ui.painter()
                .circle_stroke(ring.center(), MARK / 2.0 - 1.0, Stroke::new(1.5, tint));
        }
        let x = ring.right() + space::SM;
        let top = rect.top() + space::XS;
        let next = top + name.size().y;
        ui.painter().galley(pos2(x, top), name, tint);
        if let Some(words) = words {
            if alarm {
                let of = Rect::from_min_size(pos2(x, next + 1.0), vec2(MARK, MARK));
                paint_icon(ui, Icon::Alert, of, quiet);
            }
            ui.painter().galley(pos2(x + mark, next), words, quiet);
        }
        if open {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}
