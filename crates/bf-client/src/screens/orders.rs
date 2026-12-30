//! "New forces", the step of the Defence folder where the country orders them: the catalogue by
//! domain, the sheet of a type (how many, what it costs, what limits it, its generations) and the
//! queue, whose head stays at the foot of the page and opens over the rest.
//!
//! What a type lacks, whom it would be bought from and how far an order is come from
//! [`crate::orders_view`]; nothing here is worked out from the rules.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::Domain;
use bf_sim::war::refit::{Block, Pace};
use bf_ui_kit::figures::{Cell, CompareRow, Head, compare};
use bf_ui_kit::orders::{
    Entry, Far, Lock, Queued, Rung, catalogue_head, ladder, lock_line, notice, queued_heads,
};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::budget::pct;
use super::forces::{
    OrdersUi, Step, arms_units, confirm_step, counted, domain_key, unit_amount, unit_name,
};
use super::government::TabContext;
use crate::forces_view::{ForceRow, ForcesView, week_of};
use crate::keys;
use crate::orders_view::{
    ArmsCap, Batch, Cancel, Change, Line, OrderRow, Orderable, OrdersView, Progress, ThreatOrders,
    batches,
};
use crate::text::{country_name, money_short, month_year};

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// Most elements one order takes.
const MAX_COUNT: u32 = 200;
/// Width of the list of types beside a sheet, and the least the sheet has with it there.
const LIST_W: f32 = 230.0;
const SHEET_MIN: f32 = 470.0;
/// The most room of what the order costs, and the least of the warnings beside it.
const ANSWERS_W: f32 = 520.0;
const NOTICES_MIN: f32 = 220.0;
/// Heights of a line of the catalogue: the least, and the most when there is room.
const ENTRY_H: [f32; 2] = [26.0, 30.0];
/// The three domains side by side, and the least width of one.
const COLUMNS: [Domain; 3] = [Domain::Land, Domain::Sea, Domain::Air];
const COLUMN_MIN: f32 = 215.0;
const DOMAINS: [Domain; 4] = [Domain::Land, Domain::Sea, Domain::Air, Domain::Strategic];
/// Room left under the last line of the page, so that the fade of what scrolls never covers it.
const END: f32 = 24.0;
/// Height of the choice of where the men come from.
const FROM_H: f32 = 36.0;
/// Least height of a line of what the order costs.
const ANSWER_H: f32 = 22.0;
/// The foot: with a sheet open the button of the order, then the head of the queue and, where
/// there is room, the line that goes with it: its first order or the rule that pays it.
const TITLE_H: f32 = 38.0;
const LINE_H: f32 = 46.0;

/// The engraving at the head of a domain.
fn domain_mark(d: Domain) -> &'static str {
    match d {
        Domain::Land => "infantry",
        Domain::Sea => "anchor",
        Domain::Air => "fighter",
        Domain::Strategic => "ballistic_missile",
    }
}

fn domain_id(d: Domain) -> &'static str {
    match d {
        Domain::Land => "land",
        Domain::Sea => "sea",
        Domain::Air => "air",
        Domain::Strategic => "strategic",
    }
}

/// The place in the scroll of what is on show: the catalogue, a sheet and the queue each keep
/// their own.
pub fn part(st: &OrdersUi) -> u8 {
    match (st.queue_open, st.unit.is_some()) {
        (true, _) => 2,
        (false, true) => 1,
        (false, false) => 0,
    }
}

fn leave(st: &mut OrdersUi) {
    st.unit = None;
    st.placed = None;
    st.change_led = None;
    st.breach_confirm = false;
    st.secret_confirm = false;
}

/// To the catalogue, from outside "New forces": the sheet seen last does not come back.
pub(super) fn enter(st: &mut OrdersUi) {
    leave(st);
    st.page = super::forces::Page::Strength;
    st.step = Step::Orders;
    st.queue_open = false;
    st.from_table = false;
}

/// To the queue, from the table, which closing it comes back to.
pub(super) fn enter_queue(st: &mut OrdersUi) {
    st.step = Step::Orders;
    st.queue_open = true;
    st.from_table = true;
}

/// What was ordered of a type since its sheet was opened, a click after the other.
#[derive(Clone, Debug)]
pub struct Placed {
    unit: String,
    /// The orders, first to last.
    sent: Vec<Sent>,
    /// How many of them the view already counts.
    seen: usize,
    /// The last is being taken back: how many orders the queue had at the click.
    undoing: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
struct Sent {
    elements: u32,
    colonial: bool,
    /// The week of the click ([`week_of`]).
    week: i64,
}

impl Placed {
    fn total(&self) -> u32 {
        self.sent.iter().map(|s| s.elements).sum()
    }

    /// The last of them in the queue: the last of the type from the same place.
    fn row<'a>(&self, view: &'a OrdersView) -> Option<&'a OrderRow> {
        let last = self.sent.last()?;
        let mut rows = view.rows.iter().rev();
        rows.find(|r| r.unit == self.unit && r.colonial == last.colonial)
    }

    /// Whether the last order can still be taken back as if it had never been made: in the week
    /// of its click and before anything was paid for it.
    fn undoes(&self, view: &OrdersView, settled: bool, week: i64) -> bool {
        let last = self.sent.last().filter(|_| self.undoing.is_none());
        let Some(last) = last.filter(|s| s.week == week) else {
            return false;
        };
        let same = |r: &OrderRow| r.untouched() && r.ordered == f64::from(last.elements);
        !settled || self.row(view).is_some_and(same)
    }
}

/// Elements ordered that the view does not count yet: a treaty's cap has to.
fn coming(st: &OrdersUi) -> u32 {
    let placed = st.placed.as_ref().filter(|_| !st.settled);
    placed.map_or(0, |p| p.sent[p.seen..].iter().map(|s| s.elements).sum())
}

fn pick(st: &mut OrdersUi, unit: &str) {
    leave(st);
    st.unit = Some(unit.to_owned());
    st.count = 1;
}

fn open(st: &OrdersUi, view: &OrdersView) -> Option<usize> {
    let unit = st.unit.as_deref()?;
    view.orderable.iter().position(|o| o.unit == unit)
}

/// "1st": a generation by its order.
fn ordinal(i18n: &I18n, n: u8) -> String {
    i18n.tr_args("orders-ordinal", &[("n", Arg::Num(f64::from(n)))])
}

/// "1st · Biplane": generation `n` of a type that has more than one.
pub(super) fn generation_name(i18n: &I18n, unit: &str, n: u8) -> String {
    let name = i18n.tr(&format!("generation-{unit}-{n}"));
    format!("{} · {name}", ordinal(i18n, n))
}

/// Over the page: the way back to the table, and to the catalogue from a sheet.
pub fn head(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    let sheet = (f.orders.as_ref()).and_then(|v| Some(&v.orderable[open(cx.orders, v)?]));
    ui.horizontal(|ui| {
        super::defence_table::back(ui, cx);
        ui.add_space(space::SM);
        let title = i18n.tr("orders-new");
        let Some(o) = sheet else {
            bf_ui_kit::heading(ui, &title);
            return;
        };
        let b = bf_ui_kit::link(ui, &title);
        if b.clicked() || keys::single(ui, "orders.catalogue", 'L', b.rect) {
            leave(cx.orders);
            cx.orders.queue_open = false;
            cx.orders.from_table = false;
        }
        bf_ui_kit::muted(ui, "›");
        let mut name = unit_name(i18n, &o.unit);
        if o.ladder.len() > 1 && !o.no_maker {
            let g = generation_name(i18n, &o.unit, o.generation);
            name = format!("{name} · {g}");
        }
        bf_ui_kit::heading(ui, &name);
    });
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    let Some(view) = &f.orders else {
        bf_ui_kit::muted(ui, &i18n.tr("orders-nothing"));
        return;
    };
    if cx.orders.queue_open {
        queue(ui, cx, view);
    } else if let Some(k) = open(cx.orders, view) {
        beside(ui, cx, f, view, &view.orderable[k]);
    } else {
        catalogue(ui, cx, view);
    }
    if cx.orders.strip_scrolls {
        bf_ui_kit::gap(ui, space::MD);
        rule(ui);
        under_way_line(ui, cx, view);
    }
    ui.add_space(END);
}

// ---------------------------------------------------------------------------------------------
// The catalogue

fn techs(i18n: &I18n, keys: &[String]) -> String {
    let names: Vec<String> = keys.iter().map(|k| i18n.tr(&format!("tech-{k}"))).collect();
    names.join(", ")
}

/// Whom it is bought from: "Bought abroad: France, Italy".
fn bought(i18n: &I18n, makers: &[String]) -> String {
    let names: Vec<String> = (makers.iter().take(3))
        .map(|t| country_name(i18n, t))
        .collect();
    let more = makers.len().saturating_sub(3);
    i18n.tr_args(
        "orders-abroad",
        &[
            ("makers", arg(names.join(", "))),
            ("more", Arg::Num(more as f64)),
        ],
    )
}

/// A type in the catalogue or in the list beside a sheet (`narrow`): there the padlock and the
/// way out are enough, and what is missing is in the tip.
fn entry(
    ui: &mut Ui,
    cx: &mut TabContext<'_>,
    o: &Orderable,
    (k, height): (usize, f32),
    narrow: bool,
) {
    let i18n = cx.i18n;
    let name = unit_name(i18n, &o.unit);
    let lacks = o.ladder.first().map_or(&[][..], |r| &r.lacks_keys);
    let link = i18n.tr("orders-research");
    let why = match lacks {
        [] => i18n.tr("orders-no-maker-short"),
        _ => i18n.tr_args("orders-lacks", &[("techs", arg(techs(i18n, lacks)))]),
    };
    let lock = o.no_maker.then(|| Lock {
        why: if narrow && !lacks.is_empty() {
            ""
        } else {
            &why
        },
        link: (!lacks.is_empty()).then_some(link.as_str()),
    });
    // Told before it is picked: a treaty lets the country have none.
    let barred = o.cap.filter(|c| c.cap == 0 && !c.allowed && !o.no_maker);
    let tip = if o.no_maker {
        format!("{name}\n{why}")
    } else if let Some(c) = barred {
        let none = arg(arms_units(i18n, c.category, 0));
        let none = i18n.tr_args("orders-barred", &[("cap", none)]);
        format!("{name}\n{none}")
    } else if !o.abroad.is_empty() {
        format!("{name}\n{}", bought(i18n, &o.abroad))
    } else {
        String::new()
    };
    let shown = Entry {
        troop: &o.unit,
        name: &name,
        height,
        picked: cx.orders.unit.as_deref() == Some(o.unit.as_str()),
        abroad: !o.abroad.is_empty(),
        barred: barred.is_some(),
        lock,
        tip: &tip,
    }
    .show(ui);
    if narrow && cx.orders.unit.as_deref() == Some(&o.unit) {
        cx.orders.listed_at = Some(shown.row.rect);
    }
    let id = format!("orders.unit.{}", o.unit);
    let typed = keys::item(ui, 'U', id, &k.to_string(), shown.row.rect);
    if shown.link.is_some_and(|l| l.clicked()) {
        *cx.open_technology = lacks.first().cloned();
    } else if shown.row.clicked() || typed {
        pick(cx.orders, &o.unit);
    }
}

/// The types of a domain, each with its number in the catalogue, which its shortcut takes: those
/// that can be ordered first.
fn of_domain(view: &OrdersView, d: Domain) -> Vec<(usize, &Orderable)> {
    let all = (1..).zip(&view.orderable).filter(|(_, o)| o.domain == d);
    let (locked, mut free): (Vec<_>, Vec<_>) = all.partition(|(_, o)| o.no_maker);
    free.extend(locked);
    free
}

fn catalogue(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView) {
    let i18n = cx.i18n;
    let of = COLUMNS.map(|d| of_domain(view, d));
    let longest = of.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let room = ui.available_height() - 28.0 - ENTRY_H[1] - space::MD;
    let h = (room / longest as f32).clamp(ENTRY_H[0], ENTRY_H[1]);
    let column =
        |ui: &mut Ui, cx: &mut TabContext<'_>, d: Domain, types: &[(usize, &Orderable)]| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let unit = i18n.tr(&format!("orders-unit-{}", domain_id(d)));
            catalogue_head(ui, domain_mark(d), &i18n.tr(domain_key(d)), &unit);
            for (k, o) in types {
                entry(ui, cx, o, (*k, h), false);
            }
        };
    let spacing = ui.spacing().item_spacing.x;
    if ui.available_width() >= COLUMN_MIN * 3.0 + spacing * 2.0 {
        bf_ui_kit::columns(ui, 3, |cols| {
            for ((ui, d), types) in cols.iter_mut().zip(COLUMNS).zip(&of) {
                column(ui, cx, d, types);
            }
        });
    } else {
        for (d, types) in COLUMNS.into_iter().zip(&of) {
            column(ui, cx, d, types);
            bf_ui_kit::gap(ui, space::SM);
        }
    }
    strategic(ui, cx, view, h);
}

/// The strategic weapons, on a line of the whole width that opens: for years no one makes any.
fn strategic(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, h: f32) {
    let i18n = cx.i18n;
    let types = of_domain(view, Domain::Strategic);
    if types.is_empty() {
        return;
    }
    let locked = types.iter().filter(|(_, o)| o.no_maker).count();
    let mut title = i18n.tr(domain_key(Domain::Strategic));
    if locked > 0 {
        let n = [("n", Arg::Num(locked as f64))];
        title = format!("{title} · {}", i18n.tr_args("orders-to-research", &n));
    }
    bf_ui_kit::gap(ui, space::SM);
    let mut fold = bf_ui_kit::collapse(ui, "orders.strategic", &title);
    if keys::single(ui, "orders.strategic", 'E', fold.rect) {
        fold.toggle(ui.ctx());
    }
    // What just opened comes into sight.
    let opened = fold.open && !cx.orders.strategic_open;
    cx.orders.strategic_open = fold.open;
    if !fold.open {
        return;
    }
    let top = ui.cursor().min;
    let spacing = ui.spacing().item_spacing.x;
    let n = ((ui.available_width() + spacing) / (COLUMN_MIN * 1.4 + spacing)).floor();
    let n = (n as usize).clamp(1, 2);
    let each = types.len().div_ceil(n);
    bf_ui_kit::columns(ui, n, |cols| {
        for (ui, part) in cols.iter_mut().zip(types.chunks(each)) {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (k, o) in part {
                entry(ui, cx, o, (*k, h), false);
            }
        }
    });
    if opened {
        let end = egui::pos2(top.x, ui.cursor().top() + END);
        let all = egui::Rect::from_two_pos(top, end);
        ui.scroll_to_rect(all, Some(egui::Align::BOTTOM));
    }
}

// ---------------------------------------------------------------------------------------------
// The sheet of a type

/// The sheet of `o`, with the list of the types beside it where there is room.
fn beside(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView, view: &OrdersView, o: &Orderable) {
    let gap = ui.spacing().item_spacing.x;
    let rest = ui.available_width() - LIST_W - gap;
    // In a low window the answers come first: another type is one click away, in the catalogue.
    if rest < SHEET_MIN || cx.orders.strip_scrolls {
        sheet(ui, cx, f, view, o);
        return;
    }
    bf_ui_kit::columns_by(ui, &[LIST_W, rest], |cols| {
        list(&mut cols[0], cx, view, o.domain);
        sheet(&mut cols[1], cx, f, view, o);
    });
}

/// The other types, by domain: going to another domain opens its first type.
fn list(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, domain: Domain) {
    let i18n = cx.i18n;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::SM;
        for (k, d) in DOMAINS.into_iter().enumerate() {
            let types = of_domain(view, d);
            let Some((_, first)) = types.first() else {
                continue;
            };
            let name = i18n.tr(domain_key(d));
            if d == domain {
                bf_ui_kit::body(ui, &name);
                continue;
            }
            let b = bf_ui_kit::link(ui, &name);
            let id = format!("orders.domain.{}", domain_id(d));
            if b.clicked() || keys::item(ui, 'D', id, &(k + 1).to_string(), b.rect) {
                pick(cx.orders, &first.unit);
            }
        }
    });
    ui.add_space(space::XS);
    let types = of_domain(view, domain);
    let entries = |ui: &mut Ui, cx: &mut TabContext<'_>| {
        for (k, o) in &types {
            entry(ui, cx, o, (*k, ENTRY_H[1]), true);
        }
    };
    // It scrolls by itself where the page is lower than it, with the picked type in sight.
    let room = ui.clip_rect().height() - ENTRY_H[1] - space::MD * 2.0;
    let whole = types.len() as f32 * ENTRY_H[1];
    if whole <= room {
        entries(ui, cx);
        return;
    }
    let size = egui::vec2(ui.available_width(), room.max(ENTRY_H[1] * 2.0));
    ui.allocate_ui(size, |ui| {
        let id = ("orders-list", domain_id(domain));
        bf_ui_kit::dossier::scroll(ui, id, |ui| {
            ui.set_max_width(ui.available_width() - space::MD);
            cx.orders.listed_at = None;
            let unit = cx.orders.unit.clone();
            entries(ui, cx);
            // One picked here is under the pointer already, and does not move.
            let seen = |at: egui::Rect| {
                let view = ui.clip_rect().shrink2(egui::vec2(0.0, ENTRY_H[1]));
                view.y_range().contains(at.top()) && view.y_range().contains(at.bottom())
            };
            if cx.orders.unit == unit
                && cx.orders.listed != unit
                && let Some(at) = cx.orders.listed_at
            {
                if !seen(at) {
                    ui.scroll_to_rect(at, Some(egui::Align::Center));
                }
                cx.orders.listed = unit;
            }
        });
    });
}

/// What the order is worth once a treaty's cap cut it.
struct Asked {
    count: u32,
    /// Elements that go in.
    kept: u32,
    build: f64,
    yearly: f64,
}

impl Asked {
    /// `coming`: what was ordered and the view does not count yet ([`coming`]).
    fn of(o: &Orderable, count: u32, coming: u32) -> Self {
        let kept = o.cap.map_or(count, |mut c| {
            c.ordered += i64::from(coming) * c.per_element.max(1);
            c.kept(count)
        });
        // With nothing going in, the cost is that of what was asked.
        let n = f64::from(if kept == 0 { count } else { kept });
        Self {
            count,
            kept,
            build: o.build_cost * n,
            yearly: o.yearly_cost() * n,
        }
    }

    fn shown(&self) -> u32 {
        if self.kept == 0 {
            self.count
        } else {
            self.kept
        }
    }
}

/// `n` elements in what the type is counted in: that of the treaty where one caps it.
fn reach(i18n: &I18n, o: &Orderable, n: u32) -> String {
    match &o.cap {
        Some(c) => arms_units(i18n, c.category, i64::from(n) * c.per_element.max(1)),
        None => unit_amount(i18n, &o.unit, o.domain, f64::from(n), o.men),
    }
}

/// The verb of an order, by how the type is had.
fn verb(o: &Orderable) -> &'static str {
    match o.domain {
        _ if !o.abroad.is_empty() => "orders-do-buy",
        Domain::Land => "orders-do-raise",
        Domain::Sea => "orders-do-build",
        Domain::Air | Domain::Strategic => "orders-do-make",
    }
}

/// The weeks until it serves: on land, those to raise it and those of its training.
fn lead(i18n: &I18n, o: &Orderable) -> String {
    let weeks = ("weeks", arg(o.weeks.to_string()));
    match o.training_weeks {
        Some(t) => {
            let training = ("training", arg(t.to_string()));
            i18n.tr_args("orders-lead-land", &[weeks, training])
        }
        None => i18n.tr_args("orders-lead-build", &[weeks]),
    }
}

fn sheet(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView, view: &OrdersView, o: &Orderable) {
    let i18n = cx.i18n;
    if o.no_maker {
        locked(ui, cx, o);
    } else {
        let asked = Asked::of(o, cx.orders.count.clamp(1, MAX_COUNT), coming(cx.orders));
        let gap = ui.spacing().item_spacing.x;
        let whole = ui.available_width();
        let left = ANSWERS_W.min(whole);
        counter(ui, i18n, cx.orders, view, o, asked.count);
        let warns = has_notices(o);
        if warns && whole - gap - NOTICES_MIN >= SHEET_MIN * 0.72 {
            let right = (whole - gap - left).max(NOTICES_MIN);
            bf_ui_kit::columns_by(ui, &[whole - gap - right, right], |cols| {
                answers(&mut cols[0], cx, view, o, &asked);
                notices(&mut cols[1], cx, view, o, &asked);
            });
        } else {
            ui.scope(|ui| {
                ui.set_max_width(left);
                answers(ui, cx, view, o, &asked);
                bf_ui_kit::gap(ui, space::SM);
                notices(ui, cx, view, o, &asked);
            });
        }
    }
    bf_ui_kit::gap(ui, space::MD);
    generations(ui, cx, o);
    if let Some(change) = &o.change {
        bf_ui_kit::gap(ui, space::MD);
        choose(ui, cx, o, change);
    }
    // The old ones that take the new equipment by themselves.
    for r in modernized(&f.rows, &o.unit) {
        if let Some(m) = r.modernizing {
            bf_ui_kit::small(ui, &modernizing(i18n, &r, m));
        }
    }
}

/// The rows of `unit` that move by themselves to a newer generation, those of the metropole and
/// of the colonies as one: it is the same exchange.
fn modernized(rows: &[ForceRow], unit: &str) -> Vec<ForceRow> {
    let mut out: Vec<ForceRow> = Vec::new();
    for r in rows.iter().filter(|r| r.unit == unit) {
        let Some(m) = r.modernizing else {
            continue;
        };
        let same = |x: &&mut ForceRow| {
            x.generation == r.generation && x.modernizing.is_some_and(|y| y.to == m.to)
        };
        match out.iter_mut().find(same) {
            Some(x) => {
                x.elements += r.elements;
                x.men += r.men;
                if let Some(y) = &mut x.modernizing {
                    y.most += m.most;
                }
            }
            None => out.push(r.clone()),
        }
    }
    out
}

/// "Up to 1,200 men a year pass to the 2nd…".
pub(super) fn modernizing(
    i18n: &I18n,
    r: &crate::forces_view::ForceRow,
    m: crate::forces_view::Modernizing,
) -> String {
    let each = if r.elements > 0.0 {
        (r.men as f64 / r.elements).round() as u32
    } else {
        0
    };
    // A tenth of a few ships is no whole ship.
    let most = if r.domain != Domain::Land && m.most < 10.0 {
        counted(i18n, &r.unit, r.domain, i18n.decimal(m.most, 1), m.most)
    } else {
        unit_amount(i18n, &r.unit, r.domain, m.most, each)
    };
    let from = ordinal(i18n, r.generation);
    let to = ordinal(i18n, m.to);
    let args = [("most", arg(most)), ("from", arg(from)), ("to", arg(to))];
    i18n.tr_args("orders-modernizing", &args)
}

/// A type that cannot be ordered: why, and the way to what is missing.
fn locked(ui: &mut Ui, cx: &mut TabContext<'_>, o: &Orderable) {
    let i18n = cx.i18n;
    let key = if o.unknown {
        "orders-unknown"
    } else {
        "orders-no-maker"
    };
    let clicked = notice(ui, false, |ui| {
        bf_ui_kit::body(ui, &i18n.tr(key));
        let lacks = o.ladder.first().map_or(&[][..], |r| &r.lacks_keys);
        let mut clicked = None;
        // Each missing technology with its own way out.
        for (k, tech) in lacks.iter().enumerate() {
            let why = i18n.tr_args(
                "orders-lacks",
                &[("techs", arg(i18n.tr(&format!("tech-{tech}"))))],
            );
            let link = i18n.tr("orders-research");
            let lock = Lock {
                why: &why,
                link: Some(&link),
            };
            if let Some(b) = lock_line(ui, lock) {
                let id = format!("orders.lacks.{k}");
                if b.clicked() || keys::item(ui, 'R', id, &(k + 1).to_string(), b.rect) {
                    clicked = Some(tech.clone());
                }
            }
        }
        clicked
    });
    if clicked.is_some() {
        *cx.open_technology = clicked;
    }
}

/// What it costs, what is left to pay it and how long it takes. How many is over it
/// ([`counter`]), and the button is in the foot ([`place`]).
fn answers(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, o: &Orderable, asked: &Asked) {
    let i18n = cx.i18n;
    ui.spacing_mut().interact_size.y = ANSWER_H;
    ui.spacing_mut().item_spacing.y = space::XS;
    let of = ("amount", arg(reach(i18n, o, asked.shown())));
    let build = money_short(i18n, asked.build);
    // It moves with the market: with no buyer, the same rifles cost less.
    let label = i18n.tr_args("orders-cost-build", std::slice::from_ref(&of));
    bf_ui_kit::stat_row_label(ui, &label, &build)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("orders-cost-build-tip")));
    let room = money_short(i18n, view.spare_week.max(0.0));
    // A delay, not a mistake: said with the number, in the common ink.
    let (room, tip) = if view.spare_week > 0.0 {
        (room, "orders-room-tip")
    } else {
        let wait = i18n.tr_args("orders-room-none", &[("room", arg(room))]);
        (wait, "orders-no-room")
    };
    bf_ui_kit::stat_row_label(ui, &i18n.tr("orders-room"), &room)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(tip)));
    let yearly = money_short(i18n, asked.yearly);
    let mut label = i18n.tr("orders-cost-yearly");
    // Cut by a treaty: of how many, as the initial cost says it.
    if asked.kept < asked.count {
        label = i18n.tr_args("orders-cost-yearly-of", &[of]);
    } else if view.military_year > 0.0 {
        let share = asked.yearly / view.military_year;
        let args = [
            ("yearly", arg(label)),
            ("share", arg(crate::text::share_text(i18n, share, 1))),
        ];
        label = i18n.tr_args("orders-cost-yearly-share", &args);
    }
    let n = f64::from(asked.shown());
    let parts = [
        ("pay", arg(money_short(i18n, o.pay_year * n))),
        ("upkeep", arg(money_short(i18n, o.upkeep_year * n))),
    ];
    let parts = i18n.tr_args("orders-yearly-parts", &parts);
    bf_ui_kit::stat_row_label(ui, &label, &yearly).on_hover_text(bf_ui_kit::tooltip_text(&parts));
    let lead = lead(i18n, o);
    bf_ui_kit::stat_row(ui, &i18n.tr("orders-lead"), &lead);
}

/// The click that orders, in the foot under the sheet. The button keeps its place and each click
/// is one more order; beside it, what was ordered since the sheet was opened.
fn place(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, o: &Orderable) {
    let i18n = cx.i18n;
    let asked = {
        let st = &mut *cx.orders;
        if let Some(p) = st.placed.as_mut().filter(|_| st.settled) {
            // Still in the queue when its week turned before the click arrived.
            if p.undoing.take().is_some_and(|had| view.queue < had) {
                p.sent.pop();
            }
            p.seen = p.sent.len();
        }
        st.placed.take_if(|p| p.sent.is_empty());
        Asked::of(o, st.count.clamp(1, MAX_COUNT), coming(st))
    };
    let amount = reach(i18n, o, asked.shown());
    let says = i18n.tr_args(verb(o), &[("amount", arg(amount.clone()))]);
    let on = asked.kept > 0;
    let b = Button::primary(&says)
        .size(ButtonSize::Medium)
        .enabled(on)
        .show(ui);
    if cx.orders.placed.is_some() {
        placed(ui, cx, view, o);
    } else if cx.orders.strip_scrolls {
        // A low window may cut the page above: the cost and the time stay with the button.
        beside_button(ui, |ui| {
            let lead = ("lead", arg(lead(i18n, o)));
            let order = [("amount", arg(amount)), lead];
            bf_ui_kit::body(ui, &i18n.tr_args("orders-confirm", &order));
            let cost = [
                ("build", arg(money_short(i18n, asked.build))),
                ("yearly", arg(money_short(i18n, asked.yearly))),
            ];
            bf_ui_kit::small(ui, &i18n.tr_args("orders-confirm-cost", &cost));
        });
    }
    if on && (b.clicked() || keys::single(ui, "orders.place", 'O', b.rect)) {
        let st = &mut *cx.orders;
        let colonial = view.colonies && st.colonial;
        cx.commands.push(GameCommand::OrderForces {
            tag: cx.tag.to_owned(),
            unit: o.unit.clone(),
            elements: asked.kept,
            colonial,
        });
        let p = st.placed.get_or_insert_with(|| Placed {
            unit: o.unit.clone(),
            sent: Vec::new(),
            seen: 0,
            undoing: None,
        });
        // One more before the view shows the other gone: taken as gone.
        if p.undoing.take().is_some() {
            p.sent.pop();
        }
        p.sent.push(Sent {
            elements: asked.kept,
            colonial,
            week: week_of(cx.snap.date),
        });
        // Until the next frame knows it is on its way.
        st.settled = false;
    }
}

/// Two lines beside the button of the order.
fn beside_button(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// Beside the button: how much was ordered since the sheet was opened and when the last of it is
/// delivered, the way to it in the queue and, until its week turns, the way back.
fn placed(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, o: &Orderable) {
    let i18n = cx.i18n;
    let Some(p) = cx.orders.placed.as_ref() else {
        return;
    };
    let settled = cx.orders.settled;
    let row = p.row(view).filter(|_| settled);
    let when = if view.spare_week <= 0.0 {
        i18n.tr("orders-sent-waits")
    } else {
        let weeks = || crate::orders_view::weeks_after(cx.snap.date, o.weeks);
        let month = row.and_then(|r| r.expected).unwrap_or_else(weeks);
        let month = [("month", arg(month_year(i18n, month)))];
        let key = match o.domain {
            Domain::Land => "orders-sent-month-land",
            _ => "orders-sent-month",
        };
        i18n.tr_args(key, &month)
    };
    let args = [
        ("amount", arg(reach(i18n, o, p.total()))),
        ("when", arg(when)),
    ];
    let said = i18n.tr_args("orders-sent", &args);
    let undoes = p.undoes(view, settled, week_of(cx.snap.date));
    let undoes = (p.sent.last().copied()).filter(|_| undoes);
    let id = row.map(|r| r.id);
    let line = row.map(Line::of);
    beside_button(ui, |ui| {
        bf_ui_kit::body(ui, &said);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            let see = bf_ui_kit::link(ui, &i18n.tr("orders-sent-see"));
            if see.clicked() || keys::single(ui, "orders.sent", 'Y', see.rect) {
                cx.orders.queue_open = true;
                cx.orders.from_table = false;
                cx.orders.sought = line.map(|l| (l, true));
            }
            let Some(last) = undoes else {
                return;
            };
            ui.add_space(space::SM);
            let undo = bf_ui_kit::link(ui, &i18n.tr("orders-undo"));
            let of = [("amount", arg(reach(i18n, o, last.elements)))];
            let tip = i18n.tr_args("orders-undo-tip", &of);
            let undo = undo.on_hover_text(bf_ui_kit::tooltip_text(&tip));
            let pressed = undo.clicked() || keys::single(ui, "orders.undo", 'N', undo.rect);
            // Its number is known once the view shows it.
            if let (true, Some(id)) = (pressed, id) {
                let gone = Cancel::of(cx.tag, &view.rows, &[id]);
                let st = &mut *cx.orders;
                st.cancelled.push(gone);
                st.settled = false;
                if let Some(p) = &mut st.placed {
                    p.undoing = Some(view.queue);
                }
            }
        });
    });
}

/// What one of a type is called over the number of them.
fn count_label(i18n: &I18n, o: &Orderable) -> String {
    match (o.domain, o.unit.as_str()) {
        // Its name is that of a service, not of what is ordered.
        (_, "escort" | "coastal" | "mine_warfare" | "transport" | "missile_defense") => {
            i18n.tr(&format!("orders-count-{}", o.unit))
        }
        (Domain::Sea | Domain::Strategic, _) | (_, "helicopter" | "drone") => {
            unit_name(i18n, &o.unit)
        }
        (Domain::Land, _) => i18n.tr("orders-count-land"),
        (Domain::Air, _) => i18n.tr("orders-count-air"),
    }
}

/// How many elements, a step of one, ten or a hundred or the number typed, and from where, on
/// the same line where it fits.
fn counter(
    ui: &mut Ui,
    i18n: &I18n,
    st: &mut OrdersUi,
    view: &OrdersView,
    o: &Orderable,
    count: u32,
) {
    let options = [
        (false, i18n.tr("orders-home")),
        (true, i18n.tr("orders-colonies")),
    ];
    let font = bf_ui_kit::theme::sans_medium(bf_ui_kit::tokens::size::LABEL);
    let across = |ui: &Ui, text: &str| {
        let text = text.to_owned();
        let tint = egui::Color32::PLACEHOLDER;
        ui.fonts_mut(|f| f.layout_no_wrap(text, font.clone(), tint).size().x)
    };
    let asks: f32 = (options.iter())
        .map(|(_, t)| across(ui, t) + space::LG * 2.0 + space::XS)
        .sum::<f32>()
        + space::LG;
    let from = |ui: &mut Ui, st: &mut OrdersUi| {
        let tips = ["1", "2"].map(|n| keys::Tip::Item('I', format!("orders.colonial.{n}"), n));
        keys::segmented(ui, &mut st.colonial, &options, &tips);
    };
    // The line starts as tall as its tallest, for all in it to sit on one centre.
    let was = ui.spacing().interact_size.y;
    if view.colonies {
        ui.spacing_mut().interact_size.y = FROM_H;
    }
    let beside = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().interact_size.y = was;
            how_many(ui, i18n, st, o, count);
            let fits = view.colonies && ui.available_size_before_wrap().x >= asks;
            if fits {
                ui.add_space(space::MD);
                from(ui, st);
            }
            fits
        })
        .inner;
    ui.spacing_mut().interact_size.y = was;
    if view.colonies && !beside {
        from(ui, st);
    }
}

/// The steps and the number of [`counter`].
fn how_many(ui: &mut Ui, i18n: &I18n, st: &mut OrdersUi, o: &Orderable, count: u32) {
    ui.spacing_mut().item_spacing.x = space::XS;
    bf_ui_kit::body(ui, &count_label(i18n, o));
    let mut to = None;
    let mut jump = |ui: &mut Ui, by: i64, k: usize| {
        let label = format!("{}{}", if by < 0 { '−' } else { '+' }, by.abs());
        let next = (i64::from(count) + by).clamp(1, i64::from(MAX_COUNT)) as u32;
        let on = next != count;
        let b = Button::secondary(&label)
            .size(ButtonSize::Small)
            .enabled(on)
            .show(ui);
        let id = format!("orders.count.{k}");
        if on && (b.clicked() || keys::item(ui, 'Q', id, &k.to_string(), b.rect)) {
            to = Some(next);
        }
    };
    jump(ui, -100, 3);
    jump(ui, -10, 4);
    let step = super::gov_ui::stepper_typed(
        ui,
        &count.to_string(),
        super::gov_ui::STEP_VALUE_W,
        &i18n.tr("orders-count-tip"),
        count > 1,
        count < MAX_COUNT,
        super::gov_ui::StepTips {
            family: 'Q',
            id: "orders.count",
            row: 0,
        },
        super::gov_ui::typed_int(i18n, count.into(), 1, MAX_COUNT.into()),
    );
    jump(ui, 10, 5);
    jump(ui, 100, 6);
    let step = super::gov_ui::step_to(step, count as i32, 1, 1.0, 1, MAX_COUNT as i32);
    if let Some(to) = step.map(|x| x as u32).or(to) {
        st.count = to;
    }
}

/// Whether [`notices`] has anything to say.
fn has_notices(o: &Orderable) -> bool {
    o.cap.is_some() || !o.abroad.is_empty()
}

/// What limits the order: a treaty's cap, the seller. No room in the budget is with the number.
fn notices(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, o: &Orderable, asked: &Asked) {
    let i18n = cx.i18n;
    ui.spacing_mut().item_spacing.y = space::SM;
    // AL1–AL3: a treaty cap by type on it.
    if let Some(cap) = &o.cap {
        let cut = asked.kept < asked.count;
        notice(ui, cut, |ui| {
            ui.spacing_mut().item_spacing.y = space::XS;
            arms_cap(ui, cx, cap, asked);
            // AL10: where the secret breach is made.
            if let (true, Some(s), Some(a)) = (cap.allowed, cap.secret, view.abroad.as_ref()) {
                super::forces::where_lines(ui, i18n, &s, a, cx.orders, cx.tag, cx.commands);
            }
        });
    }
    if !o.abroad.is_empty() {
        notice(ui, false, |ui| {
            bf_ui_kit::small(ui, &bought(i18n, &o.abroad));
        });
    }
}

/// A treaty cap by type on the type being ordered (AL1–AL3): how many go in, the cap and what the
/// country has, in the treaty's unit, and the way to the agreement. An order past it is cut to
/// it, unless the player confirms, in two steps, that the country goes past it
/// (`AllowArmsBreach`, a restore point first).
fn arms_cap(ui: &mut Ui, cx: &mut TabContext<'_>, cap: &ArmsCap, asked: &Asked) {
    let i18n = cx.i18n;
    let cut = asked.kept < asked.count;
    if cut {
        let args = [
            ("kept", Arg::Num(f64::from(asked.kept))),
            ("asked", Arg::Num(f64::from(asked.count))),
        ];
        bf_ui_kit::warn(ui, &i18n.tr_args("orders-arms-cut", &args));
    }
    let units = |n: i64| arg(arms_units(i18n, cap.category, n));
    let args = [
        ("cap", units(cap.cap)),
        ("held", units(cap.held + cap.ordered)),
    ];
    bf_ui_kit::small(ui, &i18n.tr_args("orders-arms-cap", &args));
    let lines = cx.snap.agreements.as_deref().map(|a| &a.in_force);
    let line = lines.and_then(|l| l.iter().find(|a| Some(a.id) == cap.agreement));
    if let Some(a) = line {
        let name = format!("{} ›", super::agreements::name(i18n, a));
        let b = bf_ui_kit::link(ui, &name);
        if b.clicked() || keys::single(ui, "orders.arms.agreement", 'G', b.rect) {
            *cx.open_agreement = Some(a.id);
        }
    }
    if cap.allowed {
        match &cap.secret {
            Some(s) => super::forces::secret_lines(ui, i18n, s),
            None => {
                bf_ui_kit::small(ui, &i18n.tr("orders-arms-allowed"));
            }
        }
        return;
    }
    if !cut {
        return;
    }
    let st = &mut *cx.orders;
    let tag = cx.tag.to_owned();
    let category = cap.category;
    if st.breach_confirm {
        let id = "orders.arms.breach";
        let keys = ["orders-arms-breach-explain", "orders-arms-breach-yes"];
        if let Some(sure) = confirm_step(ui, i18n, keys[0], keys[1], id) {
            st.breach_confirm = false;
            if sure {
                (cx.commands).push(GameCommand::AllowArmsBreach { tag, category });
            }
        }
    } else if st.secret_confirm {
        // AL5: in secret, no public breach until the evidence is found.
        let id = "orders.arms.secret";
        let keys = ["orders-arms-secret-explain", "orders-arms-secret-yes"];
        if let Some(sure) = confirm_step(ui, i18n, keys[0], keys[1], id) {
            st.secret_confirm = false;
            if sure {
                (cx.commands).push(GameCommand::ConcealArmsBreach { tag, category });
            }
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            let b = Button::ghost(&i18n.tr("orders-arms-breach"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::single(ui, "orders.arms.breach", 'P', b.rect) {
                st.breach_confirm = true;
            }
            if cap.secret_offered {
                let s = Button::ghost(&i18n.tr("orders-arms-secret"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if s.clicked() || keys::single(ui, "orders.arms.secret", 'S', s.rect) {
                    st.secret_confirm = true;
                }
            }
        });
    }
}

/// The way from the older ones in service to their change ([`choose`]): its words and the
/// generation, from 0, the one an order gets. `None` where nothing is left to change to it.
fn to_change(i18n: &I18n, o: &Orderable) -> Option<(String, u8)> {
    let c = o.change.as_ref().filter(|_| !o.no_maker)?;
    let to = o.generation.max(1) - 1;
    let brings = c.brings(Some(to), Pace::Normal)?;
    if brings.done {
        return None;
    }
    let under_way = (c.ruled || c.asked)
        && c.pace != Pace::Hold
        && (c.brings(c.generation, c.pace)).is_some_and(|b| b.target == Some(to));
    let key = match (under_way, o.domain) {
        (true, _) => "orders-change-see",
        (false, Domain::Land) => "orders-change-to",
        (false, _) => "orders-change-replace",
    };
    let of = [("generation", arg(ordinal(i18n, to + 1)))];
    Some((i18n.tr_args(key, &of), to))
}

/// The ladder of the type's generations: the one the order gets, the next with what it changes,
/// and the others by name. A type of one generation has none.
fn generations(ui: &mut Ui, cx: &mut TabContext<'_>, o: &Orderable) {
    let i18n = cx.i18n;
    if o.ladder.len() < 2 {
        return;
    }
    let at = (!o.no_maker).then(|| usize::from(o.generation.max(1)) - 1);
    let next = at.map_or(0, |k| k + 1);
    // Beside the change of those in service, the ladder says it is the order's.
    if at.is_some() && o.change.is_some() {
        bf_ui_kit::caption(ui, &i18n.tr("orders-ladder-order"));
    }
    let name = |k: usize| generation_name(i18n, &o.unit, k as u8 + 1);
    let serving = |k: usize| {
        let n = o.ladder[k].serving;
        (n > 0.0).then(|| {
            let of = [(
                "amount",
                arg(unit_amount(i18n, &o.unit, o.domain, n, o.men)),
            )];
            i18n.tr_args("orders-serving", &of)
        })
    };
    let join = |parts: [Option<String>; 2]| {
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        parts.join(" · ")
    };
    let labels = [
        i18n.tr(&format!("orders-rung-build-{}", domain_id(o.domain))),
        i18n.tr("orders-rung-yearly"),
        i18n.tr("orders-rung-training"),
    ];
    let weeks = |n: i64| i18n.tr_args("orders-weeks", &[("weeks", arg(n.to_string()))]);
    let card = |k: usize, from: Option<usize>| {
        let r = &o.ladder[k];
        let base = from.map(|k| &o.ladder[k]);
        // Beside the one before it, what changes, with its sign.
        let money = |x: f64, was: Option<f64>| match was {
            Some(was) => signed(i18n, x - was, |d| money_short(i18n, d)),
            None => money_short(i18n, x),
        };
        let mut out = vec![
            money(r.build_cost, base.map(|b| b.build_cost)),
            money(r.yearly_cost, base.map(|b| b.yearly_cost)),
        ];
        if let Some(t) = r.training_weeks {
            let was = base.and_then(|b| b.training_weeks);
            out.push(match was {
                Some(was) => signed(i18n, f64::from(t) - f64::from(was), |d| weeks(d as i64)),
                None => weeks(i64::from(t)),
            });
        }
        out
    };
    let rows = |values: &[String]| -> Vec<(String, String)> {
        let pairs = labels.iter().cloned().zip(values.iter().cloned());
        pairs.collect()
    };
    fn refs(rows: &[(String, String)]) -> Vec<(&str, &str)> {
        rows.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
    }
    let here = at.map(|k| {
        let note = join([Some(i18n.tr("orders-comes-in")), serving(k)]);
        (name(k), note, rows(&card(k, None)))
    });
    let ahead = (next < o.ladder.len()).then(|| {
        let lacks = &o.ladder[next].lacks_keys;
        // Bought abroad, the next one comes from the seller: nothing to research for it.
        let sold = !o.abroad.is_empty();
        let why = match (sold, lacks.is_empty()) {
            // Said over the ladder already, with the way out.
            _ if o.no_maker => String::new(),
            (true, _) => i18n.tr("orders-from-seller"),
            (false, true) => String::new(),
            _ => i18n.tr_args("orders-lacks", &[("techs", arg(techs(i18n, lacks)))]),
        };
        let tech = lacks.first().filter(|_| !sold && !o.no_maker).cloned();
        let note = serving(next).unwrap_or_default();
        // What no country makes has no price yet.
        let costs = if o.unknown {
            Vec::new()
        } else {
            rows(&card(next, at))
        };
        (name(next), note, costs, why, tech)
    });
    let others: Vec<(String, String, bool)> = (0..o.ladder.len())
        .filter(|k| Some(*k) != at && *k != next)
        .map(|k| (name(k), serving(k).unwrap_or_default(), k > next))
        .collect();
    let change = to_change(i18n, o);
    // Under the last of the older ones in service: the change is of them all.
    let older = (others.iter()).rposition(|(_, note, ahead)| !ahead && !note.is_empty());
    let others: Vec<Far<'_>> = (others.iter().enumerate())
        .map(|(k, (name, note, locked))| Far {
            name,
            note,
            locked: *locked,
            link: (change.as_ref())
                .filter(|_| older == Some(k))
                .map(|(words, _)| words.as_str()),
        })
        .collect();
    let here_rows = here.as_ref().map(|h| refs(&h.2));
    let next_rows = ahead.as_ref().map(|n| refs(&n.2));
    let link = i18n.tr("orders-research");
    let led = ladder(
        ui,
        here.as_ref().zip(here_rows.as_ref()).map(|(h, rows)| Rung {
            name: &h.0,
            note: &h.1,
            rows,
            ..Rung::default()
        }),
        (ahead.as_ref().zip(next_rows.as_ref())).map(|(n, rows)| Rung {
            name: &n.0,
            note: &n.1,
            rows,
            lock: (!n.3.is_empty()).then(|| Lock {
                why: &n.3,
                link: n.4.as_ref().map(|_| link.as_str()),
            }),
            locked: o.no_maker,
        }),
        &others,
    );
    if let (Some((_, b)), Some((_, to))) = (led.far, change)
        && (b.clicked() || keys::single(ui, "orders.to-change", 'W', b.rect))
    {
        cx.orders.change_led = Some((to, true));
    }
    if let (Some(b), Some((.., tech))) = (led.lock, ahead)
        && (b.clicked() || keys::single(ui, "orders.next", 'R', b.rect))
    {
        *cx.open_technology = tech;
    }
}

/// The generation as a method of production: always the newest or one of them, by one click, with
/// what is left to change, when the last one is ready and what it costs; then the pace and what
/// stops it. What was clicked shows as chosen before the simulation takes it.
fn choose(ui: &mut Ui, cx: &mut TabContext<'_>, o: &Orderable, c: &Change) {
    let i18n = cx.i18n;
    let land = o.domain == Domain::Land;
    let asked = (cx.orders.changing.as_ref())
        .filter(|(unit, ..)| !cx.orders.settled && *unit == o.unit)
        .map(|(_, generation, pace)| (*generation, *pace));
    let (now, pace) = asked.unwrap_or((c.generation, c.pace));
    let ruled = c.ruled || asked.is_some();
    let how = if land { "land" } else { "built" };
    let top = ui.cursor().min;
    let whole = ui.available_width();
    bf_ui_kit::noted(ui, &i18n.tr(&format!("orders-change-tip-{how}")), |ui| {
        bf_ui_kit::caption(ui, &i18n.tr(&format!("orders-change-{how}")))
    });
    let amount = |n: f64| unit_amount(i18n, &o.unit, o.domain, n, o.men);
    let place = usize::from(pace == Pace::Fast);
    let labels: Vec<String> = (c.ways.iter())
        .map(|w| match w.generation {
            Some(g) if o.ladder.len() > 1 => generation_name(i18n, &o.unit, g + 1),
            Some(_) => i18n.tr("orders-change-only"),
            None => match w.brings.and_then(|b| b[place].target) {
                Some(g) if o.ladder.len() > 1 => {
                    let of = [("generation", arg(ordinal(i18n, g + 1)))];
                    i18n.tr_args("orders-change-newest-now", &of)
                }
                _ => i18n.tr("orders-change-newest"),
            },
        })
        .collect();
    let texts: Vec<[String; 3]> = (c.ways.iter())
        .map(|w| {
            let Some(b) = w.brings.map(|b| b[place]) else {
                return Default::default();
            };
            let ready = match (b.done, b.ready) {
                (true, _) => i18n.tr("orders-change-done"),
                (false, Some(date)) => month_year(i18n, date),
                (false, None) => i18n.tr("orders-change-never"),
            };
            [amount(b.left), ready, money_short(i18n, b.cost)]
        })
        .collect();
    let cells: Vec<Vec<Cell<'_>>> = (texts.iter())
        .map(|t| t.iter().map(|t| Cell::from(t.as_str())).collect())
        .collect();
    let lacks = |w: &crate::orders_view::Way| {
        let g = w.generation.filter(|_| w.brings.is_none())?;
        o.ladder.get(usize::from(g)).map(|r| &r.lacks_keys)
    };
    let needs: Vec<Option<String>> = (c.ways.iter())
        .map(|w| {
            let techs = arg(techs(i18n, lacks(w)?));
            Some(i18n.tr_args("orders-lacks", &[("techs", techs)]))
        })
        .collect();
    let rows: Vec<CompareRow<'_>> = (0..c.ways.len())
        .map(|k| CompareRow {
            label: &labels[k],
            cells: &cells[k],
            seal: None,
            asked: None,
            needs: needs[k].as_deref(),
            picked: ruled && c.ways[k].generation == now && c.ways[k].brings.is_some(),
            tip: "",
        })
        .collect();
    let heads = ["left", "ready", "cost"].map(|h| {
        let tip = i18n.tr(&format!("orders-change-{h}-tip"));
        (i18n.tr(&format!("orders-change-{h}")), tip)
    });
    let heads = (heads.each_ref()).map(|(text, tip)| Head {
        over: "",
        text,
        tip,
    });
    let mut pick = None;
    // On hold with that generation chosen already, what is left to set is the pace.
    let resume = pace == Pace::Hold
        && ruled
        && cx
            .orders
            .change_led
            .is_some_and(|(to, _)| (c.brings(now, pace)).is_some_and(|b| b.target == Some(to)));
    let table = compare(ui, &heads, &rows, true);
    for (k, rect) in table.rects {
        let way = &c.ways[k];
        if let Some((to, seek)) = &mut cx.orders.change_led
            && !resume
            && way.generation == Some(*to)
        {
            // The title and the row led to, clear of the fade at the top of the page.
            if std::mem::take(seek) {
                let from = egui::pos2(top.x, top.y - END);
                let all = egui::Rect::from_min_max(from, egui::pos2(top.x + whole, rect.bottom()));
                ui.scroll_to_rect(all, Some(egui::Align::TOP));
            }
            let ring = egui::Stroke::new(2.0, bf_ui_kit::ink(ui).accent);
            (ui.painter()).rect_stroke(rect, 2.0, ring, egui::StrokeKind::Inside);
        }
        if way.brings.is_none() {
            continue;
        }
        let key = k.to_string();
        let typed = keys::item(ui, 'X', format!("orders.change.{key}"), &key, rect);
        if (table.pressed == Some(k) || typed) && !(ruled && way.generation == now) {
            // Chosen while on hold: it is to go on.
            let pace = if pace == Pace::Hold {
                Pace::Normal
            } else {
                pace
            };
            pick = Some((way.generation, pace));
        }
    }
    if let Some(techs) = table.link.and_then(|k| lacks(&c.ways[k])) {
        *cx.open_technology = techs.first().cloned();
    }
    bf_ui_kit::gap(ui, space::SM);
    let paces = [Pace::Normal, Pace::Fast, Pace::Hold];
    let name = |p: Pace| match p {
        Pace::Normal => "normal",
        Pace::Fast => "fast",
        Pace::Hold => "hold",
    };
    let options = paces.map(|p| (p, i18n.tr(&format!("orders-change-pace-{}", name(p)))));
    let tips = ["1", "2", "3"].map(|n| keys::Tip::Item('J', format!("orders.change.pace.{n}"), n));
    let mut wanted = pace;
    let drawn = ui.scope(|ui| keys::segmented(ui, &mut wanted, &options, &tips));
    if drawn.inner {
        pick = Some((now, wanted));
    }
    if let Some((_, seek)) = cx.orders.change_led.as_mut().filter(|_| resume) {
        // Clear of the fade at the foot of the page.
        let rect = drawn.response.rect;
        if std::mem::take(seek) {
            let foot = egui::vec2(0.0, 2.0 * END);
            let all = egui::Rect::from_min_max(rect.min, rect.max + foot);
            ui.scroll_to_rect(all, Some(egui::Align::BOTTOM));
        }
        let ring = egui::Stroke::new(2.0, bf_ui_kit::ink(ui).accent);
        let around = rect.expand(2.0);
        (ui.painter()).rect_stroke(around, 2.0, ring, egui::StrokeKind::Inside);
    }
    // What the pace in force does, by the numbers of the choice in force.
    let brings = c.brings(now, pace).filter(|b| b.left > 0.0 && ruled);
    let line = match (pace, brings) {
        (Pace::Hold, _) => Some(i18n.tr("orders-change-held")),
        (_, Some(b)) if land => {
            let of = [
                ("class", arg(amount(b.class))),
                ("together", arg(amount(b.together))),
            ];
            Some(i18n.tr_args("orders-change-classes", &of))
        }
        (Pace::Fast, Some(b)) => {
            let of = [("class", arg(amount(b.class)))];
            Some(i18n.tr_args("orders-change-january", &of))
        }
        (Pace::Normal, Some(_)) => Some(i18n.tr("orders-change-by-age")),
        _ => None,
    };
    if let Some(line) = line {
        bf_ui_kit::small(ui, &line);
    }
    if c.moving > 0.0 {
        let of = [("amount", arg(amount(c.moving)))];
        bf_ui_kit::small(ui, &i18n.tr_args("orders-change-moving", &of));
    }
    let stops = match c.blocked {
        _ if asked.is_some() || c.asked => Some("orders-change-sent"),
        _ if !ruled => Some("orders-change-none"),
        Some(Block::Mobilized) => Some("orders-change-mobilized"),
        Some(Block::CannotEquip) => Some("orders-change-cannot-equip"),
        Some(Block::TreatyCap) => Some("orders-change-treaty-cap"),
        Some(Block::Composition) => Some("orders-change-composition"),
        Some(Block::Money) => Some("orders-change-money"),
        Some(Block::Held) | None => None,
    };
    if let Some(key) = stops {
        bf_ui_kit::gap(ui, space::SM);
        notice(ui, false, |ui| bf_ui_kit::body(ui, &i18n.tr(key)));
    }
    if let Some((generation, pace)) = pick {
        cx.commands.push(GameCommand::SetGeneration {
            tag: cx.tag.to_owned(),
            unit: o.unit.clone(),
            generation,
            pace,
        });
        cx.orders.change_led = None;
        cx.orders.changing = Some((o.unit.clone(), generation, pace));
        cx.orders.settled = false;
    }
}

/// A difference with its sign, or that there is none.
fn signed(i18n: &I18n, d: f64, write: impl Fn(f64) -> String) -> String {
    let text = write(d.abs());
    if text == write(0.0) {
        return i18n.tr("orders-rung-same");
    }
    let sign = if d < 0.0 { "−" } else { "+" };
    format!("{sign}{text}")
}

// ---------------------------------------------------------------------------------------------
// The queue

/// The type whose sheet is open and that can be ordered: its button is in the foot.
fn to_place<'a>(st: &OrdersUi, view: &'a OrdersView) -> Option<&'a Orderable> {
    let k = open(st, view).filter(|_| !st.queue_open)?;
    view.orderable.get(k).filter(|o| !o.no_maker)
}

/// How much of the page the foot keeps. In the lowest window its title scrolls with the page, and
/// only the button of an order stays.
pub fn foot_height(f: &ForcesView, st: &OrdersUi) -> f32 {
    let Some(view) = &f.orders else {
        return 0.0;
    };
    let title = if st.strip_scrolls { 0.0 } else { TITLE_H };
    let button = to_place(st, view).map_or(0.0, |_| LINE_H);
    title + button + if st.short { 0.0 } else { LINE_H }
}

/// "Under way · 6", and what is stopped in it: the orders that wait for the budget, which is a
/// delay, and those no one can make, which is an alarm. Empty where there is none.
fn under_way(i18n: &I18n, view: &OrdersView) -> [String; 3] {
    let n = view.rows.len();
    let title = i18n.tr("orders-queue");
    let title = if n > 0 {
        format!("{title} · {n}")
    } else {
        title
    };
    let said = |key: &str, stopped: &dyn Fn(&&OrderRow) -> bool| {
        let n = view.rows.iter().filter(stopped).count();
        let n = (n > 0).then(|| i18n.tr_args(key, &[("n", Arg::Num(n as f64))]));
        n.unwrap_or_default()
    };
    let stalled = said("orders-count-stalled", &|r| {
        r.waiting_weeks > 0 && !r.no_maker
    });
    let no_maker = said("orders-count-no-maker", &|r| r.no_maker);
    [title, stalled, no_maker]
}

/// The way into the queue over the forces' table.
pub fn queue_link(ui: &mut Ui, i18n: &I18n, st: &mut OrdersUi, view: &OrdersView) {
    if view.rows.is_empty() {
        return;
    }
    let [title, ..] = under_way(i18n, view);
    let b = bf_ui_kit::link(ui, &format!("{title} ›"));
    if b.clicked() || keys::single(ui, "forces.queue", 'Z', b.rect) {
        enter_queue(st);
    }
}

fn rule(ui: &mut Ui) {
    let area = ui.available_rect_before_wrap();
    bf_ui_kit::paint_rule(ui, area, area.top());
    ui.add_space(space::XS);
}

/// What stays in sight while the page scrolls: over a sheet the button of the order, always over
/// the rule and the head of the queue, which keeps its place from the catalogue to the sheet.
pub fn foot(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView) {
    let i18n = cx.i18n;
    if let Some(o) = to_place(cx.orders, view) {
        if cx.orders.strip_scrolls {
            rule(ui);
        }
        let room = egui::vec2(ui.available_width(), LINE_H - ui.spacing().item_spacing.y);
        // On the centre of a line of one height, whatever is beside it: the button never moves.
        let line = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(room, line, |ui| {
            ui.set_min_height(room.y);
            place(ui, cx, view, o);
        });
    }
    if cx.orders.strip_scrolls {
        return;
    }
    rule(ui);
    under_way_line(ui, cx, view);
    if cx.orders.short {
        return;
    }
    if cx.orders.queue_open {
        bf_ui_kit::small_in(ui, &i18n.tr("orders-rule"), 2);
    } else if let Some(b) = batches(&view.rows).first() {
        row(ui, cx, view, b, false);
    } else {
        bf_ui_kit::muted(ui, &i18n.tr("orders-none"));
    }
}

/// The head of the queue: how many are under way, what stopped, and what opens it.
fn under_way_line(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView) {
    let i18n = cx.i18n;
    let open = cx.orders.queue_open;
    follow(cx.orders, view);
    ui.horizontal(|ui| {
        let [title, stalled, no_maker] = under_way(i18n, view);
        bf_ui_kit::heading(ui, &title)
            .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("orders-rule")));
        // Beside the title in either state, before what may change in length.
        let key = if open {
            "orders-queue-close"
        } else {
            "orders-queue-open"
        };
        let b = bf_ui_kit::link(ui, &i18n.tr(key));
        if b.clicked() || keys::single(ui, "orders.queue", 'V', b.rect) {
            cx.orders.queue_open = !open;
            cx.orders.sought = None;
            // Back to where the queue was opened from.
            if std::mem::take(&mut cx.orders.from_table) && open {
                cx.orders.step = Step::Table;
            }
        }
        if !stalled.is_empty() {
            bf_ui_kit::body(ui, &stalled);
        }
        if !no_maker.is_empty() && bf_ui_kit::warn_link(ui, &no_maker).clicked() {
            cx.orders.queue_open = true;
        }
        let Some(t) = view.threat.as_ref().filter(|_| !open) else {
            return;
        };
        let state = if t.mobilized && t.on {
            "orders-threat-suspended"
        } else if t.on {
            "orders-threat-on"
        } else {
            "orders-threat-off"
        };
        let line = format!("{}: {} ›", i18n.tr("orders-threat"), i18n.tr(state));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let b = bf_ui_kit::link(ui, &line);
            if b.clicked() || keys::single(ui, "orders.threat.open", 'H', b.rect) {
                cx.orders.queue_open = true;
                cx.orders.from_table = false;
                cx.orders.threat_open = true;
            }
        });
    });
}

/// What was said of an order closes when it leaves the queue.
fn follow(st: &mut OrdersUi, view: &OrdersView) {
    st.cancel = st.cancel.take().and_then(|l| l.still(&view.rows));
    st.sought = (st.sought.take()).and_then(|(l, scroll)| Some((l.still(&view.rows)?, scroll)));
}

/// Every order, in the order they are paid, and the government's own purchases under them.
fn queue(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView) {
    let i18n = cx.i18n;
    follow(cx.orders, view);
    if view.rows.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("orders-none"));
    } else {
        // With no order dated, the head of the column says it once.
        let undated = view.spare_week <= 0.0 && view.rows.iter().all(|r| dated(r).is_none());
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let heads = [
                "orders-col-type",
                "orders-col-order",
                "orders-col-progress",
                if undated {
                    "orders-col-undated"
                } else {
                    "orders-col-expected"
                },
            ];
            let heads = heads.map(|k| i18n.tr(k));
            queued_heads(ui, [&heads[0], &heads[1], &heads[2], &heads[3]]);
            for b in &batches(&view.rows) {
                row(ui, cx, view, b, undated);
            }
        });
    }
    bf_ui_kit::gap(ui, space::MD);
    if !super::defence_folder::orders(ui, cx, view.threat.as_ref())
        && let Some(t) = &view.threat
    {
        let open = &mut cx.orders.threat_open;
        threat(ui, i18n, t, open, cx.tag, cx.commands);
    }
}

/// How far an order is, or what stops it, and whether that is an alarm.
fn progress(i18n: &I18n, r: &OrderRow) -> (String, bool) {
    if r.no_maker {
        return (i18n.tr("orders-waits-maker"), true);
    }
    if r.waiting_weeks > 0 {
        let n = [("n", Arg::Num(f64::from(r.waiting_weeks)))];
        // A delay, not a mistake.
        return (i18n.tr_args("orders-waiting", &n), false);
    }
    let whole = |x: f64| arg(i18n.decimal(x, 0));
    let mut args = vec![("done", whole(r.delivered)), ("ordered", whole(r.ordered))];
    let key = match r.progress {
        Progress::Raising { .. } => "orders-reported",
        Progress::Building { built } => {
            args.push(("share", arg(pct(i18n, built * 100.0, 0))));
            "orders-delivered"
        }
    };
    (i18n.tr_args(key, &args), false)
}

/// The month an order is delivered, where it has one.
fn dated(r: &OrderRow) -> Option<(i32, u8)> {
    r.weeks.and(r.expected).filter(|_| !r.no_maker)
}

/// What cancelling does, by what the simulation does with each kind: only on land do men report
/// before the delivery; a ship or an aircraft takes its crew when it is delivered.
fn cancelling(d: Domain) -> &'static str {
    match d {
        Domain::Land => "orders-cancel-land",
        Domain::Sea => "orders-cancel-sea",
        Domain::Air | Domain::Strategic => "orders-cancel-air",
    }
}

/// An order of the queue, or equal ones in a row, and, once its cancel is pressed, what
/// cancelling does and the click that does it. `undated`: the head of the column says that none
/// has a month.
fn row(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, batch: &Batch, undated: bool) {
    let i18n = cx.i18n;
    let r = &batch.row;
    let orders = batch.ids.len();
    let many = [("n", Arg::Num(orders as f64))];
    let st = &mut *cx.orders;
    let several = (view.orderable.iter()).any(|o| o.unit == r.unit && o.ladder.len() > 1);
    let mut name = unit_name(i18n, &r.unit);
    // The generation is settled the first week the queue is gone through.
    if let Some(g) = r.generation.filter(|_| several) {
        name = format!("{name} · {}", ordinal(i18n, g));
    }
    let mut origin = Vec::new();
    if orders > 1 {
        origin.push(i18n.tr_args("orders-together", &many));
    }
    if r.colonial {
        origin.push(i18n.tr("orders-colonial"));
    }
    if !r.abroad.is_empty() {
        origin.push(i18n.tr("orders-bought"));
    }
    let men = (view.orderable.iter().find(|o| o.unit == r.unit)).map_or(0, |o| o.men);
    let (how_far, alarm) = progress(i18n, r);
    let expected = match dated(r) {
        Some(month) => month_year(i18n, month),
        None if view.spare_week <= 0.0 && !r.no_maker && !undated => {
            i18n.tr("orders-no-forecast-short")
        }
        None => "—".into(),
    };
    let mut tip = Vec::new();
    if r.no_maker {
        tip.push(i18n.tr("orders-no-maker"));
    } else if r.waiting_weeks > 0 {
        tip.push(i18n.tr(if view.at_war {
            "orders-waiting-war"
        } else {
            "orders-waiting-why"
        }));
    } else if matches!(r.progress, Progress::Raising { .. }) {
        tip.push(i18n.tr("orders-raising"));
    }
    if !r.abroad.is_empty() {
        tip.push(bought(i18n, &r.abroad));
    }
    let sought = (st.sought.as_ref()).is_some_and(|(l, _)| batch.ids.contains(&l.id()));
    let cancelled = |st: &OrdersUi| st.cancel.as_ref().is_some_and(|l| l.id() == r.id);
    let shown = Queued {
        troop: &r.unit,
        name: &name,
        origin: &origin.join(" · "),
        order: &unit_amount(i18n, &r.unit, r.domain, r.ordered, men),
        progress: &how_far,
        alarm,
        expected: &expected,
        cancel: &i18n.tr("orders-cancel"),
        cancel_on: !cancelled(st),
        picked: sought,
        tip: &tip.join("\n"),
    }
    .show(ui);
    if let Some((_, scroll)) = st.sought.as_mut().filter(|_| sought)
        && std::mem::take(scroll)
    {
        ui.scroll_to_rect(shown.row.rect, Some(egui::Align::Center));
    }
    let id = format!("orders.cancel.{}", r.id);
    let key = (r.index + 1).to_string();
    if shown.cancel.clicked() || keys::item(ui, 'C', id, &key, shown.cancel.rect) {
        // The order itself, not the sum of the equal ones: `follow` looks for it in the queue.
        st.cancel = (view.rows.iter().find(|x| x.id == r.id)).map(Line::of);
        // The foot has no room for what cancelling does.
        st.queue_open = true;
    }
    if !cancelled(st) || !st.queue_open {
        return;
    }
    notice(ui, true, |ui| {
        bf_ui_kit::small(ui, &i18n.tr(cancelling(r.domain)));
        ui.horizontal(|ui| {
            // While a command is on its way the queue may be another.
            let on = st.settled;
            let all = match orders {
                1 => i18n.tr("orders-cancel-yes"),
                _ => i18n.tr_args("orders-cancel-all", &many),
            };
            let yes = Button::danger(&all)
                .size(ButtonSize::Small)
                .enabled(on)
                .show(ui);
            let mut gone: &[u32] = &[];
            if on && (yes.clicked() || keys::single(ui, "orders.cancel.yes", 'Y', yes.rect)) {
                gone = &batch.ids;
            }
            if orders > 1 {
                let last = Button::secondary(&i18n.tr("orders-cancel-last"))
                    .size(ButtonSize::Small)
                    .enabled(on)
                    .show(ui);
                if on && (last.clicked() || keys::single(ui, "orders.cancel.last", 'U', last.rect))
                {
                    gone = &batch.ids[orders - 1..];
                }
            }
            if !gone.is_empty() {
                let gone = Cancel::of(cx.tag, &view.rows, gone);
                st.cancelled.push(gone);
                st.cancel = None;
                // What was ordered on this visit is no longer what the sheet said.
                st.placed = None;
            }
            let no = Button::ghost(&i18n.tr("orders-keep"))
                .size(ButtonSize::Small)
                .show(ui);
            if no.clicked() || keys::single(ui, "orders.cancel.no", 'N', no.rect) {
                st.cancel = None;
            }
        });
    });
}

/// IU2: the orders by the threat, a lever of the government (off at first): what it orders this
/// January at the threat ratio, under a line that opens, and the switch on the line itself.
fn threat(
    ui: &mut Ui,
    i18n: &I18n,
    t: &ThreatOrders,
    open: &mut bool,
    tag: &str,
    commands: &mut Vec<GameCommand>,
) {
    let state = i18n.tr(if t.on {
        "orders-threat-on"
    } else {
        "orders-threat-off"
    });
    let line = format!("{} · {state}", i18n.tr("orders-threat"));
    let b = ui
        .horizontal(|ui| {
            let size = egui::Vec2::splat(space::MD);
            let (at, turn) = ui.allocate_exact_size(size, egui::Sense::click());
            super::defence_table::arrow(ui, at.center(), *open);
            if bf_ui_kit::link(ui, &line).clicked() || turn.clicked() {
                *open = !*open;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut on = t.on;
                let b = bf_ui_kit::toggle(ui, &mut on);
                let said = i18n.tr(if t.on {
                    "orders-threat-stop"
                } else {
                    "orders-threat-start"
                });
                b.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, t.on, &said)
                });
                b.on_hover_text(bf_ui_kit::tooltip_text(&said))
            })
            .inner
        })
        .inner;
    if *open {
        bf_ui_kit::small(ui, &super::forces::threat_detail(i18n, t, t.on));
    }
    if t.mobilized {
        bf_ui_kit::small(ui, &i18n.tr("orders-threat-mobilized"));
    }
    if b.clicked() || keys::single(ui, "orders.threat", 'H', b.rect) {
        commands.push(GameCommand::SetThreatOrders {
            tag: tag.to_owned(),
            on: !t.on,
        });
    }
    bf_ui_kit::gap(ui, space::SM);
}
