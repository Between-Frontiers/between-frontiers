//! Pieces of the lens of works: the rows of its catalogue and of its queue, the mark of where a row
//! being dragged will land, the table that compares today, the queue and the order, and the samples
//! of its legend.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{
    Align, Color32, FontId, Galley, Rangef, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};

use crate::tables::{fit_columns, word_widths};
use crate::theme::{sans, sans_semibold};
use crate::tokens::{radius, size, space};
use crate::{Icon, figure, ink, one_line, paint_icon, paint_row_rule, picked_row};

/// Side of the mark of a warning before a line.
const MARK: f32 = 14.0;

/// A building of the catalogue: its name and cost, and under them how the country stands of what it
/// makes.
pub struct KindRow<'a> {
    pub name: &'a str,
    pub cost: &'a str,
    pub line: &'a str,
    /// The line is a warning: a mark and the ink of what goes wrong.
    pub alarm: bool,
    /// It cannot be ordered now.
    pub closed: bool,
    pub picked: bool,
}

impl KindRow<'_> {
    pub const HEIGHT: f32 = 48.0;

    pub fn show(self, ui: &mut Ui) -> Response {
        let size_of = vec2(ui.available_width(), Self::HEIGHT);
        let (row, response) = ui.allocate_exact_size(size_of, Sense::click());
        if !ui.is_rect_visible(row) {
            return response;
        }
        let words = format!("{}, {}, {}", self.name, self.cost, self.line);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, self.picked, &words)
        });
        ground(ui, row, &response, self.picked);
        let inks = ink(ui);
        let tint = if self.closed {
            inks.text_muted
        } else {
            inks.text
        };
        let (left, right) = (row.left() + space::MD, row.right() - space::MD);
        let font = figure(ui, sans_semibold(size::BODY));
        // A figure is never cut: the name gives way.
        let cost = whole(ui, self.cost, font, tint);
        let end = right - cost.size().x;
        let top = row.top() + 6.0;
        ui.painter().galley(pos2(end, top), cost, tint);
        let font = sans_semibold(size::BODY);
        let name = one_line(ui, self.name, font, tint, end - left - space::SM);
        let mut cut = name.elided;
        ui.painter().galley(pos2(left, top), name, tint);
        let at = pos2(left, top + 19.0);
        cut |= under(ui, at, right, self.line, self.alarm);
        whole_words(response, cut, self.name, self.line)
    }
}

/// A figure or a date on one line, as wide as it is.
fn whole(ui: &Ui, text: &str, font: FontId, tint: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), font, tint)
}

/// The row under the pointer: where its words were cut, they are read whole.
fn whole_words(row: Response, cut: bool, name: &str, line: &str) -> Response {
    let row = row.on_hover_cursor(egui::CursorIcon::PointingHand);
    if cut {
        row.on_hover_text(crate::tooltip_text(&format!("{name}\n{line}")))
    } else {
        row
    }
}

/// The second line of a row, with the mark where it is a warning; whether it was cut.
fn under(ui: &Ui, at: egui::Pos2, right: f32, line: &str, alarm: bool) -> bool {
    let inks = ink(ui);
    let (mut x, mut tint) = (at.x, inks.text_muted);
    if alarm {
        tint = inks.danger;
        let mark = Rect::from_min_size(at + vec2(0.0, 1.0), Vec2::splat(MARK));
        paint_icon(ui, Icon::Alert, mark, tint);
        x += MARK + space::XS;
    }
    let text = one_line(ui, line, sans(size::SMALL), tint, right - x);
    let cut = text.elided;
    ui.painter().galley(pos2(x, at.y), text, tint);
    cut
}

/// What lies under a row: the one picked, the one under the pointer, the one with the keyboard.
fn ground(ui: &Ui, row: Rect, response: &Response, picked: bool) {
    if picked {
        picked_row(ui, row);
    } else if response.hovered() {
        ui.painter().rect_filled(row, 0.0, ink(ui).hover);
    }
    if response.has_focus() {
        let line = Stroke::new(1.5, ink(ui).accent);
        ui.painter().rect_stroke(row, 0.0, line, StrokeKind::Inside);
    }
    paint_row_rule(ui, row);
}

/// Works that follow one another in the queue, of the same building in the same state.
pub struct QueueRow<'a> {
    /// Its place among the public works.
    pub place: &'a str,
    pub name: &'a str,
    pub detail: &'a str,
    /// When the last of them is ready.
    pub end: &'a str,
    pub open: bool,
    /// It can be dragged to another place.
    pub grip: bool,
}

/// A row of the queue as drawn.
pub struct QueueShown {
    pub row: Response,
    /// The grip, where the row has one.
    pub grip: Option<Response>,
}

/// Width of the grip and of the place.
const GRIP: f32 = 20.0;
const PLACE: f32 = 32.0;

impl QueueRow<'_> {
    pub const HEIGHT: f32 = 44.0;

    pub fn show(self, ui: &mut Ui, tip: &str) -> QueueShown {
        let size_of = vec2(ui.available_width(), Self::HEIGHT);
        let (rect, row) = ui.allocate_exact_size(size_of, Sense::click());
        let handle = Rect::from_min_size(rect.min, vec2(GRIP, rect.height()));
        let grip = self.grip.then(|| {
            let id = row.id.with("grip");
            ui.interact(handle, id, Sense::drag())
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text(crate::tooltip_text(tip))
        });
        if !ui.is_rect_visible(rect) {
            return QueueShown { row, grip };
        }
        let words = format!(
            "{}, {}, {}, {}",
            self.place, self.name, self.detail, self.end
        );
        row.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.open, &words));
        ground(ui, rect, &row, self.open);
        let inks = ink(ui);
        if self.grip {
            for (i, j) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2)] {
                let off = vec2(i as f32 * 5.0 - 2.5, j as f32 * 5.0 - 5.0);
                ui.painter()
                    .circle_filled(handle.center() + off, 1.2, inks.text_muted);
            }
        }
        let top = rect.top() + 5.0;
        let left = rect.left() + GRIP;
        let font = figure(ui, sans_semibold(size::SMALL));
        let place = one_line(ui, self.place, font, inks.text, PLACE);
        let x = left + (PLACE - space::XS - place.size().x).max(0.0) / 2.0;
        ui.painter().galley(pos2(x, top), place, inks.text);
        let right = rect.right() - space::MD;
        let end = whole(ui, self.end, sans(size::SMALL), inks.text);
        let limit = right - end.size().x;
        ui.painter().galley(pos2(limit, top), end, inks.text);
        let left = left + PLACE;
        let font = sans_semibold(size::BODY);
        let name = one_line(ui, self.name, font, inks.text, limit - left - space::SM);
        let mut cut = name.elided;
        ui.painter().galley(pos2(left, top), name, inks.text);
        cut |= under(ui, pos2(left, top + 18.0), right, self.detail, false);
        QueueShown {
            row: whole_words(row, cut, self.name, self.detail),
            grip,
        }
    }
}

/// Where the row being dragged will land.
pub fn landing(ui: &Ui, x: Rangef, y: f32) {
    let tint = ink(ui).accent;
    ui.painter().hline(x, y, Stroke::new(3.0, tint));
    ui.painter().circle_filled(pos2(x.min + 3.0, y), 5.0, tint);
}

/// A line of [`table`].
pub struct TableRow<'a, const N: usize = 3> {
    pub name: &'a str,
    /// Each figure, and whether it is a shortage.
    pub cells: [(&'a str, bool); N],
}

/// Between two columns of [`table`].
const BETWEEN: f32 = space::SM;

/// The width of a column of figures where all have the same: its share of the table, or the widest
/// figure where that is more.
fn column(width: f32, widest: f32, n: usize) -> f32 {
    (width * 0.66 / n as f32)
        .clamp(56.0, 120.0)
        .max(widest + BETWEEN)
}

/// Where the columns of [`table`] stand.
struct Places<const N: usize> {
    /// The room of the names.
    names: f32,
    /// The names take a line of their own, over their figures.
    over: bool,
    /// The room and the right edge of each column.
    columns: [(f32, f32); N],
}

/// The columns of a table `width` wide. `name` and `asks`: what the names and each column ask for
/// on one line, and the least they take (the longest word). Columns of one width where that leaves
/// the names enough, so that two tables one under the other line up; otherwise each takes its own.
fn places<const N: usize>(
    width: f32,
    widest: f32,
    name: (f32, f32),
    asks: [(f32, f32); N],
) -> Places<N> {
    let col = column(width, widest, N);
    let first = width - col * N as f32;
    let least = asks.iter().fold(0.0f32, |w, a| w.max(a.1));
    if first - BETWEEN >= name.1.max(width * 0.25) && least <= col - BETWEEN {
        return Places {
            names: first - BETWEEN,
            over: false,
            columns: std::array::from_fn(|i| (col - BETWEEN, first + col * (i + 1) as f32)),
        };
    }
    let mut all = vec![name];
    all.extend(asks);
    let mut over = false;
    let (mut gap, mut widths) = fit_columns(&all, width);
    if widths.iter().sum::<f32>() + gap * N as f32 > width + 0.5 {
        over = true;
        (gap, widths) = fit_columns(&asks, width);
    } else {
        widths.remove(0);
    }
    let mut right = width;
    let mut columns = [(0.0, 0.0); N];
    for (place, w) in columns.iter_mut().zip(&widths).rev() {
        *place = (*w, right);
        right -= w + gap;
    }
    Places {
        names: if over { width } else { right },
        over,
        columns,
    }
}

/// A name and its figures, such as today, with the queue and with the order; `name` heads the
/// names. Heads and names that do not fit go on under themselves, by whole words; a figure is
/// never cut nor broken, and a date goes on under itself only where there is no other way.
pub fn table<const N: usize>(ui: &mut Ui, name: &str, heads: [&str; N], rows: &[TableRow<'_, N>]) {
    const ROW: f32 = 20.0;
    let width = ui.available_width();
    let inks = ink(ui);
    let painter = ui.painter().clone();
    let (small, strong) = (sans(size::SMALL), sans_semibold(size::SMALL));
    let typed = figure(ui, strong.clone());
    // Words where there is no figure: not in the letter of figures, which is wide.
    let font_of = |text: &str| {
        let is_figure = text.contains(|c: char| c.is_ascii_digit());
        let font = if is_figure { &typed } else { &strong };
        font.clone()
    };
    let mut names = word_widths(ui, name, &small);
    let mut asks = heads.map(|t| word_widths(ui, t, &small));
    let mut widest = 0.0f32;
    for r in rows {
        let (line, word) = word_widths(ui, r.name, &small);
        names = (names.0.max(line), names.1.max(word));
        for (ask, (text, _)) in asks.iter_mut().zip(r.cells) {
            let (line, word) = word_widths(ui, text, &font_of(text));
            // "julho de 1925" may take two lines; "139 mi" and "US$ 1,2 mi" may not.
            let words = text.starts_with(char::is_alphabetic) && !text.contains('$');
            let least = if words && text.split(' ').count() > 2 {
                word
            } else {
                line
            };
            *ask = (ask.0.max(line), ask.1.max(least));
            widest = widest.max(line);
        }
    }
    let at = places(width, widest, names, asks);
    let laid = |text: &str, font: FontId, tint: Color32, room: f32, side: Align| {
        // What was measured fits, whatever the rounding.
        let mut job = LayoutJob::simple(text.to_owned(), font, tint, room + 0.5);
        job.halign = side;
        painter.layout_job(job)
    };
    let line = |ui: &mut Ui, name: &str, tint: Color32, cells: [Arc<Galley>; N]| {
        let shown = laid(name, small.clone(), tint, at.names, Align::LEFT);
        let tall = cells.iter().fold(0.0f32, |h, g| h.max(g.size().y));
        let (above, tall) = if at.over {
            (shown.size().y, tall)
        } else {
            (0.0, tall.max(shown.size().y))
        };
        let size_of = vec2(width, above + tall.max(ROW));
        let (rect, response) = ui.allocate_exact_size(size_of, Sense::hover());
        let words = cells
            .iter()
            .fold(name.to_owned(), |w, g| w + ", " + g.text());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        let middle = rect.center().y + above / 2.0;
        let y = if at.over {
            rect.top()
        } else {
            middle - shown.size().y / 2.0
        };
        ui.painter().galley(pos2(rect.left(), y), shown, tint);
        for (g, (_, right)) in cells.into_iter().zip(at.columns) {
            // Its rows end together, at its own zero.
            let x = rect.left() + right - g.rect.right();
            let y = middle - g.size().y / 2.0;
            ui.painter().galley(pos2(x, y), g, inks.text);
        }
        paint_row_rule(ui, rect);
    };
    let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
    let cells = std::array::from_fn(|i| {
        let room = at.columns[i].0;
        laid(heads[i], small.clone(), inks.text_muted, room, Align::RIGHT)
    });
    line(ui, name, inks.text_muted, cells);
    for r in rows {
        let cells = std::array::from_fn(|i| {
            let (text, short) = r.cells[i];
            let tint = if short { inks.danger } else { inks.text };
            laid(text, font_of(text), tint, at.columns[i].0, Align::RIGHT)
        });
        line(ui, r.name, inks.text, cells);
    }
    ui.spacing_mut().item_spacing.y = gap;
}

/// A colour of the map in the legend; `hatched` as on the map.
pub fn sample(ui: &Ui, rect: Rect, [r, g, b]: crate::palette::Rgb, hatched: bool) {
    let fill = Color32::from_rgb(r, g, b);
    if hatched {
        crate::dossier::hatched_bar(ui, rect, fill);
    } else {
        ui.painter().rect_filled(rect, radius::XS, fill);
    }
    let edge = Stroke::new(1.0, ink(ui).border_strong);
    ui.painter()
        .rect_stroke(rect, radius::XS, edge, StrokeKind::Inside);
}

/// The words of an empty field, in the ink of what is not written yet.
pub fn field_hint(ui: &Ui, field: Rect, words: &str) {
    let tint = ink(ui).text_muted;
    let g = one_line(ui, words, sans(size::BODY), tint, field.width());
    let at = pos2(field.left(), field.center().y - g.size().y / 2.0);
    ui.painter().galley(at, g, tint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, sound, written};

    const NAME: &str = "Uso no estado";
    const HEADS: [&str; 3] = ["Hoje", "Com a fila", "Com o pedido"];

    fn shortages(ui: &mut Ui) {
        let none = ("sem oferta", true);
        let rows = [
            TableRow {
                name: "Transporte",
                cells: [("48%", false), ("103%", true), ("1.250%", true)],
            },
            TableRow {
                name: "Eletricidade",
                cells: [none, none, none],
            },
        ];
        table(ui, NAME, HEADS, &rows);
    }

    /// The texts cut with an ellipsis.
    fn cut(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
        let texts = shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.elided => Some(t.galley.text().to_owned()),
            _ => None,
        });
        texts.collect()
    }

    /// The card of a state is the narrowest place: heads, names and figures are whole in it.
    #[test]
    fn a_narrow_table_cuts_nothing() {
        let ctx = context();
        for width in [308.0, 480.0, 640.0] {
            let (area, texts, shapes) = drawn(&ctx, width, shortages);
            assert!(area.width() <= width + 0.5, "{width}: {area:?}");
            for text in HEADS
                .iter()
                .chain(&[NAME, "Transporte", "Eletricidade", "1.250%"])
            {
                assert_eq!(written(&texts, text), 1, "{width}, {text}: {texts:?}");
            }
            assert_eq!(written(&texts, "sem oferta"), 3, "{width}: {texts:?}");
            assert_eq!(cut(&shapes), [""; 0], "{width}");
        }
    }

    /// The buildings that make the same good, with the date in full: four columns of unlike widths.
    /// Nothing is cut, broken inside a word, out of the table or over another text.
    #[test]
    fn four_columns_with_a_date_keep_every_word() {
        let ctx = context();
        let pt = (
            "Uma obra em Ceará",
            ["Custo", "Produz por ano", "Insumos por ano", "Pronta em"],
            ["Ferrovia", "Transporte rodoviário", "Porto · não cabe"],
            ["julho de 1925", "setembro de 1925", "mais de 10 anos"],
        );
        let en = (
            "One work in Ceará",
            ["Cost", "Makes a year", "Inputs a year", "Ready"],
            ["Railway", "Road transport", "Port · does not fit"],
            ["July 1925", "September 1925", "more than 10 years"],
        );
        for (title, heads, names, dates) in [pt, en] {
            let sums = [
                ["139 mi", "11,7 mi", "1,8 mi"],
                ["9,5 mi", "10,4 mi", "2,4 mi"],
                ["79,4 mi", "13,0 mi", "472 mil"],
            ];
            let rows: Vec<TableRow<'_, 4>> = (0..3)
                .map(|i| {
                    let [a, b, c] = sums[i];
                    let cells = [a, b, c, dates[i]].map(|t| (t, false));
                    let name = names[i];
                    TableRow { name, cells }
                })
                .collect();
            for width in (300..=480).step_by(6) {
                let width = width as f32;
                let (area, texts, shapes) = drawn(&ctx, width, |ui| table(ui, title, heads, &rows));
                assert!(area.width() <= width + 0.5, "{width}: {area:?}");
                assert_eq!(cut(&shapes), [""; 0], "{width}");
                let all = [title].into_iter().chain(heads).chain(names).chain(dates);
                for text in all.chain(sums.into_iter().flatten()) {
                    assert_eq!(written(&texts, text), 1, "{width}, {text}: {texts:?}");
                }
                for (k, (a, at)) in texts.iter().enumerate() {
                    assert!(
                        at.left() >= area.left() - 0.6 && at.right() <= area.right() + 0.6,
                        "{a} leaves the table of {width}: {at:?}, {area:?}"
                    );
                    for (b, other) in &texts[k + 1..] {
                        let over = at.shrink(0.6).intersects(*other);
                        assert!(!over, "{width}: {a} over {b}");
                    }
                }
                for c in &shapes {
                    let egui::Shape::Text(t) = &c.shape else {
                        continue;
                    };
                    // A line ends at a space, never inside a word.
                    let lines: Vec<String> = t.galley.rows.iter().map(|r| r.text()).collect();
                    let words = |s: &str| -> Vec<String> {
                        s.split_whitespace().map(str::to_owned).collect()
                    };
                    let broken: Vec<String> = lines.iter().flat_map(|l| words(l)).collect();
                    let whole = words(t.galley.text());
                    assert_eq!(broken, whole, "{width}");
                    let sum = t.galley.text().starts_with(|c: char| c.is_ascii_digit());
                    assert!(!sum || lines.len() == 1, "{width}: {lines:?}");
                }
            }
        }
    }

    /// The name of a row gives way, never its cost or its date.
    #[test]
    fn a_cost_and_a_date_are_never_cut() {
        let ctx = context();
        let (_, texts, shapes) = drawn(&ctx, 268.0, |ui| {
            let kind = KindRow {
                name: "Fábrica de equipamentos elétricos",
                cost: "US$ 84,2 mi",
                line: "Falta",
                alarm: true,
                closed: false,
                picked: false,
            };
            kind.show(ui);
            let run = QueueRow {
                place: "100º",
                name: "Fábrica de equipamentos elétricos",
                detail: "3 estados · ×5",
                end: "mais de 10 anos",
                open: false,
                grip: true,
            };
            run.show(ui, "");
        });
        for text in ["US$ 84,2 mi", "mais de 10 anos", "100º"] {
            assert_eq!(written(&texts, text), 1, "{text}: {texts:?}");
            assert!(!cut(&shapes).iter().any(|t| t == text), "{text} is cut");
        }
        sound("title", |ui| {
            crate::dossier::stamped_title_within(ui, "Construção");
        });
    }
}
