//! Government tab: the armed forces. What is under arms by unit type, with its equipment and
//! training, the reserve and what it costs each week; the orders of new forces, and disbanding
//! some of a type, with what goes back to the depot shown before the confirming click.
//! Mobilizing is a decision of the journal's agendas, with a confirmation step; with the levels of
//! mobilization (`mobilization_levels`) it is here, and the agendas lead to it.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::Domain;
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize, ink};
use egui::Ui;

use super::budget::{WEEKS, of_gdp, pct};
use super::defence_strip::{self, Spot};
use super::defence_table;
use super::government::TabContext;
use crate::forces_view::{ForcesView, GoodLine};
use crate::keys;
use crate::text::{country_name, money_short, month_year};

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

pub(super) fn domain_key(d: Domain) -> &'static str {
    match d {
        Domain::Land => "forces-domain-land",
        Domain::Sea => "forces-domain-sea",
        Domain::Air => "forces-domain-air",
        Domain::Strategic => "forces-domain-strategic",
    }
}

/// The folder's pages, in the order of their tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The forces by type, disbanding them and the orders of new ones.
    #[default]
    Strength,
    /// The men: the army in peace, the reserve, their pay and the mobilization.
    People,
    /// The goods: what the state buys for the forces, the depot and the ammunition.
    Supplies,
    /// The army's generation, its school, the 1925 standard and the composition.
    Doctrine,
    Nuclear,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::Strength,
        Page::People,
        Page::Supplies,
        Page::Doctrine,
        Page::Nuclear,
    ];

    pub(super) fn label_key(self) -> &'static str {
        match self {
            Page::Strength => "defence-page-strength",
            Page::People => "defence-page-people",
            Page::Supplies => "defence-page-supplies",
            Page::Doctrine => "defence-page-doctrine",
            Page::Nuclear => "defence-page-nuclear",
        }
    }
}

/// What the first page shows: the table, or a step it leads to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Table,
    Disband,
    /// The queue of orders and the order to make.
    Orders,
}

/// The least height under the tabs with the gauges fixed over the page.
const STRIP_ROOM: f32 = 350.0;

fn open_page_id() -> egui::Id {
    egui::Id::unique("forces.page.open")
}

/// The next time the folder shows, it opens on `page`: where a link of another window leads.
pub fn open_page(ctx: &egui::Context, page: Page) {
    ctx.data_mut(|d| d.insert_temp(open_page_id(), (page, Step::Table, false)));
}

/// [`open_page`] on the nuclear programme from the technology tree, with the way back to it.
pub fn open_programme_from_research(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(open_page_id(), (Page::Nuclear, Step::Table, true)));
}

/// [`open_page`] on the orders of forces.
pub fn open_orders(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(open_page_id(), (Page::Strength, Step::Orders, false)));
}

/// What stays while a page scrolls: when the forces were read and the tabs.
pub fn head(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    if let Some((page, step, back)) =
        ui.data_mut(|d| d.remove_temp::<(Page, Step, bool)>(open_page_id()))
    {
        cx.orders.page = page;
        cx.orders.step = step;
        cx.orders.from_research = back;
    }
    let Some(f) = cx.snap.forces.as_deref() else {
        return;
    };
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = space::XS;
    Signs::read(cx.snap, cx.tag).show(ui, i18n, called_up(i18n, f));
    bf_ui_kit::gap(ui, space::XS);
    // A tab with nothing to hold goes, and whoever was sent there lands on the first.
    let pages: Vec<Page> = Page::ALL
        .into_iter()
        .filter(|p| *p != Page::Nuclear || f.programme.is_some() || f.umbrella.is_some())
        .collect();
    if !pages.contains(&cx.orders.page) {
        cx.orders.page = Page::Strength;
    }
    let options: Vec<_> = pages
        .into_iter()
        .map(|p| (p, i18n.tr(p.label_key())))
        .collect();
    let numbers = ["1", "2", "3", "4", "5"];
    let tips = numbers.map(|n| keys::Tip::Item('T', format!("forces.page.{n}"), n));
    keys::page_tabs(ui, &mut cx.orders.page, &options, &tips);
    cx.orders.from_research &= cx.orders.page == Page::Nuclear;
    bf_ui_kit::gap(ui, space::XS);
    // The gauges stay in sight where the lines under them still have room.
    cx.orders.strip_scrolls = ui.available_height() < STRIP_ROOM;
    if !cx.orders.strip_scrolls {
        defence_strip::show(ui, cx, f);
        bf_ui_kit::gap(ui, space::XS);
        strength_head(ui, cx, f);
    }
    ui.spacing_mut().item_spacing.y = spacing;
}

/// What weighs for arms in the government. Each is `None` before it is read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    /// Political weight of the armed forces, per mille.
    pub clout: Option<u16>,
    /// Support for revisionism, per mille.
    pub revisionism: Option<u16>,
    /// Military share of the state's purchases, per mille, where the government fixed it.
    pub goods: Option<f64>,
}

impl Signs {
    pub fn read(snap: &crate::sim::Snapshot, tag: &str) -> Self {
        let laws = crate::laws_view::Catalogue::shared()
            .and_then(|c| c.country(tag, snap.laws.as_deref()));
        let view = snap.government.as_deref();
        let purchases = view.and_then(|v| v.purchases.as_ref());
        Self {
            clout: laws.as_ref().and_then(|l| l.military_clout()),
            revisionism: laws.as_ref().and_then(|l| l.revisionism()),
            goods: purchases.and_then(|p| p.military.fixed),
        }
    }

    /// The signs in a line, after how far the call-up is.
    fn show(self, ui: &mut Ui, i18n: &I18n, called_up: Option<String>) {
        let signs = [
            ("defence-signs-clout", self.clout.map(f64::from)),
            ("defence-signs-revision", self.revisionism.map(f64::from)),
            ("defence-signs-goods", self.goods),
        ]
        .into_iter()
        .filter_map(|(key, per_mille)| {
            let share = arg(crate::text::pct_read(i18n, per_mille? / 10.0));
            Some(i18n.tr_args(key, &[("share", share)]))
        });
        let text: Vec<String> = called_up.into_iter().chain(signs).collect();
        if !text.is_empty() {
            bf_ui_kit::small(ui, &text.join(" · "))
                .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("defence-signs-tip")));
        }
    }
}

/// What the country calls the ministry of its armed forces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ministry {
    Defence,
}

impl Ministry {
    /// By the signs of the government. The limit that would make it the Ministry of War is still
    /// to be set: until then every country has the Defence.
    pub fn of(_signs: &Signs) -> Self {
        Ministry::Defence
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Ministry::Defence => "defence-ministry",
        }
    }
}

/// The reservists who have reported and those a call-up can still take, once the reserve is
/// called.
fn called_up(i18n: &I18n, f: &ForcesView) -> Option<String> {
    let args = [
        ("reported", arg(i18n.int(f.called_up))),
        ("callable", arg(i18n.int(defence_strip::callable(f)))),
    ];
    let key = if f.reserve > 0 {
        "defence-signs-reported"
    } else {
        "defence-signs-reported-all"
    };
    f.mobilized.then(|| i18n.tr_args(key, &args))
}

/// At the right of the title: at peace, mobilized or at war, and the date read.
pub fn standing(ui: &mut Ui, i18n: &I18n, f: &ForcesView) {
    let state = i18n.tr(match (f.at_war, f.mobilized) {
        (true, true) => "forces-war",
        (true, false) => "forces-war-unmobilized",
        (false, true) => "forces-peace-mobilized",
        (false, false) => "forces-peace",
    });
    let text = format!("{state} · {}", reading(i18n, f));
    let text = egui::RichText::new(text)
        .font(bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::SMALL))
        .color(ink(ui).text_muted);
    ui.add(egui::Label::new(text).truncate());
}

/// Over the lines of the first page: the filter and the heads of the table, or the way back to
/// it.
fn strength_head(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    if cx.orders.page != Page::Strength {
        return;
    }
    if cx.orders.step == Step::Table {
        defence_table::filter(ui, cx);
        defence_table::heads(ui, cx, f);
    } else {
        defence_table::back(ui, cx);
    }
}

/// How much of the page [`foot`] keeps at the bottom, out of what scrolls.
pub fn foot_height(cx: &TabContext<'_>) -> f32 {
    let st = &*cx.orders;
    match cx.snap.forces.as_deref() {
        Some(f) if st.page == Page::Strength && !st.strip_scrolls => match st.step {
            Step::Table => defence_table::foot_height(f, st),
            Step::Disband => defence_table::confirm_height(cx, f),
            Step::Orders => 0.0,
        },
        _ => 0.0,
    }
}

/// The total of the table, or the click that disbands, in sight while the lines scroll.
pub fn foot(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let Some(f) = cx.snap.forces.as_deref() else {
        return;
    };
    match cx.orders.step {
        Step::Disband => {
            let rule = egui::Stroke::new(1.0, ink(ui).border);
            let area = ui.max_rect();
            ui.painter().hline(area.x_range(), area.top(), rule);
            ui.add_space(space::SM);
            defence_table::confirm(ui, cx, f);
        }
        _ => defence_table::foot(ui, cx, f),
    }
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let Some(f) = cx.snap.forces.as_deref() else {
        bf_ui_kit::muted(ui, &i18n.tr("forces-none"));
        return;
    };
    ui.spacing_mut().item_spacing.y = space::XS;
    if cx.orders.strip_scrolls {
        defence_strip::show(ui, cx, f);
        bf_ui_kit::gap(ui, space::SM);
        strength_head(ui, cx, f);
    }
    match cx.orders.page {
        Page::Strength => strength(ui, cx, f),
        Page::People => people(ui, cx, f),
        Page::Supplies => supplies(ui, cx, f),
        Page::Doctrine => doctrine(ui, cx, f),
        Page::Nuclear => nuclear(ui, cx, f),
    }
}

/// The forces by origin and type, or the step the table leads to.
fn strength(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    match cx.orders.step {
        Step::Table => {
            defence_strip::land(ui, Spot::Units);
            defence_table::rows(ui, cx, f);
            if cx.orders.strip_scrolls {
                defence_table::foot(ui, cx, f);
            }
        }
        Step::Disband => defence_table::disband(ui, cx, f),
        Step::Orders => {
            defence_strip::land(ui, Spot::Orders);
            orders(ui, cx);
        }
    }
}

/// The army in peace, what the budget pays, the pay, the ceiling of the call-up, the levels of
/// mobilization, the reserve by year and the trades the men left.
fn people(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    // The first January still has to measure it.
    if f.peace_share > 0.0 {
        let share = crate::text::pct_read(i18n, f.peace_share * 100.0);
        bf_ui_kit::stat_row(ui, &i18n.tr("forces-share"), &share);
    }
    if let Some(b) = f.by_class.as_ref().filter(|_| !f.mobilized) {
        by_class(ui, i18n, b);
    }
    if let Some(b) = f.budget.as_ref().filter(|_| !f.mobilized) {
        let gdp = cx.view.map_or(0.0, |v| v.gdp_last_year);
        budget(ui, i18n, b, f.by_class.as_ref().map(|c| c.next), gdp);
    }
    if let Some(p) = &f.pay {
        conscript_pay(ui, i18n, p);
    }
    if let Some(r) = f.room.as_ref().filter(|_| f.mobilized || f.called_up > 0) {
        call_up_room(ui, i18n, r, f.mobilized, f.reserve);
    }
    defence_strip::land(ui, Spot::Levels);
    levels(ui, cx, f);
    defence_strip::land(ui, Spot::Reserve);
    if let Some(sv) = &f.service {
        reserve(ui, i18n, sv);
    }
    if let Some(c) = &f.came_from {
        came_from(ui, i18n, c, &mut cx.orders.trades_open);
    }
    if f.levels.is_none() {
        bf_ui_kit::gap(ui, space::MD);
        // Mobilized, the entry is where the reserve is sent home.
        let key = if f.mobilized {
            "defence-reserve-mobilization"
        } else {
            "defence-reserve-mobilize"
        };
        let b = bf_ui_kit::link(ui, &i18n.tr(key));
        if b.clicked() || keys::single(ui, "forces.mobilize", 'M', b.rect) {
            *cx.open_forces_entry = true;
        }
    }
}

/// The folder's own lever, what the state buys for the forces and holds in store, the equipment
/// a call-up lacks and the ammunition of the front.
fn supplies(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    super::defence_folder::show(ui, cx);
    defence_strip::land(ui, Spot::Goods);
    // What the depot lacks is at the top of the goods.
    if !f.kit_short.is_empty() {
        defence_strip::land(ui, Spot::Kit);
    }
    if f.depot_cap.is_none() {
        defence_strip::land(ui, Spot::Depot);
    }
    goods(ui, cx, f);
    defence_strip::land(ui, Spot::Kit);
    if let Some((equipped, reserve)) = f.kit {
        // Short, the goods it lacks say it over their own numbers.
        if f.kit_short.is_empty() {
            kit(ui, i18n, equipped, reserve);
        }
    }
    defence_strip::land(ui, Spot::Ammunition);
    if let Some(a) = &f.ammunition {
        *cx.open_routes |= ammunition(ui, i18n, a, front_first(f));
    }
    if let Some(rows) = &f.depot_cap {
        defence_strip::land(ui, Spot::Depot);
        depot(ui, i18n, cx.catalogue, rows, f.depot_unspent);
    }
}

/// A line of [`goods`]: the name, the depot and the purchases of a year.
struct Goods {
    texts: [String; 3],
    /// What the depot holds, for the bar.
    depot: Option<f64>,
    /// The reservists the depot's stock of it equips, where they are not all, and the tip.
    short: Option<(String, String)>,
    /// What the market delivered of the order, where it was not all of it.
    met: Option<String>,
    /// The front's ammunition with the alarm lit: how long it lasts, and the way to the fronts.
    front: Option<[String; 2]>,
}

impl Goods {
    /// The heads and the total.
    fn text(texts: [String; 3]) -> Self {
        Self {
            texts,
            depot: None,
            short: None,
            met: None,
            front: None,
        }
    }
}

/// OB1 B: how far the stock of a good goes in the reserve, and how fast it moves.
fn kit_line(i18n: &I18n, f: &ForcesView, k: &bf_sim::war::system::KitShort) -> (String, String) {
    let n = |x: u64| arg(i18n.int(i64::try_from(x).unwrap_or(i64::MAX)));
    let (equipped, reserve) = f.kit.unwrap_or_default();
    let key = match k.week {
        0 => "forces-kit-good-still",
        1.. => "forces-kit-good-grows",
        _ => "forces-kit-good-falls",
    };
    let week = arg(i18n.int(k.week.abs()));
    let text = i18n.tr_args(key, &[("men", n(k.men)), ("week", week)]);
    let tip = [
        ("equipped", n(equipped.unwrap_or(0))),
        ("reserve", n(reserve)),
    ];
    (text, i18n.tr_args("forces-kit-short", &tip))
}

/// Widths of the columns of [`goods`], at its right.
const GOOD_NAME_W: f32 = 240.0;
const GOOD_DEPOT_W: f32 = 120.0;
const GOOD_VALUE_W: f32 = 220.0;
/// The share the market met ends here, before the value.
const GOOD_MET_W: f32 = 108.0;
/// From this share up the market delivers all that is asked.
const MET: f64 = 0.995;

/// The front's ammunition is short enough to open the goods.
fn front_first(f: &ForcesView) -> bool {
    let line = f.goods.iter().any(|g| g.ammunition);
    line && f.ammunition.as_ref().is_some_and(defence_strip::few_weeks)
}

/// What the depot holds of each good, on a bar against the largest, and what the state buys of
/// it in the week.
fn goods(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    use bf_ui_kit::theme::{sans, sans_semibold};
    use bf_ui_kit::tokens::size;
    let i18n = cx.i18n;
    ui.horizontal(|ui| {
        bf_ui_kit::heading(ui, &i18n.tr("defence-goods"))
            .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("defence-gauge-goods-tip")));
        if f.orders.is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if bf_ui_kit::link(ui, &i18n.tr("defence-to-orders")).clicked() {
                    cx.orders.page = Page::Strength;
                    cx.orders.step = Step::Orders;
                }
                if let Some(o) = &f.orders {
                    let room = money_short(i18n, o.spare_week.max(0.0));
                    bf_ui_kit::small(ui, &format!("{}: {room}", i18n.tr("orders-room")))
                        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("orders-room-tip")));
                }
            });
        }
    });
    let small = sans(size::SMALL);
    let head = [
        i18n.tr("defence-goods-good"),
        i18n.tr("defence-gauge-depot"),
        i18n.tr("defence-goods-week"),
    ];
    let most = f.goods.iter().map(|g| g.depot).fold(0.0, f64::max);
    let value = |x: f64| {
        if x > 0.0 {
            money_short(i18n, x)
        } else {
            "—".into()
        }
    };
    let short = |good: u16| f.kit_short.iter().find(|k| k.good == good);
    let mut lines: Vec<Goods> = vec![Goods::text(head)];
    // The front's ammunition when it runs out, then what the reserve lacks, the shortest at the
    // top, in the depot or not.
    let front = front_first(f);
    let first = f.goods.iter().filter(|g| front && g.ammunition);
    let lacking = f.kit_short.iter().map(|k| {
        let line = f.goods.iter().find(|g| g.good == k.good).copied();
        line.unwrap_or(GoodLine {
            good: k.good,
            depot: 0.0,
            week: 0.0,
            delivered: None,
            ammunition: false,
        })
    });
    let lacking = lacking.filter(|g| !(front && g.ammunition));
    let others = f.goods.iter().filter(|g| short(g.good).is_none());
    let others = others.filter(|g| !(front && g.ammunition)).copied();
    for line in first.copied().chain(lacking).chain(others) {
        let GoodLine {
            good, depot, week, ..
        } = line;
        let met = line.delivered.filter(|x| *x < MET).map(|x| {
            let share = [("share", arg(pct(i18n, x * 100.0, 0)))];
            i18n.tr_args("defence-goods-met", &share)
        });
        let told = f.ammunition.as_ref().filter(|_| front && line.ammunition);
        lines.push(Goods {
            texts: [
                good_name(i18n, cx.catalogue, good),
                value(depot),
                value(week * WEEKS),
            ],
            // An empty depot has no bar to compare.
            depot: Some(depot).filter(|x| *x > 0.0),
            short: short(good).map(|k| kit_line(i18n, f, k)),
            met,
            front: told.map(|a| defence_strip::ammunition_said(i18n, a)),
        });
    }
    lines.push(Goods::text([
        i18n.tr("defence-goods-total"),
        value(f.depot),
        value(f.weekly_goods * WEEKS),
    ]));
    let last = lines.len() - 1;
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, line) in lines.into_iter().enumerate() {
        let Goods {
            texts: [name, depot, week],
            depot: share,
            short,
            met,
            front,
        } = line;
        let size = egui::vec2(ui.available_width(), 22.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        let mut said = format!("{name}: {depot}, {week}");
        if let Some((text, _)) = &short {
            said = format!("{said}. {text}");
        }
        let whole = front.as_ref().map(|f| f.join(" · "));
        for text in whole.iter().chain(&met) {
            said = format!("{said}. {text}");
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
        let inks = ink(ui);
        let (font, tint) = match i {
            0 => (small.clone(), inks.text_muted),
            _ if i == last => (sans_semibold(size::BODY), inks.text),
            _ => (sans(size::BODY), inks.text),
        };
        let values = rect.right() - GOOD_VALUE_W;
        let name_w = GOOD_NAME_W.min(rect.width() - GOOD_DEPOT_W - GOOD_VALUE_W - space::MD);
        let y = rect.center().y;
        let mut x = rect.left();
        if short.is_some() || front.is_some() || met.is_some() {
            // The market short of the order is worth a mark, and is no danger by itself.
            let danger = short.is_some() || front.is_some();
            let tint = if danger { inks.danger } else { inks.text };
            let side = egui::Vec2::splat(size::BODY);
            let at = egui::Rect::from_center_size(egui::pos2(x + size::BODY / 2.0, y), side);
            bf_ui_kit::icons::paint_icon(ui, bf_ui_kit::icons::Icon::Alert, at, tint);
            x += size::BODY + space::XS;
        }
        let room = name_w - (x - rect.left());
        let put = |text: &str, font: &egui::FontId, tint, x: f32, align, room: f32| {
            let at = egui::pos2(x, y);
            super::journal::put_line(ui, text, (font.clone(), tint), at, align, room)
        };
        let (left, right, all) = (egui::Align::Min, egui::Align::Max, f32::INFINITY);
        put(&name, &font, tint, x, left, room);
        let typed = if i == 0 {
            font
        } else {
            bf_ui_kit::figure(ui, font)
        };
        let mut from = rect.right();
        for (text, to) in [(depot, values), (week, rect.right())] {
            from = to - put(&text, &typed, tint, to, right, all);
        }
        if let Some(met) = met {
            let to = (rect.right() - GOOD_MET_W).min(from - space::SM);
            put(&met, &small, inks.text_muted, to, right, all);
        }
        let free = egui::Rect::from_min_max(
            egui::pos2(rect.left() + name_w + space::SM, y - 4.0),
            egui::pos2(values - GOOD_DEPOT_W, y + 4.0),
        );
        if let Some([weeks, _]) = front {
            let link = i18n.tr("forces-ammo-fronts");
            let wide = |text: &str| {
                let g = ui
                    .painter()
                    .layout_no_wrap(text.to_owned(), small.clone(), inks.text);
                g.size().x
            };
            // The weeks alone where the two and the link do not fit.
            let text = whole
                .filter(|t| wide(t) + wide(&link) + space::LG <= free.width())
                .unwrap_or(weeks);
            // How long it lasts takes the place of the bar, with the way to the fronts.
            let mut at = free.expand2(egui::vec2(0.0, rect.height() / 2.0 - 4.0));
            let tint = inks.text_muted;
            at.min.x += put(&text, &small, tint, at.left(), left, free.width()) + space::SM;
            let row = egui::Layout::left_to_right(egui::Align::Center);
            ui.scope_builder(egui::UiBuilder::new().max_rect(at).layout(row), |ui| {
                let b = bf_ui_kit::link(ui, &link);
                *cx.open_routes |=
                    b.clicked() || keys::single(ui, "forces.ammo.fronts", 'F', b.rect);
            });
        } else if let Some((text, tip)) = short {
            // The count of the reservists takes the place of the bar.
            let (from, room) = (free.left(), free.width());
            put(&text, &small, inks.text_muted, from, left, room);
            response.on_hover_text(bf_ui_kit::tooltip_text(&tip));
        } else if let Some(depot) = share {
            let track = free;
            if most > 0.0 && track.width() > space::XL {
                let share = (depot / most) as f32;
                super::gov_ui::share_bar(ui, track, share, inks.accent, true);
            }
        }
        if i == 0 || i + 1 == last {
            let rule = egui::Stroke::new(1.0, inks.border);
            ui.painter().hline(rect.x_range(), rect.bottom(), rule);
        }
    }
    ui.spacing_mut().item_spacing.y = spacing;
    bf_ui_kit::gap(ui, space::SM);
}

fn doctrine(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    if let Some(a) = &f.army {
        army(ui, i18n, a);
        bf_ui_kit::gap(ui, space::MD);
    }
    // The target stands by the scale it moves.
    composition(ui, cx);
    if let Some(a) = &f.army {
        bf_ui_kit::gap(ui, space::MD);
        if army_terms(ui, i18n, a, f.orders.is_some()) {
            cx.orders.page = Page::Strength;
            cx.orders.step = Step::Orders;
        }
        if let Some(s) = &a.school {
            school(ui, i18n, s, cx.tag, cx.orders, cx.commands);
        }
        bf_ui_kit::gap(ui, space::MD);
    }
    // IA10: the standard of 1925, which the table's equipment reads.
    if let Some(sd) = &f.standard {
        standard(ui, i18n, sd);
    }
    if f.army.is_none() && f.standard.is_none() && f.composition.is_none() {
        bf_ui_kit::muted(ui, &i18n.tr("defence-doctrine-none"));
    }
}

fn nuclear(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    programme(ui, cx);
    umbrella(ui, cx.i18n, f);
}

/// N-IA: the ally whose tested arsenal shelters the country, and what the AI reads of it.
fn umbrella(ui: &mut Ui, i18n: &I18n, f: &crate::forces_view::ForcesView) {
    let Some((who, ai)) = &f.umbrella else {
        return;
    };
    bf_ui_kit::gap(ui, space::MD);
    bf_ui_kit::heading(ui, &i18n.tr("forces-umbrella-title"));
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "forces-umbrella",
            &[
                ("country", Arg::String(crate::text::country_name(i18n, who))),
                (
                    "country_article",
                    Arg::String(crate::text::country_article(i18n, who)),
                ),
            ],
        ),
    );
    if *ai {
        bf_ui_kit::small(ui, &i18n.tr("forces-umbrella-ai"));
    }
}

/// What a warhead order holds, in a sentence.
fn held(i18n: &I18n, o: &crate::forces_view::WarheadOrder) -> String {
    i18n.tr_args(
        "programme-order-held",
        &[
            ("cores", arg(i18n.decimal(o.cores, 1))),
            ("assemblies", arg(i18n.decimal(o.assemblies, 1))),
        ],
    )
}

/// The warheads a step of the cap moves.
const CAP_STEP: u32 = 10;

/// FN5 (switch `warhead_cap`): the player's warhead cap as a lever, none or a number, in steps
/// of ten (`GameCommand::WarheadCap`). What the player set wins over the view until the tick
/// applies it.
fn warhead_cap(ui: &mut Ui, cx: &mut TabContext<'_>, p: &crate::forces_view::ProgrammeView) {
    let i18n = cx.i18n;
    let id = ui.make_persistent_id("forces.programme.cap.draft");
    let mut draft: Option<Option<u32>> = ui.data_mut(|d| d.get_temp(id));
    if draft == Some(p.cap) {
        draft = None;
    }
    let now = draft.unwrap_or(p.cap);
    let mut set: Option<Option<u32>> = None;
    bf_ui_kit::gap(ui, space::XS);
    let mut capped = now.is_some();
    let (changed, rects) = bf_ui_kit::lever_header(
        ui,
        &i18n.tr("programme-cap"),
        &mut capped,
        &i18n.tr("programme-cap-none"),
        &i18n.tr("programme-cap-set"),
    );
    let mut typed = false;
    for (r, (key, on)) in rects.into_iter().zip([("none", false), ("set", true)]) {
        if keys::item(ui, 'U', format!("forces.programme.cap.{key}"), key, r) && capped != on {
            capped = on;
            typed = true;
        }
    }
    if changed || typed {
        // A new cap starts at the warheads held, rounded up to a step.
        let held = (p.warheads.max(0.0).ceil() as u32).div_ceil(CAP_STEP) * CAP_STEP;
        set = Some(capped.then_some(held));
    }
    if let Some(cap) = now.filter(|_| capped) {
        let int = |x: u32| i18n.int(i64::from(x));
        const MAX: u32 = 100_000;
        let d = super::gov_ui::control_row(ui, &i18n.tr("programme-cap-value"), |ui| {
            super::gov_ui::stepper_typed(
                ui,
                &int(cap),
                super::gov_ui::step_width(ui, &[int(MAX)]),
                &i18n.tr("programme-cap-step-tip"),
                cap > 0,
                cap < MAX,
                super::gov_ui::StepTips {
                    family: 'U',
                    id: "forces.programme.cap",
                    // The share's stepper is the first row (U + 1, 2).
                    row: 1,
                },
                super::gov_ui::typed_int(i18n, i64::from(cap), 0, i64::from(MAX)),
            )
        });
        let next = match d {
            super::gov_ui::StepOut::Step(d) if d < 0 => Some(cap.saturating_sub(CAP_STEP)),
            super::gov_ui::StepOut::Step(_) => Some((cap + CAP_STEP).min(MAX)),
            super::gov_ui::StepOut::Set(v) => Some((v.max(0.0) as u32).min(MAX)),
            super::gov_ui::StepOut::None => None,
        };
        if let Some(n) = next {
            set = Some(Some(n));
        }
    }
    bf_ui_kit::lever_rule_line(
        ui,
        &match now.filter(|_| capped) {
            Some(cap) if p.warheads >= f64::from(cap) => i18n.tr("programme-cap-reached"),
            Some(_) => i18n.tr("programme-cap-line"),
            None => i18n.tr("programme-cap-line-none"),
        },
        None,
    );
    if let Some(cap) = set {
        draft = Some(cap);
        cx.commands.push(GameCommand::WarheadCap {
            tag: cx.tag.to_owned(),
            cap,
        });
    }
    ui.data_mut(|d| match draft {
        Some(x) => {
            d.insert_temp(id, x);
        }
        None => d.remove::<Option<u32>>(id),
    });
}

/// The nuclear programme (N1): its share of GDP a year (a stepper of one per mille, or start and
/// end), what it costs and spent, the chain step by step with the months left at the month's
/// credit, and the stock: warheads, plants and the fissile material (`GameCommand::
/// NuclearProgramme`).
fn programme(ui: &mut Ui, cx: &mut TabContext<'_>) {
    use bf_sim::research::Stage;
    let i18n = cx.i18n;
    let Some(p) = cx.snap.forces.as_deref().and_then(|f| f.programme.as_ref()) else {
        return;
    };
    if cx.orders.from_research {
        let back = bf_ui_kit::link(ui, &format!("‹ {}", i18n.tr("research-title")));
        if back.clicked() || keys::single(ui, "forces.to-research", 'B', back.rect) {
            *cx.open_research = true;
        }
    }
    bf_ui_kit::heading(ui, &i18n.tr("programme-title"))
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("programme-basis")));
    // Outside a ceiling only where one is fixed.
    let line = if Signs::read(cx.snap, cx.tag).goods.is_some() {
        "programme-line-ceiling"
    } else {
        "programme-line"
    };
    bf_ui_kit::small(ui, &i18n.tr(line))
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("programme-basis")));
    let tag = cx.tag.to_owned();
    let pm = |x: u16| crate::text::pct_read(i18n, f64::from(x) / 10.0);
    if p.share == 0 {
        // An ended programme's order waits in the queue with what it holds.
        if let Some(o) = &p.order {
            bf_ui_kit::stat_row(
                ui,
                &i18n.tr("programme-order"),
                &i18n.tr("programme-order-stopped"),
            );
            bf_ui_kit::small(ui, &held(i18n, o));
        }
        let b = Button::secondary(&i18n.tr("programme-start"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() || keys::item(ui, 'U', "forces.programme.start".into(), "s", b.rect) {
            cx.commands.push(GameCommand::NuclearProgramme {
                tag,
                share: Some(1),
            });
        }
        return;
    }
    let d = super::gov_ui::control_row(ui, &i18n.tr("programme-share"), |ui| {
        super::gov_ui::stepper_typed(
            ui,
            &pm(p.share),
            super::gov_ui::STEP_VALUE_W,
            &i18n.tr("programme-step-tip"),
            p.share > 1,
            p.share < p.max_share,
            super::gov_ui::StepTips {
                family: 'U',
                id: "forces.programme.share",
                row: 0,
            },
            super::gov_ui::typed_pct(
                i18n,
                f64::from(p.share) / 10.0,
                0.1,
                f64::from(p.max_share) / 10.0,
                1,
            ),
        )
    });
    if let Some(share) =
        super::gov_ui::step_to(d, i32::from(p.share), 1, 10.0, 1, i32::from(p.max_share))
    {
        let share = share as u16;
        cx.commands.push(GameCommand::NuclearProgramme {
            tag: tag.clone(),
            share: Some(share),
        });
    }
    bf_ui_kit::stat_row(
        ui,
        &i18n.tr("programme-cost"),
        &money_short(i18n, p.money_year),
    );
    bf_ui_kit::stat_row(ui, &i18n.tr("programme-spent"), &money_short(i18n, p.spent));
    for (key, stage, progress) in &p.steps {
        let st = match stage {
            Stage::Unknown => "programme-stage-unknown",
            Stage::Science => "programme-stage-science",
            Stage::Prototype => "programme-stage-prototype",
            Stage::Industrial => "programme-stage-industrial",
            Stage::Diffused => "programme-stage-diffused",
        };
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr(&format!("tech-{key}")),
            &i18n.tr_args(st, &[("progress", arg(pct(i18n, progress * 100.0, 0)))]),
        );
    }
    let months = match p.months_left {
        Some(mo) => i18n.tr_args("programme-months", &[("months", arg(i18n.decimal(mo, 0)))]),
        None => i18n.tr("programme-months-none"),
    };
    bf_ui_kit::small(ui, &months);
    bf_ui_kit::stat_row(
        ui,
        &i18n.tr("programme-warheads"),
        &i18n.tr_args(
            "programme-warheads-value",
            &[
                ("n", arg(i18n.decimal(p.warheads, 0))),
                ("ordered", arg(i18n.decimal(p.ordered, 0))),
            ],
        ),
    );
    if p.cap_rule {
        warhead_cap(ui, cx, p);
    }
    // What holds the warheads back, and the open order with what it holds.
    if let Some(l) = p.limit {
        use bf_sim::war::programme::ProgrammeLimit;
        let key = match l {
            ProgrammeLimit::Money => "programme-limit-money",
            ProgrammeLimit::CorePlants => "programme-limit-cores",
            ProgrammeLimit::AssemblyPlants => "programme-limit-assembly",
        };
        ui.scope(|ui| bf_ui_kit::stat_row(ui, &i18n.tr("programme-limit"), &i18n.tr(key)))
            .response
            .on_hover_text(i18n.tr("programme-limit-tip"));
    }
    if let Some(o) = &p.order {
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr("programme-order"),
            &i18n.tr_args(
                "programme-order-open",
                &[("n", arg(i18n.decimal(o.to_make, 0)))],
            ),
        );
        bf_ui_kit::small(ui, &held(i18n, o));
    }
    // The core plants by method: levels and the cores a year.
    if p.core_plants.is_empty() {
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr("programme-core-plants"),
            &i18n.tr("programme-none"),
        );
    }
    for c in &p.core_plants {
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr(&format!("method-{}", c.method)),
            &i18n.tr_args(
                "programme-core-plant-value",
                &[
                    ("levels", bf_i18n::Arg::Num(c.levels as f64)),
                    ("cores", arg(i18n.decimal(c.cores_year, 1))),
                ],
            ),
        );
    }
    bf_ui_kit::stat_row(
        ui,
        &i18n.tr("programme-fissile"),
        &i18n.tr_args(
            "programme-fissile-value",
            &[
                ("price", arg(money_short(i18n, p.fissile_price))),
                ("delivered", arg(pct(i18n, p.fissile_delivered * 100.0, 0))),
            ],
        ),
    );
    // The assembly of the warhead: its plants, the assemblies on the market, and the cores that
    // wait for one.
    if let Some(a) = &p.assembly {
        if a.plants.is_empty() {
            bf_ui_kit::stat_row(
                ui,
                &i18n.tr("programme-assembly-plants"),
                &i18n.tr("programme-none"),
            );
        }
        for c in &a.plants {
            bf_ui_kit::stat_row(
                ui,
                &i18n.tr(&format!("method-{}", c.method)),
                &i18n.tr_args(
                    "programme-assembly-plant-value",
                    &[
                        ("levels", bf_i18n::Arg::Num(c.levels as f64)),
                        ("made", arg(i18n.decimal(c.cores_year, 1))),
                    ],
                ),
            );
        }
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr("programme-assembly"),
            &i18n.tr_args(
                "programme-fissile-value",
                &[
                    ("price", arg(money_short(i18n, a.price))),
                    ("delivered", arg(pct(i18n, a.delivered * 100.0, 0))),
                ],
            ),
        );
        ui.scope(|ui| {
            bf_ui_kit::stat_row(
                ui,
                &i18n.tr("programme-cores-waiting"),
                &i18n.decimal(a.cores_waiting, 1),
            );
        })
        .response
        .on_hover_text(i18n.tr("programme-cores-waiting-tip"));
    }
    // Where the ore comes from: the country's mines, the market's stock, the market.
    if let Some(o) = &p.ore {
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr("programme-ore"),
            &i18n.tr_args(
                "programme-ore-value",
                &[
                    ("mined", arg(i18n.compact(o.mined_year))),
                    ("used", arg(i18n.compact(o.used_year))),
                ],
            ),
        );
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "programme-ore-market",
                &[
                    ("stock", arg(i18n.compact(o.stock))),
                    ("price", arg(money_short(i18n, o.price))),
                    ("delivered", arg(pct(i18n, o.delivered * 100.0, 0))),
                ],
            ),
        );
    }
    // N3: the test makes the arsenal known to all; it needs a warhead. The test and the end
    // are rare decisions: a second click that says what changes, and a restore point before
    // (written where the commands are sent, `screens/game.rs`). The Agendas lead here.
    let st = &mut *cx.orders;
    if p.tested {
        bf_ui_kit::small(ui, &i18n.tr("programme-tested"));
    } else if p.test_asked {
        bf_ui_kit::small(ui, &i18n.tr("programme-test-asked"));
    } else if p.warheads >= 1.0 && st.programme_confirm != Some(false) {
        if st.programme_confirm == Some(true) {
            match confirm_step(
                ui,
                i18n,
                "journal-programme-test-explain",
                "journal-programme-test-confirm",
                "forces.programme.test",
            ) {
                Some(true) => {
                    cx.commands
                        .push(GameCommand::NuclearTest { tag: tag.clone() });
                    st.programme_confirm = None;
                }
                Some(false) => st.programme_confirm = None,
                None => {}
            }
        } else {
            let t = Button::secondary(&i18n.tr("journal-programme-test"))
                .size(ButtonSize::Small)
                .show(ui);
            if t.clicked() || keys::item(ui, 'U', "forces.programme.test".into(), "t", t.rect) {
                st.programme_confirm = Some(true);
            }
            bf_ui_kit::small(ui, &i18n.tr("programme-test-note"));
        }
    }
    if st.programme_confirm == Some(false) {
        match confirm_step(
            ui,
            i18n,
            "journal-programme-end-explain",
            "journal-programme-end-confirm",
            "forces.programme.end",
        ) {
            Some(true) => {
                cx.commands
                    .push(GameCommand::NuclearProgramme { tag, share: None });
                st.programme_confirm = None;
            }
            Some(false) => st.programme_confirm = None,
            None => {}
        }
    } else if st.programme_confirm.is_none() {
        let end = Button::ghost(&i18n.tr("journal-programme-end"))
            .size(ButtonSize::Small)
            .show(ui);
        if end.clicked() || keys::item(ui, 'U', "forces.programme.end".into(), "e", end.rect) {
            st.programme_confirm = Some(false);
        }
    }
    bf_ui_kit::small(ui, &i18n.tr("programme-note"));
}

/// The second step of a rare decision: what changes, in red, then the confirming button (Y)
/// and the way back (N) side by side. `Some(true)` confirmed, `Some(false)` kept.
fn confirm_step(ui: &mut Ui, i18n: &I18n, explain: &str, sure: &str, id: &str) -> Option<bool> {
    bf_ui_kit::warn(ui, &i18n.tr(explain));
    ui.horizontal(|ui| {
        let yes = Button::danger(&i18n.tr(sure))
            .size(ButtonSize::Small)
            .show(ui);
        if yes.clicked() || keys::single(ui, &format!("{id}.yes"), 'Y', yes.rect) {
            return Some(true);
        }
        let no = Button::ghost(&i18n.tr("forces-keep"))
            .size(ButtonSize::Small)
            .show(ui);
        (no.clicked() || keys::single(ui, &format!("{id}.no"), 'N', no.rect)).then_some(false)
    })
    .inner
}

/// The composition of the land forces: on wheels and on tracks now, the target (the historical
/// rule's or the government's), the infantry in conversion, and the choice between the rule
/// and a target the government fixes (`GameCommand::SetComposition`).
/// Per-mille steps of the composition's targets: one percentage point.
const COMPOSITION_STEP: i32 = 10;

/// The composition of the forces, as the budget's levers: today's shares, the target by the
/// historical rule or fixed by the government (two steppers, wheels and tracks, each sent as it
/// changes), and the conversions under way with what holds a stalled one, in words.
fn composition(ui: &mut Ui, cx: &mut TabContext<'_>) {
    use crate::forces_view::Stall;
    let i18n = cx.i18n;
    let Some(cv) = cx
        .snap
        .forces
        .as_deref()
        .and_then(|f| f.composition.as_ref())
    else {
        return;
    };
    let p = |x: f64| crate::text::pct_read(i18n, x * 100.0);
    let pm = |x: u32| pct(i18n, f64::from(x) / 10.0, 0);
    bf_ui_kit::heading(ui, &i18n.tr("composition-title"))
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("composition-basis")));
    bf_ui_kit::stat_row(ui, &i18n.tr("composition-wheels-now"), &p(cv.wheels));
    bf_ui_kit::stat_row(ui, &i18n.tr("composition-tracks-now"), &p(cv.tracks));
    let Some((rule_w, rule_t)) = cv.rule_target else {
        bf_ui_kit::small(ui, &i18n.tr("composition-target-none"));
        return;
    };
    // What the player set wins over the view until the tick applies it.
    let st = &mut *cx.orders;
    if st.composition.is_some() && st.composition == cv.fixed {
        st.composition = None;
    }
    let shown = st.composition.or(cv.fixed);
    let mut fixed = shown.is_some();
    bf_ui_kit::gap(ui, space::SM);
    let (changed, rects) = bf_ui_kit::lever_header(
        ui,
        &i18n.tr("composition-target"),
        &mut fixed,
        &i18n.tr("lever-rule"),
        &i18n.tr("lever-fixed"),
    );
    let mut typed = false;
    for (r, (key, on)) in rects.into_iter().zip([("rule", false), ("fixed", true)]) {
        if keys::item(ui, 'K', format!("forces.composition.{key}"), key, r) && fixed != on {
            fixed = on;
            typed = true;
        }
    }
    let tag = cx.tag.to_owned();
    let mut send: Option<Option<[u16; 2]>> = None;
    if changed || typed {
        send = Some(fixed.then_some([rule_w as u16, rule_t as u16]));
    }
    bf_ui_kit::lever_rule_line(
        ui,
        &i18n.tr_args(
            "composition-rule-line",
            &[("wheels", arg(pm(rule_w))), ("tracks", arg(pm(rule_t)))],
        ),
        fixed.then(|| i18n.tr("composition-fixed-note")).as_deref(),
    );
    if fixed && let Some([w, t]) = send.flatten().or(shown) {
        let mut now = [w, t];
        for (k, key) in ["composition-wheels", "composition-tracks"]
            .into_iter()
            .enumerate()
        {
            let other = now[1 - k];
            let room = 1000u16.saturating_sub(other);
            let d = super::gov_ui::control_row(ui, &i18n.tr(key), |ui| {
                super::gov_ui::stepper_typed(
                    ui,
                    &pm(u32::from(now[k])),
                    super::gov_ui::STEP_VALUE_W,
                    &i18n.tr("composition-step-tip"),
                    now[k] > 0,
                    now[k] < room,
                    super::gov_ui::StepTips {
                        family: 'K',
                        id: &format!("forces.composition.{k}"),
                        row: k,
                    },
                    super::gov_ui::typed_pct(
                        i18n,
                        f64::from(now[k]) / 10.0,
                        0.0,
                        f64::from(room) / 10.0,
                        0,
                    ),
                )
            });
            if let Some(to) = super::gov_ui::step_to(
                d,
                i32::from(now[k]),
                COMPOSITION_STEP,
                10.0,
                0,
                i32::from(room),
            ) {
                now[k] = to as u16;
                send = Some(Some(now));
            }
        }
    }
    if let Some(c) = send {
        st.composition = c;
        cx.commands.push(GameCommand::SetComposition {
            tag,
            composition: c,
        });
    }
    if !cv.wheels_type {
        bf_ui_kit::small(ui, &i18n.tr("composition-no-wheels"));
    }
    if !cv.tracks_type {
        bf_ui_kit::small(ui, &i18n.tr("composition-no-tracks"));
    }
    for x in &cv.converting {
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr_args(
                "composition-converting",
                &[("unit", arg(unit_name(i18n, &x.unit)))],
            ),
            &i18n.tr_args(
                "composition-converting-done",
                &[
                    ("done", arg(i18n.decimal(x.delivered, 1))),
                    ("of", arg(i18n.decimal(x.ordered, 1))),
                ],
            ),
        );
        if let Some(why) = x.why {
            let key = match why {
                Stall::NoMaker => "composition-stall-maker",
                Stall::NoRoom => "composition-stall-room",
                Stall::NoInfantry => "composition-stall-infantry",
                Stall::Prices => "composition-stall-prices",
            };
            ui.add(
                egui::Label::new(
                    egui::RichText::new(i18n.tr_args(
                        key,
                        &[
                            ("weeks", arg(i18n.int(i64::from(x.stalled)))),
                            ("count", Arg::Num(f64::from(x.stalled))),
                        ],
                    ))
                    .font(bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::SMALL))
                    .color(ink(ui).accent),
                )
                .wrap(),
            );
        }
    }
}

/// When the numbers below were read, and how often: by the month, or by the week in a
/// mobilization or at war with the rules that move them ([`crate::forces_view::week_read`]).
fn reading(i18n: &I18n, f: &ForcesView) -> String {
    match f.week {
        // The Tuesday the week starts on.
        Some(w) => {
            let day = laplace_schelling::calendar::Date::from_days(w * 7 - 2);
            let day = crate::text::date_short(i18n, day);
            i18n.tr_args("forces-reading-week", &[("date", arg(day))])
        }
        None => i18n.tr_args(
            "forces-reading-month",
            &[
                ("month", arg(i18n.tr(&format!("month-short-{}", f.month.1)))),
                ("year", arg(f.month.0.to_string())),
            ],
        ),
    }
}

/// A level of mobilization picked and not yet in force: `sent` once confirmed, until the
/// simulation's next step applies it.
#[derive(Clone, Copy, PartialEq)]
struct LevelDraft {
    level: u8,
    sent: bool,
}

/// The levels of mobilization (`mobilization_levels`, `GameCommand::SetMobilization`): what each
/// calls up and costs, the choice, and before the confirmation what else it changes. The restore
/// point is written where the commands are sent (`screens/game.rs`).
fn levels(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let Some(l) = &f.levels else { return };
    let i18n = cx.i18n;
    let name = |level: usize| i18n.tr(&format!("levels-name-{level}"));
    // The ceiling holds only the share of the purchases the defence folder moves, and the deficit
    // of a war only the treasury folder's.
    let folder = cx
        .view
        .filter(|v| v.folders)
        .and_then(|v| v.folder.as_ref());
    let capped = folder.is_some_and(|x| x.military_moves && !x.military_taken);
    let deficit = folder.is_some_and(|x| x.war_cap.is_some() && !x.cap_taken);
    bf_ui_kit::gap(ui, space::MD);
    bf_ui_kit::heading(ui, &i18n.tr("levels-title"));
    egui::Grid::new("forces-levels")
        .num_columns(if capped { 5 } else { 4 })
        .spacing(egui::vec2(space::LG, space::XS))
        .striped(true)
        .show(ui, |ui| {
            let cap = capped.then_some("levels-col-cap");
            let heads = [
                "levels-col-level",
                "levels-col-men",
                "levels-col-power",
                "levels-col-cost",
            ];
            for key in heads.into_iter().chain(cap) {
                ui.strong(i18n.tr(key));
            }
            ui.end_row();
            for (k, s) in l.steps.iter().enumerate() {
                let label = name(k);
                if k == usize::from(l.level()) {
                    ui.strong(i18n.tr_args("levels-now", &[("level", arg(label))]));
                } else {
                    ui.label(label);
                }
                number(ui, i18n.int(s.men));
                let power = s.power.map(|p| crate::text::pct_read(i18n, p.round()));
                number(ui, power.unwrap_or_else(|| "—".into()));
                let cost = s.cost_year.map(|c| money_short(i18n, c));
                number(ui, cost.unwrap_or_else(|| "—".into()));
                if capped {
                    let text = match s.war_cap {
                        Some(m) => {
                            let share = crate::text::pct_read(i18n, f64::from(m) / 10.0);
                            i18n.tr_args("levels-cap", &[("share", arg(share))])
                        }
                        None => i18n.tr("levels-cap-peace"),
                    };
                    ui.label(text);
                }
                ui.end_row();
            }
        });
    bf_ui_kit::small(ui, &i18n.tr("levels-note"));
    if l.steps.iter().any(|s| s.power.is_some()) {
        bf_ui_kit::small(ui, &i18n.tr("levels-note-power"));
    }
    if l.capped {
        bf_ui_kit::small(ui, &i18n.tr("levels-capped"));
    }
    if l.steps.iter().all(|s| s.men == 0) {
        bf_ui_kit::small(ui, &i18n.tr("levels-no-reserve"));
    }

    let id = egui::Id::unique(("forces.levels.draft", cx.tag));
    let now = l.level();
    let mut draft: Option<LevelDraft> = ui.data_mut(|d| d.get_temp(id));
    draft = draft.filter(|d| d.level != now);
    let mut value = draft.map_or(now, |d| d.level);
    let options: Vec<(u8, String)> = (0..l.steps.len()).map(|k| (k as u8, name(k))).collect();
    bf_ui_kit::gap(ui, space::XS);
    let (mut changed, rects) = bf_ui_kit::segmented_rects(ui, &mut value, &options);
    for ((level, _), rect) in options.iter().zip(rects) {
        let key = level.to_string();
        if keys::item(ui, 'L', format!("forces.level.{key}"), &key, rect) && value != *level {
            value = *level;
            changed = true;
        }
    }
    if changed {
        draft = (value != now).then_some(LevelDraft {
            level: value,
            sent: false,
        });
    }
    // Who goes home: before the confirmation, and while the level in force still has them.
    let down = match draft {
        Some(d) => l.steps[usize::from(d.level)].returns,
        None => l.returning,
    };
    if down {
        let text = match l.back_in {
            Some(n) => i18n.tr_args("levels-down-parts", &[("parts", Arg::Num(f64::from(n)))]),
            None => i18n.tr("levels-down"),
        };
        bf_ui_kit::small(ui, &text);
    } else {
        // In the first week of a mobilization the level is still to come.
        let level = draft.map(|d| d.level).or(l.now);
        if level.is_some_and(|k| l.steps[usize::from(k)].slack) {
            bf_ui_kit::small(ui, &i18n.tr("levels-slack"));
        }
    }
    if let Some(d) = draft {
        if d.level >= l.suspends_from && now < l.suspends_from {
            bf_ui_kit::small(ui, &i18n.tr("levels-suspends"));
        }
        if l.colonial && d.level > now {
            bf_ui_kit::small(ui, &i18n.tr("levels-colonial"));
        }
        if l.at_war && d.level == 0 && deficit {
            bf_ui_kit::small(ui, &i18n.tr("levels-no-deficit"));
        }
        if d.sent {
            accent(ui, &i18n.tr("levels-sent"));
        } else {
            ui.horizontal(|ui| {
                let ask = i18n.tr_args(
                    "levels-confirm",
                    &[("level", arg(name(usize::from(d.level))))],
                );
                let yes = Button::primary(&ask).size(ButtonSize::Small).show(ui);
                if yes.clicked() || keys::single(ui, "forces.level.yes", 'Y', yes.rect) {
                    cx.commands.push(GameCommand::SetMobilization {
                        tag: cx.tag.to_owned(),
                        level: d.level,
                    });
                    draft = Some(LevelDraft { sent: true, ..d });
                }
                let no = Button::ghost(&i18n.tr("journal-decision-cancel"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if no.clicked() || keys::single(ui, "forces.level.no", 'N', no.rect) {
                    draft = None;
                }
            });
        }
    }
    ui.data_mut(|m| match draft {
        Some(d) => {
            m.insert_temp(id, d);
        }
        None => m.remove::<LevelDraft>(id),
    });
}

/// OB1b (`conscript_payroll`): what the conscript and the reservist called up earn, beside the
/// soldier's wage; nothing for an army of volunteers.
fn conscript_pay(ui: &mut Ui, i18n: &I18n, p: &bf_sim::war::conscript::ConscriptReading) {
    if p.conscripts + p.called <= 0 {
        return;
    }
    let share = |mille: u32| arg(crate::text::pct_read(i18n, f64::from(mille) / 10.0));
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("forces-pay"));
    if p.conscripts > 0 {
        let value = i18n.tr_args(
            "forces-pay-value",
            &[
                ("share", share(p.pay_mille)),
                ("men", arg(i18n.int(p.conscripts))),
            ],
        );
        bf_ui_kit::stat_row(ui, &i18n.tr("forces-pay-conscript"), &value);
    }
    if p.called > 0 {
        let value = i18n.tr_args(
            "forces-pay-value",
            &[
                ("share", share(p.pay_mille + p.family_mille)),
                ("men", arg(i18n.int(p.called))),
            ],
        );
        bf_ui_kit::stat_row(ui, &i18n.tr("forces-pay-called"), &value);
        let family = i18n.tr_args(
            "forces-pay-family",
            &[
                ("pay", share(p.pay_mille)),
                ("family", share(p.family_mille)),
            ],
        );
        bf_ui_kit::small(ui, &family);
    }
    bf_ui_kit::small(ui, &i18n.tr("forces-pay-note"));
}

/// CV1 (`essential_men`): the men in uniform against the ceiling of the call-up, those who stay
/// at work, and why the mobilization stopped with men still in the reserve.
fn call_up_room(
    ui: &mut Ui,
    i18n: &I18n,
    r: &bf_sim::war::CallUpRoom,
    mobilized: bool,
    reserve: i64,
) {
    let n = |x: u64| arg(i18n.int(i64::try_from(x).unwrap_or(i64::MAX)));
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("forces-room"));
    bf_ui_kit::stat_row(
        ui,
        &i18n.tr("forces-room-uniform"),
        &i18n.tr_args(
            "forces-room-value",
            &[("uniform", n(r.uniform)), ("top", n(r.top))],
        ),
    );
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "forces-room-work",
            &[("work", n(r.at_work())), ("of_age", n(r.of_age))],
        ),
    );
    if mobilized && reserve > 0 && r.full() {
        let text = i18n.tr_args("forces-room-full", &[("reserve", arg(i18n.int(reserve)))]);
        accent(ui, &text);
    }
}

/// MU1 (`depot_ammunition`): what the market delivers of the front's ammunition, how long the
/// depot makes up the rest at this pace, and the rationing under a week of combat. True when the
/// link to the fronts, whose routes carry it, is pressed. `first`: the goods open with it, and
/// say how long it lasts and lead to the fronts.
fn ammunition(
    ui: &mut Ui,
    i18n: &I18n,
    a: &crate::forces_view::AmmunitionLine,
    first: bool,
) -> bool {
    // Short of the whole order it never reads 100 %.
    let share = |x: f64| {
        let digits = usize::from((0.995..1.0).contains(&x));
        crate::text::share_text(i18n, if x < 1.0 { x.min(0.999) } else { x }, digits)
    };
    let weeks = |x: f64| i18n.tr_args("forces-ammo-weeks", &[("weeks", arg(i18n.decimal(x, 1)))]);
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("forces-ammo"));
    if first {
        // Said at the top.
    } else if a.rationed {
        let key = if a.weeks_alone > 0.0 {
            "forces-ammo-rationed"
        } else {
            "forces-ammo-empty"
        };
        bf_ui_kit::warn(ui, &i18n.tr_args(key, &[("share", arg(share(a.share)))]));
    } else {
        bf_ui_kit::stat_row(ui, &i18n.tr("forces-ammo-available"), &share(a.share));
    }
    let met = i18n.tr_args(
        "forces-ammo-market-value",
        &[("share", arg(share(a.delivered)))],
    );
    bf_ui_kit::stat_row(ui, &i18n.tr("forces-ammo-market"), &met);
    match a.weeks_left {
        Some(w) => bf_ui_kit::stat_row(ui, &i18n.tr("forces-ammo-left"), &weeks(w)),
        None => bf_ui_kit::stat_row(ui, &i18n.tr("forces-ammo-alone"), &weeks(a.weeks_alone)),
    }
    bf_ui_kit::small(ui, &i18n.tr("forces-ammo-note"));
    if first {
        return false;
    }
    let b = bf_ui_kit::link(ui, &i18n.tr("forces-ammo-fronts"));
    b.clicked() || keys::single(ui, "forces.ammo.fronts", 'F', b.rect)
}

/// A line that asks for attention without being a danger.
fn accent(ui: &mut Ui, text: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::SMALL))
                .color(ink(ui).accent),
        )
        .wrap(),
    );
}

/// D2 (`depot_cap`): each good of the depot against the ceiling its purchases stop at.
fn depot(
    ui: &mut Ui,
    i18n: &I18n,
    cat: &bf_sim::econ::Catalogue,
    rows: &[crate::forces_view::DepotRow],
    unspent: Option<(f64, f64)>,
) {
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("forces-depot-cap"));
    for r in rows {
        let value = if r.weeks {
            i18n.tr_args(
                "forces-depot-cap-weeks",
                &[
                    ("held", arg(i18n.decimal(r.held, 1))),
                    ("top", arg(i18n.decimal(r.top, 0))),
                ],
            )
        } else if r.top > 0.0 {
            i18n.tr_args(
                "forces-depot-cap-value",
                &[
                    ("held", arg(money_short(i18n, r.held))),
                    ("top", arg(money_short(i18n, r.top))),
                ],
            )
        } else {
            i18n.tr_args(
                "forces-depot-cap-unused",
                &[("held", arg(money_short(i18n, r.held)))],
            )
        };
        let value = format!("{value}{}", depot_week(i18n, r));
        bf_ui_kit::stat_row(ui, &good_name(i18n, cat, r.good), &value);
    }
    if let Some((left, unspent)) = unspent {
        let value = i18n.tr_args(
            "forces-depot-unspent-value",
            &[
                ("unspent", arg(money_short(i18n, unspent))),
                ("left", arg(money_short(i18n, left))),
            ],
        );
        bf_ui_kit::stat_row(ui, &i18n.tr("forces-depot-unspent"), &value);
    }
    bf_ui_kit::small(ui, &i18n.tr("forces-depot-cap-note"));
    bf_ui_kit::small(ui, &i18n.tr("forces-depot-week-note"));
    if rows.iter().any(|r| r.held > r.top) {
        bf_ui_kit::small(ui, &i18n.tr("forces-depot-cap-over"));
    }
}

/// What a good of the depot gains or loses in a week, and the weeks to the ceiling at that pace.
/// A full depot only says so. Empty when the figure would read zero.
fn depot_week(i18n: &I18n, r: &crate::forces_view::DepotRow) -> String {
    if r.full() {
        return format!(" {}", i18n.tr("forces-depot-week-full"));
    }
    let amount = |x: f64| {
        if r.weeks {
            i18n.decimal(x, 1)
        } else {
            money_short(i18n, x)
        }
    };
    let week = amount(r.week.abs());
    if week == amount(0.0) {
        return String::new();
    }
    let sign = if r.week > 0.0 { "+" } else { "−" };
    let mut args = vec![("week", arg(format!("{sign}{week}")))];
    let key = if let Some(n) = r.to_top() {
        args.push(("weeks", Arg::Num(n)));
        "forces-depot-week-top"
    } else {
        "forces-depot-week"
    };
    format!(" {}", i18n.tr_args(key, &args))
}

/// Share of the men without a trade on record from which the trades show only when asked.
const MOST_UNRECORDED: f64 = 0.9;

/// A line that opens what is under it; whether it was clicked.
fn opening(ui: &mut Ui, text: &str, open: bool) -> bool {
    let row = ui.horizontal(|ui| {
        let size = egui::Vec2::splat(space::MD);
        let (at, turn) = ui.allocate_exact_size(size, egui::Sense::click());
        defence_table::arrow(ui, at.center(), open);
        bf_ui_kit::link(ui, text).clicked() || turn.clicked()
    });
    row.inner
}

/// The men in uniform by the trade they left (`call_up_from_all`).
fn came_from(ui: &mut Ui, i18n: &I18n, c: &crate::forces_view::CameFrom, open: &mut bool) {
    let mut rows: Vec<(String, i64, Option<f64>)> = c
        .trades
        .iter()
        .map(|&(i, n, share)| {
            let key = bf_sim::economy::PROFESSIONS.get(i).copied().unwrap_or("?");
            (i18n.tr(&format!("profession-{key}")), n, Some(share))
        })
        .collect();
    // The largest groups have no trade of the metropole: they come first, or the list reads as
    // if it were all.
    rows.insert(
        0,
        (i18n.tr("forces-came-from-unrecorded"), c.unrecorded, None),
    );
    rows.insert(1, (i18n.tr("forces-came-from-colonies"), c.colonies, None));
    rows.retain(|r| r.1 > 0);
    if rows.is_empty() {
        return;
    }
    bf_ui_kit::gap(ui, space::SM);
    let title = i18n.tr("forces-came-from");
    let all: i64 = rows.iter().map(|r| r.1).sum();
    let unknown = c.unrecorded as f64 / all as f64;
    if unknown >= MOST_UNRECORDED {
        // Nearly no trade to read yet: a line that says so, and opens.
        let share = [("share", arg(pct(i18n, unknown * 100.0, 0)))];
        let share = i18n.tr_args("forces-came-from-share", &share);
        if opening(ui, &format!("{title} · {share}"), *open) {
            *open = !*open;
        }
        if !*open {
            return;
        }
    } else {
        bf_ui_kit::caption(ui, &title);
    }
    // The strip may be of this week; these numbers stand still between settlements.
    let settled = match c.settled {
        Some(d) => i18n.tr_args(
            "forces-came-from-settled",
            &[("date", arg(crate::text::date_long(i18n, d)))],
        ),
        None => i18n.tr("forces-came-from-unsettled"),
    };
    let mut tip = vec![i18n.tr("forces-came-from-tip")];
    if !c.trades.is_empty() {
        tip.push(i18n.tr("forces-came-from-note"));
    }
    if c.unrecorded > 0 {
        tip.push(i18n.tr("forces-came-from-unrecorded-note"));
    }
    bf_ui_kit::small(ui, &settled).on_hover_text(bf_ui_kit::tooltip_text(&tip.join("\n\n")));
    for (name, n, share) in rows {
        let men = i18n.int(n);
        let value = match share {
            Some(s) => format!("{men} ({})", crate::text::share_text(i18n, s, 1)),
            None => men,
        };
        bf_ui_kit::stat_row(ui, &name, &value);
    }
    if c.colonies_by_trade() {
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::caption(ui, &i18n.tr("forces-came-from-colonies-by-trade")).on_hover_text(
            bf_ui_kit::tooltip_text(&i18n.tr("forces-came-from-colonies-note")),
        );
        super::state_panel::trades_in_uniform(ui, i18n, &c.colony_trades, c.colony_unrecorded);
    }
}

/// OB1 B (`call_up_by_kit`): the reserve reports only as far as the depot equips it.
fn kit(ui: &mut Ui, i18n: &I18n, equipped: Option<u64>, reserve: u64) {
    let n = |x: u64| arg(i18n.int(i64::try_from(x).unwrap_or(i64::MAX)));
    let text = match equipped {
        Some(e) if e < reserve => i18n.tr_args(
            "forces-kit-short",
            &[("equipped", n(e)), ("reserve", n(reserve))],
        ),
        Some(e) => i18n.tr_args(
            "forces-kit-enough",
            &[("equipped", n(e)), ("reserve", n(reserve))],
        ),
        None => i18n.tr("forces-kit-none-needed"),
    };
    bf_ui_kit::small(ui, &text);
}

/// OB1 A (`peace_army_budget`): the men the budget pays and, when the army is over it, the cut a
/// January makes. `by_class`: the size next January gives with 1a, whose lines already show the
/// army. `gdp`: last year's, of which the ceiling is a share.
fn budget(
    ui: &mut Ui,
    i18n: &I18n,
    b: &crate::forces_view::BudgetLine,
    by_class: Option<i64>,
    gdp: f64,
) {
    let row = |ui: &mut Ui, key: &str, value: &str| {
        bf_ui_kit::stat_row(ui, &i18n.tr(key), value);
    };
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("forces-budget"));
    let share = crate::text::pct_read(i18n, f64::from(b.mille) / 10.0);
    let pays = i18n.tr_args(
        "forces-budget-pays-value",
        &[("afford", arg(i18n.int(b.afford))), ("share", arg(share))],
    );
    row(ui, "forces-budget-pays", &pays);
    if by_class.is_none() {
        row(ui, "forces-by-class-here", &i18n.int(b.here));
    }
    let cost = money_short(i18n, b.per_man_year);
    row(ui, "forces-budget-cost", &cost);
    let army = b.here as f64 * b.per_man_year;
    let army = i18n.tr_args(
        "forces-budget-army-value",
        &[
            ("cost", arg(money_short(i18n, army))),
            ("share", arg(of_gdp(i18n, army, gdp))),
        ],
    );
    row(ui, "forces-budget-army", &army);
    if b.here <= b.afford {
        return;
    }
    row(ui, "forces-budget-step", &i18n.int(b.step));
    let over = i18n.tr_args(
        "forces-budget-over",
        &[("next", arg(i18n.int(by_class.unwrap_or(b.floor()))))],
    );
    bf_ui_kit::warn(ui, &over);
    bf_ui_kit::small(ui, &i18n.tr("forces-budget-note"));
}

/// 1a (`peace_army_by_class`): the army in peace grows or shrinks toward the class the law
/// takes, at most a class a January; with 3b, the room the class that leaves gives.
fn by_class(ui: &mut Ui, i18n: &I18n, b: &crate::forces_view::ByClassLine) {
    let n = |x: i64| arg(i18n.int(x));
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("forces-by-class"));
    let months = i18n.tr_args(
        "forces-by-class-months-value",
        &[("months", Arg::Num(f64::from(b.months)))],
    );
    for (key, value) in [
        ("forces-by-class-here", i18n.int(b.here)),
        ("forces-by-class-target", i18n.int(b.target)),
        ("forces-by-class-age", i18n.int(b.class)),
        ("forces-by-class-months", months),
    ] {
        bf_ui_kit::stat_row(ui, &i18n.tr(key), &value);
    }
    let change = arg(if b.next >= b.here {
        format!("+{}", i18n.int(b.next - b.here))
    } else {
        format!("−{}", i18n.int(b.here - b.next))
    });
    // At the law's size, or held there by the class that leaves, next January has no number to
    // show: a sentence says why.
    let moves = b.held_by_budget || (b.target != b.here && b.next != b.here);
    if moves {
        let next = i18n.tr_args(
            "forces-by-class-next-value",
            &[("next", n(b.next)), ("change", change)],
        );
        bf_ui_kit::stat_row(ui, &i18n.tr("forces-by-class-next"), &next);
    }
    if let Some(later) = b.later.filter(|_| moves) {
        let januaries = Arg::Num(crate::forces_view::JANUARIES as f64);
        let label = i18n.tr_args("forces-by-class-later", &[("januaries", januaries)]);
        bf_ui_kit::stat_row(ui, &label, &i18n.int(later));
        // Today's size stands at the January before the next one.
        let sizes = std::iter::once(b.here).chain(b.ahead.iter().copied());
        let points: Vec<(i32, f64)> = (b.next_year - 1..).zip(sizes.map(|x| x as f64)).collect();
        let note = i18n.tr_args(
            "forces-by-class-chart",
            &[("januaries", Arg::Num(b.ahead.len() as f64))],
        );
        let floor = b.here as f64 * 0.05;
        bf_ui_kit::Trend::toward(points, b.target as f64, vec![note], floor, |v| {
            i18n.compact(v)
        })
        .show(ui);
    }
    if let Some(room) = b.room {
        bf_ui_kit::stat_row(ui, &i18n.tr("forces-by-class-room"), &i18n.int(room));
    }
    if b.held_by_budget {
        // OB1 A holds it under what the class gives.
        bf_ui_kit::small(ui, &i18n.tr("forces-by-class-budget"));
    } else if b.target == b.here {
        bf_ui_kit::small(ui, &i18n.tr("forces-by-class-there"));
    } else if b.next == b.here {
        bf_ui_kit::small(ui, &i18n.tr("forces-by-class-stuck"));
    }
    if b.room.is_some() {
        bf_ui_kit::small(ui, &i18n.tr("forces-by-class-refill"));
    }
}

/// The reserve by cohort (switch `reserve_cohorts`): the total, the length of service and the
/// years in the reserve, what could be put under arms, and each year's class with its men and
/// training, youngest first.
fn reserve(ui: &mut Ui, i18n: &I18n, s: &crate::forces_view::ServiceView) {
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("reserve-title"));
    let service = if s.law_months == 0 {
        i18n.tr("reserve-no-conscription")
    } else if s.serving_months > s.law_months {
        i18n.tr_args(
            "reserve-service-shortening",
            &[
                ("law", Arg::Num(f64::from(s.law_months))),
                ("now", Arg::Num(f64::from(s.serving_months))),
                ("years", Arg::Num(f64::from(s.reserve_years))),
            ],
        )
    } else if s.serving_months != s.law_months {
        i18n.tr_args(
            "reserve-service-moving",
            &[
                ("law", Arg::Num(f64::from(s.law_months))),
                ("now", Arg::Num(f64::from(s.serving_months))),
                ("years", Arg::Num(f64::from(s.reserve_years))),
            ],
        )
    } else {
        i18n.tr_args(
            "reserve-service",
            &[
                ("months", Arg::Num(f64::from(s.law_months))),
                ("years", Arg::Num(f64::from(s.reserve_years))),
            ],
        )
    };
    let reserve = s.reserve as i64;
    let line = bf_ui_kit::small(ui, &service);
    if s.law_months == 0 && !s.cohorts.is_empty() {
        // Classes without conscription: those the country had in 1925.
        line.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("reserve-from-1925")));
    }
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("reserve-mobilizable")).on_hover_text(bf_ui_kit::tooltip_text(
        &i18n.tr("reserve-mobilizable-note"),
    ));
    for (key, value) in [
        ("reserve-in-service", s.mobilizable - reserve),
        ("reserve-trained", reserve),
        ("reserve-total", s.mobilizable),
    ] {
        bf_ui_kit::stat_row(ui, &i18n.tr(key), &i18n.int(value));
    }
    if s.cohorts.is_empty() {
        return;
    }
    let size = |c: &(i32, u64, f64)| i18n.compact_short(c.1 as f64);
    let (first, last) = (&s.cohorts[0], &s.cohorts[s.cohorts.len() - 1]);
    if s.cohorts.len() == 1 || s.cohorts.iter().any(|c| size(c) != size(first)) {
        cohort_bars(ui, i18n, &s.cohorts);
        return;
    }
    // Bars of one height compare nothing: a line, with the training of the two ends in the tip.
    let years = [
        ("n", arg(s.cohorts.len().to_string())),
        ("from", arg(last.0.to_string())),
        ("to", arg(first.0.to_string())),
    ];
    let each = i18n.tr_args("reserve-classes-each", &[("men", arg(size(first)))]);
    let tip = format!(
        "{}\n{}\n\n{}",
        cohort_said(i18n, first),
        cohort_said(i18n, last),
        i18n.tr("reserve-youngest-first")
    );
    bf_ui_kit::stat_row_label(ui, &i18n.tr_args("reserve-classes-alike", &years), &each)
        .on_hover_text(bf_ui_kit::tooltip_text(&tip));
}

fn cohort_said(i18n: &I18n, (year, men, training): &(i32, u64, f64)) -> String {
    let men = i64::try_from(*men).unwrap_or(i64::MAX);
    i18n.tr_args(
        "reserve-class-said",
        &[
            ("year", arg(year.to_string())),
            ("men", arg(i18n.int(men))),
            ("share", arg(pct(i18n, training * 100.0, 0))),
        ],
    )
}

/// Height of the bars of the classes, and of the line of years under them.
const COHORT_H: f32 = 84.0;
const COHORT_YEAR_H: f32 = 18.0;
/// The widest a class stands, and the least with its year or its men written.
const COHORT_W: f32 = 76.0;
const COHORT_TEXT_W: f32 = 44.0;

/// The classes of the reserve as bars of their men, the year each left service under it, the
/// youngest at the right; the training is in the tip of each.
fn cohort_bars(ui: &mut Ui, i18n: &I18n, cohorts: &[(i32, u64, f64)]) {
    use bf_ui_kit::theme::sans;
    use bf_ui_kit::tokens::size;
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("reserve-by-year"))
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("reserve-youngest-first")));
    let small = sans(size::SMALL);
    let text_h = ui.fonts_mut(|f| f.row_height(&small));
    let size = egui::vec2(ui.available_width(), text_h + COHORT_H + COHORT_YEAR_H);
    let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let wide = (area.width() / cohorts.len() as f32).min(COHORT_W);
    let most = cohorts.iter().map(|c| c.1).max().unwrap_or(0).max(1);
    // Every class is written where it has the room, else one in so many.
    let every = (COHORT_TEXT_W / wide).ceil().max(1.0) as usize;
    let base = area.top() + text_h + COHORT_H;
    for (i, cohort @ (year, men, _)) in cohorts.iter().rev().enumerate() {
        let left = area.left() + i as f32 * wide;
        let cell = egui::Rect::from_min_max(
            egui::pos2(left, area.top()),
            egui::pos2(left + wide, area.bottom()),
        );
        let id = ui.make_persistent_id(("reserve-cohort", year));
        let response = ui.interact(cell, id, egui::Sense::hover());
        let men = i64::try_from(*men).unwrap_or(i64::MAX);
        let said = cohort_said(i18n, cohort);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
        let inks = ink(ui);
        let high = COHORT_H * (men as f64 / most as f64) as f32;
        let bar = egui::Rect::from_min_max(
            egui::pos2(left + 1.0, base - high.max(1.0)),
            egui::pos2(left + wide - 1.0, base),
        );
        let tint = if response.hovered() {
            inks.accent_hover
        } else {
            inks.accent
        };
        let round = bf_ui_kit::tokens::radius::HAIR;
        ui.painter().rect_filled(bar, round, tint);
        // Counted from the youngest: its own year is always written.
        if (cohorts.len() - 1 - i).is_multiple_of(every) {
            let middle = egui::Align2::CENTER_BOTTOM;
            let x = cell.center().x;
            let muted = inks.text_muted;
            let value = i18n.compact_short(men as f64);
            let p = ui.painter();
            p.text(
                egui::pos2(x, bar.top()),
                middle,
                value,
                small.clone(),
                muted,
            );
            let year = year.to_string();
            p.text(
                egui::pos2(x, area.bottom()),
                middle,
                year,
                small.clone(),
                muted,
            );
        }
        response.on_hover_text(bf_ui_kit::tooltip_text(&said));
    }
    let rule = egui::Stroke::new(1.0, ink(ui).border);
    ui.painter().hline(area.x_range(), base, rule);
}

/// A number of a table.
fn number(ui: &mut Ui, text: String) {
    let font = bf_ui_kit::figure(ui, egui::TextStyle::Body.resolve(ui.style()));
    ui.label(egui::RichText::new(text).font(font));
}

/// The order being made in the forces tab, and the step to confirm a large one or a cancellation.
#[derive(Clone, Debug, Default)]
pub struct OrdersUi {
    /// The page of the folder on show.
    pub page: Page,
    /// The technology tree led here: the programme has the way back.
    pub from_research: bool,
    /// The gauges scroll with the page: the window is too low to keep them in sight.
    pub strip_scrolls: bool,
    /// Unit key picked.
    pub unit: Option<String>,
    /// Elements to order (0 reads as 1).
    pub count: u32,
    pub colonial: bool,
    /// A large order waits for its second click.
    pub confirming: bool,
    /// The queue index whose cancellation waits for its second click.
    pub cancel: Option<u32>,
    /// The order the table led to, marked in the queue, and whether it is still to be scrolled to.
    pub sought: Option<(u32, bool)>,
    /// What the first page shows, and the filter, the open lines and the marks of its table.
    pub step: Step,
    pub table: super::defence_table::TableUi,
    /// The line of the government's own purchases is open.
    pub threat_open: bool,
    /// The trades the men left are open, where most of the men have none on record.
    pub trades_open: bool,
    /// The nuclear programme's rare decision waiting for its second click: `true` the test,
    /// `false` the end.
    pub programme_confirm: Option<bool>,
    /// The forces as they stood when a disband was sent: the step waits for the simulation to
    /// carry it out before taking another (the formations' indices move).
    pub disband_sent: Option<crate::forces_view::Stock>,
    /// The composition being set: wheels and tracks per mille, while "fixed by the government"
    /// is being edited.
    pub composition: Option<[u16; 2]>,
    /// FN6: the school's share being set, per mille (`Some(None)`: back to the rule), until the
    /// simulation applies it.
    pub school: Option<Option<u16>>,
    /// The second step of passing a treaty cap by type (AL3) is open.
    pub breach_confirm: bool,
    /// The second step of passing it in secret (AL5) is open.
    pub secret_confirm: bool,
    /// AL10: the host just chosen (`None`: at home), until the view shows it.
    pub abroad_sent: Option<Option<String>>,
}

pub(super) fn good_name(i18n: &I18n, cat: &bf_sim::econ::Catalogue, g: u16) -> String {
    cat.goods
        .get(g as usize)
        .map_or_else(String::new, |x| i18n.tr(&format!("good-{}", x.key)))
}

/// Most elements one order takes.
const MAX_COUNT: u32 = 200;

/// The queue of orders and the order to make, below the table.
pub fn orders(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let Some(f) = cx.snap.forces.as_deref() else {
        return;
    };
    let Some(view) = &f.orders else {
        return;
    };
    bf_ui_kit::heading(ui, &i18n.tr("orders-title"))
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("orders-rule")));
    let room = money_short(i18n, view.spare_week.max(0.0));
    bf_ui_kit::stat_row_label(ui, &i18n.tr("orders-room"), &room)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("orders-room-tip")));
    bf_ui_kit::gap(ui, space::SM);
    // With orders under way, the queue and its Cancel come before the catalogue.
    let models = |r: &crate::orders_view::OrderRow| {
        let other = |unit: &str, g: Option<u8>| unit == r.unit && g.is_some() && g != r.generation;
        r.generation.is_some_and(|g| g > 1)
            || view.rows.iter().any(|x| other(&x.unit, x.generation))
            || f.rows.iter().any(|x| other(&x.unit, Some(x.generation)))
    };
    let several: Vec<bool> = view.rows.iter().map(models).collect();
    let queued = !view.rows.is_empty();
    for part in [queued, !queued] {
        if part {
            bf_ui_kit::heading(ui, &i18n.tr("orders-queue"));
            queue(ui, i18n, view, &several, cx.orders, cx.tag, cx.commands);
        } else {
            new_order(ui, i18n, view, cx.orders, cx.tag, cx.commands);
        }
        bf_ui_kit::gap(ui, space::MD);
    }
    if !super::defence_folder::orders(ui, cx, view.threat.as_ref())
        && let Some(t) = &view.threat
    {
        let open = &mut cx.orders.threat_open;
        threat(ui, i18n, t, open, cx.tag, cx.commands);
    }
}

/// IU2: the orders by the threat, a lever of the government (off at first): what it orders this
/// January at the threat ratio, under a line that opens, and the switch on the line itself.
fn threat(
    ui: &mut Ui,
    i18n: &I18n,
    t: &crate::orders_view::ThreatOrders,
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
            defence_table::arrow(ui, at.center(), *open);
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
        bf_ui_kit::small(ui, &threat_detail(i18n, t, t.on));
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

/// What is ordered in January at the threat ratio, or (`on` false) would be.
pub(super) fn threat_detail(i18n: &I18n, t: &crate::orders_view::ThreatOrders, on: bool) -> String {
    let pm = |x: u32| crate::text::pct_read(i18n, f64::from(x) / 10.0);
    i18n.tr_args(
        if on {
            "orders-threat-detail-on"
        } else {
            "orders-threat-detail-off"
        },
        &[
            ("share", arg(pm(t.share.share))),
            ("room", arg(pct(i18n, t.share.room * 100.0, 2))),
            ("cap", arg(pm(t.cap))),
            ("ratio", arg(pm(t.share.ratio))),
            ("full", arg(pm(t.full))),
        ],
    )
}

pub(super) fn unit_name(i18n: &I18n, unit: &str) -> String {
    i18n.tr(&format!("unit-{unit}"))
}

/// What `elements` of a type are, in men, ships or aircraft.
pub(super) fn amount(i18n: &I18n, domain: Domain, elements: f64, men_each: u32) -> String {
    let n = |x: f64| i18n.int(x.round() as i64);
    match domain {
        Domain::Land => i18n.tr_args(
            "orders-amount-men",
            &[("men", arg(n(elements * f64::from(men_each))))],
        ),
        Domain::Sea => i18n.tr_args(
            "orders-amount-ships",
            &[("n", arg(n(elements))), ("count", Arg::Num(elements))],
        ),
        Domain::Air => i18n.tr_args(
            "orders-amount-aircraft",
            &[("n", arg(n(elements))), ("count", Arg::Num(elements))],
        ),
        Domain::Strategic => i18n.tr_args(
            "orders-amount-weapons",
            &[("n", arg(n(elements))), ("count", Arg::Num(elements))],
        ),
    }
}

fn queue(
    ui: &mut Ui,
    i18n: &I18n,
    view: &crate::orders_view::OrdersView,
    // By row: the type has more than one model, and the generation tells which.
    several: &[bool],
    st: &mut OrdersUi,
    tag: &str,
    commands: &mut Vec<GameCommand>,
) {
    if view.rows.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("orders-none"));
        return;
    }
    for (r, several) in view.rows.iter().zip(several) {
        order_row(ui, i18n, view, r, *several, st);
        if r.no_maker {
            bf_ui_kit::warn(ui, &i18n.tr("orders-no-maker"));
        }
        if r.waiting_weeks > 0 {
            bf_ui_kit::warn(
                ui,
                &i18n.tr_args(
                    if view.at_war {
                        "orders-waiting-war"
                    } else {
                        "orders-waiting"
                    },
                    &[
                        ("weeks", arg(r.waiting_weeks.to_string())),
                        ("count", Arg::Num(f64::from(r.waiting_weeks))),
                    ],
                ),
            );
        }
        if st.cancel != Some(r.index) {
            continue;
        }
        ui.horizontal(|ui| {
            bf_ui_kit::small(ui, &i18n.tr("orders-cancel-explain"));
            let yes = Button::danger(&i18n.tr("orders-cancel-yes"))
                .size(ButtonSize::Small)
                .show(ui);
            if yes.clicked() || keys::single(ui, "orders.cancel.yes", 'Y', yes.rect) {
                commands.push(GameCommand::CancelOrder {
                    tag: tag.to_owned(),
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
        bf_ui_kit::gap(ui, space::XS);
    }
}

/// The cancel at the end of an order's line.
const CANCEL_W: f32 = 92.0;
/// Columns of [`order_row`] after the name: what was delivered, the bar, its share and the month.
const ORDER_COLUMNS: [f32; 4] = [96.0, 120.0, 52.0, 110.0];

/// An order in one line: how many are in, how far the rest is, the month it ends and its cancel.
/// How it is delivered and where it is bought are in the tip.
fn order_row(
    ui: &mut Ui,
    i18n: &I18n,
    view: &crate::orders_view::OrdersView,
    r: &crate::orders_view::OrderRow,
    several: bool,
    st: &mut OrdersUi,
) {
    use crate::orders_view::Progress;
    use bf_ui_kit::theme::{sans, sans_semibold};
    use bf_ui_kit::tokens::{control, radius, size};
    let mut name = unit_name(i18n, &r.unit);
    if let Some(g) = r.generation.filter(|_| several) {
        name = i18n.tr_args(
            "orders-generation",
            &[("unit", arg(name)), ("generation", arg(g.to_string()))],
        );
    }
    if r.colonial {
        name = i18n.tr_args("orders-colonial-unit", &[("unit", arg(name))]);
    }
    let whole = |x: f64| arg(i18n.decimal(x, 0));
    let delivered = [("done", whole(r.delivered)), ("ordered", whole(r.ordered))];
    let delivered = i18n.tr_args("orders-delivered", &delivered);
    let share = match r.progress {
        Progress::Raising { reported } => reported,
        Progress::Building { built } => built,
    };
    let said_share = pct(i18n, share * 100.0, 0);
    let by = r.weeks.and(r.expected).map(|m| month_year(i18n, m));
    // No room in the ceiling: no date can be promised.
    let stuck = by.is_none() && r.weeks.is_some() && view.spare_week <= 0.0 && !r.no_maker;
    let month = match &by {
        Some(month) => month.clone(),
        None if stuck => i18n.tr("orders-no-forecast-short"),
        None => "—".into(),
    };
    let left = r.ordered - r.delivered;
    let args = |key: &str| {
        let month = by.clone().unwrap_or_default();
        let args = [
            ("share", arg(said_share.clone())),
            ("n", Arg::Num(left)),
            ("left", whole(left)),
            ("month", arg(month)),
        ];
        i18n.tr_args(key, &args)
    };
    let mut tip = vec![match (&r.progress, &by) {
        (Progress::Raising { .. }, _) => args("orders-raising"),
        (Progress::Building { .. }, Some(_)) => args("orders-building-by"),
        (Progress::Building { .. }, None) => args("orders-building"),
    }];
    if stuck {
        tip.push(i18n.tr("orders-no-forecast"));
    }
    if !r.abroad.is_empty() {
        // Where the equipment comes from, when the country does not make it.
        let names = r.abroad.iter().take(3);
        let names: Vec<String> = names.map(|t| country_name(i18n, t)).collect();
        let more = r.abroad.len().saturating_sub(3);
        tip.push(i18n.tr_args(
            "orders-abroad",
            &[
                ("makers", arg(names.join(", "))),
                ("more", Arg::Num(more as f64)),
            ],
        ));
    }
    ui.horizontal(|ui| {
        let cancel = i18n.tr("orders-cancel");
        // The button is drawn after the line, at its end.
        let room = ui.available_width() - CANCEL_W - space::MD;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(room, control::HEIGHT_SM), egui::Sense::hover());
        let said = format!("{name}: {delivered}, {said_share}, {month}");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
        let inks = ink(ui);
        if let Some((_, scroll)) = st.sought.as_mut().filter(|(i, _)| *i == r.index) {
            if std::mem::take(scroll) {
                ui.scroll_to_rect(rect, Some(egui::Align::Center));
            }
            ui.painter()
                .rect_filled(rect, radius::HAIR, inks.accent_soft);
        }
        let y = rect.center().y;
        let put = |text: &str, font: egui::FontId, tint, x: f32, room: f32| {
            let at = egui::pos2(x, y);
            super::journal::put_line(ui, text, (font, tint), at, egui::Align::Min, room);
        };
        let small = sans(size::BODY);
        let typed = bf_ui_kit::figure(ui, sans_semibold(size::BODY));
        let mut x = rect.right() - ORDER_COLUMNS.iter().sum::<f32>();
        let start = rect.left() + space::XS;
        let strong = sans_semibold(size::BODY);
        put(&name, strong, inks.text, start, x - start - space::MD);
        put(
            &delivered,
            small.clone(),
            inks.text_muted,
            x,
            ORDER_COLUMNS[0],
        );
        x += ORDER_COLUMNS[0];
        let bar = egui::Rect::from_min_size(
            egui::pos2(x, y - 3.0),
            egui::vec2(ORDER_COLUMNS[1] - space::MD, 6.0),
        );
        super::gov_ui::share_bar(ui, bar, share as f32, inks.accent, true);
        x += ORDER_COLUMNS[1];
        put(&said_share, typed, inks.text, x, ORDER_COLUMNS[2]);
        x += ORDER_COLUMNS[2];
        put(&month, small, inks.text_muted, x, ORDER_COLUMNS[3]);
        response.on_hover_text(bf_ui_kit::tooltip_text(&tip.join("\n")));
        let id = format!("orders.cancel.{}", r.index);
        let b = Button::secondary(&cancel)
            .size(ButtonSize::Small)
            .width(CANCEL_W)
            .enabled(st.cancel != Some(r.index))
            .show(ui);
        if b.clicked() || keys::item(ui, 'C', id, &(r.index + 1).to_string(), b.rect) {
            st.cancel = Some(r.index);
        }
    });
}

fn new_order(
    ui: &mut Ui,
    i18n: &I18n,
    view: &crate::orders_view::OrdersView,
    st: &mut OrdersUi,
    tag: &str,
    commands: &mut Vec<GameCommand>,
) {
    let filter = st.table.filter;
    ui.horizontal(|ui| {
        bf_ui_kit::heading(ui, &i18n.tr("orders-new"));
        let Some(d) = filter else {
            return;
        };
        // The filter came from the table, which this step hides: the way out of it is here.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let domain = [("domain", arg(i18n.tr(domain_key(d))))];
            if bf_ui_kit::link(ui, &i18n.tr_args("orders-all-types", &domain)).clicked() {
                st.table.filter = None;
            }
        });
    });
    // A type nobody in the world makes yet is not an order anyone can place.
    let shown =
        |o: &&crate::orders_view::Orderable| !o.unknown && filter.is_none_or(|d| d == o.domain);
    if view.orderable.iter().filter(shown).count() == 0 {
        bf_ui_kit::muted(ui, &i18n.tr("orders-nothing"));
        return;
    }
    // The type, grouped by domain.
    let mut k = 0usize;
    for domain in [Domain::Land, Domain::Sea, Domain::Air, Domain::Strategic] {
        let of: Vec<&crate::orders_view::Orderable> = view
            .orderable
            .iter()
            .filter(shown)
            .filter(|o| o.domain == domain)
            .collect();
        if of.is_empty() {
            continue;
        }
        bf_ui_kit::caption(ui, &i18n.tr(domain_key(domain)));
        // Each type keeps the number of its shortcut; those nobody sells come last, together.
        let first = k + 1;
        k += of.len();
        let (none, made): (Vec<_>, Vec<_>) = (first..).zip(of).partition(|(_, o)| o.no_maker);
        for (list, unmade) in [(made, false), (none, true)] {
            if list.is_empty() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                if unmade {
                    bf_ui_kit::small(ui, &i18n.tr("orders-no-maker-short"));
                }
                for (k, o) in list {
                    let label = unit_name(i18n, &o.unit);
                    let b = if st.unit.as_deref() == Some(o.unit.as_str()) {
                        Button::primary(&label)
                    } else if unmade {
                        Button::ghost(&label)
                    } else {
                        Button::secondary(&label)
                    }
                    .size(ButtonSize::Small)
                    .show(ui);
                    let id = format!("orders.unit.{}", o.unit);
                    if b.clicked() || keys::item(ui, 'U', id, &k.to_string(), b.rect) {
                        st.unit = Some(o.unit.clone());
                        st.confirming = false;
                    }
                }
            });
        }
    }
    let Some(o) = st
        .unit
        .as_deref()
        .and_then(|u| view.orderable.iter().filter(shown).find(|o| o.unit == u))
    else {
        bf_ui_kit::small(ui, &i18n.tr("orders-pick"));
        return;
    };
    if o.no_maker {
        // Said before the click, not after: the order would be refused.
        bf_ui_kit::warn(ui, &i18n.tr("orders-no-maker"));
        return;
    }
    let count = st.count.max(1);
    bf_ui_kit::gap(ui, space::SM);
    ui.horizontal(|ui| {
        ui.label(i18n.tr("orders-count"));
        let d = super::gov_ui::stepper_typed(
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
        if let Some(to) = super::gov_ui::step_to(d, count as i32, 1, 1.0, 1, MAX_COUNT as i32) {
            st.count = to as u32;
            st.confirming = false;
        }
        ui.label(amount(i18n, o.domain, f64::from(count), o.men));
    });
    if view.colonies {
        ui.horizontal(|ui| {
            if bf_ui_kit::toggle(ui, &mut st.colonial).changed() {
                st.confirming = false;
            }
            ui.label(i18n.tr("orders-colonial"));
        });
    }
    // What it costs: to build, and every year after.
    let build = o.build_cost * f64::from(count);
    let yearly = o.yearly_cost() * f64::from(count);
    bf_ui_kit::stat_row(ui, &i18n.tr("orders-cost-build"), &money_short(i18n, build));
    let share = if view.military_year > 0.0 {
        i18n.tr_args(
            "orders-cost-yearly-share",
            &[
                ("money", arg(money_short(i18n, yearly))),
                (
                    "share",
                    arg(crate::text::pct_read(
                        i18n,
                        yearly / view.military_year * 100.0,
                    )),
                ),
            ],
        )
    } else {
        money_short(i18n, yearly)
    };
    bf_ui_kit::stat_row(ui, &i18n.tr("orders-cost-yearly"), &share);
    let lead = match o.training_weeks {
        Some(t) => i18n.tr_args(
            "orders-lead-land",
            &[
                ("weeks", arg(o.weeks.to_string())),
                ("training", arg(t.to_string())),
            ],
        ),
        None => i18n.tr_args("orders-lead-build", &[("weeks", arg(o.weeks.to_string()))]),
    };
    bf_ui_kit::stat_row(ui, &i18n.tr("orders-lead"), &lead);
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "orders-yearly-parts",
            &[
                ("pay", arg(money_short(i18n, o.pay_year * f64::from(count)))),
                (
                    "upkeep",
                    arg(money_short(i18n, o.upkeep_year * f64::from(count))),
                ),
            ],
        ),
    );
    // AL1–AL3: a treaty cap by type on it.
    if let Some(cap) = o.cap {
        arms_cap(ui, i18n, &cap, count, st, tag, commands);
        // AL10: where the secret breach is made.
        if let (true, Some(s), Some(a)) = (cap.allowed, cap.secret, view.abroad.as_ref()) {
            where_lines(ui, i18n, &s, a, st, tag, commands);
        }
    }
    let large = crate::orders_view::is_large(o, count, view.military_year);
    let order = GameCommand::OrderForces {
        tag: tag.to_owned(),
        unit: o.unit.clone(),
        elements: count,
        colonial: view.colonies && st.colonial,
    };
    if st.confirming && large {
        bf_ui_kit::warn(
            ui,
            &i18n.tr_args(
                "orders-confirm",
                &[
                    (
                        "amount",
                        arg(amount(i18n, o.domain, f64::from(count), o.men)),
                    ),
                    ("unit", arg(unit_name(i18n, &o.unit))),
                    ("build", arg(money_short(i18n, build))),
                    ("yearly", arg(share.clone())),
                ],
            ),
        );
        ui.horizontal(|ui| {
            let yes = Button::primary(&i18n.tr("orders-confirm-yes"))
                .size(ButtonSize::Medium)
                .show(ui);
            if yes.clicked() || keys::single(ui, "orders.yes", 'Y', yes.rect) {
                commands.push(order.clone());
                st.confirming = false;
            }
            let no = Button::ghost(&i18n.tr("orders-confirm-no"))
                .size(ButtonSize::Medium)
                .show(ui);
            if no.clicked() || keys::single(ui, "orders.no", 'N', no.rect) {
                st.confirming = false;
            }
        });
        return;
    }
    let b = Button::primary(&i18n.tr("orders-place"))
        .size(ButtonSize::Medium)
        .show(ui);
    if b.clicked() || keys::single(ui, "orders.place", 'O', b.rect) {
        if large {
            st.confirming = true;
        } else {
            commands.push(order);
        }
    }
}

/// The generation and how far the readiness is from the next step, in one line.
pub fn generation_line(i18n: &I18n, a: &crate::army_view::ArmyView) -> String {
    let n = |x: u32| i18n.int(i64::from(x));
    if a.generation >= 3 {
        i18n.tr_args(
            "army-third",
            &[("total", arg(n(a.total))), ("down", arg(n(a.down)))],
        )
    } else {
        i18n.tr_args(
            "army-second",
            &[
                ("total", arg(n(a.total))),
                ("up", arg(n(a.up))),
                ("short", arg(n(a.short_of_up()))),
            ],
        )
    }
}

/// The army's generation (`docs/war.pt-BR.md`, "Geração do exército"): the readiness on a bar
/// with the two thresholds.
fn army(ui: &mut Ui, i18n: &I18n, a: &crate::army_view::ArmyView) {
    bf_ui_kit::heading(ui, &i18n.tr("army-heading"))
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("army-basis")));
    ui.add(
        egui::Label::new(
            egui::RichText::new(generation_line(i18n, a))
                .font(bf_ui_kit::theme::sans_medium(bf_ui_kit::tokens::size::BODY)),
        )
        .wrap(),
    );
    // The readiness out of 1,000, a light tick where it falls back, a gold one where it moves up.
    let width = ui.available_width().min(420.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::hover());
    let share = a.total.min(1000) as f32 / 1000.0;
    super::gov_ui::share_bar(ui, rect, share, ink(ui).accent, true);
    let p = ui.painter();
    for (t, c) in [(a.down, ink(ui).text_muted), (a.up, ink(ui).accent_hover)] {
        let x = rect.left() + rect.width() * (t.min(1000) as f32 / 1000.0);
        p.vline(x, rect.expand(3.0).y_range(), egui::Stroke::new(1.5, c));
    }
}

/// Each term of the readiness with its points and what holds it back; what the country does in
/// peace to move it is the tip. True when the way to the orders was clicked.
fn army_terms(ui: &mut Ui, i18n: &I18n, a: &crate::army_view::ArmyView, orders: bool) -> bool {
    use crate::army_view::HoldView;
    let mut go = false;
    bf_ui_kit::caption(ui, &i18n.tr("army-terms"));
    for t in &a.terms {
        let taken = t.key == "central_control";
        if taken && t.points == 0 && t.hold.is_none() {
            continue;
        }
        let value = i18n.tr_args(
            if taken {
                "army-points-taken"
            } else {
                "army-points"
            },
            &[
                ("points", arg(i18n.int(i64::from(t.points)))),
                ("most", arg(i18n.int(i64::from(t.most)))),
            ],
        );
        let does = i18n.tr(&format!("army-do-{}", t.key));
        bf_ui_kit::stat_row_label(ui, &i18n.tr(&format!("army-term-{}", t.key)), &value)
            .on_hover_text(bf_ui_kit::tooltip_text(&does));
        let Some(h) = &t.hold else {
            continue;
        };
        // What the player can do about it is the tip.
        if let HoldView::SchoolWithoutDoctrine(stage) = h {
            let name = [(
                "stage",
                arg(i18n.tr(&format!("tech-stage-{stage}")).to_lowercase()),
            )];
            let key = if *stage == "unknown" {
                "army-hold-school-unknown"
            } else {
                "army-hold-school-stage"
            };
            bf_ui_kit::small(ui, &i18n.tr_args(key, &name))
                .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr_args(h.key(), &name)));
            continue;
        }
        let args: Vec<(&str, Arg<'_>)> = match h {
            HoldView::RegimeChange { years_left } => vec![
                ("years", arg(years_left.to_string())),
                ("count", Arg::Num(f64::from(*years_left))),
            ],
            _ => Vec::new(),
        };
        accent(ui, &i18n.tr_args(h.key(), &args));
        if orders && t.key == "motorization" {
            go |= bf_ui_kit::link(ui, &i18n.tr("defence-to-orders")).clicked();
        }
    }
    go
}

/// FN6: a step of the school's share, per mille.
const SCHOOL_STEP: u16 = 10;

/// FN6: the staff school as a line of the military budget: the rule (a class of a career's
/// share of the corps a year, at no cost) or the government's share, in steps of 1 %, with
/// what it costs a week and how fast the class comes out.
fn school(
    ui: &mut Ui,
    i18n: &I18n,
    s: &crate::army_view::SchoolView,
    tag: &str,
    st: &mut OrdersUi,
    commands: &mut Vec<GameCommand>,
) {
    // What the player set wins over the view until the tick applies it.
    if st.school == Some(s.fixed) {
        st.school = None;
    }
    let wanted = st.school.unwrap_or(s.fixed);
    let pc = |x: u16| pct(i18n, f64::from(x) / 10.0, 0);
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("school-title"));
    let mut fixed = wanted.is_some();
    let (changed, rects) = bf_ui_kit::lever_header(
        ui,
        &i18n.tr("school-lever"),
        &mut fixed,
        &i18n.tr("lever-rule"),
        &i18n.tr("lever-fixed"),
    );
    let mut typed = false;
    for (rect, (key, on)) in rects.into_iter().zip([("rule", false), ("fixed", true)]) {
        if keys::item(ui, 'O', format!("forces.school.{key}"), key, rect) && fixed != on {
            fixed = on;
            typed = true;
        }
    }
    if changed || typed {
        let share = fixed.then_some(wanted.unwrap_or(s.reference));
        st.school = Some(share);
        commands.push(GameCommand::SetOfficerSchool {
            tag: tag.to_owned(),
            share,
        });
    }
    bf_ui_kit::lever_rule_line(
        ui,
        &i18n.tr_args(
            "school-rule-line",
            &[("years", arg(s.career_years.to_string()))],
        ),
        fixed.then(|| i18n.tr("school-fixed-note")).as_deref(),
    );
    if fixed {
        let now = wanted.unwrap_or(s.reference);
        let d = super::gov_ui::control_row(ui, &i18n.tr("school-share"), |ui| {
            super::gov_ui::stepper_typed(
                ui,
                &pc(now),
                super::gov_ui::step_width(ui, &[pc(1000)]),
                &i18n.tr("school-step-tip"),
                now > 0,
                now < 1000,
                super::gov_ui::StepTips {
                    family: 'O',
                    id: "forces.school.share",
                    row: 0,
                },
                super::gov_ui::typed_int(i18n, i64::from(now / 10), 0, 100),
            )
        });
        let share = match d {
            super::gov_ui::StepOut::Step(d) if d < 0 => Some(now.saturating_sub(SCHOOL_STEP)),
            super::gov_ui::StepOut::Step(_) => Some((now + SCHOOL_STEP).min(1000)),
            super::gov_ui::StepOut::Set(x) => Some(((x.max(0.0) * 10.0) as u16).min(1000)),
            super::gov_ui::StepOut::None => None,
        };
        if let Some(share) = share {
            st.school = Some(Some(share));
            commands.push(GameCommand::SetOfficerSchool {
                tag: tag.to_owned(),
                share: Some(share),
            });
        }
        let speed = s.speed(now);
        let cost = s.room_week * f64::from(now) / 1000.0;
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                if now == 0 {
                    "school-none"
                } else {
                    "school-pace"
                },
                &[
                    ("cost", arg(money_short(i18n, cost))),
                    ("speed", arg(i18n.decimal(speed, 1))),
                    ("max", arg(i18n.int(i64::from(s.max_speed)))),
                    (
                        "at",
                        arg(pc((u32::from(s.reference) * s.max_speed).min(1000) as u16)),
                    ),
                ],
            ),
        );
    }
    bf_ui_kit::small(ui, &i18n.tr("school-note"));
}

/// The treaty's unit of a category by type, as a count ("50 tanks").
pub fn arms_units(i18n: &I18n, cat: bf_sim::treaty::ArmsCategory, n: i64) -> String {
    i18n.tr_args(
        &format!("arms-units-{}", arms_key(cat)),
        &[("n", arg(i18n.int(n))), ("count", Arg::Num(n as f64))],
    )
}

fn arms_key(cat: bf_sim::treaty::ArmsCategory) -> &'static str {
    use bf_sim::treaty::ArmsCategory as A;
    match cat {
        A::Armor => "armor",
        A::Aircraft => "aircraft",
        A::Submarines => "submarines",
        A::Artillery => "artillery",
        A::Army => "army",
        A::CapitalShips => "capital_ships",
        A::Carriers => "carriers",
    }
}

/// A treaty cap by type on the type being ordered (AL1–AL3): the cap and what the country has,
/// in the treaty's unit; an order past it is cut to it, unless the player confirms, in two
/// steps, that the country goes past it (`AllowArmsBreach`, a restore point first).
fn arms_cap(
    ui: &mut Ui,
    i18n: &I18n,
    cap: &crate::orders_view::ArmsCap,
    count: u32,
    st: &mut OrdersUi,
    tag: &str,
    commands: &mut Vec<GameCommand>,
) {
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "orders-arms-cap",
            &[
                ("cap", arg(arms_units(i18n, cap.category, cap.cap))),
                (
                    "held",
                    arg(arms_units(i18n, cap.category, cap.held + cap.ordered)),
                ),
            ],
        ),
    );
    if cap.allowed {
        match &cap.secret {
            Some(s) => secret_lines(ui, i18n, s),
            None => {
                bf_ui_kit::small(ui, &i18n.tr("orders-arms-allowed"));
            }
        }
        return;
    }
    let kept = cap.kept(count);
    if kept >= count {
        return;
    }
    bf_ui_kit::warn(
        ui,
        &i18n.tr_args(
            "orders-arms-cut",
            &[
                ("kept", arg(kept.to_string())),
                ("count", Arg::Num(f64::from(kept))),
            ],
        ),
    );
    if st.breach_confirm {
        match confirm_step(
            ui,
            i18n,
            "orders-arms-breach-explain",
            "orders-arms-breach-yes",
            "orders.arms.breach",
        ) {
            Some(true) => {
                commands.push(GameCommand::AllowArmsBreach {
                    tag: tag.to_owned(),
                    category: cap.category,
                });
                st.breach_confirm = false;
            }
            Some(false) => st.breach_confirm = false,
            None => {}
        }
    } else if st.secret_confirm {
        // AL5: in secret, no public breach until the evidence is found.
        match confirm_step(
            ui,
            i18n,
            "orders-arms-secret-explain",
            "orders-arms-secret-yes",
            "orders.arms.secret",
        ) {
            Some(true) => {
                commands.push(GameCommand::ConcealArmsBreach {
                    tag: tag.to_owned(),
                    category: cap.category,
                });
                st.secret_confirm = false;
            }
            Some(false) => st.secret_confirm = false,
            None => {}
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

/// A cap passed in secret (AL5, AL8, AL9): the evidence, the months hidden, the chance of being
/// found this month (higher while a control commission works), and whether the others suspect.
fn secret_lines(ui: &mut Ui, i18n: &I18n, s: &crate::orders_view::Secret) {
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "orders-arms-secret-state",
            &[
                ("evidence", arg(pct(i18n, s.evidence * 100.0, 0))),
                ("months", arg(s.months.to_string())),
                ("count", Arg::Num(f64::from(s.months))),
            ],
        ),
    );
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            if s.inspected {
                "orders-arms-secret-chance-inspected"
            } else if s.blind {
                "orders-arms-secret-chance-blind"
            } else {
                "orders-arms-secret-chance"
            },
            &[("chance", arg(crate::text::pct_read(i18n, s.chance * 100.0)))],
        ),
    );
    if s.suspected_by > 0 {
        bf_ui_kit::warn(
            ui,
            &i18n.tr_args(
                "orders-arms-secret-suspected",
                &[("count", Arg::Num(s.suspected_by as f64))],
            ),
        );
    }
}

/// AL10: where the secret breaches are made, at home or on the territory of a partner that gives
/// the country a military cooperation clause in force, with the evidence a month in each place;
/// `GameCommand::ArmsAbroad`. The choice is the country's, for all its secret breaches.
fn where_lines(
    ui: &mut Ui,
    i18n: &I18n,
    s: &crate::orders_view::Secret,
    a: &crate::orders_view::Abroad,
    st: &mut OrdersUi,
    tag: &str,
    commands: &mut Vec<GameCommand>,
) {
    // What the player chose wins over the view until the simulation carries it out.
    if st.abroad_sent.as_ref() == Some(&a.host) {
        st.abroad_sent = None;
    }
    let now = st.abroad_sent.clone().unwrap_or_else(|| a.host.clone());
    bf_ui_kit::caption(ui, &i18n.tr("orders-arms-where"));
    let month = |x: f64| crate::text::pct_read(i18n, x * 100.0);
    let mut choice: Option<Option<String>> = None;
    let home = ui.radio(
        now.is_none(),
        i18n.tr_args(
            "orders-arms-where-home",
            &[("evidence", arg(month(s.home_month)))],
        ),
    );
    if home.clicked() || keys::item(ui, 'W', "orders.arms.where.home".into(), "0", home.rect) {
        choice = Some(None);
    }
    for (i, (h, party)) in a.hosts.iter().enumerate() {
        let e = if *party { s.home_month } else { s.abroad_month };
        let r = ui.radio(
            now.as_deref() == Some(h.as_str()),
            i18n.tr_args(
                if *party {
                    "orders-arms-where-host-party"
                } else {
                    "orders-arms-where-host"
                },
                &[
                    ("country", arg(country_name(i18n, h))),
                    ("article", arg(crate::text::country_article(i18n, h))),
                    ("named", arg(crate::text::with_article(i18n, h))),
                    ("evidence", arg(month(e))),
                ],
            ),
        );
        if r.clicked()
            || keys::item(
                ui,
                'W',
                format!("orders.arms.where.{h}"),
                &(i + 1).to_string(),
                r.rect,
            )
        {
            choice = Some(Some(h.clone()));
        }
    }
    // A host whose clause lapsed: the breach still sits there, growing as at home.
    if let Some(h) = &a.host
        && !a.host_cooperates
    {
        bf_ui_kit::warn(
            ui,
            &i18n.tr_args(
                "orders-arms-where-lapsed",
                &[
                    ("country", arg(country_name(i18n, h))),
                    ("article", arg(crate::text::country_article(i18n, h))),
                    ("named", arg(crate::text::with_article(i18n, h))),
                ],
            ),
        );
    }
    if a.hosts.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("orders-arms-where-none"));
    } else {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                if a.commission_blind {
                    "orders-arms-where-note-blind"
                } else {
                    "orders-arms-where-note"
                },
                &[("share", arg(pct(i18n, f64::from(a.per_mille) / 10.0, 0)))],
            ),
        );
    }
    if let Some(c) = choice
        && c != now
    {
        commands.push(GameCommand::ArmsAbroad {
            tag: tag.to_owned(),
            host: c.clone(),
        });
        st.abroad_sent = Some(c);
    }
}

/// IA10, the standard of 1925: the army makes good only the share of land equipment it had in
/// 1925 until it modernizes, by a newer generation of a type or the doctrine at the industrial
/// stage; what the budget buys beyond it goes to the depot.
pub fn standard(ui: &mut Ui, i18n: &I18n, s: &crate::forces_view::StandardLine) {
    let doctrine = s.doctrine_key.as_ref().map_or_else(
        || i18n.tr("forces-standard-doctrine"),
        |k| i18n.tr(&format!("tech-{k}")),
    );
    if s.modern {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args("forces-standard-over", &[("doctrine", arg(doctrine))]),
        );
        return;
    }
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "forces-standard",
            &[
                ("share", arg(pct(i18n, s.share * 100.0, 0))),
                ("doctrine", arg(doctrine)),
            ],
        ),
    );
}
