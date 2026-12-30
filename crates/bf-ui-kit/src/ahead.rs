//! What a choice comes to ([`table`]): a line for each thing it moves, in three columns of two
//! rows each: what it is and how much of it the choice takes, how it stands today and then, and
//! what it costs. A line with parts opens on them; the parts stand in under it.

use egui::{Align, Color32, Galley, Response, Sense, Shape, Stroke, Ui, pos2, vec2};
use std::sync::Arc;

use crate::theme::{sans, sans_semibold};
use crate::tokens::{size, space};
use crate::{band, ink, paint_row_rule};

/// The columns' shares of the width.
const SHARES: [f32; 3] = [0.32, 0.36, 0.32];
/// Over and under the words of a line.
const PAD: f32 = 4.0;
/// Room of the arrow of a line that opens.
const ARROW: f32 = 14.0;

/// A column of a line: the words, and under them their detail; empty takes no room.
#[derive(Clone, Default)]
pub struct Words {
    pub text: String,
    pub under: String,
    /// It goes wrong here.
    pub alarm: bool,
}

impl Words {
    pub fn new(text: String, under: String) -> Self {
        Self {
            text,
            under,
            alarm: false,
        }
    }

    pub fn alarm(mut self, alarm: bool) -> Self {
        self.alarm = alarm;
        self
    }
}

#[derive(Clone, Default)]
pub struct Line {
    pub cells: [Words; 3],
    /// It opens on its parts: whether they show.
    pub open: Option<bool>,
    /// A part of the line above.
    pub part: bool,
}

/// The lines under their heads, the last column to the right. Each line's response, clickable
/// where the line opens.
pub fn table(ui: &mut Ui, heads: [&str; 3], lines: &[Line]) -> Vec<Response> {
    let width = ui.available_width();
    let inks = ink(ui);
    let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
    let cols = SHARES.map(|s| s * width);
    let lefts = [0.0, cols[0], cols[0] + cols[1]];
    let write = |ui: &Ui, text: &str, strong: bool, tint: Color32, room: f32, end: bool| {
        let font = match strong {
            true => sans_semibold(size::SMALL),
            false => sans(size::SMALL),
        };
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, tint, room.max(1.0));
        job.halign = if end { Align::RIGHT } else { Align::LEFT };
        ui.painter().layout_job(job)
    };
    let put = |ui: &Ui, g: &Arc<Galley>, left: f32, right: f32, y: f32, end: bool| {
        let x = if end { right - g.rect.right() } else { left };
        ui.painter().galley(pos2(x, y), Arc::clone(g), inks.text);
    };
    let heads: Vec<Arc<Galley>> = (heads.iter().enumerate())
        .map(|(c, h)| {
            let room = cols[c] - space::SM;
            write(ui, h, false, inks.text_muted, room, c == 2)
        })
        .collect();
    let tall = heads.iter().fold(0.0f32, |t, g| t.max(g.size().y));
    let (rect, _) = ui.allocate_exact_size(vec2(width, tall + 2.0 * PAD), Sense::hover());
    for (c, g) in heads.iter().enumerate() {
        let left = rect.left() + lefts[c];
        put(ui, g, left, left + cols[c], rect.top() + PAD, c == 2);
    }
    paint_row_rule(ui, rect);
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        let inset = if l.part { space::LG } else { 0.0 };
        let arrow = if l.open.is_some() { ARROW } else { 0.0 };
        let cells: Vec<Vec<Arc<Galley>>> = (l.cells.iter().enumerate())
            .map(|(c, w)| {
                let before = if c == 0 { inset + arrow } else { 0.0 };
                let room = cols[c] - space::SM - before;
                let tint = if w.alarm { inks.danger } else { inks.text };
                [(&w.text, true, tint), (&w.under, false, inks.text_muted)]
                    .iter()
                    .filter(|(text, ..)| !text.is_empty())
                    .map(|(text, strong, tint)| write(ui, text, *strong, *tint, room, c == 2))
                    .collect()
            })
            .collect();
        let high = |of: &Vec<Arc<Galley>>| of.iter().map(|g| g.size().y).sum::<f32>();
        let tall = cells.iter().map(high).fold(0.0f32, f32::max) + 2.0 * PAD;
        let sense = match l.open {
            Some(_) => Sense::click(),
            None => Sense::hover(),
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, tall), sense);
        let words: Vec<&str> = (l.cells.iter())
            .flat_map(|w| [w.text.as_str(), w.under.as_str()])
            .filter(|t| !t.is_empty())
            .collect();
        let words = words.join(", ");
        response.widget_info(|| {
            let role = match l.open {
                Some(_) => egui::Role::Button,
                None => egui::Role::Label,
            };
            egui::WidgetInfo::labeled(role, true, &words)
        });
        if l.part || response.hovered() && l.open.is_some() || response.has_focus() {
            band(ui, rect);
        }
        if let Some(open) = l.open {
            arrow_at(ui, pos2(rect.left() + 5.0, rect.top() + PAD + 8.0), open);
        }
        for (c, of) in cells.iter().enumerate() {
            let before = if c == 0 { inset + arrow } else { 0.0 };
            let left = rect.left() + lefts[c];
            let mut y = rect.center().y - high(of) / 2.0;
            for g in of {
                put(ui, g, left + before, left + cols[c], y, c == 2);
                y += g.size().y;
            }
        }
        paint_row_rule(ui, rect);
        out.push(match l.open {
            Some(_) => response.on_hover_cursor(egui::CursorIcon::PointingHand),
            None => response,
        });
    }
    ui.spacing_mut().item_spacing.y = gap;
    out
}

fn arrow_at(ui: &Ui, c: egui::Pos2, open: bool) {
    let tip = if open {
        [(-4.0, -2.0), (4.0, -2.0), (0.0, 3.0)]
    } else {
        [(-2.0, -4.0), (3.0, 0.0), (-2.0, 4.0)]
    };
    ui.painter().add(Shape::convex_polygon(
        tip.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
        ink(ui).accent,
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, written};

    /// Words that do not fit go on under themselves: nothing is cut or leaves the table.
    #[test]
    fn a_narrow_table_wraps_and_cuts_nothing() {
        let ctx = context();
        for width in [380.0, 760.0, 1100.0] {
            let (area, texts, shapes) = drawn(&ctx, width, |ui| {
                let line = |part, open| Line {
                    cells: [
                        Words::new("Eletricidade".into(), "Usa a mais ≈ 1,77 mi por ano".into()),
                        Words::new("Falta em ≈ 14 de 21 estados".into(), "Pior: Bahia".into())
                            .alarm(true),
                        Words::new("sobe muito".into(), "102 % → ≈ 187 %".into()),
                    ],
                    open,
                    part,
                };
                table(
                    ui,
                    ["Bem", "Falta ou sobra", "Preço"],
                    &[line(false, Some(true)), line(true, None)],
                );
            });
            assert!(area.width() <= width + 0.5, "{width}: {area:?}");
            assert_eq!(written(&texts, "Eletricidade"), 2, "{width}: {texts:?}");
            let cut = shapes
                .iter()
                .any(|c| matches!(&c.shape, Shape::Text(t) if t.galley.elided));
            assert!(!cut, "{width}: a text is cut");
        }
    }
}
