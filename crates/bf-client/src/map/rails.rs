//! The railways of the map up close: a line between the cities of two neighbouring states that both
//! have railways. The simulation knows how much of them each state has, not where they run, so the
//! course is an illustration; which lines there are follows the game, month by month.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use egui::{Pos2, Rect, Shape, Stroke};

use super::{Camera, MapData, cities::Cities};
use crate::state_view::StatesView;
use crate::world::World;

/// The least that a line may join, in levels of the lesser of its two states: the lower quartile
/// of the pairs of January 1925, listed by the test `the_railways_of_1925`. It does not move with
/// the years, so that the net can grow and shrink.
const LEAST: i64 = 1;
/// A line already on the map stays down to this part of `LEAST`, in tenths.
const SLACK: i64 = 9;
/// A line stands when it is among so many of the strongest of either of its cities.
const PER_CITY: u8 = 3;
/// The lines drawn in one view, the strongest first.
const IN_VIEW: usize = 120;
/// The widest water a line crosses, in texels: a river or a strait, not a sea.
const WATER: f32 = 1.5;
/// How far the course bends to a side, as a part of its length.
const BEND: f32 = 0.07;
/// Farther than this, in texels, two neighbours are on the two edges of the sheet.
const ACROSS: f32 = 1000.0;

/// Two neighbouring states with railways, by index in `World::states`, the lesser first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pair {
    states: [usize; 2],
    /// Levels in the state that has fewer.
    strength: i64,
    length: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub states: [usize; 2],
    pub strength: i64,
    /// From city to city.
    ends: [Pos2; 2],
}

impl Line {
    /// The point `t` of the way, 0 to 1, in texels.
    fn at(&self, t: f32) -> Pos2 {
        let [a, b] = self.ends;
        let way = b - a;
        let side = if (self.states[0] + self.states[1]).is_multiple_of(2) {
            BEND
        } else {
            -BEND
        };
        a + way * t + way.rot90() * (4.0 * t * (1.0 - t) * side)
    }

    /// Whether it crosses no wide water. The smooth coast is not asked: the steps of the image are
    /// near enough, and quicker.
    fn dry(&self, map: &MapData) -> bool {
        const STEP: f32 = 0.25;
        let steps = (self.ends[0].distance(self.ends[1]) / STEP).ceil().max(1.0);
        let mut wet = 0.0;
        (0..=steps as u32).all(|i| {
            if map.id_drawn(self.at(i as f32 / steps), false) == 0 {
                wet += STEP;
            } else {
                wet = 0.0;
            }
            wet <= WATER
        })
    }
}

/// The lines among `pairs`, the strongest first; `before` are those that already stand, and `dry`
/// says whether the way of a pair is over land.
fn choose(
    mut pairs: Vec<Pair>,
    least: i64,
    before: &HashSet<[usize; 2]>,
    mut dry: impl FnMut(&Pair) -> bool,
) -> Vec<Pair> {
    pairs.retain(|p| {
        p.strength > 0
            && (p.strength >= least
                || (before.contains(&p.states) && p.strength * 10 >= least * SLACK))
    });
    pairs.sort_by(|a, b| {
        b.strength
            .cmp(&a.strength)
            .then(a.length.total_cmp(&b.length))
            .then(a.states.cmp(&b.states))
    });
    let mut of_city: HashMap<usize, u8> = HashMap::new();
    pairs.retain(|p| {
        let full = |s: &usize| of_city.get(s).copied().unwrap_or(0) >= PER_CITY;
        if p.states.iter().all(full) || !dry(p) {
            return false;
        }
        for s in p.states {
            *of_city.entry(s).or_default() += 1;
        }
        true
    });
    pairs
}

/// The railways as they stand, kept until the month's figures change.
#[derive(Default)]
pub struct Rails {
    /// Leaves them out, to measure what they cost.
    pub hidden: bool,
    seen: Option<Arc<StatesView>>,
    /// The strongest first.
    lines: Vec<Line>,
    /// Whether the way between two cities is over land, and the places it was asked of.
    dry: HashMap<[usize; 2], ([Pos2; 2], bool)>,
}

impl Rails {
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// Lays the lines anew when the figures of the states have changed, once a month.
    pub fn follow(&mut self, world: &World, cities: &Cities, map: &MapData) {
        let Some(view) = &world.live_states else {
            self.seen = None;
            self.lines.clear();
            return;
        };
        if self.seen.as_ref().is_some_and(|s| Arc::ptr_eq(s, view)) {
            return;
        }
        self.seen = Some(Arc::clone(view));
        let (pairs, at) = pairs(world, view, cities);
        let line = |p: &Pair| -> Option<Line> {
            Some(Line {
                states: p.states,
                strength: p.strength,
                ends: [at[p.states[0]]?, at[p.states[1]]?],
            })
        };
        let before = self.lines.iter().map(|l| l.states).collect();
        let known = &mut self.dry;
        let chosen = choose(pairs, LEAST, &before, |p| {
            let Some(l) = line(p) else { return false };
            match known.get(&p.states) {
                Some((ends, dry)) if *ends == l.ends => *dry,
                _ => {
                    let dry = l.dry(map);
                    known.insert(p.states, (l.ends, dry));
                    dry
                }
            }
        });
        self.lines = chosen.iter().filter_map(line).collect();
    }
}

/// The neighbours that both have railways and a city, and where the city of each state stands.
fn pairs(world: &World, view: &StatesView, cities: &Cities) -> (Vec<Pair>, Vec<Option<Pos2>>) {
    let levels: Vec<i64> = view
        .states
        .iter()
        .map(|s| {
            let rails = s.plants.iter().filter(|p| p.key == "railway");
            rails.map(|p| p.levels).sum()
        })
        .collect();
    let of = |s: usize| levels.get(s).copied().unwrap_or(0);
    let at: Vec<Option<Pos2>> = (0..world.states.len())
        .map(|s| (of(s) > 0).then(|| cities.of_state(s))?)
        .collect();
    let mut out = Vec::new();
    for (a, state) in world.states.iter().enumerate() {
        for &id in &state.def.neighbours {
            let b = usize::from(id).wrapping_sub(1);
            // Each pair is in the lists of both.
            if b <= a {
                continue;
            }
            if let (Some(p), Some(Some(q))) = (at[a], at.get(b))
                && p.distance(*q) < ACROSS
            {
                out.push(Pair {
                    states: [a, b],
                    strength: of(a).min(of(b)),
                    length: p.distance(*q),
                });
            }
        }
    }
    (out, at)
}

/// Lays the railways on the map, `shown` from 0 to 1. They stop at the edge of the cities, since
/// they are painted after them.
pub fn paint(
    painter: &egui::Painter,
    rect: Rect,
    camera: &Camera,
    (world, cities, map): (&World, &Cities, &MapData),
    rails: &mut Rails,
    shown: f32,
) {
    if shown <= 0.0 || rails.hidden {
        return;
    }
    rails.follow(world, cities, map);
    let sight = camera.sight(rect);
    let towns: Vec<(Pos2, f32)> = cities
        .names(sight.expand(4.0))
        .iter()
        .map(|c| (c.at, c.radius.max(c.south) * 1.05 + 0.1))
        .collect();
    let dark = Stroke::new(
        3.2,
        bf_ui_kit::palette::map::rail_bed((shown * 215.0) as u8),
    );
    let light = Stroke::new(
        1.4,
        bf_ui_kit::palette::map::rail_ties((shown * 235.0) as u8),
    );
    let in_view = rails.lines.iter().filter(|l| {
        let around = Rect::from_two_pos(l.ends[0], l.ends[1]);
        let bend = around.size().length() * BEND;
        sight.intersects(around.expand(bend))
    });
    for line in in_view.take(IN_VIEW) {
        for piece in pieces(line, camera, rect, &towns) {
            // The light ties over the dark bed tell it from a river and from a border.
            painter.add(Shape::line(piece.clone(), dark));
            painter.extend(Shape::dashed_line(&piece, light, 6.0, 5.0));
        }
    }
}

/// The course on the screen, without what lies in a town or out of sight.
fn pieces(line: &Line, camera: &Camera, rect: Rect, towns: &[(Pos2, f32)]) -> Vec<Vec<Pos2>> {
    let length = line.ends[0].distance(line.ends[1]) * camera.zoom;
    let steps = (length / 8.0).clamp(8.0, 400.0) as u32;
    let near = rect.expand(24.0);
    let mut out = Vec::new();
    let mut piece: Vec<Pos2> = Vec::new();
    for i in 0..=steps {
        let at = line.at(i as f32 / steps as f32);
        let on = camera.to_screen(rect, at);
        if near.contains(on) && !towns.iter().any(|(c, r)| c.distance(at) < *r) {
            piece.push(on);
        } else if !piece.is_empty() {
            out.push(std::mem::take(&mut piece));
        }
    }
    out.push(piece);
    out.retain(|p| p.len() > 1);
    out
}

/// Prints the pairs of January 1925, their lower quartile, the lines, and where there is none.
#[cfg(test)]
pub(super) fn list_1925(world: &World, cities: &Cities, map: &MapData) {
    let view = world.live_states.as_ref().expect("the figures");
    let (all, at) = pairs(world, view, cities);
    let mut strengths: Vec<i64> = all.iter().map(|p| p.strength).collect();
    strengths.sort_unstable();
    println!(
        "{} states with railways and a city, {} pairs, lower quartile {}, middle {}, most {}",
        at.iter().flatten().count(),
        all.len(),
        strengths[strengths.len() / 4],
        strengths[strengths.len() / 2],
        strengths[strengths.len() - 1],
    );
    let mut rails = Rails::default();
    rails.follow(world, cities, map);
    let key = |s: usize| &world.states[s].def.key;
    for l in rails.lines() {
        println!(
            "line {} {} {}",
            key(l.states[0]),
            key(l.states[1]),
            l.strength
        );
        assert!(l.states.iter().all(|&s| at[s].is_some()) && l.dry(map));
    }
    println!("{} lines", rails.lines().len());
    for (s, _) in at.iter().enumerate().filter(|(_, at)| at.is_none()) {
        println!("none {}", key(s));
    }
    // Read again, the same figures move nothing.
    let before = rails.lines.clone();
    rails.seen = None;
    rails.follow(world, cities, map);
    assert_eq!(rails.lines, before);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(a: usize, b: usize, strength: i64) -> Pair {
        Pair {
            states: [a, b],
            strength,
            length: 10.0,
        }
    }

    fn states(lines: &[Pair]) -> Vec<[usize; 2]> {
        lines.iter().map(|p| p.states).collect()
    }

    #[test]
    fn a_state_without_railways_has_no_line() {
        let pairs = vec![pair(0, 1, 0), pair(1, 2, 5)];
        let lines = choose(pairs, 0, &HashSet::new(), |_| true);
        assert_eq!(states(&lines), [[1, 2]]);
    }

    #[test]
    fn a_line_is_among_the_strongest_of_one_of_its_cities() {
        // A star of five around 0, and its two weakest arms have no other line: they stay by their
        // own end. Between 0 and 9, which has three stronger ones, there is none.
        let mut pairs: Vec<_> = (1..=5).map(|i| pair(0, i, 20 - i as i64)).collect();
        pairs.extend([pair(0, 9, 3), pair(6, 9, 9), pair(7, 9, 8), pair(8, 9, 7)]);
        let lines = choose(pairs.clone(), 1, &HashSet::new(), |_| true);
        assert_eq!(lines.len(), 8);
        assert!(!states(&lines).contains(&[0, 9]));
        // The order they come in does not matter.
        pairs.reverse();
        assert_eq!(choose(pairs.clone(), 1, &HashSet::new(), |_| true), lines);
        // A way over the sea takes no one's place.
        let lines = choose(pairs, 1, &HashSet::new(), |p| p.states != [6, 9]);
        assert!(states(&lines).contains(&[0, 9]));
    }

    #[test]
    fn a_standing_line_goes_only_well_below_the_least() {
        let before = HashSet::from([[0, 1], [2, 3]]);
        let pairs = vec![
            pair(0, 1, 18),
            pair(2, 3, 17),
            pair(4, 5, 19),
            pair(6, 7, 20),
        ];
        let lines = choose(pairs, 20, &before, |_| true);
        assert_eq!(states(&lines), [[6, 7], [0, 1]]);
    }

    #[test]
    fn the_course_goes_from_city_to_city_and_stops_at_the_houses() {
        let line = Line {
            states: [0, 1],
            strength: 1,
            ends: [Pos2::new(100.0, 100.0), Pos2::new(110.0, 100.0)],
        };
        assert_eq!([line.at(0.0), line.at(1.0)], line.ends);
        assert!((line.at(0.5).y - 100.0).abs() > 0.5);
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let camera = Camera::at(Pos2::new(105.0, 100.0), 16.0);
        let towns = [(line.ends[0], 1.0), (line.at(0.5), 1.0)];
        let pieces = pieces(&line, &camera, rect, &towns);
        assert_eq!(pieces.len(), 2);
        for p in pieces.iter().flatten() {
            let at = camera.to_texel(rect, *p);
            assert!(towns.iter().all(|(c, r)| c.distance(at) > r - 0.01));
        }
    }
}
