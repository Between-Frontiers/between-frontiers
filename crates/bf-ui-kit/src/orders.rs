//! What a country can order and what it has on order: the line of a type in the catalogue
//! ([`Entry`]), the ladder of a type's generations ([`ladder`]), the line of the queue
//! ([`Queued`]) and the warning beside an order ([`notice`]).

use std::sync::Arc;

use egui::{Color32, Frame, Galley, Margin, Rect, Response, Sense, Stroke, Ui, pos2, vec2};

use crate::components::{Button, ButtonSize, columns_by, link, picked_row, small, stat_line};
use crate::figures::{head_text, line, padlock, told};
use crate::icons::{Icon, paint_icon};
use crate::surface::{figure, ink, row_height, sized};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{control, size, space};
use crate::troops;

/// The engraving of a type, and the mark of what is bought abroad in its own column.
const TROOP: f32 = 24.0;
const MARK: f32 = 16.0;
/// Room of a padlock.
const LOCK_W: f32 = 16.0;

/// Why something cannot be had yet, and the words that lead to what opens it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lock<'a> {
    /// Empty where the padlock alone says it: the reason is then in the tip.
    pub why: &'a str,
    pub link: Option<&'a str>,
}

/// A type in the catalogue. The name is never cut: a long one takes a second line, and so does
/// the reason of the padlock where it does not fit beside the name.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entry<'a> {
    /// The key of its engraving.
    pub troop: &'a str,
    pub name: &'a str,
    /// The least height of the line.
    pub height: f32,
    pub picked: bool,
    /// It is bought abroad: the mark at the right end.
    pub abroad: bool,
    /// None of it may be had, by a treaty: its mark takes the place of the one of `abroad`.
    pub barred: bool,
    pub lock: Option<Lock<'a>>,
    pub tip: &'a str,
}

/// An [`Entry`] as drawn: the whole line, and the link of its padlock.
pub struct Shown {
    pub row: Response,
    pub link: Option<Response>,
}

/// Words that lead elsewhere, underlined, at `at`.
fn lead(ui: &Ui, row: &Response, galley: Arc<Galley>, text: &str, at: egui::Pos2) -> Response {
    let rect = Rect::from_min_size(at, galley.size());
    let area = rect.expand2(vec2(space::XXS, space::XXS));
    let response = ui.interact(area, row.id.with("lead"), Sense::click());
    let color = ink(ui).accent;
    let wide = if response.hovered() { 2.0 } else { 1.0 };
    let under = Stroke::new(wide, color);
    ui.painter().hline(rect.x_range(), rect.bottom(), under);
    ui.painter().galley(at, galley, color);
    told(response, true, text.to_owned(), "")
}

impl Entry<'_> {
    pub fn show(self, ui: &mut Ui) -> Shown {
        let i = ink(ui);
        let whole = ui.available_width();
        let tint = if self.lock.is_some() {
            i.text_muted
        } else {
            i.text
        };
        let start = space::XS + TROOP + space::SM;
        // The column of the mark is kept in every line, so the names wrap at the same place.
        let room = (whole - start - MARK - space::SM).max(1.0);
        let body = if self.picked {
            sans_semibold(sized(ui, size::BODY))
        } else {
            sans(sized(ui, size::BODY))
        };
        let name = (ui.painter()).layout(self.name.to_owned(), body, tint, room);
        let font = sans_medium(sized(ui, size::SMALL));
        let lead_text = self.lock.and_then(|l| l.link);
        let led =
            lead_text.map(|t| (ui.painter()).layout_no_wrap(t.to_owned(), font.clone(), i.accent));
        let led_w = led.as_ref().map_or(0.0, |g| g.size().x + space::SM);
        let why = self.lock.map(|l| {
            let most = whole - start - LOCK_W - led_w - space::XS;
            (ui.painter()).layout(l.why.to_owned(), font, tint, most.max(1.0))
        });
        let reason = why.as_ref().map_or(0.0, |g| LOCK_W + g.size().x + led_w);
        let beside = why.as_ref().is_none_or(|g| g.rows.len() == 1)
            && name.size().x + space::MD + reason + space::XS <= whole - start;
        let under = (why.as_ref().filter(|_| !beside)).map_or(0.0, |g| g.size().y + space::XXS);
        let tall = (name.size().y + under + space::XS).max(self.height);
        let sense = Sense::click();
        let (rect, row) = ui.allocate_exact_size(vec2(whole, tall), sense);
        if self.picked {
            picked_row(ui, rect);
        } else if row.hovered() || row.has_focus() {
            ui.painter().rect_filled(rect, 0.0, i.hover);
        }
        let faint = Stroke::new(1.0, i.border.gamma_multiply(0.5));
        ui.painter().hline(rect.x_range(), rect.bottom(), faint);
        let at = pos2(rect.left() + space::XS + TROOP / 2.0, rect.center().y);
        let mark = Rect::from_center_size(at, vec2(TROOP, TROOP));
        troops::paint(ui, self.troop, mark, tint);
        let top = rect.center().y - (name.size().y + under) / 2.0;
        let x = rect.left() + start;
        let below = top + name.size().y + space::XXS;
        ui.painter().galley(pos2(x, top), name, tint);
        if self.barred || self.abroad {
            let at = pos2(rect.right() - space::XS - MARK / 2.0, rect.center().y);
            let mark = Rect::from_center_size(at, vec2(MARK, MARK));
            let icon = if self.barred {
                Icon::Forbid
            } else {
                Icon::Swap
            };
            paint_icon(ui, icon, mark, i.text_muted);
        }
        let said = match self.lock {
            Some(l) if !l.why.is_empty() => format!("{}: {}", self.name, l.why),
            _ => self.name.to_owned(),
        };
        let row = told(row, true, said, self.tip);
        let mut link = None;
        if let Some(why) = why {
            let (x, y) = if beside {
                let y = rect.center().y - why.size().y / 2.0;
                (rect.right() - space::XS - reason, y)
            } else {
                (x, below)
            };
            // The padlock by the first line of the reason, the way out by the last.
            let one = why.size().y / why.rows.len().max(1) as f32;
            padlock(ui, pos2(x + 6.0, y + one / 2.0), tint);
            let after = x + LOCK_W + why.size().x;
            let last = y + why.size().y - one;
            ui.painter().galley(pos2(x + LOCK_W, y), why, tint);
            if let (Some(g), Some(text)) = (led, lead_text) {
                link = Some(lead(ui, &row, g, text, pos2(after + space::SM, last)));
            }
        }
        Shown { row, link }
    }
}

/// The head of a column of the catalogue: its name and what one unit of an order is.
pub fn catalogue_head(ui: &mut Ui, troop: &str, name: &str, unit: &str) {
    let i = ink(ui);
    let h = row_height(ui, control::HEIGHT_SM);
    let whole = ui.available_width();
    let unit = head_text(ui, unit);
    let start = space::XS + TROOP + space::SM;
    let most = whole - start - unit.size().x - space::MD;
    let font = figure(ui, sans_semibold(sized(ui, size::BODY)));
    let g = line(ui, name, font, i.text, most);
    let (rect, response) = ui.allocate_exact_size(vec2(whole, h), Sense::hover());
    crate::components::band(ui, rect);
    let at = pos2(rect.left() + space::XS + TROOP / 2.0, rect.center().y);
    let mark = Rect::from_center_size(at, vec2(18.0, 18.0));
    troops::paint(ui, troop, mark, i.text);
    let y = |g: &Galley| rect.center().y - g.size().y / 2.0;
    let at = pos2(rect.left() + start, y(&g));
    ui.painter().galley(at, g, i.text);
    let at = pos2(rect.right() - space::XS - unit.size().x, y(&unit));
    ui.painter().galley(at, unit, i.text_muted);
    told(response, false, name.to_owned(), "");
}

/// A padlock, why, and the words that lead to what opens it. The lines after the first start
/// under the reason, not under the padlock.
pub fn lock_line(ui: &mut Ui, lock: Lock<'_>) -> Option<Response> {
    let font = sans(sized(ui, size::SMALL));
    let high = ui.fonts_mut(|f| f.row_height(&font)).max(LOCK_W);
    // A link is taller than its text: the line starts at its height, for both on one centre.
    let high = match lock.link {
        Some(_) => high + space::XS * 2.0,
        None => high,
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        ui.spacing_mut().interact_size.y = high;
        let (at, _) = ui.allocate_exact_size(vec2(LOCK_W, high), Sense::hover());
        padlock(ui, at.center(), ink(ui).text_muted);
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                small(ui, lock.why);
                lock.link.map(|t| link(ui, t))
            })
            .inner
        })
        .inner
    })
    .inner
}

/// A generation of a type with its numbers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rung<'a> {
    pub name: &'a str,
    pub note: &'a str,
    /// Label and value.
    pub rows: &'a [(&'a str, &'a str)],
    pub lock: Option<Lock<'a>>,
    /// A padlock before the name: it cannot be had, and the reason is said elsewhere.
    pub locked: bool,
}

/// A generation that is only named: one gone by, or beyond the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Far<'a> {
    pub name: &'a str,
    pub note: &'a str,
    pub locked: bool,
    /// Under the name, the words that lead to what is done with the ones still in it.
    pub link: Option<&'a str>,
}

/// The links of a [`ladder`].
#[derive(Default)]
pub struct Led {
    /// The one of the next generation's padlock.
    pub lock: Option<Response>,
    /// The one of a generation only named ([`Far::link`]), and its place among them.
    pub far: Option<(usize, Response)>,
}

/// The narrowest a [`Rung`] still reads, and the widest it is drawn.
const RUNG_MIN: f32 = 200.0;
const RUNG_MAX: f32 = 300.0;

/// The generations of a type: the one an order gets now, under a thick band, the next one with
/// what it changes, and the others by name. Where there is no room side by side they go one
/// under the other.
pub fn ladder(
    ui: &mut Ui,
    here: Option<Rung<'_>>,
    next: Option<Rung<'_>>,
    others: &[Far<'_>],
) -> Led {
    let cards: Vec<(Rung<'_>, bool)> = (here.map(|r| (r, true)).into_iter())
        .chain(next.map(|r| (r, false)))
        .collect();
    let n = cards.len() + usize::from(!others.is_empty());
    let mut led = Led::default();
    if n == 0 {
        return led;
    }
    let whole = ui.available_width();
    let gaps = ui.spacing().item_spacing.x * (n as f32 - 1.0);
    let each = (whole - gaps) / n as f32;
    if each < RUNG_MIN {
        for (r, here) in &cards {
            led.lock = rung(ui, *r, *here).or(led.lock);
            ui.add_space(space::SM);
        }
        led.far = far(ui, others);
        return led;
    }
    let card = each.min(RUNG_MAX);
    let mut shares = vec![card; cards.len()];
    // What is left goes to the names, or stays empty at the right.
    let rest = whole - gaps - card * cards.len() as f32;
    if n > cards.len() {
        shares.push(rest);
    } else if rest > 1.0 {
        shares.push((rest - ui.spacing().item_spacing.x).max(1.0));
    }
    columns_by(ui, &shares, |cols| {
        for ((r, here), ui) in cards.iter().zip(cols.iter_mut()) {
            led.lock = rung(ui, *r, *here).or(led.lock.take());
        }
        if n > cards.len() {
            led.far = far(&mut cols[cards.len()], others);
        }
    });
    led
}

fn rung(ui: &mut Ui, r: Rung<'_>, here: bool) -> Option<Response> {
    let i = ink(ui);
    let band = if here { 4.0 } else { 1.0 };
    let (top, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    let top = Rect::from_min_size(top.min, vec2(top.width(), band));
    let fill = if here { i.text } else { i.border_strong };
    ui.painter().rect_filled(top, 0.0, fill);
    let font = figure(ui, sans_semibold(sized(ui, size::BODY)));
    let name = egui::RichText::new(r.name).font(font).color(i.text);
    if r.locked {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            let high = ui.text_style_height(&egui::TextStyle::Body).max(LOCK_W);
            let (at, _) = ui.allocate_exact_size(vec2(LOCK_W, high), Sense::hover());
            padlock(ui, at.center(), i.text_muted);
            ui.add(egui::Label::new(name).wrap());
        });
    } else {
        ui.add(egui::Label::new(name).wrap());
    }
    if !r.note.is_empty() {
        small(ui, r.note);
    }
    let led = r.lock.and_then(|l| lock_line(ui, l));
    for (label, value) in r.rows {
        stat_line(ui, label, value, "");
    }
    led
}

fn far(ui: &mut Ui, others: &[Far<'_>]) -> Option<(usize, Response)> {
    let i = ink(ui);
    let mut led = None;
    for (k, f) in others.iter().enumerate() {
        let whole = ui.available_width();
        let font = sans(sized(ui, size::SMALL));
        let text = if f.note.is_empty() {
            f.name.to_owned()
        } else {
            format!("{} · {}", f.name, f.note)
        };
        let room = (whole - LOCK_W).max(1.0);
        let g = (ui.painter()).layout(text.clone(), font, i.text_muted, room);
        let h = (g.size().y + space::XS).max(row_height(ui, 22.0));
        let (rect, response) = ui.allocate_exact_size(vec2(whole, h), Sense::hover());
        if f.locked {
            let at = pos2(rect.left() + 6.0, rect.center().y);
            padlock(ui, at, i.text_faint);
        }
        let at = pos2(rect.left() + LOCK_W, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(at, g, i.text_muted);
        told(response, false, text, "");
        if let Some(words) = f.link {
            let drawn = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(LOCK_W);
                link(ui, words)
            });
            led = Some((k, drawn.inner));
        }
    }
    led
}

/// An order of the queue.
#[derive(Clone, Copy, Debug, Default)]
pub struct Queued<'a> {
    pub troop: &'a str,
    pub name: &'a str,
    /// Under the name: raised in the colonies, bought abroad. Empty for none.
    pub origin: &'a str,
    pub order: &'a str,
    /// How far it is, or what stops it.
    pub progress: &'a str,
    /// It is stopped: the progress is drawn with the mark, in the ink of an alarm.
    pub alarm: bool,
    pub expected: &'a str,
    pub cancel: &'a str,
    pub cancel_on: bool,
    /// The one another screen led to.
    pub picked: bool,
    pub tip: &'a str,
}

/// A [`Queued`] as drawn.
pub struct QueuedShown {
    pub row: Response,
    pub cancel: Response,
}

/// Height of a line of the queue and width of its button.
pub const QUEUED_H: f32 = 37.0;
const CANCEL_W: f32 = 92.0;
/// Shares of the line: the type, the order, how far it is, the month.
const QUEUED: [f32; 4] = [0.26, 0.18, 0.35, 0.21];

/// Where the columns of the queue start, and where the last one ends.
fn queued_at(rect: Rect) -> [f32; 5] {
    let room = rect.width() - CANCEL_W - space::MD;
    let mut x = rect.left();
    let mut out = [x; 5];
    for (k, share) in QUEUED.iter().enumerate() {
        x += room * share;
        out[k + 1] = x;
    }
    out
}

/// The heads of the queue: the type, the order, how far it is, the month it is delivered.
pub fn queued_heads(ui: &mut Ui, heads: [&str; 4]) {
    let i = ink(ui);
    let size = vec2(ui.available_width(), row_height(ui, 24.0));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    crate::components::band(ui, rect);
    let x = queued_at(rect);
    for (k, head) in heads.into_iter().enumerate() {
        let inset = if k == 0 {
            space::XS + TROOP + space::SM
        } else {
            0.0
        };
        let font = sans(sized(ui, size::SMALL));
        let room = x[k + 1] - x[k] - inset - space::SM;
        let g = line(ui, head, font, i.text_muted, room);
        let at = pos2(x[k] + inset, rect.center().y - g.size().y / 2.0);
        ui.painter().galley(at, g, i.text_muted);
    }
    told(response, false, heads.join(", "), "");
}

impl Queued<'_> {
    pub fn show(self, ui: &mut Ui) -> QueuedShown {
        let i = ink(ui);
        let whole = ui.available_width();
        let probe = Rect::from_min_size(egui::Pos2::ZERO, vec2(whole, QUEUED_H));
        let x = queued_at(probe);
        let room = |k: usize| (x[k + 1] - x[k] - space::SM).max(1.0);
        let start = space::XS + TROOP + space::SM;
        // Two lines at most in a cell; the whole text is in the tip.
        let mut cut = false;
        let mut cell = |text: &str, font: egui::FontId, color: Color32, width: f32| {
            let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
            job.wrap.max_rows = 2;
            let g = ui.painter().layout_job(job);
            cut |= g.elided;
            g
        };
        let small = sized(ui, size::SMALL);
        let name = cell(
            self.name,
            sans_semibold(sized(ui, size::BODY)),
            i.text,
            room(0) - start,
        );
        let origin = (!self.origin.is_empty())
            .then(|| cell(self.origin, sans(small), i.text_muted, room(0) - start));
        let order = cell(self.order, sans_medium(small), i.text, room(1));
        let mark = if self.alarm { MARK + space::XS } else { 0.0 };
        let tint = if self.alarm { i.danger } else { i.text };
        let font = if self.alarm {
            sans_semibold(small)
        } else {
            sans(small)
        };
        let progress = cell(self.progress, font, tint, room(2) - mark);
        let expected = cell(self.expected, sans_medium(small), i.text, room(3));
        let first = name.size().y + origin.as_ref().map_or(0.0, |g| g.size().y);
        let tall = [&order, &progress, &expected].map(|g| g.size().y);
        let h = tall.into_iter().fold(first, f32::max) + space::XS;
        let h = h.max(row_height(ui, QUEUED_H));
        let (rect, row) = ui.allocate_exact_size(vec2(whole, h), Sense::hover());
        if self.picked {
            picked_row(ui, rect);
        }
        let faint = Stroke::new(1.0, i.border.gamma_multiply(0.5));
        ui.painter().hline(rect.x_range(), rect.bottom(), faint);
        let y = rect.center().y;
        let at = pos2(rect.left() + space::XS + TROOP / 2.0, y);
        let engraved = Rect::from_center_size(at, vec2(TROOP, TROOP));
        troops::paint(ui, self.troop, engraved, i.text);
        let left = |k: usize| rect.left() + x[k];
        let p = ui.painter();
        let under = y - first / 2.0 + name.size().y;
        p.galley(pos2(left(0) + start, y - first / 2.0), name, i.text);
        if let Some(g) = origin {
            p.galley(pos2(left(0) + start, under), g, i.text_muted);
        }
        for (k, g, dx, tint) in [
            (1, order, 0.0, i.text),
            (2, progress, mark, tint),
            (3, expected, 0.0, i.text),
        ] {
            p.galley(pos2(left(k) + dx, y - g.size().y / 2.0), g, tint);
        }
        if self.alarm {
            let at = pos2(left(2) + MARK / 2.0, y);
            let at = Rect::from_center_size(at, vec2(MARK, MARK));
            paint_icon(ui, Icon::Alert, at, i.danger);
        }
        let origin = if self.origin.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.origin)
        };
        let said = format!(
            "{}{origin}: {}, {}, {}",
            self.name, self.order, self.progress, self.expected
        );
        let tip = match (cut, self.tip.is_empty()) {
            (true, true) => said.clone(),
            (true, false) => format!("{said}\n{}", self.tip),
            _ => self.tip.to_owned(),
        };
        let row = told(row, false, said, &tip);
        let size = vec2(CANCEL_W, control::HEIGHT_SM);
        let at = pos2(rect.right() - CANCEL_W / 2.0, y);
        let place = Rect::from_center_size(at, size);
        let mut end = ui.new_child(egui::UiBuilder::new().max_rect(place));
        let cancel = Button::secondary(self.cancel)
            .size(ButtonSize::Small)
            .width(CANCEL_W)
            .enabled(self.cancel_on)
            .show(&mut end);
        QueuedShown { row, cancel }
    }
}

/// What an order should be read with, beside it: a delay or a limit in the common ink, and in
/// the alarm's only what goes wrong if nothing is done.
pub fn notice<R>(ui: &mut Ui, alarm: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    let i = ink(ui);
    let (fill, edge) = if alarm {
        (i.danger_soft, i.danger)
    } else {
        (i.sunken, i.border_strong)
    };
    let shown = Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(space::MD as i8, space::SM as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    let r = shown.response.rect;
    let stripe = Rect::from_min_size(r.min, vec2(3.0, r.height()));
    ui.painter().rect_filled(stripe, 0.0, edge);
    shown.inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figures::tests::{context, drawn, sound, written};

    fn entries(ui: &mut Ui) {
        let plain = Entry {
            troop: "fighter",
            name: "Reconhecimento e patrulha de longo alcance",
            height: 28.0,
            ..Entry::default()
        };
        catalogue_head(ui, "fighter", "Ar", "um avião");
        plain.show(ui);
        Entry {
            abroad: true,
            picked: true,
            ..plain
        }
        .show(ui);
        for why in ["Falta: Revestimento resistente ao calor", ""] {
            let lock = Some(Lock {
                why,
                link: Some("Pesquisa ›"),
            });
            let shown = Entry { lock, ..plain }.show(ui);
            assert!(shown.link.is_some());
        }
    }

    #[test]
    fn a_type_never_loses_its_name_nor_its_way_out() {
        sound("entries", entries);
        let (_, texts, _) = drawn(&context(), 260.0, entries);
        let name = "Reconhecimento e patrulha de longo alcance";
        assert_eq!(written(&texts, name), 4, "a name was cut");
        assert_eq!(written(&texts, "Pesquisa ›"), 2);
    }

    #[test]
    fn a_ladder_fits_side_by_side_and_stacked() {
        let rows = [
            ("Custo por elemento", "US$ 240 mil"),
            ("Por ano", "+US$ 31 mil"),
        ];
        let here = Rung {
            name: "1ª · Biplano",
            note: "o pedido sai nesta · 120 em serviço",
            rows: &rows,
            ..Rung::default()
        };
        let next = Rung {
            name: "2ª · Metálico",
            note: "",
            lock: Some(Lock {
                why: "Falta: Revestimento resistente",
                link: Some("Pesquisa ›"),
            }),
            ..here
        };
        let others = ["3ª · A jato", "4ª · De mísseis"].map(|name| Far {
            name,
            note: "",
            locked: true,
            link: None,
        });
        sound("ladder", |ui| {
            let led = ladder(ui, Some(here), Some(next), &others);
            assert!(led.lock.is_some() && led.far.is_none());
        });
        // The one still in service leads to its change, by its place among the names.
        let mut served = others;
        served[0].link = Some("Ver a troca ›");
        sound("linked", |ui| {
            let led = ladder(ui, Some(here), None, &served);
            assert!(led.lock.is_none());
            assert_eq!(led.far.map(|(k, _)| k), Some(0));
        });
        sound("no next", |ui| {
            assert!(ladder(ui, Some(here), None, &others).lock.is_none());
        });
        let barred = Rung {
            locked: true,
            rows: &[],
            ..here
        };
        sound("locked", |ui| {
            assert!(ladder(ui, None, Some(barred), &others).lock.is_none());
        });
    }

    #[test]
    fn a_reason_goes_on_under_itself() {
        let why = "Falta: Produção em massa de armamento";
        let show = |ui: &mut Ui| {
            let link = Some("Pesquisa ›");
            assert!(lock_line(ui, Lock { why, link }).is_some());
        };
        let (_, texts, _) = drawn(&context(), 190.0, show);
        let at = |t: &str| texts.iter().find(|(s, _)| s == t).expect("drawn").1;
        assert!(at(why).height() > 20.0, "one line: nothing to align");
        assert!(at(why).left() >= LOCK_W);
        assert!(at("Pesquisa ›").left() >= at(why).left());
    }

    #[test]
    fn an_order_says_what_stops_it() {
        let show = |ui: &mut Ui| {
            queued_heads(ui, ["Tipo", "Pedido", "Andamento", "Entrega"]);
            let q = Queued {
                troop: "infantry",
                name: "Infantaria · 2ª",
                order: "2.000 homens",
                progress: "4 de 10 entregues",
                expected: "mai. 1926",
                cancel: "Cancelar",
                cancel_on: true,
                ..Queued::default()
            };
            q.show(ui);
            Queued {
                origin: "colonial",
                progress: "Parado há 3 semanas por falta de verba",
                alarm: true,
                ..q
            }
            .show(ui);
        };
        let (area, texts, _) = drawn(&context(), 900.0, show);
        assert!(area.width() <= 900.5);
        assert_eq!(written(&texts, "Parado há 3 semanas por falta de verba"), 1);
        assert_eq!(written(&texts, "colonial"), 1);
    }
}
