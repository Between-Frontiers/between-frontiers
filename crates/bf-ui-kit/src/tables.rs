//! Tables whose rows say more than a number: what lights an alarm ([`signs`]) and what can be done
//! about something ([`Choices`]). A table of numbers alone is [`crate::figures::compare`].

use std::sync::Arc;

use egui::{Align2, Color32, Galley, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::components::{paint_rule, tooltip_text};
use crate::dossier::hatched_bar;
use crate::figures::{NONE, head_text, line, told};
use crate::surface::{figure, ink, on_paper, row_height, sized};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{dossier, radius, size, space};

const ROW_H: f32 = 22.0;
/// The height of an [`account_line`].
const ACCOUNT_H: f32 = 24.0;
/// What the brace of joined signs takes at their left.
const BRACE: f32 = 8.0;

/// The gap between the columns of a table of words and numbers, and the most each column takes, in
/// `room`. `columns`: what each asks for on one line, and the width of its longest word. With no
/// room for all, the gap shrinks first; then the widest columns wrap, none under its longest word.
pub fn fit_columns(columns: &[(f32, f32)], room: f32) -> (f32, Vec<f32>) {
    let mut widths: Vec<f32> = columns.iter().map(|c| c.0.ceil()).collect();
    let gaps = columns.len().saturating_sub(1) as f32;
    let over = |widths: &[f32], gap: f32| widths.iter().sum::<f32>() + gap * gaps - room;
    if over(&widths, space::MD) <= 0.0 {
        return (space::MD, widths);
    }
    for _ in 0..64 {
        let over = over(&widths, space::SM);
        if over <= 0.0 {
            break;
        }
        let gives = |i: usize| widths[i] > columns[i].1.ceil();
        let Some(most) = (0..widths.len())
            .filter(|&i| gives(i))
            .map(|i| widths[i])
            .max_by(f32::total_cmp)
        else {
            break;
        };
        // Down to the next one at a time, those of one width together, so that no column gives all
        // of it alone.
        let widest: Vec<usize> = (0..widths.len())
            .filter(|&i| gives(i) && widths[i] > most - 0.5)
            .collect();
        let next = (widths.iter().copied())
            .filter(|w| *w < most - 0.5)
            .fold(0.0, f32::max);
        let to = (most - over / widest.len() as f32).max(next);
        for i in widest {
            widths[i] = widths[i].min(to).max(columns[i].1.ceil());
        }
    }
    (space::SM, widths)
}

/// What `text` asks of [`fit_columns`] in `font`: its line, and its longest word.
pub fn word_widths(ui: &Ui, text: &str, font: &egui::FontId) -> (f32, f32) {
    let wide = |t: &str| {
        let galley = (ui.painter()).layout_no_wrap(t.to_owned(), font.clone(), Color32::WHITE);
        galley.size().x
    };
    let words = text.split(' ').map(wide).fold(0.0, f32::max);
    (wide(text), words)
}

/// A row of [`signs`].
#[derive(Clone, Copy, Default)]
pub struct Sign<'a> {
    /// How it goes with the row above, "or", "and"; empty in the first.
    pub joins: &'a str,
    /// A line over the row: what is above is enough alone.
    pub apart: bool,
    pub label: &'a str,
    pub now: &'a str,
    pub limit: &'a str,
    pub lit: bool,
    pub tip: &'a str,
}

/// What lights an alarm: the sign, where it stands and where it lights, in columns, and beside the
/// lit ones the mark and `word`. `heads`: the names of the first three columns. The rows that join
/// others stand back behind a brace. Gives where the column of now ends, for [`beside`].
pub fn signs(ui: &mut Ui, heads: [&str; 3], word: &str, rows: &[Sign<'_>]) -> f32 {
    let i = ink(ui);
    let small = sized(ui, size::SMALL);
    let mark = small + space::XS;
    let put = |text: &str, color: Color32| {
        let text = if text.is_empty() { NONE } else { text };
        (ui.painter()).layout_no_wrap(text.to_owned(), sans_medium(small), color)
    };
    let heads = heads.map(|h| head_text(ui, h));
    let now: Vec<_> = rows.iter().map(|r| put(r.now, i.text)).collect();
    let limit: Vec<_> = rows.iter().map(|r| put(r.limit, i.text)).collect();
    let lit: Vec<_> = (rows.iter())
        .map(|r| r.lit.then(|| put(word, i.danger)))
        .collect();
    let joins: Vec<_> = (rows.iter())
        .map(|r| (!r.joins.is_empty()).then(|| head_text(ui, r.joins)))
        .collect();
    let widest = |of: &mut dyn Iterator<Item = f32>| of.fold(0.0, f32::max).ceil();
    let wide = |g: &Arc<Galley>| g.size().x;
    let now_w = widest(&mut now.iter().chain([&heads[1]]).map(wide));
    let limit_w = widest(&mut limit.iter().chain([&heads[2]]).map(wide));
    // Its room is kept with nothing lit, so that the numbers do not move when it goes.
    let lit_w = wide(&put(word, i.danger)).ceil() + mark;
    let joins_w = widest(&mut joins.iter().flatten().map(|g| BRACE + wide(g) + space::XS));
    let whole = ui.available_width();
    let gap = space::LG.min(whole / 30.0);
    // From the left: the name, now, where it lights, the word.
    let limit_end = whole - lit_w - gap;
    let now_end = limit_end - limit_w - gap;
    let name_w = now_end - now_w - gap;
    let h = row_height(ui, ROW_H);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (rect, _) = ui.allocate_exact_size(vec2(whole, h), Sense::hover());
        let p = ui.painter();
        let ends = [None, Some(now_end), Some(limit_end)];
        for (g, end) in heads.into_iter().zip(ends) {
            let x = end.map_or(rect.left(), |e| rect.left() + e - g.size().x);
            p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, i.text_muted);
        }
        p.hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, i.border));
        let cells = now.into_iter().zip(limit).zip(lit).zip(joins);
        for (r, (((now, limit), lit), joins)) in rows.iter().zip(cells) {
            let (rect, response) = ui.allocate_exact_size(vec2(whole, h), Sense::hover());
            let y = rect.center().y;
            let label = line(
                ui,
                r.label,
                sans(sized(ui, size::BODY)),
                i.text,
                name_w - joins_w,
            );
            let cut = label.elided;
            let p = ui.painter();
            if r.apart {
                p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, i.border));
            }
            let mid = |g: &Arc<Galley>| y - g.size().y / 2.0;
            let joined = joins.is_some();
            if let Some(g) = joins {
                // One brace over all that count together.
                let from = rect.top() + if r.apart { 3.0 } else { 0.0 };
                let stroke = Stroke::new(1.5, i.border_strong);
                p.vline(rect.left() + 1.0, from..=rect.bottom(), stroke);
                p.galley(pos2(rect.left() + BRACE, mid(&g)), g, i.text_muted);
            }
            let joins_w = if joined { joins_w } else { 0.0 };
            p.galley(
                pos2(rect.left() + joins_w, mid(&label)),
                label.clone(),
                i.text,
            );
            for (g, end) in [(now, now_end), (limit, limit_end)] {
                p.galley(pos2(rect.left() + end - g.size().x, mid(&g)), g, i.text);
            }
            if let Some(g) = lit {
                let x = rect.left() + limit_end + gap;
                let at = Rect::from_center_size(pos2(x + small / 2.0, y), vec2(small, small));
                crate::paint_icon(ui, crate::Icon::Alert, at, i.danger);
                ui.painter().galley(pos2(x + mark, mid(&g)), g, i.danger);
            }
            let said = [r.joins, r.label].join(" ");
            let said = format!(
                "{}: {}. {}",
                said.trim(),
                r.now,
                if r.lit { word } else { "" }
            );
            let tip = match (cut, r.tip.is_empty()) {
                (true, true) => r.label.to_owned(),
                (true, false) => format!("{}\n{}", r.label, r.tip),
                _ => r.tip.to_owned(),
            };
            told(response, false, said, &tip);
        }
    });
    now_end
}

/// A figure that lights nothing, under [`signs`]: its number ends where their column of now does,
/// at `end`, and `more` follows it in the common text.
pub fn beside(ui: &mut Ui, end: f32, label: &str, now: &str, more: &str) -> Response {
    let i = ink(ui);
    let small = sized(ui, size::SMALL);
    let whole = ui.available_width();
    let now_g = (ui.painter()).layout_no_wrap(now.to_owned(), sans_medium(small), i.text);
    let more_x = end + space::SM;
    let more_g = line(ui, more, sans(small), i.text, whole - more_x);
    let name = sans(sized(ui, size::BODY));
    let label_g = line(ui, label, name, i.text, end - now_g.size().x - space::SM);
    let cut = label_g.elided || more_g.elided;
    let size = vec2(whole, row_height(ui, ROW_H));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let columns = [
        (0.0, label_g),
        (end - now_g.size().x, now_g),
        (more_x, more_g),
    ];
    for (x, g) in columns {
        let at = pos2(rect.left() + x, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(at, g, i.text);
    }
    let said = format!("{label}: {now}. {more}");
    let tip = if cut { said.clone() } else { String::new() };
    told(response, false, said, &tip)
}

/// A row of [`Choices`]. Each pair is what it says and a quieter line under it, empty for none.
#[derive(Clone, Copy, Default)]
pub struct Choice<'a> {
    pub state: [&'a str; 2],
    /// The state is drawn stronger: the choice is made.
    pub made: bool,
    /// It cannot be given: quiet, with nothing to open and no way to follow.
    pub off: bool,
    pub label: [&'a str; 2],
    pub today: [&'a str; 2],
    pub pace: [&'a str; 2],
    /// The words that lead to where it is given.
    pub link: &'a str,
}

/// What was pressed in [`Choices`], and where its links are, for the key tips.
#[derive(Default)]
pub struct Chosen {
    pub row: Option<usize>,
    pub link: Option<usize>,
    pub links: Vec<Option<Rect>>,
}

/// What can be done about something, one row each: how it stands, today's number, how soon it
/// counts and the way there. A press on the row opens what more there is to say of it, under it.
#[must_use]
pub struct Choices<'a> {
    pub path: &'a str,
    /// The names of the first four columns; the links have none.
    pub heads: [&'a str; 4],
    pub rows: &'a [Choice<'a>],
    pub open: Option<usize>,
}

/// The columns' shares of the room the links leave: how it stands, the name, today, how soon.
const SHARES: [f32; 4] = [0.23, 0.33, 0.26, 0.18];
const ARROW: f32 = 14.0;

impl Choices<'_> {
    /// `more` draws what a row opens.
    pub fn show(self, ui: &mut Ui, mut more: impl FnMut(&mut Ui, usize)) -> Chosen {
        let i = ink(ui);
        let small = sized(ui, size::SMALL);
        let whole = ui.available_width();
        // The way there in one line, as wide as the widest.
        let links: Vec<_> = (self.rows.iter())
            .map(|r| {
                let (text, color) = if r.off {
                    (NONE.to_owned(), i.text_faint)
                } else {
                    (format!("{} →", r.link), i.accent)
                };
                (ui.painter()).layout_no_wrap(text, sans_medium(small), color)
            })
            .collect();
        let link_w = links.iter().map(|g| g.size().x).fold(0.0, f32::max).ceil();
        let room = whole - ARROW - link_w;
        let mut from = [ARROW; 5];
        for k in 1..5 {
            from[k] = from[k - 1] + room * SHARES[k - 1];
        }
        let width = |k: usize| (room * SHARES[k] - space::SM).max(1.0);
        let put = |ui: &Ui, text: &str, font, color, k: usize| {
            ui.painter().layout(text.to_owned(), font, color, width(k))
        };
        let mut out = Chosen::default();
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let heads: Vec<_> = (self.heads.iter().enumerate())
                .map(|(k, h)| put(ui, h, sans(small), i.text_muted, k))
                .collect();
            let tall = heads.iter().map(|g| g.size().y).fold(0.0, f32::max);
            let (head, _) = ui.allocate_exact_size(vec2(whole, tall + space::XS), Sense::hover());
            let named = |ui: &Ui, head: Rect| {
                for (k, g) in heads.iter().enumerate() {
                    let at = pos2(head.left() + from[k], head.top() + tall - g.size().y);
                    ui.painter().galley(at, g.clone(), i.text_muted);
                }
            };
            named(ui, head);
            let mut last = head;
            for ((n, r), link) in self.rows.iter().enumerate().zip(links) {
                let open = !r.off && self.open == Some(n);
                let text = if r.off { i.text_faint } else { i.text };
                let under_text = if r.off { i.text_faint } else { i.text_muted };
                let cells: Vec<[Option<Arc<Galley>>; 2]> = [r.state, r.label, r.today, r.pace]
                    .iter()
                    .enumerate()
                    .map(|(k, [first, under])| {
                        let font = if k == 1 { size::BODY } else { size::SMALL };
                        let strong = k == 0 && r.made;
                        let face = if strong { sans_semibold } else { sans_medium };
                        let font = face(sized(ui, font));
                        let first = if first.is_empty() { NONE } else { first };
                        let under =
                            (!under.is_empty()).then(|| put(ui, under, sans(small), under_text, k));
                        [Some(put(ui, first, font, text, k)), under]
                    })
                    .collect();
                let of = |c: &[Option<Arc<Galley>>; 2]| -> f32 {
                    c.iter().flatten().map(|g| g.size().y).sum()
                };
                let tall = cells.iter().map(of).fold(link.size().y, f32::max);
                let h = (tall + 2.0 * space::XS).max(row_height(ui, ROW_H));
                let sense = if r.off {
                    Sense::hover()
                } else {
                    Sense::click()
                };
                let (rect, response) = ui.allocate_exact_size(vec2(whole, h), sense);
                last = rect;
                let p = ui.painter();
                if !r.off && (response.hovered() || response.has_focus()) {
                    p.rect_filled(rect, radius::ROW, i.hover);
                }
                p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, i.border));
                let top = rect.top() + space::XS;
                if !r.off {
                    arrow(ui, pos2(rect.left() + 5.0, top + small * 0.65), open);
                }
                for (k, c) in cells.into_iter().enumerate() {
                    let mut y = top;
                    for g in c.into_iter().flatten() {
                        let next = y + g.size().y;
                        ui.painter().galley(pos2(rect.left() + from[k], y), g, text);
                        y = next;
                    }
                }
                let said = format!("{}: {}, {}", r.label[0], r.state[0], r.today[0]);
                let area = Rect::from_min_size(pos2(rect.left() + from[4], top), link.size());
                if r.off {
                    ui.painter().galley(area.min, link, i.text_faint);
                    told(response, false, said, "");
                    out.links.push(None);
                    continue;
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, open, &said)
                });
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                // After the row, so the press on the words is theirs.
                let id = ui.scope_id().with(("choice", self.path, n));
                let to = ui.interact(area, id, Sense::click());
                draw_link(ui, &to, area, link, r);
                if to.clicked() {
                    out.link = Some(n);
                } else if response.clicked() {
                    out.row = Some(n);
                }
                out.links.push(Some(area));
                if open {
                    let margin = egui::Margin {
                        left: ARROW as i8,
                        bottom: space::SM as i8,
                        ..Default::default()
                    };
                    egui::Frame::new()
                        .inner_margin(margin)
                        .show(ui, |ui| more(ui, n));
                }
            }
            // The names stay at the top of the view while their rows pass under them.
            let top = ui.clip_rect().top();
            if head.top() < top && last.top() > top + head.height() {
                let held = Rect::from_min_size(pos2(head.left(), top), head.size());
                let sheet = if on_paper(ui) {
                    dossier::PAPER
                } else {
                    i.raised
                };
                ui.painter().rect_filled(held, 0.0, sheet);
                named(ui, held);
                (ui.painter()).hline(held.x_range(), held.bottom(), Stroke::new(1.0, i.border));
            }
        });
        out
    }
}

fn arrow(ui: &Ui, c: egui::Pos2, open: bool) {
    crate::icons::fold_mark(ui.painter(), c, open, ink(ui).text_muted);
}

fn draw_link(ui: &Ui, to: &Response, area: Rect, words: Arc<Galley>, r: &Choice<'_>) {
    let i = ink(ui);
    let lit = to.hovered() || to.has_focus();
    // Each of its lines is underlined, as in a link.
    for row in &words.rows {
        let line = row.rect().translate(area.min.to_vec2());
        let stroke = Stroke::new(if lit { 2.0 } else { 1.0 }, i.accent);
        ui.painter()
            .hline(line.x_range(), line.bottom() - 1.0, stroke);
    }
    ui.painter().galley(area.min, words, i.accent);
    // Several rows may lead to the same place: the name says which one.
    let said = format!("{}: {}", r.link, r.label[0]);
    to.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &said));
    to.clone()
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip_text(r.link));
}

/// A bar filled up to `share` (0 to 1) of `track`: hatched on paper, plain elsewhere. On paper the
/// rest of the track shows only when it says something (`whole`), as in work half done.
pub fn track_bar(ui: &Ui, track: Rect, share: f32, fill: Color32, whole: bool) {
    let painter = ui.painter();
    let mut done = track;
    done.set_width(track.width() * share.clamp(0.0, 1.0));
    if on_paper(ui) {
        if whole {
            painter.rect_filled(track, 0, ink(ui).sunken);
        }
        hatched_bar(ui, done, fill);
    } else {
        painter.rect_filled(track, radius::SM, ink(ui).sunken);
        painter.rect_filled(done, radius::SM, fill);
    }
}

/// What a line of [`account_line`] is in its table: the names of the columns over a rule, a row,
/// or the sum under a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Head,
    Row,
    Total,
}

/// A line of a table of who gets what: the group, its people, its money after a bar as wide as
/// its part of the whole and filled as far as it is paid (`bar`), and one more figure.
pub fn account_line(
    ui: &mut Ui,
    cells: &[String; 4],
    bar: Option<(f64, f64)>,
    line: Line,
    tip: &str,
) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ACCOUNT_H), Sense::hover());
    let i = ink(ui);
    let painter = ui.painter();
    if response.hovered() && line != Line::Head {
        painter.rect_filled(rect.expand2(vec2(4.0, 0.0)), 0, i.hover);
    }
    let (font, number, color) = match line {
        Line::Head => (sans(size::SMALL), sans(size::SMALL), i.text_muted),
        Line::Row => (sans(size::BODY), figure(ui, sans(size::BODY)), i.text),
        Line::Total => (
            sans_medium(size::BODY),
            figure(ui, sans_medium(size::BODY)),
            i.text,
        ),
    };
    let x = |part: f32| rect.left() + width * part;
    let put = |at: f32, align, text: &str, font| {
        painter.text(pos2(at, rect.center().y), align, text, font, color)
    };
    put(rect.left(), Align2::LEFT_CENTER, &cells[0], font);
    put(x(0.34), Align2::RIGHT_CENTER, &cells[1], number.clone());
    let money = put(x(0.86), Align2::RIGHT_CENTER, &cells[2], number.clone());
    put(rect.right(), Align2::RIGHT_CENTER, &cells[3], number);
    if let Some((part, paid)) = bar {
        let from = x(0.36);
        let room = x(0.60).min(money.left() - space::SM) - from;
        let long = room * part.clamp(0.0, 1.0) as f32;
        if long >= 1.0 {
            let track = Rect::from_min_size(pos2(from, rect.center().y - 4.0), vec2(long, 8.0));
            track_bar(ui, track, paid as f32, i.accent, true);
        }
    }
    let edge = match line {
        Line::Head => Some(rect.bottom()),
        Line::Total => Some(rect.top()),
        Line::Row => None,
    };
    if let Some(y) = edge {
        paint_rule(ui, rect, y);
    }
    let said = cells.join(" · ");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    if !tip.is_empty() {
        response.on_hover_text(tooltip_text(tip));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, sound, written};

    fn rows() -> [Sign<'static>; 3] {
        let sign = |joins, label, now, limit, lit| Sign {
            joins,
            label,
            now,
            limit,
            lit,
            ..Sign::default()
        };
        [
            sign("", "Produção", "−10 %", "−5 %", true),
            sign("ou", "Corrida aos bancos", "não", "se houver", false),
            sign("e", "Lucro", "", "−20 %", false),
        ]
    }

    #[test]
    fn signs_fit_and_only_the_lit_say_so() {
        let show = |ui: &mut Ui| {
            let end = signs(ui, ["Sinal", "Agora", "Limiar"], "aceso", &rows());
            beside(ui, end, "Desemprego", "14 %", "+6 p.p. desde a abertura");
        };
        sound("signs", show);
        let (_, texts, _) = drawn(&context(), 420.0, show);
        assert_eq!(written(&texts, "aceso"), 1);
        assert_eq!(written(&texts, NONE), 1, "a missing number is a dash");
        let right = |text: &str| {
            texts
                .iter()
                .find(|t| t.0 == text)
                .expect("written")
                .1
                .right()
        };
        assert!((right("−10 %") - right("14 %")).abs() < 1.0, "one column");
    }

    fn choices(ui: &mut Ui, open: Option<usize>) -> Chosen {
        let row = |state, label, link| Choice {
            state: [state, "desde mai. 1926"],
            label: [label, "contra: corrida aos bancos"],
            pace: ["até 1 mês", ""],
            link,
            ..Choice::default()
        };
        let rows = [
            row("em vigor", "Garantir os depósitos", "Leis"),
            row("disponível", "Baixar os juros", "Moeda"),
        ];
        Choices {
            path: "test",
            heads: ["Estado", "Resposta", "Hoje", "Vale em"],
            rows: &rows,
            open,
        }
        .show(ui, |ui, n| {
            crate::small(ui, &format!("mais {n}"));
        })
    }

    #[test]
    fn columns_wrap_only_without_room() {
        let columns = [(180.0, 70.0), (40.0, 40.0), (120.0, 60.0)];
        assert_eq!(
            fit_columns(&columns, 400.0),
            (space::MD, vec![180.0, 40.0, 120.0])
        );
        let (gap, tight) = fit_columns(&columns, 360.0);
        assert_eq!((gap, tight), (space::SM, vec![180.0, 40.0, 120.0]));
        let (gap, wrapped) = fit_columns(&columns, 256.0);
        assert_eq!((gap, wrapped), (space::SM, vec![100.0, 40.0, 100.0]));
        // No word is cut: what is left over, the table scrolls.
        assert_eq!(fit_columns(&columns, 90.0).1, [70.0, 40.0, 60.0]);
    }

    #[test]
    fn choices_open_one_row_and_keep_their_columns() {
        let ctx = context();
        for width in [420.0, 900.0] {
            let (area, shut, _) = drawn(&ctx, width, |ui| {
                assert_eq!(choices(ui, None).links.len(), 2);
            });
            assert!(area.width() <= width + 0.5, "{width}: {area:?}");
            let (_, open, _) = drawn(&ctx, width, |ui| {
                choices(ui, Some(0));
            });
            assert_eq!((written(&shut, "mais 0"), written(&open, "mais 0")), (0, 1));
            assert_eq!(written(&open, "mais 1"), 0);
            for (text, at) in &shut {
                assert!(
                    (open.iter()).any(|(t, o)| t == text && (o.left() - at.left()).abs() < 0.5),
                    "{text} moved sideways in {width}"
                );
            }
        }
    }
}
