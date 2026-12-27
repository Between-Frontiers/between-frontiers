//! The theatres on the map (`Lens::Theatres`, `data/map/theatres.ron`): a wash of paper colour over
//! each, a stroke of ink where two meet on land, and their names from afar. At sea the coast is
//! the outline.

use bf_sim::war::theatres::Theatres;
use egui::{Align2, Pos2, Rect, Shape, Stroke, Vec2};

use super::{Camera, Label, MapData};
use crate::world::World;
use bf_ui_kit::palette::{Rgb, map as colors, opaque};

/// The least step of a line, in texels, from the finest: each point costs the frame some of its
/// time, and from afar most would fall on the same pixel.
const STEPS: [f32; 5] = [0.12, 0.5, 2.0, 6.0, 12.0];
/// The longest step that still looks smooth, in points.
const SMOOTH: f32 = 2.0;
/// Width of the ink, in points, and of the paper it lies on.
const INK: f32 = 2.4;
const PAPER: f32 = 5.5;
/// Letters of a name, in points.
const LETTERS: std::ops::RangeInclusive<f32> = 13.0..=34.0;

/// A stretch of the land border of two theatres.
struct Border {
    sides: [u8; 2],
    bounds: Rect,
    /// By [`STEPS`].
    lines: [Vec<Pos2>; STEPS.len()],
}

/// What the layer draws, which no month changes: the states never leave their theatre.
pub struct Layer {
    borders: Vec<Border>,
    /// One name for each theatre, on its widest land; `country` is the theatre.
    labels: Vec<Label>,
}

/// The theatre of each province id, plus one; 0 for none.
fn by_province(world: &World, theatres: &Theatres) -> Vec<u16> {
    let mut of = vec![0; world.provinces.len() + 1];
    for p in &world.provinces {
        of[usize::from(p.def.id)] = theatres.of(p.def.state).map_or(0, |t| u16::from(t) + 1);
    }
    of
}

/// The points at least `step` apart, with both ends.
fn thinned(points: &[Pos2], step: f32) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let last = i + 1 == points.len();
        if last || out.last().is_none_or(|q| q.distance(*p) >= step) {
            out.push(*p);
        }
    }
    out
}

/// The coarsest of [`STEPS`] that looks smooth at this zoom.
fn level(zoom: f32) -> usize {
    STEPS.iter().rposition(|s| s * zoom <= SMOOTH).unwrap_or(0)
}

impl Layer {
    /// Without the vector borders (`arcs`) the colours and the names stand alone.
    pub fn new(world: &World, map: &MapData, arcs: Option<&bf_map::Arcs>) -> Option<Self> {
        let of = by_province(world, world.theatres.as_deref()?);
        let borders = arcs.map_or_else(Vec::new, |arcs| {
            let side = |id: u16| of.get(usize::from(id)).copied().unwrap_or(0);
            arcs.arcs
                .iter()
                .filter_map(|a| {
                    let (l, r) = (side(a.left), side(a.right));
                    if l == 0 || r == 0 || l == r {
                        return None;
                    }
                    let points: Vec<Pos2> = a
                        .points
                        .iter()
                        .map(|p| {
                            let (x, y) = arcs.texel(*p);
                            Pos2::new(x as f32, y as f32)
                        })
                        .collect();
                    Some(Border {
                        sides: [(l - 1) as u8, (r - 1) as u8],
                        bounds: Rect::from_points(&points),
                        lines: STEPS.map(|s| thinned(&points, s)),
                    })
                })
                .collect()
        });
        // The widest comes first in the list.
        let mut named = std::collections::BTreeSet::new();
        let mut labels = super::place_labels(world, map.width, map.height, &map.ids, &of);
        labels.retain(|l| named.insert(l.country));
        Some(Self { borders, labels })
    }

    /// The ink of the borders; those of `lit` are heavier.
    pub fn paint(&self, painter: &egui::Painter, rect: Rect, camera: &Camera, lit: Option<u8>) {
        let sight = camera.sight(rect).expand(PAPER / camera.zoom);
        let level = level(camera.zoom);
        let mut ink = Vec::new();
        for b in self.borders.iter().filter(|b| b.bounds.intersects(sight)) {
            let line: Vec<Pos2> = b.lines[level]
                .iter()
                .map(|p| camera.to_screen(rect, *p))
                .collect();
            let wide = lit.is_some_and(|t| b.sides.contains(&t));
            let width = if wide { INK * 1.5 } else { INK };
            painter.add(Shape::line(
                line.clone(),
                Stroke::new(width + PAPER - INK, colors::label_paper(110)),
            ));
            ink.push(Shape::line(
                line,
                Stroke::new(width, colors::label_ink(225)),
            ));
        }
        painter.extend(ink);
    }

    /// The names from afar, in the place of the countries'.
    pub fn paint_names(&self, painter: &egui::Painter, rect: Rect, camera: &Camera, of: &[String]) {
        let mut taken: Vec<Rect> = Vec::new();
        for l in &self.labels {
            let Some(name) = of.get(l.country) else {
                continue;
            };
            let name = name.to_uppercase();
            let wide = l.extent.x * camera.zoom * 0.72;
            let size = (wide / (name.chars().count().max(3) as f32 * 0.78))
                .clamp(*LETTERS.start(), *LETTERS.end());
            let layout = |ink| {
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    &name,
                    0.0,
                    egui::TextFormat {
                        font_id: bf_ui_kit::theme::serif(size),
                        color: ink,
                        extra_letter_spacing: size * 0.12,
                        ..Default::default()
                    },
                );
                painter.layout_job(job)
            };
            let ink = layout(colors::label_ink(240));
            let r = Align2::CENTER_CENTER.anchor_size(camera.to_screen(rect, l.at), ink.size());
            if !rect.intersects(r) || taken.iter().any(|t| t.intersects(r)) {
                continue;
            }
            taken.push(r);
            // A rim of paper keeps the letters off the borders under them.
            let rim = layout(colors::label_paper(120));
            for (x, y) in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
                painter.galley(
                    r.min + Vec2::new(x, y),
                    rim.clone(),
                    colors::label_paper(120),
                );
            }
            painter.galley(r.min, ink, colors::label_ink(240));
        }
    }
}

/// The colour a theatre is washed with.
pub fn hue(theatre: u8) -> Rgb {
    colors::THEATRES[usize::from(theatre) % colors::THEATRES.len()]
}

/// Each theatre's wash over the countries, which still show through a little; with one chosen,
/// the others fade.
pub fn palette(world: &World, mut out: Vec<[u8; 4]>, chosen: Option<u8>) -> Vec<[u8; 4]> {
    let Some(theatres) = world.theatres.as_deref() else {
        return out;
    };
    for p in &world.provinces {
        let slot = &mut out[usize::from(p.def.id)];
        let Some(t) = theatres.of(p.def.state) else {
            *slot = opaque(colors::EMPTY);
            continue;
        };
        let country = [slot[0], slot[1], slot[2]];
        let wash = match chosen {
            Some(c) if c == t => 0.92,
            _ => 0.82,
        };
        let c = super::lens::mix(country, hue(t), wash);
        *slot = match chosen {
            Some(c0) if c0 != t => super::lens::mix([c[0], c[1], c[2]], colors::EMPTY, 0.6),
            _ => c,
        };
    }
    out
}

/// The theatre a click on this state chooses: its own, unless it is the one already chosen, where
/// the click means the country or the state as on any other map.
pub fn chosen_by_click(world: &World, state: Option<usize>, now: Option<u8>) -> Option<u8> {
    let id = world.states.get(state?)?.def.id;
    let t = world.theatres.as_deref()?.of(id)?;
    (now != Some(t)).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn world() -> World {
        let root = root();
        let mut w = World::load(
            &root.join("assets/map/provinces.ron"),
            &root.join("data/scenario/1925/countries.ron"),
        )
        .expect("the map");
        w.load_theatres(&root.join("data/map/theatres.ron"))
            .expect("the theatres");
        w
    }

    #[test]
    fn a_thinned_line_keeps_its_ends() {
        let line: Vec<Pos2> = (0..=10).map(|x| Pos2::new(x as f32, 0.0)).collect();
        let thin = thinned(&line, 4.0);
        let x: Vec<f32> = thin.iter().map(|p| p.x).collect();
        assert_eq!(x, [0.0, 4.0, 8.0, 10.0]);
        let steps = [6.0, 3.0, 1.0, 0.3, 0.02].map(|texels| STEPS[level(1.0 / texels)]);
        assert_eq!(steps, [12.0, 6.0, 2.0, 0.5, 0.12]);
    }

    /// Every state has a theatre, each theatre a colour of its own, and the first click chooses
    /// where the second goes through.
    #[test]
    fn the_first_click_chooses_and_the_second_goes_through() {
        let w = world();
        let t = w.theatres.as_deref().unwrap();
        assert!(t.list.len() <= colors::THEATRES.len());
        for s in 0..w.states.len() {
            let own = t.of(w.states[s].def.id);
            assert!(own.is_some(), "{}", w.states[s].def.key);
            assert_eq!(chosen_by_click(&w, Some(s), None), own);
            assert_eq!(chosen_by_click(&w, Some(s), own), None);
        }
        assert_eq!(chosen_by_click(&w, None, None), None);
    }

    /// The ink runs on land alone and between two theatres; every theatre has its name.
    #[test]
    fn the_borders_are_where_two_theatres_meet_on_land() {
        let w = world();
        let map = root().join("assets/map");
        let (width, height, ids) = super::super::read_ids(&map.join("provinces.png")).unwrap();
        let data = MapData::build(&w, width, height, ids, super::super::Relief::flat());
        let bytes = std::fs::read(map.join("provinces.arcs")).unwrap();
        let arcs = bf_map::Arcs::from_bytes(&bytes).unwrap();
        let t0 = std::time::Instant::now();
        let layer = Layer::new(&w, &data, Some(&arcs)).unwrap();
        let points = |i: usize| {
            layer
                .borders
                .iter()
                .map(|b| b.lines[i].len())
                .sum::<usize>()
        };
        println!(
            "{} borders, points by step {:?}, {:?}",
            layer.borders.len(),
            std::array::from_fn::<_, { STEPS.len() }, _>(points),
            t0.elapsed()
        );
        let key = |t: u8| {
            w.theatres.as_deref().unwrap().list[usize::from(t)]
                .0
                .as_str()
        };
        let pairs: std::collections::BTreeSet<[&str; 2]> = layer
            .borders
            .iter()
            .map(|b| {
                let mut p = b.sides.map(key);
                p.sort_unstable();
                p
            })
            .collect();
        println!("{pairs:?}");
        assert!(pairs.contains(&["central_asia", "europe"]), "the Urals");
        // New Guinea is whole in the Pacific, which meets no other on land.
        assert!(!pairs.iter().flatten().any(|t| *t == "pacific"));
        assert!(!pairs.contains(&["europe", "north_america"]));
        let named = |t: usize| layer.labels.iter().any(|l| l.country == t);
        let all = w.theatres.as_deref().unwrap().list.len();
        assert!((0..all).all(named));
    }
}
