//! The borders of the states as lines of ink for the lens of the power systems: a dark one round
//! each system, a heavier one where two countries meet, and the outline of what the pointer is on.
//! The first two go to the GPU with the ink of the theatres (`theatre_ink`) and change with the
//! systems; the outline is drawn frame by frame.

use std::ops::Range;
use std::sync::Arc;

use egui::{Pos2, Rect, Shape, Stroke, pos2};

use super::theatre_ink::{InkCallback, Lines, Uniforms, Weight};
use super::theatres::{STEPS, level, thinned};
use super::{Camera, MapData};
use crate::power_view::PowerView;
use crate::world::World;
use bf_ui_kit::palette::map as colors;

/// The middle of a state, on its own ground: a bay or a neighbour may lie at the middle of its
/// box, and then the province nearest to it that owns its own middle takes the mark.
pub(super) fn middle(world: &World, map: &MapData, id: u16) -> Option<Pos2> {
    let state = world.states.get(usize::from(id).checked_sub(1)?)?;
    let center = pos2(state.def.center.0, state.def.center.1);
    let mine = |p: Pos2| {
        let there = usize::from(map.id_at(p));
        there != 0 && map.state_of.get(there) == Some(&id)
    };
    if mine(center) {
        return Some(center);
    }
    let nearest = (world.provinces.iter())
        .filter(|p| map.state_of.get(usize::from(p.def.id)) == Some(&id))
        .map(|p| pos2(p.def.center.0, p.def.center.1))
        .filter(|p| mine(*p))
        .min_by(|a, b| a.distance_sq(center).total_cmp(&b.distance_sq(center)));
    Some(nearest.unwrap_or(center))
}

/// A stretch of border between two states, or of coast.
struct Stretch {
    /// The provinces on its sides; 0 is water.
    sides: [u16; 2],
    /// Their states, from 1; 0 is none.
    states: [u16; 2],
    points: Vec<Pos2>,
    around: Rect,
}

/// Every border between states, from the vector map.
pub struct StateBorders(Vec<Stretch>);

impl StateBorders {
    pub fn new(state_of: &[u16], arcs: &bf_map::Arcs) -> Self {
        let state = |id: u16| state_of.get(usize::from(id)).copied().unwrap_or(0);
        let point = |p: &bf_map::Point| {
            let (x, y) = arcs.texel(*p);
            Pos2::new(x as f32, y as f32)
        };
        let apart = arcs.arcs.iter().filter(|a| state(a.left) != state(a.right));
        Self(
            apart
                .map(|a| {
                    let all: Vec<Pos2> = a.points.iter().map(point).collect();
                    let points = thinned(&all, STEPS[0]);
                    Stretch {
                        sides: [a.left, a.right],
                        states: [state(a.left), state(a.right)],
                        around: Rect::from_points(&points),
                        points,
                    }
                })
                .collect(),
        )
    }

    /// The states on the sides of each stretch (from 1; 0 is none), its points and its box.
    pub(super) fn stretches(&self) -> impl Iterator<Item = ([u16; 2], &[Pos2], Rect)> {
        (self.0.iter()).map(|b| (b.states, b.points.as_slice(), b.around))
    }

    /// The outline of the states `lit` (index in `World::states`), coast and all: ink on paper.
    pub fn outline(&self, painter: &egui::Painter, rect: Rect, camera: &Camera, lit: &[usize]) {
        let on = |s: u16| {
            usize::from(s)
                .checked_sub(1)
                .is_some_and(|s| lit.contains(&s))
        };
        let sight = camera.sight(rect);
        let step = STEPS[level(camera.zoom)];
        let edge: Vec<Vec<Pos2>> = (self.0.iter())
            .filter(|b| on(b.states[0]) != on(b.states[1]) && sight.intersects(b.around))
            .map(|b| {
                let course = thinned(&b.points, step);
                course.iter().map(|p| camera.to_screen(rect, *p)).collect()
            })
            .collect();
        for (wide, ink) in [
            (5.0, colors::label_paper(235)),
            (2.5, colors::label_ink(255)),
        ] {
            let stroke = Stroke::new(wide, ink);
            painter.extend(edge.iter().map(|e| Shape::line(e.clone(), stroke)));
        }
    }
}

/// The lines round the systems and the countries, made anew when a state changes system or hands.
#[derive(Default)]
pub struct SystemsInk {
    seen: Option<(Vec<Option<usize>>, usize)>,
    lines: Arc<Lines>,
    levels: [Range<u32>; STEPS.len()],
}

/// What a border parts: two countries, two systems, or nothing that this lens tells apart.
fn weight(
    owners: [Option<usize>; 2],
    states: [u16; 2],
    of: impl Fn(u16) -> Option<usize>,
) -> Option<Weight> {
    if states.contains(&0) {
        // The coast is an outline already.
        None
    } else if owners[0] != owners[1] {
        Some(Weight::Country)
    } else {
        (of(states[0]) != of(states[1])).then_some(Weight::System)
    }
}

impl SystemsInk {
    fn follow(&mut self, world: &World, view: &PowerView, borders: &StateBorders) {
        let now = |s: &(Vec<Option<usize>>, usize)| s.0 == view.of && s.1 == world.owners_seen;
        if self.seen.as_ref().is_some_and(now) {
            return;
        }
        self.seen = Some((view.of.clone(), world.owners_seen));
        let owner = |id: u16| {
            let p = usize::from(id).checked_sub(1);
            p.and_then(|p| world.provinces.get(p)?.owner)
        };
        let of = |s: u16| (view.of.get(usize::from(s) - 1).copied()).flatten();
        let mut drawn: Vec<(Weight, &Stretch)> = (borders.0.iter())
            .filter_map(|b| Some((weight(b.sides.map(owner), b.states, of)?, b)))
            .collect();
        // The countries last, over the systems.
        drawn.sort_by_key(|(w, _)| *w);
        let mut lines = Lines::default();
        self.levels = STEPS.map(|step| {
            let from = lines.0.len() as u32;
            for (weight, b) in &drawn {
                lines.add(&thinned(&b.points, step), [0, 0], *weight);
            }
            from..lines.0.len() as u32
        });
        self.lines = Arc::new(lines);
    }

    pub fn paint(
        &mut self,
        painter: &egui::Painter,
        rect: Rect,
        camera: &Camera,
        world: &World,
        borders: &StateBorders,
    ) {
        let Some(view) = world.live_power.as_deref() else {
            return;
        };
        self.follow(world, view, borders);
        let range = self.levels[level(camera.zoom)].clone();
        if range.is_empty() {
            return;
        }
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            InkCallback {
                lines: Arc::clone(&self.lines),
                range,
                uniforms: Uniforms::new(
                    painter,
                    rect,
                    camera,
                    [colors::label_ink(235), colors::label_paper(120)],
                    // From afar the lines are thin, or they would cover the small countries.
                    ((camera.zoom - 0.15) / 0.75).clamp(0.45, 1.0),
                ),
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_border_weighs_what_it_parts() {
        // States 1 and 2 share a system, 3 has its own and 4 none.
        let of = |s: u16| [Some(0), Some(0), Some(1), None][usize::from(s) - 1];
        let home = [Some(7), Some(7)];
        assert_eq!(weight(home, [1, 2], of), None);
        assert_eq!(weight(home, [2, 3], of), Some(Weight::System));
        assert_eq!(weight(home, [2, 4], of), Some(Weight::System));
        assert_eq!(
            weight([Some(7), Some(8)], [1, 2], of),
            Some(Weight::Country)
        );
        assert_eq!(weight([Some(7), None], [2, 0], of), None);
    }
}
