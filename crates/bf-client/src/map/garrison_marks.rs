//! The occupied land on the map: a dashed line in the occupier's colour round what it holds, which
//! annexed land does not have, and on each occupied state a helmet with the men who keep it, on
//! the colour of how far they cover the need. From afar one mark stands for all that a country
//! holds of another.

use std::sync::Arc;

use bf_ui_kit::Icon;
use bf_ui_kit::palette::{Rgb, fill, map as colors};
use bf_ui_kit::theme;
use egui::{Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::front_lines::in_sight;
use super::lens::{Lens, country_ink};
use super::state_borders::{StateBorders, middle};
use super::theatres::thinned;
use super::{Camera, MapData, MapView};
use crate::occupation_view::Garrisoned;
use crate::war_view::ControlView;
use crate::world::World;

/// A mark to draw, its words in the player's language.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// The states it stands for (map state ids).
    pub states: Vec<u16>,
    pub garrisoned: Garrisoned,
    /// The men there; empty before the first week.
    pub men: String,
}

struct Edge {
    colour: Rgb,
    points: Vec<Pos2>,
    around: Rect,
}

#[derive(Default)]
pub struct GarrisonInk {
    seen: Option<(Option<Arc<ControlView>>, usize)>,
    edges: Vec<Edge>,
    /// One for each state, the worst kept first, and one for each country's land held by another.
    pub near: Vec<Mark>,
    pub far: Vec<Mark>,
    /// Where each mark of the last frame lies, with its states.
    drawn: Vec<(Vec<u16>, Rect)>,
}

/// The side of the helmet, and the text size of the men.
const SIGN: f32 = 16.0;
const MEN: f32 = 13.0;
/// A dash of the line round the occupied land and the gap after it, in points.
const DASH: [f32; 2] = [9.0, 6.0];

/// The colour behind the helmet.
pub fn colour(g: Garrisoned) -> Color32 {
    match g {
        Garrisoned::Coming => colors::label_ink(255),
        Garrisoned::Whole => fill(colors::MET),
        Garrisoned::Short => fill(colors::HALF),
        Garrisoned::VeryShort => fill(colors::SHORT),
    }
}

impl GarrisonInk {
    /// The marks of the last frame: the states of each and where it lies.
    pub fn marks(&self) -> &[(Vec<u16>, Rect)] {
        &self.drawn
    }

    /// Whether any line parts occupied land.
    pub fn has_edges(&self) -> bool {
        !self.edges.is_empty()
    }

    /// Whether the name of a country at `r` would lie under a mark as last drawn.
    pub(super) fn covers(&self, r: Rect) -> bool {
        self.drawn.iter().any(|(_, m)| m.intersects(r))
    }

    fn follow(&mut self, world: &World, borders: &StateBorders) {
        let same = |a: &Option<Arc<ControlView>>| match (a, &world.live_control) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if (self.seen.as_ref()).is_some_and(|(c, o)| same(c) && *o == world.owners_seen) {
            return;
        }
        self.seen = Some((world.live_control.clone(), world.owners_seen));
        self.edges.clear();
        let Some(control) = world.live_control.as_deref() else {
            return;
        };
        if control.occupied.is_empty() {
            return;
        }
        for (states, points, around) in borders.stretches() {
            // The coast needs none: the stripes end there.
            if states.contains(&0) {
                continue;
            }
            let [a, b] = states.map(|s| control.occupier(s));
            // Between two occupiers it takes the first one's colour.
            let Some(by) = a.or(b).filter(|_| a != b) else {
                continue;
            };
            let of = world.countries.iter().find(|c| c.tag() == by);
            self.edges.push(Edge {
                colour: country_ink(of.map(|c| c.def.color)),
                points: points.to_vec(),
                around,
            });
        }
    }

    fn paint_edges(&self, painter: &egui::Painter, rect: Rect, camera: &Camera) {
        let sight = camera.sight(rect);
        let step = 2.0 / camera.zoom;
        for e in self.edges.iter().filter(|e| sight.intersects(e.around)) {
            let course: Vec<Pos2> = (thinned(&e.points, step).iter())
                .map(|p| camera.to_screen(rect, *p))
                .collect();
            for run in in_sight(&course, rect.expand(8.0)) {
                painter.add(Shape::line(
                    run.clone(),
                    Stroke::new(4.5, colors::label_paper(220)),
                ));
                let ink = Stroke::new(2.5, fill(e.colour));
                painter.extend(Shape::dashed_line(&run, ink, DASH[0], DASH[1]));
            }
        }
    }

    /// `taken`: the counters of the fronts, which come first.
    fn paint_marks(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        camera: &Camera,
        (world, map): (&World, &MapData),
        far: bool,
        mut taken: Vec<Rect>,
    ) {
        self.drawn.clear();
        let painter = ui.painter().with_clip_rect(rect);
        let ink = colors::label_ink(255);
        for m in if far { &self.far } else { &self.near } {
            let Some(at) = anchor(world, map, &m.states) else {
                continue;
            };
            let at = camera.to_screen(rect, at);
            let men = (!m.men.is_empty())
                .then(|| painter.layout_no_wrap(m.men.clone(), theme::sans_semibold(MEN), ink));
            let text = men.as_ref().map_or(0.0, |g| g.size().x + 10.0);
            let piece = Rect::from_center_size(at, vec2(SIGN + 8.0 + text, SIGN + 6.0));
            // One that would lie on another waits for the map to come closer.
            if !rect.intersects(piece) || taken.iter().any(|t| t.expand(2.0).intersects(piece)) {
                continue;
            }
            painter.rect_filled(piece.translate(vec2(1.0, 2.0)), 3.0, colors::label_ink(90));
            painter.rect_filled(piece, 3.0, colors::label_paper(255));
            let sign = Rect::from_min_size(piece.min, vec2(SIGN + 8.0, piece.height()));
            painter.rect_filled(sign, 3.0, colour(m.garrisoned));
            let edge = Stroke::new(1.2, ink);
            painter.rect_stroke(piece, 3.0, edge, egui::StrokeKind::Inside);
            let helmet = Rect::from_center_size(sign.center(), egui::Vec2::splat(SIGN));
            // Dark on the light tone of a short garrison, as light on the others.
            let on = match m.garrisoned {
                Garrisoned::Short => ink,
                _ => colors::label_paper(255),
            };
            bf_ui_kit::paint_icon(ui, Icon::Helmet, helmet, on);
            if let Some(men) = men {
                let at = pos2(sign.right() + 5.0, piece.center().y - men.size().y / 2.0);
                painter.galley(at, men, ink);
            }
            taken.push(piece);
            self.drawn.push((m.states.clone(), piece));
        }
    }
}

/// Where a mark of `states` stands: the middle of the one nearest to the middle of them all.
pub(super) fn anchor(world: &World, map: &MapData, states: &[u16]) -> Option<Pos2> {
    let all: Vec<Pos2> = (states.iter())
        .filter_map(|s| middle(world, map, *s))
        .collect();
    let sum = all.iter().fold(egui::Vec2::ZERO, |a, p| a + p.to_vec2());
    let mean = (sum / all.len().max(1) as f32).to_pos2();
    (all.into_iter()).min_by(|a, b| a.distance_sq(mean).total_cmp(&b.distance_sq(mean)))
}

impl MapView {
    fn shows_occupation(&self) -> bool {
        matches!(self.lens, Lens::Political | Lens::Fronts | Lens::War)
    }

    /// The line round the occupied land, under the names and the fronts.
    pub(super) fn paint_occupied(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        camera: &Camera,
        (world, map): (&World, &MapData),
    ) {
        let (true, Some(borders)) = (self.shows_occupation(), &map.borders) else {
            return;
        };
        self.garrisons.follow(world, borders);
        let painter = ui.painter().with_clip_rect(rect);
        self.garrisons.paint_edges(&painter, rect, camera);
    }

    /// The garrisons, over all but the counters of the fronts.
    pub(super) fn paint_garrisons(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        camera: &Camera,
        of: (&World, &MapData),
        far: bool,
    ) {
        if !self.shows_occupation() {
            self.garrisons.drawn.clear();
            return;
        }
        // The lens of the war draws no fronts.
        let taken = match self.lens {
            Lens::War => Vec::new(),
            _ => self.fronts.pieces(),
        };
        self.garrisons.paint_marks(ui, rect, camera, of, far, taken);
    }
}
