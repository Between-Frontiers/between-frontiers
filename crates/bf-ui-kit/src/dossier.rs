//! The mid-century folder: a manila card around a sheet of paper, with a tab that carries its icon,
//! and what is written on the sheet (stamped headings, hatched bars, double lines under a total,
//! the choice in force circled with a red pen).
//!
//! Everything is painted as vectors, a mesh or two per piece: no texture, nothing kept between
//! frames, but for how tall a page wants to be ([`page_need`]). The sheet has no ruled lines, because
//! figures scroll all over it.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, Galley, Mesh, Pos2, Rect, Response, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};

use crate::components::lerp_color;
use crate::icons::{Icon, paint_icon};
use crate::surface::PAPER as SHEET;
use crate::texture::{Grain, paint_grain};
use crate::theme::{sans, sans_medium, stamp};
use crate::tokens::{dossier as d, shadow, size, space};

/// Height of the strip over the card where the folder's tab stands.
pub const TABS_H: f32 = 32.0;
/// The card showing around the sheet, at the sides and the foot.
pub const CARD_EDGE: f32 = 14.0;
/// Width of the folder's tab, and the side of the icon on it.
const ICON_TAB_W: f32 = 56.0;
const ICON_SIDE: f32 = 22.0;
/// In a rack: how high a folder's tab stands over its card, and how far the open one is pulled out.
const RACK_TAB: f32 = 5.0;
pub const RACK_PULL: f32 = 6.0;

/// Where the parts of a folder lie in its window's rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Folder {
    pub tabs: Rect,
    pub card: Rect,
    /// The sheet, flush with the card's top so that the tab runs into it.
    pub sheet: Rect,
}

impl Folder {
    pub fn of(rect: Rect) -> Self {
        let top = rect.top() + TABS_H;
        let sheet = Rect::from_min_max(
            pos2(rect.left() + CARD_EDGE, top),
            rect.max - Vec2::splat(CARD_EDGE),
        );
        Self {
            tabs: Rect::from_min_max(
                pos2(sheet.left() + space::SM, rect.top()),
                pos2(sheet.right(), top),
            ),
            card: Rect::from_min_max(pos2(rect.left(), top), rect.max),
            sheet,
        }
    }

    /// The part of the sheet to write on.
    pub fn page(&self) -> Rect {
        let mut page = self.sheet.shrink2(vec2(space::LG, space::SM + space::XXS));
        page.min.y = self.sheet.top() + space::LG;
        page
    }

    /// Paints the card and the sheet; its tab comes with [`icon_tab`].
    pub fn paint(&self, ui: &Ui) {
        let painter = ui.painter();
        painter.add(shadow::DOSSIER.as_shape(self.card, d::RADIUS_FOLDER));
        painter.rect(
            self.card,
            d::RADIUS_FOLDER,
            d::FOLDER,
            Stroke::new(1.0, d::FOLDER_EDGE),
            StrokeKind::Inside,
        );
        paint_grain(ui, self.card, d::RADIUS_FOLDER, Grain::Card);
        painter.rect_filled(self.sheet, 0, d::PAPER);
        paint_grain(ui, self.sheet, 0, Grain::Paper);
    }
}

/// The folder's one tab, over the left end of its sheet, with nothing on it: a folder that is not
/// one of the screens.
pub fn blank_tab(ui: &Ui, strip: Rect) -> Rect {
    let rect = Rect::from_min_size(strip.min, vec2(ICON_TAB_W, strip.height() + 1.0));
    ui.painter().rect_filled(rect, tab_corners(), d::PAPER);
    rect
}

/// The folder's one tab with the icon it is known by.
pub fn icon_tab(ui: &Ui, strip: Rect, icon: Icon) {
    let rect = blank_tab(ui, strip);
    let at = Rect::from_center_size(rect.center(), Vec2::splat(ICON_SIDE));
    paint_icon(ui, icon, at, d::INK);
}

fn tab_corners() -> CornerRadius {
    CornerRadius {
        nw: d::RADIUS_TAB,
        ne: d::RADIUS_TAB,
        sw: 0,
        se: 0,
    }
}

/// A folder standing in a rack, closed: a manila card with its tab and its icon. The open one is
/// pulled out, showing its paper.
pub fn rack_folder(ui: &mut Ui, rect: Rect, icon: Icon, name: &str, open: bool) -> Response {
    let id = ui.make_persistent_id(("rack", name));
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
    let lit = response.hovered() || response.has_focus();
    let at = if open {
        rect.translate(vec2(RACK_PULL, 0.0))
    } else {
        rect
    };
    let tab = Rect::from_min_size(at.min, vec2(at.width() * 0.45, RACK_TAB + 4.0));
    let card = at.with_min_y(at.top() + RACK_TAB);
    let fill = match (open, lit) {
        (true, _) => d::PAPER,
        (false, true) => d::FOLDER_HOVER,
        (false, false) => d::FOLDER,
    };
    let edge = Stroke::new(1.0, d::FOLDER_EDGE);
    let painter = ui.painter();
    painter.add(shadow::DOSSIER.as_shape(card, d::RADIUS_FOLDER));
    painter.rect(tab, tab_corners(), d::FOLDER_TAB, edge, StrokeKind::Inside);
    painter.rect(card, d::RADIUS_FOLDER, fill, edge, StrokeKind::Inside);
    if response.has_focus() {
        let line = Stroke::new(1.5, d::STAMP);
        painter.rect_stroke(card, d::RADIUS_FOLDER, line, StrokeKind::Outside);
    }
    let ink = if open { d::STAMP } else { d::INK };
    let square = Rect::from_center_size(card.center(), Vec2::splat(ICON_SIDE));
    paint_icon(ui, icon, square, ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Height over which a page fades where it goes on past the edge, and the part of it, at the very
/// edge, that is bare paper: no line shows cut in half.
const FADE_H: f32 = 36.0;
const FADE_BARE: f32 = 10.0;

/// What the heads of a table that stay in view tell the page they are on: where they start.
fn held() -> egui::Id {
    egui::Id::unique("bf.held-heads")
}

/// The page under way in [`scroll`] fades at its top no further than `top`, where the heads of a
/// table are that stay in view: held there, or about to be.
pub(crate) fn hold(ui: &Ui, top: f32) {
    if top < ui.clip_rect().top() + FADE_H {
        ui.data_mut(|d| d.insert_temp(held(), top));
    }
}

/// What scrolls on a sheet, in all the height left: a thin bar whenever something is hidden, and
/// the page fading into the paper on the side where it goes on, so that no line shows cut in half.
pub fn scroll(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui)) {
    // The pages of the folder leave the bar its room themselves.
    let room = std::mem::take(&mut ui.spacing_mut().scroll.floating_allocated_width);
    let out = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().scroll.floating_allocated_width = room;
            add(ui)
        });
    ui.spacing_mut().scroll.floating_allocated_width = room;
    let view = out.inner_rect;
    // The bar keeps its place at the right.
    let bar = ui.spacing().scroll.bar_width + 2.0;
    let (above, below) = hidden(
        out.state.clamped_offset().y,
        out.content_size.y,
        view.height(),
    );
    let x = egui::Rangef::new(view.left() - 4.0, view.right() - bar);
    let top = ui.data_mut(|d| d.remove_temp::<f32>(held()));
    // Rows go under the heads by themselves, and the heads do not fade.
    let room = top.map_or(FADE_H, |t| (t - view.top()).clamp(0.0, FADE_H));
    if above > 0.5 && room > 0.5 {
        fade(ui, x, (view.top(), room), (above / FADE_BARE).min(1.0));
    }
    if below > 0.5 {
        let strength = (below / FADE_BARE).min(1.0);
        fade(ui, x, (view.bottom(), -FADE_H), strength);
    }
}

/// The line between two columns of a page.
pub fn divider_v(ui: &Ui, x: f32, down: std::ops::RangeInclusive<f32>) {
    ui.painter().vline(x, down, Stroke::new(1.0, SHEET.border));
}

/// The room under a line for it to show whole over the fade of a page that goes on.
pub const CLEAR: f32 = FADE_H;

/// How much of a page of height `content` lies above and below a view of height `view`.
fn hidden(offset: f32, content: f32, view: f32) -> (f32, f32) {
    (offset.max(0.0), (content - view - offset).max(0.0))
}

/// Fades the page from its `edge` over `deep`, negative upwards.
fn fade(ui: &Ui, x: egui::Rangef, (edge, deep): (f32, f32), strength: f32) {
    let full = d::PAPER.gamma_multiply(strength);
    let mut mesh = Mesh::default();
    for (depth, c) in [
        (0.0, full),
        (FADE_BARE / FADE_H, full),
        (1.0, Color32::TRANSPARENT),
    ] {
        let y = edge + deep * depth;
        mesh.colored_vertex(pos2(x.min, y), c);
        mesh.colored_vertex(pos2(x.max, y), c);
    }
    for k in [0, 2] {
        mesh.add_triangle(k, k + 1, k + 3);
        mesh.add_triangle(k, k + 3, k + 2);
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// The folder's title, stamped.
pub fn stamped_title(ui: &mut Ui, text: &str) -> Response {
    ui.label(
        RichText::new(text)
            .font(stamp(d::size::TITLE))
            .color(SHEET.text),
    )
}

/// [`stamped_title`] in the room left on its line: a smaller letter where the whole one does not
/// fit, down to that of a section.
pub fn stamped_title_within(ui: &mut Ui, text: &str) -> Response {
    let whole = d::size::TITLE;
    let galley = (ui.painter()).layout_no_wrap(text.to_owned(), stamp(whole), SHEET.text);
    let fits = (ui.available_width() / galley.size().x.max(1.0)).min(1.0);
    let letter = (whole * fits).floor().max(d::size::SECTION);
    let text = RichText::new(text).font(stamp(letter)).color(SHEET.text);
    ui.add(egui::Label::new(text).truncate())
}

/// The heading of a section, stamped in blue.
pub fn section(ui: &mut Ui, text: &str) -> Response {
    let name = ui.label(
        RichText::new(text)
            .font(stamp(crate::surface::sized(ui, d::size::SECTION)))
            .color(d::INK_HEADING),
    );
    crate::names_a_board(name)
}

/// How [`paint_choice`] marks the option in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// The red pen's ring: the page of the folder that is open. The only other thing it goes round is
    /// the method the government fixed ([`crate::methods`]).
    Ring,
    /// A thick line in the common ink: a filter, a mode, a value.
    Line,
}

/// Width of the line under the option in force.
const IN_FORCE_W: f32 = 3.0;

/// An option of a choice: marked as `mark` says when it is in force, thinly underlined when it is
/// not. Red is left to the open page and to what goes wrong.
/// `label` is laid out with [`Color32::PLACEHOLDER`].
pub(crate) fn paint_choice(
    ui: &Ui,
    rect: Rect,
    label: Arc<Galley>,
    mark: Mark,
    in_force: bool,
    lit: bool,
) {
    let painter = ui.painter();
    let at = rect.center() - label.size() / 2.0;
    if in_force && mark == Mark::Ring {
        painter.add(Shape::mesh(pen_ring(rect, seed_of(label.text()))));
        painter.galley(at, label, d::STAMP);
        return;
    }
    if lit {
        painter.rect_filled(rect, 0, SHEET.hover);
    }
    let (line, words) = match (in_force, mark) {
        (true, _) => (Stroke::new(IN_FORCE_W, SHEET.text), SHEET.text),
        // Beside a thick line the others step back; a page not open is a link like any other.
        (false, Mark::Line) => (Stroke::new(1.0, d::CONTROL_BORDER), SHEET.text_muted),
        (false, Mark::Ring) => (Stroke::new(1.0, d::CONTROL_BORDER), SHEET.text),
    };
    painter.hline(
        rect.shrink(space::XS).x_range(),
        rect.bottom() - line.width / 2.0 - 0.5,
        line,
    );
    painter.galley(at, label, words);
}

/// A number that is always the same for the same words: each option keeps its own ring.
pub(crate) fn seed_of(text: &str) -> u32 {
    text.bytes().fold(0x811C_9DC5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// Points along a ring, and how far apart it starts and ends.
const RING_POINTS: usize = 96;
/// Width of the pen in the middle of the stroke, and of the soft edge on each side.
const PEN_W: f32 = 1.9;
const PEN_SOFT: f32 = 0.8;

/// The line a red pen leaves when it circles what lies in `rect`: one open stroke, a little over a
/// turn, that starts inside, ends outside and never closes. Between an ellipse and a rounded box,
/// so that a long label does not get pointed ends. `seed` changes the hand, not the shape.
fn pen_line(rect: Rect, seed: u32) -> Vec<Pos2> {
    use std::f32::consts::TAU;
    let pick = |k: u32| (seed.rotate_left(k * 7) & 0xFF) as f32 / 255.0;
    let half = rect.size() / 2.0 - vec2(1.5, 1.5);
    // The longer the label, the flatter the top and the foot; the ends stay round.
    let flat = 2.0 + 0.45 * (2.0 * half.x / half.y - 2.0).clamp(0.0, 8.0);
    let start = -0.17 * TAU + 0.05 * TAU * pick(0);
    let turn = TAU * (1.07 + 0.05 * pick(1));
    let (p1, p2) = (TAU * pick(2), TAU * pick(3));
    // A slight slant, less on a long label: its ends must not come over the words.
    let tilt = (0.012 + 0.012 * pick(4)).min(1.2 / half.x);
    let at = |s: f32| {
        // Against the clock, as a right hand does.
        let t = start - turn * s;
        let (sin, cos) = t.sin_cos();
        let x = cos.signum() * cos.abs().powf(2.0 / flat);
        let y = sin.signum() * sin.abs().powf(2.0 / 2.7);
        let shake = 0.45 * (2.0 * t + p1).sin() + 0.35 * (3.0 * t + p2).sin();
        // From just inside to just outside.
        let out = shake - 1.3 + 2.6 * s;
        let p = vec2(x * (half.x + out), y * (half.y + out * 0.8));
        rect.center() + vec2(p.x + p.y * tilt, p.y - p.x * tilt)
    };
    // The curve runs fast over the flat parts: spread the points evenly along it.
    let fine: Vec<Pos2> = (0..=4 * RING_POINTS)
        .map(|k| at(k as f32 / (4 * RING_POINTS) as f32))
        .collect();
    let mut run = vec![0.0];
    for w in fine.windows(2) {
        run.push(run[run.len() - 1] + w[0].distance(w[1]));
    }
    let whole = run[run.len() - 1];
    let mut i = 0;
    (0..=RING_POINTS)
        .map(|k| {
            let want = whole * k as f32 / RING_POINTS as f32;
            while i + 2 < run.len() && run[i + 1] < want {
                i += 1;
            }
            let step = (run[i + 1] - run[i]).max(f32::EPSILON);
            fine[i].lerp(fine[i + 1], ((want - run[i]) / step).clamp(0.0, 1.0))
        })
        .collect()
}

/// [`pen_line`] as ink: thin where the pen lands and lifts, fuller between.
pub(crate) fn pen_ring(rect: Rect, seed: u32) -> Mesh {
    let line = pen_line(rect, seed);
    let last = line.len() - 1;
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(4 * line.len());
    mesh.reserve_triangles(6 * last);
    let phase = (seed & 0xFF) as f32;
    for (k, p) in line.iter().enumerate() {
        let along = line[(k + 1).min(last)] - line[k.saturating_sub(1)];
        let side = along.normalized().rot90();
        let s = k as f32 / last as f32;
        let landing = (s / 0.10).min((1.0 - s) / 0.16).min(1.0);
        let press = 1.0 + 0.16 * (11.0 * s + phase).sin();
        let core = PEN_W * press * (0.35 + 0.65 * landing) / 2.0;
        for (off, c) in [
            (-core - PEN_SOFT, Color32::TRANSPARENT),
            (-core, d::STAMP),
            (core, d::STAMP),
            (core + PEN_SOFT, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(*p + side * off, c);
        }
        if k > 0 {
            let b = 4 * k as u32;
            for j in 0..3 {
                mesh.add_triangle(b - 4 + j, b - 3 + j, b + j);
                mesh.add_triangle(b - 3 + j, b + j, b + j + 1);
            }
        }
    }
    mesh
}

/// Distance between the strokes of a hatched bar, and their width.
const HATCH_STEP: f32 = 4.0;
const HATCH_W: f32 = 1.4;

/// A bar hatched as with a pen: `fill` with slanted lighter strokes. One mesh.
pub fn hatched_bar(ui: &Ui, rect: Rect, fill: Color32) {
    if rect.width() < 0.5 || !ui.is_rect_visible(rect) {
        return;
    }
    let light = if fill == d::INK_HEADING {
        d::INK_HEADING_HATCH
    } else if fill == d::STAMP {
        d::STAMP_HATCH
    } else {
        lerp_color(fill, d::PAPER, 0.4)
    };
    ui.painter().add(Shape::mesh(hatch(rect, fill, light)));
}

/// The other half of a pair told apart without its colour: the strokes alone on a pale ground,
/// beside a bar filled whole with `ink`.
pub(crate) fn pale_bar(ui: &Ui, rect: Rect, ink: Color32) {
    if rect.width() < 0.5 || !ui.is_rect_visible(rect) {
        return;
    }
    let ground = lerp_color(ink, crate::surface::ink(ui).raised, 0.85);
    ui.painter().add(Shape::mesh(hatch(rect, ground, ink)));
    let line = Stroke::new(1.0, ink);
    ui.painter()
        .rect_stroke(rect, 0, line, egui::StrokeKind::Inside);
}

fn hatch(rect: Rect, fill: Color32, light: Color32) -> Mesh {
    let slant = rect.height();
    // A stroke keeps inside the bar: the first starts at its left, the last ends at its right.
    let room = rect.width() - slant - HATCH_W;
    let strokes = if room < 0.0 {
        0
    } else {
        (room / HATCH_STEP) as usize + 1
    };
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(4 * (strokes + 1));
    mesh.reserve_triangles(2 * (strokes + 1));
    let mut quad = |corners: [Pos2; 4], c: Color32| {
        let base = mesh.vertices.len() as u32;
        for p in corners {
            mesh.colored_vertex(p, c);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    };
    quad(
        [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ],
        fill,
    );
    for k in 0..strokes {
        let x = rect.left() + k as f32 * HATCH_STEP;
        quad(
            [
                pos2(x + slant, rect.top()),
                pos2(x + slant + HATCH_W, rect.top()),
                pos2(x + HATCH_W, rect.bottom()),
                pos2(x, rect.bottom()),
            ],
            light,
        );
    }
    mesh
}

/// The lines around a total: one above, two below. They lie on the edges of `rect`.
pub fn total_lines(ui: &Ui, rect: Rect) {
    let painter = ui.painter();
    for (y, width) in [
        (rect.top(), 1.2),
        (rect.bottom() - 1.5, 1.0),
        (rect.bottom() + 1.0, 1.0),
    ] {
        painter.hline(rect.x_range(), y, Stroke::new(width, d::INK));
    }
}

/// Where a stage of a work stands ([`step`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepMark {
    Done,
    Now,
    Next,
}

/// Side of the mark before a stage, and how many turns a second the arc of the one under way takes.
const STEP_MARK: f32 = 18.0;
const STEP_TURNS: f32 = 0.6;

/// A stage of a work under way: ticked, turning, or still to come. Nothing tells how far it is.
/// `time` is the frame's, in seconds.
pub fn step(ui: &mut Ui, text: &str, mark: StepMark, time: f64) -> Response {
    let (font, tone) = match mark {
        StepMark::Now => (sans_medium(size::BODY), SHEET.text),
        StepMark::Done => (sans(size::BODY), SHEET.text),
        StepMark::Next => (sans(size::BODY), SHEET.text_muted),
    };
    let wrap = ui.available_width() - STEP_MARK - space::SM;
    let label = ui.painter().layout(text.to_owned(), font, tone, wrap);
    let size = vec2(
        STEP_MARK + space::SM + label.size().x,
        label.size().y.max(STEP_MARK),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let row = label.rows.first().map_or(STEP_MARK, |r| r.height());
    let at = Rect::from_center_size(
        pos2(
            rect.left() + STEP_MARK / 2.0,
            rect.top() + row.max(STEP_MARK) / 2.0,
        ),
        Vec2::splat(STEP_MARK),
    );
    let painter = ui.painter();
    let radius = STEP_MARK / 2.0 - 3.0;
    match mark {
        StepMark::Done => paint_icon(ui, Icon::Check, at, d::INK_POSITIVE),
        StepMark::Next => {
            painter.circle_stroke(at.center(), radius, Stroke::new(1.0, d::CONTROL_BORDER));
        }
        StepMark::Now => {
            painter.circle_stroke(at.center(), radius, Stroke::new(1.0, d::SEPARATOR));
            let start = (time * f64::from(STEP_TURNS)).fract() as f32 * std::f32::consts::TAU;
            let arc = (0..=12)
                .map(|k| at.center() + Vec2::angled(start + k as f32 * 0.13) * radius)
                .collect();
            painter.line(arc, Stroke::new(2.4, d::INK));
        }
    }
    let y = rect.top() + (STEP_MARK - row).max(0.0) / 2.0;
    painter.galley(pos2(rect.left() + STEP_MARK + space::SM, y), label, tone);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    response
}

/// Seconds a sheet takes into the folder of [`filing`], and the part of them it is moving.
const FILING_S: f64 = 1.5;
const FILING_MOVE: f32 = 0.7;
/// The part of its way in which a sheet comes into view.
const FILING_SHOW: f32 = 0.15;

/// Sheets going into an open folder, one after the other, for as long as a work lasts: it goes
/// round and says nothing of how much is left.
pub fn filing(ui: &mut Ui, size: Vec2, time: f64) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let turn = (time / FILING_S).fract() as f32;
    let round = (time / FILING_S) as i64;
    let edge = Stroke::new(1.0, d::FOLDER_EDGE);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    // The back of the folder with its tab; the front, lower, covers what went in.
    let back = Rect::from_min_max(
        pos2(rect.left(), rect.top() + rect.height() * 0.42),
        rect.max,
    );
    let front = back.with_min_y(rect.top() + rect.height() * 0.62);
    let tab = Rect::from_min_size(
        back.min - vec2(0.0, RACK_TAB + 5.0),
        vec2(back.width() * 0.36, RACK_TAB + 8.0),
    );
    painter.rect(tab, tab_corners(), d::FOLDER_TAB, edge, StrokeKind::Inside);
    painter.rect(
        back,
        d::RADIUS_FOLDER,
        d::FOLDER_TAB,
        edge,
        StrokeKind::Inside,
    );
    // The last two sheets, already in, and the one on its way.
    let paper = vec2(rect.width() * 0.78, rect.height() * 0.5);
    let rest = pos2(rect.center().x, front.top() + paper.y / 2.0 - 14.0);
    for back in [2, 1] {
        sheet_of_paper(&painter, rest, paper, lean(round - back));
    }
    let moved = (turn / FILING_MOVE).min(1.0);
    let fall = 1.0 - (1.0 - moved).powi(3);
    // Whole from the start, above the folder: never a strip cut by the edge of the drawing.
    let from = pos2(rest.x, rect.top() + paper.y / 2.0 + 1.0);
    let mut coming = painter.clone();
    coming.multiply_opacity((moved / FILING_SHOW).min(1.0));
    sheet_of_paper(
        &coming,
        from + (rest - from) * fall,
        paper,
        lean(round) * fall,
    );
    painter.rect(front, d::RADIUS_FOLDER, d::FOLDER, edge, StrokeKind::Inside);
    response
}

/// How far a sheet leans, in radians: its own, so that a pile looks laid by hand.
fn lean(sheet: i64) -> f32 {
    [-0.035, 0.02, -0.01, 0.04, -0.02][sheet.rem_euclid(5) as usize]
}

/// A typed sheet: its edge and a few lines of writing.
fn sheet_of_paper(painter: &egui::Painter, center: Pos2, size: Vec2, angle: f32) {
    let turn = egui::emath::Rot2::from_angle(angle);
    let at = |x: f32, y: f32| center + turn * vec2(x * size.x / 2.0, y * size.y / 2.0);
    painter.add(Shape::convex_polygon(
        vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)],
        d::MOUNT,
        Stroke::new(1.0, d::SEPARATOR),
    ));
    for (y, end) in [(-0.72, 0.1), (-0.5, 0.8), (-0.32, 0.7), (-0.14, 0.8)] {
        painter.line_segment([at(-0.8, y), at(end, y)], Stroke::new(1.4, d::SEPARATOR));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::{NIGHT, PAPER, ink, set_night};

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        run(&ctx, |_| {});
        ctx
    }

    fn run(ctx: &egui::Context, add: impl FnMut(&mut Ui)) {
        ctx.run_ui(egui::RawInput::default(), add)
            .textures_delta
            .clear();
    }

    /// Everything is on paper but what asks for the night, which stays in its own `Ui`.
    #[test]
    fn night_does_not_leak() {
        let ctx = context();
        run(&ctx, |ui| {
            assert_eq!(*ink(ui), PAPER);
            ui.scope(|ui| {
                set_night(ui);
                assert_eq!(*ink(ui), NIGHT);
                ui.horizontal(|ui| assert_eq!(*ink(ui), NIGHT, "a child inherits it"));
                egui::Area::new(egui::Id::unique("a window")).show(ui.ctx(), |ui| {
                    assert_eq!(*ink(ui), PAPER, "a layer does not")
                });
            });
            assert_eq!(*ink(ui), PAPER, "nor what comes after");
        });
    }

    /// The pen goes round the label without touching it, hardly leaves its place, and does not
    /// close; the same words always get the same ring.
    #[test]
    fn a_pen_ring_goes_round_and_stays_open() {
        for (k, w) in [60.0, 95.0, 160.0, 260.0].into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(20.0, 20.0), vec2(w, 28.0));
            // Where the letters are: the line of text is taller than they.
            let label = rect.shrink2(vec2(space::LG, 7.0));
            for word in ["Histórico", "Regra histórica", "Attack", "É"] {
                let seed = seed_of(word);
                let line = pen_line(rect, seed);
                assert_eq!(line, pen_line(rect, seed));
                for p in &line {
                    assert!(!label.contains(*p), "{word} {k}: {p:?} on the label");
                    assert!(rect.expand(3.0).contains(*p), "{word} {k}: {p:?} far off");
                }
                let gap = line[0].distance(line[line.len() - 1]);
                assert!(gap > 2.0, "{word} {k}: closed, {gap}");
                // All four sides.
                let at = Rect::from_points(&line);
                assert!(at.contains_rect(label), "{word} {k}: {at:?}");
                assert!(pen_ring(rect, seed).is_valid());
            }
        }
    }

    #[test]
    fn a_page_tells_what_it_hides() {
        assert_eq!(hidden(0.0, 300.0, 400.0), (0.0, 0.0));
        assert_eq!(hidden(0.0, 500.0, 400.0), (0.0, 100.0));
        assert_eq!(hidden(100.0, 500.0, 400.0), (100.0, 0.0));
    }

    #[test]
    fn a_hatched_bar_keeps_inside_its_rectangle() {
        for w in [1.0, 6.0, 7.5, 80.0, 300.0] {
            let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(w, 7.0));
            let mesh = hatch(rect, d::STAMP, d::STAMP_HATCH);
            assert!(mesh.is_valid());
            assert!(rect.expand(0.01).contains_rect(mesh.calc_bounds()), "{w}");
        }
    }
}
