//! The player's fronts on the political map and on the "Fronts" lens: a line of ink along the
//! border with the enemy, in the front's colour, red where no front covers it, and beside each
//! line a counter with the men who stand on it and those on their way. The enemy's men are not
//! drawn.

use std::collections::BTreeMap;
use std::sync::Arc;

use bf_ui_kit::palette::{Rgb, fill, map as colors};
use bf_ui_kit::theme;
use egui::{Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use super::lens::Lens;
use super::state_borders::StateBorders;
use super::theatres::{STEPS, level, thinned};
use super::{Camera, MapData, MapResponse, MapView, build_marks};
use crate::fronts_view::FrontsView;
use crate::war_view::ControlView;
use crate::world::World;

/// What is under the pointer: a front by its id, or line that no front covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Front(u32),
    Uncovered,
}

struct Stretch {
    of: Target,
    colour: Rgb,
    points: Vec<Pos2>,
    around: Rect,
}

struct Counter {
    front: u32,
    colour: Rgb,
    /// A point of the line, and the middle of the front's own state beside it, in texels.
    line: Pos2,
    home: Pos2,
}

/// What the lines were made from: made again when any of it changes.
struct Seen {
    fronts: Arc<FrontsView>,
    control: Option<Arc<ControlView>>,
    owners: usize,
}

#[derive(Default)]
pub struct FrontInk {
    seen: Option<Seen>,
    stretches: Vec<Stretch>,
    counters: Vec<Counter>,
    /// The counters as last drawn, on the screen.
    drawn: Vec<(u32, Rect)>,
    /// What each counter says, in the player's language: the men, and those on their way.
    pub words: BTreeMap<u32, (String, Option<String>)>,
}

/// How far from the line, in points, the pointer still means it.
const REACH: f32 = 6.0;
/// Text size of the men on a counter, and of those on their way.
const MEN: f32 = 15.0;
const COMING: f32 = 13.0;
/// From the line to the middle of its counter, in points.
const APART: f32 = 36.0;

/// Who a border between two states belongs to: the front that holds one side while the enemy
/// holds the other, or no front though the line is there.
fn parts(v: &FrontsView, states: [u16; 2], hostile: impl Fn(u16) -> bool) -> Option<Target> {
    [(states[0], states[1]), (states[1], states[0])]
        .into_iter()
        .find_map(|(ours, theirs)| {
            if ours == 0 || theirs == 0 || !hostile(theirs) {
                return None;
            }
            if let Some(f) = v.fronts.iter().find(|f| f.states.contains(&ours)) {
                return Some(Target::Front(f.id));
            }
            // As the border stands now: `uncovered` waits for the weekly step.
            let open = (v.line.iter()).any(|l| l.state == ours && l.front.is_none());
            open.then_some(Target::Uncovered)
        })
}

fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let (ab, ap) = (b - a, p - a);
    let t = (ap.dot(ab) / ab.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

impl FrontInk {
    /// The counters on the screen in the last frame, by front.
    pub fn counters(&self) -> &[(u32, Rect)] {
        &self.drawn
    }

    /// The points of the lines of `of`, in texels.
    pub fn line(&self, of: Target) -> Vec<Pos2> {
        let mine = self.stretches.iter().filter(|s| s.of == of);
        mine.flat_map(|s| s.points.iter().copied()).collect()
    }

    fn follow(&mut self, world: &World, map: &MapData, borders: &StateBorders) {
        let Some(v) = &world.live_fronts else {
            *self = Self::default();
            return;
        };
        let same = |s: &Seen| {
            let control = match (&s.control, &world.live_control) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            Arc::ptr_eq(&s.fronts, v) && control && s.owners == world.owners_seen
        };
        if self.seen.as_ref().is_some_and(same) {
            return;
        }
        self.seen = Some(Seen {
            fronts: Arc::clone(v),
            control: world.live_control.clone(),
            owners: world.owners_seen,
        });
        // The owner of a state is that of its first province; an occupier goes before.
        let mut owner = vec![None; world.states.len() + 1];
        for p in &world.provinces {
            if let (Some(s), Some(o)) = (p.state, p.owner) {
                owner[s + 1].get_or_insert(o);
            }
        }
        let hostile = |s: u16| {
            let control = world.live_control.as_deref();
            let tag = control.and_then(|c| c.occupier(s)).or_else(|| {
                let o = (*owner.get(usize::from(s))?)?;
                Some(world.countries.get(o)?.def.tag.as_str())
            });
            tag.is_some_and(|t| v.enemies.iter().any(|e| e == t))
        };
        let colour = |of: Target| match of {
            Target::Front(id) => v
                .front(id)
                .map_or(colors::UNCOVERED, |f| colors::FRONTS[f.colour]),
            Target::Uncovered => colors::UNCOVERED,
        };
        self.stretches = (borders.stretches())
            .filter_map(|(states, points, around)| {
                let of = parts(v, states, hostile)?;
                Some(Stretch {
                    of,
                    colour: colour(of),
                    points: points.to_vec(),
                    around,
                })
            })
            .collect();
        self.counters = (v.fronts.iter())
            .filter_map(|f| {
                let line = self.line(Target::Front(f.id));
                let mean = line.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2());
                let mean = (mean / line.len().max(1) as f32).to_pos2();
                let near = |a: &Pos2, b: &Pos2| a.distance_sq(mean).total_cmp(&b.distance_sq(mean));
                Some(Counter {
                    front: f.id,
                    colour: colors::FRONTS[f.colour],
                    line: line.iter().copied().min_by(near)?,
                    home: (f.states.iter())
                        .filter_map(|s| build_marks::middle(world, map, *s))
                        .min_by(near)?,
                })
            })
            .collect();
    }

    fn paint(&mut self, painter: &egui::Painter, rect: Rect, camera: &Camera) {
        let sight = camera.sight(rect);
        let step = STEPS[level(camera.zoom)];
        let courses: Vec<(Rgb, Vec<Pos2>)> = (self.stretches.iter())
            .filter(|s| sight.intersects(s.around))
            .map(|s| {
                let course = thinned(&s.points, step);
                let on = course.iter().map(|p| camera.to_screen(rect, *p));
                (s.colour, on.collect())
            })
            .collect();
        // Paper, ink and colour, each over the whole line, so that no stretch cuts the next.
        for (wide, ink) in [
            (9.0, Some(colors::label_paper(210))),
            (6.5, Some(colors::label_ink(255))),
            (4.0, None),
        ] {
            painter.extend(courses.iter().map(|(c, points)| {
                let ink = ink.unwrap_or(fill(*c));
                Shape::line(points.clone(), Stroke::new(wide, ink))
            }));
        }
        self.drawn.clear();
        for c in &self.counters {
            let line = camera.to_screen(rect, c.line);
            let home = camera.to_screen(rect, c.home);
            let way = (home - line).normalized();
            let way = if way == Vec2::ZERO {
                vec2(0.0, -1.0)
            } else {
                way
            };
            let Some((men, coming)) = self.words.get(&c.front) else {
                continue;
            };
            let ink = colors::label_ink(255);
            let font = theme::sans_semibold(MEN);
            let men = painter.layout_no_wrap(men.clone(), font, ink);
            let coming = coming
                .as_ref()
                .map(|t| painter.layout_no_wrap(t.clone(), theme::sans_medium(COMING), ink));
            let below = coming.as_ref().map_or(Vec2::ZERO, |g| g.size());
            let size = vec2(
                (men.size().x + 40.0).max(below.x + 12.0),
                26.0 + if below.y > 0.0 { below.y + 1.0 } else { 0.0 },
            );
            let mut piece = Rect::from_center_size(line + way * (APART + below.y / 2.0), size);
            // Two fronts side by side: the second goes under the first.
            while let Some((_, over)) = self.drawn.iter().find(|(_, r)| r.intersects(piece)) {
                piece = piece.translate(vec2(0.0, over.bottom() + 3.0 - piece.top()));
            }
            if !rect.contains_rect(piece) {
                continue;
            }
            let colour = fill(c.colour);
            painter.rect_filled(piece.translate(vec2(1.5, 2.5)), 3.0, colors::label_ink(90));
            painter.rect_filled(piece, 3.0, colors::label_paper(255));
            let edge = Stroke::new(1.5, colors::label_ink(255));
            painter.rect_stroke(piece, 3.0, edge, egui::StrokeKind::Inside);
            // The sign of troops on a staff map: a crossed box, on the front's colour.
            let sign = Rect::from_min_size(piece.min + vec2(6.0, 6.0), vec2(21.0, 14.0));
            painter.rect_filled(sign, 0.0, colour);
            let cross = Stroke::new(1.5, colors::label_paper(255));
            painter.line_segment([sign.left_top(), sign.right_bottom()], cross);
            painter.line_segment([sign.left_bottom(), sign.right_top()], cross);
            painter.rect_stroke(sign, 0.0, edge, egui::StrokeKind::Outside);
            let at = pos2(sign.right() + 6.0, sign.center().y - men.size().y / 2.0);
            painter.galley(at, men, ink);
            if let Some(coming) = coming {
                painter.galley(piece.min + vec2(6.0, 24.0), coming, ink);
            }
            self.drawn.push((c.front, piece));
        }
    }

    /// What is at a point of the screen: a counter first, then the nearest line.
    fn at(&self, rect: Rect, camera: &Camera, pos: Pos2) -> Option<Target> {
        if let Some((front, _)) = self.drawn.iter().find(|(_, r)| r.contains(pos)) {
            return Some(Target::Front(*front));
        }
        let texel = camera.to_texel(rect, pos);
        let far = REACH / camera.zoom;
        (self.stretches.iter())
            .filter(|s| s.around.expand(far).contains(texel))
            .filter_map(|s| {
                let on = s.points.windows(2).map(|w| {
                    let [a, b] = [w[0], w[1]].map(|p| camera.to_screen(rect, p));
                    distance(pos, a, b)
                });
                Some((on.min_by(f32::total_cmp).filter(|d| *d <= REACH)?, s.of))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, of)| of)
    }
}

impl MapView {
    /// The fronts over the map, and what of them the pointer is on. A click on one is not one on
    /// the state under it.
    pub(super) fn paint_fronts(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        camera: &Camera,
        (world, map): (&World, &MapData),
        out: &mut MapResponse,
    ) {
        let (Lens::Political | Lens::Fronts, Some(borders)) = (self.lens, &map.borders) else {
            return;
        };
        self.fronts.follow(world, map, borders);
        if self.fronts.stretches.is_empty() {
            self.fronts.drawn.clear();
            return;
        }
        let painter = ui.painter().with_clip_rect(rect);
        self.fronts.paint(&painter, rect, camera);
        let on = |texel: Option<Pos2>| {
            let pos = camera.to_screen(rect, texel?);
            self.fronts.at(rect, camera, pos)
        };
        (out.hovered_front, out.clicked_front) = (on(out.hovered_at), on(out.clicked_at));
        if out.hovered_front.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if out.clicked_front.is_some() {
            (out.clicked_province, out.clicked_monument) = (None, None);
            out.clicked_sea = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_as_far_as_the_nearest_point_of_the_line() {
        let (a, b) = (pos2(0.0, 0.0), pos2(10.0, 0.0));
        assert_eq!(distance(pos2(5.0, 3.0), a, b), 3.0);
        assert_eq!(distance(pos2(14.0, 3.0), a, b), 5.0);
        assert_eq!(distance(pos2(3.0, 4.0), a, a), 5.0);
    }
}
