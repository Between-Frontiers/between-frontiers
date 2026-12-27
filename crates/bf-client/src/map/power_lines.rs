//! The power lines of the map (`power_view`, switch `power_lines`): a wire on towers between the
//! cities of two neighbouring states. Up close it lies beside the railway, on the other side of
//! the straight way; in the lens of the systems it shows from any distance. The course is an
//! illustration, as the railway's: the simulation knows which two states a line joins.

use std::sync::Arc;

use bf_ui_kit::palette::map::{wire, wire_full};
use egui::{
    Color32, ColorImage, Mesh, Pos2, Rect, Shape, TextureHandle, TextureOptions, epaint::Vertex,
};

use super::rails::{BEND, Way, bow, pieces, thinned};
use super::{Camera, cities::Cities, lens::Lens};
use crate::power_view::{MapLine, PowerView, Standing};
use crate::world::World;

/// A tower and the wire after it, along the line, and the strip they are drawn on, in points.
const TILE: [f32; 2] = [26.0, 13.0];
/// Pixels of the picture of the strip in a point.
const FINE: f32 = 2.0;
/// The strips of the picture, one over the other: whole, stopped (the wire broken), and going up
/// (towers without a wire).
const KINDS: usize = 3;
/// How much wider each class is drawn than the one below it.
const WIDER: f32 = 0.18;
/// A line shorter than this on the screen is a wire without towers, in points.
const NEAR: f32 = 60.0;
/// The lines drawn in one view.
const IN_VIEW: usize = 400;
/// Farther than this, in texels, two neighbours are on the two edges of the sheet.
const ACROSS: f32 = 1000.0;

/// The lines as they stand, kept until the month's figures change.
#[derive(Default)]
pub struct Wires {
    /// Leaves them out, to measure what they cost.
    pub hidden: bool,
    seen: Option<Arc<PowerView>>,
    lines: Vec<(MapLine, Way)>,
    tile: Option<TextureHandle>,
}

impl Wires {
    pub fn lines(&self) -> &[(MapLine, Way)] {
        &self.lines
    }

    fn follow(&mut self, world: &World, cities: &Cities) {
        let Some(view) = &world.live_power else {
            self.seen = None;
            self.lines.clear();
            return;
        };
        if self.seen.as_ref().is_some_and(|s| Arc::ptr_eq(s, view)) {
            return;
        }
        self.seen = Some(Arc::clone(view));
        let laid = |l: &MapLine| {
            let ends = [cities.of_state(l.states[0])?, cities.of_state(l.states[1])?];
            let way = Way {
                ends,
                // The railway of the same border bends to the other side.
                bend: -bow(l.states),
            };
            (ends[0].distance(ends[1]) < ACROSS).then_some((*l, way))
        };
        self.lines = view.lines.iter().filter_map(laid).collect();
    }
}

/// The ink of a line and its strip of the picture.
fn look(standing: Standing) -> (Color32, usize) {
    match standing {
        Standing::Working => (wire(230), 0),
        Standing::Full => (wire_full(240), 0),
        Standing::Stopped => (wire(170), 1),
        Standing::GoingUp => (wire(200), 2),
    }
}

/// Lays the lines on the map, `shown` from 0 to 1 as the ground comes up; whole in the lens of the
/// systems.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera,
    (world, cities): (&World, &Cities),
    wires: &mut Wires,
    (lens, shown): (Lens, f32),
) {
    let shown = if lens == Lens::Systems { 1.0 } else { shown };
    if shown <= 0.0 || wires.hidden {
        return;
    }
    wires.follow(world, cities);
    if wires.lines.is_empty() {
        return;
    }
    let sight = camera.sight(rect);
    let towns: Vec<(Pos2, f32)> = if camera.zoom > 2.0 {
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
    for (line, way) in in_view.take(IN_VIEW) {
        let long = way.ends[0].distance(way.ends[1]) * camera.zoom;
        let (ink, kind) = look(line.standing);
        let scale = (1.0 + WIDER * f32::from(line.class)) * (long / NEAR).clamp(0.45, 1.0);
        for piece in pieces(way, camera, rect, &towns) {
            strip(
                &mut mesh,
                &thinned(&piece),
                scale,
                kind,
                ink.gamma_multiply(shown),
            );
        }
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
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
    let (ink, kind) = look(standing);
    strip(
        &mut mesh,
        &[rect.left_center(), rect.right_center()],
        1.0,
        kind,
        ink,
    );
    ui.painter().add(Shape::mesh(mesh));
}

/// The strips in white, for the ink of each line: a mast with two arms, seen from the side as on a
/// map's legend, and the wire.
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
            let tower = bar(5.0, 4.6).max(bar(7.6, 2.6)).max(bar(2.4, 2.6));
            let wire = match kind {
                0 => covered(0.65, off),
                1 if (10.0..14.5).contains(&along) || (19.0..23.5).contains(&along) => {
                    covered(0.65, off)
                }
                _ => 0.0,
            };
            Color32::WHITE.gamma_multiply(tower.max(wire))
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
    fn the_strips_are_clear_at_the_sides_and_differ_by_their_wire() {
        let tile = tile();
        let [w, all] = tile.size;
        let h = all / KINDS;
        for kind in 0..KINDS {
            assert!((0..w).all(|x| {
                tile[(x, kind * h)].a() == 0 && tile[(x, (kind + 1) * h - 1)].a() == 0
            }));
            // A tower in each.
            assert!(tile[((5.0 * FINE) as usize, kind * h + h / 2)].a() > 200);
        }
        let wired = |kind: usize| {
            let along = (9 * FINE as usize)..w;
            along
                .filter(|&x| tile[(x, kind * h + h / 2)].a() > 100)
                .count()
        };
        assert_eq!(wired(0), w - 9 * FINE as usize);
        assert!(wired(1) > 0 && wired(1) < wired(0));
        assert_eq!(wired(2), 0);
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
