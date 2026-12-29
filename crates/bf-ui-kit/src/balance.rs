//! What there is of something against what is asked for: the bar ([`paint_balance`]), its key
//! ([`balance_key`]) and the table of many of them ([`Columns`]). The amounts are the caller's, in one
//! unit; each bar is drawn to its own whole, so that a small one reads as well as a large one.

use egui::{Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::components::tooltip_text;
use crate::dossier::{hatched_bar, pale_bar};
use crate::figures::{NONE, line};
use crate::icons::{Icon, paint_icon};
use crate::surface::{Ink, figure, ink, row_height, sized};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{radius, size, space};

const ROW_H: f32 = 26.0;
const BAR_H: f32 = 12.0;
const HEAD_H: f32 = 24.0;

/// The parts of a [`paint_balance`]. The first three make up what is asked for; the last two are
/// over it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Balance {
    /// Made here and used here.
    pub home: f64,
    pub imported: f64,
    pub missing: f64,
    /// Made and not sold.
    pub unsold: f64,
    pub exported: f64,
}

impl Balance {
    fn parts(&self) -> [f64; 5] {
        [
            self.home,
            self.imported,
            self.missing,
            self.unsold,
            self.exported,
        ]
        .map(|x| x.max(0.0))
    }

    pub fn asked(&self) -> f64 {
        self.parts()[..3].iter().sum()
    }
}

/// How something stands: a mark of its own besides the colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Standing {
    Short,
    Abroad,
    Plenty,
    #[default]
    Even,
}

fn paint_part(ui: &Ui, part: usize, rect: Rect) {
    let i = ink(ui);
    match part {
        0 => {
            ui.painter().rect_filled(rect, 0.0, i.accent);
        }
        1 => hatched_bar(ui, rect, i.accent),
        // Not there: an empty place with a red edge.
        2 => {
            let stroke = Stroke::new(1.5, i.danger);
            ui.painter()
                .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
        }
        3 => hatched_bar(ui, rect, i.text_muted),
        _ => pale_bar(ui, rect, i.accent),
    }
}

/// Paints `b` over the whole of `rect`: made here, imported, missing, then the mark of what is asked
/// for, and past it what is unsold and what went abroad.
pub fn paint_balance(ui: &Ui, rect: Rect, b: &Balance) {
    let whole: f64 = b.parts().iter().sum();
    let line = Stroke::new(1.0, ink(ui).border);
    ui.painter()
        .hline(rect.x_range(), rect.bottom() + 1.5, line);
    if whole <= 0.0 {
        return;
    }
    let x = |v: f64| rect.left() + rect.width() * (v / whole) as f32;
    let mut from = 0.0;
    for (k, v) in b.parts().into_iter().enumerate() {
        let part = Rect::from_x_y_ranges(x(from)..=x(from + v), rect.y_range());
        from += v;
        if part.width() >= 0.5 {
            paint_part(ui, k, part);
        }
    }
    let mark = Stroke::new(2.0, ink(ui).text);
    let at = x(b.asked()).clamp(rect.left() + 1.0, rect.right() - 1.0);
    ui.painter()
        .vline(at, (rect.top() - 3.0)..=(rect.bottom() + 3.0), mark);
}

/// The key of the bar: the words of its five parts and of the mark, in a row that wraps.
pub fn balance_key(ui: &mut Ui, words: [&str; 6]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::MD;
        for (k, word) in words.into_iter().enumerate() {
            let i = ink(ui);
            let font = sans(sized(ui, size::CAPTION));
            let g = (ui.painter()).layout_no_wrap(word.to_owned(), font, i.text_muted);
            let swatch = if k == 5 { 4.0 } else { 16.0 };
            let size = vec2(swatch + space::XS + g.size().x, g.size().y.max(BAR_H));
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            let left = pos2(rect.left(), rect.center().y - BAR_H / 2.0);
            let sample = Rect::from_min_size(left, vec2(swatch, BAR_H));
            if k == 5 {
                let mark = Stroke::new(2.0, i.text);
                ui.painter()
                    .vline(sample.center().x, sample.y_range(), mark);
            } else {
                paint_part(ui, k, sample);
            }
            let at = pos2(
                sample.right() + space::XS,
                rect.center().y - g.size().y / 2.0,
            );
            ui.painter().galley(at, g, i.text_muted);
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, word));
        }
    });
}

/// A row of the table.
#[derive(Clone, Copy, Debug, Default)]
pub struct BalanceRow<'a> {
    pub name: &'a str,
    pub standing: Standing,
    pub word: &'a str,
    pub bar: Balance,
    pub price: &'a str,
    /// The price is high (`true`) or low.
    pub high: Option<bool>,
    /// It rises (`true`) or falls.
    pub rises: Option<bool>,
    pub why: &'a str,
    pub last: &'a str,
    pub open: bool,
    pub tip: &'a str,
}

/// The columns of the table over one width: name, standing, bar, price, reason and, where there is
/// one, a last number.
#[derive(Clone, Copy, Debug)]
pub struct Columns {
    width: f32,
    /// Left edge of each column and of the end.
    edges: [f32; 7],
}

const SHARES: [f32; 5] = [0.19, 0.21, 0.22, 0.10, 0.28];
const LAST_W: f32 = 84.0;

impl Columns {
    pub fn new(width: f32, last: bool) -> Self {
        let room = width - if last { LAST_W } else { 0.0 };
        let mut edges = [0.0; 7];
        for k in 0..5 {
            edges[k + 1] = edges[k] + room * SHARES[k];
        }
        edges[6] = width;
        Self { width, edges }
    }

    fn cell(&self, row: Rect, k: usize) -> Rect {
        let x = |e: usize| row.left() + self.edges[e];
        Rect::from_x_y_ranges(x(k)..=(x(k + 1) - space::MD).max(x(k)), row.y_range())
    }

    fn right(k: usize) -> bool {
        k == 3 || k == 5
    }

    /// The names of the columns, each a way to sort (an empty name: none). `sorted`: the one in
    /// force, and whether the smallest comes first. Gives a response per column.
    pub fn heads(
        &self,
        ui: &mut Ui,
        names: [&str; 6],
        sorted: (usize, bool),
        sorts: [bool; 6],
    ) -> [Option<Response>; 6] {
        let h = row_height(ui, HEAD_H);
        let (row, _) = ui.allocate_exact_size(vec2(self.width, h), Sense::hover());
        let i = ink(ui);
        std::array::from_fn(|k| {
            if names[k].is_empty() {
                return None;
            }
            let cell = self.cell(row, k);
            let id = ui.scope_id().with(("balance-head", k));
            let sense = if sorts[k] {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(cell, id, sense);
            let on = sorted.0 == k;
            let text = match (on, sorted.1) {
                (true, true) => format!("{} ↑", names[k]),
                (true, false) => format!("{} ↓", names[k]),
                _ => names[k].to_owned(),
            };
            let lit = sorts[k] && (on || response.hovered() || response.has_focus());
            let color = if lit { i.accent } else { i.text_muted };
            let font = sans_semibold(sized(ui, size::CAPTION));
            let g = line(ui, &text, font, color, cell.width());
            let x = if Self::right(k) {
                cell.right() - g.size().x
            } else {
                cell.left()
            };
            let at = pos2(x, row.bottom() - g.size().y - space::XXS);
            let cut = g.elided;
            ui.painter().galley(at, g, color);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::ColumnHeader, true, names[k])
            });
            Some(if cut {
                response.on_hover_text(tooltip_text(names[k]))
            } else {
                response
            })
        })
    }

    /// One row, pressed to open it.
    pub fn row(&self, ui: &mut Ui, r: &BalanceRow<'_>) -> Response {
        let h = row_height(ui, ROW_H);
        let (row, response) = ui.allocate_exact_size(vec2(self.width, h), Sense::click());
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(egui::Role::Button, true, r.name);
            info.current_text_value = Some([r.word, r.why].join(". "));
            info
        });
        if ui.is_rect_visible(row) {
            self.paint(ui, row, r, response.hovered() || response.has_focus());
        }
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.tip.is_empty() {
            response
        } else {
            response.on_hover_text(tooltip_text(r.tip))
        }
    }

    fn paint(&self, ui: &Ui, row: Rect, r: &BalanceRow<'_>, lit: bool) {
        let i = ink(ui);
        if r.open || lit {
            let fill = if r.open { i.accent_soft } else { i.hover };
            ui.painter().rect_filled(row, radius::ROW, fill);
        }
        let small = sized(ui, size::SMALL);
        let mark = small + space::XS;
        let color = tone(&i, r.standing);
        let cell = self.cell(row, 1);
        let at = Rect::from_center_size(
            pos2(cell.left() + small / 2.0, row.center().y),
            vec2(small, small),
        );
        paint_standing(ui, r.standing, at);
        let bar = self.cell(row, 2);
        let bar = Rect::from_center_size(bar.center(), vec2(bar.width(), BAR_H));
        paint_balance(ui, bar, &r.bar);

        let price = match r.high {
            Some(true) => i.danger,
            Some(false) => i.positive,
            None => i.text,
        };
        // The arrow has its room in every row, so that the numbers end in one line.
        let arrow = 8.0 + space::XS;
        let texts = [
            (0, r.name, sans_medium(small), i.text, 0.0, 0.0),
            (1, r.word, sans_medium(small), color, mark, 0.0),
            (3, r.price, figure(ui, sans(small)), price, 0.0, arrow),
            (4, r.why, sans(small), i.text, 0.0, 0.0),
            (5, r.last, figure(ui, sans(small)), i.text, 0.0, 0.0),
        ];
        for (k, text, font, color, before, after) in texts {
            let cell = self.cell(row, k);
            if cell.width() <= before + after {
                continue;
            }
            let g = line(ui, text, font, color, cell.width() - before - after);
            let x = if Self::right(k) {
                cell.right() - after - g.size().x
            } else {
                cell.left() + before
            };
            let at = pos2(x, row.center().y - g.size().y / 2.0);
            ui.painter().galley(at, g, color);
        }
        if let Some(up) = r.rises {
            let c = pos2(self.cell(row, 3).right() - 4.0, row.center().y);
            let y = if up { -4.0 } else { 4.0 };
            let tip = [vec2(0.0, y), vec2(4.0, -y * 0.75), vec2(-4.0, -y * 0.75)];
            ui.painter().add(Shape::convex_polygon(
                tip.iter().map(|v| c + *v).collect(),
                price,
                Stroke::NONE,
            ));
        }
    }
}

fn tone(i: &Ink, s: Standing) -> egui::Color32 {
    match s {
        Standing::Short => i.danger,
        Standing::Abroad => i.accent,
        Standing::Plenty | Standing::Even => i.text,
    }
}

fn paint_standing(ui: &Ui, s: Standing, at: Rect) {
    let i = ink(ui);
    let color = tone(&i, s);
    match s {
        Standing::Short => paint_icon(ui, Icon::Alert, at, color),
        Standing::Abroad => paint_icon(ui, Icon::Ship, at, color),
        Standing::Even => paint_icon(ui, Icon::Check, at, color),
        // A pile.
        Standing::Plenty => {
            let step = at.height() / 3.0;
            for k in 0..3 {
                let top = at.top() + step * k as f32 + 1.0;
                let inset = (2 - k) as f32 * 1.5;
                let slab = Rect::from_x_y_ranges(
                    (at.left() + inset)..=(at.right() - inset),
                    top..=(top + step - 1.5),
                );
                ui.painter().rect_filled(slab, 0.0, color);
            }
        }
    }
}

/// What a missing number is written as.
pub const BLANK: &str = NONE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, sound, written};

    fn table(ui: &mut Ui) {
        let c = Columns::new(ui.available_width(), true);
        let _ = c.heads(
            ui,
            ["Bem", "Situação", "Balanço", "Preço", "Por quê", "Estoque"],
            (1, false),
            [true, true, true, true, false, true],
        );
        let bar = Balance {
            home: 60.0,
            imported: 20.0,
            missing: 20.0,
            ..Balance::default()
        };
        for (name, standing) in [
            ("Cimento", Standing::Short),
            ("Carvão", Standing::Abroad),
            ("Aço", Standing::Plenty),
            ("Açúcar", Standing::Even),
        ] {
            c.row(
                ui,
                &BalanceRow {
                    name,
                    standing,
                    word: "palavra",
                    bar,
                    price: "131 %",
                    high: Some(true),
                    rises: Some(true),
                    why: "Fábricas no limite",
                    last: BLANK,
                    ..BalanceRow::default()
                },
            );
        }
        balance_key(ui, ["a", "b", "c", "d", "e", "f"]);
    }

    #[test]
    fn the_table_keeps_inside_its_width() {
        sound("balance", table);
        for width in [690.0, 980.0] {
            let (area, texts, _) = drawn(&context(), width, table);
            assert!(area.width() <= width + 0.5, "{width}: {area:?}");
            assert_eq!(written(&texts, "131 %"), 4);
            let ends: Vec<f32> = (texts.iter())
                .filter(|t| t.0 == "131 %")
                .map(|t| t.1.right())
                .collect();
            assert!(
                ends.windows(2).all(|w| (w[0] - w[1]).abs() < 0.5),
                "{ends:?}"
            );
        }
    }

    #[test]
    fn what_is_asked_for_leaves_out_what_is_over_it() {
        let b = Balance {
            home: 70.0,
            imported: -1.0,
            missing: 5.0,
            unsold: 20.0,
            exported: 10.0,
        };
        assert_eq!(b.asked(), 75.0);
    }
}
