//! Politics on paper: engravings, the people who hold an office, and rows in two lines, for names
//! that must read whole in a narrow column.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Color32, Galley, ImageSource, Rect, Response, Sense, Stroke, StrokeKind, Ui, include_image,
    pos2, vec2,
};

use crate::components::tooltip_text;
use crate::dossier::pale_bar;
use crate::palette::SERIES;
use crate::surface::{figure, ink, one_line, sized};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{radius, size, space};

/// The drawings in line, in the ink of the sheet: they are not tinted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engraving {
    Westminster,
    Reichstag,
    /// A seat of government that is no building in particular.
    Parliament,
    /// Someone, without a face: nobody's portrait.
    Bust,
}

impl Engraving {
    fn source(self) -> ImageSource<'static> {
        match self {
            Self::Westminster => include_image!("../../../assets/engravings/westminster.svg"),
            Self::Reichstag => include_image!("../../../assets/engravings/reichstag.svg"),
            Self::Parliament => include_image!("../../../assets/engravings/parliament.svg"),
            Self::Bust => include_image!("../../../assets/engravings/bust.svg"),
        }
    }

    /// Height over width of the drawing.
    pub fn aspect(self) -> f32 {
        match self {
            Self::Bust => 72.0 / 56.0,
            _ => 104.0 / 320.0,
        }
    }

    fn paint(self, ui: &Ui, rect: Rect) {
        egui::Image::new(self.source()).paint_at(ui, rect);
    }
}

/// An engraving across the column, at most `most` wide and in its middle.
pub fn engraving(ui: &mut Ui, drawing: Engraving, most: f32) {
    let room = ui.available_width();
    let width = room.min(most);
    let size = vec2(width, width * drawing.aspect());
    let (row, _) = ui.allocate_exact_size(vec2(room, size.y), Sense::hover());
    drawing.paint(ui, Rect::from_center_size(row.center(), size));
}

/// What a row that can be pressed shows of the pointer, the keyboard and the choice.
fn lit(ui: &Ui, rect: Rect, response: &Response, picked: bool) {
    let i = ink(ui);
    if picked {
        ui.painter().rect_filled(rect, radius::ROW, i.accent_soft);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, radius::ROW, i.hover);
    }
    if response.has_focus() {
        let line = Stroke::new(1.5, i.accent);
        ui.painter()
            .rect_stroke(rect, radius::ROW, line, StrokeKind::Inside);
    }
}

fn button(response: Response, picked: bool, text: &str, tip: &str) -> Response {
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, picked, text.to_owned())
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip_text(tip))
    }
}

/// A figure in a row: typed, and one step over the names, for the type is smaller at the same size.
/// A value in words is not typed.
fn number(ui: &Ui, text: &str) -> Arc<Galley> {
    let font = sans_medium(sized(ui, size::SMALL));
    let font = if text.chars().any(|c| c.is_ascii_digit()) {
        figure(ui, sans_medium(sized(ui, size::LABEL)))
    } else {
        font
    };
    one_line(ui, text, font, ink(ui).text, f32::INFINITY)
}

/// The room a row keeps at its end for the arrow that says it opens right under it.
const ARROW_W: f32 = 20.0;

/// The arrow of a row that opens under itself: down while closed, up while open.
fn arrow(ui: &Ui, rect: Rect, y: f32, open: bool) {
    let c = pos2(rect.right() - 7.0, y);
    let d = if open { -2.5 } else { 2.5 };
    let line = [vec2(-5.0, -d), vec2(0.0, d), vec2(5.0, -d)].map(|v| c + v);
    ui.painter().add(egui::Shape::line(
        line.to_vec(),
        Stroke::new(1.8, ink(ui).accent),
    ));
}

/// The arrow of a row that leads to another place (K2).
fn way(ui: &Ui, rect: Rect, y: f32) {
    let font = sans_semibold(sized(ui, size::BODY));
    let g = one_line(ui, "→", font, ink(ui).accent, f32::INFINITY);
    let at = pos2(rect.right() - g.size().x, y - g.size().y / 2.0);
    ui.painter().galley(at, g, ink(ui).accent);
}

/// Height of the line of a [`Held`].
const HELD_H: f32 = 32.0;

/// The head of a file whose row went out of sight above while its file is still in view: the name,
/// the side it is on and its value at the top of the page, with what the row links to beside the name
/// or, in a narrow column, under it. Drawn after the page it stands over.
pub struct Held<'a> {
    pub name: &'a str,
    pub side: &'a str,
    pub value: &'a str,
    /// What the row links to and where that is, for its tip; an empty name for no link.
    pub link: [&'a str; 2],
}

/// The two places of a [`Held`]: the row, which closes the file, and its link.
pub struct HeldParts {
    pub row: Response,
    pub link: Option<Response>,
}

impl Held<'_> {
    /// The name, the value and the link in a row `width` wide, and whether the link goes under.
    fn lay(&self, ui: &Ui, width: f32) -> ([Arc<Galley>; 3], bool) {
        let i = ink(ui);
        let value = number(ui, self.value);
        let room = width - ARROW_W - value.size().x - space::SM - space::XS;
        let font = sans_semibold(sized(ui, size::SMALL));
        let name = lines(ui, self.name, font, i.text, (room, 1));
        let told = match self.link[0] {
            "" => String::new(),
            link => format!("{link} →"),
        };
        let small = sans(sized(ui, size::SMALL));
        let link = lines(ui, &told, small, i.accent, (width - ARROW_W, 1));
        let beside = name.size().x + space::SM + link.size().x <= room;
        let under = !told.is_empty() && !beside;
        ([name, value, link], under)
    }

    /// How tall it stands over a page `width` wide.
    pub fn height(&self, ui: &Ui, width: f32) -> f32 {
        match self.lay(ui, width) {
            ([_, _, link], true) => HELD_H + link.size().y,
            _ => HELD_H,
        }
    }

    /// `None` while the row at `row` shows, and once its file, down to `bottom`, is gone too.
    pub fn show(self, ui: &Ui, row: Rect, bottom: f32) -> Option<HeldParts> {
        let top = ui.clip_rect().top();
        let height = self.height(ui, row.width());
        if row.top() >= top || bottom <= top + height {
            return None;
        }
        let i = ink(ui);
        let rect = Rect::from_x_y_ranges(row.x_range(), top..=top + height);
        let response = ui.interact(rect, ui.scope_id().with("held row"), Sense::click());
        // With what is left of a taller row under it.
        let cover = Rect::from_x_y_ranges(row.x_range(), top..=row.bottom().max(rect.bottom()));
        ui.painter().rect_filled(
            cover.expand2(vec2(space::XS, 0.0)),
            0,
            crate::tokens::dossier::PAPER,
        );
        lit(ui, rect, &response, true);
        let ([name, value, link], under) = self.lay(ui, rect.width());
        let mid = top + HELD_H / 2.0;
        arrow(ui, rect, mid, true);
        let right = rect.right() - ARROW_W - value.size().x;
        let left = rect.left() + space::XS;
        let after = left + name.size().x + space::SM;
        let put = |g: Arc<Galley>, x: f32| {
            let at = pos2(x, mid - g.size().y / 2.0);
            ui.painter().galley(at, g, i.text);
        };
        put(value, right);
        put(name, left);
        let font = sans(sized(ui, size::SMALL));
        let side = one_line(ui, self.side, font, i.text_muted, f32::INFINITY);
        // The side is the first to give way: the row it came from still tells it.
        if !self.side.is_empty() && after + side.size().x <= right - space::SM {
            put(side, after);
        }
        let link = (!self.link[0].is_empty()).then(|| {
            let at = if under {
                pos2(left, top + HELD_H - space::XS)
            } else {
                pos2(after, mid - link.size().y / 2.0)
            };
            linked(ui, link, at, &response, self.link)
        });
        crate::dossier::hold(ui, rect.bottom());
        let text = format!("{}: {}", self.name, self.value);
        let row = button(response, true, text.trim_end_matches(": "), self.side);
        Some(HeldParts { row, link })
    }
}

/// The link of a row at `at`, underlined: `name` and where it leads, for its tip.
fn linked(ui: &Ui, g: Arc<Galley>, at: egui::Pos2, row: &Response, to: [&str; 2]) -> Response {
    let color = ink(ui).accent;
    let place = Rect::from_min_size(at, g.size());
    ui.painter().galley(at, g, color);
    let link = ui.interact(place, row.id.with("wants"), Sense::click());
    let wide = if link.hovered() || link.has_focus() {
        2.0
    } else {
        1.0
    };
    let line = Stroke::new(wide, color);
    ui.painter().hline(place.x_range(), place.bottom(), line);
    button(link, false, to[0], to[1])
}

/// What a row opened: set in under it, with a line down its side.
pub fn opened<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let margin = egui::Margin {
        left: 14,
        right: 0,
        top: 4,
        bottom: 10,
    };
    let drawn = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    let rect = drawn.response.rect;
    let line = Stroke::new(2.0, ink(ui).border_strong);
    let down = (rect.top() + 4.0)..=(rect.bottom() - 6.0);
    ui.painter().vline(rect.left() + 5.0, down, line);
    drawn
}

/// `text` in at most `rows` lines of `width`.
fn lines(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    (width, rows): (f32, usize),
) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.to_owned(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// Someone who holds an office: a framed bust, the office and the name. Pressed, it opens their file
/// under it.
#[must_use]
pub struct Person<'a> {
    pub office: &'a str,
    pub name: &'a str,
    /// What the name is known by ("histórico"), stamped beside the office; empty for none.
    pub seal: &'a str,
    pub picked: bool,
    pub tip: &'a str,
}

impl Person<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        const BUST_W: f32 = 38.0;
        let i = ink(ui);
        let width = ui.available_width();
        let bust = vec2(BUST_W, BUST_W * Engraving::Bust.aspect());
        let from = space::XS + bust.x + space::MD;
        let room = width - from - ARROW_W - space::SM;
        let small = sans(sized(ui, size::SMALL));
        let seal = one_line(ui, self.seal, small.clone(), i.text_muted, room);
        let stamp = seal.size() + vec2(space::SM, 0.0);
        let sealed = !self.seal.is_empty();
        let beside = if sealed { stamp.x + space::SM } else { 0.0 };
        let office = lines(ui, self.office, small, i.text_muted, (room - beside, 2));
        let office_size = office.size();
        let name = sans_semibold(sized(ui, size::BODY_LG));
        let name = lines(ui, self.name, name, i.text, (room, 2));
        let texts = [office, name];
        let tall: f32 = texts.iter().map(|g| g.size().y).sum::<f32>() + space::XXS;
        let height = tall.max(bust.y) + 2.0 * space::XS;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        lit(ui, rect, &response, self.picked);
        let mid = rect.center().y;
        let at = pos2(rect.left() + space::XS + bust.x / 2.0, mid);
        let frame = Rect::from_center_size(at, bust);
        Engraving::Bust.paint(ui, frame.shrink(3.0));
        for (rim, wide) in [(frame, 1.5), (frame.shrink(3.0), 0.75)] {
            let line = Stroke::new(wide, i.text_muted);
            ui.painter().rect_stroke(rim, 0, line, StrokeKind::Inside);
        }
        let mut y = mid - tall / 2.0;
        if sealed {
            let x = rect.left() + from + office_size.x + space::SM;
            let frame = Rect::from_min_size(pos2(x, y), stamp);
            let line = Stroke::new(1.0, i.text_muted);
            ui.painter()
                .rect_stroke(frame, radius::XS, line, StrokeKind::Inside);
            let at = frame.center() - seal.size() / 2.0;
            ui.painter().galley(at, seal, i.text);
        }
        for g in texts {
            let h = g.size().y;
            ui.painter().galley(pos2(rect.left() + from, y), g, i.text);
            y += h + space::XXS;
        }
        arrow(ui, rect, mid, self.picked);
        let text = format!("{}: {}", self.office, self.name);
        let tip = match (self.tip, self.seal) {
            ("", seal) => seal,
            (tip, _) => tip,
        };
        button(response, self.picked, &text, tip)
    }
}

/// How sure a state is of its laws: a gauge in the common ink, apart from the bars of who holds how
/// much, with the day it was measured stamped beside the number and a mark where a rule begins.
#[must_use]
pub struct Level<'a> {
    pub label: &'a str,
    pub value: &'a str,
    /// The day of the measure ("medida em 1 jan. 1926"); empty for none.
    pub seal: &'a str,
    /// From 0 to 1.
    pub now: f64,
    /// Where a rule begins, from 0 to 1, and what it is with how far it stands.
    pub mark: Option<(f64, &'a str)>,
    /// The rest of what the rule asks already holds: its line is a warning.
    pub warns: bool,
    pub tip: &'a str,
}

impl Level<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        const GAUGE_H: f32 = 8.0;
        /// How far the mark passes the gauge.
        const PAST: f32 = 4.0;
        /// The room of the mark of a warning.
        const ALERT: f32 = size::BODY + space::XS;
        /// Two conditions, each in two lines where the column is narrow.
        const MARK_ROWS: usize = 4;
        let i = ink(ui);
        let width = ui.available_width();
        let small = sans(sized(ui, size::SMALL));
        let big = figure(ui, sans_semibold(sized(ui, size::BODY_LG)));
        let value = one_line(ui, self.value, big, i.text, f32::INFINITY);
        let label = sans_semibold(sized(ui, size::BODY));
        let room = width - value.size().x - space::SM;
        let label = lines(ui, self.label, label, i.text, (room, 2));
        let seal = one_line(
            ui,
            self.seal,
            small.clone(),
            i.text_muted,
            width - space::SM,
        );
        let stamp = if self.seal.is_empty() {
            vec2(0.0, 0.0)
        } else {
            seal.size() + vec2(space::SM, space::XXS)
        };
        let beside = label.size().x + space::SM + stamp.x <= room;
        let first = label.size().y.max(value.size().y).max(stamp.y);
        let note = self.mark.map(|(at, text)| {
            let (color, room) = match self.warns {
                true => (i.danger, width - ALERT),
                false => (i.text_muted, width),
            };
            let g = lines(ui, text, small, color, (room, MARK_ROWS));
            (at.clamp(0.0, 1.0) as f32, g)
        });
        let under = if beside || self.seal.is_empty() {
            0.0
        } else {
            stamp.y + space::XXS
        };
        let below = note.as_ref().map_or(0.0, |(_, g)| g.size().y + space::XXS);
        let height = first + under + space::XS + GAUGE_H + 2.0 * PAST + below;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let mid = rect.top() + first / 2.0;
        let put = |g: Arc<Galley>, x: f32, y: f32| ui.painter().galley(pos2(x, y), g, i.text);
        let after = rect.right() - value.size().x - space::SM;
        put(
            value.clone(),
            rect.right() - value.size().x,
            mid - value.size().y / 2.0,
        );
        put(label.clone(), rect.left(), mid - label.size().y / 2.0);
        if !self.seal.is_empty() {
            let at = if beside {
                pos2(after - stamp.x, mid - stamp.y / 2.0)
            } else {
                pos2(rect.right() - stamp.x, rect.top() + first + space::XXS)
            };
            let frame = Rect::from_min_size(at, stamp);
            let line = Stroke::new(1.0, i.text_muted);
            ui.painter()
                .rect_stroke(frame, radius::XS, line, StrokeKind::Inside);
            let at = frame.center() - seal.size() / 2.0;
            put(seal, at.x, at.y);
        }
        let top = rect.top() + first + under + space::XS + PAST;
        let gauge = Rect::from_x_y_ranges(rect.x_range(), top..=top + GAUGE_H);
        ui.painter().rect_filled(gauge, 0, i.sunken);
        let now = gauge.width() * self.now.clamp(0.0, 1.0) as f32;
        let done = gauge.with_max_x(gauge.left() + now);
        ui.painter().rect_filled(done, 0, i.text_muted);
        let line = Stroke::new(1.0, i.text);
        ui.painter().rect_stroke(gauge, 0, line, StrokeKind::Inside);
        let mut told = format!("{}: {}", self.label, self.value);
        for part in [self.seal, self.mark.map_or("", |m| m.1)] {
            if !part.is_empty() {
                told = format!("{told}. {part}");
            }
        }
        if let Some((at, g)) = note {
            let x = gauge.left() + gauge.width() * at;
            let line = Stroke::new(2.5, i.danger);
            ui.painter().vline(x, gauge.y_range().expand(PAST), line);
            let mut at = pos2(rect.left(), gauge.bottom() + PAST + space::XXS);
            if self.warns {
                let sign = Rect::from_min_size(at + vec2(0.0, 1.0), vec2(size::BODY, size::BODY));
                crate::paint_icon(ui, crate::Icon::Alert, sign, i.danger);
                at.x += ALERT;
            }
            put(g, at.x, at.y);
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &told));
        if self.tip.is_empty() {
            response
        } else {
            response.on_hover_text(tooltip_text(self.tip))
        }
    }
}

/// The bar of a side: in full ink for those within, in strokes for those without. The two differ
/// without their colour. Where nobody is on a side, the ink of the text.
fn side_bar(ui: &Ui, rect: Rect, within: Option<bool>) {
    let color = SERIES[0];
    let full = match within {
        Some(false) => return pale_bar(ui, rect, color),
        Some(true) => color,
        None => ink(ui).text_muted,
    };
    ui.painter().rect_filled(rect, 0, full);
}

/// Who is within and who is without, as two ends of one strip, each named under its end. `amounts`
/// add up to the strip.
pub fn two_sides(ui: &mut Ui, names: [&str; 2], amounts: [f64; 2], tip: &str) -> Response {
    const STRIP_H: f32 = 14.0;
    let i = ink(ui);
    let width = ui.available_width();
    let half = (width - space::MD) / 2.0;
    let small = sans(sized(ui, size::SMALL));
    let [within, without] = names.map(|n| lines(ui, n, small.clone(), i.text, (half, 2)));
    let height = STRIP_H + space::XXS + within.size().y.max(without.size().y);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let strip = rect.with_max_y(rect.top() + STRIP_H);
    let whole: f64 = amounts.iter().map(|a| a.max(0.0)).sum();
    if whole > 0.0 {
        let x = strip.left() + strip.width() * (amounts[0].max(0.0) / whole) as f32;
        side_bar(ui, strip.with_max_x(x), Some(true));
        side_bar(ui, strip.with_min_x(x), Some(false));
    }
    let y = strip.bottom() + space::XXS;
    let right = rect.right() - without.size().x;
    ui.painter().galley(pos2(rect.left(), y), within, i.text);
    ui.painter().galley(pos2(right, y), without, i.text);
    let text = format!("{}, {}", names[0], names[1]);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip_text(tip))
    }
}

/// The head of a block of rows: what it is and what its rows come to; `value` empty where the page
/// has just said it.
pub fn block_head(ui: &mut Ui, name: &str, value: &str, tip: &str) -> Response {
    let i = ink(ui);
    let width = ui.available_width();
    let value = number(ui, value);
    let font = sans_semibold(sized(ui, size::LABEL));
    let room = width - value.size().x - ARROW_W - space::SM;
    let name_g = lines(ui, name, font, i.text, (room, 2));
    let height = name_g.size().y.max(value.size().y) + 2.0 * space::XXS;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let y = rect.top() + space::XXS;
    let text = format!("{name}: {}", value.text());
    let text = text.trim_end_matches(": ").to_owned();
    ui.painter().galley(pos2(rect.left(), y), name_g, i.text);
    // In line with the numbers of the rows, which leave room for their arrow.
    let at = pos2(rect.right() - ARROW_W - value.size().x, y);
    ui.painter().galley(at, value, i.text);
    let line = Stroke::new(1.0, i.border_strong);
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip_text(tip))
    }
}

/// How much one group weighs, in two lines: its name, then its bar and its share. Lists compare when
/// they share `full`. Pressed, it opens the group's file under it.
#[must_use]
pub struct Standing<'a> {
    pub name: &'a str,
    pub value: &'a str,
    pub amount: f64,
    /// The end of the scale.
    pub full: f64,
    /// Of those within ([`two_sides`]); `None` where there are no sides.
    pub within: Option<bool>,
    pub picked: bool,
    pub tip: &'a str,
}

impl Standing<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        const BAR_H: f32 = 9.0;
        let i = ink(ui);
        let width = ui.available_width();
        let inner = width - ARROW_W;
        let value = number(ui, self.value);
        // Room for the widest share in every row, so that the bars of a list end together.
        let value_w = number(ui, "00,0 %").size().x.max(value.size().x);
        let font = sans_medium(sized(ui, size::SMALL));
        let name = lines(ui, self.name, font, i.text, (inner, 2));
        let first = name.size().y;
        let height = first + value.size().y + space::XXS + 2.0 * space::XS;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        lit(ui, rect, &response, self.picked);
        let (left, right) = (rect.left(), rect.right() - ARROW_W);
        let y = rect.top() + space::XS;
        let cut = name.elided;
        ui.painter().galley(pos2(left, y), name, i.text);
        arrow(ui, rect, y + first / 2.0, self.picked);
        let y = y + first + space::XXS;
        let mid = y + value.size().y / 2.0;
        let at = pos2(right - value.size().x, y);
        ui.painter().galley(at, value, i.text);
        let track = Rect::from_x_y_ranges(
            left..=right - value_w - space::SM,
            mid - BAR_H / 2.0..=mid + BAR_H / 2.0,
        );
        ui.painter().rect_filled(track, 0, i.sunken);
        let share = (self.amount / self.full.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0) as f32;
        if self.amount > 0.0 {
            // What is there shows, however small.
            let end = track.left() + (track.width() * share).max(1.5);
            side_bar(ui, track.with_max_x(end), self.within);
        }
        let text = format!("{}: {}", self.name, self.value);
        let tip = if cut {
            format!("{}\n{}", self.name, self.tip)
        } else {
            self.tip.to_owned()
        };
        button(response, self.picked, &text, tip.trim_end())
    }
}

/// What people ask for, in two lines: its name and what it takes, then what they want. Pressed, it
/// opens the file under it; what they want may lead elsewhere by itself.
#[must_use]
#[derive(Default)]
pub struct Asking<'a> {
    pub name: &'a str,
    pub value: &'a str,
    pub wants: &'a str,
    /// What they want is a link.
    pub leads: bool,
    /// Where the link leads, for its tip.
    pub path: &'a str,
    pub picked: bool,
    pub tip: &'a str,
}

/// The two places of an [`Asking`].
pub struct Asked {
    pub row: Response,
    pub wants: Option<Response>,
}

impl Asking<'_> {
    pub fn show(self, ui: &mut Ui) -> Asked {
        let i = ink(ui);
        let width = ui.available_width();
        let inner = width - ARROW_W;
        let value = number(ui, self.value);
        let font = sans_semibold(sized(ui, size::LABEL));
        let room = inner - value.size().x - space::SM;
        let name = lines(ui, self.name, font, i.text, (room, 2));
        let small = sans(sized(ui, size::SMALL));
        let color = if self.leads { i.accent } else { i.text_muted };
        // A link never breaks in two.
        let (told, rows) = match self.leads {
            true => (format!("{} →", self.wants), 1),
            false => (self.wants.to_owned(), 2),
        };
        let wants = lines(ui, &told, small, color, (inner, rows));
        let first = name.size().y.max(value.size().y);
        let height = first + wants.size().y + 2.0 * space::XS + 2.0 * space::XS;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        lit(ui, rect, &response, self.picked);
        let (left, right) = (rect.left(), rect.right() - ARROW_W);
        let y = rect.top() + space::XS;
        let cut = name.elided;
        let at = pos2(right - value.size().x, y);
        ui.painter().galley(at, value, i.text);
        ui.painter().galley(pos2(left, y), name, i.text);
        arrow(ui, rect, y + first / 2.0, self.picked);
        let place = pos2(left, y + first + space::XS);
        let wants = if self.leads {
            Some(linked(ui, wants, place, &response, [self.wants, self.path]))
        } else {
            ui.painter().galley(place, wants, color);
            None
        };
        let line = Stroke::new(1.0, i.border);
        ui.painter().hline(rect.x_range(), rect.bottom(), line);
        let text = format!("{}: {}", self.name, self.value);
        let tip = if cut {
            format!("{}\n{}", self.name, self.tip)
        } else {
            self.tip.to_owned()
        };
        Asked {
            row: button(response, self.picked, &text, tip.trim_end()),
            wants,
        }
    }
}

/// A part of a sum: what it is and how much it adds or takes. Where it `leads` somewhere the row is
/// the link, in one line with an arrow at its end, and its tip says where. The figures of a list
/// stand in line, with the arrow or without. A figure that leaves the name less than half of the
/// row goes under it, unless the row leads.
pub fn part_row(ui: &mut Ui, name: &str, value: &str, leads: bool, tip: &str) -> Response {
    let i = ink(ui);
    let width = ui.available_width();
    let inner = width - ARROW_W;
    let value = number(ui, value);
    let color = if leads { i.text } else { i.text_muted };
    let font = sans(sized(ui, size::SMALL));
    let beside = inner - value.size().x - space::SM;
    let whole = lines(ui, name, font.clone(), color, (inner, 2));
    let under = !leads && whole.size().x > beside && beside < inner / 2.0;
    let g = if under {
        whole
    } else {
        let rows = if leads { 1 } else { 2 };
        lines(ui, name, font, color, (beside, rows))
    };
    let cut = g.elided;
    let down = if under { g.size().y + space::XXS } else { 0.0 };
    let height = g.size().y.max(down + value.size().y) + 2.0 * space::XXS;
    let sense = if leads {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let text = format!("{name}: {}", value.text());
    let y = rect.top() + space::XXS;
    if leads {
        lit(ui, rect, &response, false);
        way(ui, rect, y + g.size().y / 2.0);
    }
    ui.painter().galley(pos2(rect.left(), y), g, color);
    let at = pos2(rect.right() - ARROW_W - value.size().x, y + down);
    ui.painter().galley(at, value, i.text);
    let tip = if cut {
        format!("{text}\n{tip}")
    } else {
        tip.to_owned()
    };
    if leads {
        return button(response, false, &text, tip.trim_end());
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip_text(tip.trim_end()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, Shape};

    /// The texts `add` draws in `width`, with their places, and the area it took.
    fn drawn(width: f32, mut add: impl FnMut(&mut Ui)) -> (Rect, Vec<(String, Rect)>) {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let (mut area, mut texts) = (Rect::NOTHING, Vec::new());
        // The fonts settle in the first frame.
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 900.0))),
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| {
                ui.set_max_width(width);
                area = ui.vertical(&mut add).response.rect;
            });
            frame.textures_delta.clear();
            texts = (frame.shapes.into_iter())
                .filter_map(|s| match s.shape {
                    Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
                    _ => None,
                })
                .collect();
        }
        (area, texts)
    }

    fn apart(area: Rect, texts: &[(String, Rect)]) {
        for (k, (a, ra)) in texts.iter().enumerate() {
            assert!(area.expand(0.5).contains_rect(*ra), "{a:?} leaves the row");
            for (b, rb) in &texts[k + 1..] {
                let meet = ra.intersect(*rb);
                let over = meet.is_positive() && meet.width().min(meet.height()) > 0.5;
                assert!(!over, "{a:?} runs into {b:?}");
            }
        }
    }

    /// The longest names of the game in the narrowest column: whole or cut, nothing meets.
    #[test]
    fn no_text_of_a_row_runs_into_another() {
        for width in [170.0, 230.0, 300.0] {
            let (area, texts) = drawn(width, |ui| {
                let _ = Standing {
                    name: "Grandes proprietários de terra e herdeiros",
                    value: "25,7 %",
                    amount: 25.7,
                    full: 50.0,
                    within: Some(false),
                    picked: false,
                    tip: "",
                }
                .show(ui);
            });
            apart(area, &texts);
            let (area, texts) = drawn(width, |ui| {
                let _ = Asking {
                    name: "Fim do trabalho forçado colonial",
                    value: "−36,9 p.p.",
                    wants: "Leis › Proibição do trabalho forçado nas colônias",
                    leads: true,
                    ..Default::default()
                }
                .show(ui);
            });
            apart(area, &texts);
            let (area, texts) = drawn(width, |ui| {
                let _ = Person {
                    office: "Presidente do Conselho dos Comissários do Povo",
                    name: "António de Oliveira Salazar",
                    seal: "histórico",
                    picked: false,
                    tip: "",
                }
                .show(ui);
            });
            apart(area, &texts);
            assert_eq!(texts.len(), 3);
            for (now, at) in [(0.988, 0.5), (0.02, 0.02), (1.0, 0.99)] {
                let (area, texts) = drawn(width, |ui| {
                    let _ = Level {
                        label: "Legitimidade",
                        value: "98,8 %",
                        seal: "medida em 1 jan. 1926",
                        now,
                        mark: Some((
                            at,
                            "Guerra civil · legitimidade ≤ 50,0 % · 48,8 p.p. acima\n\
                             e apoio à troca de regime ≥ 40,0 % · hoje 30,9 %",
                        )),
                        warns: now < 0.5,
                        tip: "",
                    }
                    .show(ui);
                });
                apart(area, &texts);
            }
            let (area, texts) = drawn(width, |ui| {
                two_sides(ui, ["No governo", "Fora do governo"], [6.4, 93.6], "");
            });
            apart(area, &texts);
            let (area, texts) = drawn(width, |ui| {
                block_head(ui, "Tiram da legitimidade", "−2,4 p.p.", "");
                opened(ui, |ui| {
                    part_row(ui, "Na rua, da população colonial", "8,5 %", false, "");
                });
            });
            apart(area, &texts);
            let (area, texts) = drawn(width, |ui| {
                part_row(
                    ui,
                    "Movimentos sem resposta do governo",
                    "−36,9 p.p.",
                    true,
                    "",
                );
            });
            apart(area, &texts);
        }
    }

    /// The head of a file stands at the top of the page only while its row is out of sight above and
    /// its file is not.
    #[test]
    fn the_head_of_a_file_stays_while_its_file_shows() {
        let held = |top: f32, bottom: f32| {
            let mut found = false;
            let (_, texts) = drawn(300.0, |ui| {
                let at = ui.clip_rect().top();
                let row = Rect::from_min_size(pos2(0.0, at + top), vec2(300.0, 40.0));
                let held = Held {
                    name: "Trabalhadores",
                    side: "Fora do governo",
                    value: "33,6 %",
                    link: ["", ""],
                };
                found = held.show(ui, row, at + bottom).is_some();
            });
            assert_eq!(found, !texts.is_empty());
            found
        };
        assert!(!held(0.0, 300.0), "the row shows");
        assert!(held(-50.0, 300.0));
        assert!(!held(-300.0, 20.0), "the file is gone too");
    }

    /// What a movement asks for stays with its name, beside it where both fit and under it where
    /// they do not.
    #[test]
    fn the_link_of_a_held_row_stays_whole() {
        for (width, under) in [(230.0, true), (300.0, true), (800.0, false)] {
            let mut height = 0.0;
            let (_, texts) = drawn(width, |ui| {
                let top = ui.clip_rect().top();
                let row = Rect::from_min_size(pos2(0.0, top - 60.0), vec2(width, 50.0));
                let held = Held {
                    name: "Fim do trabalho forçado colonial",
                    side: "",
                    value: "−36,9 p.p.",
                    link: ["Separação entre Igreja e Estado", ""],
                };
                height = held.height(ui, width);
                assert!(
                    held.show(ui, row, top + 300.0)
                        .expect("held")
                        .link
                        .is_some()
                );
            });
            assert_eq!(height > HELD_H, under, "{width}");
            let area =
                Rect::from_min_size(pos2(0.0, texts[0].1.top().min(0.0)), vec2(width, height));
            apart(area, &texts);
            assert!(
                texts
                    .iter()
                    .any(|(t, _)| t == "Separação entre Igreja e Estado →")
            );
        }
    }

    #[test]
    fn an_engraving_keeps_its_shape_and_its_column() {
        for drawing in [
            Engraving::Westminster,
            Engraving::Reichstag,
            Engraving::Parliament,
        ] {
            let (area, _) = drawn(240.0, |ui| engraving(ui, drawing, 320.0));
            assert!((area.width() - 240.0).abs() < 0.5);
            assert!((area.height() - 240.0 * drawing.aspect()).abs() < 0.5);
        }
        let (area, _) = drawn(400.0, |ui| engraving(ui, Engraving::Westminster, 320.0));
        assert!((area.height() - 104.0).abs() < 0.5);
    }
}
