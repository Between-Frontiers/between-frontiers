//! Figures: the components that draw data. Which one goes with which data is in
//! `docs/design-rules.md`; the numbers of its rules (A1, B4…) are in the comments here.
//!
//! They draw what they are given, already written in the player's language: a missing value is
//! [`NONE`], never a zero. Exact numbers of a mark are under the pointer, not on every mark.

use std::sync::Arc;

use egui::{Color32, Galley, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, pos2, vec2};

use crate::components::{columns, noted, stat_block_label, stat_height, stat_row, tooltip_text};
use crate::dossier::hatched_bar;
use crate::icons::Icon;
use crate::palette::SERIES;
use crate::surface::{figure, ink, on_paper, row_height, sized};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{radius, size, space};

/// What a value that does not exist reads as (A11).
pub const NONE: &str = "—";

/// Height of a row with a bar in it, and of the bar.
const ROW_H: f32 = 22.0;
const BAR_H: f32 = 10.0;
/// Height of a row of [`Bands`] and the gap between two of its bars.
const BAND_H: f32 = 15.0;
const BAND_GAP: f32 = 2.0;
/// The least room a bar has beside its name and its value.
const BAR_MIN: f32 = 40.0;

/// A bar of data: hatched on paper, plain elsewhere.
fn fill_bar(ui: &Ui, rect: Rect, fill: Color32) {
    if on_paper(ui) {
        hatched_bar(ui, rect, fill);
    } else {
        ui.painter().rect_filled(rect, radius::HAIR, fill);
    }
}

fn track(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, radius::HAIR, ink(ui).sunken);
}

/// `text` on one line, cut with an ellipsis where it passes `width`.
pub(crate) fn line(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    ui.painter().layout_job(job)
}

fn number(ui: &Ui, text: &str) -> Arc<Galley> {
    let font = figure(ui, sans_medium(sized(ui, size::SMALL)));
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, ink(ui).text)
}

/// A number beside the one the bar draws, in the quieter ink.
fn aside(ui: &Ui, text: &str) -> Arc<Galley> {
    let font = figure(ui, sans(sized(ui, size::SMALL)));
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, ink(ui).text_muted)
}

/// The arrow beside a number that says how it stands against the year before (A13): up or down by
/// its shape, good or bad by its ink, and the quieter ink where it is neither.
pub fn paint_change(ui: &Ui, rect: Rect, up: bool, good: Option<bool>) {
    let i = ink(ui);
    let fill = match good {
        Some(true) => i.positive,
        Some(false) => i.danger,
        None => i.text_muted,
    };
    ui.painter().add(egui::Shape::convex_polygon(
        change_shape(rect, up),
        fill,
        Stroke::NONE,
    ));
}

fn change_shape(rect: Rect, up: bool) -> Vec<Pos2> {
    let r = rect.shrink2(vec2(0.0, rect.height() * 0.1));
    if up {
        vec![r.center_top(), r.right_bottom(), r.left_bottom()]
    } else {
        vec![r.left_top(), r.right_top(), r.center_bottom()]
    }
}

/// Says to a screen reader what a drawn row shows, and gives it its tip.
pub(crate) fn told(response: Response, clicks: bool, text: String, tip: &str) -> Response {
    let role = if clicks {
        egui::Role::Button
    } else {
        egui::Role::Label
    };
    response.widget_info(|| egui::WidgetInfo::labeled(role, true, &text));
    let response = if clicks {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip_text(tip))
    }
}

fn sense(clicks: bool) -> Sense {
    if clicks {
        Sense::click()
    } else {
        Sense::hover()
    }
}

// ---------------------------------------------------------------------------------------------
// Numbers

/// A number that sums up a country, a state or a window (A1): label, number with its unit, and no
/// bar.
#[must_use]
#[derive(Clone, Copy)]
pub struct Stat<'a> {
    label: &'a str,
    value: &'a str,
    detail: Option<&'a str>,
    tip: &'a str,
    seal: Option<(&'a str, &'a str)>,
    opens: bool,
    captions: &'a [String],
}

impl<'a> Stat<'a> {
    pub fn new(label: &'a str, value: &'a str) -> Self {
        Self {
            label,
            value,
            detail: None,
            tip: "",
            seal: None,
            opens: false,
            captions: &[],
        }
    }

    /// A short line under the number: the change since last year, with its sign.
    pub fn detail(mut self, detail: &'a str) -> Self {
        self.detail = Some(detail);
        self
    }

    /// The sum, the source or the method (B3).
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }

    /// See [`seal`].
    pub fn seal(mut self, text: &'a str, tip: &'a str) -> Self {
        self.seal = Some((text, tip));
        self
    }

    /// The captions this number takes as the days run: it keeps the room of the tallest, so that
    /// a date with one more digit does not push what is under it. For a number with no detail.
    pub fn steady(mut self, captions: &'a [String]) -> Self {
        self.captions = captions;
        self
    }

    /// The number leads to the window that explains it (C6).
    pub fn opens(mut self) -> Self {
        self.opens = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let under = ui.painter().add(egui::Shape::Noop);
        let drawn = ui.vertical(|ui| {
            if !self.captions.is_empty() {
                ui.set_min_height(stat_height(ui, self.captions));
            }
            if self.tip.is_empty() {
                stat_block_label(ui, self.label, self.value, self.detail);
            } else {
                noted(ui, self.tip, |ui| {
                    stat_block_label(ui, self.label, self.value, self.detail)
                });
            }
            if let Some((text, tip)) = self.seal {
                seal(ui, text, tip);
            }
        });
        if !self.opens {
            return drawn.response;
        }
        let rect = drawn.response.rect;
        let response = ui.interact(rect, drawn.response.id.with("opens"), Sense::click());
        if response.hovered() || response.has_focus() {
            ui.painter().set(
                under,
                egui::Shape::rect_filled(rect.expand(space::XS), radius::ROW, ink(ui).hover),
            );
        }
        told(
            response,
            true,
            format!("{}: {}", self.label, self.value),
            self.tip,
        )
    }
}

/// The top of a window (C1): up to four numbers side by side, two by two where they do not fit.
/// Returns the one pressed.
pub fn summary(ui: &mut Ui, stats: &[Stat<'_>]) -> Option<usize> {
    debug_assert!(stats.len() <= 4, "a summary has up to four numbers");
    const LEAST: f32 = 120.0;
    if stats.is_empty() {
        return None;
    }
    let fit = ((ui.available_width() / LEAST) as usize).clamp(1, stats.len());
    // Three and one would leave a number alone.
    let across = if fit == 3 && stats.len() == 4 { 2 } else { fit };
    let mut pressed = None;
    for (r, row) in stats.chunks(across).enumerate() {
        if r > 0 {
            ui.add_space(space::SM);
        }
        columns(ui, across, |cols| {
            for (k, stat) in row.iter().enumerate() {
                if stat.show(&mut cols[k]).clicked() {
                    pressed = Some(r * across + k);
                }
            }
        });
    }
    pressed
}

/// A short stamp beside a number that is estimated, inherited from 1925 or out of date (B4), with
/// the reason under the pointer.
pub fn seal(ui: &mut Ui, text: &str, tip: &str) -> Response {
    let color = ink(ui).text_muted;
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(size::CAPTION), color);
    let (rect, response) =
        ui.allocate_exact_size(g.size() + vec2(space::SM, space::XXS), Sense::hover());
    ui.painter().rect_stroke(
        rect,
        radius::XS,
        Stroke::new(1.0, color),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - g.size() / 2.0, g, color);
    told(response, false, text.to_owned(), tip)
}

// ---------------------------------------------------------------------------------------------
// One bar

/// The line over a bar: its name at the left, its number at the right.
fn bar_title(ui: &mut Ui, label: &str, value: &str) {
    let value = number(ui, value);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
    let room = rect.width() - value.size().x - space::SM;
    let color = ink(ui).text;
    let label = line(ui, label, sans(size::BODY), color, room);
    let y = rect.center().y;
    ui.painter()
        .galley(pos2(rect.left(), y - label.size().y / 2.0), label, color);
    ui.painter().galley(
        pos2(rect.right() - value.size().x, y - value.size().y / 2.0),
        value,
        color,
    );
}

/// A share with a known ceiling (A2): the whole track is 100 %. Not for years, dollars or counts,
/// which have none.
pub fn meter(ui: &mut Ui, label: &str, value: &str, share: Option<f64>, tip: &str) -> Response {
    let drawn = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        bar_title(ui, label, value);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_H), Sense::hover());
        // A share nobody knows has no track to be read as nothing (A11).
        if let Some(share) = share {
            track(ui, rect);
            let mut done = rect;
            done.set_width(rect.width() * share.clamp(0.0, 1.0) as f32);
            fill_bar(ui, done, ink(ui).accent);
        }
    });
    told(drawn.response, false, format!("{label}: {value}"), tip)
}

/// A bar of a line of text, `width` wide: for a count the text beside it already writes.
pub fn line_bar(ui: &mut Ui, share: f64, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, BAR_H), Sense::hover());
    track(ui, rect);
    let mut done = rect;
    done.set_width(rect.width() * share.clamp(0.0, 1.0) as f32);
    fill_bar(ui, done, ink(ui).accent);
}

/// How far a figure is from a threshold (A9): the bar, a mark where the threshold is, and what is
/// missing, said.
#[must_use]
pub struct Threshold<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub now: f64,
    pub goal: f64,
    /// The end of the scale, the goal or beyond it.
    pub full: f64,
    /// "385 to go", or that it was reached.
    pub missing: &'a str,
    pub tip: &'a str,
}

impl Threshold<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        let drawn = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            bar_title(ui, self.label, self.value);
            // Room for the mark, which passes the bar on both sides.
            const MARK: f32 = 3.0;
            let (area, _) = ui.allocate_exact_size(
                vec2(ui.available_width(), BAR_H + 2.0 * MARK),
                Sense::hover(),
            );
            let rect = area.shrink2(vec2(0.0, MARK));
            let full = self.full.max(self.goal).max(f64::MIN_POSITIVE);
            let along = |v: f64| rect.width() * (v / full).clamp(0.0, 1.0) as f32;
            track(ui, rect);
            let mut done = rect;
            done.set_width(along(self.now));
            let reached = self.now >= self.goal;
            let i = ink(ui);
            fill_bar(ui, done, if reached { i.positive } else { i.accent });
            let x = (rect.left() + along(self.goal)).min(rect.right() - 1.0);
            ui.painter()
                .vline(x, area.y_range(), Stroke::new(2.0, i.text));
            // The words under the mark, within the bar.
            let g = line(
                ui,
                self.missing,
                sans(size::CAPTION),
                i.text_muted,
                rect.width(),
            );
            let (row, _) =
                ui.allocate_exact_size(vec2(rect.width(), g.size().y + space::XXS), Sense::hover());
            let left = (x - g.size().x / 2.0).clamp(row.left(), row.right() - g.size().x);
            ui.painter().galley(pos2(left, row.top()), g, i.text_muted);
        });
        let text = format!("{}: {}. {}", self.label, self.value, self.missing);
        told(drawn.response, false, text, self.tip)
    }
}

/// One part of a [`share_bar`].
#[derive(Clone, Copy)]
pub struct Part<'a> {
    pub label: &'a str,
    /// Its size, written: once, in the key.
    pub value: &'a str,
    pub amount: f64,
    pub tip: &'a str,
}

/// The parts of a whole, up to five (A3): a strip of 100 % and its key, the parts in the order they
/// are given and coloured by it. More parts than that are [`RankedBars`].
pub fn share_bar(ui: &mut Ui, parts: &[Part<'_>]) {
    debug_assert!(parts.len() <= SERIES.len(), "more parts than colours");
    let whole: f64 = parts.iter().map(|p| p.amount.max(0.0)).sum();
    if whole <= 0.0 {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_H + 6.0), Sense::hover());
    let scope = ui.scope_id().with("share_bar");
    let mut x = rect.left();
    for (k, (p, fill)) in parts.iter().zip(SERIES).enumerate() {
        let w = rect.width() * (p.amount.max(0.0) / whole) as f32;
        let area = Rect::from_x_y_ranges(x..=x + w, rect.y_range());
        x += w;
        if w <= 0.0 {
            continue;
        }
        // The sheet shows between two parts.
        let mut drawn = area;
        if x < rect.right() - 0.5 && w > 3.0 {
            drawn.max.x -= BAND_GAP;
        }
        fill_bar(ui, drawn, fill);
        let text = format!("{}: {}", p.label, p.value);
        ui.interact(area, scope.with(k), Sense::hover())
            .on_hover_text(tooltip_text(&if p.tip.is_empty() {
                text
            } else {
                format!("{text}\n{}", p.tip)
            }));
    }
    ui.add_space(space::XS);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::MD, space::XXS);
        for (p, fill) in parts.iter().zip(SERIES) {
            key(ui, fill, p.label, p.value, p.tip);
        }
    });
}

/// What a change does to a whole that takes sides (A3): who is against, who does not care and who is
/// for, from the left to the right as the bars over it go ([`RankedBars::sides`]). The two ends are
/// named over the strip, and the shares are under it.
pub fn sides(ui: &mut Ui, parts: &[Part<'_>; 3]) {
    let i = ink(ui);
    let fills = [i.danger, i.border_strong, i.positive];
    let whole: f64 = parts.iter().map(|p| p.amount.max(0.0)).sum();
    let width = ui.available_width();
    let label = |p: &Part<'_>, room: f32| {
        let font = sans(sized(ui, size::SMALL));
        line(ui, p.label, font, i.text_muted, room)
    };
    let [less, even, more] = parts;
    let values = parts.map(|p| number(ui, p.value));
    let half = (width - space::SM) / 2.0;
    let ends = [label(less, half), label(more, half)];
    let middle = width - values[0].size().x - values[2].size().x - 2.0 * space::SM;
    let even_g = label(even, middle - values[1].size().x - space::XS);
    let text_h = ends[0].size().y.max(values[0].size().y);
    let strip_h = BAR_H + 6.0;
    let size = vec2(width, 2.0 * (text_h + space::XXS) + strip_h);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let strip = Rect::from_min_size(
        rect.min + vec2(0.0, text_h + space::XXS),
        vec2(width, strip_h),
    );
    let mut x = rect.left();
    for (p, fill) in parts.iter().zip(fills) {
        let w = if whole > 0.0 {
            rect.width() * (p.amount.max(0.0) / whole) as f32
        } else {
            0.0
        };
        let mut bar = Rect::from_min_size(pos2(x, strip.top()), vec2(w, strip_h));
        x += w;
        // The sheet shows between two parts.
        if x < rect.right() - 0.5 && w > 3.0 {
            bar.max.x -= BAND_GAP;
        }
        if w > 0.0 {
            fill_bar(ui, bar, fill);
        }
    }
    let [first, second] = ends;
    let to_right = rect.right() - second.size().x;
    ui.painter().galley(rect.min, first, i.text_muted);
    ui.painter()
        .galley(pos2(to_right, rect.top()), second, i.text_muted);
    let y = strip.bottom() + space::XXS;
    let wide = even_g.size().x + space::XS + values[1].size().x;
    let from = rect.left() + values[0].size().x + space::SM;
    let at = from + ((middle - wide) / 2.0).max(0.0);
    let after = at + even_g.size().x + space::XS;
    ui.painter().galley(pos2(at, y), even_g, i.text_muted);
    let last = rect.right() - values[2].size().x;
    for (x, value) in [rect.left(), after, last].into_iter().zip(values) {
        ui.painter().galley(pos2(x, y), value, i.text);
    }
    let scope = ui.scope_id().with("sides");
    let mut left = rect.left();
    for (k, (p, right)) in parts
        .iter()
        .zip([at - space::XS, last - space::XS, rect.right()])
        .enumerate()
    {
        let area = Rect::from_x_y_ranges(left..=right, rect.y_range());
        left = right;
        let response = ui.interact(area, scope.with(k), Sense::hover());
        told(response, false, format!("{}: {}", p.label, p.value), p.tip);
    }
}

/// The entry of a key: a sample, a name and a number, in one piece.
fn key(ui: &mut Ui, fill: Color32, label: &str, value: &str, tip: &str) {
    const SIDE: f32 = 10.0;
    let i = ink(ui);
    let value = number(ui, value);
    let room = ui.max_rect().width() - SIDE - 2.0 * space::XS - value.size().x;
    let label_g = line(ui, label, sans(size::SMALL), i.text_muted, room);
    let w = SIDE + 2.0 * space::XS + label_g.size().x + value.size().x;
    let h = label_g.size().y.max(value.size().y);
    let text = format!("{label}: {}", value.text());
    let (rect, response) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let y = rect.center().y;
    let sample = Rect::from_center_size(pos2(rect.left() + SIDE / 2.0, y), vec2(SIDE, SIDE));
    fill_bar(ui, sample, fill);
    let at = pos2(sample.right() + space::XS, y - label_g.size().y / 2.0);
    let next = at.x + label_g.size().x + space::XS;
    ui.painter().galley(at, label_g, i.text_muted);
    let at = pos2(next, y - value.size().y / 2.0);
    ui.painter().galley(at, value, i.text);
    told(response, false, text, tip);
}

// ---------------------------------------------------------------------------------------------
// Many bars

/// One row of [`RankedBars`].
#[derive(Clone, Copy, Default)]
pub struct Bar<'a> {
    pub label: &'a str,
    pub value: &'a str,
    /// `None` where nobody knows: the row stays, last, without a bar.
    pub amount: Option<f64>,
    /// Its own ceiling, on the scale of the others: the track ends there. The rows then go by what
    /// each still lacks.
    pub room: Option<f64>,
    /// A second number, in a column of its own between the name and the bar.
    pub aside: &'a str,
    pub tip: &'a str,
    pub picked: bool,
}

/// What the player did with a list of bars, and where its rows are, for the key tips.
#[derive(Default)]
pub struct Rows {
    /// The row pressed, by its place in what was given.
    pub pressed: Option<usize>,
    /// The row of which what it waits for was pressed.
    pub link: Option<usize>,
    pub rects: Vec<(usize, Rect)>,
    /// The line that opens the rest.
    pub rest: Option<Fold>,
}

/// Writes the name and the value of the rows of a list that were gathered into one.
type Gather<'a> = &'a dyn Fn(&[usize]) -> (String, String);

/// Items of one kind to compare, or the many parts of a whole (A4, A5): bars from the largest to the
/// smallest, on one scale with one zero.
#[must_use]
pub struct RankedBars<'a> {
    path: &'a str,
    bars: &'a [Bar<'a>],
    keep: usize,
    rest: Option<Gather<'a>>,
    all: Option<&'a str>,
    sides: Option<(f64, Sides<'a>)>,
    clicks: bool,
    given: bool,
}

/// The heads over [`RankedBars::sides`].
#[derive(Clone, Copy)]
pub struct Sides<'a> {
    /// What the rows are, over their names, and what explains it.
    pub title: &'a str,
    pub tip: &'a str,
    /// Over the bars at the left of the zero, and at the right.
    pub less: &'a str,
    pub more: &'a str,
    /// Over the column of the second numbers.
    pub aside: &'a str,
}

impl<'a> RankedBars<'a> {
    /// `path` is a stable id: what is open stays so.
    pub fn new(path: &'a str, bars: &'a [Bar<'a>]) -> Self {
        Self {
            path,
            bars,
            keep: usize::MAX,
            rest: None,
            all: None,
            sides: None,
            clicks: false,
            given: false,
        }
    }

    /// The rows as given, not from the largest: the player chose their order.
    pub fn as_given(mut self) -> Self {
        self.given = true;
        self
    }

    /// Shows the first `keep` and gathers the others in one line that opens. `write` gives its name
    /// and its value from their places in what was given.
    pub fn rest(mut self, keep: usize, write: Gather<'a>) -> Self {
        self.keep = keep;
        self.rest = Some(write);
        self
    }

    /// Where every row has the same value, one line with this name takes the place of equal bars
    /// (A8).
    pub fn all(mut self, name: &'a str) -> Self {
        self.all = Some(name);
        self
    }

    /// The two sides of the zero are against and for, each with its colour (A5c). The length is the
    /// second number of the row; its value, with its sign, is told with the tip and has no column. The zero is in the middle, `limit` at both ends and the rows as given: the same
    /// list seen again for another question keeps every row and every length in its place, and
    /// only the sides change.
    pub fn sides(mut self, limit: f64, heads: Sides<'a>) -> Self {
        self.sides = Some((limit, heads));
        self
    }

    /// A row pressed opens its detail (C2).
    pub fn clicks(mut self) -> Self {
        self.clicks = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Rows {
        let mut out = Rows::default();
        if let (Some(name), [first, others @ ..]) = (self.all, self.bars)
            && !others.is_empty()
            && others.iter().all(|b| b.value == first.value)
        {
            stat_row(ui, name, first.value);
            return out;
        }
        let order = if self.given || self.sides.is_some() {
            (0..self.bars.len()).collect()
        } else {
            ranked(self.bars)
        };
        // One more row says more than a line that hides one.
        let cut = if order.len() > self.keep.saturating_add(1) && self.rest.is_some() {
            self.keep
        } else {
            order.len()
        };
        let scale = Scale::of(ui, self.bars, self.sides);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some((_, heads)) = &self.sides {
                scale.heads(ui, heads);
            }
            for &k in &order[..cut] {
                self.row(ui, k, &scale, &mut out);
            }
            if let Some(write) = self.rest.filter(|_| cut < order.len()) {
                let (name, value) = write(&order[cut..]);
                let title = if value.is_empty() {
                    name
                } else {
                    format!("{name} · {value}")
                };
                let fold = collapse(ui, self.path, &title);
                if fold.open {
                    for &k in &order[cut..] {
                        self.row(ui, k, &scale, &mut out);
                    }
                }
                out.rest = Some(fold);
            }
        });
        out
    }

    fn row(&self, ui: &mut Ui, k: usize, scale: &Scale, out: &mut Rows) {
        let b = &self.bars[k];
        /// A row that takes sides: the whole list is to be seen at once.
        const SIDE_ROW_H: f32 = 20.0;
        let sided = self.sides.is_some();
        let h = row_height(ui, if sided { SIDE_ROW_H } else { ROW_H });
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), h), sense(self.clicks));
        let i = ink(ui);
        if b.picked || (self.clicks && (response.hovered() || response.has_focus())) {
            let fill = if b.picked { i.accent_soft } else { i.hover };
            ui.painter().rect_filled(rect, radius::ROW, fill);
        }
        let y = rect.center().y;
        let name = line(
            ui,
            b.label,
            sans(sized(ui, size::SMALL)),
            i.text,
            scale.name,
        );
        let cut = name.elided;
        let at = pos2(rect.left(), y - name.size().y / 2.0);
        ui.painter().galley(at, name, i.text);
        if !sided {
            let value = number(ui, b.value);
            let at = pos2(rect.right() - value.size().x, y - value.size().y / 2.0);
            ui.painter().galley(at, value, i.text);
        }
        let mut from = rect.left() + scale.name + space::SM;
        if scale.aside > 0.0 {
            let aside = aside(ui, b.aside);
            from += scale.aside;
            let at = pos2(from - aside.size().x, y - aside.size().y / 2.0);
            ui.painter().galley(at, aside, i.text_muted);
            from += space::SM;
        }
        let plot = Rect::from_x_y_ranges(
            from..=scale.plot(rect).max,
            y - BAR_H / 2.0..=y + BAR_H / 2.0,
        );
        debug_assert!((from - scale.plot(rect).min).abs() < 0.5);
        let span = (scale.hi - scale.lo).max(f64::MIN_POSITIVE);
        let x = |v: f64| plot.left() + plot.width() * ((v - scale.lo) / span) as f32;
        let zero = x(0.0);
        if let Some(room) = b.room {
            let end = x(room);
            track(
                ui,
                Rect::from_x_y_ranges(zero.min(end)..=zero.max(end), plot.y_range()),
            );
        }
        if let Some(v) = b.amount {
            let mut end = x(v);
            // What is there shows, however small beside the others.
            if sided && v != 0.0 && (end - zero).abs() < 2.0 {
                end = zero + if v < 0.0 { -2.0 } else { 2.0 };
            }
            let bar = Rect::from_x_y_ranges(zero.min(end)..=zero.max(end), plot.y_range());
            let fill = match sided {
                true if v < 0.0 => i.danger,
                true => i.positive,
                false => i.accent,
            };
            fill_bar(ui, bar, fill);
        }
        if scale.lo < 0.0 {
            let line = Stroke::new(1.0, i.border_strong);
            ui.painter().vline(zero, rect.y_range(), line);
        }
        let text = if b.aside.is_empty() {
            format!("{}: {}", b.label, b.value)
        } else {
            format!("{} ({}): {}", b.label, b.aside, b.value)
        };
        // A name that did not fit is whole in the tip.
        let tip = match (cut, b.tip.is_empty()) {
            (true, true) => text.clone(),
            (true, false) => format!("{text}\n{}", b.tip),
            _ => b.tip.to_owned(),
        };
        if told(response, self.clicks, text, &tip).clicked() {
            out.pressed = Some(k);
        }
        out.rects.push((k, rect));
    }
}

/// The places of the rows from the first to the last: the largest first, or the one that lacks the
/// most where each has its ceiling; those without a value last, and ties in the order given.
fn ranked(bars: &[Bar<'_>]) -> Vec<usize> {
    let weight = |b: &Bar<'_>| match (b.amount, b.room) {
        (Some(v), Some(room)) => room - v,
        (Some(v), None) => v,
        (None, _) => f64::NEG_INFINITY,
    };
    let mut order: Vec<usize> = (0..bars.len()).collect();
    order.sort_by(|&a, &b| weight(&bars[b]).total_cmp(&weight(&bars[a])));
    order
}

/// The columns and the ends of the scale that the rows of a list share.
struct Scale {
    name: f32,
    /// Nothing where no row has a second number.
    aside: f32,
    /// With the gap before it; nothing where the values are only told.
    value: f32,
    lo: f64,
    hi: f64,
}

impl Scale {
    fn of(ui: &Ui, bars: &[Bar<'_>], sides: Option<(f64, Sides<'_>)>) -> Self {
        let widest = |f: &dyn Fn(&Bar<'_>) -> f32| bars.iter().map(f).fold(0.0, f32::max);
        let head = |t: &str| head_text(ui, t).size().x;
        let value = match sides {
            Some(_) => 0.0,
            None => widest(&|b| number(ui, b.value).size().x).ceil() + space::SM,
        };
        let second = if bars.iter().any(|b| !b.aside.is_empty()) {
            let least = sides.map_or(0.0, |(_, h)| head(h.aside));
            widest(&|b| aside(ui, b.aside).size().x).max(least).ceil()
        } else {
            0.0
        };
        let taken = if second > 0.0 {
            second + space::SM
        } else {
            0.0
        };
        let name = widest(&|b| {
            line(
                ui,
                b.label,
                sans(sized(ui, size::SMALL)),
                Color32::WHITE,
                f32::INFINITY,
            )
            .size()
            .x
        });
        let room = ui.available_width() - value - taken - space::SM;
        // Names give way to the bars past half of the room; a little more of it where the bars tell
        // the sides first and their lengths only among themselves.
        let part = if sides.is_some() { 0.56 } else { 0.5 };
        let name = name.ceil().min(room * part).min(room - BAR_MIN).max(0.0);
        let ends = || bars.iter().flat_map(|b| [b.amount, b.room]).flatten();
        let (lo, hi) = match sides {
            Some((limit, _)) => (-limit, limit),
            None => (ends().fold(0.0, f64::min), ends().fold(0.0, f64::max)),
        };
        Self {
            name,
            aside: second,
            value,
            lo,
            hi,
        }
    }

    /// Where the bars go in a row.
    fn plot(&self, row: Rect) -> egui::Rangef {
        let second = if self.aside > 0.0 {
            self.aside + space::SM
        } else {
            0.0
        };
        egui::Rangef::new(
            row.left() + self.name + space::SM + second,
            row.right() - self.value,
        )
    }

    fn heads(&self, ui: &mut Ui, heads: &Sides<'_>) {
        let line_h = head_text(ui, "A").size().y;
        let width = ui.available_width();
        let row = Rect::from_min_size(ui.cursor().min, vec2(width, line_h));
        let plot = self.plot(row);
        let names = egui::Rangef::new(row.left(), plot.min - space::SM);
        let area = Rect::from_x_y_ranges(names, row.y_range());
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(area));
        noted(&mut over, heads.tip, |ui| {
            crate::components::caption(ui, heads.title)
        });
        let color = ink(ui).text_muted;
        let half = plot.span() / 2.0 - space::XS;
        let two = [heads.less, heads.more].map(|t| two_lines(ui, t, half));
        let aside = head_text(ui, heads.aside);
        // All in one line where nothing takes two and the title leaves the number its room.
        let two_named = two.iter().all(Option::is_some);
        let tall = two_named && two.iter().flatten().any(|g| g.rows.len() > 1);
        let meets =
            self.aside > 0.0 && over.min_rect().right() + space::XS > names.max - aside.size().x;
        let lines = if tall || meets { 2.0 } else { 1.0 };
        let size = vec2(width, lines * line_h + space::XS);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let bottom = rect.bottom() - space::XS;
        // Where the two do not fit, the colour tells the sides.
        if let [Some(less), Some(more)] = two {
            let at = pos2(plot.center() - space::XS, bottom - less.size().y);
            ui.painter().galley(at, less, color);
            let right = plot.center() + space::XS + more.size().x;
            let at = pos2(right, bottom - more.size().y);
            ui.painter().galley(at, more, color);
        }
        if self.aside > 0.0 {
            let at = pos2(names.max - aside.size().x, bottom - aside.size().y);
            ui.painter().galley(at, aside, color);
        }
    }
}

/// `text` in at most two lines, hanging from its right end, or `None` where `width` is short of it.
fn two_lines(ui: &Ui, text: &str, width: f32) -> Option<Arc<Galley>> {
    let widest = |t: &str| head_text(ui, t).size().x;
    if text.split(' ').any(|w| widest(w) > width) {
        return None;
    }
    let g = head_in(ui, text, width);
    (g.rows.len() <= 2).then_some(g)
}

/// The head of a column in lines of at most `width`, hanging from its right end.
fn head_in(ui: &Ui, text: &str, width: f32) -> Arc<Galley> {
    let font = sans(sized(ui, size::SMALL));
    let color = ink(ui).text_muted;
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.halign = egui::Align::RIGHT;
    ui.painter().layout_job(job)
}

/// The head of a column.
pub(crate) fn head_text(ui: &Ui, text: &str) -> Arc<Galley> {
    let font = sans(sized(ui, size::SMALL));
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, ink(ui).text_muted)
}

/// One row of [`dots`].
#[derive(Clone, Copy)]
pub struct Dot<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub amount: f64,
    pub tip: &'a str,
}

/// The same measure of several items that differ by little (A8b): a dot each on one axis, which goes
/// from the least to the most and not from zero, so no bar; the mean is a line across them. From the
/// largest to the smallest.
pub fn dots(ui: &mut Ui, items: &[Dot<'_>], mean: Option<(&str, f64)>) {
    const RADIUS: f32 = 4.5;
    if items.is_empty() {
        return;
    }
    let i = ink(ui);
    let bars: Vec<Bar<'_>> = items
        .iter()
        .map(|d| Bar {
            label: d.label,
            value: d.value,
            amount: Some(d.amount),
            ..Default::default()
        })
        .collect();
    let columns = Scale::of(ui, &bars, None);
    let all = || items.iter().map(|d| d.amount).chain(mean.map(|m| m.1));
    let lo = all().fold(f64::INFINITY, f64::min);
    let hi = all().fold(f64::NEG_INFINITY, f64::max);
    let head = if mean.is_some() { ROW_H } else { 0.0 };
    let size = vec2(ui.available_width(), head + ROW_H * items.len() as f32);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let from = rect.left() + columns.name + space::SM + RADIUS;
    let to = (rect.right() - columns.value - space::SM - RADIUS).max(from + 1.0);
    let x = |v: f64| {
        let along = if hi > lo { (v - lo) / (hi - lo) } else { 0.5 };
        from + (to - from) * along as f32
    };
    if let Some((name, v)) = mean {
        let name = line(ui, name, sans(size::CAPTION), i.text_muted, to - from);
        let left = (x(v) - name.size().x / 2.0).min(rect.right() - name.size().x);
        ui.painter().galley(
            pos2(left.max(rect.left()), rect.top() + space::XXS),
            name,
            i.text_muted,
        );
        let across = rect.top() + head - space::XXS..=rect.bottom();
        ui.painter()
            .vline(x(v), across, Stroke::new(1.0, i.border_strong));
    }
    let scope = ui.scope_id().with("dots");
    for (n, k) in ranked(&bars).into_iter().enumerate() {
        let d = &items[k];
        let top = rect.top() + head + ROW_H * n as f32;
        let row = Rect::from_x_y_ranges(rect.x_range(), top..=top + ROW_H);
        let response = ui.interact(row, scope.with(k), Sense::hover());
        if response.hovered() {
            ui.painter().rect_filled(row, radius::ROW, i.hover);
        }
        let y = row.center().y;
        let name = line(ui, d.label, sans(size::SMALL), i.text, columns.name);
        let at = pos2(row.left(), y - name.size().y / 2.0);
        ui.painter().galley(at, name, i.text);
        let value = number(ui, d.value);
        let at = pos2(row.right() - value.size().x, y - value.size().y / 2.0);
        ui.painter().galley(at, value, i.text);
        ui.painter().hline(from..=to, y, Stroke::new(1.0, i.border));
        ui.painter()
            .circle_filled(pos2(x(d.amount), y), RADIUS, i.accent);
        let text = format!("{}: {}", d.label, d.value);
        let tip = if d.tip.is_empty() {
            text.clone()
        } else {
            format!("{text}\n{}", d.tip)
        };
        told(response, false, text, &tip);
    }
}

/// One bar of [`Bands`].
#[derive(Clone, Copy, Default)]
pub struct Band<'a> {
    pub label: &'a str,
    pub amount: f64,
    /// The exact number: only under the pointer.
    pub tip: &'a str,
    /// Its place in the groups.
    pub group: usize,
    pub picked: bool,
}

/// Bands that mean the same, painted alike, with their total written once.
#[derive(Clone, Copy)]
pub struct Group<'a> {
    pub label: &'a str,
    pub value: &'a str,
}

/// A distribution over bands that have an order of their own, as age or income (A6): the bars keep
/// that order whatever their size.
#[must_use]
pub struct Bands<'a> {
    pub bands: &'a [Band<'a>],
    pub groups: &'a [Group<'a>],
    /// The same bands at another date or place, in the units of the bars: a thin outline.
    pub outline: Option<&'a [f64]>,
    /// The first band at the bottom, as the youngest of a pyramid.
    pub upward: bool,
    pub clicks: bool,
}

impl Bands<'_> {
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        let n = self.bands.len();
        let i = ink(ui);
        let labels: Vec<_> = self
            .bands
            .iter()
            .map(|b| {
                let font = figure(ui, sans(size::CAPTION));
                ui.painter()
                    .layout_no_wrap(b.label.to_owned(), font, i.text_muted)
            })
            .collect();
        let label_w = labels.iter().map(|g| g.size().x).fold(0.0, f32::max).ceil();
        let whole = ui.available_width();
        let keys: Vec<_> = self
            .groups
            .iter()
            .map(|g| {
                let name = line(ui, g.label, sans(size::SMALL), i.text_muted, whole * 0.35);
                (name, number(ui, g.value))
            })
            .collect();
        let key_w = keys
            .iter()
            .map(|(a, b)| a.size().x.max(b.size().x))
            .fold(0.0, f32::max)
            .ceil();
        let outline = self.outline.filter(|o| o.len() == n).unwrap_or(&[]);
        let most = self
            .bands
            .iter()
            .map(|b| b.amount)
            .chain(outline.iter().copied())
            .fold(0.0, f64::max);
        if most <= 0.0 {
            return None;
        }
        let height = BAND_H * n as f32;
        let (rect, _) = ui.allocate_exact_size(vec2(whole, height), Sense::hover());
        let right = if keys.is_empty() {
            rect.right()
        } else {
            rect.right() - key_w - space::SM
        };
        let left = rect.left() + label_w + space::SM;
        let len = |v: f64| (right - left).max(1.0) * (v.max(0.0) / most) as f32;
        let row = |k: usize| {
            let at = if self.upward { n - 1 - k } else { k };
            let top = rect.top() + BAND_H * at as f32;
            Rect::from_x_y_ranges(rect.left()..=right, top..=top + BAND_H)
        };
        let scope = ui.scope_id().with("bands");
        let mut pressed = None;
        for ((k, b), label) in self.bands.iter().enumerate().zip(labels) {
            let area = row(k);
            let response = ui.interact(area, scope.with(k), sense(self.clicks));
            if b.picked || response.hovered() || response.has_focus() {
                let fill = if b.picked { i.accent_soft } else { i.hover };
                ui.painter().rect_filled(area, radius::HAIR, fill);
            }
            let at = pos2(
                left - space::SM - label.size().x,
                area.center().y - label.size().y / 2.0,
            );
            ui.painter().galley(at, label, i.text_muted);
            let bar = Rect::from_x_y_ranges(
                left..=left + len(b.amount),
                area.shrink2(vec2(0.0, BAND_GAP / 2.0)).y_range(),
            );
            fill_bar(ui, bar, group_fill(ui, self.groups.len(), b.group));
            let text = format!("{}: {}", b.label, b.tip);
            if told(response, self.clicks, text.clone(), &text).clicked() {
                pressed = Some(k);
            }
        }
        if !outline.is_empty() {
            let mut rows: Vec<(Rect, f64)> = (0..n).map(|k| (row(k), outline[k])).collect();
            rows.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
            let steps = rows
                .iter()
                .flat_map(|(r, v)| {
                    let x = left + len(*v);
                    [pos2(x, r.top()), pos2(x, r.bottom())]
                })
                .collect();
            ui.painter()
                .add(egui::Shape::line(steps, Stroke::new(1.2, i.text)));
        }
        // Each total beside the middle of its bands, clear of the one above it.
        let mut middle: Vec<(usize, f32)> = (0..keys.len())
            .filter_map(|g| {
                let of: Vec<f32> = (0..n)
                    .filter(|&k| self.bands[k].group == g)
                    .map(|k| row(k).center().y)
                    .collect();
                (!of.is_empty()).then(|| (g, of.iter().sum::<f32>() / of.len() as f32))
            })
            .collect();
        middle.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut free = rect.top();
        for (g, y) in middle {
            let (name, value) = &keys[g];
            let h = name.size().y + value.size().y;
            let top = (y - h / 2.0).max(free);
            free = top + h;
            let x = right + space::SM;
            let area = Rect::from_min_size(pos2(x, top), vec2(key_w, h));
            ui.painter().galley(area.min, name.clone(), i.text_muted);
            let at = pos2(x, top + name.size().y);
            ui.painter().galley(at, value.clone(), i.text);
            let text = format!("{}: {}", self.groups[g].label, self.groups[g].value);
            let response = ui.interact(area, scope.with(("group", g)), Sense::hover());
            told(response, false, text, "");
        }
        pressed
    }
}

/// One group is a size and takes the accent; several are told apart.
fn group_fill(ui: &Ui, groups: usize, group: usize) -> Color32 {
    if groups < 2 {
        ink(ui).accent
    } else {
        SERIES[group.min(SERIES.len() - 1)]
    }
}

// ---------------------------------------------------------------------------------------------
// Tables

/// A cell of [`Compare`]: the text, and whether its difference is good or bad, which the sign of the
/// text says too.
#[derive(Clone, Copy)]
pub struct Cell<'a> {
    pub text: &'a str,
    pub good: Option<bool>,
}

impl<'a> From<&'a str> for Cell<'a> {
    fn from(text: &'a str) -> Self {
        Self { text, good: None }
    }
}

/// A row of [`Compare`].
#[derive(Clone, Copy)]
pub struct CompareRow<'a> {
    pub label: &'a str,
    pub cells: &'a [Cell<'a>],
    /// "In force", "Proposed". Every row keeps the line of it: a seal that comes moves nothing.
    pub seal: Option<&'a str>,
    /// Who asks for the row, after the pennant that says so in [`crate::areas::Entry`].
    pub asked: Option<&'a str>,
    /// What the row waits for, in words that lead there: a padlock takes the place of the ring, and
    /// the press on the words comes back in [`Rows::link`].
    pub needs: Option<&'a str>,
    pub picked: bool,
    pub tip: &'a str,
}

/// The head of a column of [`compare`].
#[derive(Clone, Copy, Default)]
pub struct Head<'a> {
    /// What the columns beside each other with the same words here have in common, written once over
    /// them.
    pub over: &'a str,
    pub text: &'a str,
    /// What the number is a share of (I7).
    pub tip: &'a str,
}

impl<'a> From<&'a str> for Head<'a> {
    fn from(text: &'a str) -> Self {
        Self {
            text,
            ..Default::default()
        }
    }
}

/// Before against after, or what could be against what is in force (A10): the numbers in columns,
/// the difference with its sign. A long head goes on over a second line. Up to five columns stand
/// together; more go on in another table under the first, without the rings, for there is one choice
/// to make. The heads stay at the top while the rows go under them. The rows answer to their name,
/// and their numbers are their value to a screen reader.
pub fn compare(ui: &mut Ui, heads: &[Head<'_>], rows: &[CompareRow<'_>], clicks: bool) -> Rows {
    compare_together(ui, heads, rows, clicks, TOGETHER, "")
}

/// [`compare`] with up to `together` columns side by side where they fit: for narrow figures that
/// are read against one another. How to read them, `note`, stands over the heads and stays with
/// them.
pub fn compare_together(
    ui: &mut Ui,
    heads: &[Head<'_>],
    rows: &[CompareRow<'_>],
    clicks: bool,
    together: usize,
    note: &str,
) -> Rows {
    debug_assert!(rows.iter().all(|r| r.cells.len() == heads.len()));
    let columns = Columns::of(ui, heads, rows, together);
    let mut out = Rows::default();
    for (n, band) in columns.bands(ui, heads).into_iter().enumerate() {
        if n > 0 {
            ui.add_space(space::MD);
        }
        let note = if n == 0 { note } else { "" };
        columns.band(ui, (heads, note), rows, band, clicks, &mut out);
    }
    out
}

/// The columns of [`compare`], laid out.
struct Columns {
    heads: Vec<Arc<Galley>>,
    cells: Vec<Vec<(Arc<Galley>, Color32)>>,
    widths: Vec<f32>,
    /// Between two columns.
    gap: f32,
    /// The most that stand in one table.
    together: usize,
}

/// The least room of the names in [`compare`].
const NAME_MIN: f32 = 148.0;
/// The columns that stand in one table, and the most in each of two.
const TOGETHER: usize = 5;
const APART: usize = 4;

impl Columns {
    fn of(ui: &Ui, heads: &[Head<'_>], rows: &[CompareRow<'_>], together: usize) -> Self {
        let i = ink(ui);
        // The narrowest that holds every word and takes two lines.
        let head = |h: &Head<'_>| {
            let words = h.text.split([' ', '-']);
            let words = words.map(|w| head_text(ui, w).size().x + 1.0);
            let mut width = words.fold(0.0, f32::max).ceil();
            let whole = head_text(ui, h.text).size().x + 1.0;
            loop {
                let g = head_in(ui, h.text, width);
                if g.rows.len() <= 2 || width >= whole {
                    return g;
                }
                width += 6.0;
            }
        };
        let heads: Vec<_> = heads.iter().map(head).collect();
        let cells: Vec<Vec<_>> = rows
            .iter()
            .map(|r| {
                let of = |c: &Cell<'_>| {
                    let color = match c.good {
                        Some(true) => i.positive,
                        Some(false) => i.danger,
                        None => i.text,
                    };
                    let text = if c.text.is_empty() { NONE } else { c.text };
                    let font = figure(ui, sans_medium(sized(ui, size::SMALL)));
                    (
                        ui.painter().layout_no_wrap(text.to_owned(), font, color),
                        color,
                    )
                };
                r.cells.iter().map(of).collect()
            })
            .collect();
        let widths: Vec<f32> = (0..heads.len())
            .map(|k| {
                cells
                    .iter()
                    .map(|r: &Vec<(Arc<Galley>, Color32)>| r[k].0.size().x)
                    .fold(heads[k].size().x, f32::max)
                    .ceil()
            })
            .collect();
        // Closer together where that keeps them in one table.
        let room = ui.available_width() - sized(ui, NAME_MIN) - space::XS;
        let taken = |gap: f32| widths.iter().map(|w| w + gap).sum::<f32>();
        let close = widths.len() <= together && taken(space::MD) > room;
        Self {
            heads,
            cells,
            widths,
            gap: if close { space::SM } else { space::MD },
            together,
        }
    }

    /// Which columns stand together: as many as leave the names their room, and those under one head
    /// not apart unless they do not fit by themselves.
    fn bands(&self, ui: &Ui, heads: &[Head<'_>]) -> Vec<std::ops::Range<usize>> {
        let whole = ui.available_width();
        let room = whole - sized(ui, NAME_MIN).max(whole * 0.25) - space::XS;
        let most = if heads.len() > self.together {
            APART
        } else {
            self.together
        };
        let full = |r: std::ops::Range<usize>| {
            r.len() > most || self.widths[r].iter().map(|w| w + self.gap).sum::<f32>() > room
        };
        let mut out: Vec<std::ops::Range<usize>> = Vec::new();
        let mut from = 0;
        for run in runs(heads, 0..heads.len()) {
            if run.start > from && full(from..run.end) {
                out.push(from..run.start);
                from = run.start;
            }
            for k in run.clone() {
                if k > from && full(from..k + 1) {
                    out.push(from..k);
                    from = k;
                }
            }
        }
        if from < heads.len() || out.is_empty() {
            out.push(from..heads.len());
        }
        out
    }

    fn band(
        &self,
        ui: &mut Ui,
        (heads, note): (&[Head<'_>], &str),
        rows: &[CompareRow<'_>],
        band: std::ops::Range<usize>,
        clicks: bool,
        out: &mut Rows,
    ) {
        /// The ring that says a row is one of a choice.
        const RING: f32 = 5.0;
        let i = ink(ui);
        let whole = ui.available_width();
        let marked = clicks || rows.iter().any(|r| r.needs.is_some());
        let mark_w = if marked { 2.0 * RING + space::SM } else { 0.0 };
        let taken = |r: std::ops::Range<usize>| -> f32 {
            self.widths[r].iter().map(|w| w + self.gap).sum()
        };
        let label_w = (whole - taken(band.clone()) - space::XS).max(whole * 0.25) - mark_w;
        let place = |rect: Rect, k: usize| rect.right() - space::XS - taken(k + 1..band.end);
        // Who asks for the row and what it waits for are said once, and the choice is made there.
        let first = band.start == 0;
        let laid: Vec<Laid> = rows
            .iter()
            .map(|r| Laid::of(ui, r, first, label_w - space::XS))
            .collect();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let shared = band.clone().any(|k| !heads[k].over.is_empty());
            let line_h = head_text(ui, "A").size().y + space::XS;
            let text_h = band
                .clone()
                .map(|k| self.heads[k].size().y)
                .fold(0.0, f32::max);
            let note = (!note.is_empty()).then(|| {
                let font = sans(sized(ui, size::SMALL));
                (ui.painter()).layout(note.to_owned(), font, i.text_muted, whole)
            });
            let note_h = note.as_ref().map_or(0.0, |g| g.size().y + space::XS);
            let head_h = note_h + if shared { line_h } else { 0.0 } + text_h + space::XS;
            let (head, _) = ui.allocate_exact_size(vec2(whole, head_h), Sense::hover());
            let scope = ui.scope_id().with(("compare", band.start));
            // The heads stay in view until the last row has gone under them.
            let clip = ui.clip_rect();
            let bottom = head.bottom() + laid.iter().map(|l| l.h).sum::<f32>();
            let top = clip.top();
            let held = top > 0.0 && head.top() < top && bottom > top;
            let down = top.min(bottom - head_h) - head.top();
            let head = head.translate(vec2(0.0, if held { down.max(0.0) } else { 0.0 }));
            if top > 0.0 && bottom > top {
                crate::dossier::hold(ui, head.top());
            }
            if held {
                ui.set_clip_rect(clip.with_min_y(top.max(head.bottom())));
            }
            for (n, ((r, cells), row)) in rows.iter().zip(&self.cells).zip(laid).enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(whole, row.h), sense(clicks));
                if r.picked || (clicks && (response.hovered() || response.has_focus())) {
                    let fill = if r.picked { i.accent_soft } else { i.hover };
                    ui.painter().rect_filled(rect, radius::ROW, fill);
                }
                let c = pos2(rect.left() + space::XS + RING, rect.center().y);
                if first && r.needs.is_some() {
                    padlock(ui, c + vec2(1.0, 0.0), i.text_muted);
                } else if first && clicks {
                    ui.painter()
                        .circle_stroke(c, RING, Stroke::new(1.2, i.text_muted));
                    if r.picked {
                        ui.painter().circle_filled(c, RING - 2.5, i.text);
                    }
                }
                let x = rect.left() + space::XS + mark_w;
                let mut y = rect.center().y - row.text_h() / 2.0;
                let mut under = |g: &Arc<Galley>| {
                    let at = pos2(x, y);
                    y += g.size().y;
                    at
                };
                let at = under(&row.label);
                ui.painter().galley(at, row.label, i.text);
                if let Some(seal) = row.seal {
                    let at = under(&seal);
                    ui.painter().galley(at, seal, i.accent);
                }
                if let Some(asked) = row.asked {
                    let at = under(&asked);
                    let c = at + vec2(PENNANT / 2.0, asked.size().y / 2.0);
                    crate::areas::pennant(ui, c, i.accent);
                    let at = at + vec2(PENNANT + space::XS, 0.0);
                    ui.painter().galley(at, asked, i.accent);
                }
                let link = row.link.map(|g| (under(&g), g));
                for k in band.clone() {
                    let (g, color) = &cells[k];
                    let at = pos2(
                        place(rect, k) - g.size().x,
                        rect.center().y - g.size().y / 2.0,
                    );
                    ui.painter().galley(at, g.clone(), *color);
                }
                let said: Vec<&str> = [r.seal]
                    .into_iter()
                    .chain([r.asked, r.needs].map(|t| t.filter(|_| first)))
                    .flatten()
                    .chain(band.clone().map(|k| cells[k].0.text()))
                    .collect();
                let said = said.join(", ");
                let role = if clicks {
                    egui::Role::Button
                } else {
                    egui::Role::Label
                };
                // The row goes on under the first table: its name comes with what is new.
                let name = if first {
                    r.label.to_owned()
                } else {
                    format!("{}: {said}", r.label)
                };
                response.widget_info(|| {
                    let mut info = egui::WidgetInfo::selected(role, true, r.picked, &name);
                    info.current_text_value = Some(said.clone());
                    info
                });
                let mut response = response;
                if clicks {
                    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                }
                if !r.tip.is_empty() {
                    response = response.on_hover_text(tooltip_text(r.tip));
                }
                if response.clicked() {
                    out.pressed = Some(n);
                }
                if let (Some((at, g)), Some(words)) = (link, r.needs) {
                    let area = Rect::from_min_size(at, g.size());
                    // After the row, so the press on the words is theirs.
                    let link = ui
                        .interact(area, scope.with(("needs", n)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, words));
                    ui.painter().galley(area.min, g, i.text);
                    let lit = link.hovered() || link.has_focus();
                    let line = Stroke::new(if lit { 2.0 } else { 1.0 }, i.text);
                    ui.painter().hline(area.x_range(), area.bottom(), line);
                    if link.clicked() {
                        out.link = Some(n);
                    }
                }
                if first {
                    out.rects.push((n, rect));
                }
            }
            ui.set_clip_rect(clip);
            if let Some(note) = note {
                let said = Rect::from_min_size(head.min, note.size());
                let words = note.text().to_owned();
                (ui.interact(said, scope.with("note"), Sense::hover()))
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
                ui.painter().galley(head.min, note, i.text_muted);
            }
            let head = head.with_min_y(head.top() + note_h);
            self.head(ui, heads, band.clone(), head, line_h, &place, scope);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn head(
        &self,
        ui: &Ui,
        heads: &[Head<'_>],
        band: std::ops::Range<usize>,
        rect: Rect,
        line_h: f32,
        place: &dyn Fn(Rect, usize) -> f32,
        scope: egui::Id,
    ) {
        let i = ink(ui);
        for run in runs(heads, band.clone()) {
            let over = heads[run.start].over;
            if over.is_empty() {
                continue;
            }
            let left = place(rect, run.start) - self.widths[run.start];
            let right = place(rect, run.end - 1);
            let g = head_text(ui, over);
            // Over the middle of its columns, or from their end where it is the wider.
            let slack = (right - left - g.size().x).max(0.0);
            let x = right - g.size().x - slack / 2.0;
            ui.painter().galley(pos2(x, rect.top()), g, i.text_muted);
            ui.painter().hline(
                left..=right,
                rect.top() + line_h - space::XXS,
                Stroke::new(1.0, i.border),
            );
        }
        let end = band.end;
        for k in band {
            let h = &self.heads[k];
            // Right-aligned text hangs from its right end; the heads stand on the line.
            let at = pos2(place(rect, k), rect.bottom() - space::XS - h.size().y);
            ui.painter().galley(at, h.clone(), i.text_muted);
            if !heads[k].tip.is_empty() {
                let area =
                    Rect::from_x_y_ranges(at.x - self.widths[k]..=at.x, rect.top()..=rect.bottom());
                let head = ui.interact(area, scope.with(k), Sense::hover());
                head.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, heads[k].tip)
                });
                // Over the head: under it, it would cover the figures it speaks of.
                // That of the last column keeps off the corner of the window, where its ✕ is.
                let by = area.translate(vec2(if k + 1 == end { -CORNER } else { 0.0 }, 0.0));
                let mut tip = egui::Tooltip::for_enabled(&head);
                tip.popup = (tip.popup)
                    .anchor(by)
                    .align(egui::RectAlign::TOP_END)
                    .align_alternatives(&[egui::RectAlign::TOP, egui::RectAlign::TOP_START]);
                tip.show(|ui| {
                    ui.set_max_width(ui.spacing().tooltip_width);
                    ui.label(tooltip_text(heads[k].tip));
                });
            }
        }
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, i.border));
    }
}

/// How far from the end of a table the tip of its last head ends.
const CORNER: f32 = 28.0;
/// The width of the pennant before who asks for a row.
const PENNANT: f32 = 8.0;

/// The words of a row of [`compare`], laid out under each other.
struct Laid {
    label: Arc<Galley>,
    seal: Option<Arc<Galley>>,
    asked: Option<Arc<Galley>>,
    link: Option<Arc<Galley>>,
    h: f32,
}

impl Laid {
    fn of(ui: &Ui, r: &CompareRow<'_>, first: bool, width: f32) -> Self {
        let i = ink(ui);
        let put = |text: &str, font, color, width| {
            ui.painter().layout(text.to_owned(), font, color, width)
        };
        let small = sized(ui, size::SMALL);
        let mut out = Self {
            label: put(r.label, sans(sized(ui, size::BODY)), i.text, width),
            seal: r
                .seal
                .map(|s| put(s, sans_semibold(small), i.accent, width)),
            asked: r.asked.filter(|_| first).map(|s| {
                let room = width - PENNANT - space::XS;
                put(s, sans_medium(small), i.accent, room)
            }),
            link: r
                .needs
                .filter(|_| first)
                .map(|s| put(s, sans_medium(small), i.text, width)),
            h: 0.0,
        };
        let line = head_text(ui, "A").size().y;
        // The line of the seal is kept where there is none.
        let kept = if out.seal.is_none() { line } else { 0.0 };
        let least = row_height(ui, ROW_H) - space::XS;
        out.h = (out.text_h() + kept).max(least) + space::XS;
        out
    }

    fn text_h(&self) -> f32 {
        let under = [&self.seal, &self.asked, &self.link];
        let under = under.into_iter().flatten().map(|g| g.size().y);
        self.label.size().y + under.sum::<f32>()
    }
}

/// A closed padlock around `c`, 15 px tall.
pub(crate) fn padlock(ui: &Ui, c: Pos2, color: Color32) {
    let body = Rect::from_center_size(c + vec2(0.0, 3.25), vec2(12.0, 8.5));
    ui.painter().rect_filled(body, 1.0, color);
    let shackle = [
        vec2(-3.6, -1.0),
        vec2(-3.6, -4.0),
        vec2(-2.2, -6.1),
        vec2(0.0, -6.8),
        vec2(2.2, -6.1),
        vec2(3.6, -4.0),
        vec2(3.6, -1.0),
    ];
    let shackle = shackle.map(|d| c + d).to_vec();
    ui.painter()
        .add(egui::Shape::line(shackle, Stroke::new(1.6, color)));
}

/// The columns of `within` side by side under the same head, or each by itself.
fn runs(heads: &[Head<'_>], within: std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for k in within {
        match out.last_mut() {
            Some(r) if !heads[k].over.is_empty() && heads[r.start].over == heads[k].over => {
                r.end = k + 1;
            }
            _ => out.push(k..k + 1),
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Show and hide

/// The line that opens and closes a part, as it was drawn this frame.
#[derive(Clone, Copy, Debug)]
pub struct Fold {
    pub open: bool,
    pub rect: Rect,
    memory: egui::Id,
}

impl Fold {
    /// Opens or closes it from a key.
    pub fn toggle(&mut self, ctx: &egui::Context) {
        self.open = !self.open;
        ctx.data_mut(|d| d.insert_temp(self.memory, self.open));
    }
}

/// Opens the part `path` of [`collapse`], for a link that leads into it.
pub fn open_fold(ctx: &egui::Context, path: &str) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("fold", path)), true));
}

/// A part that stays folded until asked for (C3, C4, C5): its title opens and closes it. `path` is
/// its stable id. The caller draws the part while [`Fold::open`].
pub fn collapse(ui: &mut Ui, path: &str, title: &str) -> Fold {
    let memory = egui::Id::unique(("fold", path));
    let open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(memory))
        .unwrap_or(false);
    let tint = ink(ui).accent;
    let (clicked, rect) = ui
        .horizontal(|ui| {
            let (rect, arrow) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::click());
            crate::icons::fold_mark(ui.painter(), rect.center(), open, tint);
            let label = ui
                .add(
                    egui::Label::new(
                        RichText::new(title)
                            .font(sans_semibold(sized(ui, size::SMALL)))
                            .color(tint),
                    )
                    .sense(Sense::click())
                    .selectable(false),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            (
                arrow.clicked() || label.clicked(),
                arrow.rect.union(label.rect),
            )
        })
        .inner;
    let mut fold = Fold { open, rect, memory };
    if clicked {
        fold.toggle(ui.ctx());
    }
    fold
}

/// A number of [`numbers`]: an icon and its value, which leads to what is behind it.
#[derive(Clone, Debug)]
pub struct Number {
    pub icon: Icon,
    pub value: String,
    /// Something behind it is short of its limit: the mark before the value. The tip says what.
    pub alarm: bool,
    /// The value itself is short, and takes the ink of an alarm.
    pub value_short: bool,
    /// What a reader hears, with the name that is not written.
    pub said: String,
    pub tip: String,
}

/// Height of [`numbers`], its rule included, and the side of an icon in it.
pub const NUMBERS_H: f32 = 28.0;
const NUMBER_ICON: f32 = 16.0;

/// Numbers in one low line over a rule, never two: where they do not fit the letters get smaller,
/// and then the values are cut. Each is a button; the responses are in the order of `list`.
pub fn numbers(ui: &mut Ui, id: &str, list: &[Number]) -> Vec<Response> {
    let i = ink(ui);
    let whole = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(whole, NUMBERS_H), Sense::hover());
    let rule = Stroke::new(1.0, i.border);
    ui.painter().hline(area.x_range(), area.bottom(), rule);
    let mark = |n: &Number| if n.alarm { size::BODY + space::XS } else { 0.0 };
    let asked = |font: &egui::FontId| -> Vec<f32> {
        let of = |n: &Number| {
            let value = (ui.painter()).layout_no_wrap(n.value.clone(), font.clone(), i.text);
            space::XS + NUMBER_ICON + space::XS + mark(n) + value.size().x + space::SM
        };
        list.iter().map(of).collect()
    };
    let mut font = figure(ui, sans_semibold(size::BODY));
    let mut wide = asked(&font);
    if wide.iter().sum::<f32>() > whole {
        font = sans_semibold(size::SMALL);
        wide = asked(&font);
    }
    let sum: f32 = wide.iter().sum();
    let free = (whole - sum).max(0.0) / list.len().max(1) as f32;
    let scale = (whole / sum.max(1.0)).min(1.0);
    let mut x = area.left();
    let mut out = Vec::with_capacity(list.len());
    for (k, (n, wide)) in list.iter().zip(&wide).enumerate() {
        let cell = vec2(wide * scale + free, NUMBERS_H - 2.0);
        let cell = Rect::from_min_size(pos2(x, area.top()), cell);
        x += cell.width();
        let response = ui.interact(cell, ui.scope_id().with((id, k)), Sense::click());
        if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(cell, 0.0, i.hover);
        }
        let middle = cell.center().y;
        let square = |left: f32, side: f32| {
            Rect::from_center_size(pos2(left + side / 2.0, middle), vec2(side, side))
        };
        let mut at = cell.left() + space::XS;
        crate::paint_icon(ui, n.icon, square(at, NUMBER_ICON), i.text_muted);
        at += NUMBER_ICON + space::XS;
        let tint = if n.value_short { i.danger } else { i.text };
        if n.alarm {
            crate::paint_icon(ui, Icon::Alert, square(at, size::BODY), i.danger);
            at += size::BODY + space::XS;
        }
        let value = line(ui, &n.value, font.clone(), tint, cell.right() - at);
        let y = middle - value.size().y / 2.0;
        ui.painter().galley(pos2(at, y), value, tint);
        out.push(told(response, true, n.said.clone(), &n.tip));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn the_arrow_points_where_the_number_went() {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(8.0, 8.0));
        let (up, down) = (change_shape(r, true), change_shape(r, false));
        assert!(up[0].y < up[1].y && up[1].y == up[2].y);
        assert!(down[2].y > down[0].y && down[0].y == down[1].y);
        assert!(up.iter().chain(&down).all(|p| r.contains(*p)));
    }
    use egui::{RawInput, Shape};

    #[test]
    fn a_steady_number_keeps_its_height_whatever_the_date() {
        let ctx = context();
        let days = [
            "9 de jun. de 1925",
            "10 de jun. de 1925",
            "28 de maio de 1925",
        ];
        let captions = days.map(|d| format!("Semana fechada em {d}"));
        let mut jumps = 0;
        for width in 440..900 {
            let height = |k: usize, steady: bool| {
                let (area, ..) = drawn(&ctx, width as f32, |ui| {
                    let first = Stat::new(&captions[k], "+US$ 19 mi");
                    let first = if steady {
                        first.steady(&captions)
                    } else {
                        first
                    };
                    let rest = Stat::new("Juros", "−US$ 38 mi");
                    summary(ui, &[first, rest, rest, rest]);
                });
                area.height()
            };
            jumps += usize::from(height(0, false) != height(1, false));
            let kept = [0, 1, 2].map(|k| height(k, true));
            assert!(
                kept.iter().all(|h| (h - kept[0]).abs() < 0.1),
                "{width}: {kept:?}"
            );
        }
        assert!(
            jumps > 0,
            "no width where the date alone moves what is under it"
        );
    }

    pub(crate) fn context() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx
    }

    /// What `add` draws in `width`: its area, and each text with its place.
    pub(crate) fn drawn(
        ctx: &egui::Context,
        width: f32,
        mut add: impl FnMut(&mut Ui),
    ) -> (Rect, Vec<(String, Rect)>, Vec<egui::epaint::ClippedShape>) {
        let mut area = Rect::NOTHING;
        let mut shapes = Vec::new();
        // The fonts settle in the first frame.
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))),
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| {
                ui.set_max_width(width);
                area = ui.scope(|ui| add(ui)).response.rect;
            });
            frame.textures_delta.clear();
            shapes = frame.shapes;
        }
        let texts = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    // Right-aligned text hangs to the left of its place.
                    t.galley.rect.translate(t.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect();
        (area, texts, shapes)
    }

    /// Every text within `width` and clear of the others, narrow and wide.
    pub(crate) fn sound(case: &str, mut add: impl FnMut(&mut Ui)) {
        let ctx = context();
        for width in [260.0, 420.0, 900.0] {
            let (area, texts, _) = drawn(&ctx, width, &mut add);
            assert!(!texts.is_empty(), "{case} in {width}: nothing written");
            assert!(area.width() <= width + 0.5, "{case} in {width}: {area:?}");
            for (k, (a, at)) in texts.iter().enumerate() {
                assert!(
                    area.expand(1.0).contains_rect(*at),
                    "{case} in {width}: {a} at {at:?} out of {area:?}"
                );
                for (b, other) in &texts[k + 1..] {
                    assert!(
                        !at.shrink(0.6).intersects(*other),
                        "{case} in {width}: {a} over {b}"
                    );
                }
            }
        }
    }

    pub(crate) fn written(texts: &[(String, Rect)], text: &str) -> usize {
        texts.iter().filter(|t| t.0 == text).count()
    }

    fn bars() -> Vec<Bar<'static>> {
        [
            ("Trabalhadores rurais", "3,1 mi", 3.1),
            ("Operários", "9,4 mi", 9.4),
            ("Funcionários de escritório e comerciários", "2,2 mi", 2.2),
            ("Soldados", "0,3 mi", 0.3),
        ]
        .map(|(label, value, v)| Bar {
            label,
            value,
            amount: Some(v),
            ..Default::default()
        })
        .to_vec()
    }

    #[test]
    fn a_stat_fits_with_its_seal_and_opens() {
        sound("stat", |ui| {
            Stat::new("População", "45,1 milhões")
                .detail("+0,4 % ao ano")
                .tip("Do censo")
                .seal("Estimado", "Sem censo no ano")
                .opens()
                .show(ui);
        });
    }

    #[test]
    fn a_summary_never_leaves_a_number_alone() {
        let ctx = context();
        for (width, rows) in [(900.0, 1), (420.0, 2), (260.0, 2)] {
            let (_, texts, _) = drawn(&ctx, width, |ui| {
                let s = ["1", "2", "3", "4"].map(|v| Stat::new("Rótulo", v));
                summary(ui, &s);
            });
            let mut tops: Vec<i32> = texts
                .iter()
                .filter(|t| t.0.len() == 1)
                .map(|t| t.1.top() as i32)
                .collect();
            assert_eq!(tops.len(), 4);
            tops.dedup();
            assert_eq!(tops.len(), rows, "in {width}");
        }
    }

    #[test]
    fn dots_keep_to_their_axis_and_a_link_opens_a_part() {
        let items = [("Operários", "2,31", 2.31), ("Camponeses", "3,04", 3.04)];
        let items = items.map(|(label, value, amount)| Dot {
            label,
            value,
            amount,
            tip: "",
        });
        sound("dots", |ui| dots(ui, &items, Some(("média", 2.9))));
        sound("one dot", |ui| dots(ui, &items[..1], None));
        let ctx = context();
        open_fold(&ctx, "there");
        let mut open = false;
        drawn(&ctx, 300.0, |ui| open = collapse(ui, "there", "Taxas").open);
        assert!(open);
    }

    #[test]
    fn a_seal_is_written_and_told() {
        sound("seal", |ui| {
            seal(ui, "Dados iniciais", "Herdado de 1925");
        });
    }

    /// The bar is as long as the share, and a share nobody knows draws no track.
    #[test]
    fn a_meter_has_a_ceiling_and_no_bar_for_the_unknown() {
        sound("meter", |ui| {
            meter(ui, "Alfabetização", "62 %", Some(0.62), "");
        });
        let ctx = context();
        let count = |share| {
            let (_, _, shapes) = drawn(&ctx, 300.0, |ui| {
                meter(ui, "Alfabetização", NONE, share, "");
            });
            shapes
                .iter()
                .filter(|c| matches!(c.shape, Shape::Rect(_) | Shape::Mesh(_)))
                .count()
        };
        assert_eq!(count(Some(1.7)), 2);
        assert_eq!(count(None), 0);
    }

    #[test]
    fn a_threshold_says_what_is_missing_within_the_bar() {
        for goal in [0.0, 650.0, 1000.0] {
            sound("threshold", |ui| {
                Threshold {
                    label: "Prontidão",
                    value: "265 de 1.000",
                    now: 265.0,
                    goal,
                    full: 1000.0,
                    missing: "faltam 385 para a 3ª geração",
                    tip: "",
                }
                .show(ui);
            });
        }
    }

    #[test]
    fn a_share_bar_writes_each_part_once() {
        let parts = [
            ("0 a 14", "24 %", 24.0),
            ("15 a 64", "69 %", 69.0),
            ("65 ou mais", "7 %", 7.0),
        ]
        .map(|(label, value, amount)| Part {
            label,
            value,
            amount,
            tip: "",
        });
        sound("share bar", |ui| share_bar(ui, &parts));
        let (_, texts, _) = drawn(&context(), 420.0, |ui| share_bar(ui, &parts));
        for p in parts {
            assert_eq!(written(&texts, p.value), 1);
        }
    }

    #[test]
    fn ranked_bars_go_from_the_largest_and_the_unknown_last() {
        let mut b = bars();
        b.push(Bar {
            label: "Sem dado",
            value: NONE,
            ..Default::default()
        });
        assert_eq!(ranked(&b), [1, 0, 2, 3, 4]);
        sound("ranked", |ui| {
            RankedBars::new("t", &b).show(ui);
        });
        // With a ceiling each, by what is lacking.
        for (b, room) in b.iter_mut().zip([4.0, 9.5, 9.0, 0.3, 1.0]) {
            b.room = Some(room);
        }
        assert_eq!(ranked(&b)[..4], [2, 0, 1, 3]);
    }

    /// The rest is one line that opens; it never hides a single row.
    #[test]
    fn the_rest_of_a_list_opens() {
        let b = bars();
        let ctx = context();
        let write = |rest: &[usize]| ("Outras".to_owned(), rest.len().to_string());
        let mut rows = Rows::default();
        drawn(&ctx, 420.0, |ui| {
            rows = RankedBars::new("t", &b).rest(2, &write).show(ui);
        });
        assert_eq!(rows.rects.len(), 2);
        rows.rest.expect("a rest").toggle(&ctx);
        drawn(&ctx, 420.0, |ui| {
            rows = RankedBars::new("t", &b).rest(2, &write).show(ui);
        });
        assert_eq!(rows.rects.len(), 4);
        drawn(&ctx, 420.0, |ui| {
            rows = RankedBars::new("t", &b).rest(3, &write).show(ui);
        });
        assert!(rows.rest.is_none() && rows.rects.len() == 4);
    }

    #[test]
    fn equal_values_are_one_line() {
        let mut b = bars();
        for b in &mut b {
            b.value = "6,50";
        }
        let (_, texts, _) = drawn(&context(), 420.0, |ui| {
            let rows = RankedBars::new("t", &b).all("Todas as classes").show(ui);
            assert!(rows.rects.is_empty());
        });
        assert_eq!(texts.len(), 2);
        assert_eq!(written(&texts, "6,50"), 1);
    }

    /// Values on both sides share one zero.
    #[test]
    fn the_zero_is_one_for_all_the_rows() {
        let mut b = bars();
        b[0].amount = Some(-3.0);
        let ctx = context();
        drawn(&ctx, 420.0, |ui| {
            let s = Scale::of(ui, &b, None);
            assert_eq!((s.lo, s.hi), (-3.0, 9.4));
        });
        sound("diverging", |ui| {
            RankedBars::new("t", &b).show(ui);
        });
    }

    #[test]
    fn bands_keep_their_order_and_write_each_total_once() {
        let labels: Vec<String> = (0..17)
            .map(|k| format!("{}–{}", k * 5, k * 5 + 4))
            .collect();
        let bands: Vec<Band<'_>> = labels
            .iter()
            .enumerate()
            .map(|(k, label)| Band {
                label,
                amount: 20.0 - k as f64,
                tip: "",
                group: usize::from(k > 2) + usize::from(k > 12),
                picked: false,
            })
            .collect();
        let groups = [
            ("Crianças", "24 %"),
            ("Idade ativa", "69 %"),
            ("Idosos", "7 %"),
        ]
        .map(|(label, value)| Group { label, value });
        let before = vec![15.0; 17];
        let show = |ui: &mut Ui, upward| {
            Bands {
                bands: &bands,
                groups: &groups,
                outline: Some(&before),
                upward,
                clicks: true,
            }
            .show(ui);
        };
        sound("bands", |ui| show(ui, true));
        let (_, texts, _) = drawn(&context(), 420.0, |ui| show(ui, true));
        let y = |t: &str| texts.iter().find(|x| x.0 == t).expect(t).1.top();
        assert!(y("0–4") > y("5–9") && y("5–9") > y("80–84"));
        assert!(y("Crianças") > y("Idosos"));
        for g in groups {
            assert_eq!(written(&texts, g.value), 1);
        }
    }

    #[test]
    fn a_comparison_keeps_its_columns_and_a_dash_for_what_is_missing() {
        let rows = |cells: &'static [Cell<'static>], label, seal| CompareRow {
            label,
            cells,
            seal,
            asked: None,
            needs: None,
            picked: false,
            tip: "",
        };
        const NOW: &[Cell<'_>] = &[
            Cell {
                text: "Sem modificador",
                good: None,
            },
            Cell {
                text: "",
                good: None,
            },
        ];
        const THEN: &[Cell<'_>] = &[
            Cell {
                text: "× 0,6",
                good: Some(false),
            },
            Cell {
                text: "+12",
                good: Some(true),
            },
        ];
        let table = [
            rows(
                NOW,
                "Voto censitário para homens com renda",
                Some("Em vigor"),
            ),
            rows(THEN, "Sufrágio universal", None),
        ];
        sound("compare", |ui| {
            compare(ui, &["Natalidade".into(), "Apoio".into()], &table, true);
        });
        let (_, texts, _) = drawn(&context(), 420.0, |ui| {
            compare(ui, &["Natalidade".into(), "Apoio".into()], &table, true);
        });
        let right = |t: &str| texts.iter().find(|x| x.0 == t).expect(t).1.right();
        assert!((right("× 0,6") - right("Sem modificador")).abs() < 0.5);
        assert!((right(NONE) - right("+12")).abs() < 0.5);
    }

    #[test]
    fn a_row_that_waits_for_something_says_what_and_leads_there() {
        const WAITS: &str = "Pede a pesquisa X";
        fn rows_of(ui: &mut Ui, waits: &str) -> Rows {
            let row = |label, needs| CompareRow {
                label,
                cells: &[],
                seal: None,
                asked: None,
                needs,
                picked: false,
                tip: "",
            };
            compare(
                ui,
                &[],
                &[row("Aberta", None), row("Presa", Some(waits))],
                true,
            )
        }
        let mut last = Rows::default();
        let mut table = |ui: &mut Ui| last = rows_of(ui, WAITS);
        sound("waits", &mut table);
        let ctx = context();
        let (_, texts, _) = drawn(&ctx, 320.0, &mut table);
        assert_eq!(written(&texts, WAITS), 1);
        let at = |t: &str| texts.iter().find(|x| x.0 == t).expect("written").1;
        assert!(at(WAITS).top() >= at("Presa").bottom() - 0.5);
        assert!((at(WAITS).left() - at("Aberta").left()).abs() < 0.5);
        assert_eq!((last.pressed, last.link), (None, None));

        // A press on the words is theirs; one on the name is the row's.
        for (words, pressed, link) in [(WAITS, None, Some(1)), ("Presa", Some(1), None)] {
            let pos = at(words).center();
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let mut done = Rows::default();
            for event in [egui::Event::PointerMoved(pos), button(true), button(false)] {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 900.0))),
                    events: vec![event],
                    ..Default::default()
                };
                let _ = ctx.run_ui(input, |ui| {
                    ui.set_max_width(320.0);
                    done = ui.scope(|ui| rows_of(ui, WAITS)).inner;
                });
            }
            assert_eq!((done.pressed, done.link), (pressed, link), "{words}");
        }
    }

    #[test]
    fn columns_that_do_not_fit_go_on_below() {
        const HEADS: [&str; 6] = ["Um", "Dois", "Três", "Quatro", "Cinco", "Seis"];
        let table = |ui: &mut Ui| {
            let heads = HEADS.map(|text| Head {
                over: if text == "Um" { "" } else { "Família" },
                text,
                tip: "",
            });
            let cells = ["1 %", "2 %", "3 %", "4 %", "5 %", "6 %"].map(Cell::from);
            let rows = ["Mercado regulado", "Economia mista"].map(|label| CompareRow {
                label,
                cells: &cells,
                seal: None,
                asked: None,
                needs: None,
                picked: false,
                tip: "",
            });
            compare(ui, &heads, &rows, true);
        };
        sound("wide table", table);
        let ctx = context();
        for width in [260.0, 420.0, 900.0] {
            let (_, texts, _) = drawn(&ctx, width, table);
            for head in HEADS {
                assert_eq!(written(&texts, head), 1, "{head} in {width}");
            }
        }
    }

    #[test]
    fn the_sides_name_every_part_at_its_end() {
        let ctx = context();
        for amounts in [[60.0, 0.0, 40.0], [0.0, 0.0, 100.0]] {
            let (_, texts, _) = drawn(&ctx, 320.0, |ui| {
                let part = |label, amount| Part {
                    label,
                    value: "9 %",
                    amount,
                    tip: "",
                };
                sides(
                    ui,
                    &[
                        part("perdem", amounts[0]),
                        part("indiferentes", amounts[1]),
                        part("ganham", amounts[2]),
                    ],
                );
            });
            let x = |name: &str| texts.iter().find(|t| t.0 == name).expect("named").1.left();
            assert!(x("perdem") < x("indiferentes") && x("indiferentes") < x("ganham"));
        }
    }

    #[test]
    fn a_fold_keeps_what_the_player_left() {
        let ctx = context();
        let mut fold = None;
        let mut look = || {
            drawn(&ctx, 300.0, |ui| {
                fold = Some(collapse(ui, "x", "Ver números"))
            });
            fold.expect("a fold")
        };
        let mut f = look();
        assert!(!f.open);
        f.toggle(&ctx);
        assert!(look().open);
    }

    #[test]
    fn the_numbers_keep_to_one_line() {
        let list: Vec<Number> = [
            "261.965",
            "279.419",
            "99 %",
            "—",
            "US$ 3,9 bi",
            "2,9 % do PIB",
        ]
        .map(|v| Number {
            icon: Icon::Shield,
            value: v.into(),
            alarm: v == "99 %",
            value_short: false,
            said: v.into(),
            tip: String::new(),
        })
        .into();
        for width in [980.0, 760.0, 400.0] {
            let show = |ui: &mut Ui| {
                assert_eq!(numbers(ui, "t", &list).len(), list.len());
            };
            let (area, texts, _) = drawn(&context(), width, show);
            assert!(area.height() <= NUMBERS_H + 0.5, "{width}: two lines");
            assert!(area.width() <= width + 0.5);
            if width > 700.0 {
                assert_eq!(written(&texts, "2,9 % do PIB"), 1, "{width}: cut");
            }
        }
    }

    /// An average that is good keeps the common ink beside the mark of what is short behind it.
    #[test]
    fn an_alarm_reddens_the_mark_and_not_a_good_value() {
        // Where the value starts, and whether it is in the ink of an alarm.
        let of = |alarm: bool, value_short: bool| {
            let list = [Number {
                icon: Icon::Shield,
                value: "99 %".into(),
                alarm,
                value_short,
                said: String::new(),
                tip: String::new(),
            }];
            let mut danger = Color32::PLACEHOLDER;
            let (_, _, shapes) = drawn(&context(), 400.0, |ui| {
                danger = ink(ui).danger;
                numbers(ui, "t", &list);
            });
            let value = shapes.iter().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == "99 %" => Some(t),
                _ => None,
            });
            let value = value.expect("the value is drawn");
            let set = value.galley.job.sections[0].format.color;
            let tint = if set == Color32::PLACEHOLDER {
                value.fallback_color
            } else {
                set
            };
            (value.pos.x, tint == danger)
        };
        let (plain, red) = of(false, false);
        assert!(!red);
        let (marked, red) = of(true, false);
        assert!(marked > plain, "no room for the mark");
        assert!(!red, "a good value in the ink of an alarm");
        assert_eq!(of(true, true), (marked, true));
    }
}
