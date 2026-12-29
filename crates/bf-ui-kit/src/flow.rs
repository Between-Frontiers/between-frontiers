//! [`Flow`]: what came in and went out, period by period, as bars above and below zero. The last
//! period is at the right; the ones there is no record of leave their place empty at the left.

use egui::{Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::components::tooltip_text;
use crate::surface::{ink, sized};
use crate::theme::sans;
use crate::tokens::{size, space};

/// Gap between two bars.
const GAP: f32 = 1.0;
/// Length of a dot of a forecast's outline, and of the gap after it.
const DOT: f32 = 2.0;

/// Paints `values`, oldest first, in `slots` places over `rect`. The height goes from the least to
/// the greatest value, zero always inside. The side of the line says the sign, the colour repeats
/// it. The last `ahead` are a forecast: only their dotted outline.
pub fn paint_flow(ui: &Ui, rect: Rect, values: &[f64], ahead: usize, slots: usize) {
    let shown = &values[values.len().saturating_sub(slots)..];
    let zero = zero_y(rect, shown);
    let y = |v: f64| rect.bottom() - rect.height() * share_of(shown, v);
    let step = rect.width() / slots.max(1) as f32;
    let first = slots - shown.len();
    let i = ink(ui);
    let p = ui.painter();
    for (k, v) in shown.iter().enumerate() {
        let left = rect.left() + step * (first + k) as f32;
        let (color, from, to) = if *v > 0.0 {
            (i.positive, y(*v).min(zero - 1.0), zero)
        } else if *v < 0.0 {
            (i.danger, zero, y(*v).max(zero + 1.0))
        } else {
            continue;
        };
        let bar = Rect::from_min_max(pos2(left, from), pos2(left + (step - GAP).max(1.0), to));
        if k + ahead < shown.len() {
            p.rect_filled(bar, 0.0, color);
        } else {
            let edge = bar.shrink(0.5);
            let corners = [
                edge.left_bottom(),
                edge.left_top(),
                edge.right_top(),
                edge.right_bottom(),
            ];
            p.extend(Shape::dashed_line(
                &corners,
                Stroke::new(1.0, color),
                DOT,
                DOT,
            ));
        }
    }
    p.hline(rect.x_range(), zero, Stroke::new(1.0, i.text));
}

/// The least and the greatest of the scale: zero is always one of its values.
fn scale(values: &[f64]) -> (f64, f64) {
    let lo = values.iter().copied().fold(0.0, f64::min);
    let hi = values.iter().copied().fold(0.0, f64::max);
    (lo, hi)
}

/// Where a value falls between the least and the greatest, 0–1; the middle when all are zero.
fn share_of(values: &[f64], v: f64) -> f32 {
    let (lo, hi) = scale(values);
    if hi > lo {
        ((v - lo) / (hi - lo)) as f32
    } else {
        0.5
    }
}

fn zero_y(rect: Rect, values: &[f64]) -> f32 {
    // A line of its own inside the plot, where every bar is on one side.
    (rect.bottom() - rect.height() * share_of(values, 0.0)).clamp(rect.top(), rect.bottom())
}

/// The bars with what stands at their two ends written under them, and each one's text under the
/// pointer.
#[must_use]
pub struct Flow<'a> {
    pub values: &'a [f64],
    /// How many of the last ones are a forecast ([`paint_flow`]).
    pub ahead: usize,
    /// Each value written, with its date; empty where nothing is pointed at (a tooltip).
    pub texts: &'a [String],
    pub slots: usize,
    pub height: f32,
    /// Under the left end and under the right one.
    pub ends: [&'a str; 2],
    /// What a screen reader says of the chart.
    pub name: &'a str,
}

impl Flow<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        let font = sans(sized(ui, size::CAPTION));
        let muted = ink(ui).text_muted;
        let [left, right] = self.ends.map(|t| {
            ui.painter()
                .layout_no_wrap(t.to_owned(), font.clone(), muted)
        });
        let under = left.size().y.max(right.size().y);
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), self.height + space::XXS + under),
            Sense::hover(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Image, true, self.name.to_owned())
        });
        let plot = Rect::from_min_size(rect.min, vec2(rect.width(), self.height));
        let slot = |x: f32| ((x - plot.left()) / plot.width() * self.slots as f32) as usize;
        let shown = self.values.len().min(self.slots);
        let (empty, skipped) = (self.slots - shown, self.values.len() - shown);
        let pointed = response
            .hover_pos()
            .filter(|at| plot.contains(*at))
            .and_then(|at| slot(at.x).min(self.slots - 1).checked_sub(empty));
        if let Some(k) = pointed {
            let step = plot.width() / self.slots as f32;
            let at = plot.left() + step * (empty + k) as f32;
            let band = Rect::from_min_size(pos2(at, plot.top()), vec2(step, plot.height()));
            ui.painter().rect_filled(band, 0.0, ink(ui).hover);
        }
        paint_flow(ui, plot, self.values, self.ahead, self.slots);
        let y = plot.bottom() + space::XXS;
        let end = rect.right() - right.size().x;
        // The left end goes where the two would run into each other.
        if left.size().x + space::SM < rect.width() - right.size().x {
            ui.painter().galley(pos2(rect.left(), y), left, muted);
        }
        ui.painter().galley(pos2(end, y), right, muted);
        match pointed.and_then(|k| self.texts.get(skipped + k)) {
            Some(text) => response.on_hover_text_at_pointer(tooltip_text(text)),
            None => response,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_is_always_on_the_scale() {
        assert_eq!(scale(&[3.0, 5.0]), (0.0, 5.0));
        assert_eq!(scale(&[-3.0, -5.0]), (-5.0, 0.0));
        assert_eq!(scale(&[-3.0, 5.0]), (-3.0, 5.0));
        assert_eq!(share_of(&[3.0, 5.0], 0.0), 0.0);
        assert_eq!(share_of(&[-3.0, -5.0], 0.0), 1.0);
        assert_eq!(share_of(&[0.0, 0.0], 0.0), 0.5);
        assert_eq!(share_of(&[], 0.0), 0.5);
    }
}
