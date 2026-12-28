//! The power lines of the map (`power_view`, switch `power_lines`): a wire on towers between the
//! cities of two neighbouring states. Up close it lies beside the railway, on the other side of
//! the straight way. The lens of the systems shows the lines from the distance of a continent, with
//! a node on the city of each state and a mark on what fails: the lines that carry all they can or
//! are cut, and the systems where power lacks, which show from any distance. The course is an
//! illustration, as the railway's: the simulation knows which two states a line joins.

use std::sync::Arc;

use bf_ui_kit::icons::{Icon, paint_icon};
use bf_ui_kit::palette::map::{label_ink, label_paper, power_short, wire, wire_full};
use egui::{
    Align2, Color32, ColorImage, Mesh, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions,
    Vec2, epaint::Vertex, vec2,
};

use super::rails::{BEND, Way, bow, pieces, thinned};
use super::{Camera, cities::Cities, lens::Lens};
use crate::power_view::{MapLine, PowerView, Standing, Use};
use crate::world::World;

/// A tower and the wire after it, along the line, and the strip they are drawn on, in points.
const TILE: [f32; 2] = [26.0, 13.0];
/// Pixels of the picture of the strip in a point.
const FINE: f32 = 2.0;
/// The strokes, each apart from the others without its colour: a thin wire, a thick one, dashes and
/// dots.
const THIN: usize = 0;
const THICK: usize = 1;
const DASHES: usize = 2;
const DOTS: usize = 3;
/// The strips of the picture, one over the other: the strokes, and the first two on towers.
const KINDS: usize = 6;
/// How much wider each class is drawn than the one below it.
const WIDER: f32 = 0.18;
/// A line shorter than this on the screen is a wire without towers, in points.
const NEAR: f32 = 60.0;
/// The lines drawn in one view.
const IN_VIEW: usize = 400;
/// Farther than this, in texels, two neighbours are on the two edges of the sheet.
const ACROSS: f32 = 3000.0;
/// The marks of shortage in one view, the greatest first.
const SHORTAGES: usize = 40;
/// Half the target of a node and of a line for the pointer, in points.
const NODE_REACH: f32 = 12.0;
const LINE_REACH: f32 = 6.0;

/// What the lens tells at this distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Distance {
    /// Areas and shortages.
    World,
    /// The lines, bare, and the nodes of the player's country.
    Continent,
    /// Towers, every node, and the names.
    Country,
}

/// From this zoom on the lines are drawn.
pub const LINES_FROM: f32 = 0.5;

pub fn distance(zoom: f32) -> Distance {
    match zoom {
        z if z < LINES_FROM => Distance::World,
        z if z < 2.2 => Distance::Continent,
        _ => Distance::Country,
    }
}

/// How wide the lines are drawn at this zoom.
fn width(zoom: f32) -> f32 {
    (1.0 + 0.3 * (zoom / 0.9).ln()).clamp(0.9, 2.0)
}

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The node of a state (index in `World::states`).
    Node(usize),
    /// The line between two states.
    Line([usize; 2]),
}

/// The lines as they stand, kept until the month's figures change.
#[derive(Default)]
pub struct Wires {
    /// Leaves them out, to measure what they cost.
    pub hidden: bool,
    /// The names of the states in the player's language, and whether it is English.
    pub names: Option<(bool, Vec<String>)>,
    /// The end from which the player is about to ask for a line.
    pub from: Option<usize>,
    /// The line chosen, on the map or in the list of works; it may not be there yet.
    pub picked: Option<[usize; 2]>,
    /// What the pointer was on in the last frame.
    pub under: Option<Target>,
    seen: Option<Arc<PowerView>>,
    lines: Vec<(MapLine, Way)>,
    /// Where the node of each state stands, in texels.
    places: Vec<Option<Pos2>>,
    tile: Option<TextureHandle>,
}

/// The course of a line; `None` without a city at each end.
fn lay(cities: &Cities, states: [usize; 2]) -> Option<Way> {
    let ends = [cities.of_state(states[0])?, cities.of_state(states[1])?];
    (ends[0].distance(ends[1]) < ACROSS).then_some(Way {
        ends,
        // The railway of the same border bends to the other side.
        bend: -bow(states),
    })
}

impl Wires {
    /// Lets go of the end and of the line chosen.
    pub fn choose_nothing(&mut self) {
        self.from = None;
        self.picked = None;
    }

    pub fn lines(&self) -> &[(MapLine, Way)] {
        &self.lines
    }

    fn follow(&mut self, world: &World, cities: &Cities) {
        let Some(view) = &world.live_power else {
            self.seen = None;
            self.lines.clear();
            self.places.clear();
            return;
        };
        if self.seen.as_ref().is_some_and(|s| Arc::ptr_eq(s, view)) {
            return;
        }
        self.seen = Some(Arc::clone(view));
        let laid = |l: &MapLine| Some((*l, lay(cities, l.states)?));
        self.lines = view.lines.iter().filter_map(laid).collect();
        self.places = (0..view.of.len()).map(|s| cities.of_state(s)).collect();
    }

    fn place(&self, s: usize) -> Option<Pos2> {
        *self.places.get(s)?
    }

    /// The node or the line at a point of the screen; a node comes first, where lines meet.
    pub fn at(&self, rect: Rect, camera: &Camera, pos: Pos2) -> Option<Target> {
        let view = self.seen.as_deref()?;
        let far = distance(camera.zoom);
        if far == Distance::World {
            return None;
        }
        let near = |s: usize| {
            let at = camera.to_screen(rect, self.place(s)?);
            let d = at.distance(pos);
            (d <= NODE_REACH).then_some((d, Target::Node(s)))
        };
        let nodes = (0..view.of.len())
            .filter(|&s| far == Distance::Country || view.is_mine(s))
            .filter_map(near);
        let along = |(line, way): &(MapLine, Way)| {
            let around = Rect::from_two_pos(way.ends[0], way.ends[1]);
            let reach = around.size().length() * BEND + LINE_REACH / camera.zoom;
            if !around.expand(reach).contains(camera.to_texel(rect, pos)) {
                return None;
            }
            let point = |i: u8| camera.to_screen(rect, way.at(f32::from(i) / 16.0));
            let d = (0..16)
                .map(|i| from_segment(pos, point(i), point(i + 1)))
                .fold(f32::MAX, f32::min);
            (d <= LINE_REACH).then_some((d, Target::Line(line.states)))
        };
        let nearest = |found: &mut dyn Iterator<Item = (f32, Target)>| {
            found.min_by(|a, b| a.0.total_cmp(&b.0)).map(|f| f.1)
        };
        nearest(&mut nodes.into_iter())
            .or_else(|| nearest(&mut self.lines.iter().filter_map(along)))
    }

    /// The states to outline: the two of the line chosen or under the pointer, or the whole
    /// system of the state under it.
    pub fn lit(&self, view: &PowerView, hovered: Option<usize>) -> Vec<usize> {
        let line = match self.under {
            Some(Target::Line(states)) => Some(states),
            _ => self.picked,
        };
        if let Some(states) = line {
            return states.to_vec();
        }
        let node = match self.under {
            Some(Target::Node(s)) => Some(s),
            _ => hovered,
        };
        node.map_or_else(Vec::new, |s| {
            (view.system_of(s)).map_or_else(|| vec![s], |sys| sys.states.clone())
        })
    }
}

fn from_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let way = b - a;
    let t = ((p - a).dot(way) / way.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
    p.distance(a + way * t)
}

/// The ink of a line and its stroke.
fn look(standing: Standing) -> (Color32, usize) {
    match standing {
        Standing::Working => (wire(230), THIN),
        Standing::Full => (wire_full(245), THICK),
        Standing::Fought | Standing::Parted => (wire(215), DASHES),
        Standing::GoingUp => (wire(235), DOTS),
    }
}

/// Lays the lines on the map, `shown` from 0 to 1 as the ground comes up; in the lens of the
/// systems, whole from the distance of a continent.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera,
    (world, cities): (&World, &Cities),
    wires: &mut Wires,
    (lens, shown): (Lens, f32),
) {
    let on = lens == Lens::Systems;
    let shown = if on { 1.0 } else { shown };
    if shown <= 0.0 || wires.hidden {
        return;
    }
    wires.follow(world, cities);
    let far = distance(camera.zoom);
    if wires.lines.is_empty() || far == Distance::World {
        return;
    }
    let sight = camera.sight(rect);
    // In the lens the nodes stand over the towns, and the lines go on to them.
    let towns: Vec<(Pos2, f32)> = if camera.zoom > 2.0 && !on {
        (cities.names(sight.expand(4.0)).iter())
            .map(|c| (c.at, c.radius.max(c.south) * 1.05 + 0.1))
            .collect()
    } else {
        Vec::new()
    };
    let tile = wires.tile.get_or_insert_with(|| {
        let options = TextureOptions::LINEAR_REPEAT;
        painter.ctx().load_texture("power-lines", tile(), options)
    });
    let mut mesh = Mesh::with_texture(tile.id());
    let in_view = wires.lines.iter().filter(|(_, w)| {
        let around = Rect::from_two_pos(w.ends[0], w.ends[1]);
        sight.intersects(around.expand(around.size().length() * BEND))
    });
    // The halo of the line chosen goes under its stroke.
    let picked = |(l, _): &&(MapLine, Way)| {
        (wires.picked).is_some_and(|[a, b]| l.states == [a, b] || l.states == [b, a])
    };
    if let Some((_, way)) = wires.lines.iter().find(picked).filter(|_| on) {
        chosen(painter, rect, camera, way, true);
    }
    let home = world
        .live_power
        .as_ref()
        .is_some_and(|v| v.home().is_some());
    for (line, way) in in_view.take(IN_VIEW) {
        let long = way.ends[0].distance(way.ends[1]) * camera.zoom;
        let (ink, stroke) = look(line.standing);
        let towers = far == Distance::Country && long > NEAR && stroke <= THICK;
        let kind = stroke + if towers { DOTS + 1 } else { 0 };
        let scale = (1.0 + WIDER * f32::from(line.class)) * width(camera.zoom);
        // Those of other countries are fainter.
        let whose = if on && home && !line.mine { 0.6 } else { 1.0 };
        let ink = ink.gamma_multiply(shown * whose);
        for piece in pieces(way, camera, rect, &towns) {
            let course = thinned(&piece);
            strip(&mut mesh, &course, scale, kind, ink);
            if on {
                // Paper under the ink: the line reads on every colour and on the relief.
                let wide = if stroke == THICK { 6.5 } else { 4.0 } * scale;
                let paper = label_paper(150).gamma_multiply(whose);
                painter.add(Shape::line(course, Stroke::new(wide, paper)));
            }
        }
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// Over the lines in the lens of the systems: the line chosen, the marks of what fails, the nodes
/// and the names of the states.
pub fn paint_marks(
    ui: &mut egui::Ui,
    rect: Rect,
    camera: &Camera,
    (world, cities): (&World, &Cities),
    wires: &Wires,
) {
    let Some(view) = world.live_power.as_deref().filter(|_| !wires.hidden) else {
        return;
    };
    let ui = &{
        let mut clipped = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        clipped.set_clip_rect(rect.intersect(ui.clip_rect()));
        clipped
    };
    let painter = ui.painter();
    let far = distance(camera.zoom);
    let sight = camera.sight(rect).expand(12.0 / camera.zoom);
    let place = |s: usize| wires.place(s).filter(|p| sight.contains(*p));
    let mut taken: Vec<Rect> = Vec::new();
    if far > Distance::World {
        let missing = wires.picked.filter(|states| view.line(*states).is_none());
        if let Some(way) = missing.and_then(|states| lay(cities, states)) {
            chosen(painter, rect, camera, &way, false);
        }
        for (line, way) in &wires.lines {
            let middle = way.at(0.5);
            if sight.contains(middle) {
                mark(painter, camera.to_screen(rect, middle), line.standing);
            }
        }
        for s in 0..view.of.len() {
            if far == Distance::Continent && !view.is_mine(s) {
                continue;
            }
            if let Some(at) = place(s) {
                let lit = wires.from == Some(s) || wires.under == Some(Target::Node(s));
                let at = camera.to_screen(rect, at);
                node(painter, at, view.of[s].is_some(), view.is_mine(s), lit);
                taken.push(Rect::from_center_size(at, Vec2::splat(10.0)));
            }
        }
    }
    let raise = if far == Distance::World { 0.0 } else { 18.0 };
    for (at, used) in shortages(view, |s| wires.place(s)) {
        let at = camera.to_screen(rect, at) - vec2(0.0, raise);
        let r = Rect::from_center_size(at, Vec2::splat(20.0));
        if !rect.intersects(r) || taken.iter().any(|t| t.intersects(r)) {
            continue;
        }
        taken.push(short(ui, at, used, far, world_english(wires)));
        if taken.len() > view.of.len() + SHORTAGES {
            break;
        }
    }
    if far == Distance::Country
        && let Some((_, names)) = &wires.names
    {
        // The player's states first, and the greater before the lesser.
        let mut order: Vec<usize> = (0..view.of.len()).filter(|&s| place(s).is_some()).collect();
        order.sort_by(|&a, &b| {
            (view.is_mine(b).cmp(&view.is_mine(a)))
                .then(view.used[b].demand.total_cmp(&view.used[a].demand))
        });
        for s in order {
            let (Some(at), Some(name)) = (place(s), names.get(s)) else {
                continue;
            };
            let at = camera.to_screen(rect, at) + vec2(0.0, 8.0);
            let strong = view.is_mine(s);
            if let Some(r) = written(painter, at, Align2::CENTER_TOP, name, strong, &taken) {
                taken.push(r);
            }
        }
    }
}

fn world_english(wires: &Wires) -> bool {
    wires.names.as_ref().is_some_and(|n| n.0)
}

/// The systems and the states on their own that lack power, those that lack the most first, and
/// where their mark goes: the city nearest to the middle of what they use, never the place of the
/// one state to blame.
fn shortages(view: &PowerView, city: impl Fn(usize) -> Option<Pos2>) -> Vec<(Pos2, Use)> {
    let alone = (0..view.of.len())
        .filter(|&s| view.of[s].is_none() && view.used[s].short())
        .filter_map(|s| Some((city(s)?, view.used[s])));
    let together = view.systems.iter().filter(|s| s.used.short());
    let together = together.filter_map(|system| {
        let at: Vec<(Pos2, f32)> = (system.states.iter())
            .filter_map(|&s| Some((city(s)?, view.used[s].demand.max(1.0) as f32)))
            .collect();
        let all: f32 = at.iter().map(|a| a.1).sum();
        let sum = at.iter().fold(Vec2::ZERO, |v, (p, w)| v + p.to_vec2() * *w);
        let middle = (sum / all.max(1.0)).to_pos2();
        let near = |a: &&(Pos2, f32), b: &&(Pos2, f32)| {
            a.0.distance(middle).total_cmp(&b.0.distance(middle))
        };
        Some((at.iter().min_by(near)?.0, system.used))
    });
    let mut all: Vec<(Pos2, Use)> = alone.chain(together).collect();
    let lack = |u: &Use| u.demand * (1.0 - u.met);
    all.sort_by(|a, b| lack(&b.1).total_cmp(&lack(&a.1)));
    all
}

/// The mark of a shortage, with the share met beside it up close; gives back the room it takes.
fn short(ui: &egui::Ui, at: Pos2, used: Use, far: Distance, english: bool) -> Rect {
    let painter = ui.painter();
    let half = if far == Distance::World { 7.0 } else { 9.0 };
    painter.circle(at, half, label_paper(245), Stroke::new(1.5, power_short()));
    let icon = Rect::from_center_size(at - vec2(0.0, 0.5), Vec2::splat(half * 1.35));
    paint_icon(ui, Icon::Alert, icon, power_short());
    let mut room = Rect::from_center_size(at, Vec2::splat(half * 2.0 + 2.0));
    if far == Distance::Country {
        let space = if english { "" } else { "\u{a0}" };
        let text = format!("{:.0}{space}%", used.met * 100.0);
        let from = at + vec2(half + 4.0, 0.0);
        if let Some(r) = written(painter, from, Align2::LEFT_CENTER, &text, true, &[]) {
            room = room.union(r);
        }
    }
    room
}

/// Text on a strip of paper, unless it falls on what is taken.
fn written(
    painter: &egui::Painter,
    at: Pos2,
    align: Align2,
    text: &str,
    strong: bool,
    taken: &[Rect],
) -> Option<Rect> {
    use bf_ui_kit::theme::{sans, sans_semibold};
    use bf_ui_kit::tokens::size;
    let font = if strong {
        sans_semibold(size::NOTE)
    } else {
        sans(size::NOTE)
    };
    let ink = label_ink(if strong { 255 } else { 215 });
    let galley = painter.layout_no_wrap(text.to_owned(), font, ink);
    let r = align.anchor_size(at, galley.size());
    if taken.iter().any(|t| t.intersects(r)) {
        return None;
    }
    painter.rect_filled(r.expand2(vec2(3.0, 0.0)), 2.0, label_paper(190));
    painter.galley(r.min, galley, ink);
    Some(r)
}

/// The node of a state: full when a line joins it to another, hollow when none does.
fn node(painter: &egui::Painter, at: Pos2, joined: bool, mine: bool, lit: bool) {
    let r = if mine { 4.5 } else { 3.5 };
    if lit {
        painter.circle(
            at,
            r + 5.0,
            label_paper(230),
            Stroke::new(2.0, label_ink(255)),
        );
    }
    let fill = if joined {
        label_ink(255)
    } else {
        label_paper(255)
    };
    painter.circle_filled(at, r + 1.5, label_paper(255));
    painter.circle(at, r, fill, Stroke::new(1.5, label_ink(255)));
}

/// What tells a line that fails at its middle: a full diamond where it carries all it can, a cross
/// where it is cut.
fn mark(painter: &egui::Painter, at: Pos2, standing: Standing) {
    let r = 6.0;
    match standing {
        Standing::Full => {
            let corners = [vec2(0.0, -r), vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0)];
            painter.add(Shape::convex_polygon(
                corners.map(|c| at + c).to_vec(),
                wire_full(255),
                Stroke::new(1.5, label_paper(255)),
            ));
        }
        Standing::Fought | Standing::Parted => {
            for (wide, ink) in [(5.0, label_paper(255)), (2.2, label_ink(255))] {
                for (x, y) in [(1.0, 1.0), (1.0, -1.0)] {
                    let arm = vec2(x, y) * (r * 0.75);
                    painter.line_segment([at - arm, at + arm], Stroke::new(wide, ink));
                }
            }
        }
        Standing::Working | Standing::GoingUp => {}
    }
}

/// A halo along the line chosen; where there is none yet, its course in dots.
fn chosen(painter: &egui::Painter, rect: Rect, camera: &Camera, way: &Way, there: bool) {
    let course: Vec<Pos2> = (0..=24u8)
        .map(|i| camera.to_screen(rect, way.at(f32::from(i) / 24.0)))
        .collect();
    let halo = label_paper(210);
    painter.add(Shape::line(course.clone(), Stroke::new(12.0, halo)));
    if !there {
        painter.extend(Shape::dotted_line(&course, label_ink(255), 7.0, 2.0));
    }
}

/// A piece of line as the map draws it, for a legend.
pub fn sample(ui: &egui::Ui, rect: Rect, standing: Standing) {
    let id = egui::Id::unique("power-lines-sample");
    let kept: Option<TextureHandle> = ui.data(|d| d.get_temp(id));
    let tile = kept.unwrap_or_else(|| {
        let options = TextureOptions::LINEAR_REPEAT;
        let t = ui.ctx().load_texture("power-lines", tile(), options);
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let mut mesh = Mesh::with_texture(tile.id());
    let (ink, stroke) = look(standing);
    let course = [rect.left_center(), rect.right_center()];
    strip(&mut mesh, &course, 1.0, stroke, ink);
    ui.painter().add(Shape::mesh(mesh));
    mark(ui.painter(), rect.center(), standing);
}

/// The node as the map draws it, for a legend.
pub fn sample_node(ui: &egui::Ui, at: Pos2, joined: bool) {
    node(ui.painter(), at, joined, true, false);
}

/// The mark of a shortage, for a legend.
pub fn sample_short(ui: &egui::Ui, at: Pos2) {
    short(ui, at, Use::default(), Distance::World, false);
}

/// A tone of the ground, for a legend.
pub fn sample_tone(ui: &egui::Ui, rect: Rect, tone: [u8; 3]) {
    let edge = Stroke::new(1.0, label_ink(200));
    let fill = bf_ui_kit::palette::fill(tone);
    (ui.painter()).rect(rect, 2.0, fill, edge, egui::StrokeKind::Inside);
}

/// The strips in white, for the ink of each line: the strokes, and over the first two a mast with
/// two arms, seen from the side as on a map's legend.
fn tile() -> ColorImage {
    let [w, h] = TILE.map(|side| (side * FINE) as usize);
    let pixels = (0..w * h * KINDS)
        .map(|i| {
            let (x, row) = (i % w, i / w);
            let (kind, y) = (row / h, row % h);
            let along = (x as f32 + 0.5) / FINE;
            let off = ((y as f32 + 0.5) / FINE - TILE[1] / 2.0).abs();
            let covered = |half: f32, from: f32| ((half - from) * FINE + 0.5).clamp(0.0, 1.0);
            let bar = |at: f32, half: f32| covered(0.6, (along - at).abs()) * covered(half, off);
            let tower = if kind > DOTS {
                bar(5.0, 4.6).max(bar(7.6, 2.6)).max(bar(2.4, 2.6))
            } else {
                0.0
            };
            // Both go into the length of the strip a whole number of times.
            let (dash, dot) = (along % 13.0, along % 6.5);
            let stroke = match kind % (DOTS + 1) {
                THIN => covered(0.65, off),
                THICK => covered(1.9, off),
                DASHES => covered(1.0, off) * covered(3.5, (dash - 6.5).abs()),
                _ => covered(1.5, off.hypot(dot - 3.25)),
            };
            Color32::WHITE.gamma_multiply(tower.max(stroke))
        })
        .collect();
    ColorImage::new([w, h * KINDS], pixels)
}

/// Lays a course of two points or more on the mesh, two corners at each point.
fn strip(mesh: &mut Mesh, course: &[Pos2], scale: f32, kind: usize, ink: Color32) {
    let mut along = 0.0;
    for (i, &p) in course.iter().enumerate() {
        let before = course[i.saturating_sub(1)];
        let after = course[(i + 1).min(course.len() - 1)];
        let side = (after - before).normalized().rot90() * (TILE[1] / 2.0 * scale);
        along += p.distance(before);
        let first = mesh.vertices.len() as u32;
        for (pos, v) in [(p - side, 0.0), (p + side, 1.0)] {
            mesh.vertices.push(Vertex {
                pos,
                uv: Pos2::new(along / (TILE[0] * scale), (kind as f32 + v) / KINDS as f32),
                color: ink,
            });
        }
        if i > 0 {
            mesh.add_triangle(first - 2, first - 1, first);
            mesh.add_triangle(first - 1, first, first + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power_view::System;

    #[test]
    fn the_strokes_differ_without_their_colour() {
        let tile = tile();
        let [w, all] = tile.size;
        let h = all / KINDS;
        for kind in 0..KINDS {
            assert!((0..w).all(|x| {
                tile[(x, kind * h)].a() == 0 && tile[(x, (kind + 1) * h - 1)].a() == 0
            }));
        }
        // How long the ink is on the line, and how wide.
        let long = |kind: usize| {
            (0..w)
                .filter(|&x| tile[(x, kind * h + h / 2)].a() > 100)
                .count()
        };
        let wide = |kind: usize| {
            let inked = |x: usize| (0..h).filter(|y| tile[(x, kind * h + y)].a() > 100).count();
            (0..w).map(inked).max().unwrap()
        };
        assert_eq!((long(THIN), long(THICK)), (w, w));
        assert!(wide(THICK) > 2 * wide(THIN));
        assert!(long(DASHES) < w && long(DOTS) < w);
        // The dashes are longer than the dots, and fewer.
        let runs = |kind: usize| {
            let on = |x: usize| tile[(x % w, kind * h + h / 2)].a() > 100;
            (0..w).filter(|&x| on(x) && !on(x + 1)).count()
        };
        assert!(runs(DASHES) < runs(DOTS));
        // On towers, the first two rise over the wire.
        assert!(wide(DOTS + 1) > 2 * wide(THIN) && wide(DOTS + 2) > wide(THICK));
    }

    #[test]
    fn a_shortage_is_marked_in_the_middle_of_the_system() {
        let used = |demand, met| Use { demand, met };
        let view = PowerView {
            systems: vec![System {
                states: vec![0, 1, 2],
                head: 0,
                used: used(300.0, 0.8),
            }],
            of: vec![Some(0), Some(0), Some(0), None, None],
            used: vec![
                used(100.0, 1.0),
                used(100.0, 1.0),
                used(100.0, 0.4),
                used(500.0, 0.5),
                used(100.0, 0.95),
            ],
            ..Default::default()
        };
        let city = |s: usize| Some(Pos2::new(s as f32 * 10.0, 0.0));
        let found = shortages(&view, city);
        // The state on its own lacks more; the one with nearly all it asks for has no mark.
        let at: Vec<f32> = found.iter().map(|(p, _)| p.x).collect();
        assert_eq!(at, [30.0, 10.0]);
        assert_eq!(found[1].1.met, 0.8);
    }

    #[test]
    fn a_segment_is_as_far_as_its_nearest_point() {
        let (a, b) = (Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0));
        assert_eq!(from_segment(Pos2::new(5.0, 3.0), a, b), 3.0);
        assert_eq!(from_segment(Pos2::new(14.0, 3.0), a, b), 5.0);
        assert_eq!(from_segment(Pos2::new(3.0, 4.0), a, a), 5.0);
    }

    #[test]
    fn a_line_lies_on_the_other_side_of_its_railway() {
        let ends = [Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0)];
        let rail = Way {
            ends,
            bend: bow([3, 4]),
        };
        let line = Way {
            ends,
            bend: -bow([3, 4]),
        };
        assert!(rail.at(0.5).y * line.at(0.5).y < 0.0);
        assert_eq!(rail.at(1.0), line.at(1.0));
    }
}
