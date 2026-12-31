//! The economy window's goods tab: how each good of the player's market stands against what the
//! country asks for (`goods_view`), what is made here, imported, missing or left over, the price and
//! the reason. It opens on what is most lacking; filtered by standing, by category and by name. A
//! good clicked opens its numbers, who makes and who takes it, with the ways on: the buildings tab,
//! the works with the building picked, and the map of the states that lack a local good.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::balance::{BLANK, Balance, BalanceRow, Columns, Standing, balance_key};
use bf_ui_kit::theme::sans;
use bf_ui_kit::tokens::{color, radius, size, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::{Ui, vec2};

use super::list_tools;
use crate::good_situation::{Situation, Trend, Why, limits};
use crate::goods_view::{GoodRow, GoodsView};
use crate::keys;
use crate::text::{folded, money_short};

const ROW: f32 = 26.0;
const SCROLL_GUTTER: f32 = 14.0;
/// Width of the search with its label.
const SEARCH_W: f32 = 270.0;
/// What the card of an open good leaves under it: the table's header and two rows.
const TABLE_LEAST: f32 = ROW + 10.0 + ROW * 2.0 + space::XXL;
/// Width from which the card sets the price beside the makers and the takers.
const CARD_COLUMNS: f32 = 800.0;
/// Height of the tab under which an open good takes the room of the categories and of the bar's
/// key: a table without a row says less than either.
const TIGHT: f32 = 400.0;

/// What the table is sorted by: its columns, and the numbers that share the bar's one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    Name,
    /// The worst first, and the largest amount first among equals.
    #[default]
    Situation,
    Asked,
    Price,
    Stock,
    Short,
    Made,
    Used,
    Imports,
    Exports,
}

/// The sorts the list "sort by" offers, in its order.
const SORTS: [(Sort, &str); 10] = [
    (Sort::Situation, "goods-col-situation"),
    (Sort::Short, "goods-short"),
    (Sort::Made, "goods-sort-made"),
    (Sort::Used, "goods-sort-used"),
    (Sort::Imports, "goods-sort-imports"),
    (Sort::Exports, "goods-sort-exports"),
    (Sort::Asked, "goods-sort-asked"),
    (Sort::Price, "goods-col-price"),
    (Sort::Stock, "goods-col-stock"),
    (Sort::Name, "goods-col-good"),
];

/// The tab's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoodsUi {
    pub sort: Sort,
    /// Against the column's own order: A to Z for the name, the most first for the rest.
    pub reversed: bool,
    pub situation: Option<Situation>,
    pub category: Option<String>,
    pub query: String,
    /// The good opened on who makes and takes it.
    pub open: Option<u16>,
}

/// Where a click in the tab leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Goto {
    /// The buildings tab, on the kind (catalogue index).
    Buildings(u16),
    /// The works, the kind picked: among the state's own factories or the public works.
    Works { kind: u16, factories: bool },
    /// The infrastructure lens on the local good (`Catalogue::local` index).
    Lens(usize),
    /// The tariff on the good (catalogue index), in the government's trade tab.
    Tariff(u16),
    /// The negotiation table with the country, on a supply contract.
    Contract(Contract),
}

/// The contract a good leads to: which, with whom, and whether the player is who sells.
#[derive(Clone, Debug, PartialEq)]
pub struct Contract {
    pub good: String,
    pub other: String,
    pub quantity: laplace_schelling::Fixed,
    pub sells: bool,
}

fn pct(i18n: &I18n, share: f64) -> String {
    crate::text::share_text(i18n, share, 0)
}

const SITUATIONS: [(Situation, &str); 4] = [
    (Situation::Short, "goods-short"),
    (Situation::Abroad, "goods-abroad"),
    (Situation::Plenty, "goods-plenty"),
    (Situation::Even, "goods-even"),
];

/// How much a good is what its situation says, to set one before another.
fn amount(g: &GoodRow) -> f64 {
    match g.situation {
        Situation::Short => g.short,
        Situation::Abroad => g.imports,
        Situation::Plenty => g.unsold + g.idle,
        Situation::Even => g.asked,
    }
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// The situation in words, with its amount.
pub fn situation_text(i18n: &I18n, g: &GoodRow) -> String {
    if let Some(l) = g.local
        && l.short > 0
        && g.situation == Situation::Short
    {
        return i18n.tr_args(
            "goods-is-short-states",
            &[
                ("short", Arg::Num(l.short as f64)),
                ("states", Arg::Num(l.states as f64)),
            ],
        );
    }
    match g.situation {
        Situation::Short => i18n.tr_args(
            "goods-is-short",
            &[("value", arg(money_short(i18n, g.short)))],
        ),
        Situation::Abroad => i18n.tr_args(
            "goods-is-abroad",
            &[("share", arg(pct(i18n, g.imports / g.asked.max(1e-9))))],
        ),
        // Unsold goods in an amount, or plants that stand idle.
        Situation::Plenty if g.unsold > limits::UNSOLD * g.made => i18n.tr_args(
            "goods-is-plenty",
            &[("value", arg(money_short(i18n, g.unsold)))],
        ),
        Situation::Plenty => i18n.tr("goods-is-idle"),
        Situation::Even => i18n.tr("goods-even"),
    }
}

/// The reason in words; empty for none.
pub fn why_text(i18n: &I18n, g: &GoodRow) -> String {
    let share = |id: &str, x: f64| i18n.tr_args(id, &[("share", arg(pct(i18n, x)))]);
    match &g.why {
        None => String::new(),
        Some(Why::NobodyMakes) if g.local.is_some_and(|l| l.short < l.states) => {
            i18n.tr("goods-why-nobody-there")
        }
        Some(Why::NobodyMakes) => i18n.tr("goods-why-nobody"),
        Some(Why::NoWorkers(x)) => share("goods-why-workers", *x),
        Some(Why::NoInput(x, key)) => i18n.tr_args(
            "goods-why-input",
            &[
                ("good", arg(i18n.tr(&format!("good-{key}")))),
                ("share", arg(pct(i18n, *x))),
            ],
        ),
        Some(Why::Idle(x)) => share(
            if g.situation == Situation::Plenty {
                "goods-why-idle"
            } else {
                "goods-why-restarting"
            },
            *x,
        ),
        Some(Why::AtLimit) => i18n.tr("goods-why-limit"),
        Some(Why::NobodyAsks) => i18n.tr("goods-why-unasked"),
        Some(Why::Unsold) => i18n.tr("goods-why-unsold"),
        Some(Why::Dear) => i18n.tr("goods-why-dear"),
    }
}

fn balance(g: &GoodRow) -> Balance {
    let imported = g.imports.min(g.used);
    Balance {
        home: g.used - imported,
        imported,
        missing: g.short,
        unsold: g.unsold,
        exported: g.exports,
    }
}

/// The numbers of the bar, in words: only those there are.
fn numbers(i18n: &I18n, g: &GoodRow) -> String {
    let b = balance(g);
    let of = |id: &str, v: f64| i18n.tr_args(id, &[("value", arg(money_short(i18n, v)))]);
    let mut out = vec![of("goods-n-asked", g.asked), of("goods-n-made", g.made)];
    for (id, v) in [
        ("goods-n-imported", g.imports),
        ("goods-n-missing", b.missing),
        ("goods-n-unsold", b.unsold),
        ("goods-n-exported", b.exported),
    ] {
        if v > 0.0 {
            out.push(of(id, v));
        }
    }
    out.join(" · ")
}

fn prices(i18n: &I18n, g: &GoodRow) -> String {
    let tip = i18n.tr_args(
        "goods-row-tip",
        &[
            ("price", arg(pct(i18n, g.price))),
            ("world", arg(pct(i18n, g.world))),
        ],
    );
    match g.trend {
        Trend::Steady => tip,
        Trend::Rising => format!("{tip} {}", i18n.tr("goods-price-rising")),
        Trend::Falling => format!("{tip} {}", i18n.tr("goods-price-falling")),
    }
}

/// Draws the tab; where a click leads. `offered`: whether the state may order the building kind
/// now, and if so whether among its own factories.
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    v: &GoodsView,
    offered: &dyn Fn(u16) -> Option<bool>,
    st: &mut GoodsUi,
) -> Option<Goto> {
    let mut goto = None;
    ui.spacing_mut().item_spacing.y = space::XS;
    let tight = st.open.is_some() && ui.available_height() < TIGHT;

    // How many stand each way: the summary, and the first filter.
    ui.horizontal_wrapped(|ui| {
        let all = (None, i18n.tr("goods-category-all"), v.goods.len());
        let each = SITUATIONS.map(|(s, id)| {
            let n = v.goods.iter().filter(|g| g.situation == s).count();
            (Some(s), i18n.tr(id), n)
        });
        for (k, (s, word, n)) in std::iter::once(all).chain(each).enumerate() {
            let label = format!("{word} ({n})");
            if chip(ui, &label, st.situation == s, 'C', "goods.situation", k) {
                st.situation = s;
            }
        }
    });

    // Categories, then the search by name.
    let mut categories: Vec<&str> = Vec::new();
    for g in &v.goods {
        if !categories.contains(&g.category.as_str()) {
            categories.push(&g.category);
        }
    }
    ui.horizontal_wrapped(|ui| {
        // A category picked stays in sight: it says why the list is short.
        if !tight || st.category.is_some() {
            let all = i18n.tr("goods-category-any");
            if chip(ui, &all, st.category.is_none(), 'S', "goods.category", 0) {
                st.category = None;
            }
            for (k, c) in categories.iter().enumerate() {
                let label = i18n.tr(&format!("good-category-{c}"));
                let on = st.category.as_deref() == Some(c);
                if chip(ui, &label, on, 'S', "goods.category", k + 1) {
                    st.category = Some((*c).to_owned());
                }
            }
        }
        sort_by(ui, i18n, st);
        // The search ends the last row of the categories, or takes the next one whole.
        let label = i18n.tr("goods-search");
        ui.allocate_ui_with_layout(
            vec2(SEARCH_W, ui.spacing().interact_size.y),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut st.query)
                        .font(sans(size::SMALL))
                        .desired_width(160.0)
                        .event_filter(bf_ui_kit::ESCAPE_KEPT),
                );
                bf_ui_kit::leave_on_escape(ui, &field);
                bf_ui_kit::small(ui, &label);
            },
        );
        let left = kept(i18n, v, st).len();
        bf_ui_kit::small(ui, &list_tools::count(i18n, left, v.goods.len()));
    });
    bf_ui_kit::gap(ui, space::XS);

    let mut rows = kept(i18n, v, st);
    // By name first, so that equals keep an order that can be followed.
    rows.sort_by_cached_key(|(n, _)| folded(n));
    let most = |f: fn(&GoodRow) -> f64| {
        move |a: &(String, &GoodRow), b: &(String, &GoodRow)| f(b.1).total_cmp(&f(a.1))
    };
    match st.sort {
        Sort::Name => {}
        Sort::Situation => rows.sort_by(|a, b| {
            (a.1.situation.cmp(&b.1.situation)).then_with(|| amount(b.1).total_cmp(&amount(a.1)))
        }),
        Sort::Asked => rows.sort_by(most(|g| g.asked)),
        Sort::Price => rows.sort_by(most(|g| g.price)),
        Sort::Stock => rows.sort_by(most(|g| g.stock.unwrap_or(-1.0))),
        Sort::Short => rows.sort_by(most(|g| g.short)),
        Sort::Made => rows.sort_by(most(|g| g.made)),
        Sort::Used => rows.sort_by(most(|g| g.used)),
        Sort::Imports => rows.sort_by(most(|g| g.imports)),
        Sort::Exports => rows.sort_by(most(|g| g.exports)),
    }
    if st.reversed {
        rows.reverse();
    }

    // The good opened: its numbers, who makes it and who takes it.
    match st
        .open
        .and_then(|open| v.goods.iter().find(|g| g.good == open))
    {
        Some(g) => {
            goto = detail(ui, i18n, g, offered, st);
            bf_ui_kit::gap(ui, space::XS);
        }
        // It takes the room of the note on how the table is read.
        None => {
            crate::forecast::noted(
                bf_ui_kit::small(ui, &i18n.tr("goods-basis")),
                i18n,
                crate::forecast::Closes::Week,
            );
        }
    }
    if !tight {
        let key = [
            "goods-key-home",
            "goods-key-imported",
            "goods-key-missing",
            "goods-key-unsold",
            "goods-key-exported",
            "goods-key-asked",
        ]
        .map(|id| i18n.tr(id));
        balance_key(ui, key.each_ref().map(String::as_str));
    }

    // The stock has a column only where some good of the market has one.
    let stock = v.goods.iter().any(|g| g.stock.is_some_and(|s| s > 0.0));
    let table = Columns::new(ui.available_width() - SCROLL_GUTTER, stock);
    let mut heads = [
        "goods-col-good",
        "goods-col-situation",
        "goods-col-balance",
        "goods-col-price",
        "goods-col-why",
        "goods-col-stock",
    ]
    .map(|id| i18n.tr(id));
    if !stock {
        heads[5].clear();
    }
    let sorts = [
        Some(Sort::Name),
        Some(Sort::Situation),
        Some(Sort::Asked),
        Some(Sort::Price),
        None,
        Some(Sort::Stock),
    ];
    // Past the last column when sorted by a number that has none.
    let on = sorts
        .iter()
        .position(|s| *s == Some(st.sort))
        .unwrap_or(sorts.len());
    let ascending = (st.sort == Sort::Name) != st.reversed;
    let pressed = table.heads(
        ui,
        heads.each_ref().map(String::as_str),
        (on, ascending),
        sorts.map(|s| s.is_some()),
    );
    for (c, (head, sort)) in pressed.into_iter().zip(sorts).enumerate() {
        let (Some(head), Some(sort)) = (head, sort) else {
            continue;
        };
        let id = format!("goods.sort.{c}");
        if head.clicked() || keys::item(ui, 'O', id, &c.to_string(), head.rect) {
            st.reversed = st.sort == sort && !st.reversed;
            st.sort = sort;
        }
    }
    bf_ui_kit::divider(ui);

    let place = st
        .open
        .and_then(|open| rows.iter().position(|(_, g)| g.good == open));
    let shown = list_tools::paged(ui, i18n, "goods", rows.len(), place);
    egui::ScrollArea::vertical()
        .id_salt("goods-table")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            super::scroll_keys(ui);
            if rows.is_empty() {
                let clear = list_tools::none(ui, i18n, "goods", &i18n.tr("goods-none"));
                if clear {
                    st.situation = None;
                    st.category = None;
                    st.query.clear();
                    ui.ctx().request_repaint();
                }
            }
            for (j, (name, g)) in rows[shown].iter().enumerate() {
                let open = st.open == Some(g.good);
                let word = situation_text(i18n, g);
                let why = why_text(i18n, g);
                let tip = [format!("{word}. {why}"), numbers(i18n, g), prices(i18n, g)].join("\n");
                let resp = table.row(
                    ui,
                    &BalanceRow {
                        name,
                        standing: match g.situation {
                            Situation::Short => Standing::Short,
                            Situation::Abroad => Standing::Abroad,
                            Situation::Plenty => Standing::Plenty,
                            Situation::Even => Standing::Even,
                        },
                        word: &word,
                        bar: balance(g),
                        price: &pct(i18n, g.price),
                        high: if g.price > limits::DEAR {
                            Some(true)
                        } else {
                            (g.price < limits::CHEAP).then_some(false)
                        },
                        rises: match g.trend {
                            Trend::Rising => Some(true),
                            Trend::Falling => Some(false),
                            Trend::Steady => None,
                        },
                        why: &why,
                        last: &match g.stock.filter(|_| stock) {
                            Some(s) if s > 0.0 => money_short(i18n, s),
                            _ if stock => BLANK.to_owned(),
                            _ => String::new(),
                        },
                        open,
                        tip: tip.trim(),
                    },
                );
                let id = format!("goods.row.{}", g.key);
                let typed = keys::item(ui, 'T', id, &(j + 1).to_string(), resp.rect);
                if resp.clicked() || typed {
                    st.open = if open { None } else { Some(g.good) };
                }
            }
        });
    goto
}

/// The goods the filters and the search let through, with their names.
fn kept<'a>(i18n: &I18n, v: &'a GoodsView, st: &GoodsUi) -> Vec<(String, &'a GoodRow)> {
    let q = folded(st.query.trim());
    v.goods
        .iter()
        .filter(|g| st.situation.is_none_or(|s| s == g.situation))
        .filter(|g| st.category.as_deref().is_none_or(|c| c == g.category))
        .map(|g| (i18n.tr(&format!("good-{}", g.key)), g))
        .filter(|(n, _)| q.is_empty() || folded(n).contains(&q))
        .collect()
}

/// A filter of a row of them; whether it was pressed.
/// The list "sort by": the most first, or A to Z for the name.
fn sort_by(ui: &mut Ui, i18n: &I18n, st: &mut GoodsUi) {
    bf_ui_kit::small(ui, &i18n.tr("goods-sort"));
    let word = |s: Sort| {
        let id = SORTS.iter().find(|(x, _)| *x == s).map_or("", |(_, id)| id);
        egui::RichText::new(i18n.tr(id)).font(sans(size::SMALL))
    };
    egui::ComboBox::from_id_salt("goods-sort")
        .selected_text(word(st.sort))
        .show_ui(ui, |ui| {
            for (s, _) in SORTS {
                if ui.selectable_label(st.sort == s, word(s)).clicked() {
                    st.sort = s;
                    st.reversed = false;
                }
            }
        });
}

fn chip(ui: &mut Ui, label: &str, on: bool, family: char, id: &str, k: usize) -> bool {
    let b = if on {
        Button::primary(label)
    } else {
        Button::secondary(label)
    }
    .size(ButtonSize::Small)
    .show(ui);
    b.clicked() || keys::item(ui, family, format!("{id}.{k}"), &k.to_string(), b.rect)
}

/// The good opened: how it stands and why, its numbers, the buildings that make it with the ways
/// to them, and those that take it.
fn detail(
    ui: &mut Ui,
    i18n: &I18n,
    g: &GoodRow,
    offered: &dyn Fn(u16) -> Option<bool>,
    st: &mut GoodsUi,
) -> Option<Goto> {
    let mut goto = None;
    let name = i18n.tr(&format!("good-{}", g.key));
    egui::Frame::new()
        .fill(color::SURFACE_SUNKEN)
        .corner_radius(radius::WELL)
        .inner_margin(egui::Margin::same(space::MD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                bf_ui_kit::heading(ui, &name);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // The close of the panel, as the window's: an X with its tip.
                    let label = i18n.tr("goods-close");
                    let close = bf_ui_kit::close_button(ui, &label, &label);
                    if close.clicked() || keys::single(ui, "goods.close", 'X', close.rect) {
                        st.open = None;
                    }
                });
            });
            // The rest of the tab is the table's: a card longer than what is left scrolls.
            let most = (ui.available_height() - space::MD - TABLE_LEAST).max(ROW * 2.0);
            egui::ScrollArea::vertical()
                .id_salt("goods-card")
                .max_height(most)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let why = why_text(i18n, g);
                    let word = situation_text(i18n, g);
                    let said = if why.is_empty() {
                        format!("{word}.")
                    } else {
                        format!("{word}. {why}.")
                    };
                    bf_ui_kit::body(ui, &said);
                    bf_ui_kit::small(ui, &numbers(i18n, g));
                    if let Some(l) = g.local.filter(|l| l.short > 0) {
                        let label = i18n.tr("goods-see-lens");
                        let link = bf_ui_kit::link(ui, &label);
                        if link.clicked() || keys::single(ui, "goods.lens", 'I', link.rect) {
                            goto = Some(Goto::Lens(l.index));
                        }
                    }
                    if g.tradable {
                        let label = i18n.tr("goods-see-tariff");
                        let link = bf_ui_kit::link(ui, &label);
                        if link.clicked() || keys::single(ui, "goods.tariff", 'T', link.rect) {
                            goto = Some(Goto::Tariff(g.good));
                        }
                    }
                    goto = goto.take().or(contracts(ui, i18n, g));
                    if ui.available_width() < CARD_COLUMNS {
                        goto = goto.take().or(who(ui, i18n, g, offered));
                        price_years(ui, i18n, g);
                    } else {
                        bf_ui_kit::columns(ui, 2, |cols| {
                            goto = goto.take().or(who(&mut cols[0], i18n, g, offered));
                            price_years(&mut cols[1], i18n, g);
                        });
                    }
                });
        });
    goto
}

/// The countries a supply contract of the good would fit today, each a way to the table.
fn contracts(ui: &mut Ui, i18n: &I18n, g: &GoodRow) -> Option<Goto> {
    let mut goto = None;
    let sides = [
        (true, &g.buyers, "goods-sell-abroad", 'V'),
        (false, &g.sellers, "goods-buy-abroad", 'P'),
    ];
    for (sells, partners, title, family) in sides {
        if partners.is_empty() {
            continue;
        }
        bf_ui_kit::caption(ui, &i18n.tr(title));
        ui.horizontal_wrapped(|ui| {
            for (k, p) in partners.iter().enumerate() {
                let args = [
                    ("country", arg(crate::text::country_name(i18n, &p.tag))),
                    ("quantity", arg(i18n.compact(p.quantity.to_f64_lossy()))),
                ];
                let b = Button::secondary(&i18n.tr_args("goods-contract-with", &args))
                    .size(ButtonSize::Small)
                    .show(ui)
                    .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("goods-contract-tip")));
                let id = format!("goods.contract.{sells}.{}", p.tag);
                if b.clicked() || keys::item(ui, family, id, &(k + 1).to_string(), b.rect) {
                    goto = Some(Goto::Contract(Contract {
                        good: g.key.clone(),
                        other: p.tag.clone(),
                        quantity: p.quantity,
                        sells,
                    }));
                }
            }
        });
    }
    goto
}

/// The good's price now, and year by year.
fn price_years(ui: &mut Ui, i18n: &I18n, g: &GoodRow) {
    bf_ui_kit::small(ui, &prices(i18n, g));
    // The price year by year, from the simulation's series.
    if g.price_years.len() >= 2 {
        let mut points = g.price_years.clone();
        points.sort_by_key(|p| p.0);
        let lo = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let hi = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        let lines = vec![i18n.tr_args(
            "goods-price-years",
            &[
                ("low", Arg::String(pct(i18n, lo))),
                ("high", Arg::String(pct(i18n, hi))),
                ("from", Arg::String(points[0].0.to_string())),
                ("to", Arg::String(points[points.len() - 1].0.to_string())),
            ],
        )];
        ui.scope(|ui| {
            ui.set_max_width(420.0);
            bf_ui_kit::Trend::new(points, lines, 0.1, |v| pct(i18n, v)).show(ui);
        });
    } else {
        bf_ui_kit::small(ui, &i18n.tr("goods-price-years-few"));
    }
}

/// Who makes the good, each with the ways to see it and to build it, and who takes it.
fn who(
    ui: &mut Ui,
    i18n: &I18n,
    g: &GoodRow,
    offered: &dyn Fn(u16) -> Option<bool>,
) -> Option<Goto> {
    let mut goto = None;
    bf_ui_kit::caption(ui, &i18n.tr("goods-makers"));
    if g.makers.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("goods-makers-none"));
    }
    let mut any = false;
    for (k, (b, key)) in g.makers.iter().enumerate() {
        let building = i18n.tr(&format!("building-{key}"));
        let named = |id: &str| i18n.tr_args(id, &[("building", arg(building.clone()))]);
        ui.horizontal_wrapped(|ui| {
            if let Some(factories) = offered(*b) {
                any = true;
                let label = named("goods-build");
                // What the country lacks asks to be built; what is left over may be, no more.
                let lacks = matches!(g.situation, Situation::Short | Situation::Abroad);
                let button = if lacks {
                    Button::primary(&label)
                } else {
                    Button::secondary(&label)
                };
                let b_resp = button.size(ButtonSize::Small).show(ui);
                let id = format!("goods.build.{b}");
                if b_resp.clicked() || keys::item(ui, 'B', id, &(k + 1).to_string(), b_resp.rect) {
                    goto = Some(Goto::Works {
                        kind: *b,
                        factories,
                    });
                }
            }
            let label = named("goods-see-in-buildings");
            let b_resp = Button::secondary(&label).size(ButtonSize::Small).show(ui);
            let id = format!("goods.maker.{b}");
            if b_resp.clicked() || keys::item(ui, 'M', id, &(k + 1).to_string(), b_resp.rect) {
                goto = Some(Goto::Buildings(*b));
            }
        });
    }
    if !any && !g.makers.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("goods-build-none"));
    }
    bf_ui_kit::caption(ui, &i18n.tr("goods-takers"));
    let takers: Vec<String> = g
        .takers
        .iter()
        .map(|k| i18n.tr(&format!("building-{k}")))
        .collect();
    bf_ui_kit::small(
        ui,
        &if takers.is_empty() {
            i18n.tr("goods-takers-none")
        } else {
            takers.join(", ")
        },
    );
    goto
}
