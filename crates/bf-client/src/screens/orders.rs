//! "New forces", the step of the Defence folder where the country orders them: the catalogue by
//! domain, the sheet of a type (how many, what it costs, what limits it, its generations) and the
//! queue, whose head stays at the foot of the page and opens over the rest.
//!
//! What a type lacks, whom it would be bought from and how far an order is come from
//! [`crate::orders_view`]; nothing here is worked out from the rules.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::Domain;
use bf_ui_kit::orders::{
    Entry, Far, Lock, Queued, Rung, catalogue_head, ladder, lock_line, notice, queued_heads,
};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::budget::pct;
use super::forces::{OrdersUi, Step, amount, arms_units, confirm_step, domain_key, unit_name};
use super::government::TabContext;
use crate::forces_view::ForcesView;
use crate::keys;
use crate::orders_view::{ArmsCap, OrderRow, Orderable, OrdersView, Progress, ThreatOrders};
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
/// The foot: the head of the queue, and the line that goes with it where there is room: its first
/// order, the rule that pays it or, with a sheet open, the button of the order.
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
    st.confirming = false;
    st.breach_confirm = false;
    st.secret_confirm = false;
}

/// To the catalogue, from outside "New forces": the sheet seen last does not come back.
pub(super) fn enter(st: &mut OrdersUi) {
    leave(st);
    st.page = super::forces::Page::Strength;
    st.step = Step::Orders;
    st.queue_open = false;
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
    let tip = if o.no_maker {
        format!("{name}\n{why}")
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
        lock,
        tip: &tip,
    }
    .show(ui);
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
    if !fold.open {
        return;
    }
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
}

// ---------------------------------------------------------------------------------------------
// The sheet of a type

/// The sheet of `o`, with the list of the types beside it where there is room.
fn beside(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView, view: &OrdersView, o: &Orderable) {
    let gap = ui.spacing().item_spacing.x;
    let rest = ui.available_width() - LIST_W - gap;
    if rest < SHEET_MIN {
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
    for (k, o) in of_domain(view, domain) {
        entry(ui, cx, o, (k, ENTRY_H[1]), true);
    }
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
    fn of(o: &Orderable, count: u32) -> Self {
        let kept = o.cap.map_or(count, |c| c.kept(count));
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
        None => amount(i18n, o.domain, f64::from(n), o.men),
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
        let asked = Asked::of(o, cx.orders.count.clamp(1, MAX_COUNT));
        let gap = ui.spacing().item_spacing.x;
        let whole = ui.available_width();
        let left = ANSWERS_W.min(whole);
        let warns = has_notices(view, o);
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
    // The old ones that take the new equipment by themselves.
    let own = f.rows.iter().filter(|r| r.unit == o.unit);
    for (r, m) in own.filter_map(|r| Some((r, r.modernizing?))) {
        bf_ui_kit::small(ui, &modernizing(i18n, r, m));
    }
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
        let n = [
            ("n", arg(i18n.decimal(m.most, 1))),
            ("count", Arg::Num(m.most)),
        ];
        let key = match r.domain {
            Domain::Sea => "orders-amount-ships",
            Domain::Air => "orders-amount-aircraft",
            _ => "orders-amount-weapons",
        };
        i18n.tr_args(key, &n)
    } else {
        amount(i18n, r.domain, m.most, each)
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

/// How many, from where, what it costs and how long it takes. The button is in the foot
/// ([`place`]).
fn answers(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, o: &Orderable, asked: &Asked) {
    let i18n = cx.i18n;
    let st = &mut *cx.orders;
    counter(ui, i18n, st, o.domain, asked.count);
    if view.colonies {
        let options = [
            (false, i18n.tr("orders-home")),
            (true, i18n.tr("orders-colonies")),
        ];
        let tips = ["1", "2"].map(|n| keys::Tip::Item('I', format!("orders.colonial.{n}"), n));
        if keys::segmented(ui, &mut st.colonial, &options, &tips) {
            st.confirming = false;
        }
    }
    let of = reach(i18n, o, asked.shown());
    let of = [("amount", arg(of))];
    let build = money_short(i18n, asked.build);
    // It moves with the market: with no buyer, the same rifles cost less.
    bf_ui_kit::stat_row_label(ui, &i18n.tr_args("orders-cost-build", &of), &build)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("orders-cost-build-tip")));
    let room = money_short(i18n, view.spare_week.max(0.0));
    bf_ui_kit::stat_row_label(ui, &i18n.tr("orders-room"), &room)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("orders-room-tip")));
    let yearly = money_short(i18n, asked.yearly);
    let label = if view.military_year > 0.0 {
        let share = asked.yearly / view.military_year;
        let share = [("share", arg(crate::text::share_text(i18n, share, 1)))];
        i18n.tr_args("orders-cost-yearly-share", &share)
    } else {
        i18n.tr("orders-cost-yearly")
    };
    let n = f64::from(asked.shown());
    let parts = [
        ("pay", arg(money_short(i18n, o.pay_year * n))),
        ("upkeep", arg(money_short(i18n, o.upkeep_year * n))),
    ];
    let parts = i18n.tr_args("orders-yearly-parts", &parts);
    bf_ui_kit::stat_row_label(ui, &label, &yearly).on_hover_text(bf_ui_kit::tooltip_text(&parts));
    let lead = lead(i18n, o);
    bf_ui_kit::stat_row(ui, &i18n.tr("orders-lead"), &lead);
    bf_ui_kit::gap(ui, space::XS);
}

/// The click that orders, in the foot under the sheet: a large order asks for a second one, with
/// what it is in short beside it.
fn place(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, o: &Orderable) {
    let i18n = cx.i18n;
    let st = &mut *cx.orders;
    let asked = Asked::of(o, st.count.clamp(1, MAX_COUNT));
    let order = GameCommand::OrderForces {
        tag: cx.tag.to_owned(),
        unit: o.unit.clone(),
        elements: asked.kept,
        colonial: view.colonies && st.colonial,
    };
    // How large it is, by what goes in.
    let large = crate::orders_view::is_large(o, asked.kept, view.military_year);
    let amount = [("amount", arg(reach(i18n, o, asked.shown())))];
    if !(st.confirming && large && asked.kept > 0) {
        let b = Button::primary(&i18n.tr_args(verb(o), &amount))
            .size(ButtonSize::Medium)
            .enabled(asked.kept > 0)
            .show(ui);
        if asked.kept > 0 && (b.clicked() || keys::single(ui, "orders.place", 'O', b.rect)) {
            if large {
                st.confirming = true;
            } else {
                cx.commands.push(order);
            }
        }
        return;
    }
    let [amount] = amount;
    let args = [
        amount,
        ("build", arg(money_short(i18n, asked.build))),
        ("yearly", arg(money_short(i18n, asked.yearly))),
    ];
    ui.horizontal(|ui| {
        let yes = Button::primary(&i18n.tr("orders-confirm-yes"))
            .size(ButtonSize::Medium)
            .show(ui);
        if yes.clicked() || keys::single(ui, "orders.yes", 'Y', yes.rect) {
            cx.commands.push(order);
            st.confirming = false;
        }
        let no = Button::ghost(&i18n.tr("orders-confirm-no"))
            .size(ButtonSize::Medium)
            .show(ui);
        if no.clicked() || keys::single(ui, "orders.no", 'N', no.rect) {
            st.confirming = false;
        }
        bf_ui_kit::warn(ui, &i18n.tr_args("orders-confirm", &args));
    });
}

/// How many elements: a step of one, ten or a hundred, or the number typed.
fn counter(ui: &mut Ui, i18n: &I18n, st: &mut OrdersUi, d: Domain, count: u32) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        bf_ui_kit::body(ui, &i18n.tr(&format!("orders-count-{}", domain_id(d))));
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
            st.confirming = false;
        }
    });
}

/// Whether [`notices`] has anything to say.
fn has_notices(view: &OrdersView, o: &Orderable) -> bool {
    o.cap.is_some() || view.spare_week <= 0.0 || !o.abroad.is_empty()
}

/// What limits or delays the order: a treaty's cap, no room in the budget, the seller.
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
    // A delay, not a mistake: the common ink.
    if view.spare_week <= 0.0 {
        notice(ui, false, |ui| {
            bf_ui_kit::small(ui, &i18n.tr("orders-no-room"));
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

/// The ladder of the type's generations: the one the order gets, the next with what it changes,
/// and the others by name. A type of one generation has none.
fn generations(ui: &mut Ui, cx: &mut TabContext<'_>, o: &Orderable) {
    let i18n = cx.i18n;
    if o.ladder.len() < 2 {
        return;
    }
    let at = (!o.no_maker).then(|| usize::from(o.generation.max(1)) - 1);
    let next = at.map_or(0, |k| k + 1);
    let name = |k: usize| generation_name(i18n, &o.unit, k as u8 + 1);
    let serving = |k: usize| {
        let n = o.ladder[k].serving;
        (n > 0.0).then(|| {
            let of = [("amount", arg(amount(i18n, o.domain, n, o.men)))];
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
            (true, _) => i18n.tr("orders-from-seller"),
            (false, true) => String::new(),
            _ => i18n.tr_args("orders-lacks", &[("techs", arg(techs(i18n, lacks)))]),
        };
        // A type that cannot be had has its links above, one for each technology.
        let tech = lacks.first().filter(|_| !sold && !o.no_maker).cloned();
        let note = serving(next).unwrap_or_default();
        (name(next), note, rows(&card(next, at)), why, tech)
    });
    let others: Vec<(String, String, bool)> = (0..o.ladder.len())
        .filter(|k| Some(*k) != at && *k != next)
        .map(|k| (name(k), serving(k).unwrap_or_default(), k > next))
        .collect();
    let others: Vec<Far<'_>> = (others.iter())
        .map(|(name, note, locked)| Far {
            name,
            note,
            locked: *locked,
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
            lock: None,
        }),
        (ahead.as_ref().zip(next_rows.as_ref())).map(|(n, rows)| Rung {
            name: &n.0,
            note: &n.1,
            rows,
            lock: (!n.3.is_empty()).then(|| Lock {
                why: &n.3,
                link: n.4.as_ref().map(|_| link.as_str()),
            }),
        }),
        &others,
    );
    if let (Some(b), Some((.., tech))) = (led, ahead)
        && (b.clicked() || keys::single(ui, "orders.next", 'R', b.rect))
    {
        *cx.open_technology = tech;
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
    let line = to_place(st, view).is_some() || !st.short;
    title + if line { LINE_H } else { 0.0 }
}

/// "Under way · 6 · 1 stalled · 1 waits for a maker": what is ordered, and in it what is stopped.
fn under_way(i18n: &I18n, view: &OrdersView) -> [String; 2] {
    let n = view.rows.len();
    let stalled = view
        .rows
        .iter()
        .filter(|r| r.waiting_weeks > 0 && !r.no_maker);
    let title = i18n.tr("orders-queue");
    let title = if n > 0 {
        format!("{title} · {n}")
    } else {
        title
    };
    let stopped = [
        ("orders-count-stalled", stalled.count()),
        (
            "orders-count-no-maker",
            view.rows.iter().filter(|r| r.no_maker).count(),
        ),
    ];
    let stopped: Vec<String> = (stopped.into_iter())
        .filter(|(_, n)| *n > 0)
        .map(|(key, n)| i18n.tr_args(key, &[("n", Arg::Num(n as f64))]))
        .collect();
    [title, stopped.join(" · ")]
}

/// The way into the queue over the forces' table.
pub fn queue_link(ui: &mut Ui, i18n: &I18n, st: &mut OrdersUi, view: &OrdersView) {
    if view.rows.is_empty() {
        return;
    }
    let [title, _] = under_way(i18n, view);
    let b = bf_ui_kit::link(ui, &format!("{title} ›"));
    if b.clicked() || keys::single(ui, "forces.queue", 'Z', b.rect) {
        st.step = Step::Orders;
        st.queue_open = true;
    }
}

fn rule(ui: &mut Ui) {
    let area = ui.available_rect_before_wrap();
    bf_ui_kit::paint_rule(ui, area, area.top());
    ui.add_space(space::XS);
}

/// What stays in sight while the page scrolls: the button of the order over a sheet, and the head
/// of the queue. In a low window the button is over the title, which then keeps its place from
/// the catalogue to the sheet and the queue.
pub fn foot(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView) {
    let i18n = cx.i18n;
    rule(ui);
    let order = to_place(cx.orders, view);
    if cx.orders.short {
        if let Some(o) = order {
            let room = egui::vec2(ui.available_width(), LINE_H - ui.spacing().item_spacing.y);
            ui.allocate_ui(room, |ui| {
                ui.set_min_height(room.y);
                place(ui, cx, view, o);
            });
        }
        if !cx.orders.strip_scrolls {
            under_way_line(ui, cx, view);
        }
        return;
    }
    under_way_line(ui, cx, view);
    if let Some(o) = order {
        place(ui, cx, view, o);
    } else if cx.orders.queue_open {
        bf_ui_kit::small_in(ui, &i18n.tr("orders-rule"), 2);
    } else if let Some(r) = view.rows.first() {
        row(ui, cx, view, r);
    } else {
        bf_ui_kit::muted(ui, &i18n.tr("orders-none"));
    }
}

/// The head of the queue: how many are under way, what stopped, and what opens it.
fn under_way_line(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView) {
    let i18n = cx.i18n;
    let open = cx.orders.queue_open;
    ui.horizontal(|ui| {
        let [title, stopped] = under_way(i18n, view);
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
        }
        if !stopped.is_empty() {
            bf_ui_kit::warn_link(ui, &stopped);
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
                cx.orders.threat_open = true;
            }
        });
    });
}

/// Every order, in the order they are paid, and the government's own purchases under them.
fn queue(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView) {
    let i18n = cx.i18n;
    if view.rows.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("orders-none"));
    } else {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let heads = [
                "orders-col-type",
                "orders-col-order",
                "orders-col-progress",
                "orders-col-expected",
            ];
            let heads = heads.map(|k| i18n.tr(k));
            queued_heads(ui, [&heads[0], &heads[1], &heads[2], &heads[3]]);
            for r in &view.rows {
                row(ui, cx, view, r);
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
        return (i18n.tr_args("orders-waiting", &n), true);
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

/// An order of the queue and, once its cancel is pressed, what cancelling does and the click
/// that does it.
fn row(ui: &mut Ui, cx: &mut TabContext<'_>, view: &OrdersView, r: &OrderRow) {
    let i18n = cx.i18n;
    let st = &mut *cx.orders;
    let several = (view.orderable.iter()).any(|o| o.unit == r.unit && o.ladder.len() > 1);
    let mut name = unit_name(i18n, &r.unit);
    // The generation is settled the first week the queue is gone through.
    if let Some(g) = r.generation.filter(|_| several) {
        name = format!("{name} · {}", ordinal(i18n, g));
    }
    let mut origin = Vec::new();
    if r.colonial {
        origin.push(i18n.tr("orders-colonial"));
    }
    if !r.abroad.is_empty() {
        origin.push(i18n.tr("orders-bought"));
    }
    let men = (view.orderable.iter().find(|o| o.unit == r.unit)).map_or(0, |o| o.men);
    let (how_far, alarm) = progress(i18n, r);
    let expected = match r.weeks.and(r.expected).filter(|_| !r.no_maker) {
        Some(month) => month_year(i18n, month),
        None if view.spare_week <= 0.0 && !r.no_maker => i18n.tr("orders-no-forecast-short"),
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
    let sought = st.sought.as_ref().is_some_and(|(k, _)| *k == r.index);
    let shown = Queued {
        troop: &r.unit,
        name: &name,
        origin: &origin.join(" · "),
        order: &amount(i18n, r.domain, r.ordered, men),
        progress: &how_far,
        alarm,
        expected: &expected,
        cancel: &i18n.tr("orders-cancel"),
        cancel_on: st.cancel != Some(r.index),
        picked: sought,
        tip: &tip.join("\n"),
    }
    .show(ui);
    if let Some((_, scroll)) = st.sought.as_mut().filter(|_| sought)
        && std::mem::take(scroll)
    {
        ui.scroll_to_rect(shown.row.rect, Some(egui::Align::Center));
    }
    let id = format!("orders.cancel.{}", r.index);
    let key = (r.index + 1).to_string();
    if shown.cancel.clicked() || keys::item(ui, 'C', id, &key, shown.cancel.rect) {
        st.cancel = Some(r.index);
        // The foot has no room for what cancelling does.
        st.queue_open = true;
    }
    if st.cancel != Some(r.index) || !st.queue_open {
        return;
    }
    notice(ui, true, |ui| {
        bf_ui_kit::small(ui, &i18n.tr("orders-cancel-explain"));
        ui.horizontal(|ui| {
            let yes = Button::danger(&i18n.tr("orders-cancel-yes"))
                .size(ButtonSize::Small)
                .show(ui);
            if yes.clicked() || keys::single(ui, "orders.cancel.yes", 'Y', yes.rect) {
                cx.commands.push(GameCommand::CancelOrder {
                    tag: cx.tag.to_owned(),
                    index: r.index,
                });
                st.cancel = None;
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
