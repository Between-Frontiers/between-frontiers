//! Politics on paper: engravings, the people who hold an office, and rows in two lines, for names
//! that must read whole in a narrow column.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Color32, Galley, ImageSource, Rect, Response, Sense, Stroke, StrokeKind, Ui, include_image,
    pos2, vec2,
};

use crate::components::tooltip_text;
use crate::dossier::hatched_bar;
use crate::palette::SERIES;
use crate::surface::{figure, ink, on_paper, one_line, sized};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{radius, size, space};

/// The drawings in line, in the ink of the sheet: they are not tinted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engraving {
    Westminster,
    Reichstag,
    /// A seat of government that is no building in particular.
    Parliament,
    /// Someone, without a face: nobody's portrait.
    Bust,
}

impl Engraving {
    fn source(self) -> ImageSource<'static> {
        match self {
            Self::Westminster => include_image!("../../../assets/engravings/westminster.svg"),
            Self::Reichstag => include_image!("../../../assets/engravings/reichstag.svg"),
            Self::Parliament => include_image!("../../../assets/engravings/parliament.svg"),
            Self::Bust => include_image!("../../../assets/engravings/bust.svg"),
        }
    }

    /// Height over width of the drawing.
    pub fn aspect(self) -> f32 {
        match self {
            Self::Bust => 72.0 / 56.0,
            _ => 104.0 / 320.0,
        }
    }

    fn paint(self, ui: &Ui, rect: Rect) {
        egui::Image::new(self.source()).paint_at(ui, rect);
    }
}

/// An engraving across the column, at most `most` wide and in its middle.
pub fn engraving(ui: &mut Ui, drawing: Engraving, most: f32) {
    let room = ui.available_width();
    let width = room.min(most);
    let size = vec2(width, width * drawing.aspect());
    let (row, _) = ui.allocate_exact_size(vec2(room, size.y), Sense::hover());
    drawing.paint(ui, Rect::from_center_size(row.center(), size));
}

/// What a row that can be pressed shows of the pointer, the keyboard and the choice.
fn lit(ui: &Ui, rect: Rect, response: &Response, picked: bool) {
    let i = ink(ui);
    if picked {
        ui.painter().rect_filled(rect, radius::ROW, i.accent_soft);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, radius::ROW, i.hover);
    }
    if response.has_focus() {
        let line = Stroke::new(1.5, i.accent);
        ui.painter()
            .rect_stroke(rect, radius::ROW, line, StrokeKind::Inside);
    }
}

fn button(response: Response, picked: bool, text: &str, tip: &str) -> Response {
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, picked, text.to_owned())
    });
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip_text(tip))
    }
}

fn number(ui: &Ui, text: &str, letter: f32) -> Arc<Galley> {
    let font = figure(ui, sans_medium(sized(ui, letter)));
    one_line(ui, text, font, ink(ui).text, f32::INFINITY)
}

/// `text` in at most `rows` lines of `width`.
fn lines(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    (width, rows): (f32, usize),
) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.to_owned(), font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// Someone who holds an office: a framed bust, the office, the name and a line on them. Pressed, it
/// opens their file.
#[must_use]
pub struct Person<'a> {
    pub office: &'a str,
    pub name: &'a str,
    pub detail: &'a str,
    pub picked: bool,
    pub tip: &'a str,
}

impl Person<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        const BUST_W: f32 = 48.0;
        /// The arrow that says the card opens.
        const ARROW_W: f32 = 14.0;
        let i = ink(ui);
        let width = ui.available_width();
        let bust = vec2(BUST_W, BUST_W * Engraving::Bust.aspect());
        let from = space::XS + bust.x + space::MD;
        let room = width - from - ARROW_W - space::SM;
        let small = sans(sized(ui, size::SMALL));
        let office = lines(ui, self.office, small.clone(), i.text_muted, (room, 2));
        let name = sans_semibold(sized(ui, size::BODY_LG));
        let name = lines(ui, self.name, name, i.accent, (room, 2));
        let detail = lines(ui, self.detail, small, i.text_muted, (room, 2));
        let texts = [office, name, detail];
        let tall: f32 = texts.iter().map(|g| g.size().y).sum::<f32>() + 2.0 * space::XXS;
        let height = tall.max(bust.y) + 2.0 * space::XS;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        lit(ui, rect, &response, self.picked);
        let mid = rect.center().y;
        let at = pos2(rect.left() + space::XS + bust.x / 2.0, mid);
        let frame = Rect::from_center_size(at, bust);
        Engraving::Bust.paint(ui, frame.shrink(3.0));
        for (rim, wide) in [(frame, 1.5), (frame.shrink(3.0), 0.75)] {
            let line = Stroke::new(wide, i.text_muted);
            ui.painter().rect_stroke(rim, 0, line, StrokeKind::Inside);
        }
        let mut y = mid - tall / 2.0;
        for g in texts {
            let h = g.size().y;
            ui.painter().galley(pos2(rect.left() + from, y), g, i.text);
            y += h + space::XXS;
        }
        let c = pos2(rect.right() - ARROW_W / 2.0, mid);
        let arrow = [vec2(-2.5, -5.0), vec2(2.5, 0.0), vec2(-2.5, 5.0)].map(|d| c + d);
        ui.painter().add(egui::Shape::line(
            arrow.to_vec(),
            Stroke::new(1.8, i.accent),
        ));
        let text = format!("{}: {}", self.office, self.name);
        button(response, self.picked, &text, self.tip)
    }
}

/// How much one group weighs, in two lines: its name and what it gained or lost, then its bar and
/// its share. Lists side by side compare when they share `full`.
#[must_use]
pub struct Standing<'a> {
    pub name: &'a str,
    /// A second number, with its sign, over the end of the bar.
    pub aside: &'a str,
    pub value: &'a str,
    pub amount: f64,
    /// The end of the scale.
    pub full: f64,
    /// The colour of its side, in the order of [`crate::figures::share_bar`].
    pub side: usize,
    pub picked: bool,
    pub tip: &'a str,
}

impl Standing<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        const BAR_H: f32 = 9.0;
        let i = ink(ui);
        let width = ui.available_width();
        let inner = width - 2.0 * space::XS;
        let aside = number(ui, self.aside, size::SMALL);
        let value = number(ui, self.value, size::SMALL);
        // Room for "100 %" in every row, so that the bars of a list end together.
        let value_w = number(ui, "00,0 %", size::SMALL)
            .size()
            .x
            .max(value.size().x);
        let room = inner - aside.size().x - space::SM;
        let font = sans_medium(sized(ui, size::SMALL));
        let name = lines(ui, self.name, font, i.accent, (room, 2));
        let first = name.size().y.max(aside.size().y);
        let height = first + value.size().y + space::XXS + 2.0 * space::XS;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        lit(ui, rect, &response, self.picked);
        let (left, right) = (rect.left() + space::XS, rect.right() - space::XS);
        let y = rect.top() + space::XS;
        let cut = name.elided;
        ui.painter().galley(pos2(left, y), name, i.accent);
        let at = pos2(right - aside.size().x, y);
        ui.painter().galley(at, aside, i.text_muted);
        let y = y + first + space::XXS;
        let mid = y + value.size().y / 2.0;
        let at = pos2(right - value.size().x, y);
        ui.painter().galley(at, value, i.text);
        let track = Rect::from_x_y_ranges(
            left..=right - value_w - space::SM,
            mid - BAR_H / 2.0..=mid + BAR_H / 2.0,
        );
        ui.painter().rect_filled(track, radius::HAIR, i.sunken);
        let share = (self.amount / self.full.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0) as f32;
        if self.amount > 0.0 {
            // What is there shows, however small.
            let bar = track.with_max_x(track.left() + (track.width() * share).max(1.5));
            let fill = SERIES[self.side.min(SERIES.len() - 1)];
            if on_paper(ui) {
                hatched_bar(ui, bar, fill);
            } else {
                ui.painter().rect_filled(bar, radius::HAIR, fill);
            }
        }
        let text = if self.aside.is_empty() {
            format!("{}: {}", self.name, self.value)
        } else {
            format!("{}: {} ({})", self.name, self.value, self.aside)
        };
        let tip = if cut {
            format!("{}\n{}", self.name, self.tip)
        } else {
            self.tip.to_owned()
        };
        button(response, self.picked, &text, tip.trim_end())
    }
}

/// What people ask for, in two lines: its name and how many, then what it is and what it costs.
#[must_use]
#[derive(Default)]
pub struct Asking<'a> {
    pub name: &'a str,
    pub value: &'a str,
    pub under: &'a str,
    pub cost: &'a str,
    pub picked: bool,
    pub tip: &'a str,
}

impl Asking<'_> {
    pub fn show(self, ui: &mut Ui) -> Response {
        let i = ink(ui);
        let width = ui.available_width();
        let inner = width - 2.0 * space::XS;
        let value = number(ui, self.value, size::BODY);
        let font = sans_semibold(sized(ui, size::LABEL));
        let room = inner - value.size().x - space::SM;
        let name = lines(ui, self.name, font, i.accent, (room, 2));
        let small = sans(sized(ui, size::SMALL));
        let cost = one_line(ui, self.cost, small.clone(), i.text_muted, inner * 0.55);
        let room = inner - cost.size().x - space::SM;
        let under = lines(ui, self.under, small, i.text_muted, (room, 2));
        let first = name.size().y.max(value.size().y);
        let second = under.size().y.max(cost.size().y);
        let height = first + second + space::XXS + 2.0 * space::XS;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        lit(ui, rect, &response, self.picked);
        let (left, right) = (rect.left() + space::XS, rect.right() - space::XS);
        let y = rect.top() + space::XS;
        let cut = name.elided || under.elided || cost.elided;
        ui.painter().galley(pos2(left, y), name, i.accent);
        let at = pos2(right - value.size().x, y);
        ui.painter().galley(at, value, i.text);
        let y = y + first + space::XXS;
        ui.painter().galley(pos2(left, y), under, i.text_muted);
        let at = pos2(right - cost.size().x, y);
        ui.painter().galley(at, cost, i.text_muted);
        ui.painter()
            .hline(left..=right, rect.bottom(), Stroke::new(1.0, i.border));
        let text = [self.under, self.cost]
            .into_iter()
            .filter(|t| !t.is_empty());
        let text: String = text.fold(format!("{}: {}", self.name, self.value), |a, t| {
            format!("{a}. {t}")
        });
        let tip = if cut {
            format!("{text}\n{}", self.tip)
        } else {
            self.tip.to_owned()
        };
        button(response, self.picked, &text, tip.trim_end())
    }
}

/// A part of a sum: what it is and how much it adds or takes. Where it `leads` somewhere the name is
/// a link to the place it can be changed.
pub fn part_row(ui: &mut Ui, name: &str, value: &str, leads: bool, tip: &str) -> Response {
    let i = ink(ui);
    let width = ui.available_width();
    let value = number(ui, value, size::SMALL);
    let color = if leads { i.accent } else { i.text_muted };
    let font = sans(sized(ui, size::SMALL));
    let g = lines(
        ui,
        name,
        font,
        color,
        (width - value.size().x - space::MD, 2),
    );
    let cut = g.elided;
    let height = g.size().y.max(value.size().y) + 2.0 * space::XXS;
    let sense = if leads {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    if leads {
        lit(ui, rect, &response, false);
    }
    let text = format!("{name}: {}", value.text());
    let y = rect.top() + space::XXS;
    if leads {
        let end = rect.left() + g.size().x;
        ui.painter().hline(
            rect.left()..=end,
            y + g.size().y,
            Stroke::new(1.0, i.accent),
        );
    }
    ui.painter().galley(pos2(rect.left(), y), g, color);
    let at = pos2(rect.right() - value.size().x, y);
    ui.painter().galley(at, value, i.text);
    let tip = if cut {
        format!("{text}\n{tip}")
    } else {
        tip.to_owned()
    };
    if leads {
        return button(response, false, &text, tip.trim_end());
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip_text(tip.trim_end()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, RawInput, Shape};

    /// The texts `add` draws in `width`, with their places, and the area it took.
    fn drawn(width: f32, mut add: impl FnMut(&mut Ui)) -> (Rect, Vec<(String, Rect)>) {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let (mut area, mut texts) = (Rect::NOTHING, Vec::new());
        // The fonts settle in the first frame.
        for _ in 0..2 {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 900.0))),
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| {
                ui.set_max_width(width);
                area = ui.vertical(&mut add).response.rect;
            });
            frame.textures_delta.clear();
            texts = (frame.shapes.into_iter())
                .filter_map(|s| match s.shape {
                    Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
                    _ => None,
                })
                .collect();
        }
        (area, texts)
    }

    fn apart(area: Rect, texts: &[(String, Rect)]) {
        for (k, (a, ra)) in texts.iter().enumerate() {
            assert!(area.expand(0.5).contains_rect(*ra), "{a:?} leaves the row");
            for (b, rb) in &texts[k + 1..] {
                let meet = ra.intersect(*rb);
                let over = meet.is_positive() && meet.width().min(meet.height()) > 0.5;
                assert!(!over, "{a:?} runs into {b:?}");
            }
        }
    }

    /// The longest names of the game in the narrowest column: whole or cut, nothing meets.
    #[test]
    fn no_text_of_a_row_runs_into_another() {
        for width in [170.0, 230.0, 300.0] {
            let (area, texts) = drawn(width, |ui| {
                let _ = Standing {
                    name: "Grandes proprietários de terra e herdeiros",
                    aside: "−1.000",
                    value: "25,7 %",
                    amount: 25.7,
                    full: 40.0,
                    side: 1,
                    picked: false,
                    tip: "",
                }
                .show(ui);
            });
            apart(area, &texts);
            let (area, texts) = drawn(width, |ui| {
                let _ = Asking {
                    name: "Fim do trabalho forçado colonial",
                    value: "12,3 %",
                    under: "Proibição do trabalho forçado nas colônias",
                    cost: "custa 36,9 p.p.",
                    ..Default::default()
                }
                .show(ui);
            });
            apart(area, &texts);
            let (area, texts) = drawn(width, |ui| {
                let _ = Person {
                    office: "Presidente do Conselho dos Comissários do Povo",
                    name: "António de Oliveira Salazar",
                    detail: "No cargo desde 28 maio 1926",
                    picked: false,
                    tip: "",
                }
                .show(ui);
            });
            apart(area, &texts);
            assert_eq!(texts.len(), 3);
            let (area, texts) = drawn(width, |ui| {
                part_row(
                    ui,
                    "Movimentos sem resposta do governo",
                    "−36,9 p.p.",
                    true,
                    "",
                );
            });
            apart(area, &texts);
        }
    }

    #[test]
    fn an_engraving_keeps_its_shape_and_its_column() {
        for drawing in [
            Engraving::Westminster,
            Engraving::Reichstag,
            Engraving::Parliament,
        ] {
            let (area, _) = drawn(240.0, |ui| engraving(ui, drawing, 320.0));
            assert!((area.width() - 240.0).abs() < 0.5);
            assert!((area.height() - 240.0 * drawing.aspect()).abs() < 0.5);
        }
        let (area, _) = drawn(400.0, |ui| engraving(ui, Engraving::Westminster, 320.0));
        assert!((area.height() - 104.0).abs() < 0.5);
    }
}
