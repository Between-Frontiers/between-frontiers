//! Marks of a graph of cards that is panned and zoomed: the goal's double outline, a step's
//! number, where the way stops, names of fixed size beside cards too small to read, the way between
//! cards, and a warning that opens where it is solved. `scale` is the zoom; `clip` the canvas.

use egui::{Color32, Id, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

use crate::icons::{Icon, paint_icon};
use crate::surface::ink;
use crate::theme::{sans, sans_semibold};
use crate::tokens::{radius, size, space};

/// The least scale at which a mark still shrinks with the graph.
const LEAST: f32 = 0.6;
/// How far the number of a step reaches from the corner of its card.
pub const NUMBER: f32 = 10.0;

/// A second line around the card `rect`: the goal, told from the steps without its colour.
pub fn goal(ui: &Ui, clip: Rect, rect: Rect, scale: f32) {
    let out = 4.0 * scale.max(LEAST);
    ui.painter_at(clip).rect_stroke(
        rect.expand(out),
        radius::MD,
        Stroke::new(1.5, ink(ui).accent),
        StrokeKind::Middle,
    );
}

/// The number of a step, on the corner of its card; `faint` for one that waits behind a block.
pub fn number(ui: &Ui, clip: Rect, rect: Rect, scale: f32, n: usize, faint: bool) {
    let scale = scale.max(0.8);
    let painter = ui.painter_at(clip);
    let center = rect.left_top();
    let (fill, words) = if faint {
        (ink(ui).raised, ink(ui).text_muted)
    } else {
        (ink(ui).accent, ink(ui).on_accent)
    };
    let edge = if faint { ink(ui).text_muted } else { words };
    painter.circle(center, NUMBER * scale, fill, Stroke::new(1.0, edge));
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        n,
        sans_semibold(size::SMALL * scale),
        words,
    );
}

/// How far the warning of [`stop`] reaches from its middle.
const STOP: f32 = size::BODY * 0.75;

/// The warning before the card, of the same size at any zoom: here the way stops. It goes over the
/// number of the card or, where that covers one of `keep_off`, to the nearest side that does not.
/// Gives the place it took.
pub fn stop(ui: &mut Ui, clip: Rect, rect: Rect, keep_off: &[Rect]) -> Rect {
    let far = NUMBER + STOP + space::XXS;
    let covered = |at: &Rect| {
        let over = keep_off.iter().map(|r| r.intersect(*at));
        let covers = over.filter(|r| r.is_positive()).map(|r| r.area());
        let out = if clip.contains_rect(*at) { 0.0 } else { 1e6 };
        covers.sum::<f32>() + out
    };
    let mut at = Rect::NOTHING;
    let mut least = f32::INFINITY;
    for (x, y) in [
        (0.0, -1.0),
        (-1.0, 0.0),
        (-0.8, -0.8),
        (-0.8, 0.8),
        (0.0, 1.0),
    ] {
        let middle = rect.left_top() + Vec2::new(x, y) * far;
        let place = Rect::from_center_size(middle, Vec2::splat(2.0 * STOP));
        let covers = covered(&place);
        if covers < least {
            (at, least) = (place, covers);
        }
    }
    let mark = Rect::from_center_size(at.center(), Vec2::splat(size::BODY));
    let danger = ink(ui).danger;
    ui.painter_at(clip).circle(
        mark.center(),
        STOP,
        ink(ui).raised,
        Stroke::new(1.0, danger),
    );
    mark_in(ui, clip, mark, danger);
    at
}

/// The way between two cards: a dashed line that moves with `time`, `width` thick on the screen.
pub fn way(ui: &Ui, clip: Rect, points: &[Pos2], scale: f32, width: f32, time: f32) {
    let k = scale.max(LEAST);
    ui.painter_at(clip).extend(Shape::dashed_line_with_offset(
        points,
        Stroke::new(width, ink(ui).accent),
        &[7.0 * k],
        &[5.0 * k],
        (time * 24.0 * k).rem_euclid(12.0 * k),
    ));
}

/// Names beside cards too small to read, of the same size at any zoom: `(card, words, warning)`.
/// Each takes the nearest place inside `clip` that leaves `keep_off` and the other names alone,
/// tied to its card by a line where that is not right beside it.
pub fn names(ui: &mut Ui, clip: Rect, cards: &[(Rect, &str, bool)], keep_off: &[Rect]) {
    let mut taken = keep_off.to_vec();
    for &(card, words, warning) in cards {
        let color = if warning {
            ink(ui).danger
        } else {
            ink(ui).text
        };
        let words =
            ui.painter()
                .layout_no_wrap(words.to_owned(), sans_semibold(size::SMALL), color);
        let icon = if warning { size::BODY + space::XS } else { 0.0 };
        let pad = Vec2::new(space::SM, space::XXS);
        let whole = Vec2::new(icon + words.size().x, words.size().y) + pad * 2.0;
        let (at, near) = place(clip, card, whole, &taken);
        taken.push(at);
        let painter = ui.painter_at(clip);
        let edge = if warning { color } else { ink(ui).accent };
        if !near {
            let end = at.clamp(card.center());
            painter.line_segment([card.clamp(end), end], Stroke::new(1.0, edge));
        }
        painter.rect(
            at,
            radius::SM,
            ink(ui).raised,
            Stroke::new(1.0, edge),
            StrokeKind::Inside,
        );
        painter.galley(at.min + pad + Vec2::new(icon, 0.0), words, color);
        if warning {
            let mark = Rect::from_center_size(
                Pos2::new(at.left() + pad.x + size::BODY / 2.0, at.center().y),
                Vec2::splat(size::BODY),
            );
            mark_in(ui, clip, mark, color);
        }
    }
}

/// Where a slip of `whole` goes beside `card`, and whether it stands right beside it: the first
/// free place from near to far, or else the one that covers the least.
fn place(clip: Rect, card: Rect, whole: Vec2, taken: &[Rect]) -> (Rect, bool) {
    let mut best = (f32::INFINITY, Rect::NOTHING, true);
    for step in [1.0, 2.0, 4.0, 7.0, 11.0, 16.0] {
        let gap = space::MD * step;
        let (left, right) = (card.left() - gap - whole.x, card.right() + gap);
        let (over, under) = (card.top() - gap - whole.y, card.bottom() + gap);
        let middle = card.center() - whole / 2.0;
        for (x, y) in [
            (right, middle.y),
            (left, middle.y),
            (middle.x, over),
            (middle.x, under),
            (right, over),
            (right, under),
            (left, over),
            (left, under),
        ] {
            let at = Rect::from_min_size(Pos2::new(x, y), whole);
            if !clip.contains_rect(at) {
                continue;
            }
            let covered = |r: &Rect| r.intersect(at.expand(space::XXS));
            let covers = (taken.iter().map(covered))
                .filter(|r| r.is_positive())
                .map(|r| r.area())
                .sum::<f32>();
            if covers < best.0 {
                best = (covers, at, step == 1.0);
            }
            if covers == 0.0 {
                return (at, step == 1.0);
            }
        }
    }
    if best.0.is_finite() {
        (best.1, best.2)
    } else {
        let at = Pos2::new(card.right() + space::MD, card.center().y - whole.y / 2.0);
        (Rect::from_min_size(at, whole), true)
    }
}

/// The mark and the words of a warning on a card, from `at`: the place of the words, and of both.
fn warn_words(ui: &mut Ui, clip: Rect, at: Pos2, scale: f32, text: &str) -> (Rect, Rect) {
    let color = ink(ui).danger;
    let words = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(size::SMALL * scale), color);
    let mark = Rect::from_min_size(at, Vec2::splat(words.size().y));
    let left = Pos2::new(mark.right() + space::XXS * scale, at.y);
    let place = Rect::from_min_size(left, words.size());
    mark_in(ui, clip, mark, color);
    ui.painter_at(clip).galley(left, words, color);
    (place, mark.union(place))
}

/// A warning on a card with nowhere to solve it.
pub fn warn(ui: &mut Ui, clip: Rect, at: Pos2, scale: f32, text: &str) {
    warn_words(ui, clip, at, scale, text);
}

/// A warning on a card that opens where it is solved: the mark and the underlined words, from
/// `at`. Its click is not the card's.
pub fn warn_link(ui: &mut Ui, clip: Rect, at: Pos2, scale: f32, id: Id, text: &str) -> Response {
    let (words, area) = warn_words(ui, clip, at, scale, text);
    let response = ui.interact(area.intersect(clip), id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let line = if response.hovered() { 2.0 } else { 1.0 };
    ui.painter_at(clip).hline(
        words.x_range(),
        area.bottom(),
        Stroke::new(line * scale, ink(ui).danger),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The icon, painted only inside `clip`: a picture has no painter of its own.
fn mark_in(ui: &mut Ui, clip: Rect, rect: Rect, color: Color32) {
    let before = ui.clip_rect();
    ui.set_clip_rect(clip.intersect(before));
    paint_icon(ui, Icon::Alert, rect, color);
    ui.set_clip_rect(before);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The warning of the block goes before its card and off the number of the next one.
    #[test]
    fn the_stop_leaves_the_numbers_alone() {
        let ctx = egui::Context::default();
        let clip = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0));
        let card = Rect::from_min_size(Pos2::new(280.0, 140.0), Vec2::new(20.0, 6.0));
        let number = |r: Rect| Rect::from_center_size(r.left_top(), Vec2::splat(2.0 * NUMBER));
        let next = number(card.translate(Vec2::new(4.0, -24.0)));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let free = stop(ui, clip, card, &[number(card)]);
            assert!(free.center().x <= card.left() && !free.intersects(number(card)));
            let moved = stop(ui, clip, card, &[number(card), next]);
            assert!(!moved.intersects(next) && !moved.intersects(number(card)));
        });
        out.textures_delta.clear();
    }

    /// A name goes beside its card, and to the next free side where something is in the way.
    #[test]
    fn a_name_takes_the_first_free_place() {
        let clip = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 300.0));
        let card = Rect::from_min_size(Pos2::new(280.0, 140.0), Vec2::new(30.0, 8.0));
        let whole = Vec2::new(120.0, 20.0);
        let (free, near) = place(clip, card, whole, &[]);
        assert!(near && free.left() > card.right());
        let (other, _) = place(clip, card, whole, &[free]);
        assert!(!other.intersects(free) && clip.contains_rect(other));
    }
}
