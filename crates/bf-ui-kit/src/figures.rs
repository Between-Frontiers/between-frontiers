//! Figures: the components that draw data. Which one goes with which data is in
//! `docs/design-rules.md`; the numbers of its rules (A1, B4…) are in the comments here.
//!
//! They draw what they are given, already written in the player's language: a missing value is
//! [`NONE`], never a zero. Exact numbers of a mark are under the pointer, not on every mark.

use std::sync::Arc;

use egui::{Color32, Galley, Rect, Response, RichText, Sense, Stroke, Ui, pos2, vec2};

use crate::components::{columns, noted, stat_block_label, stat_row, tooltip_text};
use crate::dossier::hatched_bar;
use crate::palette::SERIES;
use crate::surface::{figure, ink, on_paper};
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
fn line(ui: &Ui, text: &str, font: egui::FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    ui.painter().layout_job(job)
}

fn number(ui: &Ui, text: &str) -> Arc<Galley> {
    let font = figure(ui, sans_medium(size::SMALL));
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, ink(ui).text)
}

/// Says to a screen reader what a drawn row shows, and gives it its tip.
fn told(response: Response, clicks: bool, text: String, tip: &str) -> Response {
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

    /// The number leads to the window that explains it (C6).
    pub fn opens(mut self) -> Self {
        self.opens = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let under = ui.painter().add(egui::Shape::Noop);
        let drawn = ui.vertical(|ui| {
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
    pub tip: &'a str,
    pub picked: bool,
}

/// What the player did with a list of bars, and where its rows are, for the key tips.
#[derive(Default)]
pub struct Rows {
    /// The row pressed, by its place in what was given.
    pub pressed: Option<usize>,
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
    clicks: bool,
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
            clicks: false,
        }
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
        let order = ranked(self.bars);
        // One more row says more than a line that hides one.
        let cut = if order.len() > self.keep.saturating_add(1) && self.rest.is_some() {
            self.keep
        } else {
            order.len()
        };
        let scale = Scale::of(ui, self.bars);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for &k in &order[..cut] {
                self.row(ui, k, &scale, &mut out);
            }
            if let Some(write) = self.rest.filter(|_| cut < order.len()) {
                let (name, value) = write(&order[cut..]);
                let fold = collapse(ui, self.path, &format!("{name} · {value}"));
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
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), sense(self.clicks));
        let i = ink(ui);
        if b.picked || (self.clicks && (response.hovered() || response.has_focus())) {
            let fill = if b.picked { i.accent_soft } else { i.hover };
            ui.painter().rect_filled(rect, radius::ROW, fill);
        }
        let y = rect.center().y;
        let name = line(ui, b.label, sans(size::SMALL), i.text, scale.name);
        let cut = name.elided;
        let at = pos2(rect.left(), y - name.size().y / 2.0);
        ui.painter().galley(at, name, i.text);
        let value = number(ui, b.value);
        let at = pos2(rect.right() - value.size().x, y - value.size().y / 2.0);
        ui.painter().galley(at, value, i.text);
        let plot = Rect::from_x_y_ranges(
            rect.left() + scale.name + space::SM..=rect.right() - scale.value - space::SM,
            y - BAR_H / 2.0..=y + BAR_H / 2.0,
        );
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
            let end = x(v);
            let bar = Rect::from_x_y_ranges(zero.min(end)..=zero.max(end), plot.y_range());
            fill_bar(ui, bar, i.accent);
        }
        if scale.lo < 0.0 {
            let line = Stroke::new(1.0, i.border_strong);
            ui.painter().vline(zero, rect.y_range(), line);
        }
        let text = format!("{}: {}", b.label, b.value);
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
    value: f32,
    lo: f64,
    hi: f64,
}

impl Scale {
    fn of(ui: &Ui, bars: &[Bar<'_>]) -> Self {
        let widest = |f: &dyn Fn(&Bar<'_>) -> f32| bars.iter().map(f).fold(0.0, f32::max);
        let value = widest(&|b| number(ui, b.value).size().x).ceil();
        let name = widest(&|b| {
            line(
                ui,
                b.label,
                sans(size::SMALL),
                Color32::WHITE,
                f32::INFINITY,
            )
            .size()
            .x
        });
        let room = ui.available_width() - value - 2.0 * space::SM;
        // Names give way to the bars past half of the room.
        let name = name.ceil().min(room / 2.0).min(room - BAR_MIN).max(0.0);
        let ends = || bars.iter().flat_map(|b| [b.amount, b.room]).flatten();
        Self {
            name,
            value,
            lo: ends().fold(0.0, f64::min),
            hi: ends().fold(0.0, f64::max),
        }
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
    /// "In force", "Proposed".
    pub seal: Option<&'a str>,
    pub picked: bool,
    pub tip: &'a str,
}

/// Before against after, or what could be against what is in force (A10): the numbers in columns,
/// the difference with its sign. Returns the row pressed.
pub fn compare(
    ui: &mut Ui,
    heads: &[&str],
    rows: &[CompareRow<'_>],
    clicks: bool,
) -> Option<usize> {
    debug_assert!(rows.iter().all(|r| r.cells.len() == heads.len()));
    let i = ink(ui);
    let small = |ui: &Ui, t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), sans(size::CAPTION), i.text_muted)
    };
    let heads: Vec<_> = heads.iter().map(|h| small(ui, h)).collect();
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
                let font = figure(ui, sans_medium(size::SMALL));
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
    let numbers: f32 = widths.iter().map(|w| w + space::MD).sum();
    let whole = ui.available_width();
    let label_w = (whole - numbers - space::XS).max(whole * 0.25);
    let place = |rect: Rect, k: usize| {
        let after: f32 = widths[k + 1..].iter().map(|w| w + space::MD).sum();
        rect.right() - space::XS - after
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let head_h = heads.iter().map(|h| h.size().y).fold(0.0, f32::max) + space::XS;
        let (rect, _) = ui.allocate_exact_size(vec2(whole, head_h), Sense::hover());
        for (k, h) in heads.iter().enumerate() {
            let at = pos2(place(rect, k) - h.size().x, rect.top());
            ui.painter().galley(at, h.clone(), i.text_muted);
        }
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, i.border));
        let mut pressed = None;
        for (n, (r, cells)) in rows.iter().zip(&cells).enumerate() {
            let label = ui.painter().layout(
                r.label.to_owned(),
                sans(size::BODY),
                i.text,
                label_w - space::XS,
            );
            let mark = r.seal.map(|s| small(ui, s));
            let mark_h = mark.as_ref().map_or(0.0, |m| m.size().y);
            let h = (label.size().y + mark_h).max(ROW_H - space::XS) + space::XS;
            let (rect, response) = ui.allocate_exact_size(vec2(whole, h), sense(clicks));
            if r.picked || (clicks && (response.hovered() || response.has_focus())) {
                let fill = if r.picked { i.accent_soft } else { i.hover };
                ui.painter().rect_filled(rect, radius::ROW, fill);
            }
            let at = pos2(
                rect.left() + space::XS,
                rect.center().y - (label.size().y + mark_h) / 2.0,
            );
            let below = pos2(at.x, at.y + label.size().y);
            ui.painter().galley(at, label, i.text);
            if let Some(mark) = mark {
                ui.painter().galley(below, mark, i.text_muted);
            }
            for (k, (g, color)) in cells.iter().enumerate() {
                let at = pos2(
                    place(rect, k) - g.size().x,
                    rect.center().y - g.size().y / 2.0,
                );
                ui.painter().galley(at, g.clone(), *color);
            }
            let said: Vec<&str> = r
                .seal
                .into_iter()
                .chain(cells.iter().map(|c| c.0.text()))
                .collect();
            let text = format!("{}: {}", r.label, said.join(", "));
            if told(response, clicks, text, r.tip).clicked() {
                pressed = Some(n);
            }
        }
        pressed
    })
    .inner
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
            let c = rect.center();
            let tip = if open {
                [(-4.0, -2.0), (4.0, -2.0), (0.0, 3.0)]
            } else {
                [(-2.0, -4.0), (3.0, 0.0), (-2.0, 4.0)]
            };
            ui.painter().add(egui::Shape::convex_polygon(
                tip.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
                tint,
                Stroke::NONE,
            ));
            let label = ui
                .add(
                    egui::Label::new(
                        RichText::new(title)
                            .font(sans_semibold(size::SMALL))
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, Shape};

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx
    }

    /// What `add` draws in `width`: its area, and each text with its place.
    fn drawn(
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
                    Rect::from_min_size(t.pos, t.galley.size()),
                )),
                _ => None,
            })
            .collect();
        (area, texts, shapes)
    }

    /// Every text within `width` and clear of the others, narrow and wide.
    fn sound(case: &str, mut add: impl FnMut(&mut Ui)) {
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

    fn written(texts: &[(String, Rect)], text: &str) -> usize {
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
            let s = Scale::of(ui, &b);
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
            compare(ui, &["Natalidade", "Apoio"], &table, true);
        });
        let (_, texts, _) = drawn(&context(), 420.0, |ui| {
            compare(ui, &["Natalidade", "Apoio"], &table, true);
        });
        let right = |t: &str| texts.iter().find(|x| x.0 == t).expect(t).1.right();
        assert!((right("× 0,6") - right("Sem modificador")).abs() < 0.5);
        assert!((right(NONE) - right("+12")).abs() < 0.5);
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
}
