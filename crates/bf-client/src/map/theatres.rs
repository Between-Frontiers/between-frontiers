//! The theatres on the map (`Lens::Theatres`, `data/map/theatres.ron`): a wash of paper colour over
//! each, a stroke of ink where two meet on land, and their names from afar. At sea the coast is
//! the outline.

use bf_sim::war::theatres::Theatres;
use egui::{Align2, Color32, Pos2, Rect, Vec2};
use std::ops::Range;
use std::sync::Arc;

use super::theatre_ink::{InkCallback, Lines, Uniforms};
use super::{Camera, Label, MapData};
use crate::world::World;
use bf_ui_kit::palette::{Rgb, map as colors, opaque};

/// The least step of a line, in texels, from the finest: from afar most points would fall on the
/// same pixel, and a line that turns within its own width frays.
const STEPS: [f32; 5] = [0.12, 0.5, 2.0, 6.0, 12.0];
/// The longest step that still looks smooth, in points.
const SMOOTH: f32 = 2.0;
/// Letters of a name, in points.
const LETTERS: std::ops::RangeInclusive<f32> = 13.0..=34.0;

/// What the layer draws, which no month changes: the states never leave their theatre.
pub struct Layer {
    lines: Arc<Lines>,
    /// The points of `lines` for each of [`STEPS`].
    levels: [Range<u32>; STEPS.len()],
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

/// The land borders of two theatres: which two, and the line.
fn borders(of: &[u16], arcs: &bf_map::Arcs) -> Vec<([u8; 2], Vec<Pos2>)> {
    let side = |id: u16| of.get(usize::from(id)).copied().unwrap_or(0);
    let point = |p: &bf_map::Point| {
        let (x, y) = arcs.texel(*p);
        Pos2::new(x as f32, y as f32)
    };
    arcs.arcs
        .iter()
        .filter_map(|a| {
            let (l, r) = (side(a.left), side(a.right));
            (l != 0 && r != 0 && l != r).then(|| {
                let sides = [(l - 1) as u8, (r - 1) as u8];
                (sides, a.points.iter().map(point).collect())
            })
        })
        .collect()
}

impl Layer {
    /// Without the vector borders (`arcs`) the colours and the names stand alone.
    pub fn new(world: &World, map: &MapData, arcs: Option<&bf_map::Arcs>) -> Option<Self> {
        let of = by_province(world, world.theatres.as_deref()?);
        let borders = arcs.map_or_else(Vec::new, |a| borders(&of, a));
        let mut lines = Lines::default();
        let levels = STEPS.map(|step| {
            let from = lines.0.len() as u32;
            for (sides, points) in &borders {
                lines.add(&thinned(points, step), *sides);
            }
            from..lines.0.len() as u32
        });
        // The widest comes first in the list.
        let mut named = std::collections::BTreeSet::new();
        let mut labels = super::place_labels(world, map.width, map.height, &map.ids, &of);
        labels.retain(|l| named.insert(l.country));
        Some(Self {
            lines: Arc::new(lines),
            levels,
            labels,
        })
    }

    /// The ink of the borders; those of `lit` are heavier.
    pub fn paint(&self, painter: &egui::Painter, rect: Rect, camera: &Camera, lit: Option<u8>) {
        let range = self.levels[level(camera.zoom)].clone();
        if range.is_empty() {
            return;
        }
        let colour = |c: Color32| c.to_array().map(|v| f32::from(v) / 255.0);
        let ppp = painter.ctx().pixels_per_point();
        let origin = camera.center - rect.size() / 2.0 / camera.zoom;
        let uniforms = Uniforms {
            ink: colour(colors::label_ink(225)),
            paper: colour(colors::label_paper(110)),
            origin: origin.into(),
            size: (rect.size() * ppp).into(),
            zoom: camera.zoom * ppp,
            tilt: camera.tilt,
            ppp,
            lit: lit.map_or(0, |t| u32::from(t) + 1),
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            InkCallback {
                lines: Arc::clone(&self.lines),
                range,
                uniforms,
            },
        ));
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
                .clamp(*LETTERS.start(), *LETTERS.end())
                .round();
            let mut job = egui::text::LayoutJob::default();
            job.append(
                &name,
                0.0,
                egui::TextFormat {
                    font_id: bf_ui_kit::theme::serif(size),
                    // The ink and its rim are the same letters, coloured as they are painted.
                    color: Color32::PLACEHOLDER,
                    extra_letter_spacing: size * 0.12,
                    ..Default::default()
                },
            );
            let letters = painter.layout_job(job);
            let at = camera.to_screen(rect, l.at);
            let r = Align2::CENTER_CENTER.anchor_size(at, letters.size());
            if !rect.intersects(r) || taken.iter().any(|t| t.intersects(r)) {
                continue;
            }
            taken.push(r);
            // A rim of paper keeps the letters off the borders under them.
            for (x, y) in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
                painter.galley(
                    r.min + Vec2::new(x, y),
                    letters.clone(),
                    colors::label_paper(120),
                );
            }
            painter.galley(r.min, letters, colors::label_ink(240));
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
        let points = layer.levels.clone().map(|r| r.len());
        println!("points by step {points:?}, {:?}", t0.elapsed());
        assert!(points.is_sorted_by(|a, b| a > b), "coarser and lighter");
        assert_eq!(points.iter().sum::<usize>(), layer.lines.0.len());
        let borders = borders(&by_province(&w, w.theatres.as_deref().unwrap()), &arcs);
        let key = |t: u8| {
            w.theatres.as_deref().unwrap().list[usize::from(t)]
                .0
                .as_str()
        };
        let pairs: std::collections::BTreeSet<[&str; 2]> = borders
            .iter()
            .map(|(sides, _)| {
                let mut p = sides.map(key);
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
