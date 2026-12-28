//! The power lines in Government → Works (`lines_view`, switch `power_lines`): those going up, a row
//! each as in the queue above them, and those that would bring power to a state that lacks it, best
//! return first, against a power plant built there. Design rules: A2 for the progress, A10 for the
//! lines against the plant, B1 to B3 and B6 for the words, C4 for the length of the list.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_ui_kit::figures::{self, Cell, CompareRow, Head, NONE};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize, ink};
use egui::{Align, Layout, Rect, Response, Sense, Ui, pos2, vec2};
use laplace_schelling::calendar::Date;

use super::government::TabContext;
use super::works::{BAR, Columns, ROW, cell, name_cell, progress_bar, ready, share, state_name};
use crate::keys;
use crate::lines_view::{Border, LineOffer, LineRow, LinesView, Nothing};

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
    /// Only the lines that cost less than a plant at the other end are listed.
    cheaper: bool,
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

    /// [`Self::found`] for a line offered, whose row is `rect`: with what is said over the offers
    /// and under the row, from `top` to `bottom`, or as much of it as leaves the row in sight.
    fn found_offer(&mut self, ui: &Ui, border: Border, rect: Rect, [top, bottom]: [f32; 2]) {
        let Some((_, at)) = self.find.filter(|f| f.0 == border) else {
            return;
        };
        let room = ui.clip_rect().height();
        // The heads of the table stay at the top and would stand over the row.
        let above = match at {
            Some(at) => at.max(HEADS),
            None if bottom - top <= room => rect.top() - top,
            None => (room - (bottom - rect.top())).max(HEADS),
        };
        let from = Rect::from_min_size(rect.min - vec2(0.0, above), vec2(1.0, 1.0));
        ui.scroll_to_rect(from, Some(Align::Min));
        self.find = None;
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

/// Room for the heads of the table of offers, which stay in sight over its rows.
const HEADS: f32 = 84.0;

/// What giving a line up costs, and its second click; nothing until the first. True at the second.
fn sure(ui: &mut Ui, i18n: &I18n, waiting: &mut Option<Border>, border: Border, paid: f64) -> bool {
    if *waiting != Some(border) {
        return false;
    }
    let says = |ui: &mut Ui| {
        if paid > 0.0 {
            bf_ui_kit::warn(ui, &loses(i18n, paid));
        } else {
            bf_ui_kit::small(ui, &loses(i18n, paid));
        }
    };
    let mut sure = false;
    ui.horizontal(|ui| {
        says(ui);
        // The ink of alarm is for what is lost.
        let label = i18n.tr("lines-cancel");
        let yes = match paid > 0.0 {
            true => Button::danger(&label),
            false => Button::secondary(&label),
        };
        let yes = yes.size(ButtonSize::Small).show(ui);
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

/// What giving a line up throws away.
pub(super) fn loses(i18n: &I18n, paid: f64) -> String {
    if paid > 0.0 {
        i18n.tr_args("lines-cancel-loses", &[("paid", arg(millions(i18n, paid)))])
    } else {
        i18n.tr("lines-cancel-free")
    }
}

/// How much of a line is up. It never reads "100 %" before the last of it is.
pub(super) fn done(i18n: &I18n, progress: f64) -> String {
    share(i18n, (progress * 100.0).floor().clamp(0.0, 99.0) / 100.0)
}

/// What the line delivers and what is lacking before and after it, in one precision; `short` is
/// for the small card.
pub(super) fn delivers(i18n: &I18n, o: &LineOffer, digits: usize, short: bool) -> String {
    let [brings, lack] = [o.brings, o.lack()].map(|x| in_gwh(i18n, x, digits));
    // Of the numbers as they are read, so that the sum is right on the screen.
    let read = |mwh: f64| {
        let step = 10f64.powi(digits as i32);
        (mwh / 1000.0 * step).round() / step
    };
    let left = (read(o.lack()) - read(o.brings)).max(0.0);
    let covers = left <= 0.0;
    let args = [
        ("brings", arg(brings)),
        ("lack", arg(lack)),
        ("left", arg(i18n.decimal(left, digits))),
    ];
    let key = match (short, covers) {
        (false, false) => "lines-delivers",
        (false, true) => "lines-delivers-all",
        (true, false) => "lines-delivers-short",
        (true, true) => "lines-delivers-all-short",
    };
    i18n.tr_args(key, &args)
}

/// The two shortages of the state, each by its name: the demand unmet today, and what the
/// factories wait for.
pub(super) fn shortages(i18n: &I18n, o: &LineOffer, digits: usize) -> String {
    let [today, waiting] = [o.today, o.waiting].map(|x| in_gwh(i18n, x, digits));
    // What rounds to nothing is not told.
    let key = match (o.today >= LEAST, o.waiting >= LEAST) {
        (true, true) => "lines-lack-both",
        (true, false) => "lines-lack-unmet",
        _ => "lines-lack-waiting",
    };
    i18n.tr_args(key, &[("unmet", arg(today)), ("waiting", arg(waiting))])
}

/// Another line on its way into the same state, and whether what it will bring is out of the
/// figures already.
pub(super) fn also(i18n: &I18n, o: &LineOffer, to: String, today: Date) -> Option<String> {
    let also = o.also?;
    let key = if also.counted {
        "lines-also"
    } else {
        "lines-also-asked"
    };
    let when = arg(ready(i18n, today, also.weeks));
    Some(i18n.tr_args(key, &[("state", arg(to)), ("when", when)]))
}

/// The cost of the line beside that of plants for the same power.
pub(super) fn costs(i18n: &I18n, o: &LineOffer) -> String {
    let line = ("line", arg(millions(i18n, o.cost)));
    match o.plant {
        Some(p) => i18n.tr_args("lines-costs", &[line, ("plant", arg(millions(i18n, p)))]),
        None => i18n.tr_args("lines-costs-line", &[line]),
    }
}

/// Which of the two is the cheaper, the line or plants for the same power, and by how much; goes
/// right over the order. Nothing where there is no plant to tell it from.
pub(super) fn verdict(i18n: &I18n, o: &LineOffer, state: String) -> Option<String> {
    let over = o.over_plant().filter(|x| *x > 0.0)?;
    let times = if over > 1.0 { over } else { 1.0 / over };
    // As the table reads it: one digit after the comma under ten.
    let read = i18n.decimal(times, usize::from(times < 9.95));
    let key = if (times * 10.0).round() <= 10.0 {
        "lines-verdict-same"
    } else if over > 1.0 {
        "lines-verdict-plant"
    } else {
        "lines-verdict-line"
    };
    Some(i18n.tr_args(key, &[("state", arg(state)), ("times", arg(read))]))
}

/// The order: outlined where a plant there is the cheaper way (J16).
pub(super) fn build_button(ui: &mut Ui, i18n: &I18n, o: &LineOffer) -> Response {
    let cost = arg(millions(i18n, o.cost));
    let label = i18n.tr_args("lines-build", &[("cost", cost)]);
    if o.over_plant().is_some_and(|x| x > 1.0) {
        Button::secondary(&label).show(ui)
    } else {
        Button::primary(&label).show(ui)
    }
}

/// "US$ 1.001 mi": the scale of the table, everywhere a line is priced.
pub(super) fn millions(i18n: &I18n, dollars: f64) -> String {
    let m = dollars / 1e6;
    let value = i18n.decimal(m, usize::from(m < 100.0));
    i18n.tr_args("lines-millions", &[("value", arg(value))])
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

/// Digits after the comma that tell every figure from none: one, or two for the smallest.
fn digits(mwh: &[f64]) -> usize {
    let tiny = mwh.iter().any(|x| (LEAST..50.0).contains(x));
    if tiny { 2 } else { 1 }
}

/// The digits of one line by itself.
pub(super) fn precision(o: &LineOffer) -> usize {
    digits(&[o.brings, o.lack(), o.today, o.waiting])
}

/// In GWh; none is a bare zero.
fn in_gwh(i18n: &I18n, mwh: f64, digits: usize) -> String {
    i18n.decimal(mwh / 1000.0, if mwh < LEAST { 0 } else { digits })
}

/// Figures read together, in GWh and in one precision.
pub(super) fn gwhs<const N: usize>(i18n: &I18n, mwh: [f64; N]) -> [String; N] {
    let digits = digits(&mwh);
    mwh.map(|x| in_gwh(i18n, x, digits))
}

/// [`gwhs`] for a part and its whole, "0,0 of 3,0": none has the digits of the others.
pub(super) fn part_of(i18n: &I18n, mwh: [f64; 2]) -> [String; 2] {
    let digits = digits(&mwh);
    mwh.map(|x| i18n.decimal(x / 1000.0, digits))
}

pub(super) fn gwh(i18n: &I18n, mwh: f64) -> String {
    let [text] = gwhs(i18n, [mwh]);
    text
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
    let top = ui.cursor().top();
    against_plants(ui, cx, &offers);
    if cx.works.lines.cheaper {
        let kept = |o: &&LineOffer| cheaper(o) || picked == Some(o.border);
        offers.retain(kept);
    }
    let form = Form::of(&offers);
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
    table(ui, cx, &first, &form, top);
    if !rest.is_empty() {
        let n = Arg::Num(rest.len() as f64);
        let mut fold =
            figures::collapse(ui, "works.lines", &i18n.tr_args("lines-more", &[("n", n)]));
        if keys::single(ui, "works.lines.more", 'K', fold.rect) {
            fold.toggle(ui.ctx());
        }
        if fold.open {
            table(ui, cx, &rest, &form, top);
        }
    }
}

/// The line costs less than plants at the other end.
fn cheaper(o: &LineOffer) -> bool {
    o.over_plant().is_some_and(|x| x < 1.0)
}

/// How many of the offers cost less than plants at the other end, which leads to those alone, and
/// which column tells it.
fn against_plants(ui: &mut Ui, cx: &mut TabContext<'_>, offers: &[&LineOffer]) {
    let i18n = cx.i18n;
    let of = offers.iter().filter(|o| o.over_plant().is_some()).count();
    let n = offers.iter().filter(|o| cheaper(o)).count();
    let args = [("n", Arg::Num(n as f64)), ("of", Arg::Num(of as f64))];
    // With none, or with all of them, there is nothing to pick out.
    cx.works.lines.cheaper &= n > 0 && n < offers.len();
    if of == 0 {
        return;
    }
    if n == 0 {
        bf_ui_kit::body(ui, &i18n.tr_args("lines-plant-none", &args));
    } else {
        let some = i18n.tr_args("lines-plant-some", &args);
        let only = cx.works.lines.cheaper;
        if only || n == offers.len() {
            bf_ui_kit::body(ui, &format!("{some}."));
        }
        if n < offers.len() {
            let all = [("of", Arg::Num(offers.len() as f64))];
            let to = if only {
                i18n.tr_args("lines-plant-all", &all)
            } else {
                some
            };
            let link = bf_ui_kit::link(ui, &to);
            if link.clicked() || keys::single(ui, "works.lines.cheaper", 'P', link.rect) {
                cx.works.lines.cheaper = !only;
            }
        }
    }
    bf_ui_kit::small(ui, &i18n.tr("lines-decides"));
}

/// The digits after the comma of each column, the same in the rows shown and in those folded. Those
/// of the power go by the line ([`precision`]), as in its card on the map.
struct Form {
    money: usize,
    ratio: usize,
    pays: usize,
}

impl Form {
    fn of(offers: &[&LineOffer]) -> Self {
        let any = |f: &dyn Fn(&LineOffer) -> bool| offers.iter().any(|o| f(o));
        let small = |x: f64| x < 100e6;
        Self {
            money: usize::from(any(&|o| small(o.cost) || o.plant.is_some_and(small))),
            ratio: usize::from(any(&|o| o.over_plant().is_some_and(|x| x < 10.0))),
            pays: usize::from(any(&|o| o.pays < 0.1)),
        }
    }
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

/// The lines going up, in the columns of the queue of works.
fn going_up(ui: &mut Ui, cx: &mut TabContext<'_>, rows: &[LineRow]) {
    if rows.is_empty() {
        return;
    }
    let i18n = cx.i18n;
    let width = ui.available_width();
    let cols = Columns::new(width);
    let name_w = cols.names();
    // Where the name, the progress and the month begin.
    let at = [
        cols.num,
        cols.num + name_w,
        cols.num + name_w + cols.progress,
    ];
    let (head, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let muted = ink(ui).text_muted;
    for (key, x) in ["lines-col-line", "works-col-progress", "works-col-ready"]
        .into_iter()
        .zip(at)
    {
        let x = head.left() + x;
        cell(ui, head.top(), x, cols.ready, &i18n.tr(key), muted, false);
    }
    for (i, row) in rows.iter().enumerate() {
        let (line, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
        if i % 2 == 0 {
            bf_ui_kit::band(ui, line);
        }
        // The one the map sent here, or that went to it.
        if cx.works.lines.picked == Some(row.border) {
            bf_ui_kit::picked_row(ui, line);
        }
        let (top, left, tint) = (line.top(), line.left(), ink(ui).text);
        let n = (i + 1).to_string();
        cell(ui, top, left, cols.num - space::SM, &n, muted, true);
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
        let share_w = cols.progress - BAR - space::SM;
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
        cell(ui, top, left + at[2], cols.ready, &when, tint, false);
        response.on_hover_text(bf_ui_kit::tooltip_text(&row_tip(i18n, row)));
        cx.works.lines.found(ui, row.border, line);
        let ends = Rect::from_min_max(
            pos2(line.right() - Columns::BUTTONS, top),
            line.right_bottom(),
        );
        let layout = Layout::right_to_left(Align::Center);
        ui.scope_builder(egui::UiBuilder::new().max_rect(ends).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = space::SM;
            if row.public {
                let label = i18n.tr("lines-cancel");
                // With money paid the sentence says already what the button does.
                let tip = match row.paid > 0.0 {
                    true => loses(i18n, row.paid),
                    false => format!("{label}. {}", loses(i18n, row.paid)),
                };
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
            // Nothing that would be written "0.0" is said to be due.
            (
                "due",
                arg(if row.cost_left < 5e4 { "no" } else { "yes" }.into()),
            ),
            ("cost", arg(millions(i18n, row.cost_left))),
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

/// The lines offered, and under them the button of the one picked; `said` is the top of what is
/// said over them.
fn table(ui: &mut Ui, cx: &mut TabContext<'_>, offers: &[&LineOffer], form: &Form, said: f32) {
    let i18n = cx.i18n;
    // The unit is in the head, and the cells are numbers alone.
    let heads = [
        ("brings", "lines-unit-power"),
        ("lack", "lines-unit-power"),
        ("cost", "lines-unit-money"),
        ("plant", "lines-unit-money"),
        ("ratio", ""),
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
    let texts: Vec<([String; 6], [String; 2])> = offers
        .iter()
        .map(|o| {
            let or_none = |x: Option<String>| x.unwrap_or_else(|| NONE.into());
            let plant = o.plant.map(|p| i18n.decimal(p / 1e6, form.money));
            let ratio = o.over_plant().map(|x| i18n.decimal(x, form.ratio));
            let row = [
                i18n.decimal(o.brings / 1e3, precision(o)),
                i18n.decimal(o.lack() / 1e3, precision(o)),
                i18n.decimal(o.cost / 1e6, form.money),
                or_none(plant),
                or_none(ratio.map(|x| format!("{x}×"))),
                i18n.decimal(o.pays * 100.0, form.pays),
            ];
            (row, [way(i18n, cx, o.from, o.to), what(i18n, o)])
        })
        .collect();
    let cells: Vec<[Cell<'_>; 6]> = texts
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
    let drawn = figures::compare_together(ui, &heads, &rows, true, heads.len());
    let mut row = None;
    for (k, rect) in drawn.rects {
        let (a, b) = offers[k].border;
        let id = format!("works.lines.offer.{a}.{b}");
        let typed = keys::item(ui, 'E', id, &(k + 1).to_string(), rect);
        if drawn.pressed == Some(k) || typed {
            cx.works.lines.picked = Some((a, b));
        }
        if cx.works.lines.picked == Some((a, b)) {
            row = Some(rect);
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
    bf_ui_kit::small(ui, &delivers(i18n, o, precision(o), false));
    bf_ui_kit::noted(ui, &i18n.tr("lines-lack-tip"), |ui| {
        bf_ui_kit::small(ui, &shortages(i18n, o, precision(o)))
    });
    let to = state_name(i18n, cx.world, o.to);
    if let Some(also) = also(i18n, o, to.clone(), cx.snap.date) {
        bf_ui_kit::small(ui, &also);
    }
    if let Some(row) = row {
        see_on_map(ui, cx, ([o.from, o.to], o.border), row.top(), "0");
    }
    if let Some(verdict) = verdict(i18n, o, to) {
        bf_ui_kit::body(ui, &verdict);
    }
    let build = build_button(ui, i18n, o);
    if let Some(row) = row {
        let ends = [said, build.rect.bottom() + space::SM];
        cx.works.lines.found_offer(ui, o.border, row, ends);
    }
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
