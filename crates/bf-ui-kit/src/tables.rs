//! Tables whose rows say more than a number: what lights an alarm ([`signs`]) and what can be done
//! about something ([`Choices`]). A table of numbers alone is [`crate::figures::compare`].

use std::sync::Arc;

use egui::{Color32, Galley, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::components::tooltip_text;
use crate::figures::{NONE, head_text, line, told};
use crate::surface::{ink, row_height, sized};
use crate::theme::{sans, sans_medium};
use crate::tokens::{radius, size, space};

const ROW_H: f32 = 22.0;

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
    /// The word that says it is lit; `None` while it is not.
    pub lit: Option<&'a str>,
    pub tip: &'a str,
}

/// What lights an alarm: the sign, where it stands and where it lights, in columns, and beside the
/// lit ones the mark and the word. `heads`: the names of the first three columns.
pub fn signs(ui: &mut Ui, heads: [&str; 3], rows: &[Sign<'_>]) {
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
        .map(|r| r.lit.map(|w| put(w, i.danger)))
        .collect();
    let joins: Vec<_> = (rows.iter())
        .map(|r| (!r.joins.is_empty()).then(|| head_text(ui, r.joins)))
        .collect();
    let widest = |of: &mut dyn Iterator<Item = f32>| of.fold(0.0, f32::max).ceil();
    let wide = |g: &Arc<Galley>| g.size().x;
    let now_w = widest(&mut now.iter().chain([&heads[1]]).map(wide));
    let limit_w = widest(&mut limit.iter().chain([&heads[2]]).map(wide));
    let lit_w = widest(&mut lit.iter().flatten().map(|g| wide(g) + mark));
    let joins_w = widest(&mut joins.iter().flatten().map(|g| wide(g) + space::XS));
    let whole = ui.available_width();
    let gap = space::MD.min(whole / 30.0);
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
            if let Some(g) = joins {
                p.galley(pos2(rect.left(), mid(&g)), g, i.text_muted);
            }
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
            let said = format!("{}: {}. {}", said.trim(), r.now, r.lit.unwrap_or_default());
            let tip = match (cut, r.tip.is_empty()) {
                (true, true) => r.label.to_owned(),
                (true, false) => format!("{}\n{}", r.label, r.tip),
                _ => r.tip.to_owned(),
            };
            told(response, false, said, &tip);
        }
    });
}

/// A row of [`Choices`]. Each pair is what it says and a quieter line under it, empty for none.
#[derive(Clone, Copy, Default)]
pub struct Choice<'a> {
    pub state: [&'a str; 2],
    /// The state is drawn in the accent: the choice is made.
    pub made: bool,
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
    pub links: Vec<Rect>,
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

/// The columns' shares of the room: how it stands, the name, today, how soon, the link.
const SHARES: [f32; 5] = [0.19, 0.27, 0.25, 0.13, 0.16];
const ARROW: f32 = 14.0;

impl Choices<'_> {
    /// `more` draws what a row opens.
    pub fn show(self, ui: &mut Ui, mut more: impl FnMut(&mut Ui, usize)) -> Chosen {
        let i = ink(ui);
        let small = sized(ui, size::SMALL);
        let whole = ui.available_width();
        let room = whole - ARROW;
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
            let (rect, _) = ui.allocate_exact_size(vec2(whole, tall + space::XS), Sense::hover());
            for (k, g) in heads.into_iter().enumerate() {
                let at = pos2(rect.left() + from[k], rect.top() + tall - g.size().y);
                ui.painter().galley(at, g, i.text_muted);
            }
            for (n, r) in self.rows.iter().enumerate() {
                let open = self.open == Some(n);
                let state = if r.made { i.accent } else { i.text };
                let cells: Vec<[Option<Arc<Galley>>; 2]> = [r.state, r.label, r.today, r.pace]
                    .iter()
                    .enumerate()
                    .map(|(k, [first, under])| {
                        let color = if k == 0 { state } else { i.text };
                        let font = if k == 1 { size::BODY } else { size::SMALL };
                        let font = sans_medium(sized(ui, font));
                        let first = if first.is_empty() { NONE } else { first };
                        let under = (!under.is_empty())
                            .then(|| put(ui, under, sans(small), i.text_muted, k));
                        [Some(put(ui, first, font, color, k)), under]
                    })
                    .collect();
                let link = put(ui, r.link, sans_medium(small), i.accent, 4);
                let of = |c: &[Option<Arc<Galley>>; 2]| -> f32 {
                    c.iter().flatten().map(|g| g.size().y).sum()
                };
                let tall = cells.iter().map(of).fold(link.size().y, f32::max);
                let h = (tall + 2.0 * space::XS).max(row_height(ui, ROW_H));
                let (rect, response) = ui.allocate_exact_size(vec2(whole, h), Sense::click());
                let p = ui.painter();
                if response.hovered() || response.has_focus() {
                    p.rect_filled(rect, radius::ROW, i.hover);
                }
                p.hline(rect.x_range(), rect.top(), Stroke::new(1.0, i.border));
                let top = rect.top() + space::XS;
                arrow(ui, pos2(rect.left() + 5.0, top + small * 0.65), open);
                for (k, c) in cells.into_iter().enumerate() {
                    let mut y = top;
                    for g in c.into_iter().flatten() {
                        let next = y + g.size().y;
                        ui.painter()
                            .galley(pos2(rect.left() + from[k], y), g, i.text);
                        y = next;
                    }
                }
                let said = format!("{}: {}, {}", r.label[0], r.state[0], r.today[0]);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, true, open, &said)
                });
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                // After the row, so the press on the words is theirs.
                let area = Rect::from_min_size(pos2(rect.left() + from[4], top), link.size());
                let id = ui.scope_id().with(("choice", self.path, n));
                let to = ui.interact(area, id, Sense::click());
                draw_link(ui, &to, area, link, r);
                if to.clicked() {
                    out.link = Some(n);
                } else if response.clicked() {
                    out.row = Some(n);
                }
                out.links.push(area);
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
        });
        out
    }
}

fn arrow(ui: &Ui, c: egui::Pos2, open: bool) {
    let tip = if open {
        [(-4.0, -2.0), (4.0, -2.0), (0.0, 3.0)]
    } else {
        [(-2.0, -4.0), (3.0, 0.0), (-2.0, 4.0)]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        tip.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
        ink(ui).text_muted,
        Stroke::NONE,
    ));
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
            sign("", "Produção", "−10 %", "−5 %", Some("aceso")),
            sign("ou", "Corrida aos bancos", "não", "sim", None),
            sign("e", "Lucro", "", "−20 %", None),
        ]
    }

    #[test]
    fn signs_fit_and_only_the_lit_say_so() {
        let show = |ui: &mut Ui| signs(ui, ["Sinal", "Agora", "Acende em"], &rows());
        sound("signs", show);
        let (_, texts, _) = drawn(&context(), 420.0, show);
        assert_eq!(written(&texts, "aceso"), 1);
        assert_eq!(written(&texts, NONE), 1, "a missing number is a dash");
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
            row("em vigor", "Garantir os depósitos", "Abrir as leis"),
            row("disponível", "Baixar os juros", "Abrir a moeda e a dívida"),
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
