//! The lens of trade: the map is the list of countries. On the left the player's goods, what it has
//! over and what it lacks; at the foot what the map is painted by; on the right the countries, the
//! largest first, or the sheet of the one open, with what can be done about it: ask it to lower its
//! tariff on our goods, move ours on its goods, or open the decision on an embargo.
//!
//! Everything shown is worked out beside the simulation (`crate::trade_lens`). What is asked for
//! goes by the ways that exist: the negotiation table, the tariff by partner, the embargo decision.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::treaty::Proposal;
use bf_ui_kit::build::{KindRow, sample};
use bf_ui_kit::palette::map as colors;
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize, dossier};
use egui::{Pos2, Rect, Ui, pos2, vec2};
use laplace_schelling::Fixed;

use super::build_lens::{choice, column, hint, name_of, titled};
use super::gov_ui::{
    StepOut, StepTips, Typed, step_width, stepper_typed, stepper_wide, typed_range,
};
use super::list_tools;
use super::tariffs::{POINT_MAX, POINT_STEP, points, rate};
use crate::hud::GAP;
use crate::keys;
use crate::map::trade_marks::{CountryMark, TradeMarks, standing_colour};
use crate::tariff_view::{PartnerLine, TariffView};
use crate::text::{country_name, date_short, folded, money_short};
use crate::trade_deals::{Deal, Deals, Flow, Moved};
use crate::trade_lens::{
    Ask, Closed, CountryLine, LensView, Offer, Offered, Standing, Way, band, bands,
};
use crate::treaty_view::Likely;
use crate::world::World;

/// From this width of screen on, the columns are wider.
const WIDE: f32 = 1500.0;
/// The widest strip.
const STRIP: f32 = 760.0;
/// The countries whose figure is said on the map.
const SAID: usize = 5;

/// What the lens keeps between frames.
#[derive(Clone, Debug, Default)]
pub struct Lens {
    /// The good chosen (catalogue index).
    pub good: Option<u16>,
    /// What the map is painted by.
    pub way: Way,
    /// The country whose sheet is open (tag).
    pub country: Option<String>,
    goods_search: String,
    category: Option<String>,
    country_search: String,
    page: usize,
    /// The adjustment being weighed for a country, in tenths of a point.
    points: Option<(String, i32)>,
    /// The adjustment ordered, shown until the simulation tells it.
    applied: Option<(String, i32)>,
    /// The adjustment that stood before the last order, to go back to.
    undo: Option<(String, i32)>,
    strip_height: Option<f32>,
    /// The question last sent.
    pub sent: Option<Ask>,
}

impl Lens {
    pub fn ask(&self) -> Ask {
        Ask {
            country: self.country.clone(),
        }
    }

    pub fn strip_height(&self) -> Option<f32> {
        self.strip_height
    }

    /// Opens the sheet of `tag`, or shuts it where it is open already.
    pub fn pick(&mut self, tag: &str) {
        let same = self.country.as_deref() == Some(tag);
        self.country = (!same).then(|| tag.to_owned());
        self.points = None;
    }

    /// Shuts the sheet; false when none is open.
    pub fn back(&mut self) -> bool {
        self.points = None;
        self.country.take().is_some()
    }

    fn place(&self, view: &LensView) -> Option<usize> {
        view.place(self.good?)
    }
}

/// What the map shows for what was read.
pub fn marks(i18n: &I18n, view: &LensView, lens: &Lens, home: usize) -> TradeMarks {
    let good = lens.place(view);
    let value = |c: &CountryLine| view.value(c, good, lens.way);
    let open = view.countries.iter().filter(|c| c.closed.is_none());
    let mut order: Vec<&CountryLine> = open.filter(|c| value(c) > 0.0).collect();
    order.sort_by(|a, b| {
        value(b)
            .total_cmp(&value(a))
            .then(a.country.cmp(&b.country))
    });
    let scale = bands(order.first().map_or(0.0, |c| value(c)));
    let deals = lens.way == Way::Deals;
    // By the agreements, those bound to the player take the first places.
    if deals {
        order.sort_by_key(|c| !c.agreement());
    }
    let room = if deals { SAID * 2 } else { SAID };
    let said: Vec<usize> = order.iter().take(room).map(|c| c.country).collect();
    let says = |c: &CountryLine| match deals {
        true => rate(i18n, charges(c, good)),
        false => money_short(i18n, value(c)),
    };
    let mark = |c: &CountryLine| CountryMark {
        band: band(value(c), &scale),
        deal: deals.then(|| c.standing()),
        closed: c.closed.is_some(),
        says: (said.contains(&c.country)).then(|| says(c)),
        agreement: c.agreement(),
        waiting: c.waiting,
    };
    TradeMarks {
        countries: view
            .countries
            .iter()
            .map(|c| (c.country, mark(c)))
            .collect(),
        home,
        open: (lens.country.as_deref())
            .and_then(|t| view.country(t))
            .map(|c| c.country),
    }
}

/// What `c` charges on the player's goods, or on the good chosen.
fn charges(c: &CountryLine, good: Option<usize>) -> Fixed {
    good.map_or(c.charges_us, |k| c.charges_us_on[k])
}

pub struct Sources<'a> {
    pub i18n: &'a I18n,
    pub world: &'a World,
    pub view: Option<&'a LensView>,
    pub deals: Option<&'a Deals>,
    pub tariffs: Option<&'a TariffView>,
    /// The hostility between the player and a country, 0 to 1000; `None` without the relations.
    pub hostility: &'a dyn Fn(usize) -> Option<i32>,
    /// The reputation of a country, already in words; `None` where it is not kept.
    pub reputation: &'a dyn Fn(&str) -> Option<String>,
    /// The adjustments by partner are the trade folder's: an order takes them.
    pub folder: bool,
    /// The country under the pointer (its place among the countries), and the pointer.
    pub hovered: Option<(usize, Pos2)>,
}

#[derive(Default)]
pub struct Shut {
    pub commands: Vec<GameCommand>,
    pub close: bool,
    /// The table of partners of the government's trade tab.
    pub to_table: bool,
    /// An agreement to open on the negotiation table, with this country.
    pub propose: Option<(String, Proposal)>,
    /// The embargo decision on this country: to impose one, or to lift ours (`true`).
    pub embargo: Option<(String, bool)>,
    /// An adjustment that breaks a clause, to be confirmed in the trade tab.
    pub breach: Option<(String, i16)>,
    /// An agreement in force to be read in the Agendas.
    pub agreement: Option<u32>,
}

/// Where the parts of the lens stand on `screen`, under the HUD's `panels`.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub goods: Rect,
    pub countries: Rect,
    pub strip: Rect,
}

pub fn places(screen: Rect, panels: &[Rect], strip: Option<f32>) -> Places {
    let area = screen.shrink(GAP);
    let side = if screen.width() >= WIDE { 340.0 } else { 300.0 };
    // Under what the HUD has at the top of the column.
    let under = |from: f32, to: f32| {
        (panels.iter())
            .filter(|p| p.right() > from && p.left() < to && p.center().y < screen.center().y)
            .fold(area.top(), |y, p| y.max(p.bottom() + GAP))
    };
    let col = |left: f32| {
        Rect::from_min_max(
            pos2(left, under(left, left + side)),
            pos2(left + side, area.bottom()),
        )
    };
    let (goods, countries) = (col(area.left()), col(area.right() - side));
    let room = egui::Rangef::new(goods.right() + GAP, countries.left() - GAP);
    let size = vec2(room.span().min(STRIP), strip.unwrap_or(96.0));
    let corner = pos2(room.center() - size.x / 2.0, area.bottom() - size.y);
    Places {
        goods,
        countries,
        strip: Rect::from_min_size(corner, size),
    }
}

fn arg(s: impl Into<String>) -> Arg<'static> {
    Arg::String(s.into())
}

fn count(n: usize) -> Arg<'static> {
    Arg::Num(n as f64)
}

fn good_name(i18n: &I18n, key: &str) -> String {
    i18n.tr(&format!("good-{key}"))
}

/// Draws the panels of the lens; the map under them is already drawn.
pub fn show(ui: &mut Ui, at: &Places, src: &Sources<'_>, lens: &mut Lens) -> Shut {
    let mut out = Shut::default();
    column(ui, at.goods, "trade-goods", |ui| {
        goods(ui, src, lens, &mut out)
    });
    column(ui, at.countries, "trade-countries", |ui| {
        let open = lens.country.clone();
        let line = src
            .view
            .zip(open)
            .and_then(|(v, t)| Some((v, v.country(&t)?)));
        match line {
            Some((view, line)) => sheet(ui, src, view, line, lens, &mut out),
            None => countries(ui, src, lens),
        }
    });
    let used = column(ui, at.strip, "trade-strip", |ui| strip(ui, src, lens));
    if (lens.strip_height).is_none_or(|h| (h - used).abs() > 0.5) {
        lens.strip_height = Some(used);
        ui.ctx().request_repaint();
    }
    if let Some((country, pointer)) = src.hovered
        && let Some(view) = src.view
        && let Some(line) = view.countries.iter().find(|c| c.country == country)
        && lens.country.as_deref() != Some(&line.tag)
    {
        slip(ui, src, view, line, lens, pointer);
    }
    out
}

/// The player's goods: what it has over, then what it lacks.
fn goods(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens, out: &mut Shut) {
    let i18n = src.i18n;
    titled(ui, &i18n.tr("trade-lens-title"), |ui| {
        let (label, tip) = (i18n.tr("trade-lens-close"), i18n.tr("trade-lens-close-tip"));
        let b = bf_ui_kit::close_button(ui, &label, &tip);
        out.close |= b.clicked() || keys::single(ui, "trade.close", 'X', b.rect);
        let label = i18n.tr("trade-lens-table");
        let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
        let b = b.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("trade-lens-table-tip")));
        out.to_table |= b.clicked() || keys::single(ui, "trade.table", 'T', b.rect);
    });
    let Some(view) = src.view else {
        bf_ui_kit::muted(ui, &i18n.tr("trade-lens-waiting"));
        return;
    };
    let width = ui.available_width();
    let field = bf_ui_kit::text_field(ui, &mut lens.goods_search, width);
    hint(
        ui,
        &field,
        &lens.goods_search,
        &i18n.tr("trade-lens-search-good"),
    );
    if keys::single(ui, "trade.goods.search", 'B', field.rect) {
        field.request_focus();
    }
    let mut kinds = vec![(None, i18n.tr("trade-lens-all-goods"))];
    for g in &view.goods {
        if !kinds.iter().any(|(k, _)| k.as_ref() == Some(&g.category)) {
            let name = i18n.tr(&format!("good-category-{}", g.category));
            kinds.push((Some(g.category.clone()), name));
        }
    }
    let at = kinds
        .iter()
        .position(|(k, _)| *k == lens.category)
        .unwrap_or(0);
    let options: Vec<(usize, String)> = kinds.iter().map(|(_, n)| n.clone()).enumerate().collect();
    let label = name_of(&options, at);
    if let Some(i) = choice(ui, ("trade.category", 'C'), &label, "", width, at, &options) {
        lens.category.clone_from(&kinds[i].0);
    }
    let needle = folded(lens.goods_search.trim());
    let mut rows: Vec<_> = (view.goods.iter())
        .filter(|g| lens.category.as_ref().is_none_or(|c| *c == g.category))
        .map(|g| (g, good_name(i18n, &g.key)))
        .filter(|(_, name)| needle.is_empty() || folded(name).contains(&needle))
        .collect();
    rows.sort_by(|(a, x), (b, y)| {
        let size = b.balance.abs().total_cmp(&a.balance.abs());
        size.then_with(|| x.cmp(y))
    });
    let heads = bf_ui_kit::small(ui, &i18n.tr("trade-lens-goods-basis"));
    heads.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("trade-lens-goods-tip")));
    dossier::scroll(ui, "trade-goods-list", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if rows.is_empty() {
            bf_ui_kit::muted(ui, &i18n.tr("trade-lens-no-good"));
        }
        for (over, title) in [(true, "trade-lens-over"), (false, "trade-lens-lacks")] {
            let of = |b: f64| if over { b > 0.0 } else { b < 0.0 };
            if !rows.iter().any(|(g, _)| of(g.balance)) {
                continue;
            }
            dossier::section(ui, &i18n.tr(title));
            for (g, name) in rows.iter().filter(|(g, _)| of(g.balance)) {
                let key = if over {
                    "trade-lens-lack-in"
                } else {
                    "trade-lens-over-in"
                };
                let row = KindRow {
                    name,
                    cost: &money_short(i18n, g.balance.abs()),
                    line: &i18n.tr_args(key, &[("n", count(g.others))]),
                    alarm: false,
                    closed: false,
                    picked: lens.good == Some(g.good),
                };
                let r = ui.push_id(g.good, |ui| row.show(ui)).inner;
                let id = format!("trade.good.{}", g.key);
                if r.clicked() || keys::item(ui, 'G', id, name, r.rect) {
                    // A second click lets the good go. What we have over is sold, what we lack is
                    // bought.
                    lens.good = (lens.good != Some(g.good)).then_some(g.good);
                    if lens.good.is_some() && lens.way != Way::Deals {
                        lens.way = if over { Way::Sell } else { Way::Buy };
                    }
                    lens.page = 0;
                }
            }
        }
    });
}

/// What the figure of a country is: "What they buy from us · 1925".
fn metric(i18n: &I18n, view: &LensView, lens: &Lens) -> String {
    let good = lens.place(view).map(|k| &view.goods[k]);
    let year = ("year", arg(view.year.to_string()));
    if lens.way == Way::Deals {
        return match good {
            Some(g) => {
                let name = arg(good_name(i18n, &g.key));
                i18n.tr_args("trade-lens-by-deals-good", &[("good", name)])
            }
            None => i18n.tr("trade-lens-by-deals"),
        };
    }
    match (good, lens.way == Way::Buy) {
        (Some(g), buy) => {
            let key = if buy {
                "trade-lens-by-over"
            } else {
                "trade-lens-by-lack"
            };
            i18n.tr_args(key, &[("good", arg(good_name(i18n, &g.key)))])
        }
        (None, buy) => {
            let key = match (buy, view.so_far) {
                (false, false) => "trade-lens-by-exports",
                (false, true) => "trade-lens-by-exports-so-far",
                (true, false) => "trade-lens-by-imports",
                (true, true) => "trade-lens-by-imports-so-far",
            };
            i18n.tr_args(key, &[year])
        }
    }
}

/// What the map is painted by, and its scale.
fn strip(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens) {
    let i18n = src.i18n;
    ui.horizontal(|ui| {
        let options = [
            (Way::Sell, i18n.tr("trade-lens-sell")),
            (Way::Buy, i18n.tr("trade-lens-buy")),
            (Way::Deals, i18n.tr("trade-lens-deals")),
        ];
        let before = lens.way;
        let (_, rects) = bf_ui_kit::segmented_rects(ui, &mut lens.way, &options);
        for (k, rect) in rects.into_iter().enumerate() {
            let n = (k + 1).to_string();
            if keys::item(ui, 'M', format!("trade.way.{n}"), &n, rect) {
                lens.way = options[k].0;
            }
        }
        if lens.way != before {
            lens.page = 0;
        }
        if let Some(view) = src.view {
            bf_ui_kit::body(ui, &metric(i18n, view, lens));
        }
    });
    let Some(view) = src.view else {
        return;
    };
    if lens.way == Way::Deals {
        standings(ui, i18n, view);
        return;
    }
    let good = lens.place(view);
    let open = view.countries.iter().filter(|c| c.closed.is_none());
    let top = open
        .map(|c| view.value(c, good, lens.way))
        .fold(0.0, f64::max);
    let scale = bands(top);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        let mut words = vec!["0".to_owned()];
        if top > 0.0 {
            words.extend(scale.map(|b| format!("≤ {}", money_short(i18n, b))));
            words.push(format!("> {}", money_short(i18n, scale[2])));
        }
        for (rgb, text) in colors::TRADE_BANDS.into_iter().zip(&words) {
            swatch(ui, rgb, false, text);
        }
        if view.countries.iter().any(|c| c.closed.is_some()) {
            swatch(
                ui,
                colors::BUILD_CLOSED,
                true,
                &i18n.tr("trade-lens-closed"),
            );
        }
    });
    let note = match (good, lens.way) {
        (None, _) => return,
        (Some(_), Way::Buy) => "trade-lens-over-note",
        (Some(_), _) => "trade-lens-lack-note",
    };
    bf_ui_kit::small(ui, &i18n.tr(note));
}

fn standing_key(s: Standing) -> &'static str {
    match s {
        Standing::Union => "trade-union",
        Standing::Preference => "trade-lens-preference",
        Standing::Cap => "trade-lens-cap",
        Standing::Others => "trade-lens-others",
        Standing::None => "trade-lens-none",
    }
}

/// The scale of the agreements, each with how many countries stand so.
fn standings(ui: &mut Ui, i18n: &I18n, view: &LensView) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        for s in Standing::ALL {
            let open = view.countries.iter().filter(|c| c.closed.is_none());
            let n = open.filter(|c| c.standing() == s).count();
            let text = format!("{} · {n}", i18n.tr(standing_key(s)));
            swatch(ui, standing_colour(s), false, &text);
        }
        if view.countries.iter().any(|c| c.closed.is_some()) {
            let text = i18n.tr("trade-lens-closed");
            swatch(ui, colors::BUILD_CLOSED, true, &text);
        }
    });
    bf_ui_kit::small(ui, &i18n.tr("trade-lens-deals-note"));
}

fn swatch(ui: &mut Ui, rgb: bf_ui_kit::palette::Rgb, hatched: bool, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 14.0), egui::Sense::hover());
    sample(ui, rect, rgb, hatched);
    bf_ui_kit::small(ui, text);
    ui.add_space(space::SM);
}

/// The countries, the largest of what the map shows first.
fn countries(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens) {
    let i18n = src.i18n;
    titled(ui, &i18n.tr("trade-lens-countries"), |_| {});
    let Some(view) = src.view else {
        bf_ui_kit::muted(ui, &i18n.tr("trade-lens-waiting"));
        return;
    };
    let field = bf_ui_kit::text_field(ui, &mut lens.country_search, ui.available_width());
    hint(
        ui,
        &field,
        &lens.country_search,
        &i18n.tr("trade-lens-search-country"),
    );
    if keys::single(ui, "trade.country.search", 'F', field.rect) {
        field.request_focus();
    }
    if field.changed() {
        lens.page = 0;
    }
    let good = lens.place(view);
    let needle = folded(lens.country_search.trim());
    let mut rows: Vec<(&CountryLine, String, f64)> = (view.countries.iter())
        .map(|c| (c, country_name(i18n, &c.tag), view.value(c, good, lens.way)))
        .filter(|(_, name, _)| needle.is_empty() || folded(name).contains(&needle))
        .collect();
    let deals = lens.way == Way::Deals;
    let near = |c: &CountryLine| deals.then(|| (c.closed.is_some(), c.standing()));
    rows.sort_by(|(c, x, a), (d, y, b)| {
        let first = near(c).cmp(&near(d));
        first.then(b.total_cmp(a)).then_with(|| x.cmp(y))
    });
    if field.lost_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter))
        && let Some((c, ..)) = rows.first().filter(|_| !needle.is_empty())
    {
        lens.pick(&c.tag);
        return;
    }
    let total = rows.len();
    // The bar of the pages counts them when nothing is left out.
    if total < view.countries.len() {
        bf_ui_kit::small(ui, &list_tools::count(i18n, total, view.countries.len()));
    }
    let mut page = lens.page;
    let shown = list_tools::pages(ui, i18n, "trade-countries", total, &mut page);
    dossier::scroll(ui, ("trade-countries-list", page), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if rows.is_empty() {
            bf_ui_kit::muted(ui, &i18n.tr("trade-lens-no-country"));
        }
        for (c, name, value) in &rows[shown] {
            let sum = if deals {
                match c.closed {
                    Some(_) => "—".into(),
                    None => rate(i18n, charges(c, good)),
                }
            } else if *value > 0.0 {
                money_short(i18n, *value)
            } else {
                "—".into()
            };
            let row = KindRow {
                name,
                cost: &sum,
                line: &if deals {
                    agreed(i18n, c)
                } else {
                    standing(i18n, c)
                },
                alarm: false,
                closed: c.closed.is_some(),
                picked: false,
            };
            let r = ui.push_id(&c.tag, |ui| row.show(ui)).inner;
            let id = format!("trade.country.{}", c.tag);
            if r.clicked() || keys::item(ui, 'P', id, name, r.rect) {
                lens.pick(&c.tag);
            }
        }
    });
    lens.page = page;
}

/// What stands between the player and a country, in a line.
fn standing(i18n: &I18n, c: &CountryLine) -> String {
    if let Some(why) = c.closed {
        return i18n.tr(closed_key(why));
    }
    if c.waiting {
        return i18n.tr("trade-lens-waiting-answer");
    }
    let charges = ("rate", arg(rate(i18n, c.charges_us)));
    i18n.tr_args("trade-lens-charges-us", &[charges])
}

fn closed_key(why: Closed) -> &'static str {
    match why {
        Closed::Ours => "trade-lens-closed-ours",
        Closed::Theirs => "trade-lens-closed-theirs",
        Closed::War => "trade-lens-closed-war",
    }
}

/// A line of the sheet: what it is on the left, the figure on the right.
fn fact(ui: &mut Ui, what: &str, says: &str, tip: &str) {
    let r = bf_ui_kit::row2(
        ui,
        |ui| bf_ui_kit::small(ui, what),
        |ui| {
            // From the top: centred, the line would take the whole height left in the sheet.
            let right = egui::Layout::top_down(egui::Align::Max);
            ui.with_layout(right, |ui| bf_ui_kit::body(ui, says)).inner
        },
    );
    if !tip.is_empty() {
        let tip = bf_ui_kit::tooltip_text(tip);
        r.0.on_hover_text(tip.clone());
        r.1.on_hover_text(tip);
    }
}

/// The agreements in force that move the tariff on `ours` goods, short.
fn terms(i18n: &I18n, c: &CountryLine) -> String {
    let of = |v: &[bf_sim::treaty::TariffTerm]| -> Vec<String> {
        let (counts, _) = crate::tariff_view::weighing(v);
        let counts = counts.into_iter();
        counts.map(|t| super::trade::term(i18n, t)).collect()
    };
    let (theirs, ours) = (of(&c.terms_to_us), of(&c.terms_to_it));
    match (theirs.is_empty(), ours.is_empty()) {
        (true, true) => i18n.tr("tariff-agreement-none"),
        _ if theirs == ours => theirs.join(" · "),
        (false, true) => i18n.tr_args(
            "trade-lens-term-theirs",
            &[("term", arg(theirs.join(" · ")))],
        ),
        (true, false) => i18n.tr_args("trade-lens-term-ours", &[("term", arg(ours.join(" · ")))]),
        (false, false) => {
            let args = [
                ("theirs", arg(theirs.join(" · "))),
                ("ours", arg(ours.join(" · "))),
            ];
            i18n.tr_args("trade-lens-term-both", &args)
        }
    }
}

/// What the agreements make of a country, in a line: with the player, or among others.
fn agreed(i18n: &I18n, c: &CountryLine) -> String {
    match (c.closed, c.agreement()) {
        (Some(why), _) => i18n.tr(closed_key(why)),
        (None, true) => terms(i18n, c),
        (None, false) => among(i18n, c).unwrap_or_else(|| i18n.tr("trade-lens-none")),
    }
}

/// The union it is in with others; `None` outside any.
fn among(i18n: &I18n, c: &CountryLine) -> Option<String> {
    /// The members named; the others are counted.
    const NAMED: usize = 3;
    if c.unions.is_empty() {
        return None;
    }
    let names: Vec<String> = (c.unions.iter().take(NAMED))
        .map(|t| country_name(i18n, t))
        .collect();
    let names = ("countries", arg(names.join(", ")));
    Some(match c.unions.len().saturating_sub(NAMED) {
        0 => i18n.tr_args("trade-lens-among", &[names]),
        n => i18n.tr_args("trade-lens-among-more", &[names, ("n", count(n))]),
    })
}

/// What the latest agreement with a country did: since when, the tariffs without it and with it,
/// the trade of last year and at this year's pace, the customs forgone.
fn deal(ui: &mut Ui, i18n: &I18n, all: &Deals, d: &Deal) {
    dossier::section(ui, &i18n.tr("trade-lens-deal"));
    let mut all_terms = d.to_us.iter().chain(&d.to_it);
    let union = bf_sim::treaty::TariffTerm::Union;
    let what = if d.union() {
        Some(&union)
    } else {
        all_terms.next()
    };
    if let Some(t) = what {
        let term = ("term", arg(super::trade::term(i18n, *t)));
        let line = match d.since {
            Some(day) => {
                let day = ("date", arg(date_short(i18n, day)));
                i18n.tr_args("trade-lens-deal-since", &[term, day])
            }
            None if d.signed > 0 => {
                let year = ("year", arg(d.signed.to_string()));
                i18n.tr_args("trade-lens-deal-year", &[term, year])
            }
            None => super::trade::term(i18n, *t),
        };
        bf_ui_kit::body(ui, &line);
    }
    bf_ui_kit::small(ui, &i18n.tr("trade-lens-deal-tariffs"));
    let moved = |m: Moved| moved_line(i18n, m);
    let tip = i18n.tr("trade-lens-deal-tariffs-tip");
    let what = i18n.tr("trade-lens-it-charges");
    fact(ui, &what, &moved(d.charges_us), &tip);
    fact(
        ui,
        &i18n.tr("trade-lens-we-charge"),
        &moved(d.we_charge),
        &tip,
    );
    let (last, year) = (
        ("last", arg((all.year - 1).to_string())),
        ("year", arg(all.year.to_string())),
    );
    bf_ui_kit::small(ui, &i18n.tr_args("trade-lens-deal-trade", &[last, year]));
    let tip = i18n.tr("trade-lens-deal-trade-tip");
    let what = i18n.tr("trade-lens-we-sell");
    fact(ui, &what, &flow_line(i18n, d.exports), &tip);
    fact(
        ui,
        &i18n.tr("trade-lens-we-buy"),
        &flow_line(i18n, d.imports),
        &tip,
    );
    let forgone = d.forgone();
    if forgone > 0.0 {
        let sum = format!("≈ {}", money_short(i18n, forgone));
        let tip = i18n.tr("trade-lens-deal-forgone-tip");
        fact(ui, &i18n.tr("trade-lens-deal-forgone"), &sum, &tip);
    }
    if all.half_months > 0.0 {
        let n = ("n", count(all.half_months.round() as usize));
        bf_ui_kit::small(ui, &i18n.tr_args("trade-lens-deal-pace", &[n]));
    }
    if d.union() {
        bf_ui_kit::small(ui, &i18n.tr("trade-lens-deal-prices"));
    }
}

/// "12 % → 0 %".
pub(super) fn moved_line(i18n: &I18n, m: Moved) -> String {
    format!("{} → {}", rate(i18n, m.without), rate(i18n, m.with))
}

/// "US$ 3 mi → US$ 5 mi"; a figure there is not yet is a dash.
pub(super) fn flow_line(i18n: &I18n, f: Flow) -> String {
    let sum = |v: Option<f64>| v.map_or_else(|| "—".to_owned(), |v| money_short(i18n, v));
    format!("{} → {}", sum(f.last), sum(f.pace))
}

/// The figures of a country: what goes each way, what it lacks of the good, the tariffs.
fn figures(ui: &mut Ui, src: &Sources<'_>, view: &LensView, c: &CountryLine, lens: &Lens) {
    let i18n = src.i18n;
    let year = [("year", arg(view.year.to_string()))];
    let basis = if view.so_far {
        "trade-lens-year-so-far"
    } else {
        "trade-lens-year"
    };
    bf_ui_kit::small(ui, &i18n.tr_args(basis, &year));
    fact(
        ui,
        &i18n.tr("trade-lens-we-sell"),
        &money_short(i18n, c.exports),
        "",
    );
    fact(
        ui,
        &i18n.tr("trade-lens-we-buy"),
        &money_short(i18n, c.imports),
        "",
    );
    let good = lens.place(view);
    if let Some(k) = good {
        let name = ("good", arg(good_name(i18n, &view.goods[k].key)));
        let lacks = c.lacks(k);
        let key = if lacks >= 0.0 {
            "trade-lens-it-lacks"
        } else {
            "trade-lens-it-has-over"
        };
        let tip = i18n.tr("trade-lens-goods-tip");
        fact(
            ui,
            &i18n.tr_args(key, std::slice::from_ref(&name)),
            &money_short(i18n, lacks.abs()),
            &tip,
        );
        // Beside what it asks for, what it already gets from abroad.
        let net = c.net_import[k];
        let key = if net < 0.0 || (net == 0.0 && lacks < 0.0) {
            "trade-lens-it-sends"
        } else {
            "trade-lens-it-brings"
        };
        let tip = i18n.tr("trade-lens-it-brings-tip");
        let sum = money_short(i18n, net.abs());
        fact(ui, &i18n.tr_args(key, &[name]), &sum, &tip);
    }
    let rates = match good {
        Some(k) => (c.charges_us_on[k], c.we_charge_on[k]),
        None => (c.charges_us, c.we_charge),
    };
    let tip = i18n.tr(match good {
        Some(_) => "trade-lens-rate-good-tip",
        None => "trade-lens-rate-tip",
    });
    fact(
        ui,
        &i18n.tr("trade-lens-it-charges"),
        &rate(i18n, rates.0),
        &tip,
    );
    fact(
        ui,
        &i18n.tr("trade-lens-we-charge"),
        &rate(i18n, rates.1),
        &tip,
    );
}

/// The sheet of the country open.
fn sheet(
    ui: &mut Ui,
    src: &Sources<'_>,
    view: &LensView,
    c: &CountryLine,
    lens: &mut Lens,
    out: &mut Shut,
) {
    let i18n = src.i18n;
    let back = Button::ghost(&i18n.tr("trade-lens-back"))
        .size(ButtonSize::Small)
        .show(ui);
    if back.clicked() || keys::single(ui, "trade.back", 'F', back.rect) {
        lens.back();
        return;
    }
    let name = country_name(i18n, &c.tag);
    dossier::stamped_title_within(ui, &name);
    dossier::scroll(ui, ("trade-sheet", &c.tag), |ui| {
        // The bar's room: it would lie over the figures at the right.
        ui.set_max_width(ui.available_width() - space::MD);
        figures(ui, src, view, c, lens);
        let line = i18n.tr_args("trade-lens-agreement", &[("terms", arg(terms(i18n, c)))]);
        bf_ui_kit::small(ui, &line);
        // What the union covers is said once, each way it was granted.
        let covered = |v: &[bf_sim::treaty::TariffTerm]| super::trade::said(i18n, v).covered;
        let (theirs, given) = (covered(&c.terms_to_us), covered(&c.terms_to_it));
        let ours_too = given.filter(|o| theirs.as_ref() != Some(o));
        for line in theirs.into_iter().chain(ours_too) {
            bf_ui_kit::small(ui, &line);
        }
        if let Some(line) = among(i18n, c) {
            let line = bf_ui_kit::small(ui, &line);
            line.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("trade-lens-among-tip")));
        }
        if let Some(h) = (src.hostility)(c.country) {
            let args = [("value", arg(h.to_string()))];
            let line = bf_ui_kit::small(ui, &i18n.tr_args("trade-lens-hostility", &args));
            line.on_hover_text(bf_ui_kit::tooltip_text(
                &i18n.tr("trade-lens-hostility-tip"),
            ));
        }
        if let Some(said) = (src.reputation)(&c.tag) {
            bf_ui_kit::small(ui, &said);
        }
        if let Some(why) = c.closed {
            shut(ui, i18n, c, why, out);
            return;
        }
        if let Some((all, d)) = src.deals.and_then(|v| Some((v, v.with(&c.tag)?))) {
            deal(ui, i18n, all, d);
        }
        dossier::section(ui, &i18n.tr("trade-lens-sell-more"));
        offers(ui, i18n, view, c, out);
        dossier::section(ui, &i18n.tr("trade-lens-our-tariff"));
        ours(ui, src, c, lens, out);
        bf_ui_kit::gap(ui, space::SM);
        let b = Button::ghost(&i18n.tr("trade-lens-embargo"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() || keys::single(ui, "trade.embargo", 'E', b.rect) {
            out.embargo = Some((c.tag.clone(), false));
        }
    });
}

/// Trade closed: why, and what opens it.
fn shut(ui: &mut Ui, i18n: &I18n, c: &CountryLine, why: Closed, out: &mut Shut) {
    bf_ui_kit::warn(ui, &i18n.tr(closed_key(why)));
    let help = match why {
        Closed::Ours => {
            let b = Button::secondary(&i18n.tr("trade-lens-lift"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::single(ui, "trade.embargo", 'E', b.rect) {
                out.embargo = Some((c.tag.clone(), true));
            }
            return;
        }
        Closed::Theirs => "trade-lens-closed-theirs-help",
        Closed::War => "trade-lens-closed-war-help",
    };
    bf_ui_kit::small(ui, &i18n.tr(help));
}

/// What could be proposed for it to charge less on our goods.
fn offers(ui: &mut Ui, i18n: &I18n, view: &LensView, c: &CountryLine, out: &mut Shut) {
    if c.waiting {
        bf_ui_kit::small(ui, &i18n.tr("trade-lens-waiting-answer"));
        return;
    }
    if c.union() {
        bf_ui_kit::small(ui, &i18n.tr("trade-lens-union-already"));
        return;
    }
    // The view may still answer the country looked at before.
    if view.ask.country.as_deref() != Some(&c.tag) {
        bf_ui_kit::muted(ui, &i18n.tr("trade-lens-waiting"));
        return;
    }
    let best = view.best().map(|o| o.what);
    if view.offers.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("trade-lens-no-offer"));
        return;
    }
    for (i, o) in view.offers.iter().enumerate() {
        let first = best == Some(o.what);
        let label = offer_name(i18n, o.what);
        let b = if first && o.accepts() {
            Button::primary(&label)
        } else {
            Button::secondary(&label)
        };
        let b = b
            .size(ButtonSize::Small)
            .width(ui.available_width())
            .show(ui);
        let b = b.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("trade-lens-offer-tip")));
        let n = (i + 1).to_string();
        if b.clicked() || keys::item(ui, 'O', format!("trade.offer.{n}"), &n, b.rect) {
            out.propose = Some((c.tag.clone(), o.weighed.proposal.clone()));
        }
        let args = [
            ("from", arg(rate(i18n, c.charges_us))),
            ("to", arg(rate(i18n, o.charges_us))),
            ("answer", arg(answer(i18n, o))),
        ];
        bf_ui_kit::small(ui, &i18n.tr_args("trade-lens-offer-line", &args));
    }
}

fn offer_name(i18n: &I18n, what: Offered) -> String {
    let by = |key: &str, m: Fixed| {
        let points = i18n.decimal(m.to_f64_lossy() * 100.0, 0);
        i18n.tr_args(key, &[("points", arg(points))])
    };
    match what {
        Offered::Alone(m) => by("trade-lens-offer-alone", m),
        Offered::Both(m) => by("trade-lens-offer-both", m),
        Offered::Union => i18n.tr("trade-lens-offer-union"),
    }
}

/// What it would answer today, by the rule the simulation answers with.
fn answer(i18n: &I18n, o: &Offer) -> String {
    let w = &o.weighed;
    if w.blocked.is_some() {
        return i18n.tr("trade-lens-answer-blocked");
    }
    if w.cannot.is_some() {
        return i18n.tr("trade-lens-answer-cannot");
    }
    i18n.tr(match w.likely {
        Some(Likely::Accept) => "trade-lens-answer-accept",
        Some(Likely::Counter(_)) => "trade-lens-answer-counter",
        Some(Likely::Refuse(_)) | None => "trade-lens-answer-refuse",
    })
}

/// Our tariff on its goods: the adjustment, and what it does before it is ordered.
fn ours(ui: &mut Ui, src: &Sources<'_>, c: &CountryLine, lens: &mut Lens, out: &mut Shut) {
    let i18n = src.i18n;
    let Some(v) = src.tariffs else {
        bf_ui_kit::muted(ui, &i18n.tr("trade-lens-waiting"));
        return;
    };
    let Some((p, place)) = (v.partners.iter())
        .find(|p| p.tag == c.tag)
        .and_then(|p| Some((p, u16::try_from(p.country).ok()?)))
    else {
        return;
    };
    let held = i32::from(v.table.points(place));
    // One customs territory: nothing to adjust while the agreement holds.
    if let Some(id) = p.union {
        (lens.points, lens.applied, lens.undo) = (None, None, None);
        let tips = StepTips {
            family: 'J',
            id: "trade.points",
            row: 0,
        };
        let width = step_width(ui, &[points(i18n, -POINT_MAX), points(i18n, 0)]);
        let why = i18n.tr("tariff-union-no-points");
        stepper_wide(ui, &points(i18n, held), width, &why, false, false, tips);
        bf_ui_kit::small(ui, &why);
        if held != 0 {
            bf_ui_kit::small(ui, &i18n.tr("tariff-union-kept"));
        }
        let to = bf_ui_kit::link(ui, &i18n.tr("trade-lens-see-agreement"));
        if to.clicked() || keys::single(ui, "trade.agreement", 'V', to.rect) {
            out.agreement = Some(id);
        }
        return;
    }
    // What was ordered shows until the simulation tells it.
    if (lens.applied.as_ref()).is_some_and(|(t, to)| *t != c.tag || *to == held) {
        lens.applied = None;
    }
    let now = lens.applied.as_ref().map_or(held, |(_, to)| *to);
    let mine = lens.points.as_ref().filter(|(t, _)| *t == c.tag);
    let asked = mine.map_or(now, |(_, to)| *to);
    let (least, most) = (points(i18n, -POINT_MAX), points(i18n, POINT_MAX));
    let limit = f64::from(POINT_MAX) / 10.0;
    let step = stepper_typed(
        ui,
        &points(i18n, asked),
        step_width(ui, &[least.clone(), points(i18n, 0)]),
        &i18n.tr("tariff-points-tip"),
        asked > -POINT_MAX,
        asked < POINT_MAX,
        StepTips {
            family: 'J',
            id: "trade.points",
            row: 0,
        },
        Typed {
            current: f64::from(asked) / 10.0,
            min: -limit,
            max: limit,
            decimals: 1,
            range: typed_range(i18n, &least, &most),
            hint: i18n.tr("step-typed-hint"),
        },
    );
    let to = match step {
        StepOut::Step(d) => (asked + d * POINT_STEP).clamp(-POINT_MAX, POINT_MAX),
        StepOut::Set(x) => (x * 10.0).round() as i32,
        StepOut::None => asked,
    };
    if to != asked {
        lens.points = Some((c.tag.clone(), to));
    }
    if to == now {
        let undo = lens
            .undo
            .as_ref()
            .filter(|(t, was)| *t == c.tag && *was != now);
        if let Some(was) = undo.map(|(_, was)| *was) {
            let label = i18n.tr_args("trade-lens-undo", &[("points", arg(points(i18n, was)))]);
            let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
            if b.clicked() || keys::single(ui, "trade.undo", 'D', b.rect) {
                out.commands.push(set(v, c, was));
                (lens.applied, lens.undo) = (Some((c.tag.clone(), was)), None);
            }
        }
        return;
    }
    let with = |points: i32| {
        let mut t = v.table.clone();
        let per_mille = i16::try_from(points).ok().filter(|p| *p != 0);
        t.set_partner(place, per_mille);
        t
    };
    let (before, after) = (with(now), with(to));
    let (from, till) = (v.effective(&before, p), v.effective(&after, p));
    // Past what an agreement allows, and further than before: a breach, confirmed in its own place.
    let breaks = to > now && v.limit(&after, p).is_some() && till == from;
    if breaks {
        bf_ui_kit::warn(ui, &i18n.tr("trade-lens-breaks"));
    } else {
        change(ui, i18n, v, p, (from, till));
    }
    if src.folder && !breaks {
        bf_ui_kit::small(ui, &i18n.tr("trade-lens-takes-lever"));
    }
    let label = i18n.tr(if breaks {
        "trade-lens-review"
    } else {
        "trade-lens-apply"
    });
    ui.horizontal(|ui| {
        let b = Button::primary(&label).size(ButtonSize::Small).show(ui);
        if b.clicked() || keys::single(ui, "trade.apply", 'A', b.rect) {
            let per_mille = i16::try_from(to).ok().filter(|p| *p != 0);
            if let (true, Some(points)) = (breaks, per_mille) {
                out.breach = Some((c.tag.clone(), points));
            } else {
                out.commands.push(set(v, c, to));
                lens.applied = Some((c.tag.clone(), to));
                lens.undo = Some((c.tag.clone(), now));
            }
            lens.points = None;
        }
        let b = Button::ghost(&i18n.tr("trade-lens-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() || keys::single(ui, "trade.cancel", 'N', b.rect) {
            lens.points = None;
        }
    });
}

/// The order for our adjustment on `c`; none at zero.
fn set(v: &TariffView, c: &CountryLine, to: i32) -> GameCommand {
    GameCommand::SetPartnerTariff {
        tag: v.tag.clone(),
        partner: c.tag.clone(),
        per_mille: i16::try_from(to).ok().filter(|p| *p != 0),
        breach: false,
    }
}

/// The mean rate, and the customs on the year's purchases, before and after.
fn change(ui: &mut Ui, i18n: &I18n, v: &TariffView, p: &PartnerLine, (from, to): (Fixed, Fixed)) {
    let line =
        |key: &str, a: String, b: String| i18n.tr_args(key, &[("from", arg(a)), ("to", arg(b))]);
    bf_ui_kit::body(
        ui,
        &line("trade-lens-rate-change", rate(i18n, from), rate(i18n, to)),
    );
    if v.on && p.imports > 0.0 {
        let takes = |r: Fixed| money_short(i18n, p.imports * r.to_f64_lossy());
        bf_ui_kit::body(
            ui,
            &line("trade-lens-customs-change", takes(from), takes(to)),
        );
        let key = if to > from {
            "trade-lens-customs-up"
        } else {
            "trade-lens-customs-down"
        };
        bf_ui_kit::small(ui, &i18n.tr(key));
    }
}

/// Beside the pointer: the figures of the country under it.
fn slip(ui: &Ui, src: &Sources<'_>, view: &LensView, c: &CountryLine, lens: &Lens, pointer: Pos2) {
    const WIDTH: f32 = 300.0;
    let room = ui.ctx().content_rect().shrink(GAP);
    // On the side of the pointer with the most room, so that it covers what lies ahead the least.
    let right = pointer.x + 24.0 + WIDTH <= room.right();
    let x = pointer.x + if right { 24.0 } else { -24.0 - WIDTH };
    egui::Area::new(egui::Id::NULL.with("bf-trade-slip"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos2(x, pointer.y + 12.0))
        .constrain_to(room)
        .show(ui.ctx(), |ui| {
            bf_ui_kit::overlay(ui, |ui| {
                ui.set_width(WIDTH - space::LG * 2.0);
                ui.spacing_mut().item_spacing.y = space::XS;
                bf_ui_kit::heading(ui, &country_name(src.i18n, &c.tag));
                figures(ui, src, view, c, lens);
                if lens.way == Way::Deals {
                    bf_ui_kit::small(ui, &agreed(src.i18n, c));
                }
                if let Some(why) = c.closed {
                    bf_ui_kit::warn(ui, &src.i18n.tr(closed_key(why)));
                }
                bf_ui_kit::small(ui, &src.i18n.tr("trade-lens-click"));
            });
        });
}
