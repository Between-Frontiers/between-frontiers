//! The lens of trade: every country coloured by what it buys from the player, sells to it, or lacks
//! or has over of the good chosen, or by its agreement on tariffs with the player, and its name on a strip of paper, with the figure on the largest.
//!
//! The screen works out the marks and hands them over with [`MapView::show_trade`]; the map only
//! draws them.

use std::collections::BTreeMap;

use bf_ui_kit::palette::map as colors;
use bf_ui_kit::theme;
use egui::{Align2, Color32, Pos2, Rect, Stroke, Vec2, vec2};

use super::lens::{Lens, hatched, palette};
use super::{Camera, MapData, MapResponse, MapView};
use crate::trade_lens::Standing;
use crate::world::World;

/// What the lens says of each country, by index. One not listed is out of the player's trade.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TradeMarks {
    pub countries: BTreeMap<usize, CountryMark>,
    pub home: usize,
    /// The country whose sheet is open.
    pub open: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CountryMark {
    /// 0 for nothing, 1 to 4 from the lightest.
    pub band: usize,
    /// Painted by the agreements instead of the bands.
    pub deal: Option<Standing>,
    /// Nothing is traded with it: hatched.
    pub closed: bool,
    /// The figure said beside the name, on the largest.
    pub says: Option<String>,
    /// An agreement on tariffs is in force.
    pub agreement: bool,
    /// A proposal waits for its answer.
    pub waiting: bool,
}

/// Text size of the names.
const SIZE: f32 = 13.0;
/// The side of the sign after a name.
const SIGN: f32 = 9.0;
/// How much of its country a name without a figure may be wide.
const FITS: f32 = 1.1;

impl CountryMark {
    fn colour(&self) -> [u8; 4] {
        if self.closed {
            return hatched(colors::BUILD_CLOSED);
        }
        if let Some(deal) = self.deal {
            return bf_ui_kit::palette::opaque(standing_colour(deal));
        }
        let last = colors::TRADE_BANDS.len() - 1;
        bf_ui_kit::palette::opaque(colors::TRADE_BANDS[self.band.min(last)])
    }
}

/// The colour of a country by its agreement with the player, on the map and in the scale.
pub fn standing_colour(s: Standing) -> bf_ui_kit::palette::Rgb {
    match s {
        Standing::Union => colors::TRADE_DEALS[0],
        Standing::Preference => colors::TRADE_DEALS[1],
        Standing::Cap => colors::TRADE_DEALS[2],
        Standing::Others => colors::TRADE_DEALS[3],
        Standing::None => colors::TRADE_BANDS[0],
    }
}

pub(super) fn trade_palette(world: &World, mut out: Vec<[u8; 4]>) -> Vec<[u8; 4]> {
    let outside = bf_ui_kit::palette::opaque(colors::TRADE_BANDS[0]);
    out.fill(outside);
    let Some(marks) = &world.live_trade else {
        return out;
    };
    for p in &world.provinces {
        let Some(owner) = p.owner else { continue };
        out[usize::from(p.def.id)] = if owner == marks.home {
            bf_ui_kit::palette::opaque(colors::TRADE_HOME)
        } else {
            (marks.countries.get(&owner)).map_or(outside, CountryMark::colour)
        };
    }
    out
}

impl MapView {
    /// Opens the lens with `marks`, follows them while they change, and gives the lens of before
    /// back with `None`. Costs a comparison when nothing changed, so it may be called every frame.
    pub fn show_trade(&mut self, world: &mut World, marks: Option<TradeMarks>, year: i32) {
        let on = self.lens == Lens::Trade;
        if marks.is_some() == on && world.live_trade == marks {
            return;
        }
        world.live_trade = marks;
        if world.live_trade.is_some() {
            if !on {
                self.trade_before = Some(self.lens);
            }
            self.lens = Lens::Trade;
        } else if on {
            self.lens = self.trade_before.take().unwrap_or_default();
        } else {
            return;
        }
        self.set_palette(palette(world, self.lens, year));
    }

    /// The names on their strips. One that would lie over another already there is left out: the
    /// open one, the one under the pointer and the largest take their place first.
    pub(super) fn paint_trade(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        camera: &Camera,
        (world, map): (&World, &MapData),
        names: &dyn Fn(usize) -> String,
        out: &MapResponse,
    ) {
        let Some(marks) = &world.live_trade else {
            return;
        };
        let hovered = (out.hovered_province)
            .and_then(|p| world.provinces.get(usize::from(p).checked_sub(1)?)?.owner);
        let painter = ui.painter().with_clip_rect(rect);
        let none = CountryMark::default();
        let mut order: Vec<_> = (map.labels.iter())
            .map(|l| {
                let mark = marks.countries.get(&l.country).unwrap_or(&none);
                let first = marks.open == Some(l.country) || hovered == Some(l.country);
                let home = l.country == marks.home;
                let rank = (first, mark.says.is_some(), home || mark.waiting, mark.band);
                (rank, l, mark)
            })
            .collect();
        order.sort_by_key(|(rank, l, _)| (std::cmp::Reverse(*rank), l.country));
        let mut taken: Vec<Rect> = Vec::new();
        for ((first, large, ..), label, mark) in order {
            let at = camera.to_screen(rect, label.at);
            if !rect.contains(at) {
                continue;
            }
            let name = names(label.country);
            let text = match &mark.says {
                Some(says) => format!("{name} · {says}"),
                None => name,
            };
            let ink = colors::label_ink(255);
            let galley = painter.layout_no_wrap(text, theme::sans_semibold(SIZE), ink);
            let signs = usize::from(mark.agreement) + usize::from(mark.waiting);
            let room = signs as f32 * (SIGN + 4.0);
            let size = vec2(galley.size().x + 10.0 + room, galley.size().y + 4.0);
            let fits = size.x <= label.extent.x * camera.zoom * FITS;
            if !(first || large || fits) {
                continue;
            }
            let strip = Align2::CENTER_CENTER.anchor_size(at, size);
            if taken.iter().any(|t| t.intersects(strip)) {
                continue;
            }
            taken.push(strip.expand(2.0));
            let open = marks.open == Some(label.country);
            painter.rect_filled(
                strip,
                2.0,
                colors::label_paper(if first { 255 } else { 225 }),
            );
            if open {
                let edge = Stroke::new(1.5, ink);
                painter.rect_stroke(strip, 2.0, edge, egui::StrokeKind::Inside);
            }
            let mut x = strip.left() + 5.0 + galley.size().x;
            let y = strip.center().y - galley.size().y / 2.0;
            painter.galley(egui::pos2(strip.left() + 5.0, y), galley, ink);
            for sign in [
                mark.agreement.then_some(Sign::Agreement),
                mark.waiting.then_some(Sign::Waiting),
            ]
            .into_iter()
            .flatten()
            {
                paint_sign(
                    &painter,
                    egui::pos2(x + 4.0 + SIGN / 2.0, strip.center().y),
                    sign,
                    ink,
                );
                x += SIGN + 4.0;
            }
        }
    }
}

/// What stands after a name, told apart by shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// A sheet with two lines of writing.
    Agreement,
    /// The face of a clock.
    Waiting,
}

pub fn paint_sign(painter: &egui::Painter, at: Pos2, sign: Sign, ink: Color32) {
    let line = Stroke::new(1.2, ink);
    match sign {
        Sign::Agreement => {
            let sheet = Rect::from_center_size(at, Vec2::new(SIGN - 1.0, SIGN + 1.0));
            painter.rect_stroke(sheet, 0.0, line, egui::StrokeKind::Inside);
            for dy in [-1.5, 1.5] {
                painter.line_segment([at + vec2(-2.0, dy), at + vec2(2.0, dy)], line);
            }
        }
        Sign::Waiting => {
            painter.circle_stroke(at, SIGN / 2.0, line);
            painter.line_segment([at, at - vec2(0.0, 3.0)], line);
            painter.line_segment([at, at + vec2(2.5, 0.0)], line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_country_is_hatched_and_the_bands_differ() {
        let of = |band, closed| {
            let mark = CountryMark {
                band,
                closed,
                ..Default::default()
            };
            mark.colour()
        };
        assert!(of(3, true)[3] < 191, "the shader hatches below 0.75");
        let bands: Vec<_> = (0..5).map(|b| of(b, false)).collect();
        for (i, a) in bands.iter().enumerate() {
            assert_eq!(a[3], 255);
            assert!(bands[i + 1..].iter().all(|b| a != b));
        }
        assert_eq!(of(9, false), of(4, false));
    }
}
