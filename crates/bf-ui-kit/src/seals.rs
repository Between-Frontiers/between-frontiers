//! Pieces of the troops' screen: a place on the map with who stands in it, the same place as a row
//! of the panel, a group of contingents alike, and a contingent to be marked.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Color32, CursorIcon, Galley, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

use crate::theme::{sans, sans_semibold, serif_medium};
use crate::tokens::{control, dossier, shadow, size, space};
use crate::{Icon, figure, ink, one_line, paint_icon, paint_row_rule};

/// Side of the mark of a warning before a line.
const MARK: f32 = 14.0;
/// The bar in the colour of the place.
const BAR: f32 = 6.0;
/// The letters of the lines: nothing on this screen is smaller.
const LINE: f32 = 13.0;

/// What a line of a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    /// Something goes wrong: a mark and the ink of it.
    Alarm,
    /// What a click does.
    Act,
}

/// A place where men stand.
pub struct Plate<'a> {
    pub name: &'a str,
    pub figure: &'a str,
    pub lines: &'a [(Tone, String)],
    pub tint: Color32,
    /// The one chosen, or where those chosen come from.
    pub picked: bool,
}

/// A place laid out: its words, and how large it is.
struct Laid {
    name: Arc<Galley>,
    figure: Arc<Galley>,
    /// The figure goes under the name.
    under: bool,
    lines: Vec<(Tone, Arc<Galley>)>,
    size: Vec2,
}

const PAD: Vec2 = vec2(space::SM, 5.0);
/// Between the name and the figure.
const APART: f32 = space::MD;

impl Plate<'_> {
    fn lay(&self, ui: &Ui, width: f32) -> Laid {
        let inks = ink(ui);
        let inner = width - BAR - PAD.x * 2.0;
        let put = |text: &str, font, tint, room: f32| {
            let job = LayoutJob::simple(text.to_owned(), font, tint, room.max(1.0));
            ui.painter().layout_job(job)
        };
        let font = sans_semibold(LINE);
        let figure = put(self.figure, font, inks.text, inner);
        let name = |room| put(self.name, serif_medium(size::BODY + 1.0), inks.text, room);
        let whole = name(inner);
        let beside = inner - figure.size().x - APART;
        let one_row = |g: &Galley| g.rows.len() <= 1;
        let under = !self.figure.is_empty() && !(one_row(&whole) && whole.size().x <= beside);
        let lines: Vec<(Tone, Arc<Galley>)> = (self.lines.iter())
            .map(|(tone, text)| {
                let (font, tint, less) = match tone {
                    Tone::Quiet => (sans(LINE), inks.text_muted, 0.0),
                    Tone::Alarm => (sans_semibold(LINE), inks.danger, MARK + space::XS),
                    Tone::Act => (sans_semibold(LINE), inks.positive, 0.0),
                };
                (*tone, put(text, font, tint, inner - less))
            })
            .collect();
        let head = if under {
            vec2(
                whole.size().x.max(figure.size().x),
                whole.size().y + figure.size().y,
            )
        } else {
            vec2(
                whole.size().x + APART + figure.size().x,
                whole.size().y.max(figure.size().y),
            )
        };
        let mut size = head;
        for (tone, g) in &lines {
            let mark = if *tone == Tone::Alarm {
                MARK + space::XS
            } else {
                0.0
            };
            size.x = size.x.max(g.size().x + mark);
            size.y += g.size().y + 1.0;
        }
        Laid {
            name: whole,
            figure,
            under,
            lines,
            size: size + vec2(BAR, 0.0) + PAD * 2.0,
        }
    }

    /// The most a place takes on the map before its words go on under themselves.
    const WIDEST: f32 = 260.0;

    /// How large it is on the map.
    pub fn size(&self, ui: &Ui) -> Vec2 {
        self.lay(ui, Self::WIDEST).size
    }

    /// The place in `rect` of the map, of [`Self::size`].
    pub fn on_map(self, ui: &mut Ui, id: Id, rect: Rect) -> Response {
        let laid = self.lay(ui, Self::WIDEST);
        let response = ui.interact(rect, id, Sense::click());
        self.told(&response);
        let inks = ink(ui);
        let painter = ui.painter();
        painter.add(shadow::SLIP.as_shape(rect, dossier::RADIUS_HUD));
        let ground = if self.picked {
            inks.accent_soft
        } else if response.hovered() {
            inks.hover
        } else {
            inks.raised
        };
        painter.rect_filled(rect, 0.0, ground);
        self.words(ui, &laid, rect, rect.left() + laid.size.x - PAD.x);
        let (wide, line) = if self.picked || response.hovered() || response.has_focus() {
            (2.0, inks.accent)
        } else {
            (1.0, inks.border_strong)
        };
        let edge = Stroke::new(wide, line);
        ui.painter()
            .rect_stroke(rect, 0.0, edge, StrokeKind::Outside);
        response.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// The place as a row of the panel, as tall as its words.
    pub fn row(self, ui: &mut Ui) -> Response {
        let response = self.lined(ui, Sense::click());
        response.on_hover_cursor(CursorIcon::PointingHand)
    }

    /// The same row, to be read alone.
    pub fn still(self, ui: &mut Ui) -> Response {
        self.lined(ui, Sense::hover())
    }

    fn lined(self, ui: &mut Ui, sense: Sense) -> Response {
        let width = ui.available_width();
        let laid = self.lay(ui, width);
        let size = vec2(width, laid.size.y.max(control::HEIGHT_SM + space::XS));
        let (rect, response) = ui.allocate_exact_size(size, sense);
        if !ui.is_rect_visible(rect) {
            return response;
        }
        self.told(&response);
        if sense.senses_click() {
            ground(ui, rect, &response, self.picked);
        } else {
            paint_row_rule(ui, rect);
        }
        self.words(ui, &laid, rect, rect.right() - PAD.x);
        response
    }

    fn told(&self, response: &Response) {
        let lines = self.lines.iter().map(|(_, t)| t.as_str());
        let all = [self.name, self.figure].into_iter().chain(lines);
        let all: Vec<&str> = all.filter(|t| !t.is_empty()).collect();
        let words = all.join(", ");
        if !response.sense.senses_click() {
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
            return;
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, self.picked, &words)
        });
    }

    fn words(&self, ui: &Ui, laid: &Laid, rect: Rect, right: f32) {
        let inks = ink(ui);
        let painter = ui.painter();
        let bar = Rect::from_min_size(rect.min, vec2(BAR, rect.height()));
        painter.rect_filled(bar, 0.0, self.tint);
        let left = rect.left() + BAR + PAD.x;
        let mut y = rect.top() + PAD.y;
        let (name, figure) = (laid.name.size(), laid.figure.size());
        painter.galley(pos2(left, y), Arc::clone(&laid.name), inks.text);
        if laid.under {
            y += name.y;
            painter.galley(pos2(left, y), Arc::clone(&laid.figure), inks.text);
            y += figure.y;
        } else {
            let at = pos2(right - figure.x, y + (name.y - figure.y) / 2.0);
            painter.galley(at, Arc::clone(&laid.figure), inks.text);
            y += name.y.max(figure.y);
        }
        for (tone, g) in &laid.lines {
            y += 1.0;
            let mut x = left;
            if *tone == Tone::Alarm {
                let mark = Rect::from_min_size(pos2(x, y + 1.0), Vec2::splat(MARK));
                paint_icon(ui, Icon::Alert, mark, inks.danger);
                x += MARK + space::XS;
            }
            ui.painter().galley(pos2(x, y), Arc::clone(g), inks.text);
            y += g.size().y;
        }
    }
}

/// What lies under a row: the one picked, the one under the pointer, the one with the keyboard.
fn ground(ui: &Ui, row: Rect, response: &Response, picked: bool) {
    if picked {
        ui.painter().rect_filled(row, 0.0, ink(ui).accent_soft);
    } else if response.hovered() {
        ui.painter().rect_filled(row, 0.0, ink(ui).hover);
    }
    if response.has_focus() {
        let line = Stroke::new(1.5, ink(ui).accent);
        ui.painter().rect_stroke(row, 0.0, line, StrokeKind::Inside);
    }
    paint_row_rule(ui, row);
}

/// The lead from a place on the map to what it speaks of.
pub fn lead(ui: &Ui, plate: Rect, to: Pos2) {
    if plate.expand(2.0).contains(to) {
        return;
    }
    let painter = ui.painter();
    let from = plate.center();
    for (wide, tint) in [
        (4.0, crate::palette::map::label_paper(210)),
        (1.5, crate::palette::map::label_ink(255)),
    ] {
        painter.line_segment([from, to], Stroke::new(wide, tint));
    }
    painter.circle_filled(to, 3.0, crate::palette::map::label_ink(255));
}

/// Contingents alike, with the button that chooses some of them.
pub struct GroupRow<'a> {
    /// Key of the engraving of its troops.
    pub unit: &'a str,
    pub name: &'a str,
    pub line: &'a str,
    /// Some of it is chosen.
    pub picked: bool,
    /// What the button does: "Escolher 5".
    pub choose: &'a str,
    /// There is any left to choose.
    pub can: bool,
    pub open: &'a str,
}

/// A group as drawn.
pub struct GroupShown {
    pub choose: Response,
    pub open: Response,
}

const ENGRAVING: f32 = 26.0;

impl GroupRow<'_> {
    /// The words over the two buttons, each as wide as the row leaves it.
    pub fn show(self, ui: &mut Ui) -> GroupShown {
        let width = ui.available_width();
        let inks = ink(ui);
        let left = ENGRAVING + space::SM * 2.0;
        let put = |text: &str, font, tint| {
            let room = width - left - space::SM;
            let job = LayoutJob::simple(text.to_owned(), font, tint, room);
            ui.painter().layout_job(job)
        };
        let name = put(self.name, sans_semibold(size::BODY), inks.text);
        let line = put(self.line, sans(LINE), inks.text_muted);
        let words = name.size().y + 1.0 + line.size().y;
        let buttons = control::HEIGHT_SM;
        let tall = space::SM + words + space::XS + buttons + space::SM;
        let (rect, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
        if self.picked {
            ui.painter().rect_filled(rect, 0.0, inks.accent_soft);
        }
        let at = rect.min + vec2(space::SM, space::SM);
        let mark = Rect::from_min_size(at, Vec2::splat(ENGRAVING));
        crate::troops::paint(ui, self.unit, mark, inks.text);
        let x = rect.left() + left;
        let y = rect.top() + space::SM;
        let below = y + name.size().y + 1.0;
        ui.painter().galley(pos2(x, y), name, inks.text);
        ui.painter().galley(pos2(x, below), line, inks.text_muted);
        let top = rect.bottom() - space::SM - buttons;
        let row = Rect::from_min_max(pos2(x, top), pos2(rect.right() - space::SM, top + buttons));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(row)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.x = space::XS;
        let small = crate::ButtonSize::Small;
        let choose = crate::Button::secondary(self.choose)
            .size(small)
            .enabled(self.can);
        let choose = choose.show(&mut child);
        let open = crate::Button::ghost(self.open).size(small).show(&mut child);
        paint_row_rule(ui, rect);
        GroupShown { choose, open }
    }
}

/// A contingent, one by one: its box, its name, its cohesion and its men.
pub struct UnitRow<'a> {
    pub name: &'a str,
    pub cohesion: &'a str,
    pub men: &'a str,
    pub marked: bool,
    /// It takes no order now.
    pub held: bool,
}

/// Room of the cohesion and of the men.
const COHESION: f32 = 70.0;
const MEN: f32 = 62.0;
const BOX: f32 = 16.0;

/// Where the columns of [`UnitRow`] end, from its left edge.
fn ends(rect: Rect) -> [f32; 3] {
    let men = rect.right() - space::XS;
    let cohesion = men - MEN;
    [cohesion - COHESION, cohesion, men]
}

impl UnitRow<'_> {
    pub const HEIGHT: f32 = 28.0;

    pub fn show(self, ui: &mut Ui) -> Response {
        let wide = vec2(ui.available_width(), Self::HEIGHT);
        let (rect, response) = ui.allocate_exact_size(wide, Sense::click());
        let words = format!("{}, {}, {}", self.name, self.cohesion, self.men);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::CheckBox, true, self.marked, &words)
        });
        if !ui.is_rect_visible(rect) {
            return response;
        }
        ground(ui, rect, &response, self.marked);
        let inks = ink(ui);
        let tint = if self.held {
            inks.text_muted
        } else {
            inks.text
        };
        let middle = rect.center().y;
        let square = pos2(rect.left() + space::XS + BOX / 2.0, middle);
        let square = Rect::from_center_size(square, Vec2::splat(BOX));
        let fill = if self.marked {
            inks.primary
        } else {
            inks.raised
        };
        let painter = ui.painter();
        painter.rect_filled(square, 2.0, fill);
        let edge = Stroke::new(1.0, inks.border_strong);
        painter.rect_stroke(square, 2.0, edge, StrokeKind::Inside);
        if self.marked {
            paint_icon(ui, Icon::Check, square.shrink(2.0), inks.on_accent);
        }
        let [name, cohesion, men] = ends(rect);
        let left = square.right() + space::SM;
        let font = sans(LINE);
        let text = one_line(ui, self.name, font, tint, name - left);
        let cut = text.elided;
        let put = |g: Arc<Galley>, x: f32| {
            let at = pos2(x, middle - g.size().y / 2.0);
            ui.painter().galley(at, g, tint);
        };
        put(text, left);
        for (text, end) in [(self.cohesion, cohesion), (self.men, men)] {
            let font = figure(ui, sans(LINE));
            let g = (ui.painter()).layout_no_wrap(text.to_owned(), font, tint);
            let x = end - g.size().x;
            put(g, x);
        }
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        if cut {
            response.on_hover_text(crate::tooltip_text(self.name))
        } else {
            response
        }
    }

    /// The heads of the columns.
    pub fn heads(ui: &mut Ui, [name, cohesion, men]: [&str; 3]) {
        let wide = vec2(ui.available_width(), 22.0);
        let (rect, response) = ui.allocate_exact_size(wide, Sense::hover());
        let words = format!("{name}, {cohesion}, {men}");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        let tint = ink(ui).text_muted;
        let lay = |t: &str| (ui.painter()).layout_no_wrap(t.to_owned(), sans(LINE), tint);
        let put = |g: Arc<Galley>, x: f32| {
            let at = pos2(x, rect.center().y - g.size().y / 2.0);
            ui.painter().galley(at, g, tint);
        };
        let [_, a, b] = ends(rect);
        put(lay(name), rect.left() + space::XS + BOX + space::SM);
        for (text, end) in [(cohesion, a), (men, b)] {
            let g = lay(text);
            let x = end - g.size().x;
            put(g, x);
        }
        paint_row_rule(ui, rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, written};

    /// A name too long for the figure beside it goes over it, and nothing is cut.
    #[test]
    fn a_place_shows_all_its_words_at_any_width() {
        let ctx = context();
        for width in [220.0, 280.0, 340.0] {
            let lines = [
                (Tone::Quiet, "600 homens por km (bastante)".to_owned()),
                (Tone::Alarm, "Menos homens que o inimigo".to_owned()),
            ];
            let (_, texts, shapes) = drawn(&ctx, width, |ui| {
                let plate = Plate {
                    name: "Rio Grande do Sul",
                    figure: "nós 1.180 mil · eles ≈1.155 mil",
                    lines: &lines,
                    tint: Color32::RED,
                    picked: false,
                };
                plate.row(ui);
            });
            for text in ["Rio Grande do Sul", "Menos homens que o inimigo"] {
                assert_eq!(written(&texts, text), 1, "{width}, {text}: {texts:?}");
            }
            let cut = shapes.iter().any(|c| match &c.shape {
                egui::Shape::Text(t) => t.galley.elided,
                _ => false,
            });
            assert!(!cut, "{width}");
        }
    }
}
