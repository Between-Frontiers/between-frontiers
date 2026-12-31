//! The tariff by good, in the government's trade tab: a search that finds a good without opening
//! its category, filters that add up (short, from abroad, not made here, fixed), an order, and the
//! rate applied at once to what is shown. With nothing asked, the goods stay in their categories.
//!
//! What it says of the effect is what the simulation does (`docs/trade.pt-BR.md`, section 13): the
//! rate brings revenue and, where the country has plants of its own, moves purchases between them
//! and the foreign ones. It does not change the price plants pay.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::customs::TariffTable;
use bf_ui_kit::theme::{sans, sans_medium};
use bf_ui_kit::tokens::{control, radius, size, space};
use bf_ui_kit::{Button, ButtonSize, figure, ink};
use egui::{RichText, Sense, Ui, vec2};
use laplace_schelling::Fixed;

use super::budget::{WEEKS, pct};
use super::gov_ui::{self, StepOut, StepTips, Typed, step_width, stepper_typed, typed_range};
use super::government::TabContext;
use super::list_tools;
use super::tariffs::{
    GAP, ROW_H, arg, body, cell, faint, money_col, number, rate, text_cell, text_w,
};
use crate::good_situation::{Situation, limits};
use crate::goods_view::GoodRow;
use crate::keys;
use crate::tariff_view::{Category, GoodLine, TariffView, good_rate};
use crate::text::{folded, money_short};

/// A good's rate: steps of one percentage point, from zero to 200 %; a tenth may be typed.
const RATE_STEP: i32 = 10;
const RATE_MAX: i32 = 2000;
/// The situation's column, and the least the name keeps.
const SITUATION_W: f32 = 136.0;
const NAME_W: f32 = 150.0;

/// What a good has to be to stay in the list; those picked add up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Short,
    Abroad,
    NotMade,
    Fixed,
}

const MARKS: [(Mark, &str); 4] = [
    (Mark::Short, "goods-short"),
    (Mark::Abroad, "goods-abroad"),
    (Mark::NotMade, "tariff-goods-not-made"),
    (Mark::Fixed, "tariff-goods-fixed"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Sort {
    #[default]
    Category,
    Imports,
    Revenue,
    Rate,
    Name,
}

const SORTS: [(Sort, &str); 5] = [
    (Sort::Category, "tariff-goods-by-category"),
    (Sort::Imports, "tariff-col-net-imports"),
    (Sort::Revenue, "tariff-col-revenue"),
    (Sort::Rate, "tariff-col-rate"),
    (Sort::Name, "list-tools-name"),
];

/// What the player asked of the list.
#[derive(Clone, Debug, Default, PartialEq)]
struct Asked {
    query: String,
    marks: [bool; MARKS.len()],
    category: Option<String>,
    sort: Sort,
}

impl Asked {
    /// Whether some goods may be out of the list.
    fn narrows(&self) -> bool {
        !self.query.trim().is_empty() || self.marks.contains(&true) || self.category.is_some()
    }
}

/// The goods' state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoodsUi {
    asked: Asked,
    page: usize,
    /// The category open, by key: one at a time, so the page stays short.
    open: Option<String>,
    /// The rate "Apply" sets, per mille; the mean of the goods it is for until moved.
    apply: Option<u16>,
    /// A good to be led to: from the goods of the economy.
    seek: Option<u16>,
    /// The good found, marked in its row.
    found: Option<u16>,
    /// Frames in which the row of the good found is still brought into sight.
    bring: u8,
    /// The good found opens its rate to be typed.
    edit: bool,
    /// The list as it was drawn, for what was asked: it does not move under the pointer, where a
    /// second click would reach another good.
    held: Option<(Asked, Vec<u16>)>,
    /// Where the list was drawn.
    at: Option<egui::Rect>,
}

impl GoodsUi {
    /// Opened on `good`, its row in sight.
    pub fn on(good: u16) -> Self {
        Self {
            seek: Some(good),
            ..Self::default()
        }
    }
}

/// The government's change of some goods' rates; `None`: back to the rule.
type Set<'a> = dyn FnMut(&mut TariffTable, Vec<u16>, Option<u16>) + 'a;

/// A good with what the screen says of it.
#[derive(Clone, Copy)]
struct Line<'a> {
    good: &'a GoodLine,
    key: &'a str,
    category: &'a str,
    /// How it stands in the country's market; `None` for a good nobody makes, asks for or trades.
    market: Option<&'a GoodRow>,
}

/// Widths of the columns: the name takes what is left. A narrow window leaves out what is made and
/// then the situation, which the name tells under the pointer.
struct Cols {
    name: f32,
    situation: Option<f32>,
    made: Option<f32>,
    imports: f32,
    revenue: f32,
    step_value: f32,
    stepper: f32,
    back: f32,
}

fn per_mille(r: Fixed) -> i32 {
    (r.to_f64_lossy() * 1000.0).round() as i32
}

/// A per-mille rate rounded to the step, inside the limits.
fn to_step(r: Fixed) -> u16 {
    let v = (r.to_f64_lossy() * 1000.0 / f64::from(RATE_STEP)).round() as i32 * RATE_STEP;
    v.clamp(0, RATE_MAX) as u16
}

/// "26 %", "26,3 %".
fn step_text(i18n: &I18n, pm: i32) -> String {
    pct(i18n, f64::from(pm) / 10.0, u8::from(pm % 10 != 0).into())
}

fn rate_typed(i18n: &I18n, pm: i32) -> Typed {
    let max = f64::from(RATE_MAX) / 10.0;
    Typed {
        current: f64::from(pm) / 10.0,
        min: 0.0,
        max,
        decimals: 1,
        range: typed_range(i18n, &pct(i18n, 0.0, 0), &pct(i18n, max, 0)),
        hint: i18n.tr("step-typed-hint"),
    }
}

/// The rate a stepper asks for.
fn stepped(out: StepOut, pm: i32) -> Option<u16> {
    match out {
        StepOut::Step(d) => Some((pm + d * RATE_STEP).clamp(0, RATE_MAX) as u16),
        StepOut::Set(v) => Some((v * 10.0).round() as u16),
        StepOut::None => None,
    }
}

fn good_name(i18n: &I18n, key: &str) -> String {
    i18n.tr(&format!("good-{key}"))
}

/// The words that give a good back to whoever holds it while the government fixes none: its
/// folder, or the rule.
fn back_key(folders: bool) -> &'static str {
    if folders {
        "folder-give-back"
    } else {
        "tariff-back-to-rule"
    }
}

/// The rate a good goes back to.
fn back_tip(i18n: &I18n, v: &TariffView) -> egui::WidgetText {
    let rate = step_text(i18n, per_mille(v.rule));
    bf_ui_kit::tooltip_text(&i18n.tr_args("tariff-back-tip", &[("rate", Arg::Str(&rate))]))
}

fn cols(ui: &Ui, i18n: &I18n, folders: bool) -> Cols {
    let imports = money_col(ui, i18n, "tariff-col-net-imports");
    let revenue = money_col(ui, i18n, "tariff-col-revenue");
    let made = money_col(ui, i18n, "tariff-col-made");
    let step_value = step_width(ui, &[pct(i18n, 188.8, 1)]);
    // − and + are small buttons beside the value.
    let stepper = step_value + 2.0 * (control::HEIGHT_SM + space::XS) + 4.0;
    let back =
        text_w(ui, &i18n.tr(back_key(folders)), sans_medium(size::LABEL)).ceil() + space::LG * 2.0;
    let mut left = ui.available_width() - (imports + revenue + stepper + back + 4.0 * GAP);
    let mut room = |w: f32| {
        (left - w - GAP >= NAME_W).then(|| {
            left -= w + GAP;
            w
        })
    };
    let situation = room(SITUATION_W);
    let made = situation.and_then(|_| room(made));
    Cols {
        name: left.max(96.0),
        situation,
        made,
        imports,
        revenue,
        step_value,
        stepper,
        back,
    }
}

/// A year of a good's imports and of what its rate would collect on them.
fn good_year(v: &TariffView, table: &TariffTable, g: &GoodLine) -> (f64, f64) {
    let (imports, revenue) = v.week_of(table, g);
    (imports * WEEKS, revenue * WEEKS)
}

fn money_or_dash(i18n: &I18n, v: f64) -> String {
    if v > 0.0 {
        money_short(i18n, v)
    } else {
        "—".into()
    }
}

fn has(mark: Mark, l: &Line<'_>, table: &TariffTable) -> bool {
    match mark {
        Mark::Short => l.market.is_some_and(|m| m.situation == Situation::Short),
        Mark::Abroad => l
            .market
            .is_some_and(|m| m.imports > 0.0 && m.imports >= limits::ABROAD * m.asked),
        Mark::NotMade => l.market.is_none_or(|m| m.made <= 0.0),
        Mark::Fixed => table.good(usize::from(l.good.good)).is_some(),
    }
}

/// The goods that answer what was asked, in its order; equals keep the catalogue's.
fn kept(
    i18n: &I18n,
    v: &TariffView,
    lines: &[Line<'_>],
    asked: &Asked,
    table: &TariffTable,
) -> Vec<u16> {
    let q = folded(asked.query.trim());
    let mut rows: Vec<(&Line<'_>, String)> = lines
        .iter()
        .filter(|l| asked.category.as_deref().is_none_or(|c| c == l.category))
        .filter(|l| {
            MARKS
                .iter()
                .zip(asked.marks)
                .all(|((m, _), on)| !on || has(*m, l, table))
        })
        .map(|l| (l, folded(&good_name(i18n, l.key))))
        .filter(|(_, n)| q.is_empty() || n.contains(&q))
        .collect();
    let year = |l: &Line<'_>| good_year(v, table, l.good);
    let at = |l: &Line<'_>| good_rate(table, v.rule, usize::from(l.good.good));
    match asked.sort {
        // What begins with the words searched comes first: it is what Enter goes to.
        Sort::Category if !q.is_empty() => rows.sort_by_key(|(_, n)| !n.starts_with(&q)),
        Sort::Category => {}
        Sort::Imports => rows.sort_by(|a, b| year(b.0).0.total_cmp(&year(a.0).0)),
        Sort::Revenue => rows.sort_by(|a, b| year(b.0).1.total_cmp(&year(a.0).1)),
        Sort::Rate => rows.sort_by_key(|(l, _)| std::cmp::Reverse(at(l))),
        Sort::Name => rows.sort_by(|a, b| a.1.cmp(&b.1)),
    }
    rows.into_iter().map(|(l, _)| l.good.good).collect()
}

pub(super) fn show(
    ui: &mut Ui,
    cx: &mut TabContext<'_>,
    v: &TariffView,
    folders: bool,
    table: &mut TariffTable,
    set: &mut Set<'_>,
) {
    let i18n = cx.i18n;
    let mut st = std::mem::take(&mut cx.tariffs.goods);
    let goods = cx.snap.goods.clone();
    let catalogue = cx.catalogue;
    let lines: Vec<Line<'_>> = v
        .categories
        .iter()
        .flat_map(|c| c.goods.iter().map(move |g| (c, g)))
        .map(|(c, g)| Line {
            good: g,
            key: &catalogue.goods[usize::from(g.good)].key,
            category: &c.key,
            market: goods
                .as_ref()
                .and_then(|m| m.goods.iter().find(|r| r.good == g.good)),
        })
        .collect();
    // Led here: the good's category, whole and open.
    if let Some(good) = st.seek.take()
        && let Some(l) = lines.iter().find(|l| l.good.good == good)
    {
        st = GoodsUi {
            open: Some(l.category.to_owned()),
            found: Some(good),
            bring: 3,
            ..GoodsUi::default()
        };
    }
    bf_ui_kit::small(ui, &i18n.tr("tariff-goods-effect"))
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("tariff-goods-effect-tip")));
    let enter = tools(ui, i18n, v, &lines, goods.is_some(), table, &mut st);
    let flat = st.asked.narrows() || st.asked.sort != Sort::Category;
    let cols = cols(ui, i18n, folders);
    if flat {
        let shown = held(ui, i18n, v, &lines, table, &mut st);
        if enter && let Some(&first) = shown.first() {
            st.found = Some(first);
            st.edit = true;
            st.bring = 3;
            st.page = 0;
        }
        if shown.is_empty() {
            if list_tools::none(ui, i18n, "tariff-goods", &i18n.tr("goods-none")) {
                st.asked = Asked::default();
            }
        } else {
            apply(ui, i18n, v, &shown, folders, table, set, &mut st);
            let total = shown.len();
            let mut page = st.page;
            let range = list_tools::pages(ui, i18n, "tariff-goods", total, &mut page);
            st.page = page;
            header(ui, i18n, &cols);
            let top = ui.cursor().min;
            for (row, good) in shown[range].iter().enumerate() {
                if let Some(l) = lines.iter().find(|l| l.good.good == *good) {
                    line(ui, cx, v, l, row, &cols, folders, table, set, &mut st);
                }
            }
            st.at = Some(egui::Rect::from_min_max(
                top,
                egui::pos2(ui.max_rect().right(), ui.cursor().min.y),
            ));
        }
    } else {
        st.held = None;
        header(ui, i18n, &cols);
        for c in &v.categories {
            if !category(ui, i18n, v, c, &cols, table, &mut st) {
                continue;
            }
            let goods: Vec<u16> = c.goods.iter().map(|g| g.good).collect();
            apply(ui, i18n, v, &goods, folders, table, set, &mut st);
            for (row, l) in lines.iter().filter(|l| l.category == c.key).enumerate() {
                line(ui, cx, v, l, row, &cols, folders, table, set, &mut st);
            }
            bf_ui_kit::gap(ui, space::XS);
        }
    }
    cx.tariffs.goods = st;
}

/// The goods to list. While the pointer is over them, or a rate is being typed, they stay as they
/// were drawn: a rate that changes would send its row elsewhere, and the next click to another.
fn held(
    ui: &Ui,
    i18n: &I18n,
    v: &TariffView,
    lines: &[Line<'_>],
    table: &TariffTable,
    st: &mut GoodsUi,
) -> Vec<u16> {
    let over = st.at.is_some_and(|r| {
        ui.input(|i| i.pointer.hover_pos())
            .is_some_and(|p| r.contains(p))
    });
    let busy = over || ui.memory(|m| m.focused().is_some());
    if let Some((asked, goods)) = &st.held
        && busy
        && *asked == st.asked
    {
        return goods.clone();
    }
    if st.held.as_ref().is_none_or(|(asked, _)| *asked != st.asked) {
        st.page = 0;
        st.apply = None;
    }
    let goods = kept(i18n, v, lines, &st.asked, table);
    st.held = Some((st.asked.clone(), goods.clone()));
    goods
}

/// The search, the filters with how many goods each would leave, the category and the order. True
/// when Enter was pressed in the search.
fn tools(
    ui: &mut Ui,
    i18n: &I18n,
    v: &TariffView,
    lines: &[Line<'_>],
    market: bool,
    table: &TariffTable,
    st: &mut GoodsUi,
) -> bool {
    let mut enter = false;
    ui.horizontal_wrapped(|ui| {
        bf_ui_kit::small(ui, &i18n.tr("goods-search"));
        let field = ui.add(
            egui::TextEdit::singleline(&mut st.asked.query)
                .id(egui::Id::unique("tariff-goods-search"))
                .font(sans(size::BODY))
                .hint_text(i18n.tr("tariff-goods-search-hint"))
                .desired_width(200.0)
                .event_filter(bf_ui_kit::ESCAPE_KEPT),
        );
        bf_ui_kit::leave_on_escape(ui, &field);
        enter = field.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && !st.asked.query.trim().is_empty();
        if keys::single(ui, "list.tariff-goods.search", 'F', field.rect) {
            field.request_focus();
        }
        menu(
            ui,
            "tariff-goods-category",
            &mut st.asked.category,
            std::iter::once((None, i18n.tr("goods-category-any")))
                .chain(v.categories.iter().map(|c| {
                    let name = i18n.tr(&format!("good-category-{}", c.key));
                    (Some(c.key.clone()), name)
                }))
                .collect(),
        );
        bf_ui_kit::small(ui, &i18n.tr("goods-sort"));
        menu(
            ui,
            "tariff-goods-sort",
            &mut st.asked.sort,
            SORTS.map(|(s, id)| (s, i18n.tr(id))).to_vec(),
        );
    });
    ui.horizontal_wrapped(|ui| {
        for (k, (mark, id)) in MARKS.iter().enumerate() {
            // How the market stands is read once a month: before it, only what was fixed is known.
            if !market && *mark != Mark::Fixed {
                continue;
            }
            // How many there would be with this filter and the rest of what is asked.
            let mut with = st.asked.clone();
            with.marks[k] = true;
            let n = kept(i18n, v, lines, &with, table).len();
            let label = format!("{} ({n})", i18n.tr(id));
            let on = st.asked.marks[k];
            let b = if on {
                Button::primary(&label)
            } else {
                Button::secondary(&label)
            }
            .size(ButtonSize::Small)
            .show(ui);
            if b.clicked()
                || keys::item(
                    ui,
                    'E',
                    format!("gov.tariff.show.{k}"),
                    &(k + 1).to_string(),
                    b.rect,
                )
            {
                st.asked.marks[k] = !on;
            }
        }
        let left = kept(i18n, v, lines, &st.asked, table).len();
        bf_ui_kit::small(ui, &list_tools::count(i18n, left, lines.len()));
    });
    bf_ui_kit::gap(ui, space::XS);
    enter
}

fn menu<T: PartialEq + Clone>(ui: &mut Ui, id: &str, now: &mut T, options: Vec<(T, String)>) {
    let word = |t: &str| RichText::new(t).font(sans(size::SMALL));
    let at = options.iter().find(|(o, _)| o == now);
    egui::ComboBox::from_id_salt(id)
        .selected_text(word(at.map_or("", |(_, w)| w)))
        .show_ui(ui, |ui| {
            for (o, w) in &options {
                if ui.selectable_label(o == now, word(w)).clicked() {
                    *now = o.clone();
                }
            }
        });
}

fn header(ui: &mut Ui, i18n: &I18n, c: &Cols) {
    let sum = |ui: &mut Ui, w: f32, id: &str, tip: &str| {
        cell(ui, w, true, |ui| {
            ui.add(egui::Label::new(faint(ui, i18n.tr(id))).truncate())
                .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(tip)));
        });
    };
    ui.horizontal(|ui| {
        text_cell(ui, c.name, false, faint(ui, i18n.tr("tariff-col-good")));
        if let Some(w) = c.situation {
            text_cell(ui, w, false, faint(ui, i18n.tr("goods-col-situation")));
        }
        if let Some(w) = c.made {
            sum(ui, w, "tariff-col-made", "tariff-made-tip");
        }
        sum(
            ui,
            c.imports,
            "tariff-col-net-imports",
            "tariff-imports-tip",
        );
        sum(
            ui,
            c.revenue,
            "tariff-col-revenue",
            "tariff-revenue-col-tip",
        );
        text_cell(ui, c.stepper, false, faint(ui, i18n.tr("tariff-col-rate")));
    });
}

/// "26,0 %" or "26,0 % a 40,0 %", and how many goods are fixed.
fn category_summary(
    i18n: &I18n,
    v: &TariffView,
    c: &Category,
    table: &TariffTable,
) -> (String, String) {
    let rates = || (c.goods.iter()).map(|g| good_rate(table, v.rule, usize::from(g.good)));
    let lo = rates().min().unwrap_or(v.rule);
    let hi = rates().max().unwrap_or(v.rule);
    let range = if lo == hi {
        rate(i18n, lo)
    } else {
        i18n.tr_args(
            "tariff-range",
            &[("low", arg(rate(i18n, lo))), ("high", arg(rate(i18n, hi)))],
        )
    };
    let fixed = c
        .goods
        .iter()
        .filter(|g| table.good(usize::from(g.good)).is_some())
        .count();
    if fixed == 0 {
        return (range.clone(), range);
    }
    let count = i18n.tr_args(
        "tariff-fixed-count",
        &[
            ("n", Arg::Num(fixed as f64)),
            ("of", Arg::Num(c.goods.len() as f64)),
        ],
    );
    (format!("{range} · {count}"), range)
}

/// A category's head, clicked to open it; whether it is open.
fn category(
    ui: &mut Ui,
    i18n: &I18n,
    v: &TariffView,
    c: &Category,
    cols: &Cols,
    table: &TariffTable,
    st: &mut GoodsUi,
) -> bool {
    let open = st.open.as_deref() == Some(c.key.as_str());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let name = i18n.tr(&format!("good-category-{}", c.key));
    let head = format!("{name} ({})", c.goods.len());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &head));
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, radius::SM, ink(ui).hover);
    }
    // The disclosure triangle: down when open, right when closed.
    let at = rect.left_center() + vec2(space::XS + 5.0, 0.0);
    let tri = if open {
        vec![
            at + vec2(-5.0, -3.0),
            at + vec2(5.0, -3.0),
            at + vec2(0.0, 4.0),
        ]
    } else {
        vec![
            at + vec2(-3.0, -5.0),
            at + vec2(4.0, 0.0),
            at + vec2(-3.0, 5.0),
        ]
    };
    painter.add(egui::Shape::convex_polygon(
        tri,
        ink(ui).text_muted,
        egui::Stroke::NONE,
    ));
    painter.text(
        rect.left_center() + vec2(space::XS + 16.0, 0.0),
        egui::Align2::LEFT_CENTER,
        &head,
        sans_medium(size::BODY),
        ink(ui).text,
    );
    // The year's imports and revenue sit in their columns; the range of rates and the goods fixed
    // are over the rates, the count left out where it would not fit.
    let extra = |w: Option<f32>| w.map_or(0.0, |w| w + GAP);
    let imports_right =
        rect.left() + cols.name + extra(cols.situation) + extra(cols.made) + GAP + cols.imports;
    let revenue_right = imports_right + GAP + cols.revenue;
    let rates_left = revenue_right + GAP;
    let (full, range) = category_summary(i18n, v, c, table);
    let fits = text_w(ui, &full, sans(size::SMALL)) <= rect.right() - rates_left;
    painter.text(
        egui::pos2(rates_left, rect.center().y),
        egui::Align2::LEFT_CENTER,
        if fits { &full } else { &range },
        sans(size::SMALL),
        ink(ui).text_muted,
    );
    let (imports, revenue) = c
        .goods
        .iter()
        .map(|g| good_year(v, table, g))
        .fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
    for (x, value, tip) in [
        (imports_right, imports, "tariff-imports-tip"),
        (revenue_right, revenue, "tariff-revenue-col-tip"),
    ] {
        let at = painter.text(
            egui::pos2(x, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            money_or_dash(i18n, value),
            figure(ui, sans(size::BODY)),
            ink(ui).text,
        );
        // Under the pointer the number tells its sum; the click stays with the row.
        ui.interact(at, resp.id.with(tip), Sense::hover())
            .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(tip)));
    }
    let typed = keys::item(ui, 'K', format!("gov.tariff.cat.{}", c.key), &c.key, rect);
    if resp.clicked() || typed {
        st.open = (!open).then(|| c.key.clone());
        st.apply = None;
        st.found = None;
    }
    open
}

/// One rate for all of `goods`, how many they are said on the button, and back to the rule.
#[allow(clippy::too_many_arguments)]
fn apply(
    ui: &mut Ui,
    i18n: &I18n,
    v: &TariffView,
    goods: &[u16],
    folders: bool,
    table: &mut TariffTable,
    set: &mut Set<'_>,
    st: &mut GoodsUi,
) {
    let mean = {
        let sum: Fixed = goods
            .iter()
            .map(|&g| good_rate(table, v.rule, usize::from(g)))
            .sum();
        sum / goods.len().max(1) as i64
    };
    let pm = i32::from(st.apply.unwrap_or_else(|| to_step(mean)));
    let count = [("n", Arg::Num(goods.len() as f64))];
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(i18n.tr("tariff-goods-one-rate"))
                .font(sans(size::BODY))
                .color(ink(ui).text_muted),
        );
        let out = stepper_typed(
            ui,
            &step_text(i18n, pm),
            step_width(ui, &[pct(i18n, 188.8, 1)]),
            &i18n.tr("tariff-rate-limits"),
            pm > 0,
            pm < RATE_MAX,
            StepTips {
                family: 'G',
                id: "gov.tariff.group",
                row: 0,
            },
            rate_typed(i18n, pm),
        );
        if let Some(to) = stepped(out, pm) {
            st.apply = Some(to);
        }
        let b = Button::secondary(&i18n.tr_args("tariff-goods-apply", &count))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() || keys::item(ui, 'G', "gov.tariff.group.apply".into(), "a", b.rect) {
            set(table, goods.to_vec(), Some(pm as u16));
        }
        let fixed: Vec<u16> = goods
            .iter()
            .copied()
            .filter(|&g| table.good(usize::from(g)).is_some())
            .collect();
        let any = !fixed.is_empty();
        let b = Button::ghost(&i18n.tr(back_key(folders)))
            .size(ButtonSize::Small)
            .enabled(any)
            .show(ui)
            .on_hover_text(back_tip(i18n, v));
        let typed = any && keys::item(ui, 'G', "gov.tariff.group.rule".into(), "r", b.rect);
        if b.clicked() || typed {
            set(table, fixed, None);
        }
    });
}

/// How the good stands, its production and why, under the name.
fn name_tip(i18n: &I18n, l: &Line<'_>) -> String {
    let Some(m) = l.market else {
        return i18n.tr("tariff-goods-no-market");
    };
    let mut tip = super::goods_table::situation_text(i18n, m);
    let why = super::goods_table::why_text(i18n, m);
    if !why.is_empty() {
        tip = format!("{tip}. {why}");
    }
    let made = [("value", arg(money_short(i18n, m.made)))];
    format!(
        "{tip}.\n{}\n\n{}",
        i18n.tr_args("tariff-goods-made", &made),
        i18n.tr("tariff-goods-open")
    )
}

#[allow(clippy::too_many_arguments)]
fn line(
    ui: &mut Ui,
    cx: &mut TabContext<'_>,
    v: &TariffView,
    l: &Line<'_>,
    row: usize,
    cols: &Cols,
    folders: bool,
    table: &mut TariffTable,
    set: &mut Set<'_>,
    st: &mut GoodsUi,
) {
    let i18n = cx.i18n;
    let good = l.good.good;
    let gi = usize::from(good);
    let found = st.found == Some(good);
    if found {
        let at = ui.cursor().min;
        let rect = egui::Rect::from_min_size(at, vec2(ui.available_width(), ROW_H));
        bf_ui_kit::picked_row(ui, rect);
        if st.bring > 0 {
            st.bring -= 1;
            ui.scroll_to_rect(rect, Some(egui::Align::Center));
            ui.ctx().request_repaint();
        }
    }
    ui.horizontal(|ui| {
        cell(ui, cols.name, false, |ui| {
            ui.add_space(space::LG);
            let name = good_name(i18n, l.key);
            let resp = if l.market.is_some() {
                let resp = bf_ui_kit::link_plain(ui, &name);
                if resp.clicked() {
                    *cx.open_good = Some(good);
                }
                resp
            } else {
                ui.add(egui::Label::new(body(ui, name)).truncate())
            };
            resp.on_hover_text(bf_ui_kit::tooltip_text(&name_tip(i18n, l)));
        });
        if let Some(w) = cols.situation {
            let text = l.market.map_or_else(
                || "—".to_owned(),
                |m| super::goods_table::situation_text(i18n, m),
            );
            let short = l.market.is_some_and(|m| m.situation == Situation::Short);
            let mut text = RichText::new(text)
                .font(sans(size::SMALL))
                .color(ink(ui).text_muted);
            if short {
                text = text.color(ink(ui).danger);
            }
            text_cell(ui, w, false, text);
        }
        if let Some(w) = cols.made {
            let made = l.market.map_or(0.0, |m| m.made);
            text_cell(ui, w, true, number(ui, money_or_dash(i18n, made)));
        }
        let (imports, revenue) = good_year(v, table, l.good);
        for (w, value) in [(cols.imports, imports), (cols.revenue, revenue)] {
            text_cell(ui, w, true, number(ui, money_or_dash(i18n, value)));
        }
        cell(ui, cols.stepper, false, |ui| {
            // The rate in force, the rule's or the one fixed: changing it fixes it.
            let pm = per_mille(good_rate(table, v.rule, gi));
            let id = format!("gov.tariff.good.{}", l.key);
            let value = step_text(i18n, pm);
            // Not in the frame of the Enter that found it, which would close the field again.
            if found && st.edit && !ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                st.edit = false;
                gov_ui::open_typed(ui, &id, row, &value);
            }
            let out = stepper_typed(
                ui,
                &value,
                cols.step_value,
                &i18n.tr("tariff-rate-limits"),
                pm > 0,
                pm < RATE_MAX,
                StepTips {
                    family: 'S',
                    id: &id,
                    row,
                },
                rate_typed(i18n, pm),
            );
            if let Some(to) = stepped(out, pm) {
                set(table, vec![good], Some(to));
            }
        });
        cell(ui, cols.back, false, |ui| {
            if table.good(gi).is_some() {
                let b = Button::ghost(&i18n.tr(back_key(folders)))
                    .size(ButtonSize::Small)
                    .show(ui)
                    .on_hover_text(back_tip(i18n, v));
                let id = format!("gov.tariff.good.{}.rule", l.key);
                if b.clicked() || keys::item(ui, 'R', id, l.key, b.rect) {
                    set(table, vec![good], None);
                }
            }
        });
    });
}
