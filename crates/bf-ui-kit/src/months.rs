//! [`Months`], a figure month by month against the same months of the year before: for what happens
//! inside the two years [`crate::Trend`] asks for.

use egui::{Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::components::tooltip_text;
use crate::figures::head_text;
use crate::surface::ink;
use crate::tokens::{radius, space};

const PLOT_H: f32 = 84.0;
const INNER: f32 = 6.0;

/// The line of a figure over the months, from the ones compared a year before, shaded at its start,
/// to the last ones, shaded at its end.
#[must_use]
pub struct Months<'a> {
    /// The change from the mean of the first `part` months, a fraction, the oldest first.
    pub points: &'a [f64],
    /// Each point with its month, written, for the pointer.
    pub texts: &'a [String],
    /// How many months at each end are compared.
    pub part: usize,
    /// The first and the last month, under the chart.
    pub ends: [&'a str; 2],
    /// A level that counts, dashed, and its name on the scale.
    pub limit: (f64, &'a str),
    /// The name of no change on the scale.
    pub zero: &'a str,
    /// A point something happened after, and what.
    pub mark: Option<(usize, &'a str)>,
}

impl Months<'_> {
    /// Nothing with less than the months compared at both ends.
    pub fn show(self, ui: &mut Ui) {
        if self.part == 0 || self.points.len() < 2 * self.part {
            return;
        }
        let i = ink(ui);
        let values = || self.points.iter().copied().chain([0.0, self.limit.0]);
        let lo = values().fold(f64::INFINITY, f64::min);
        let hi = values().fold(f64::NEG_INFINITY, f64::max);
        let span = (hi - lo).max(1e-9);
        let row = head_text(ui, "A").size().y + space::XXS;
        let above = if self.mark.is_some() { row } else { 0.0 };
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), above + PLOT_H + row),
            Sense::hover(),
        );
        let names = [(0.0, self.zero), self.limit].map(|(v, t)| (v, head_text(ui, t)));
        let scale = names.iter().map(|n| n.1.size().x).fold(0.0, f32::max) + space::XS;
        let plot = Rect::from_min_max(rect.min + vec2(scale, above), rect.max - vec2(0.0, row));
        let p = ui.painter();
        p.rect_filled(plot, radius::SM, i.sunken);
        let inner = plot.shrink(INNER);
        let last = self.points.len() - 1;
        let step = inner.width() / last as f32;
        let x = |k: f32| inner.left() + step * k;
        let y = |v: f64| inner.bottom() - inner.height() * ((v - lo) / span) as f32;
        // The months compared.
        let wide = (self.part - 1) as f32;
        for from in [0.0, last as f32 - wide] {
            let band = Rect::from_x_y_ranges(x(from) - 4.0..=x(from + wide) + 4.0, plot.y_range());
            p.rect_filled(band, 0.0, i.accent_soft);
        }
        let [zero, limit] = names;
        p.hline(plot.x_range(), y(0.0), Stroke::new(1.0, i.border_strong));
        let ends = [
            pos2(plot.left(), y(limit.0)),
            pos2(plot.right(), y(limit.0)),
        ];
        let dashes = Stroke::new(1.2, i.danger);
        p.extend(egui::Shape::dashed_line(&ends, dashes, 5.0, 3.0));
        let put = |v: f64, g: std::sync::Arc<egui::Galley>| {
            let corner = pos2(
                plot.left() - space::XS - g.size().x,
                y(v) - g.size().y / 2.0,
            );
            p.galley(corner, g, i.text_muted);
        };
        // Too close to write both, the level that counts stays.
        if (y(zero.0) - y(limit.0)).abs() >= limit.1.size().y {
            put(zero.0, zero.1);
        }
        put(limit.0, limit.1);
        let shown: Vec<Pos2> = (self.points.iter().enumerate())
            .map(|(k, v)| pos2(x(k as f32), y(*v)))
            .collect();
        if let Some((k, text)) = self.mark.filter(|m| m.0 <= last) {
            // Between the month it was read from and the next one.
            let at = (x(k as f32) + step / 2.0).min(plot.right());
            p.vline(at, plot.y_range(), Stroke::new(1.5, i.text));
            let g = head_text(ui, text);
            let left = (at - g.size().x / 2.0).clamp(plot.left(), plot.right() - g.size().x);
            p.galley(pos2(left, rect.top()), g, i.text_muted);
        }
        let end = shown[last];
        p.add(egui::Shape::line(shown.clone(), Stroke::new(1.8, i.accent)));
        p.circle_filled(end, 2.5, i.accent);
        for (k, text) in self.ends.into_iter().enumerate() {
            let g = head_text(ui, text);
            let left = [plot.left(), plot.right() - g.size().x][k];
            p.galley(pos2(left, plot.bottom() + space::XXS), g, i.text_muted);
        }
        let Some(at) = response.hover_pos().filter(|at| plot.contains(*at)) else {
            return;
        };
        let k = (((at.x - inner.left()) / step).round().max(0.0) as usize).min(last);
        p.circle_filled(shown[k], 4.0, i.accent);
        if let Some(text) = self.texts.get(k) {
            response.on_hover_text_at_pointer(tooltip_text(text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, written};

    fn chart(ui: &mut Ui, points: &[f64]) {
        Months {
            points,
            texts: &[],
            part: 3,
            ends: ["mar. 1925", "mai. 1926"],
            limit: (-0.05, "−5 %"),
            zero: "igual",
            mark: Some((points.len().saturating_sub(4), "abertura")),
        }
        .show(ui);
    }

    #[test]
    fn it_says_its_ends_the_limit_and_the_mark() {
        let falls: Vec<f64> = (0..15).map(|k| -0.01 * f64::from(k)).collect();
        for width in [260.0, 420.0, 900.0] {
            let (area, texts, _) = drawn(&context(), width, |ui| chart(ui, &falls));
            assert!(area.width() <= width + 0.5, "{width}: {area:?}");
            for text in ["mar. 1925", "mai. 1926", "−5 %", "igual", "abertura"] {
                assert_eq!(written(&texts, text), 1, "{text} in {width}");
            }
        }
    }

    #[test]
    fn it_waits_for_the_months_of_both_ends() {
        let (_, texts, _) = drawn(&context(), 420.0, |ui| chart(ui, &[0.0; 5]));
        assert!(texts.is_empty());
    }
}
