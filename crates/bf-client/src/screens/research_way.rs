//! Where the way to the goal runs on the technology tree and how the tree moves to keep it in
//! view: the line passes between the cards that are not on it, and what covers the canvas (the
//! minimap, the zoom buttons) covers no numbered card once the tree is centred.

use egui::epaint::CubicBezierShape;
use egui::{Color32, Pos2, Rect, Stroke, Vec2};

/// What the line leaves between itself and a card it passes, in tree units: half the least gap.
const PASS: f32 = 6.0;
/// What a numbered card keeps from what covers the canvas, in screen pixels.
const CLEAR: f32 = 8.0;

/// A column the way crosses without stopping: its left and right edges and the top of each card in
/// it, sorted.
pub(super) struct Column<'a> {
    pub left: f32,
    pub right: f32,
    pub tops: &'a [f32],
}

/// The height nearest to `want` at which a line passes between the cards of a column.
fn between(tops: &[f32], height: f32, want: f32) -> f32 {
    let mut best = f32::INFINITY;
    for k in 0..=tops.len() {
        let low = match k {
            0 => f32::NEG_INFINITY,
            k => tops[k - 1] + height + PASS,
        };
        let high = tops.get(k).map_or(f32::INFINITY, |t| t - PASS);
        let y = if low > high {
            (low + high) / 2.0
        } else {
            want.clamp(low, high)
        };
        if (y - want).abs() < (best - want).abs() {
            best = y;
        }
    }
    best
}

/// The line from one card to another, past the cards of `crossed`, each `height` tall.
pub(super) fn route(from: Pos2, to: Pos2, crossed: &[Column<'_>], height: f32) -> Vec<Pos2> {
    let mut out = vec![from];
    let bend = |out: &mut Vec<Pos2>, to: Pos2| {
        let from = out[out.len() - 1];
        let dx = Vec2::new((to.x - from.x) * 0.5, 0.0);
        let curve = CubicBezierShape::from_points_stroke(
            [from, from + dx, to - dx, to],
            false,
            Color32::TRANSPARENT,
            Stroke::NONE,
        );
        out.extend(curve.flatten(Some(0.5)).into_iter().skip(1));
    };
    for c in crossed {
        let part = ((c.left + c.right) / 2.0 - from.x) / (to.x - from.x);
        let y = between(c.tops, height, from.y + (to.y - from.y) * part);
        bend(&mut out, Pos2::new(c.left, y));
        out.push(Pos2::new(c.right, y));
    }
    bend(&mut out, to);
    out
}

/// How far the tree moves so that no card of `way` is under `covers` or cut by an edge of `area`,
/// with the cards of `focus` still whole, the first before the others: the shortest move that does
/// best. All in screen pixels.
pub(super) fn nudge(area: Rect, covers: &[Rect], way: &[Rect], focus: &[Rect]) -> Vec2 {
    let cost = |by: Vec2| {
        let hidden = |r: Rect| covers.iter().any(|c| c.expand(CLEAR).intersects(r));
        let mut cost = by.length() * 0.1;
        for r in way.iter().map(|r| r.translate(by)) {
            if !r.intersects(area) {
                continue;
            }
            if hidden(r) {
                cost += 1_000.0;
            }
            if !area.contains_rect(r) {
                cost += 200.0;
            }
        }
        for (k, f) in focus.iter().map(|f| f.translate(by)).enumerate() {
            if hidden(f) || !area.contains_rect(f) {
                cost += 100_000.0 / (k + 1) as f32;
            }
        }
        cost
    };
    let mut best = (cost(Vec2::ZERO), Vec2::ZERO);
    // Nothing to mend.
    if best.0 == 0.0 {
        return Vec2::ZERO;
    }
    const STEP: f32 = 12.0;
    let reach = |side: f32| (side * 0.5 / STEP) as i32;
    let (across, down) = (reach(area.width()), reach(area.height()));
    for x in -across..=across {
        for y in -down..=down {
            let by = Vec2::new(x as f32, y as f32) * STEP;
            let c = cost(by);
            if c < best.0 {
                best = (c, by);
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line crosses no card of a column it passes, whatever the height it comes at.
    #[test]
    fn the_way_passes_between_cards() {
        let height = 66.0;
        let tops: Vec<f32> = (0..6).map(|k| k as f32 * 78.0).collect();
        for y in 0..50 {
            let to = Pos2::new(700.0, y as f32 * 10.0);
            let column = Column {
                left: 300.0,
                right: 512.0,
                tops: &tops,
            };
            let line = route(Pos2::new(212.0, 200.0), to, &[column], height);
            assert_eq!(line[line.len() - 1], to);
            for p in line.iter().filter(|p| (300.0..=512.0).contains(&p.x)) {
                for &top in &tops {
                    let card = Rect::from_min_size(Pos2::new(300.0, top), Vec2::new(212.0, height));
                    assert!(
                        !card.shrink(1.0).contains(*p),
                        "{p:?} is on the card at {top}"
                    );
                }
            }
        }
    }

    /// A card of the way comes out from under the minimap, and the tree stays when nothing is
    /// covered.
    #[test]
    fn a_numbered_card_leaves_the_minimap() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 400.0));
        let map = Rect::from_min_max(Pos2::new(780.0, 260.0), Pos2::new(990.0, 390.0));
        let card = |x, y| Rect::from_min_size(Pos2::new(x, y), Vec2::new(212.0, 66.0));
        let focus = card(100.0, 150.0);
        let under = card(700.0, 300.0);
        let by = nudge(area, &[map], &[focus, under], &[focus]);
        assert!(!under.translate(by).intersects(map));
        assert!(area.contains_rect(focus.translate(by)));
        let free = card(500.0, 40.0);
        assert_eq!(nudge(area, &[map], &[focus, free], &[focus]), Vec2::ZERO);
    }
}
