//! The power lines of the map (`power_view`, switch `power_lines`), in the lens of the systems
//! alone: a stroke between the cities of two neighbouring states, on the other side of the straight
//! way from the railway. They show from the distance of a continent, with a node on the city of
//! each state and a mark on what fails: the lines that carry all they can or are cut, and the
//! systems where power lacks. Those of the player's country show from any distance; the others' only
//! up close, in the common ink. The course is an illustration, as the railway's: the simulation
//! knows which two states a line joins.

use std::collections::HashMap;
use std::sync::Arc;

use bf_ui_kit::icons::{Icon, paint_icon};
use bf_ui_kit::palette::map::{label_ink, label_paper, power_short, wire, wire_full};
use egui::{
    Align2, Color32, ColorImage, Mesh, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions,
    Vec2, epaint::Vertex, vec2,
};

use super::rails::{BEND, Way, bow, pieces, thinned};
use super::{Camera, MapData, cities::Cities};
use crate::power_view::{MapLine, PowerView, Standing, System, Use};
use crate::world::World;

/// A stretch of the strokes, along the line, and the strip they are drawn on, in points.
const TILE: [f32; 2] = [26.0, 13.0];
/// Pixels of the picture of the strip in a point.
const FINE: f32 = 2.0;
/// The strokes, each apart from the others without its colour: a thin wire, a thick one and dots.
const THIN: usize = 0;
const THICK: usize = 1;
const DOTS: usize = 2;
/// The strips of the picture, one over the other.
const KINDS: usize = 3;
/// Half the break of a line that is cut, round its cross, in points.
const BREAK: f32 = 14.0;
/// How much wider each class is drawn than the one below it.
const WIDER: f32 = 0.18;
/// The lines drawn in one view.
const IN_VIEW: usize = 400;
/// Farther than this, in texels, two neighbours are on the two edges of the sheet.
const ACROSS: f32 = 3000.0;
/// The marks of shortage in one view, the greatest first.
const SHORTAGES: usize = 40;
/// Half the target of a node and of a line for the pointer, in points.
const NODE_REACH: f32 = 12.0;
const LINE_REACH: f32 = 6.0;
/// How far apart two nodes come when a click falls where their targets meet, in points.
const PARTED: f32 = 4.0 * NODE_REACH;
/// The dashes of a line only looked at, in points.
const PREVIEW: [f32; 2] = [16.0, 8.0];
/// How much is left of a node that cannot be the other end while one is chosen.
const FADED: f32 = 0.3;

/// What the lens tells at this distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Distance {
    /// Areas and shortages.
    World,
    /// The lines, bare, and the nodes of the player's country.
    Continent,
    /// Every node and shortage, and the names of the states.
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

/// What the marks say, in the player's language.
#[derive(Default)]
pub struct Words {
    pub english: bool,
    /// Of each state.
    pub names: Vec<String>,
    /// The stamp of a line only looked at.
    pub preview: String,
    /// The name of each system of the player's, by its head.
    pub systems: HashMap<usize, String>,
    /// "System of Moscow", by the same: from close by, where the names are of states.
    pub titles: HashMap<usize, String>,
    /// What each shortage says, by the state it goes by (`PowerView::shortages`).
    /// Those of the player's country alone: another's has its sign, and the tip its words.
    pub met: HashMap<usize, String>,
    /// The month it was written from.
    pub of: Option<Arc<PowerView>>,
}

/// What of the lens is in view ([`Wires::in_sight`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InSight {
    /// The map is close enough for the lines to be drawn.
    pub drawn: bool,
    /// The ways the lines stand, but for those of other countries at their limit.
    pub standing: Vec<Standing>,
    /// A line of another country at its limit.
    pub full_abroad: bool,
    /// Nodes of states with a line, and of states without.
    pub nodes: [bool; 2],
    /// The seal of a shortage.
    pub short: bool,
    /// The ground of the player's systems, of their states without a line, and of the others.
    pub tones: [bool; 3],
}

/// The lines as they stand, kept until the month's figures change.
#[derive(Default)]
pub struct Wires {
    /// Leaves them out, to measure what they cost.
    pub hidden: bool,
    pub words: Words,
    /// The end from which the player is about to ask for a line.
    pub from: Option<usize>,
    /// The other ends it could have.
    pub valid: Vec<usize>,
    /// The line chosen, on the map or in the list of works; it may not be there yet. The first is
    /// the end the choice began from.
    pub picked: Option<[usize; 2]>,
    /// The end that power is to reach, for a line not up yet.
    pub toward: Option<usize>,
    /// No line can go between the two chosen: nothing is drawn from one to the other.
    pub unfit: bool,
    /// States a figure of the legend leads to, outlined until something else is chosen.
    pub marked: Vec<usize>,
    /// What the HUD covers, which no name goes under.
    pub covered: Vec<Rect>,
    /// What the pointer was on in the last frame.
    pub under: Option<Target>,
    seen: Option<Arc<PowerView>>,
    lines: Vec<(MapLine, Way)>,
    /// Where the node of each state stands, in texels.
    places: Vec<Option<Pos2>>,
    tile: Option<TextureHandle>,
}

/// Where the node of a state stands: on its city, or in its middle when it has none.
pub fn stands(world: &World, cities: &Cities, state: usize) -> Option<Pos2> {
    let middle = || {
        let center = world.states.get(state)?.def.center;
        Some(Pos2::new(center.0, center.1))
    };
    cities.of_state(state).or_else(middle)
}

/// The course of a line; `None` where its ends are on the two edges of the sheet.
fn lay(ends: [Option<Pos2>; 2], states: [usize; 2]) -> Option<Way> {
    let ends = [ends[0]?, ends[1]?];
    (ends[0].distance(ends[1]) < ACROSS).then_some(Way {
        ends,
        // The railway of the same border bends to the other side.
        bend: -bow(states),
    })
}

impl Wires {
    /// Lets go of the end and of the line chosen, and of the states marked.
    pub fn choose_nothing(&mut self) {
        self.from = None;
        self.picked = None;
        self.marked.clear();
        self.valid.clear();
    }

    /// An end or a line is chosen, and its card is up.
    pub fn on_line(&self) -> bool {
        self.from.is_some() || self.picked.is_some()
    }

    /// Something is chosen or marked.
    pub fn chosen(&self) -> bool {
        self.from.is_some() || self.picked.is_some() || !self.marked.is_empty()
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
        self.places = (0..view.of.len())
            .map(|s| stands(world, cities, s))
            .collect();
        let laid = |l: &MapLine| Some((*l, lay(l.states.map(|s| self.place(s)), l.states)?));
        self.lines = view.lines.iter().filter_map(laid).collect();
    }

    /// The state is an end of the line being chosen, or may be the other: seen and named at any
    /// distance.
    fn called(&self, s: usize) -> bool {
        self.from == Some(s)
            || self.valid.contains(&s)
            || self.picked.is_some_and(|p| p.contains(&s))
    }

    /// Where the nodes of the player's country are drawn, for what should leave them in sight.
    pub fn nodes_at_home(&self) -> impl Iterator<Item = Pos2> {
        let view = self.seen.as_deref().filter(|_| !self.hidden);
        (0..self.places.len())
            .filter(move |&s| view.is_some_and(|v| v.is_mine(s)))
            .filter_map(|s| self.place(s))
    }

    /// Where the node of a state stands, in texels.
    pub fn place(&self, s: usize) -> Option<Pos2> {
        *self.places.get(s)?
    }

    /// The node or the line at a point of the screen; a node comes first, where lines meet.
    pub fn at(&self, rect: Rect, camera: &Camera, pos: Pos2) -> Option<Target> {
        let view = self.seen.as_deref()?;
        let far = distance(camera.zoom);
        // From afar only the ends of the line being chosen are there.
        if far == Distance::World && self.from.is_none() {
            return None;
        }
        let near = |s: usize| {
            let at = camera.to_screen(rect, self.place(s)?);
            let d = at.distance(pos);
            (d <= NODE_REACH).then_some((d, Target::Node(s)))
        };
        let nodes = (0..view.of.len())
            .filter(|&s| match far {
                Distance::World => self.called(s),
                Distance::Continent => view.is_mine(s),
                Distance::Country => true,
            })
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
        let lines = || {
            let drawn = self.lines.iter().filter(|_| far > Distance::World);
            nearest(&mut drawn.filter_map(along))
        };
        nearest(&mut nodes.into_iter()).or_else(lines)
    }

    /// Where a click falls when the targets of two nodes meet there: the two states, the nearest
    /// first, the middle of them and the zoom that parts them. The first end of a line is the
    /// player's, so only those count then.
    pub fn crowded(
        &self,
        rect: Rect,
        camera: &Camera,
        pos: Pos2,
    ) -> Option<([usize; 2], Pos2, f32)> {
        let view = self.seen.as_deref()?;
        let mut near: Vec<(f32, Pos2, Pos2, usize)> = (0..view.of.len())
            .filter(|&s| view.is_mine(s) || self.from.is_some())
            .filter_map(|s| {
                let place = self.place(s)?;
                let at = camera.to_screen(rect, place);
                Some((at.distance(pos), at, place, s))
            })
            .filter(|n| n.0 <= 3.0 * NODE_REACH)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let [first, second, ..] = near[..] else {
            return None;
        };
        let apart = first.1.distance(second.1);
        (first.0 <= NODE_REACH && apart <= 2.0 * NODE_REACH).then(|| {
            let zoom = camera.zoom * PARTED / apart.max(1.0);
            let middle = first.2 + (second.2 - first.2) / 2.0;
            ([first.3, second.3], middle, zoom)
        })
    }

    /// What the lens draws in the part of the map in view, for a legend that tells no more.
    pub fn in_sight(&self, rect: Rect, camera: &Camera) -> InSight {
        let mut out = InSight::default();
        let Some(view) = self.seen.as_deref().filter(|_| !self.hidden) else {
            return out;
        };
        let far = distance(camera.zoom);
        let sight = camera.sight(rect);
        let watched = view.home().is_none();
        let seen = |s: usize, sight: &Rect| self.place(s).is_some_and(|p| sight.contains(p));
        out.drawn = far > Distance::World;
        if out.drawn {
            for (line, way) in &self.lines {
                let ours = line.mine || watched;
                if !sight.intersects(Rect::from_two_pos(way.ends[0], way.ends[1])) {
                    continue;
                }
                match line.standing {
                    Standing::Full if !ours => out.full_abroad = true,
                    standing => out.standing.push(standing),
                }
            }
            for s in (0..view.of.len()).filter(|&s| seen(s, &sight)) {
                if view.is_mine(s) || far == Distance::Country {
                    let joined = usize::from(view.of[s].is_none());
                    out.nodes[joined] = true;
                }
            }
        }
        let place = |s: usize| self.place(s);
        out.short = shortages(view, place)
            .iter()
            .any(|l| (watched || view.is_mine(l.state)) && sight.contains(l.at));
        // The ground of a state reaches past its city.
        let around = sight.expand(60.0 / camera.zoom);
        for s in (0..view.of.len()).filter(|&s| seen(s, &around)) {
            let of_mine =
                (view.system_of(s)).is_some_and(|sys| sys.states.iter().any(|&s| view.is_mine(s)));
            let tone = match (of_mine, view.is_mine(s)) {
                (true, _) => 0,
                (false, true) => 1,
                (false, false) => 2,
            };
            out.tones[tone] = true;
        }
        out
    }

    /// The states to outline: the two of the line chosen or under the pointer, or the whole
    /// system of the state under it, or those marked.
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
        if !self.marked.is_empty() && !matches!(self.under, Some(Target::Node(_))) {
            return self.marked.clone();
        }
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

/// The ink of a line and its stroke. The red of one at its limit is for the country that can do
/// something about it.
fn look(standing: Standing, ours: bool) -> (Color32, usize) {
    match standing {
        Standing::Working => (wire(230), THIN),
        Standing::Full if ours => (wire_full(245), THICK),
        Standing::Full => (wire(230), THICK),
        // Whole and grey: it is there, and no power goes through.
        Standing::Fought | Standing::Parted => (label_ink(120), THIN),
        Standing::GoingUp => (wire(235), DOTS),
    }
}

/// Lays the lines on the map, whole from the distance of a continent.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera,
    (world, cities): (&World, &Cities),
    wires: &mut Wires,
) {
    if wires.hidden {
        return;
    }
    wires.follow(world, cities);
    if wires.lines.is_empty() || distance(camera.zoom) == Distance::World {
        return;
    }
    let sight = camera.sight(rect);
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
    if let Some((_, way)) = wires.lines.iter().find(picked) {
        halo(painter, rect, camera, way);
    }
    let home = (world.live_power.as_ref()).is_some_and(|v| v.home().is_some());
    for (line, way) in in_view.take(IN_VIEW) {
        let (ink, stroke) = look(line.standing, line.mine || !home);
        let scale = (1.0 + WIDER * f32::from(line.class)) * width(camera.zoom);
        // Those of other countries are fainter.
        let whose = if home && !line.mine { 0.6 } else { 1.0 };
        let ink = ink.gamma_multiply(whose);
        let cut = matches!(line.standing, Standing::Fought | Standing::Parted);
        let hole = cut.then(|| (way.at(0.5), BREAK / camera.zoom));
        for piece in pieces(way, camera, rect, hole.as_slice()) {
            let course = thinned(&piece);
            strip(&mut mesh, &course, scale, stroke, ink);
            // Paper under the ink: the line reads on every colour and on the relief.
            let wide = if stroke == THICK { 6.5 } else { 4.0 } * scale;
            let paper = label_paper(150).gamma_multiply(whose);
            painter.add(Shape::line(course, Stroke::new(wide, paper)));
        }
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

/// Over the lines: the line only looked at, the marks of what fails, the nodes and the names of the
/// states.
pub fn paint_marks(
    ui: &mut egui::Ui,
    rect: Rect,
    camera: &Camera,
    (world, map): (&World, &MapData),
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
    let mut taken = wires.covered.clone();
    // While one end is chosen, what cannot be the other steps back.
    let choosing = wires.from.is_some();
    let open = |s: usize| !choosing || wires.from == Some(s) || wires.valid.contains(&s);
    let watched = view.home().is_none();
    if far > Distance::World {
        for (line, way) in &wires.lines {
            let middle = way.at(0.5);
            if sight.contains(middle) {
                let at = camera.to_screen(rect, middle);
                mark(painter, at, line.standing, line.mine || watched);
            }
        }
    }
    if far > Distance::World || wires.on_line() {
        let missing = (wires.picked).filter(|states| !wires.unfit && view.line(*states).is_none());
        if let Some(way) = missing.and_then(|states| lay(states.map(|s| wires.place(s)), states)) {
            taken.push(preview(ui, rect, camera, &way, &wires.words.preview));
        }
        for s in 0..view.of.len() {
            let drawn = match far {
                Distance::World => false,
                Distance::Continent => view.is_mine(s),
                Distance::Country => true,
            };
            if !drawn && !wires.called(s) {
                continue;
            }
            if let Some(at) = place(s) {
                let end = wires.from == Some(s) || wires.picked.is_some_and(|p| p.contains(&s));
                let ring = if wires.toward == Some(s) && end {
                    Ring::Open
                } else if end {
                    Ring::From
                } else if wires.under == Some(Target::Node(s)) && open(s) {
                    Ring::Under
                } else if choosing && open(s) {
                    Ring::Open
                } else {
                    Ring::None
                };
                let at = camera.to_screen(rect, at);
                let shown = if open(s) { 1.0 } else { FADED };
                node(
                    painter,
                    at,
                    (view.of[s].is_some(), view.is_mine(s)),
                    ring,
                    shown,
                );
                taken.push(Rect::from_center_size(at, Vec2::splat(10.0)));
            }
        }
    }
    // The state at a point of the screen, and whether the ground there is of the system of `s`.
    let state_at = |p: Pos2| {
        let id = usize::from(map.id_at(camera.to_texel(rect, p)));
        let i = id.checked_sub(1)?;
        world.provinces.get(i)?.state
    };
    let theirs = |s: usize, p: Pos2| {
        state_at(p).is_none_or(|t| t == s || view.of[t].is_some() && view.of[t] == view.of[s])
    };
    let raise = if far == Distance::World { 0.0 } else { 18.0 };
    let mut marks = 0;
    for lack in shortages(view, |s| wires.place(s)) {
        // The others' shortages do not call from afar, nor while a line is being chosen.
        let ours = watched || view.is_mine(lack.state);
        if !ours && (far < Distance::Country || wires.on_line()) {
            continue;
        }
        let at = camera.to_screen(rect, lack.at) - vec2(0.0, raise);
        let r = Rect::from_center_size(at, Vec2::splat(20.0));
        if !rect.intersects(r) || taken.iter().any(|t| t.intersects(r)) {
            continue;
        }
        let mark = short(ui, at, ours);
        taken.push(mark);
        let text = wires.words.met.get(&lack.state);
        if let Some(text) = text.filter(|_| far == Distance::Country) {
            // Over the ground of those that lack it, as far as there is a side for that.
            let on = |p: Pos2| theirs(lack.state, p);
            taken.extend(beside(painter, mark, text, ours, &taken, on));
        }
        marks += 1;
        if marks > SHORTAGES {
            break;
        }
    }
    if far == Distance::Continent && !wires.on_line() {
        // The names of the systems, until those of the states take their place. The smaller first:
        // the greater have more cities to stand by.
        let mut systems: Vec<&System> = view.systems.iter().collect();
        systems.sort_by_key(|s| (s.states.len(), s.head));
        let mut names: Vec<Rect> = Vec::new();
        for system in systems {
            let Some(name) = wires.words.systems.get(&system.head) else {
                continue;
            };
            // By any other city than its head's it would read as the name of that city's state:
            // there it says that it is a system.
            let title = wires.words.titles.get(&system.head);
            let by = cities(view, system, |s| wires.place(s));
            let head: Vec<Pos2> = wires.place(system.head).into_iter().collect();
            let ways = [(title, &by), (Some(name), &head)];
            // The sea beside it is no ground of its.
            let on = |p: Pos2| state_at(p).is_some() && theirs(system.head, p);
            // On its own ground alone, by the city nearest to the middle; with no room left, over
            // the nodes, never over another name or a panel. One wider than its system waits for
            // the map to come closer.
            let find = |taken: &dyn Fn(&Rect) -> bool| {
                ways.iter().find_map(|(name, by)| {
                    let name = (*name)?;
                    let size = lettering(painter, name, (true, 1.0)).size();
                    (by.iter().take(CITIES))
                        .flat_map(|at| sides(camera.to_screen(rect, *at)))
                        .map(|(at, align)| (align.anchor_size(at, size), (at, align)))
                        .filter(|(r, _)| whole(painter, *r) && !taken(r))
                        .find(|(r, _)| strays(r, on) == 0)
                        .map(|(_, side)| (side, name))
                })
            };
            let hits = |all: &[Rect], r: &Rect| all.iter().any(|t| t.intersects(*r));
            let found = find(&|r| hits(&taken, r) || hits(&names, r))
                .or_else(|| find(&|r| hits(&wires.covered, r) || hits(&names, r)));
            if let Some(((at, align), name)) = found {
                names.extend(written(painter, at, align, name, (true, 1.0), &[]));
            }
        }
    }
    if far == Distance::Country || wires.on_line() {
        // The state a system goes by has the name of the system, but while a line is chosen.
        let title = |s: usize| (wires.words.titles.get(&s)).filter(|_| !wires.on_line());
        // The ends of the line, the systems, the player's states, and the greater before the
        // lesser.
        let named =
            |s: &usize| place(*s).is_some() && (far == Distance::Country || wires.called(*s));
        let mut order: Vec<usize> = (0..view.of.len()).filter(named).collect();
        order.sort_by(|&a, &b| {
            (wires.called(b).cmp(&wires.called(a)))
                .then(title(b).is_some().cmp(&title(a).is_some()))
                .then(view.is_mine(b).cmp(&view.is_mine(a)))
                .then(view.used[b].demand.total_cmp(&view.used[a].demand))
        });
        for s in order {
            let name = title(s).or_else(|| wires.words.names.get(s));
            let (Some(at), Some(name)) = (place(s), name) else {
                continue;
            };
            let at = camera.to_screen(rect, at);
            let look = (view.is_mine(s), if open(s) { 1.0 } else { FADED });
            let drawn = aside(painter, at, name, look, &taken).or_else(|| {
                // An end is named even over a mark, never under a panel.
                let called = wires.called(s);
                called.then(|| aside(painter, at, name, look, &wires.covered))?
            });
            taken.extend(drawn);
        }
    }
}

/// The cities of a system its name is tried by.
const CITIES: usize = 12;

/// Room kept between a text and the edge of the map, in points.
const EDGE: f32 = 12.0;

/// The text would lie whole on the map, clear of its edge.
fn whole(painter: &egui::Painter, r: Rect) -> bool {
    painter.clip_rect().shrink(EDGE).contains_rect(r)
}

/// The sides of a node where its name goes, the best first, clear of the ring of an end.
fn sides(at: Pos2) -> [(Pos2, Align2); 4] {
    [
        (at + vec2(0.0, 13.0), Align2::CENTER_TOP),
        (at - vec2(0.0, 13.0), Align2::CENTER_BOTTOM),
        (at + vec2(17.0, 0.0), Align2::LEFT_CENTER),
        (at - vec2(17.0, 0.0), Align2::RIGHT_CENTER),
    ]
}

/// How many of the points along the edges of `r` fall off the ground it speaks of.
fn strays(r: &Rect, theirs: impl Fn(Pos2) -> bool) -> usize {
    let across = |i: u8| r.left() + r.width() * f32::from(i) / 6.0;
    (0..=6)
        .flat_map(|i| [r.top(), r.bottom()].map(|y| Pos2::new(across(i), y)))
        .filter(|p| !theirs(*p))
        .count()
}

/// A name under the node at `at`, or on the first side of it that is free.
fn aside(
    painter: &egui::Painter,
    at: Pos2,
    name: &str,
    look: (bool, f32),
    taken: &[Rect],
) -> Option<Rect> {
    (sides(at).into_iter()).find_map(|(at, align)| written(painter, at, align, name, look, taken))
}

/// What a mark says, on the side of it that covers the least of other states; `None` where no side
/// is free.
fn beside(
    painter: &egui::Painter,
    mark: Rect,
    text: &str,
    strong: bool,
    taken: &[Rect],
    theirs: impl Fn(Pos2) -> bool,
) -> Option<Rect> {
    let sides = [
        (mark.right_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER),
        (mark.left_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER),
        (mark.center_top() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM),
        (mark.center_bottom() + vec2(0.0, 3.0), Align2::CENTER_TOP),
    ];
    let galley = lettering(painter, text, (strong, 1.0));
    let (_, (at, align)) = (sides.into_iter())
        .map(|(at, align)| (align.anchor_size(at, galley.size()), (at, align)))
        .filter(|(r, _)| whole(painter, *r))
        .filter(|(r, _)| !taken.iter().any(|t| *t != mark && t.intersects(*r)))
        .map(|(r, side)| (strays(&r, &theirs), side))
        .min_by_key(|s| s.0)?;
    written(painter, at, align, text, (strong, 1.0), &[])
}

/// A system, or a state on its own, that lacks power.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lack {
    /// The state it goes by: the head of the system, or itself.
    state: usize,
    at: Pos2,
    used: Use,
}

/// The cities of a system, the nearest to the middle of what it uses first.
fn cities(view: &PowerView, system: &System, city: impl Fn(usize) -> Option<Pos2>) -> Vec<Pos2> {
    let mut at: Vec<(Pos2, f32)> = (system.states.iter())
        .filter_map(|&s| Some((city(s)?, view.used[s].demand.max(1.0) as f32)))
        .collect();
    let all: f32 = at.iter().map(|a| a.1).sum();
    let sum = at.iter().fold(Vec2::ZERO, |v, (p, w)| v + p.to_vec2() * *w);
    let middle = (sum / all.max(1.0)).to_pos2();
    at.sort_by(|a, b| a.0.distance(middle).total_cmp(&b.0.distance(middle)));
    at.into_iter().map(|a| a.0).collect()
}

/// The shortages, the greatest first, and where their mark goes: the middle of the system, never
/// the place of the one state to blame.
fn shortages(view: &PowerView, city: impl Fn(usize) -> Option<Pos2>) -> Vec<Lack> {
    let place = |(state, used): (usize, Use)| {
        let at = match view.system_of(state) {
            Some(system) => *cities(view, system, &city).first()?,
            None => city(state)?,
        };
        Some(Lack { state, at, used })
    };
    let mut all: Vec<Lack> = view.shortages().filter_map(place).collect();
    let lack = |l: &Lack| l.used.demand * (1.0 - l.used.met);
    all.sort_by(|a, b| lack(b).total_cmp(&lack(a)));
    all
}

/// The mark of a shortage, of one size at any distance; gives back the room it takes. The player's
/// own is a full seal; another country's, the bare sign in the common ink.
fn short(ui: &egui::Ui, at: Pos2, ours: bool) -> Rect {
    let painter = ui.painter();
    let (half, ink) = if ours {
        painter.circle(at, 10.0, power_short(), Stroke::new(1.5, label_paper(255)));
        (10.0, label_paper(255))
    } else {
        (7.0, label_ink(215))
    };
    let icon = Rect::from_center_size(at - vec2(0.0, 0.5), Vec2::splat(half * 1.35));
    paint_icon(ui, Icon::Alert, icon, ink);
    Rect::from_center_size(at, Vec2::splat(half * 2.0 + 2.0))
}

/// The letters of the marks, `(strong, shown)`, a step larger on a large screen.
fn lettering(
    painter: &egui::Painter,
    text: &str,
    (strong, shown): (bool, f32),
) -> Arc<egui::Galley> {
    use bf_ui_kit::theme::{sans, sans_semibold};
    use bf_ui_kit::tokens::size;
    let step = if crate::screens::large(painter.ctx()) {
        2.0
    } else {
        0.0
    };
    let font = if strong {
        sans_semibold(size::SMALL + step)
    } else {
        sans(size::SMALL + step)
    };
    let ink = label_ink(if strong { 255 } else { 215 }).gamma_multiply(shown);
    painter.layout_no_wrap(text.to_owned(), font, ink)
}

/// Text on a strip of paper, unless it falls on what is taken or past the edge of the map.
fn written(
    painter: &egui::Painter,
    at: Pos2,
    align: Align2,
    text: &str,
    (strong, shown): (bool, f32),
    taken: &[Rect],
) -> Option<Rect> {
    let galley = lettering(painter, text, (strong, shown));
    let r = align.anchor_size(at, galley.size());
    if !whole(painter, r) || taken.iter().any(|t| t.intersects(r)) {
        return None;
    }
    painter.rect_filled(
        r.expand2(vec2(3.0, 0.0)),
        2.0,
        label_paper(190).gamma_multiply(shown),
    );
    painter.galley(r.min, galley, label_ink(255));
    Some(r)
}

/// What goes round a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ring {
    None,
    /// Where the line being chosen may go, or goes: the ring alone.
    Open,
    /// The end it starts from: a full node in the ring, or either end of a line that is up.
    From,
    /// Under the pointer: the node as it is, in the ring.
    Under,
}

/// The node of a state, `(joined, mine)`: full when a line joins it to another, hollow when none
/// does. While a line is chosen its ends say only which is which.
fn node(painter: &egui::Painter, at: Pos2, (joined, mine): (bool, bool), ring: Ring, shown: f32) {
    let r = if mine { 4.5 } else { 3.5 };
    let ink = label_ink(255).gamma_multiply(shown);
    let paper = label_paper(255).gamma_multiply(shown);
    match ring {
        Ring::None => {}
        Ring::Open => {
            painter.circle(
                at,
                NODE_REACH - 2.0,
                label_paper(230),
                Stroke::new(2.5, ink),
            );
            return;
        }
        Ring::From | Ring::Under => {
            painter.circle(at, NODE_REACH, label_paper(230), Stroke::new(2.5, ink));
        }
    }
    painter.circle_filled(at, r + 1.5, paper);
    painter.circle(
        at,
        r,
        if joined || ring == Ring::From {
            ink
        } else {
            paper
        },
        Stroke::new(1.5, ink),
    );
}

/// What tells a line that fails at its middle: a diamond where it carries all it can, full in the
/// player's country and hollow in another, and a cross where it is cut.
fn mark(painter: &egui::Painter, at: Pos2, standing: Standing, ours: bool) {
    let r = 6.0;
    match standing {
        Standing::Full => {
            let corners = [vec2(0.0, -r), vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0)];
            let (fill, edge) = if ours {
                (wire_full(255), label_paper(255))
            } else {
                (label_paper(255), wire(230))
            };
            painter.add(Shape::convex_polygon(
                corners.map(|c| at + c).to_vec(),
                fill,
                Stroke::new(1.5, edge),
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

/// The paper under the line chosen; gives back its course.
fn halo(painter: &egui::Painter, rect: Rect, camera: &Camera, way: &Way) -> Vec<Pos2> {
    let course: Vec<Pos2> = (0..=24u8)
        .map(|i| camera.to_screen(rect, way.at(f32::from(i) / 24.0)))
        .collect();
    painter.add(Shape::line(
        course.clone(),
        Stroke::new(12.0, label_paper(210)),
    ));
    course
}

/// The course of a line only looked at, in long dashes, with a stamp that says so; gives back the
/// room of the stamp.
fn preview(ui: &egui::Ui, rect: Rect, camera: &Camera, way: &Way, stamp: &str) -> Rect {
    use bf_ui_kit::{theme, tokens::size};
    let painter = ui.painter();
    let course = halo(painter, rect, camera, way);
    let ink = label_ink(255);
    let [dash, gap] = PREVIEW;
    painter.extend(Shape::dashed_line(
        &course,
        Stroke::new(2.5, ink),
        dash,
        gap,
    ));
    // Beside the middle of the line, on the side it bends to.
    let middle = course[course.len() / 2];
    let along = course[course.len() - 1] - course[0];
    let out = middle - (course[0] + along / 2.0);
    let side = if out.length() > 0.5 {
        out.normalized()
    } else {
        along.normalized().rot90()
    };
    let galley = painter.layout_no_wrap(stamp.to_owned(), theme::stamp(size::SMALL), ink);
    let room = galley.size() + vec2(12.0, 6.0);
    let at = middle + side * (12.0 + (room.x * side.x.abs() + room.y * side.y.abs()) / 2.0);
    let r = Rect::from_center_size(at, room);
    let edge = Stroke::new(1.5, ink);
    painter.rect(r, 2.0, label_paper(240), edge, egui::StrokeKind::Inside);
    painter.galley(r.min + vec2(6.0, 3.0), galley, ink);
    r
}

/// A piece of line as the map draws it, for a legend: of the player's country, or of another.
pub fn sample(ui: &egui::Ui, rect: Rect, standing: Standing, ours: bool) {
    let id = egui::Id::unique("power-lines-sample");
    let kept: Option<TextureHandle> = ui.data(|d| d.get_temp(id));
    let tile = kept.unwrap_or_else(|| {
        let options = TextureOptions::LINEAR_REPEAT;
        let t = ui.ctx().load_texture("power-lines", tile(), options);
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let mut mesh = Mesh::with_texture(tile.id());
    let (ink, stroke) = look(standing, ours);
    let [left, right] = [rect.left_center(), rect.right_center()];
    if matches!(standing, Standing::Fought | Standing::Parted) {
        // In the little room of a legend the break is as wide as the cross.
        let half = vec2(8.0, 0.0);
        strip(&mut mesh, &[left, rect.center() - half], 1.0, stroke, ink);
        strip(&mut mesh, &[rect.center() + half, right], 1.0, stroke, ink);
    } else {
        strip(&mut mesh, &[left, right], 1.0, stroke, ink);
    }
    ui.painter().add(Shape::mesh(mesh));
    mark(ui.painter(), rect.center(), standing, ours);
}

/// The node as the map draws it, for a legend.
pub fn sample_node(ui: &egui::Ui, at: Pos2, joined: bool) {
    node(ui.painter(), at, (joined, true), Ring::None, 1.0);
}

/// The mark of a shortage, for a legend.
pub fn sample_short(ui: &egui::Ui, at: Pos2) {
    short(ui, at, true);
}

/// A tone of the ground, for a legend.
pub fn sample_tone(ui: &egui::Ui, rect: Rect, tone: [u8; 3]) {
    let edge = Stroke::new(1.0, label_ink(200));
    let fill = bf_ui_kit::palette::fill(tone);
    (ui.painter()).rect(rect, 2.0, fill, edge, egui::StrokeKind::Inside);
}

/// The strokes in white, for the ink of each line.
fn tile() -> ColorImage {
    let [w, h] = TILE.map(|side| (side * FINE) as usize);
    let pixels = (0..w * h * KINDS)
        .map(|i| {
            let (x, row) = (i % w, i / w);
            let (kind, y) = (row / h, row % h);
            let along = (x as f32 + 0.5) / FINE;
            let off = ((y as f32 + 0.5) / FINE - TILE[1] / 2.0).abs();
            let covered = |half: f32, from: f32| ((half - from) * FINE + 0.5).clamp(0.0, 1.0);
            // It goes into the length of the strip a whole number of times.
            let dot = along % 6.5;
            let stroke = match kind {
                THIN => covered(0.65, off),
                THICK => covered(1.9, off),
                _ => covered(1.5, off.hypot(dot - 3.25)),
            };
            Color32::WHITE.gamma_multiply(stroke)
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
        assert!(long(DOTS) < w);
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
        let at: Vec<f32> = found.iter().map(|l| l.at.x).collect();
        assert_eq!(at, [30.0, 10.0]);
        assert_eq!((found[1].used.met, found[1].state), (0.8, 0));
    }

    /// A click where the targets of two nodes meet comes closer, until they are apart.
    #[test]
    fn a_click_between_two_nodes_comes_closer() {
        let view = PowerView {
            of: vec![None; 3],
            mine: vec![true, true, false],
            ..Default::default()
        };
        let wires = Wires {
            seen: Some(Arc::new(view)),
            places: [(0.0, 0.0), (10.0, 0.0), (200.0, 0.0)]
                .map(|(x, y)| Some(Pos2::new(x, y)))
                .to_vec(),
            ..Default::default()
        };
        let rect = Rect::from_center_size(Pos2::ZERO, Vec2::splat(1000.0));
        let near = Camera::at(Pos2::ZERO, 2.0);
        let (states, at, zoom) = wires
            .crowded(rect, &near, Pos2::ZERO)
            .expect("two in reach");
        assert_eq!(states, [0, 1]);
        assert_eq!(at, Pos2::new(5.0, 0.0));
        let closer = Camera::at(at, zoom);
        let node = closer.to_screen(rect, Pos2::ZERO);
        assert_eq!(wires.crowded(rect, &closer, node), None);
        // Another country's node starts no line, and one with room round it is one target.
        assert_eq!(wires.crowded(rect, &near, Pos2::new(400.0, 0.0)), None);
    }

    /// The legend tells what is in view, and nothing of what is out of it.
    #[test]
    fn the_legend_follows_the_picture() {
        let line = |states: [usize; 2], standing, mine| MapLine {
            states,
            border: (states[0] as u32, states[1] as u32),
            class: 0,
            kv: 60,
            circuits: 1,
            standing,
            flow: 0.0,
            capacity: 1.0,
            mine,
            work: None,
        };
        let used = |met| Use { demand: 100.0, met };
        let system = |states: Vec<usize>| System {
            head: states[0],
            states,
            used: used(1.0),
        };
        let view = PowerView {
            systems: vec![system(vec![0, 1]), system(vec![3, 4])],
            of: vec![Some(0), Some(0), None, Some(1), Some(1)],
            used: vec![used(1.0), used(1.0), used(0.5), used(1.0), used(1.0)],
            mine: vec![true, true, true, false, false],
            ..Default::default()
        };
        let places: Vec<Option<Pos2>> = [0.0, 20.0, 400.0, 1000.0, 1020.0]
            .map(|x| Some(Pos2::new(x, 0.0)))
            .to_vec();
        let lines = [
            line([0, 1], Standing::Working, true),
            line([3, 4], Standing::Full, false),
        ];
        let wires = Wires {
            lines: (lines.into_iter())
                .map(|l| (l, lay(l.states.map(|s| places[s]), l.states).unwrap()))
                .collect(),
            seen: Some(Arc::new(view)),
            places,
            ..Default::default()
        };
        let rect = Rect::from_center_size(Pos2::ZERO, Vec2::splat(300.0));
        let at = |x: f32, zoom| wires.in_sight(rect, &Camera::at(Pos2::new(x, 0.0), zoom));
        let home = at(10.0, 3.0);
        assert_eq!(home.standing, [Standing::Working]);
        assert_eq!(
            (home.nodes, home.tones),
            ([true, false], [true, false, false])
        );
        assert!(!home.short && !home.full_abroad);
        let alone = at(400.0, 3.0);
        assert!(alone.standing.is_empty() && alone.short);
        assert_eq!(
            (alone.nodes, alone.tones),
            ([false, true], [false, true, false])
        );
        let abroad = at(1010.0, 3.0);
        assert!(abroad.full_abroad && abroad.standing.is_empty());
        assert_eq!(abroad.tones, [false, false, true]);
        // From afar neither the lines nor the nodes are drawn.
        let far = at(400.0, 0.2);
        assert!(far.standing.is_empty() && !far.full_abroad && far.short);
        assert_eq!(far.nodes, [false, false]);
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
