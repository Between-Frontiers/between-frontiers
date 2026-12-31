//! Components. Each one paints itself from the tokens; screens compose these and nothing else.

use egui::{
    Color32, CornerRadius, FontId, Frame, Margin, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, TextFormat, Ui, Vec2, WidgetText, pos2, text::LayoutJob,
};

use crate::icons::Icon;
use crate::surface::{figure, ink, lettered, on_paper, sized};
use crate::texture::{Grain, grain_shape, paint_grain};
use crate::theme::{sans, sans_medium, sans_semibold, serif, serif_medium, stamp};
use crate::tokens::{color, control, dossier, motion, radius, shadow, size, space};

pub(crate) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

// ---------------------------------------------------------------------------------------------
// Text

/// Large serif title of a screen, e.g. the game name on the main menu.
pub fn display(ui: &mut Ui, text: &str) -> Response {
    ui.label(
        RichText::new(text)
            .font(serif(size::DISPLAY))
            .color(ink(ui).text),
    )
}

pub fn title(ui: &mut Ui, text: &str) -> Response {
    if on_paper(ui) {
        return crate::dossier::stamped_title(ui, text);
    }
    ui.label(
        RichText::new(text)
            .font(serif(size::TITLE))
            .color(ink(ui).text),
    )
}

/// [`title`] after a flag on the same line: a long one breaks into rows instead of leaving the
/// panel.
pub fn title_beside(ui: &mut Ui, text: &str) -> Response {
    let font = if on_paper(ui) {
        crate::theme::stamp(crate::tokens::dossier::size::TITLE)
    } else {
        serif(size::TITLE)
    };
    let one = (ui.painter()).layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER);
    if one.size().x <= ui.available_width() {
        return title(ui, text);
    }
    ui.vertical(|ui| title(ui, text)).inner
}

pub fn heading(ui: &mut Ui, text: &str) -> Response {
    if on_paper(ui) {
        return crate::dossier::section(ui, text);
    }
    let name = ui.label(
        RichText::new(text)
            .font(serif_medium(lettered(ui, size::HEADING)))
            .color(ink(ui).text),
    );
    names_a_board(name)
}

/// The class, in the accessibility tree, of what names a board of a screen: a heading, a caption,
/// a row of an account. A test reads by it which boards a screen shows.
pub const BOARD: &str = "board";

/// Marks what names a board with [`BOARD`].
pub fn names_a_board(name: Response) -> Response {
    name.ctx
        .accesskit_node_builder(name.id, |n| n.set_class_name(BOARD));
    name
}

/// [`heading`] of two names with `between` them, a row each where one does not hold both.
pub fn heading_ends(ui: &mut Ui, [a, b]: [&str; 2], between: &str) -> Response {
    let font = if on_paper(ui) {
        crate::theme::stamp(sized(ui, crate::tokens::dossier::size::SECTION))
    } else {
        serif_medium(lettered(ui, size::HEADING))
    };
    let whole = format!("{a} {between} {b}");
    let galley = (ui.painter()).layout_no_wrap(whole.clone(), font, ink(ui).text);
    if galley.size().x <= ui.available_width() {
        heading(ui, &whole)
    } else {
        // The sign goes with the second name: after a long first one it would take a row alone.
        heading(ui, &format!("{a}\n{between} {b}"))
    }
}

/// The tint of every other row of a list, under what the row says.
pub fn band(ui: &Ui, row: egui::Rect) {
    let tint = ink(ui).hover.gamma_multiply(0.5);
    ui.painter().rect_filled(row, 0.0, tint);
}

/// The mark of the row chosen in a list, under what the row says: its tint and a bar at its left.
pub fn picked_row(ui: &Ui, row: egui::Rect) {
    ui.painter().rect_filled(row, 0.0, ink(ui).accent_soft);
    let bar = egui::Rect::from_min_size(row.min, Vec2::new(3.0, row.height()));
    ui.painter().rect_filled(bar, 0.0, ink(ui).accent);
}

/// The ring around what a link led to, inside `rect`.
pub fn ring(ui: &Ui, rect: egui::Rect) {
    let line = Stroke::new(2.0, ink(ui).accent);
    (ui.painter()).rect_stroke(rect, 2.0, line, egui::StrokeKind::Inside);
}

pub fn body(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(sans(lettered(ui, size::BODY)))
                .color(ink(ui).text),
        )
        .wrap(),
    )
}

/// [`body`] that opens with the name of what it is about, in the stronger letter.
pub fn body_of(ui: &mut Ui, name: &str, text: &str) -> Response {
    let (side, color) = (lettered(ui, size::BODY), ink(ui).text);
    let mut job = LayoutJob::default();
    let strong = TextFormat::simple(sans_semibold(side), color);
    job.append(&format!("{name}: "), 0.0, strong);
    job.append(text, 0.0, TextFormat::simple(sans(side), color));
    ui.add(egui::Label::new(job).wrap())
}

pub fn muted(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(sans(lettered(ui, size::BODY)))
                .color(ink(ui).text_muted),
        )
        .wrap(),
    )
}

pub fn small(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(sans(sized(ui, size::SMALL)))
                .color(ink(ui).text_muted),
        )
        .wrap(),
    )
}

/// [`small`] in at most `rows` lines; what does not fit is whole in the tip.
pub fn small_in(ui: &mut Ui, text: &str, rows: usize) -> Response {
    let font = sans(sized(ui, size::SMALL));
    let color = ink(ui).text_muted;
    let width = ui.available_width();
    let mut job = LayoutJob::simple(text.to_owned(), font, color, width);
    job.wrap.max_rows = rows;
    let galley = ui.painter().layout_job(job);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let cut = galley.elided;
    ui.painter().galley(rect.min, galley, color);
    if cut {
        response.on_hover_text(tooltip_text(text))
    } else {
        response
    }
}

/// A short warning: the mark and the words, in the ink kept for what goes wrong. Never the colour
/// alone.
pub fn warn(ui: &mut Ui, text: &str) -> Response {
    let tint = ink(ui).danger;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        let (at, _) = ui.allocate_exact_size(Vec2::splat(size::BODY), Sense::hover());
        crate::paint_icon(ui, crate::Icon::Alert, at, tint);
        let font = sans(lettered(ui, size::SMALL));
        ui.add(egui::Label::new(RichText::new(text).font(font).color(tint)).wrap())
    })
    .inner
}

/// [`warn`] that opens where what is wrong is solved: the mark and a link in the same ink.
pub fn warn_link(ui: &mut Ui, text: &str) -> Response {
    let tint = ink(ui).danger;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        let (at, _) = ui.allocate_exact_size(Vec2::splat(size::BODY), Sense::hover());
        crate::paint_icon(ui, crate::Icon::Alert, at, tint);
        link_in(ui, text, tint)
    })
    .inner
}

/// [`warn`] with what it is about under it, as a row that leads to the window that explains it: a
/// notice of a panel. The line goes on over a second one; what does not fit is in the tip.
pub fn warn_row(ui: &mut Ui, title: &str, line: &str) -> Response {
    let i = ink(ui);
    let whole = ui.available_width();
    let mark = size::BODY + space::XS;
    let put = |text: &str, font, color, rows| {
        let mut job = LayoutJob::simple(text.to_owned(), font, color, (whole - mark).max(1.0));
        job.wrap.max_rows = rows;
        ui.painter().layout_job(job)
    };
    let title_g = put(title, sans_medium(size::BODY), i.danger, 1);
    let line_g = put(line, sans(size::SMALL), i.text_muted, 2);
    let tall = title_g.size().y + line_g.size().y + 2.0 * space::XXS;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(whole, tall), Sense::click());
    let text = format!("{title}: {line}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, radius::ROW, i.hover);
    }
    let at = rect.min + egui::vec2(0.0, space::XXS);
    let icon = egui::Rect::from_min_size(at + egui::vec2(0.0, 1.0), Vec2::splat(size::BODY));
    crate::paint_icon(ui, crate::Icon::Alert, icon, i.danger);
    let under = at + egui::vec2(mark, title_g.size().y);
    let cut = title_g.elided || line_g.elided;
    ui.painter()
        .galley(at + egui::vec2(mark, 0.0), title_g, i.danger);
    ui.painter().galley(under, line_g, i.text_muted);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if cut {
        response.on_hover_text(tooltip_text(&format!("{title}\n{line}")))
    } else {
        response
    }
}

/// What `add` draws, with `tip` under the pointer: the sum, the source or the method behind it. A
/// dotted line under the text `add` returns says there is one.
pub fn noted(ui: &mut Ui, tip: &str, add: impl FnOnce(&mut Ui) -> Response) {
    dotted(ui, add).on_hover_text(tooltip_text(tip));
}

/// [`noted`] whose tip stands over `card`, or beside it, and covers nothing of it: for a small card
/// with its buttons round the text.
pub fn noted_over(ui: &mut Ui, card: egui::Rect, tip: &str, add: impl FnOnce(&mut Ui) -> Response) {
    let drawn = dotted(ui, add);
    tip_by(&drawn, card, egui::RectAlign::TOP_START, tip);
}

/// [`noted`] whose tip stands under the text: for a card with what must stay in sight over it.
pub fn noted_under(ui: &mut Ui, tip: &str, add: impl FnOnce(&mut Ui) -> Response) {
    let drawn = dotted(ui, add);
    tip_by(&drawn, drawn.rect, egui::RectAlign::BOTTOM_START, tip);
}

/// The tip of what is `drawn` over `card`, or beside it, as in [`noted_over`]: for its buttons.
pub fn tip_over(drawn: &Response, card: egui::Rect, tip: &str) {
    tip_by(drawn, card, egui::RectAlign::TOP_START, tip);
}

fn tip_by(drawn: &Response, by: egui::Rect, align: egui::RectAlign, tip: &str) {
    let mut shown = egui::Tooltip::for_enabled(drawn);
    shown.popup = shown.popup.anchor(by).align(align);
    shown.show(|ui| ui.label(tooltip_text(tip)));
}

/// What `add` draws, with the dots of a text that has a tip.
fn dotted(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> Response) -> Response {
    let drawn = ui.scope(add);
    let text = drawn.inner.rect;
    ui.painter().extend(egui::Shape::dotted_line(
        &[text.left_bottom(), text.right_bottom()],
        ink(ui).text_faint,
        3.0,
        0.6,
    ));
    drawn.response
}

/// A text that leads to another screen, tab or place on the map: accent and underlined, for the
/// accent alone is also the colour of headings and notes. A screen reader hears a button, as it opens
/// no page of its own. What acts where it stands is a [`Button`].
pub fn link(ui: &mut Ui, text: &str) -> Response {
    link_in(ui, text, ink(ui).accent)
}

/// [`link`] in the common ink, where the accent beside it says how something stands.
pub fn link_plain(ui: &mut Ui, text: &str) -> Response {
    link_in(ui, text, ink(ui).text)
}

/// [`link`] of a whole sentence, which goes on over the next line.
pub fn link_sentence(ui: &mut Ui, text: &str) -> Response {
    link_within(ui, text, ink(ui).accent, ui.available_width())
}

fn link_in(ui: &mut Ui, text: &str, color: Color32) -> Response {
    link_within(ui, text, color, f32::INFINITY)
}

fn link_within(ui: &mut Ui, text: &str, color: Color32, width: f32) -> Response {
    let font = sans_medium(lettered(ui, size::SMALL));
    let galley = (ui.painter()).layout(text.to_owned(), font, color, width);
    let pad = Vec2::new(0.0, space::XS);
    let (rect, response) = ui.allocate_exact_size(galley.size() + pad * 2.0, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    if ui.is_rect_visible(rect) {
        let at = rect.shrink2(pad);
        // Heavier under the pointer; the focus of the keyboard has the ring of a button.
        let line = if response.hovered() { 2.0 } else { 1.0 };
        for row in &galley.rows {
            let row = row.rect().translate(at.min.to_vec2());
            ui.painter()
                .hline(row.x_range(), row.bottom(), Stroke::new(line, color));
        }
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand2(Vec2::new(space::XS, 0.0)),
                radius::SM,
                Stroke::new(1.5, color),
                StrokeKind::Inside,
            );
        }
        ui.painter().galley(at.min, galley, color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn error_text(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(sans(size::SMALL))
                .color(ink(ui).danger),
        )
        .wrap(),
    )
}

/// Upper-case, letter-spaced label above a group or a field.
pub fn caption(ui: &mut Ui, text: &str) -> Response {
    let name = ui.label(caption_at(
        text,
        ink(ui).text_faint,
        sized(ui, size::CAPTION),
    ));
    names_a_board(name)
}

pub fn caption_job(text: &str, color: Color32) -> LayoutJob {
    caption_at(text, color, size::CAPTION)
}

fn caption_at(text: &str, color: Color32, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        TextFormat {
            font_id: sans_semibold(size),
            color,
            extra_letter_spacing: 1.2,
            ..Default::default()
        },
    );
    job
}

// ---------------------------------------------------------------------------------------------
// Surfaces

/// A panel laid over the map: sidebars, menus, dialogs.
pub fn overlay_frame() -> Frame {
    Frame::new()
        .fill(color::SURFACE_OVERLAY)
        .stroke(Stroke::new(1.0, dossier::FOLDER_EDGE))
        .corner_radius(dossier::RADIUS_HUD)
        .inner_margin(Margin::same(space::XL as i8))
        .shadow(shadow::DOSSIER)
}

/// [`overlay_frame`] around `add`, with the grain of the paper.
pub fn overlay<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    grained(ui, space::XL, add)
}

/// A slip of the same paper with a narrow margin, for what opens beside a place on the map.
pub fn slip<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    grained(ui, space::MD, add)
}

fn grained<R>(ui: &mut Ui, margin: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    // The size is known only after the content, and the grain goes under it.
    let frame = overlay_frame().inner_margin(Margin::same(margin as i8));
    frame.show(ui, |ui| {
        let under = ui.painter().add(egui::Shape::Noop);
        let out = add(ui);
        let rect = ui.min_rect().expand(margin);
        let grain = grain_shape(ui, rect, dossier::RADIUS_HUD, Grain::Paper);
        ui.painter().set(under, grain);
        out
    })
}

/// A card inside a panel: a slip of paper lying on the sheet, with cut corners and no outline.
pub fn card_frame() -> Frame {
    Frame::new()
        .fill(color::SURFACE_RAISED)
        .shadow(shadow::SLIP)
        .inner_margin(Margin::same(space::LG as i8))
}

/// Edge-to-edge bar (top bar, sidebar body) without rounded corners.
pub fn bar_frame() -> Frame {
    Frame::new()
        .fill(color::SURFACE_OVERLAY)
        .stroke(Stroke::new(1.0, color::BORDER))
        .inner_margin(Margin::symmetric(space::LG as i8, space::SM as i8))
}

pub fn divider(ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, ink(ui).border);
}

/// A colour square, e.g. a country's map colour.
pub fn swatch(ui: &mut Ui, fill: Color32, side: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    ui.painter().rect(
        rect,
        radius::SM,
        fill,
        Stroke::new(1.0, color::KEYLINE),
        StrokeKind::Inside,
    );
    response
}

/// Small label, e.g. a country status: stamped on paper, a filled chip elsewhere.
pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    badge_at(ui, text, tone, size::SMALL)
}

/// [`badge`] where it is what the place says, one step larger.
pub fn badge_large(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    badge_at(ui, text, tone, size::LABEL)
}

fn badge_at(ui: &mut Ui, text: &str, tone: Tone, size: f32) -> Response {
    let (fg, bg) = match tone {
        Tone::Neutral => (ink(ui).text_muted, ink(ui).hover),
        Tone::Accent => (ink(ui).accent, ink(ui).accent_soft),
        Tone::Danger => (ink(ui).danger, ink(ui).danger_soft),
    };
    let stamped = on_paper(ui);
    let font = if stamped {
        stamp(size)
    } else {
        sans_medium(size)
    };
    let room = ui.available_width() - space::SM * 2.0;
    let galley = ui.painter().layout(text.to_owned(), font, fg, room);
    let size = galley.size() + Vec2::new(space::SM * 2.0, space::XS * 2.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if stamped {
        let line = Stroke::new(1.2, fg);
        ui.painter()
            .rect_stroke(rect, radius::XS, line, StrokeKind::Inside);
    } else {
        ui.painter().rect_filled(rect, radius::SM, bg);
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, fg);
    response
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Danger,
}

// ---------------------------------------------------------------------------------------------
// Buttons

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// The one action the screen is about.
    Primary,
    Secondary,
    /// Quiet action in a list of menu entries.
    Ghost,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Large,
    Medium,
    Small,
}

#[must_use]
pub struct Button<'a> {
    label: &'a str,
    detail: Option<&'a str>,
    variant: Variant,
    size: ButtonSize,
    enabled: bool,
    width: Option<f32>,
    align_left: bool,
    icon: Option<Icon>,
    menu: Option<bool>,
    fold: Option<bool>,
    end: Option<&'a str>,
    faint: bool,
    held: bool,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str, variant: Variant) -> Self {
        Self {
            label,
            detail: None,
            variant,
            size: ButtonSize::Medium,
            enabled: true,
            width: None,
            align_left: false,
            icon: None,
            menu: None,
            fold: None,
            end: None,
            faint: false,
            held: false,
        }
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(label, Variant::Primary)
    }

    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, Variant::Secondary)
    }

    pub fn ghost(label: &'a str) -> Self {
        Self::new(label, Variant::Ghost)
    }

    pub fn danger(label: &'a str) -> Self {
        Self::new(label, Variant::Danger)
    }

    /// A second, smaller line under the label.
    pub fn detail(mut self, detail: Option<&'a str>) -> Self {
        self.detail = detail;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Fixed width; `f32::INFINITY` fills the available width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn align_left(mut self) -> Self {
        self.align_left = true;
        self
    }

    /// An engraving before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The mark of a button that opens a list, after the label.
    pub fn menu(self) -> Self {
        self.opens(false)
    }

    /// [`Self::menu`] of what it opens, which may be `open` now: the triangle points up then.
    pub fn opens(mut self, open: bool) -> Self {
        self.menu = Some(open);
        self
    }

    /// The title of what folds under it, `open` now or not: the mark comes before the label.
    pub fn folds(mut self, open: bool) -> Self {
        self.fold = Some(open);
        self
    }

    /// A short value at the right edge, quieter than the label: the year of a row in a list.
    pub fn end(mut self, end: Option<&'a str>) -> Self {
        self.end = end;
        self
    }

    /// Quieter words: a row that still leads somewhere but waits behind something.
    pub fn faint(mut self, faint: bool) -> Self {
        self.faint = faint;
        self
    }

    /// A button that acts while it is held: egui gives up a press that only clicks after
    /// `max_click_duration`, and one that may drag it keeps until it is let go.
    pub fn held(mut self) -> Self {
        self.held = true;
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let (height, font) = match self.size {
            ButtonSize::Large => (
                control::HEIGHT_LG,
                sans_semibold(lettered(ui, size::BODY_LG)),
            ),
            ButtonSize::Medium => (control::HEIGHT_MD, sans_medium(lettered(ui, size::BODY))),
            ButtonSize::Small => (control::HEIGHT_SM, sans_medium(lettered(ui, size::SMALL))),
        };
        let height = if self.detail.is_some() {
            height + 16.0
        } else {
            height
        };
        let pad = if self.size == ButtonSize::Small {
            space::MD
        } else {
            space::LG + 4.0
        };

        const ICON: f32 = 16.0;
        const MENU: f32 = 8.0;
        const FOLD: f32 = 8.0;
        let folds = self.fold.map_or(0.0, |_| FOLD + space::SM);
        let before = folds + self.icon.map_or(0.0, |_| ICON + space::SM);
        let end = self.end.map(|e| {
            ui.painter()
                .layout_no_wrap(e.to_owned(), sans(size::SMALL), Color32::PLACEHOLDER)
        });
        let after = if self.menu.is_some() {
            MENU + space::SM
        } else {
            end.as_ref().map_or(0.0, |e| e.size().x + space::XL)
        };
        let mut label =
            ui.painter()
                .layout_no_wrap(self.label.to_owned(), font.clone(), Color32::PLACEHOLDER);
        // In a column, a label wider than the column wraps instead of running over what is
        // beside it; the button grows by the extra lines.
        let mut extra_h = 0.0;
        let room = ui.available_width() - pad * 2.0 - before - after;
        if self.width.is_none()
            && !ui.layout().is_horizontal()
            && label.size().x > room
            && room > 4.0 * pad
        {
            let one_line = label.size().y;
            label = ui
                .painter()
                .layout(self.label.to_owned(), font, Color32::PLACEHOLDER, room);
            extra_h = label.size().y - one_line;
        }
        let detail = self.detail.map(|d| {
            ui.painter()
                .layout_no_wrap(d.to_owned(), sans(size::SMALL), Color32::PLACEHOLDER)
        });
        let content_w =
            (label.size().x + before + after).max(detail.as_ref().map_or(0.0, |d| d.size().x));
        let width = match self.width {
            Some(w) if w.is_infinite() => ui.available_width(),
            Some(w) => w,
            None => content_w + pad * 2.0,
        };
        let sense = if self.enabled && self.held {
            Sense::click_and_drag()
        } else if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height + extra_h), sense);
        let (enabled, label_text) = (self.enabled, self.label.to_owned());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, enabled, label_text.clone())
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let hover = ui.ctx().animate_bool_with_time(
            response.id,
            self.enabled && response.hovered(),
            motion::FAST,
        );
        let pressed = self.enabled && response.is_pointer_button_down_on();

        let (fill, fill_hover, stroke, text, sub) = match self.variant {
            Variant::Primary => (
                ink(ui).primary,
                ink(ui).primary_hover,
                Color32::TRANSPARENT,
                ink(ui).on_accent,
                ink(ui).on_accent.gamma_multiply(0.75),
            ),
            Variant::Secondary => (
                ink(ui).raised,
                ink(ui).hover,
                ink(ui).border_strong,
                ink(ui).text,
                ink(ui).text_muted,
            ),
            Variant::Ghost => (
                Color32::TRANSPARENT,
                ink(ui).hover,
                Color32::TRANSPARENT,
                ink(ui).text,
                ink(ui).text_muted,
            ),
            Variant::Danger => (
                ink(ui).danger_soft,
                lerp_color(ink(ui).danger_soft, ink(ui).danger, 0.25),
                ink(ui).danger,
                ink(ui).text,
                ink(ui).text_muted,
            ),
        };
        let mut fill = lerp_color(fill, fill_hover, hover);
        if pressed {
            fill = match self.variant {
                Variant::Primary => ink(ui).primary_pressed,
                _ => ink(ui).sunken,
            };
        }
        let (mut text, mut sub, mut stroke) = (text, sub, stroke);
        if self.faint {
            text = sub;
        }
        if !self.enabled {
            // Flat and without an outline: a raised sheet with one is a button that works.
            fill = match self.variant {
                Variant::Ghost => Color32::TRANSPARENT,
                _ => lerp_color(ink(ui).raised, ink(ui).border, 0.45),
            };
            stroke = Color32::TRANSPARENT;
            text = ink(ui).text_faint;
            sub = ink(ui).text_faint;
        }
        let stroke = if self.enabled && response.has_focus() {
            Stroke::new(1.5, ink(ui).accent)
        } else {
            Stroke::new(1.0, stroke)
        };
        ui.painter()
            .rect(rect, radius::MD, fill, stroke, StrokeKind::Inside);

        let total_h = label.size().y + detail.as_ref().map_or(0.0, |d| d.size().y + 2.0);
        let top = rect.center().y - total_h / 2.0;
        let x_of = |w: f32| {
            if self.align_left {
                rect.left() + pad
            } else {
                rect.center().x - w / 2.0
            }
        };
        let label_w = label.size().x;
        let label_h = label.size().y;
        let left = x_of(label_w + before + after);
        let middle = top + label_h / 2.0;
        if let Some(open) = self.fold {
            let at = egui::pos2(left + FOLD / 2.0, middle);
            crate::icons::fold_mark(ui.painter(), at, open, text);
        }
        if let Some(icon) = self.icon {
            let at = egui::pos2(left + folds + ICON / 2.0, middle);
            crate::icons::paint_icon(
                ui,
                icon,
                Rect::from_center_size(at, Vec2::splat(ICON)),
                text,
            );
        }
        if let Some(open) = self.menu {
            let x = left + before + label_w + space::SM;
            let (base, tip) = if open { (0.3, -0.3) } else { (-0.3, 0.3) };
            let points = vec![
                egui::pos2(x, middle + MENU * base),
                egui::pos2(x + MENU, middle + MENU * base),
                egui::pos2(x + MENU / 2.0, middle + MENU * tip),
            ];
            ui.painter()
                .add(egui::Shape::convex_polygon(points, text, Stroke::NONE));
        }
        ui.painter()
            .galley(egui::pos2(left + before, top), label, text);
        if let Some(e) = end {
            let at = rect.right_center() - Vec2::new(pad + e.size().x, e.size().y / 2.0);
            ui.painter().galley(at, e, sub);
        }
        if let Some(d) = detail {
            let w = d.size().x;
            ui.painter()
                .galley(egui::pos2(x_of(w), top + label_h + 2.0), d, sub);
        }
        if self.enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Inputs

/// Labelled single-line text field. Escape only leaves the field: the field keeps the key
/// (egui would drop the focus before the game reads its keys, and the same Escape would close
/// the window around it), and lets go of the focus itself; a second Escape reaches the window.
pub fn text_field(ui: &mut Ui, value: &mut String, width: f32) -> Response {
    let frame = Frame::new()
        .fill(ink(ui).sunken)
        .stroke(Stroke::new(1.0, ink(ui).border_strong))
        .corner_radius(radius::MD)
        .inner_margin(Margin::symmetric(space::MD as i8, (space::SM + 1.0) as i8));
    let response = frame
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(value)
                    .font(sans(size::BODY))
                    .text_color(ink(ui).text)
                    .frame(Frame::NONE)
                    .desired_width(width - space::MD * 2.0)
                    .event_filter(ESCAPE_KEPT),
            )
        })
        .inner;
    leave_on_escape(ui, &response);
    response
}

/// What a text field keeps of the keyboard: the arrows to move in it, and Escape.
pub const ESCAPE_KEPT: egui::EventFilter = egui::EventFilter {
    horizontal_arrows: true,
    vertical_arrows: false,
    tab: false,
    escape: true,
};

/// A field that keeps Escape ([`ESCAPE_KEPT`]) lets go of the focus on it.
pub fn leave_on_escape(ui: &Ui, response: &Response) {
    if response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        response.surrender_focus();
    }
}

/// A row of mutually exclusive options. Returns true when the value changed.
pub fn segmented<T: PartialEq + Clone>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, String)],
) -> bool {
    segmented_rects(ui, value, options).0
}

/// [`segmented`], also returning where each option was drawn (for key tips over them).
pub fn segmented_rects<T: PartialEq + Clone>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, String)],
) -> (bool, Vec<Rect>) {
    choice(ui, value, options, crate::dossier::Mark::Line)
}

/// The pages of a window: on paper the open one is circled by the red pen, which nothing else is.
/// Also returns where each was drawn.
pub fn page_tabs<T: PartialEq + Clone>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, String)],
) -> (bool, Vec<Rect>) {
    choice(ui, value, options, crate::dossier::Mark::Ring)
}

/// The mark of where a window is taken to be moved: two short lines on the paper, in the middle of
/// `rect`; `lit` under the pointer.
pub fn window_mark(ui: &Ui, rect: egui::Rect, lit: bool) {
    let ink = &crate::surface::PAPER;
    let tint = if lit { ink.accent } else { ink.border_strong };
    let across = egui::Rangef::point(rect.center().x).expand(rect.width() / 4.0);
    for y in [5.0, 9.0] {
        ui.painter()
            .hline(across, rect.top() + y, egui::Stroke::new(1.5, tint));
    }
}

/// Marks a widget that only takes clicks as a place to drag its window by.
fn lets_window_go(response: &Response) {
    let (ctx, id) = (&response.ctx, response.id.with("moves-window"));
    ctx.data_mut(|d| d.insert_temp(id, true));
}

/// Whether the button of the pointer went down, this frame, on what a window is moved by: `parts`
/// of its own, its page tabs, and what takes neither clicks nor drags. Not on a control.
pub fn window_pressed(ui: &Ui, parts: &[&Response]) -> bool {
    let ctx = ui.ctx();
    if !ctx.input(|i| i.pointer.primary_pressed()) {
        return false;
    }
    let under: Vec<egui::Id> = ctx.interaction_snapshot(|s| s.hovered.iter().copied().collect());
    let own = |id: &egui::Id| parts.iter().any(|p| p.id == *id);
    under.iter().any(own)
        && under.iter().all(|id| {
            own(id)
                || ctx.data(|d| d.get_temp::<bool>(id.with("moves-window")).is_some())
                || ctx
                    .read_response(*id)
                    .is_none_or(|r| !r.sense.interactive())
        })
}

fn choice<T: PartialEq + Clone>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, String)],
    mark: crate::dossier::Mark,
) -> (bool, Vec<Rect>) {
    let mut changed = false;
    let mut rects = Vec::with_capacity(options.len());
    let paper = on_paper(ui);
    // On paper the options lie on the sheet itself, in the same places.
    let (well, edge) = if paper {
        (Color32::TRANSPARENT, Color32::TRANSPARENT)
    } else {
        (ink(ui).sunken, ink(ui).border)
    };
    let frame = Frame::new()
        .fill(well)
        .stroke(Stroke::new(1.0, edge))
        .corner_radius(radius::MD)
        .inner_margin(Margin::same(3));
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XXS;
            for (option, label) in options {
                let selected = *value == *option;
                let galley = ui.painter().layout_no_wrap(
                    label.clone(),
                    sans_medium(size::LABEL),
                    Color32::PLACEHOLDER,
                );
                let size = Vec2::new(galley.size().x + space::LG * 2.0, control::HEIGHT_SM);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                rects.push(rect);
                if mark == crate::dossier::Mark::Ring {
                    lets_window_go(&response);
                }
                let text = label.clone();
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::RadioButton,
                        true,
                        selected,
                        text.clone(),
                    )
                });
                let hover = response.hovered();
                if paper {
                    crate::dossier::paint_choice(
                        ui,
                        rect,
                        galley,
                        mark,
                        selected,
                        hover || response.has_focus(),
                    );
                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                        && !selected
                    {
                        *value = option.clone();
                        changed = true;
                    }
                    continue;
                }
                let (fill, text) = if selected {
                    (ink(ui).accent_soft, ink(ui).accent)
                } else if hover {
                    (ink(ui).hover, ink(ui).text)
                } else {
                    (Color32::TRANSPARENT, ink(ui).text_muted)
                };
                ui.painter().rect_filled(rect, radius::SM, fill);
                if selected {
                    ui.painter().rect_stroke(
                        rect,
                        radius::SM,
                        Stroke::new(1.0, ink(ui).accent.gamma_multiply(0.6)),
                        StrokeKind::Inside,
                    );
                }
                ui.painter()
                    .galley(rect.center() - galley.size() / 2.0, galley, text);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                    && !selected
                {
                    *value = option.clone();
                    changed = true;
                }
            }
        });
    });
    (changed, rects)
}

/// On/off switch.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let size = Vec2::new(40.0, 22.0);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id, *on, motion::FAST * 1.5);
    let track = lerp_color(ink(ui).sunken, ink(ui).accent_soft, t);
    let border = lerp_color(ink(ui).border_strong, ink(ui).accent, t);
    ui.painter().rect(
        rect,
        CornerRadius::same(11),
        track,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    let knob = lerp_color(ink(ui).text_muted, ink(ui).accent, t);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 7.5, knob);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Caption above a control, with an optional hint below it.
pub fn field<R>(ui: &mut Ui, label: &str, hint: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = space::XS + 2.0;
        caption(ui, label);
        let r = add(ui);
        if let Some(hint) = hint {
            small(ui, hint);
        }
        r
    })
    .inner
}

// ---------------------------------------------------------------------------------------------
// Data display

/// Label on the left, value on the right. A value in words may be too long for the line in the typed
/// letter, which is wide: it goes in the text's letter then, and under the label if that is not
/// enough. It never runs into the label nor past the sheet.
pub fn stat_row(ui: &mut Ui, label: &str, value: &str) {
    stat_row_label(ui, label, value);
}

/// [`stat_row`], for [`noted`]: gives back the label.
pub fn stat_row_label(ui: &mut Ui, label: &str, value: &str) -> Response {
    let plain = sans_medium(sized(ui, size::BODY));
    let typed = figure(ui, plain.clone());
    let width = |text: &str, font: &FontId| {
        let galley = ui
            .painter()
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
        galley.size().x
    };
    let room = ui.available_width() - width(label, &sans(sized(ui, size::BODY))) - space::MD;
    let beside = [&typed, &plain]
        .into_iter()
        .find(|f| width(value, f) <= room);
    let name = RichText::new(label)
        .font(sans(sized(ui, size::BODY)))
        .color(ink(ui).text_muted);
    let text = |font: &FontId| RichText::new(value).font(font.clone()).color(ink(ui).text);
    if let Some(font) = beside {
        let text = text(font);
        ui.horizontal(|ui| {
            let label = ui.label(name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(text);
            });
            label
        })
        .inner
    } else {
        let text = text(&plain);
        let label = ui.label(name);
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
            ui.add(egui::Label::new(text).wrap());
        });
        label
    }
}

/// The largest size, from the headline's down to the body's, at which `value` fits in `width`.
fn stat_size(ui: &Ui, value: &str, width: f32) -> f32 {
    let mut size = size::STAT;
    while size > size::BODY
        && ui
            .painter()
            .layout_no_wrap(
                value.to_owned(),
                figure(ui, sans_semibold(size)),
                ink(ui).text,
            )
            .size()
            .x
            > width
    {
        size -= 1.0;
    }
    size.max(size::BODY)
}

/// A line of a list of small facts: "Name ........ value", the name wrapping and
/// the value pinned right.
pub fn stat_line(ui: &mut Ui, left: &str, right: &str, tip: &str) {
    let width = ui.available_width();
    let i = ink(ui);
    // Only the numbers are typed: a value in words would take the name's room.
    let font = sans_medium(sized(ui, size::SMALL));
    let font = if right.chars().any(|c| c.is_ascii_digit()) {
        figure(ui, font)
    } else {
        font
    };
    let right_g = ui.painter().layout_no_wrap(right.to_owned(), font, i.text);
    let left_w = (width - right_g.size().x - space::MD).max(60.0);
    let font = sans(sized(ui, size::SMALL));
    let left_g = ui
        .painter()
        .layout(left.to_owned(), font, i.text_muted, left_w);
    let h = left_g.size().y.max(right_g.size().y);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    let label = format!("{left}: {right}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
    ui.painter().galley(rect.min, left_g, i.text_muted);
    let at = pos2(rect.right() - right_g.size().x, rect.top());
    ui.painter().galley(at, right_g, i.text);
    if !tip.is_empty() {
        response.on_hover_text(tooltip_text(tip));
    }
}

/// A headline number: caption, value, detail.
pub fn stat_block(ui: &mut Ui, label: &str, value: &str, detail: Option<&str>) {
    stat_block_label(ui, label, value, detail);
}

/// The height of a [`stat_block`] with no detail whose caption is the tallest of `captions`.
pub(crate) fn stat_height(ui: &Ui, captions: &[String]) -> f32 {
    // Digits differ a little in width: a caption that nearly fills its line counts as over it.
    const SLACK: f32 = 4.0;
    let width = ui.available_width() - SLACK;
    let tallest = captions.iter().map(|text| {
        let mut job = caption_at(text, ink(ui).text_faint, sized(ui, size::CAPTION));
        job.wrap.max_width = width;
        ui.painter().layout_job(job).size().y
    });
    let font = figure(ui, sans_semibold(size::STAT));
    let value = ui
        .painter()
        .layout_no_wrap("0".to_owned(), font, ink(ui).text);
    tallest.fold(0.0, f32::max) + space::XXS + value.size().y
}

/// [`stat_block`], for [`noted`]: gives back the caption.
pub fn stat_block_label(ui: &mut Ui, label: &str, value: &str, detail: Option<&str>) -> Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = space::XXS;
        let label = caption(ui, label);
        // A number never wraps nor ends in an ellipsis: "US$ 35,3 bilhões" stays on one line, and
        // a longer one ("US$ 1.299 bilhões") gets smaller rather than run over the next block.
        let size = stat_size(ui, value, ui.available_width());
        ui.add(
            egui::Label::new(
                RichText::new(value)
                    .font(figure(ui, sans_semibold(size)))
                    .color(ink(ui).text),
            )
            .extend(),
        );
        if let Some(d) = detail {
            ui.label(
                RichText::new(d)
                    .font(sans(size::SMALL))
                    .color(ink(ui).text_muted),
            );
        }
        label
    })
    .inner
}

/// Selectable list row with a colour mark, title, subtitle and trailing text.
pub struct ListRow<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub trailing: &'a str,
    pub mark: Option<Color32>,
    /// Image shown instead of the colour mark, e.g. a flag (3:2).
    pub image: Option<egui::TextureId>,
    pub selected: bool,
}

impl ListRow<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        let height = 62.0;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
        let title = self.title.to_owned();
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title.clone()));
        let hover = ui
            .ctx()
            .animate_bool_with_time(response.id, response.hovered(), motion::FAST);
        let fill = if self.selected {
            ink(ui).accent_soft
        } else {
            lerp_color(ink(ui).raised, ink(ui).hover, hover)
        };
        let stroke = if self.selected {
            Stroke::new(1.0, ink(ui).accent.gamma_multiply(0.7))
        } else {
            Stroke::new(1.0, ink(ui).border)
        };
        let painter = ui.painter();
        painter.rect(rect, radius::MD, fill, stroke, StrokeKind::Inside);
        let mut x = rect.left() + space::LG;
        if let Some(tex) = self.image {
            let r = Rect::from_center_size(
                egui::pos2(x + 15.0, rect.center().y),
                Vec2::new(30.0, 20.0),
            );
            painter.image(
                tex,
                r,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            painter.rect_stroke(
                r,
                radius::SM,
                Stroke::new(1.0, color::KEYLINE),
                StrokeKind::Inside,
            );
            x += 30.0 + space::MD;
        } else if let Some(mark) = self.mark {
            let r = Rect::from_center_size(egui::pos2(x + 9.0, rect.center().y), Vec2::splat(18.0));
            painter.rect(
                r,
                radius::SM,
                mark,
                Stroke::new(1.0, color::KEYLINE),
                StrokeKind::Inside,
            );
            x += 18.0 + space::MD;
        }
        // Each text on one line, cut with an ellipsis where it would run into the next; the
        // whole of a cut text shows on hover.
        let one_line = |text: &str, font: egui::FontId, color: Color32, width: f32| {
            let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
            job.wrap = egui::text::TextWrapping {
                max_width: width.max(1.0),
                max_rows: 1,
                break_anywhere: true,
                overflow_character: Some('…'),
            };
            painter.layout_job(job)
        };
        let right = rect.right() - space::LG;
        let trailing = one_line(
            self.trailing,
            sans(size::SMALL),
            ink(ui).text_faint,
            (right - x) * 0.45,
        );
        let title = one_line(
            self.title,
            sans_semibold(size::BODY),
            ink(ui).text,
            right - trailing.size().x - space::MD - x,
        );
        let subtitle = one_line(
            self.subtitle,
            sans(size::SMALL),
            ink(ui).text_muted,
            right - x,
        );
        let cut = title.elided || subtitle.elided || trailing.elided;
        painter.galley(egui::pos2(x, rect.top() + 12.0), title, ink(ui).text);
        painter.galley(
            egui::pos2(x, rect.top() + 34.0),
            subtitle,
            ink(ui).text_muted,
        );
        painter.galley(
            egui::pos2(right - trailing.size().x, rect.top() + 14.0),
            trailing,
            ink(ui).text_faint,
        );
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if cut {
            let full = format!("{}\n{}\n{}", self.title, self.subtitle, self.trailing);
            response.on_hover_text(tooltip_text(&full))
        } else {
            response
        }
    }
}

/// Tooltip text in the kit's style.
pub fn tooltip_text(text: &str) -> WidgetText {
    RichText::new(text)
        .font(sans(size::SMALL))
        .color(color::TEXT)
        .into()
}

/// One entry of a legend: room for its mark, given back for the caller to draw it, and its words.
/// Entries follow one another in a wrapped row, each kept whole.
pub fn legend_item(ui: &mut Ui, mark: Vec2, text: &str, tip: &str) -> Rect {
    let galley =
        (ui.painter()).layout_no_wrap(text.to_owned(), sans(sized(ui, size::SMALL)), ink(ui).text);
    let room = Vec2::new(
        mark.x + space::SM + galley.size().x + space::SM,
        mark.y.max(galley.size().y),
    );
    let (rect, response) = ui.allocate_exact_size(room, Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let left = rect.left_center();
    let at = pos2(left.x + mark.x + space::SM, left.y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, ink(ui).text);
    if !tip.is_empty() {
        response.on_hover_text(tooltip_text(tip));
    }
    Rect::from_min_size(pos2(left.x, left.y - mark.y / 2.0), mark)
}

/// Vertical gap from the spacing scale.
pub fn gap(ui: &mut Ui, size: f32) {
    ui.add_space(size);
}

/// Paints an overlay panel's background into a fixed rectangle, for layouts that place the
/// panel's sections themselves (sidebars with a pinned footer).
pub fn paint_overlay(ui: &Ui, rect: Rect) {
    let painter = ui.painter();
    painter.add(shadow::DOSSIER.as_shape(rect, dossier::RADIUS_HUD));
    painter.rect(
        rect,
        dossier::RADIUS_HUD,
        color::SURFACE_OVERLAY,
        Stroke::new(1.0, dossier::FOLDER_EDGE),
        StrokeKind::Inside,
    );
    paint_grain(ui, rect, dossier::RADIUS_HUD, Grain::Paper);
}

/// Paints a window's background: a sheet on its manila card.
pub fn paint_sheet(ui: &Ui, rect: Rect) {
    let painter = ui.painter();
    paint_card(ui, rect);
    let sheet = rect.shrink(SHEET_EDGE);
    painter.rect_filled(sheet, radius::XS, dossier::PAPER);
    paint_grain(ui, sheet, radius::XS, Grain::Paper);
}

/// The card showing around the sheet of a window without tabs.
const SHEET_EDGE: f32 = 7.0;

/// Paints a bare piece of the folder's card, for what is written on the card itself.
pub fn paint_card(ui: &Ui, rect: Rect) {
    let painter = ui.painter();
    painter.add(shadow::DOSSIER.as_shape(rect, dossier::RADIUS_FOLDER));
    painter.rect(
        rect,
        dossier::RADIUS_FOLDER,
        dossier::FOLDER,
        Stroke::new(1.0, dossier::FOLDER_EDGE),
        StrokeKind::Inside,
    );
    paint_grain(ui, rect, dossier::RADIUS_FOLDER, Grain::Card);
}

/// Horizontal rule across a panel, at `y`.
pub fn paint_rule(ui: &Ui, rect: Rect, y: f32) {
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(1.0, ink(ui).border));
}

/// The light rule under one row of a list.
pub fn paint_row_rule(ui: &Ui, row: Rect) {
    let faint = Stroke::new(1.0, ink(ui).border.gamma_multiply(0.5));
    ui.painter().hline(row.x_range(), row.bottom(), faint);
}

/// The head of a lever the government may fix: its name on the left and, on the right, the
/// choice between the historical rule and a value fixed by the government. Returns whether the
/// choice changed and the rectangles of the two options (for key tips).
pub fn lever_header(
    ui: &mut Ui,
    label: &str,
    fixed: &mut bool,
    rule_label: &str,
    fixed_label: &str,
) -> (bool, Vec<Rect>) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .font(sans_medium(size::BODY))
                .color(ink(ui).text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Added from the right: the fixed option first, so the pair reads "rule | fixed".
            let options = [
                (true, fixed_label.to_owned()),
                (false, rule_label.to_owned()),
            ];
            let (changed, mut rects) = segmented_rects(ui, fixed, &options);
            rects.reverse();
            (changed, rects)
        })
        .inner
    })
    .inner
}

/// The line under a lever's head: what the rule gives now, muted, and the note that comes with
/// a fixed value (its limits, what it does), when there is one.
pub fn lever_rule_line(ui: &mut Ui, rule: &str, note: Option<&str>) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(rule)
                .font(sans(size::SMALL))
                .color(ink(ui).text_muted),
        )
        .wrap(),
    );
    if let Some(n) = note {
        ui.add(
            egui::Label::new(
                egui::RichText::new(n)
                    .font(sans(size::SMALL))
                    .color(ink(ui).text_faint),
            )
            .wrap(),
        );
    }
}

/// [`Ui::columns`] whose columns lay out top-down without justifying: a wrapped paragraph keeps
/// its words at their spacing instead of stretching each line to the column's edge.
pub fn columns<R>(ui: &mut Ui, n: usize, add: impl FnOnce(&mut [Ui]) -> R) -> R {
    columns_by(ui, &vec![1.0; n], add)
}

/// [`columns`] whose widths go by `shares` of the room.
pub fn columns_by<R>(ui: &mut Ui, shares: &[f32], add: impl FnOnce(&mut [Ui]) -> R) -> R {
    let spacing = ui.spacing().item_spacing.x;
    let total_spacing = spacing * (shares.len() as f32 - 1.0);
    let unit = (ui.available_width() - total_spacing) / shares.iter().sum::<f32>();
    let top_left = ui.cursor().min;
    let mut x = 0.0;
    let mut cols: Vec<Ui> = shares
        .iter()
        .map(|share| {
            let width = unit * share;
            let pos = top_left + egui::vec2(x, 0.0);
            x += width + spacing;
            let rect =
                egui::Rect::from_min_max(pos, egui::pos2(pos.x + width, ui.max_rect().bottom()));
            let mut c = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            c.set_width(width);
            c
        })
        .collect();
    let out = add(&mut cols[..]);
    // How far the contents outgrow a column's share, over the whole row.
    let mut widest = unit;
    let mut tallest = 0.0f32;
    for (c, share) in cols.iter().zip(shares) {
        widest = widest.max(c.min_rect().width() / share);
        tallest = tallest.max(c.min_size().y);
    }
    let size = egui::vec2(
        ui.available_width()
            .max(total_spacing + widest * shares.iter().sum::<f32>()),
        tallest,
    );
    ui.advance_cursor_after_rect(egui::Rect::from_min_size(top_left, size));
    out
}
