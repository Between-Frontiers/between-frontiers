//! [`Months`], a figure month by month against the same months of the year before: for what happens
//! inside the two years [`crate::Trend`] asks for.

use egui::{Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::components::tooltip_text;
use crate::figures::head_text;
use crate::surface::{ink, sized};
use crate::theme::{sans, sans_medium};
use crate::tokens::{radius, size, space};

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
    /// What the first `part` months and the last ones are, written over their shade.
    pub parts: [&'a str; 2],
    /// The mean of the last `part` months, written beside them.
    pub now: &'a str,
    /// The ends of the scale, always the same so that two charts compare; what passes them is cut.
    pub range: (f64, f64),
    /// The name of the lower end.
    pub floor: &'a str,
    /// The first and the last month, under the chart.
    pub ends: [&'a str; 2],
    /// The level the mean of the last months is read against, dashed over them alone, and its name,
    /// written beside them.
    pub limit: (f64, &'a str),
    /// The name of no change on the scale.
    pub zero: &'a str,
    /// A point something happened after, and what.
    pub mark: Option<(usize, &'a str)>,
    /// The point furthest past the scale and its number: the line is cut there.
    pub cut: Option<(usize, &'a str)>,
}

impl Months<'_> {
    /// Nothing with less than the months compared at both ends.
    pub fn show(self, ui: &mut Ui) {
        if self.part == 0 || self.points.len() < 2 * self.part {
            return;
        }
        let i = ink(ui);
        let (lo, hi) = self.range;
        let span = (hi - lo).max(1e-9);
        let row = head_text(ui, "A").size().y + space::XXS;
        let above = if self.mark.is_some() { row } else { 0.0 };
        let (rect, response) = ui.allocate_exact_size(
            vec2(ui.available_width(), above + PLOT_H + row),
            Sense::hover(),
        );
        let names = [(0.0, self.zero), (lo, self.floor)].map(|(v, t)| (v, head_text(ui, t)));
        let scale = names.iter().map(|n| n.1.size().x).fold(0.0, f32::max) + space::XS;
        let strong = sans_medium(sized(ui, size::SMALL));
        let now = (ui.painter()).layout_no_wrap(self.now.to_owned(), strong, i.text);
        let limit = (ui.painter()).layout_no_wrap(
            self.limit.1.to_owned(),
            sans(sized(ui, size::SMALL)),
            i.danger,
        );
        let beside = now.size().x.max(limit.size().x) + space::XS;
        let plot = Rect::from_min_max(rect.min + vec2(scale, above), rect.max - vec2(beside, row));
        let p = ui.painter();
        p.rect_filled(plot, radius::SM, i.sunken);
        let inner = plot.shrink(INNER);
        let last = self.points.len() - 1;
        let step = inner.width() / last as f32;
        let x = |k: f32| inner.left() + step * k;
        let y = |v: f64| inner.bottom() - inner.height() * ((v - lo) / span).clamp(0.0, 1.0) as f32;
        // The months compared.
        let wide = (self.part - 1) as f32;
        let band =
            |from: f32| Rect::from_x_y_ranges(x(from) - 4.0..=x(from + wide) + 4.0, plot.y_range());
        let bands = [band(0.0), band(last as f32 - wide)];
        let read = &self.points[self.points.len() - self.part..];
        let mean = y(read.iter().sum::<f64>() / self.part as f64);
        for (k, (band, text)) in bands.into_iter().zip(self.parts).enumerate() {
            p.rect_filled(band, 0.0, i.accent_soft);
            let g = head_text(ui, text);
            let left = (band.center().x - g.size().x / 2.0)
                .clamp(plot.left(), (plot.right() - g.size().x).max(plot.left()));
            // Away from the line: it starts at no change, near the top, and may end anywhere.
            let top = if k == 1 && mean > plot.center().y {
                plot.top()
            } else {
                plot.bottom() - g.size().y
            };
            p.galley(pos2(left, top), g, i.text_muted);
        }
        p.hline(plot.x_range(), y(0.0), Stroke::new(1.0, i.border_strong));
        let level = y(self.limit.0);
        let ends = [bands[1].left(), plot.right()].map(|x| pos2(x, level));
        let dashes = Stroke::new(1.2, i.danger);
        p.extend(egui::Shape::dashed_line(&ends, dashes, 5.0, 3.0));
        let put = |v: f64, g: std::sync::Arc<egui::Galley>| {
            let corner = pos2(
                plot.left() - space::XS - g.size().x,
                y(v) - g.size().y / 2.0,
            );
            p.galley(corner, g, i.text_muted);
        };
        for (v, name) in names {
            put(v, name);
        }
        // The mean and its limit, each beside its own line; the limit gives way.
        let (now_h, limit_h) = (now.size().y, limit.size().y);
        let mut at = (mean - now_h / 2.0).clamp(plot.top(), plot.bottom() - now_h);
        let mut by = level - limit_h / 2.0;
        if mean >= level {
            by = by.min(at - limit_h);
            // No room over the chart: both go down together.
            let over = (rect.top() - by).max(0.0);
            (by, at) = (by + over, at + over);
        } else {
            by = by.max(at + now_h);
        }
        let beside = plot.right() + space::XS;
        p.galley(pos2(beside, at), now, i.text);
        p.galley(pos2(beside, by), limit, i.danger);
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
        p.hline(
            bands[1].left()..=plot.right(),
            mean,
            Stroke::new(2.4, i.text),
        );
        if let Some((at, text)) = self.cut.and_then(|(k, t)| Some((*shown.get(k)?, t))) {
            let g = head_text(ui, text);
            let left = (at.x - g.size().x - space::XS).max(plot.left());
            let low = at.y > plot.center().y;
            let top = if low {
                plot.bottom() - g.size().y
            } else {
                plot.top()
            };
            let area = Rect::from_min_size(pos2(left, top), g.size());
            p.rect_filled(area, 0.0, i.sunken);
            p.galley(area.min, g, i.text_muted);
        }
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
            limit: (-0.05, "limiar −5 %"),
            zero: "0 %",
            parts: ["base", "medidos"],
            now: "−13 %",
            range: (-0.25, 0.05),
            floor: "−25 %",
            mark: Some((points.len().saturating_sub(4), "abertura, mar. 1926")),
            cut: (points.iter().position(|x| *x < -0.25)).map(|k| (k, "−31 %")),
        }
        .show(ui);
    }

    #[test]
    fn it_says_its_ends_the_limit_and_the_mark() {
        let falls: Vec<f64> = (0..15).map(|k| -0.01 * f64::from(k)).collect();
        for width in [260.0, 420.0, 900.0] {
            let (area, texts, _) = drawn(&context(), width, |ui| chart(ui, &falls));
            assert!(area.width() <= width + 0.5, "{width}: {area:?}");
            for text in [
                "mar. 1925",
                "mai. 1926",
                "limiar −5 %",
                "−25 %",
                "0 %",
                "base",
                "medidos",
                "−13 %",
                "abertura, mar. 1926",
            ] {
                assert_eq!(written(&texts, text), 1, "{text} in {width}");
            }
        }
    }

    /// However deep the fall, the mean and its limit are both read.
    #[test]
    fn the_mean_and_its_limit_never_cover_each_other() {
        for deep in [0.05, 0.0, -0.03, -0.05, -0.06, -0.1, -0.25, -0.4] {
            let mut points = [0.0; 15];
            points[12..].fill(deep);
            let (area, texts, _) = drawn(&context(), 420.0, |ui| chart(ui, &points));
            let of = |text: &str| texts.iter().find(|t| t.0 == text).expect("written").1;
            let (now, limit) = (of("−13 %"), of("limiar −5 %"));
            assert!(!now.shrink(0.5).intersects(limit.shrink(0.5)), "{deep}");
            assert!(area.expand(0.5).contains_rect(now), "{deep}: {now:?}");
            assert!(area.expand(0.5).contains_rect(limit), "{deep}: {limit:?}");
            assert_eq!(written(&texts, "−31 %"), usize::from(deep < -0.25));
        }
    }

    #[test]
    fn it_waits_for_the_months_of_both_ends() {
        let (_, texts, _) = drawn(&context(), 420.0, |ui| chart(ui, &[0.0; 5]));
        assert!(texts.is_empty());
    }
}
