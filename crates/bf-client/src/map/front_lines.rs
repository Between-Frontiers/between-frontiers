//! The player's fronts on the political map and on the "Fronts" lens: a line of ink along the
//! border with the enemy, in the front's colour, red where no front covers it, and beside each
//! line a counter with the men who stand on it and those on their way. Across the line, each
//! enemy's counter says the men the war window reads on its side, and an arrow leads to the
//! front's objective. A front that took all there was to take keeps its counter, on that land.

use std::collections::BTreeMap;
use std::sync::Arc;

use bf_ui_kit::palette::{Rgb, fill, map as colors};
use bf_ui_kit::theme;
use egui::{Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use super::lens::Lens;
use super::state_borders::StateBorders;
use super::theatres::thinned;
use super::{Camera, MapData, MapResponse, MapView};
use crate::fronts_view::FrontsView;
use crate::war_view::ControlView;
use crate::world::World;
use bf_sim::war::contingents::Stand;

/// What is under the pointer: a front by its id, or line that no front covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Front(u32),
    Uncovered,
}

struct Stretch {
    of: Target,
    /// The player's side's state, the enemy across it, and the state that one holds there.
    ours: u16,
    enemy: String,
    theirs: u16,
    colour: Rgb,
    points: Vec<Pos2>,
    around: Rect,
}

struct Counter {
    front: u32,
    /// The enemy whose men it says; `None` on the front's own.
    enemy: Option<String>,
    colour: Rgb,
    /// A point of the line, and one on the ground of its side just off it, in texels.
    line: Pos2,
    home: Pos2,
}

struct Arrow {
    colour: Rgb,
    from: Pos2,
    to: Pos2,
}

impl Arrow {
    /// Its ends on the screen.
    fn course(&self, rect: Rect, camera: &Camera) -> [Pos2; 2] {
        let [from, to] = [self.from, self.to].map(|p| camera.to_screen(rect, p));
        let way = (to - from).normalized();
        [from, from + way * from.distance(to).max(ARROW)]
    }
}

/// A counter as last drawn, on the screen.
struct Drawn {
    front: u32,
    enemy: bool,
    piece: Rect,
}

/// What the counters of a front say, in the player's language.
#[derive(Default)]
pub struct Words {
    pub men: String,
    pub coming: Option<String>,
    /// By enemy tag: its men, and the date they were read.
    pub enemies: BTreeMap<String, (String, Option<String>)>,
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
    arrows: Vec<Arrow>,
    drawn: Vec<Drawn>,
    /// The line against each enemy that no front covers: a point of it, and one on the ground of
    /// its side.
    gaps: Vec<(String, Pos2, Pos2)>,
    /// The lines and arrows as last drawn, on the screen.
    ink: Vec<[Pos2; 2]>,
    /// The lines without their counters: the troops' screen puts its own cards there.
    pub bare: bool,
    /// Draws nothing: a frame without the fronts, to weigh them against (tests).
    pub off: bool,
    /// By front.
    pub words: BTreeMap<u32, Words>,
}

/// How far from the line, in points, the pointer still means it.
const REACH: f32 = 6.0;
/// Text size of the men on a counter, and of those on their way.
const MEN: f32 = 15.0;
const COMING: f32 = 13.0;
/// From the line to the middle of its counter, in points: the nearest place tried, the step to the
/// next and how many. Each is tried straight back from the line, then ever more to the sides.
const APART: f32 = 36.0;
const FARTHER: f32 = 12.0;
const PLACES: u8 = 14;
const TURNS: [f32; 7] = [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2];
/// What a counter leaves free between itself and any line.
const CLEAR: f32 = 8.0;
/// The points of a line drawn, in points of the screen one from the next: closer ones look the same.
const POINTS: f32 = 2.0;
/// How far out of the screen a line is still drawn, more than half its width.
const EDGE: f32 = 12.0;
/// The shortest arrow to an objective, in points: it is still seen from afar.
const ARROW: f32 = 30.0;

/// Who a border between two states belongs to: the front that holds one side while the enemy
/// holds the other, or no front though the line is there. With it, the two sides, ours first.
fn parts(
    v: &FrontsView,
    states: [u16; 2],
    hostile: impl Fn(u16) -> bool,
) -> Option<(Target, [u16; 2])> {
    [(states[0], states[1]), (states[1], states[0])]
        .into_iter()
        .find_map(|(ours, theirs)| {
            if ours == 0 || theirs == 0 || !hostile(theirs) {
                return None;
            }
            if let Some(f) = v.fronts.iter().find(|f| f.states.contains(&ours)) {
                return Some((Target::Front(f.id), [ours, theirs]));
            }
            // As the border stands now: `uncovered` waits for the weekly step.
            let open = (v.line.iter()).any(|l| l.state == ours && l.front.is_none());
            open.then_some((Target::Uncovered, [ours, theirs]))
        })
}

fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let (ab, ap) = (b - a, p - a);
    let t = (ap.dot(ab) / ab.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

/// Whether two segments cross.
fn crosses([a, b]: [Pos2; 2], [c, d]: [Pos2; 2]) -> bool {
    let side = |p: Pos2, q: Pos2, x: Pos2| cross(q - p, x - p) > 0.0;
    side(a, b, c) != side(a, b, d) && side(c, d, a) != side(c, d, b)
}

/// Whether a segment touches a rectangle.
fn touches(r: Rect, [a, b]: [Pos2; 2]) -> bool {
    r.contains(a)
        || r.contains(b)
        || r.intersects(Rect::from_two_pos(a, b))
            && (crosses([a, b], [r.left_top(), r.right_bottom()])
                || crosses([a, b], [r.left_bottom(), r.right_top()]))
}

/// A point just off `line` on the side where `ground` says yes. The middle of a state may lie
/// across a bend of its own border; the ground next to the line does not.
fn beside(line: Pos2, ground: impl Fn(Pos2) -> bool) -> Option<Pos2> {
    let mut way = Vec2::ZERO;
    for far in [3.0, 6.0, 9.0] {
        for k in 0..24u8 {
            let to = Vec2::angled(std::f32::consts::TAU * f32::from(k) / 24.0);
            if ground(line + to * far) {
                way += to;
            }
        }
    }
    (way.length() > 0.5).then(|| line + way.normalized() * 9.0)
}

/// The runs of a line whose segments touch `screen`.
pub(super) fn in_sight(line: &[Pos2], screen: Rect) -> Vec<Vec<Pos2>> {
    let mut runs: Vec<Vec<Pos2>> = Vec::new();
    let mut open = false;
    for w in line.windows(2) {
        let seen = screen.intersects(Rect::from_two_pos(w[0], w[1]));
        match runs.last_mut().filter(|_| open && seen) {
            Some(run) => run.push(w[1]),
            None if seen => runs.push(w.to_vec()),
            None => {}
        }
        open = seen;
    }
    runs
}

/// Where a counter of `size` goes: the nearest place to the line at `at`, on the side `way` leads
/// to, that covers neither ink nor another counter and that a straight lead reaches without
/// crossing the line. With no such place, the first that covers no counter.
fn place(
    (at, way): (Pos2, Vec2),
    size: Vec2,
    screen: Rect,
    ink: &[[Pos2; 2]],
    taken: &[Rect],
) -> Option<Rect> {
    let reach = APART + FARTHER * f32::from(PLACES) + size.length();
    let around = Rect::from_center_size(at, Vec2::splat(2.0 * reach));
    let near: Vec<[Pos2; 2]> = (ink.iter())
        .filter(|[a, b]| around.intersects(Rect::from_two_pos(*a, *b)))
        .copied()
        .collect();
    let places = (0..PLACES).flat_map(|k| {
        let far = APART + FARTHER * f32::from(k);
        TURNS.map(|t| {
            let (sin, cos) = t.sin_cos();
            let way = vec2(way.x * cos - way.y * sin, way.x * sin + way.y * cos);
            (way, Rect::from_center_size(at + way * far, size))
        })
    });
    let mut second = None;
    for (way, piece) in places {
        if !screen.contains_rect(piece) || taken.iter().any(|r| r.expand(3.0).intersects(piece)) {
            continue;
        }
        let lead = [at + way * CLEAR, piece.center()];
        if !(near.iter()).any(|s| touches(piece.expand(CLEAR), *s) || crosses(lead, *s)) {
            return Some(piece);
        }
        second.get_or_insert(piece);
    }
    second
}

impl FrontInk {
    /// The counters on the screen in the last frame, by front: its own, or the enemies'.
    pub fn counters(&self, enemy: bool) -> Vec<(u32, Rect)> {
        let drawn = self.drawn.iter().filter(|d| d.enemy == enemy);
        drawn.map(|d| (d.front, d.piece)).collect()
    }

    /// Every counter on the screen in the last frame.
    pub(super) fn pieces(&self) -> Vec<Rect> {
        self.drawn.iter().map(|d| d.piece).collect()
    }

    /// The points of the lines of `of`, in texels.
    pub fn line(&self, of: Target) -> Vec<Pos2> {
        let mine = self.stretches.iter().filter(|s| s.of == of);
        mine.flat_map(|s| s.points.iter().copied()).collect()
    }

    /// Where a card that speaks of a front stands: a point of its line, and one on the ground of
    /// its side, in texels.
    pub fn front_at(&self, front: u32) -> Option<[Pos2; 2]> {
        let own = |c: &&Counter| c.front == front && c.enemy.is_none();
        self.counters.iter().find(own).map(|c| [c.line, c.home])
    }

    /// The same for the line against `enemy` that no front covers.
    pub fn gap_at(&self, enemy: &str) -> Option<[Pos2; 2]> {
        let of = self.gaps.iter().find(|g| g.0 == enemy);
        of.map(|(_, line, home)| [*line, *home])
    }

    /// Where a card of `size` goes on the screen beside what `at` ([`Self::front_at`]) speaks of,
    /// inside `free` and clear of `taken`; with the point its lead goes to.
    pub fn beside(
        &self,
        (rect, camera): (Rect, &Camera),
        at: [Pos2; 2],
        size: Vec2,
        free: Rect,
        taken: &[Rect],
    ) -> Option<(Rect, Pos2)> {
        let [line, home] = at.map(|p| camera.to_screen(rect, p));
        if !free.contains(line) {
            return None;
        }
        let way = (home - line).normalized();
        let way = if way == Vec2::ZERO {
            vec2(0.0, -1.0)
        } else {
            way
        };
        place((line, way), size, free, &self.ink, taken).map(|r| (r, line))
    }

    /// The player's side's states on the line that no front covers against `enemy`.
    pub fn open_states(&self, enemy: &str) -> impl Iterator<Item = u16> {
        let open = self.stretches.iter().filter(|s| s.of == Target::Uncovered);
        open.filter(move |s| s.enemy == enemy).map(|s| s.ours)
    }

    /// Whether the name of a country at `r` would lie under an arrow or a counter as last drawn.
    pub(super) fn covers(&self, rect: Rect, camera: &Camera, r: Rect) -> bool {
        self.drawn.iter().any(|d| d.piece.intersects(r))
            || (self.arrows.iter()).any(|a| touches(r.expand(CLEAR), a.course(rect, camera)))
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
        let enemy = |s: u16| {
            let control = world.live_control.as_deref();
            let tag = control.and_then(|c| c.occupier(s)).or_else(|| {
                let o = (*owner.get(usize::from(s))?)?;
                Some(world.countries.get(o)?.def.tag.as_str())
            });
            tag.filter(|t| v.enemies.iter().any(|e| e == t))
        };
        let colour = |of: Target| match of {
            Target::Front(id) => v
                .front(id)
                .map_or(colors::UNCOVERED, |f| colors::FRONTS[f.colour]),
            Target::Uncovered => colors::UNCOVERED,
        };
        self.stretches = (borders.stretches())
            .filter_map(|(states, points, around)| {
                let (of, [ours, theirs]) = parts(v, states, |s| enemy(s).is_some())?;
                Some(Stretch {
                    of,
                    ours,
                    enemy: enemy(theirs)?.to_owned(),
                    theirs,
                    colour: colour(of),
                    points: points.to_vec(),
                    around,
                })
            })
            .collect();
        let middle = |s: &u16| super::state_borders::middle(world, map, *s);
        let nearest = |to: Pos2, all: &mut dyn Iterator<Item = Pos2>| {
            all.min_by(|a, b| a.distance_sq(to).total_cmp(&b.distance_sq(to)))
        };
        // A counter beside the point of `line` nearest its mean, on the ground of `states`.
        let counter = |line: &[Pos2], states: &[u16]| {
            let mean = line.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2());
            let mean = (mean / line.len().max(1) as f32).to_pos2();
            let line = nearest(mean, &mut line.iter().copied())?;
            let ground = |p: Pos2| {
                let state = map.state_of.get(usize::from(map.id_at(p)));
                state.is_some_and(|s| states.contains(s))
            };
            let home = beside(line, ground);
            let home = home.or_else(|| nearest(line, &mut states.iter().filter_map(middle)));
            Some((line, home?))
        };
        self.gaps.clear();
        for e in &v.enemies {
            let open = |s: &&Stretch| s.of == Target::Uncovered && s.enemy == *e;
            let of = || self.stretches.iter().filter(open);
            let ink: Vec<Pos2> = of().flat_map(|s| s.points.iter().copied()).collect();
            let states: Vec<u16> = of().map(|s| s.ours).collect();
            if let Some((line, home)) = counter(&ink, &states) {
                self.gaps.push((e.clone(), line, home));
            }
        }
        self.counters.clear();
        self.arrows.clear();
        for f in &v.fronts {
            let ink = self.line(Target::Front(f.id));
            let colour = colors::FRONTS[f.colour];
            if let Some((line, home)) = counter(&ink, &f.states) {
                self.counters.push(Counter {
                    front: f.id,
                    enemy: None,
                    colour,
                    line,
                    home,
                });
            } else if f.states.is_empty() && v.men_at(Stand::Front(f.id)) > 0 {
                // The line is over and the men are still there: on the land they took.
                let of_enemy = |s: u16| {
                    let o = (owner.get(usize::from(s)).copied().flatten())
                        .and_then(|o| world.countries.get(o));
                    o.is_some_and(|o| o.tag() == f.enemy)
                };
                let held: Vec<(u16, &str)> = (world.live_control.iter())
                    .flat_map(|c| &c.occupied)
                    .filter(|(s, _)| of_enemy(*s))
                    .map(|(s, by)| (*s, by.as_str()))
                    .collect();
                let ours = held.iter().filter(|(_, by)| *by == v.tag);
                let mut there: Vec<u16> = ours.map(|(s, _)| *s).collect();
                if there.is_empty() {
                    // An ally holds it.
                    there = held.iter().map(|(s, _)| *s).collect();
                }
                if let Some(at) = super::garrison_marks::anchor(world, map, &there) {
                    self.counters.push(Counter {
                        front: f.id,
                        enemy: None,
                        colour,
                        line: at,
                        home: at,
                    });
                }
            }
            let mut across: BTreeMap<&str, (Vec<Pos2>, Vec<u16>)> = BTreeMap::new();
            for s in (self.stretches.iter()).filter(|s| s.of == Target::Front(f.id)) {
                let (line, states) = across.entry(&s.enemy).or_default();
                line.extend(&s.points);
                states.push(s.theirs);
            }
            for (tag, (line, states)) in across {
                let of = world.countries.iter().find(|c| c.tag() == tag);
                let Some((c, (line, home))) = of.map(|c| c.def.color).zip(counter(&line, &states))
                else {
                    continue;
                };
                self.counters.push(Counter {
                    front: f.id,
                    enemy: Some(tag.to_owned()),
                    colour: [c.0, c.1, c.2],
                    line,
                    home,
                });
            }
            let to = f.objective.as_ref().and_then(middle);
            let from = to.and_then(|to| nearest(to, &mut ink.iter().copied()));
            if let (Some(from), Some(to)) = (from, to) {
                self.arrows.push(Arrow { colour, from, to });
            }
        }
        // The player's own have the first choice of place.
        self.counters.sort_by_key(|c| c.enemy.is_some());
    }

    fn paint(&mut self, painter: &egui::Painter, rect: Rect, camera: &Camera) {
        let sight = camera.sight(rect);
        let step = POINTS / camera.zoom;
        let courses: Vec<(Rgb, Vec<Pos2>)> = (self.stretches.iter())
            .filter(|s| sight.intersects(s.around))
            .flat_map(|s| {
                let course = thinned(&s.points, step);
                let on: Vec<Pos2> = (course.iter())
                    .map(|p| camera.to_screen(rect, *p))
                    .collect();
                let seen = in_sight(&on, rect.expand(EDGE));
                seen.into_iter().map(|run| (s.colour, run))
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
        let mut ink: Vec<[Pos2; 2]> = (courses.iter())
            .flat_map(|(_, points)| points.windows(2).map(|w| [w[0], w[1]]))
            .collect();
        for a in &self.arrows {
            let [from, to] = a.course(rect, camera);
            let way = (to - from).normalized();
            if way == Vec2::ZERO {
                continue;
            }
            arrow(painter, [from, to], fill(a.colour));
            ink.push([from + way * CLEAR, to]);
        }
        self.drawn.clear();
        self.ink = ink;
        if self.bare {
            return;
        }
        let ink = &self.ink;
        let mut taken: Vec<Rect> = Vec::new();
        for c in &self.counters {
            let line = camera.to_screen(rect, c.line);
            let home = camera.to_screen(rect, c.home);
            let way = (home - line).normalized();
            let way = if way == Vec2::ZERO {
                vec2(0.0, -1.0)
            } else {
                way
            };
            let Some(words) = self.words.get(&c.front) else {
                continue;
            };
            let (men, below) = match &c.enemy {
                None => (&words.men, &words.coming),
                Some(tag) => match words.enemies.get(tag) {
                    Some((men, read)) => (men, read),
                    None => continue,
                },
            };
            let ink_colour = colors::label_ink(255);
            let men = painter.layout_no_wrap(men.clone(), theme::sans_semibold(MEN), ink_colour);
            let below = below
                .as_ref()
                .map(|t| painter.layout_no_wrap(t.clone(), theme::sans_medium(COMING), ink_colour));
            let under = below.as_ref().map_or(Vec2::ZERO, |g| g.size());
            let size = vec2(
                (men.size().x + 40.0).max(under.x + 12.0),
                26.0 + if under.y > 0.0 { under.y + 1.0 } else { 0.0 },
            );
            let Some(piece) = place((line, way), size, rect, ink, &taken) else {
                continue;
            };
            taken.push(piece);
            // The lead, from the line to the counter's edge: the counter covers the rest of it.
            for (wide, ink) in [(4.0, colors::label_paper(210)), (1.5, ink_colour)] {
                painter.line_segment([line, piece.center()], Stroke::new(wide, ink));
            }
            painter.circle_filled(line, 3.0, ink_colour);
            let colour = fill(c.colour);
            painter.rect_filled(piece.translate(vec2(1.5, 2.5)), 3.0, colors::label_ink(90));
            painter.rect_filled(piece, 3.0, colors::label_paper(255));
            let edge = Stroke::new(1.5, ink_colour);
            painter.rect_stroke(piece, 3.0, edge, egui::StrokeKind::Inside);
            // The sign of troops on a staff map: a crossed box, on the front's colour.
            let sign = Rect::from_min_size(piece.min + vec2(6.0, 6.0), vec2(21.0, 14.0));
            painter.rect_filled(sign, 0.0, colour);
            let cross = Stroke::new(1.5, colors::label_paper(255));
            painter.line_segment([sign.left_top(), sign.right_bottom()], cross);
            painter.line_segment([sign.left_bottom(), sign.right_top()], cross);
            painter.rect_stroke(sign, 0.0, edge, egui::StrokeKind::Outside);
            let at = pos2(sign.right() + 6.0, sign.center().y - men.size().y / 2.0);
            painter.galley(at, men, ink_colour);
            if let Some(below) = below {
                painter.galley(piece.min + vec2(6.0, 24.0), below, ink_colour);
            }
            self.drawn.push(Drawn {
                front: c.front,
                enemy: c.enemy.is_some(),
                piece,
            });
        }
    }

    /// What is at a point of the screen: a counter first, then the nearest line, with the enemy
    /// across it.
    fn at(&self, rect: Rect, camera: &Camera, pos: Pos2) -> Option<(Target, Option<&str>)> {
        if let Some(d) = self.drawn.iter().find(|d| d.piece.contains(pos)) {
            return Some((Target::Front(d.front), None));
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
                let near = on.min_by(f32::total_cmp).filter(|d| *d <= REACH)?;
                Some((near, (s.of, Some(s.enemy.as_str()))))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, what)| what)
    }
}

/// An arrow of ink filled with the front's colour, from the line to the objective.
fn arrow(painter: &egui::Painter, [from, to]: [Pos2; 2], colour: egui::Color32) {
    let way = (to - from).normalized();
    let side = way.rot90();
    let neck = to - way * 16.0;
    for (more, ink) in [(1.5, colors::label_ink(255)), (0.0, colour)] {
        let (root, tip) = (from - way * more, to + way * (2.0 * more));
        let (thin, thick, head) = (3.0 + more, 5.0 + more, 11.0 + 1.5 * more);
        let neck = neck - way * more;
        let shaft = vec![
            root - side * thin,
            neck - side * thick,
            neck + side * thick,
            root + side * thin,
        ];
        painter.add(Shape::convex_polygon(shaft, ink, Stroke::NONE));
        let point = vec![neck - side * head, tip, neck + side * head];
        painter.add(Shape::convex_polygon(point, ink, Stroke::NONE));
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
        let none = self.fronts.stretches.is_empty() && self.fronts.counters.is_empty();
        if none || self.fronts.off {
            self.fronts.drawn.clear();
            return;
        }
        let painter = ui.painter().with_clip_rect(rect);
        self.fronts.paint(&painter, rect, camera);
        let on = |texel: Option<Pos2>| {
            let pos = camera.to_screen(rect, texel?);
            self.fronts.at(rect, camera, pos)
        };
        let [hovered, clicked] = [on(out.hovered_at), on(out.clicked_at)];
        out.front_enemy = (clicked.or(hovered)).and_then(|(_, enemy)| enemy.map(str::to_owned));
        [out.hovered_front, out.clicked_front] = [hovered, clicked].map(|t| t.map(|t| t.0));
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

    #[test]
    fn only_what_the_screen_shows_is_drawn() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0));
        let line: Vec<Pos2> = [-50.0, -20.0, 20.0, 60.0, 130.0, 160.0]
            .map(|x| pos2(x, 50.0))
            .to_vec();
        assert_eq!(in_sight(&line, screen), [line[1..5].to_vec()]);
        // Out and back in: two runs.
        let back = [10.0, 120.0, 150.0, 120.0, 90.0].map(|x| pos2(x, 50.0));
        let runs = in_sight(&back, screen);
        assert_eq!(runs, [back[..2].to_vec(), back[3..].to_vec()]);
        assert!(in_sight(&line[..1], screen).is_empty());
    }

    #[test]
    fn a_counter_starts_from_its_own_ground() {
        // The ground lies above the line at y = 0, which is on neither side.
        let home = beside(Pos2::ZERO, |p| p.y < -0.01).unwrap();
        assert!(home.y < -8.0 && home.x.abs() < 1.0, "{home:?}");
        assert_eq!(beside(Pos2::ZERO, |_| false), None);
    }

    #[test]
    fn a_counter_keeps_off_the_line_and_on_its_side() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        // A line that bends back over where the counter would go first.
        let ink = [
            [pos2(100.0, 300.0), pos2(400.0, 300.0)],
            [pos2(400.0, 300.0), pos2(440.0, 230.0)],
            [pos2(440.0, 230.0), pos2(700.0, 230.0)],
        ];
        let at = (pos2(400.0, 300.0), vec2(0.0, -1.0));
        let size = vec2(90.0, 42.0);
        let first = place(at, size, screen, &ink, &[]).unwrap();
        assert!(ink.iter().all(|s| !touches(first, *s)));
        assert!(first.bottom() < 300.0, "{first:?}");
        let next = place(at, size, screen, &ink, &[first]).unwrap();
        assert!(!next.intersects(first));
        assert!(ink.iter().all(|s| !touches(next, *s)));
    }
}
