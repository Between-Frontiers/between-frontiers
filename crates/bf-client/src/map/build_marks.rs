//! The lens for choosing where to build: the player's states coloured by whether the building
//! chosen fits, the count of what stands and what is queued over each, and the shortages.
//!
//! The screen works out the marks and hands them over with [`MapView::show_build`]; the map only
//! draws them.

use std::collections::BTreeMap;

use bf_ui_kit::palette::map as colors;
use bf_ui_kit::theme;
use egui::{Align2, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use super::lens::{Lens, hatched, palette};
use super::{Camera, MapData, MapResponse, MapView};
use crate::world::World;

/// What the lens says of each state of the player's, by map state id. A state not listed is
/// another country's, and lies dark.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildMarks {
    pub states: BTreeMap<u16, StateMark>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateMark {
    /// Buildings of the kind chosen that stand.
    pub has: u32,
    /// Those in the public queue.
    pub queued: u32,
    /// One of the queued goes before the others.
    pub urgent: bool,
    /// The building cannot go up here.
    pub blocked: bool,
    pub short: Option<Short>,
    /// How large the shortage is, in a word or two beside its sign.
    pub lack: Option<String>,
}

/// A local good the state is short of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    /// Today.
    Now,
    /// Once the queue is built; the letter of the good (E, electricity; T, transport).
    Queue(char),
}

/// Text size of the counts.
const SIZE: f32 = 15.0;
/// Text size of the sign of a shortage.
const SIGN: f32 = 12.0;
/// Half the width of the mark of a shortage.
const HALF: f32 = 9.0;

impl StateMark {
    /// "3 · +2": what stands, then what the queue adds; nothing where there is neither.
    pub fn text(&self) -> Option<String> {
        match (self.has, self.queued) {
            (0, 0) => None,
            (has, 0) => Some(has.to_string()),
            (0, queued) => Some(format!("+{queued}")),
            (has, queued) => Some(format!("{has} · +{queued}")),
        }
    }

    pub(super) fn colour(&self) -> [u8; 4] {
        let c = match (self.queued > 0, self.blocked) {
            (true, _) => colors::BUILD_QUEUED,
            (false, true) => colors::BUILD_CLOSED,
            (false, false) => colors::BUILD_OPEN,
        };
        if self.blocked {
            hatched(c)
        } else {
            bf_ui_kit::palette::opaque(c)
        }
    }

    /// The order in which the marks take their place: what asks for attention first.
    fn rank(&self) -> (bool, bool, u32, u32) {
        let now = self.short == Some(Short::Now);
        (now, self.short.is_some(), self.queued, self.has)
    }
}

/// Where the mark of each state stands, in texels; found again when the states change.
#[derive(Default)]
pub(super) struct BuildInk {
    places: BTreeMap<u16, Pos2>,
    /// The lens in use when this one opened.
    before: Option<Lens>,
}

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

impl MapView {
    /// Opens the lens with `marks`, follows them while they change, and gives the lens of before
    /// back with `None`. Costs a comparison when nothing changed, so it may be called every frame.
    pub fn show_build(
        &mut self,
        world: &mut World,
        map: &MapData,
        marks: Option<BuildMarks>,
        year: i32,
    ) {
        let on = self.lens == Lens::Build;
        if marks.is_some() == on && world.live_build == marks {
            return;
        }
        let ids = |m: &Option<BuildMarks>| -> Vec<u16> {
            m.iter().flat_map(|m| m.states.keys().copied()).collect()
        };
        let wanted = ids(&marks);
        if !self.build.places.keys().copied().eq(wanted.iter().copied()) {
            self.build.places = (wanted.iter())
                .filter_map(|id| Some((*id, middle(world, map, *id)?)))
                .collect();
        }
        world.live_build = marks;
        if world.live_build.is_some() {
            if !on {
                self.build.before = Some(self.lens);
            }
            self.lens = Lens::Build;
        } else if on {
            self.lens = self.build.before.take().unwrap_or_default();
        } else {
            return;
        }
        self.set_palette(palette(world, self.lens, year));
    }

    /// Where the count of a state stands on the screen, for what opens beside it.
    pub fn build_place(&self, rect: Rect, state: u16) -> Option<Pos2> {
        let at = self.build.places.get(&state)?;
        Some(self.camera?.to_screen(rect, *at))
    }

    pub(super) fn paint_build(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        camera: &Camera,
        world: &World,
        out: &MapResponse,
    ) {
        let Some(marks) = &world.live_build else {
            return;
        };
        let hovered = out
            .hovered_province
            .and_then(|p| world.provinces.get(usize::from(p) - 1)?.state)
            .map(|s| world.states[s].def.id);
        let painter = ui.painter().with_clip_rect(rect);
        let mut order: Vec<_> = (marks.states.iter())
            .filter(|(id, m)| {
                !out.far || m.queued > 0 || m.short.is_some() || hovered == Some(**id)
            })
            .filter_map(|(id, m)| {
                let at = camera.to_screen(rect, *self.build.places.get(id)?);
                rect.contains(at).then_some((hovered == Some(*id), m, at))
            })
            .collect();
        order.sort_by_key(|(over, m, _)| std::cmp::Reverse((*over, m.rank())));
        let mut taken: Vec<Rect> = Vec::new();
        for (_, mark, at) in order {
            paint_mark(&painter, at, mark, &mut taken);
        }
    }
}

/// The count on its strip of paper and, to its right, the shortage and its size. Where that would
/// lie over a mark already there the size goes first, then the mark: closer, all fit.
fn paint_mark(painter: &egui::Painter, at: Pos2, mark: &StateMark, taken: &mut Vec<Rect>) {
    let ink = colors::label_ink(255);
    let text = (mark.text()).map(|t| painter.layout_no_wrap(t, theme::sans_semibold(SIZE), ink));
    if text.is_none() && mark.short.is_none() {
        return;
    }
    let flag = if mark.urgent && text.is_some() {
        12.0
    } else {
        0.0
    };
    let words = text.as_ref().map_or(0.0, |g| g.size().x + 8.0 + flag);
    let sign = mark.short.map_or(0.0, |_| HALF * 2.0 + 3.0);
    let lack = (mark.lack.as_ref()).map(|t| {
        painter.layout_no_wrap(t.clone(), theme::sans_semibold(SIGN), colors::power_short())
    });
    let size = |lack: f32| Rect::from_center_size(at, vec2(words + sign + lack, HALF * 2.0 + 2.0));
    let clear = |r: &Rect| !taken.iter().any(|t| t.intersects(*r));
    let whole = lack.map(|g| (size(g.size().x + 6.0), Some(g)));
    let bare = (size(0.0), None);
    let Some((all, lack)) = (whole.into_iter().chain([bare])).find(|(r, _)| clear(r)) else {
        return;
    };
    taken.push(all.expand(2.0));
    if let Some(galley) = text {
        let strip = Rect::from_min_size(all.min, vec2(words, all.height()));
        painter.rect_filled(strip, 2.0, colors::label_paper(225));
        if mark.urgent {
            // A pennant on its pole: the works that go first.
            let foot = pos2(strip.left() + 4.5, strip.bottom() - 4.0);
            let top = pos2(foot.x, strip.top() + 4.0);
            painter.line_segment([foot, top], Stroke::new(1.5, ink));
            let cloth = [top, top + vec2(7.5, 3.0), top + vec2(0.0, 6.0)];
            painter.add(Shape::convex_polygon(
                cloth.to_vec(),
                colors::power_short(),
                Stroke::NONE,
            ));
        }
        let y = strip.center().y - galley.size().y / 2.0;
        painter.galley(pos2(strip.left() + 4.0 + flag, y), galley, ink);
    }
    if let Some(short) = mark.short {
        let x = all.left() + words + sign - HALF;
        if let Some(galley) = lack {
            let strip = Rect::from_min_max(pos2(x, all.top() + 1.0), all.max - vec2(0.0, 1.0));
            painter.rect_filled(strip, 2.0, colors::label_paper(240));
            let at = pos2(x + HALF + 2.0, all.center().y - galley.size().y / 2.0);
            painter.galley(at, galley, colors::power_short());
        }
        paint_short(painter, pos2(x, all.center().y), short);
    }
}

/// Short today: a full mark with "!". Short once the queue is built: a dashed outline with the
/// letter of the good. The two differ in shape, not only in colour.
pub fn paint_short(painter: &egui::Painter, at: Pos2, short: Short) {
    let (red, paper) = (colors::power_short(), colors::label_paper(255));
    let r = HALF - 1.0;
    let (sign, ink) = match short {
        Short::Now => {
            painter.circle(at, r, red, Stroke::new(1.5, paper));
            ('!', paper)
        }
        Short::Queue(letter) => {
            let square = Rect::from_center_size(at, Vec2::splat(r * 2.0));
            painter.rect_filled(square, 2.0, paper);
            let mut edge = [
                square.left_top(),
                square.right_top(),
                square.right_bottom(),
                square.left_bottom(),
                square.left_top(),
            ];
            edge.iter_mut().for_each(|p| *p = p.round());
            painter.extend(Shape::dashed_line(&edge, Stroke::new(1.5, red), 3.5, 2.5));
            (letter, red)
        }
    };
    let font = theme::sans_semibold(SIGN);
    painter.text(at, Align2::CENTER_CENTER, sign, font, ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_with_neither_says_nothing() {
        let mark = |has, queued| StateMark {
            has,
            queued,
            ..Default::default()
        };
        assert_eq!(mark(0, 0).text(), None);
        assert_eq!(mark(3, 0).text().as_deref(), Some("3"));
        assert_eq!(mark(0, 2).text().as_deref(), Some("+2"));
        assert_eq!(mark(3, 2).text().as_deref(), Some("3 · +2"));
    }

    #[test]
    fn the_colours_tell_what_fits_from_what_is_queued() {
        let (mut open, mut queued) = (StateMark::default(), StateMark::default());
        queued.queued = 1;
        assert_ne!(open.colour(), queued.colour());
        for m in [&mut open, &mut queued] {
            assert_eq!(m.colour()[3], 255);
            m.blocked = true;
            // Hatching, not only the colour, says that nothing can go up.
            assert!(m.colour()[3] < 191, "the shader hatches below 0.75");
        }
        assert_ne!(open.colour(), queued.colour());
    }

    #[test]
    fn what_lacks_today_takes_its_place_first() {
        let short = |short, queued| StateMark {
            short,
            queued,
            ..Default::default()
        };
        let now = short(Some(Short::Now), 0);
        let later = short(Some(Short::Queue('E')), 1);
        assert!(now.rank() > later.rank());
        assert!(later.rank() > short(None, 9).rank());
    }
}
