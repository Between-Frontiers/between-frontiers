//! What every window shares: how wide it opens, by what it holds, the path in its title, and the
//! row of two ways to make the same choice.

use egui::{Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::surface::{ink, on_paper};
use crate::theme::{serif, stamp};
use crate::tokens::{dossier, radius, size, space, window};

/// How large a window opens, by what it holds and not by the screen that draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowSize {
    /// One column: a form, the settings.
    Narrow,
    /// A list and its detail, or text.
    Medium,
    /// A table of many columns, or two blocks side by side.
    Wide,
    /// Two sides that are compared, with a tray to take from.
    Table,
}

impl WindowSize {
    pub const ALL: [Self; 4] = [Self::Narrow, Self::Medium, Self::Wide, Self::Table];

    pub fn size(self) -> Vec2 {
        match self {
            Self::Narrow => window::NARROW,
            Self::Medium => window::MEDIUM,
            Self::Wide => window::WIDE,
            Self::Table => window::TABLE,
        }
        .into()
    }

    /// Where the window opens on `screen`: centred, from `top` down, as much of its size as fits.
    pub fn rect(self, screen: Rect, top: f32) -> Rect {
        let room = vec2(
            screen.width() - 2.0 * space::LG,
            screen.bottom() - top - space::LG,
        );
        let size = self.size().min(room);
        Rect::from_min_size(pos2(screen.center().x - size.x / 2.0, top), size)
    }
}

/// The title of a window as the path to what it shows: "Agendas › Propose an agreement". Each step
/// before the last leads back to it; a window that shows its first screen has the last alone.
pub struct TitlePath<'a> {
    /// The screens above, from the window's first.
    pub up: &'a [&'a str],
    pub here: &'a str,
    /// The tip of the steps above: what a click does, and its key.
    pub tip: &'a str,
}

/// What [`TitlePath::show`] drew.
#[derive(Clone, Copy, Debug, Default)]
pub struct Path {
    /// The step above that was pressed.
    pub pressed: Option<usize>,
    /// Where the nearest step above lies, for the tip of its key.
    pub nearest: Option<Rect>,
}

impl TitlePath<'_> {
    /// Draws the path in the row of the title, at most `room` wide: a long one goes a size down,
    /// and only then loses its end, which its tip has whole.
    pub fn show(self, ui: &mut Ui, room: f32) -> Path {
        self.draw(ui, room, true)
    }

    /// The same path over a column of the page, in the letters of its sections.
    pub fn show_in_column(self, ui: &mut Ui, room: f32) -> Path {
        self.draw(ui, room, false)
    }

    fn draw(self, ui: &mut Ui, room: f32, title: bool) -> Path {
        const STEP: &str = "›";
        let paper = on_paper(ui);
        let font = |large: bool| match (paper, large) {
            (true, true) => stamp(dossier::size::TITLE),
            (true, false) => stamp(dossier::size::SECTION),
            (false, true) => serif(size::TITLE),
            (false, false) => serif(size::HEADING),
        };
        let ink = ink(ui);
        let wide = |large: bool| {
            let line = |text: &str| {
                ui.painter()
                    .layout_no_wrap(text.to_owned(), font(large), ink.text)
                    .size()
                    .x
            };
            let steps: f32 = self
                .up
                .iter()
                .map(|s| line(s) + line(STEP) + 2.0 * space::SM)
                .sum();
            steps + line(self.here)
        };
        let font = font(title && wide(true) <= room);
        let mut path = Path::default();
        ui.scope(|ui| {
            ui.set_max_width(room);
            ui.spacing_mut().item_spacing.x = space::SM;
            for (k, name) in self.up.iter().enumerate() {
                let step = step(ui, name, font.clone()).on_hover_text(self.tip);
                if step.clicked() {
                    path.pressed = Some(k);
                }
                path.nearest = Some(step.rect);
                ui.label(RichText::new(STEP).font(font.clone()).color(ink.text_muted));
            }
            let here = RichText::new(self.here).font(font).color(ink.text);
            ui.add(egui::Label::new(here).truncate());
        });
        path
    }
}

/// A step above in the path: a link in the title's own letters.
fn step(ui: &mut Ui, name: &str, font: egui::FontId) -> Response {
    let color = ink(ui).accent;
    let galley = ui.painter().layout_no_wrap(name.to_owned(), font, color);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if ui.is_rect_visible(rect) {
        let line = if response.hovered() { 2.0 } else { 1.0 };
        ui.painter()
            .hline(rect.x_range(), rect.bottom(), Stroke::new(line, color));
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect.expand2(vec2(space::XS, 0.0)),
                radius::SM,
                Stroke::new(1.5, color),
                StrokeKind::Inside,
            );
        }
        ui.painter().galley(rect.min, galley, color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Two ways to make the same choice, in one row: the usual one on the left, the other on the
/// right, each with half of the room.
pub fn row2<M, A>(
    ui: &mut Ui,
    main: impl FnOnce(&mut Ui) -> M,
    other: impl FnOnce(&mut Ui) -> A,
) -> (M, A) {
    crate::columns(ui, 2, |cols| {
        let made = main(&mut cols[0]);
        (made, other(&mut cols[1]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_opens_whole_on_every_screen() {
        for (w, h) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h));
            for size in WindowSize::ALL {
                let r = size.rect(screen, 80.0);
                assert!(screen.contains_rect(r), "{size:?} on {w}: {r:?}");
                assert!((r.center().x - w / 2.0).abs() < 1.0, "{size:?} on {w}");
            }
        }
        let widths = WindowSize::ALL.map(|s| s.size().x);
        assert!(widths.is_sorted_by(|a, b| a < b), "{widths:?}");
    }

    /// Runs `add` in a row `width` wide and gives what it returns.
    fn row<R>(width: f32, mut add: impl FnMut(&mut Ui) -> R) -> R {
        let ctx = egui::Context::default();
        crate::install(&ctx);
        let mut out = None;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(width + 200.0, 400.0),
                )),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                out = Some(ui.horizontal(|ui| add(ui)).inner);
            })
            .textures_delta
            .clear();
        }
        out.unwrap()
    }

    #[test]
    fn the_path_keeps_to_its_room() {
        for here in [
            "Propose",
            "A demand with a very long name indeed, longer than any",
        ] {
            for room in [320.0, 600.0, 1200.0] {
                let (path, used) = row(room, |ui| {
                    let path = TitlePath {
                        up: &["Agendas"],
                        here,
                        tip: "Back",
                    }
                    .show(ui, room);
                    (path, ui.min_rect().width())
                });
                assert!(used <= room + 1.0, "{here} in {room}: {used}");
                assert!(path.nearest.is_some() && path.pressed.is_none());
            }
        }
        let alone = row(600.0, |ui| {
            TitlePath {
                up: &[],
                here: "Agendas",
                tip: "",
            }
            .show(ui, 600.0)
        });
        assert!(alone.nearest.is_none());
    }
}
