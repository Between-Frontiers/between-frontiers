//! The power lines in Government → Works (`lines_view`, switch `power_lines`): those going up, a row
//! each as in the queue above them, and those that would bring power to a state that lacks it, best
//! return first, against a power plant built there. Design rules: A2 for the progress, A10 for the
//! lines against the plant, B1 to B3 and B6 for the words, C4 for the length of the list.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_ui_kit::figures::{self, Cell, CompareRow, Head, NONE};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize, ink};
use egui::{Align, Layout, Rect, Sense, Ui, pos2, vec2};

use super::government::TabContext;
use super::works::{BAR, ROW, cell, name_cell, progress_bar, ready, share, state_name};
use crate::keys;
use crate::lines_view::{Border, LineOffer, LineRow, LinesView, Nothing};
use crate::text::money;

/// Lines offered before the rest is folded.
const FIRST: usize = 6;

/// What the section keeps between frames.
#[derive(Clone, Debug, Default)]
pub struct LinesUi {
    /// The line picked to build.
    picked: Option<Border>,
    /// A cancellation waiting for its second click.
    cancel: Option<Border>,
    /// The line the map sent here, to bring into view once, and how far under the top of the view
    /// it goes; in the middle when nothing says.
    find: Option<(Border, Option<f32>)>,
    /// The section itself is to come into view.
    pub to_section: bool,
    /// "See on the map" was pressed.
    pub show: Option<Shown>,
}

/// A line sent to the map, and where its row was, to come back to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub states: [u16; 2],
    pub border: Border,
    pub at: f32,
}

impl LinesUi {
    /// Opens the section at a line chosen on the map, `at` the height it was left at.
    pub fn open_at(&mut self, border: Border, at: Option<f32>) {
        self.picked = Some(border);
        self.find = Some((border, at));
    }

    /// Scrolls to the line the map sent here when `rect` is its.
    fn found(&mut self, ui: &Ui, border: Border, rect: Rect) {
        let Some((_, at)) = self.find.filter(|f| f.0 == border) else {
            return;
        };
        match at {
            Some(at) => {
                let top = Rect::from_min_size(rect.min - vec2(0.0, at), vec2(1.0, 1.0));
                ui.scroll_to_rect(top, Some(Align::Min));
            }
            None => ui.scroll_to_rect(rect, Some(Align::Center)),
        }
        self.find = None;
    }
}

/// What giving a line up costs, and its second click; nothing until the first. True at the second.
pub(super) fn sure(
    ui: &mut Ui,
    i18n: &I18n,
    waiting: &mut Option<Border>,
    border: Border,
    paid: f64,
) -> bool {
    if *waiting != Some(border) {
        return false;
    }
    let mut sure = false;
    ui.horizontal_wrapped(|ui| {
        if paid > 0.0 {
            bf_ui_kit::warn(ui, &loses(i18n, paid));
        } else {
            bf_ui_kit::small(ui, &loses(i18n, paid));
        }
        let yes = Button::danger(&i18n.tr("lines-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        sure = yes.clicked() || keys::single(ui, "works.lines.cancel.yes", 'Y', yes.rect);
        let no = Button::ghost(&i18n.tr("works-keep"))
            .size(ButtonSize::Small)
            .show(ui);
        if sure || no.clicked() || keys::single(ui, "works.lines.cancel.no", 'N', no.rect) {
            *waiting = None;
        }
    });
    sure
}

fn loses(i18n: &I18n, paid: f64) -> String {
    if paid > 0.0 {
        i18n.tr_args("lines-cancel-loses", &[("paid", arg(money(i18n, paid)))])
    } else {
        i18n.tr("lines-cancel-free")
    }
}

/// How much of a line is up. It never reads "100 %" before the last of it is.
pub(super) fn done(i18n: &I18n, progress: f64) -> String {
    share(i18n, (progress * 100.0).floor().clamp(0.0, 99.0) / 100.0)
}

/// What the state lacks today, each part by its name.
pub(super) fn lacks(i18n: &I18n, o: &LineOffer) -> String {
    let args = [
        ("unmet", arg(gwh(i18n, o.unmet))),
        ("waiting", arg(gwh(i18n, o.waiting))),
        ("left", arg(gwh(i18n, (o.lack() - o.brings).max(0.0)))),
    ];
    // What rounds to nothing is not told.
    let some = |x: f64| x >= LEAST;
    let key = match (some(o.unmet), some(o.waiting)) {
        (true, true) => "lines-lack-both",
        (true, false) => "lines-lack-unmet",
        _ => "lines-lack-waiting",
    };
    let left = if some(o.lack() - o.brings) {
        "lines-left"
    } else {
        "lines-left-none"
    };
    format!("{} {}", i18n.tr_args(key, &args), i18n.tr_args(left, &args))
}

/// The least power told apart from none, MWh a week.
const LEAST: f64 = 5.0;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// "110 kV", from the key of the class.
pub(super) fn volts(class: &str) -> String {
    format!("{} kV", class.trim_start_matches("kv"))
}

pub(super) fn gwh(i18n: &I18n, mwh: f64) -> String {
    let gwh = mwh / 1000.0;
    let digits = match gwh {
        x if x < 0.1 => 2,
        x if x < 10.0 => 1,
        _ => 0,
    };
    i18n.decimal(gwh, digits)
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, view: &LinesView) {
    let i18n = cx.i18n;
    bf_ui_kit::gap(ui, space::MD);
    bf_ui_kit::divider(ui);
    let title = bf_ui_kit::heading(ui, &i18n.tr("lines-title"));
    if std::mem::take(&mut cx.works.lines.to_section) {
        ui.scroll_to_rect(title.rect, Some(Align::Min));
    }
    bf_ui_kit::small(ui, &i18n.tr("lines-note"));
    going_up(ui, cx, &view.going_up);
    bf_ui_kit::gap(ui, space::SM);
    if let Some(why) = view.nothing {
        nothing(ui, cx, why, &view.tech);
        return;
    }
    let mut offers: Vec<&LineOffer> = view.offers.iter().collect();
    // One picked on the map is here even if another serves the state better.
    let picked = cx.works.lines.picked;
    if let Some(border) = picked
        && !offers.iter().any(|o| o.border == border)
    {
        offers.extend(view.all.iter().find(|o| o.border == border));
    }
    if offers.is_empty() {
        return;
    }
    bf_ui_kit::small(ui, &order_note(i18n, &offers));
    // The lines into the state chosen on the map come first.
    if let Some(s) = cx.works.state {
        offers.sort_by_key(|o| o.to != s && o.from != s);
    }
    let (first, rest) = offers.split_at(if offers.len() > FIRST + 1 {
        FIRST
    } else {
        offers.len()
    });
    // The one picked stays in view with the rest folded.
    let is_picked = |o: &&LineOffer| picked == Some(o.border);
    let first: Vec<&LineOffer> = (first.iter().copied())
        .chain(rest.iter().copied().filter(is_picked))
        .collect();
    let rest: Vec<&LineOffer> = (rest.iter().copied()).filter(|o| !is_picked(o)).collect();
    table(ui, cx, &first);
    if !rest.is_empty() {
        let n = Arg::Num(rest.len() as f64);
        let mut fold =
            figures::collapse(ui, "works.lines", &i18n.tr_args("lines-more", &[("n", n)]));
        if keys::single(ui, "works.lines.more", 'K', fold.rect) {
            fold.toggle(ui.ctx());
        }
        if fold.open {
            table(ui, cx, &rest);
        }
    }
}

/// How the offers are sorted, and how many a plant there beats.
fn order_note(i18n: &I18n, offers: &[&LineOffer]) -> String {
    let beaten = (offers.iter())
        .filter(|o| o.plant.is_some_and(|p| p < o.cost))
        .count();
    let mut note = i18n.tr("lines-order");
    if beaten > 0 {
        let args = [
            ("n", Arg::Num(beaten as f64)),
            ("of", Arg::Num(offers.len() as f64)),
        ];
        note.push(' ');
        note += &i18n.tr_args("lines-order-plant", &args);
    }
    note
}

fn nothing(ui: &mut Ui, cx: &mut TabContext<'_>, why: Nothing, tech: &str) {
    let i18n = cx.i18n;
    match why {
        Nothing::Served => {
            bf_ui_kit::muted(ui, &i18n.tr("lines-none-served"));
        }
        Nothing::NoSpare => {
            bf_ui_kit::muted(ui, &i18n.tr("lines-none-spare"));
        }
        Nothing::Unknown => {
            let tech = arg(i18n.tr(&format!("tech-{tech}")));
            let link = bf_ui_kit::link(ui, &i18n.tr_args("lines-none-tech", &[("tech", tech)]));
            *cx.open_research |=
                link.clicked() || keys::single(ui, "works.lines.tech", 'T', link.rect);
        }
    }
}

/// Room of the ✕ and of the link to the map.
const ENDS: f32 = 150.0;
/// Room of the number of the row, of the progress and of the month.
const NUMBER: f32 = 34.0;
const PROGRESS: f32 = BAR + 56.0;
const READY: f32 = 170.0;

/// The lines going up, in the form of the queue of works.
fn going_up(ui: &mut Ui, cx: &mut TabContext<'_>, rows: &[LineRow]) {
    if rows.is_empty() {
        return;
    }
    let i18n = cx.i18n;
    let width = ui.available_width();
    let name_w = (width - NUMBER - PROGRESS - READY - ENDS).max(160.0);
    // Where the name, the progress and the month begin.
    let at = [NUMBER, NUMBER + name_w, NUMBER + name_w + PROGRESS];
    let (head, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let muted = ink(ui).text_muted;
    for (key, x) in ["lines-col-line", "works-col-progress", "works-col-ready"]
        .into_iter()
        .zip(at)
    {
        let x = head.left() + x;
        cell(ui, head.top(), x, READY, &i18n.tr(key), muted, false);
    }
    for (i, row) in rows.iter().enumerate() {
        let (line, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
        if i % 2 == 0 {
            bf_ui_kit::band(ui, line);
        }
        let (top, left, tint) = (line.top(), line.left(), ink(ui).text);
        let n = (i + 1).to_string();
        cell(ui, top, left, NUMBER - space::SM, &n, muted, true);
        let ends = way(i18n, cx, row.from, row.to);
        let name = match (row.asked, row.public) {
            (true, _) => i18n.tr_args("lines-row-asked", &[("line", arg(ends))]),
            (_, false) => i18n.tr_args("lines-row-fund", &[("line", arg(ends))]),
            _ => ends,
        };
        name_cell(ui, top, left + at[0], name_w - space::SM, &name, tint);
        let bar = Rect::from_min_size(pos2(left + at[1], line.center().y - 3.0), vec2(BAR, 6.0));
        progress_bar(ui, bar, row.progress);
        let share_x = left + at[1] + BAR + space::SM;
        let share_w = PROGRESS - BAR - space::SM;
        cell(
            ui,
            top,
            share_x,
            share_w,
            &done(i18n, row.progress),
            tint,
            false,
        );
        let when = if row.stopped {
            i18n.tr("lines-stopped")
        } else {
            ready(i18n, cx.snap.date, row.weeks)
        };
        cell(ui, top, left + at[2], READY, &when, tint, false);
        response.on_hover_text(bf_ui_kit::tooltip_text(&row_tip(i18n, row)));
        cx.works.lines.found(ui, row.border, line);
        let ends = Rect::from_min_max(pos2(line.right() - ENDS, top), line.right_bottom());
        let layout = Layout::right_to_left(Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(ends).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = space::SM;
            if row.public {
                let label = i18n.tr("lines-cancel");
                let tip = format!("{label}. {}", loses(i18n, row.paid));
                let x = bf_ui_kit::close_button(ui, &label, &tip);
                let id = format!("works.lines.cancel.{n}");
                if x.clicked() || keys::item(ui, 'X', id, &n, x.rect) {
                    cx.works.lines.cancel = Some(row.border);
                }
            }
            see_on_map(ui, cx, ([row.from, row.to], row.border), line.top(), &n);
        });
        if sure(ui, i18n, &mut cx.works.lines.cancel, row.border, row.paid) {
            cx.commands.push(GameCommand::CancelLine {
                tag: cx.tag.to_owned(),
                a: row.border.0,
                b: row.border.1,
            });
        }
    }
}

/// "Saxony → Brandenburg".
fn way(i18n: &I18n, cx: &TabContext<'_>, from: u16, to: u16) -> String {
    let ends = [
        ("from", arg(state_name(i18n, cx.world, from))),
        ("to", arg(state_name(i18n, cx.world, to))),
    ];
    i18n.tr_args("lines-way", &ends)
}

/// What the line is, what it will bring and what is left of it.
fn row_tip(i18n: &I18n, row: &LineRow) -> String {
    let key = if row.public {
        "lines-tip-public"
    } else {
        "lines-tip-fund"
    };
    i18n.tr_args(
        key,
        &[
            ("class", arg(volts(&row.class))),
            ("circuits", Arg::Num(f64::from(row.circuits))),
            ("km", arg(i18n.int(row.km))),
            ("brings", arg(gwh(i18n, row.brings))),
            ("weeks", Arg::Num(row.weeks as f64)),
            ("cost", arg(money(i18n, row.cost_left))),
        ],
    )
}

/// The link to a line on the map, from a row whose top is at `top` of the screen.
fn see_on_map(
    ui: &mut Ui,
    cx: &mut TabContext<'_>,
    (states, border): ([u16; 2], Border),
    top: f32,
    n: &str,
) {
    let link = bf_ui_kit::link(ui, &cx.i18n.tr("lines-on-map"));
    if link.clicked() || keys::item(ui, 'M', format!("works.lines.map.{n}"), n, link.rect) {
        let at = top - ui.clip_rect().top();
        cx.works.lines.show = Some(Shown { states, border, at });
    }
}

/// The numbers of a column with the same digits after the comma, one where the least needs it.
fn column(i18n: &I18n, values: &[f64], from: f64) -> Vec<String> {
    let least = values.iter().copied().fold(f64::INFINITY, f64::min);
    let digits = usize::from(least < from);
    values.iter().map(|v| i18n.decimal(*v, digits)).collect()
}

/// The lines offered, and under them the button of the one picked.
fn table(ui: &mut Ui, cx: &mut TabContext<'_>, offers: &[&LineOffer]) {
    let i18n = cx.i18n;
    // The unit is in the head, and the cells are numbers alone.
    let heads = [
        ("brings", "lines-unit-power"),
        ("lack", "lines-unit-power"),
        ("cost", "lines-unit-money"),
        ("plant", "lines-unit-money"),
        ("pays", ""),
    ]
    .map(|(k, over)| {
        [
            if over.is_empty() {
                String::new()
            } else {
                i18n.tr(over)
            },
            i18n.tr(&format!("lines-col-{k}")),
            i18n.tr(&format!("lines-col-{k}-tip")),
        ]
    });
    let heads: Vec<Head<'_>> = heads
        .iter()
        .map(|[over, text, tip]| Head { over, text, tip })
        .collect();
    let of = |f: &dyn Fn(&LineOffer) -> f64, from: f64| {
        let values: Vec<f64> = offers.iter().map(|o| f(o)).collect();
        column(i18n, &values, from)
    };
    let columns = [
        of(&|o| o.brings / 1e3, 10.0),
        of(&|o| o.lack() / 1e3, 10.0),
        of(&|o| o.cost / 1e6, 100.0),
        of(&|o| o.plant.unwrap_or(0.0) / 1e6, 100.0),
        of(&|o| o.pays * 100.0, 10.0),
    ];
    let texts: Vec<([String; 5], [String; 2])> = offers
        .iter()
        .enumerate()
        .map(|(k, o)| {
            let mut row: [String; 5] = std::array::from_fn(|c| columns[c][k].clone());
            if o.plant.is_none() {
                row[3] = NONE.into();
            }
            (row, [way(i18n, cx, o.from, o.to), what(i18n, o)])
        })
        .collect();
    let cells: Vec<[Cell<'_>; 5]> = texts
        .iter()
        .map(|(t, _)| std::array::from_fn(|k| Cell::from(t[k].as_str())))
        .collect();
    let rows: Vec<CompareRow<'_>> = offers
        .iter()
        .zip(&cells)
        .zip(&texts)
        .map(|((o, cells), (_, [label, tip]))| CompareRow {
            label,
            cells,
            seal: None,
            asked: None,
            needs: None,
            picked: cx.works.lines.picked == Some(o.border),
            tip,
        })
        .collect();
    let drawn = figures::compare(ui, &heads, &rows, true);
    let mut top = None;
    for (k, rect) in drawn.rects {
        let (a, b) = offers[k].border;
        cx.works.lines.found(ui, (a, b), rect);
        let id = format!("works.lines.offer.{a}.{b}");
        let typed = keys::item(ui, 'E', id, &(k + 1).to_string(), rect);
        if drawn.pressed == Some(k) || typed {
            cx.works.lines.picked = Some((a, b));
        }
        if cx.works.lines.picked == Some((a, b)) {
            top = Some(rect.top());
        }
    }
    let Some(k) = (offers.iter()).position(|o| cx.works.lines.picked == Some(o.border)) else {
        return;
    };
    let o = offers[k];
    // The row above has the name: here is the rest of it.
    let when = ready(i18n, cx.snap.date, o.weeks);
    let detail = i18n.tr_args(
        "lines-detail",
        &[
            ("what", arg(texts[k].1[1].clone())),
            ("lost", arg(share(i18n, o.lost))),
            ("when", arg(when)),
        ],
    );
    bf_ui_kit::body(ui, &detail);
    bf_ui_kit::small(ui, &lacks(i18n, o));
    if let Some(top) = top {
        see_on_map(ui, cx, ([o.from, o.to], o.border), top, "0");
    }
    let cost = arg(money(i18n, o.cost));
    let build = Button::primary(&i18n.tr_args("lines-build", &[("cost", cost)])).show(ui);
    if build.clicked() || keys::single(ui, "works.lines.build", 'B', build.rect) {
        cx.commands.push(GameCommand::BuildLine {
            tag: cx.tag.to_owned(),
            a: o.border.0,
            b: o.border.1,
            class: o.class,
            circuits: o.circuits,
        });
        cx.works.lines.picked = None;
    }
}

/// "110 kV, 2 circuits, 180 km".
pub(super) fn what(i18n: &I18n, o: &LineOffer) -> String {
    i18n.tr_args(
        if o.reinforces {
            "lines-what-more"
        } else {
            "lines-what"
        },
        &[
            ("class", arg(volts(&o.key))),
            ("circuits", Arg::Num(f64::from(o.circuits))),
            ("km", arg(i18n.int(o.km))),
        ],
    )
}
