//! Campaign HUD at the top of the screen, over the map.
//!
//! - Top left: the player's banner with the economic rank under it, and a panel of figures: a
//!   row of headline indicators with bars, then two compact rows whose labels live in the
//!   tooltips.
//! - Top right: date and speed controls.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::theme::{sans, sans_semibold, stamp, typed_bold};
use bf_ui_kit::tokens::{color, dossier as d, radius, shadow, size, space};
use bf_ui_kit::{Icon, dossier, paint_icon, tool_button};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::flags::{Flags, paint_flag};
use crate::government::Accounts;
use crate::keys::{self, id};
use crate::sim::Snapshot;
use crate::text::{
    country_name, date_long, difficulty_key, economy_source, money_exact, money_short, money_unit,
    social_source, status_line,
};
use crate::world::{Source, World};
use bf_ui_kit::Trend;

const MARGIN: f32 = 12.0;
const BANNER: Vec2 = Vec2::new(84.0, 60.0);
const COL_W: f32 = 138.0;
const COLS: usize = 5;
const ROW1_H: f32 = 46.0;
const ROW_H: f32 = 26.0;
const PAD: f32 = 10.0;
const TIME_H: f32 = 56.0;

/// Lowest screen y used by the HUD on the right, for panels placed under it.
pub const RIGHT_BOTTOM: f32 = MARGIN + TIME_H + MARGIN;
/// Lowest screen y used by the country figures on the left, for windows across the screen.
pub const LEFT_BOTTOM: f32 = MARGIN + ROW1_H + ROW_H * 2.0 + PAD * 2.0 + MARGIN;

#[derive(Default)]
pub struct BarResponse {
    pub open_country: bool,
    pub toggle_pause: bool,
    pub speed: Option<u8>,
    pub open_menu: bool,
    /// A block was clicked: the screen its figure comes from.
    pub open: Option<super::tiles::Open>,
}

/// Where the two panels go: the HUD layout's rectangles; `None` hides a panel.
#[derive(Clone, Copy)]
pub struct Places {
    pub corner: Option<Rect>,
    pub time: Option<Rect>,
    /// The figures folded for want of room: the banner alone (it opens the country panel,
    /// which shows the same figures).
    pub banner_only: bool,
}

/// Size of the country figures with the banner.
pub fn corner_size(tiles: usize) -> Vec2 {
    let tiles = tiles.clamp(super::tiles::MIN, super::tiles::MAX);
    let rows = tiles.div_ceil(super::tiles::COLS);
    let cols = tiles.min(super::tiles::COLS);
    // At least as tall as the banner with its medallion.
    let height = (ROW1_H + ROW_H * (rows - 1) as f32 + PAD * 2.0).max(BANNER.y + 30.0);
    Vec2::new(
        BANNER.x - 6.0 + COL_W * cols as f32 + PAD * 2.0 + 6.0,
        height,
    )
}

/// Width of the date: whole on a screen with room to spare beside the country figures, smaller on
/// a narrow one, where the room between them and this panel is for the notices.
fn date_width(screen: Rect) -> f32 {
    if screen.width() < NARROW {
        return DATE_NARROW;
    }
    210.0
}

/// Under this width of screen the date takes [`DATE_NARROW`], enough for the longest one, whole,
/// at the smallest letter ("28 de fevereiro de 1959").
const NARROW: f32 = 1500.0;
const DATE_NARROW: f32 = 162.0;

const TIME_BUTTON: f32 = 32.0;
const TIME_SMALL: f32 = 28.0;
const TIME_FIXED: f32 = TIME_SMALL * 2.0 + TIME_BUTTON * 2.0 + space::SM * 4.0;

/// Size of the date and speed panel on `screen`.
pub fn time_size(screen: Rect) -> Vec2 {
    Vec2::new(TIME_FIXED + date_width(screen) + PAD * 2.0, TIME_H)
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    screen: Rect,
    places: Places,
    i18n: &I18n,
    world: Option<&World>,
    flags: &Flags,
    player: Option<usize>,
    extra: Extra<'_>,
) -> BarResponse {
    let mut out = BarResponse::default();
    if let Some(r) = places.time {
        time_panel(ui, screen, r.min, i18n, extra.snap, &mut out);
    }
    if let (Some(world), Some(p), Some(r)) = (world, player, places.corner) {
        if places.banner_only {
            banner_ui(
                &mut figures_ui(ui, r),
                Rect::from_min_size(r.min, BANNER),
                i18n,
                world,
                flags,
                p,
                &mut out,
            );
        } else {
            corner_panel(ui, r.min, i18n, world, flags, p, &extra, &mut out);
        }
    }
    out
}

/// The frame of the country figures in `rect`, and the ui whose widgets are its children for
/// screen readers and for the layout tests.
fn figures_ui(ui: &mut Ui, rect: Rect) -> Ui {
    let id = super::mark_frame(ui, rect, "country-figures");
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .accessibility_parent(id),
    )
}

/// A tooltip in the shape: title and value, a summary, then the parts the value comes from.
struct Tip {
    title: String,
    value: String,
    summary: Vec<String>,
    breakdown: Vec<(String, String)>,
    footer: Vec<String>,
    /// The figure's closed years, for a chart under the summary.
    series: Option<Trend>,
    /// How the figure moved, written beside its value.
    change: Option<Moved>,
    /// The chart and the parts come first; the summary and the sources are small lines at the end.
    chart_first: bool,
}

/// How a figure moved lately, written, and whether that is good news; `None` where it is neither.
#[derive(Clone, Debug, PartialEq)]
struct Moved {
    text: String,
    good: Option<bool>,
}

#[derive(Clone, Copy)]
enum SeriesKind {
    Count,
    Money,
    Share,
    /// Already in percent (inflation, the rate): moves in points.
    Percent,
    Years,
}

struct Item {
    icon: Icon,
    value: String,
    /// 0–1, for the headline row.
    bar: Option<f32>,
    tip: Tip,
    /// A figure of a week that comes in or goes out: its bars and its mark.
    flow: Option<WeekFlow>,
}

/// The block of the week's primary result, on a slip of its own.
struct WeekFlow {
    weeks: std::sync::Arc<crate::budget_weeks::BudgetWeeks>,
    negative: bool,
    /// The surplus the interest eats, written: the alert beside the number says it.
    short: Option<String>,
}

/// What the blocks read besides the map's figures.
#[derive(Clone, Copy)]
pub struct Extra<'a> {
    pub snap: &'a Snapshot,
    pub tree: Option<&'a bf_sim::research::TechTree>,
    /// The blocks to show, in order.
    pub tiles: &'a [&'static str],
}

/// The parts of the legitimacy: what the movements, the last strike and the decrees took from it,
/// and what the head of government and the monuments added.
fn legitimacy_parts(i18n: &I18n, l: &crate::laws_view::Live) -> Vec<(String, String)> {
    let plus = |v: i32| format!("+{}", crate::text::pct_read(i18n, f64::from(v) / 10.0));
    let head = l.head.as_ref().map(|name| {
        let name = bf_i18n::Arg::String(name.clone());
        (
            i18n.tr_args("tile-legitimacy-head", &[("name", name)]),
            plus(bf_sim::characters::HEAD_LEGITIMACY),
        )
    });
    let monuments =
        (l.monuments > 0).then(|| (i18n.tr("tile-legitimacy-monuments"), plus(l.monuments)));
    let less = |key: &str, v: i32| {
        let value = crate::text::pct_read(i18n, f64::from(v) / 10.0);
        (v > 0).then(|| (i18n.tr(key), format!("−{value}")))
    };
    let board = l.board.as_ref();
    let moved = board.and_then(|b| less("governing-movements", b.movements));
    let strike = board.and_then(|b| less("governing-part-strike", b.strike.unwrap_or(0)));
    let decree = board.and_then(|b| less("decree-title", b.decree.unwrap_or(0)));
    let parts = moved.into_iter().chain(head).chain(monuments);
    parts.chain(strike).chain(decree).collect()
}

/// Blocks that read the treasury, the debt, politics, works and research.
fn extra_items(i18n: &I18n, x: &Extra<'_>, colonies: bool) -> Vec<(&'static str, Item)> {
    use super::budget::WEEKS;
    // Money short enough for a block: "−US$ 590 mi".
    let signed_money = |_: &I18n, v: f64| {
        if v < 0.0 {
            format!("−{}", money_short(i18n, -v))
        } else {
            money_short(i18n, v)
        }
    };
    let unknown = i18n.tr("bar-unknown");
    let simple = |key: &'static str, value: String, bar: Option<f32>, summary: Vec<String>| {
        let def = super::tiles::def(key).expect("block");
        (
            key,
            Item {
                icon: def.icon,
                bar,
                flow: None,
                tip: Tip {
                    title: i18n.tr(def.name),
                    value: value.clone(),
                    summary,
                    breakdown: Vec::new(),
                    footer: Vec::new(),
                    series: None,
                    change: None,
                    chart_first: false,
                },
                value,
            },
        )
    };
    // Percent a year, written like the other blocks' shares.
    let percent = |p: f64| pct(i18n, p / 100.0);
    let fx = |x: laplace_schelling::Fixed| x.to_f64_lossy();
    let mut out = Vec::new();
    let g = x.snap.government.as_deref();
    let gdp = g.map_or(0.0, |g| g.gdp_last_year);
    let share_of_gdp = |v: f64| {
        if gdp > 0.0 {
            pct(i18n, v / gdp)
        } else {
            unknown.clone()
        }
    };
    out.push(simple(
        "treasury",
        g.map_or(unknown.clone(), |g| signed_money(i18n, g.treasury)),
        None,
        vec![
            i18n.tr("tile-treasury-tip"),
            g.map_or(String::new(), |g| {
                i18n.tr_args(
                    "tile-treasury-reserve",
                    &[(
                        "reserve",
                        Arg::String(crate::text::money(i18n, g.reserve())),
                    )],
                )
            }),
        ],
    ));
    // Before a week closes, what the budget's rule expects of it; without that, no figure.
    let known = g.filter(|g| g.accounts != Accounts::Empty);
    let of_week = |tip: &str| {
        let mut tips = vec![i18n.tr(tip)];
        match g.map(|g| (g, g.accounts)) {
            Some((g, Accounts::Expected)) => tips.push(g.first_week(i18n, "tile-expected")),
            Some((g, Accounts::Empty)) => tips.push(g.first_week(i18n, "tile-first-week")),
            Some((_, Accounts::Foreseen)) => {
                tips.extend(
                    x.snap
                        .foreseen
                        .and_then(|f| f.tip(i18n, crate::forecast::Closes::Week)),
                );
            }
            Some((_, Accounts::Settled)) | None => {}
        }
        tips
    };
    // The week itself, not a year of it: what the player's last decisions did.
    let weeks = &x.snap.weeks;
    let result = known.map(|g| crate::government::primary(&g.budget));
    let mut primary = simple(
        "primary",
        result.map_or(unknown.clone(), |v| super::primary::signed_short(i18n, v)),
        None,
        of_week("tile-primary-tip"),
    );
    if let Some(v) = result {
        let short = (weeks.last()).and_then(|w| super::primary::short_after_interest(i18n, w));
        primary.1.tip.summary.extend(short.clone());
        primary.1.tip.breakdown = super::primary::breakdown(i18n, weeks);
        primary
            .1
            .tip
            .footer
            .extend(super::primary::short_record(i18n, weeks));
        primary.1.flow = Some(WeekFlow {
            weeks: std::sync::Arc::clone(weeks),
            negative: v < 0.0,
            short,
        });
    }
    out.push(primary);
    out.push(simple(
        "balance",
        known.map_or(unknown.clone(), |g| signed_money(i18n, g.balance() * WEEKS)),
        None,
        of_week("tile-balance-tip"),
    ));
    out.push(simple(
        "taxes",
        known.map_or(unknown.clone(), |g| {
            share_of_gdp(fx(g.budget.revenue) * WEEKS)
        }),
        None,
        of_week("tile-taxes-tip"),
    ));
    // The public debt in dollars, as the owner asked to see it; the share of GDP, who holds it
    // and the interest of a year on hover.
    let mut debt = simple(
        "debt",
        g.map_or(unknown.clone(), |g| {
            money_short(i18n, fx(g.money.total_debt()))
        }),
        None,
        vec![
            i18n.tr("tile-debt-tip"),
            g.map_or(String::new(), |g| {
                i18n.tr_args(
                    "tile-debt-total",
                    &[
                        (
                            "amount",
                            Arg::String(crate::text::money(i18n, fx(g.money.total_debt()))),
                        ),
                        ("gdp", Arg::String(share_of_gdp(fx(g.money.total_debt())))),
                    ],
                )
            }),
        ],
    );
    if colonies && gdp > 0.0 {
        debt.1.tip.summary.push(i18n.tr("tile-gdp-with-colonies"));
    }
    if let Some(g) = g {
        let m = &g.money;
        debt.1.tip.breakdown = [
            ("gov-debt-home", fx(m.debt_home)),
            ("gov-debt-bank", fx(m.debt_bank)),
            ("gov-debt-abroad", fx(m.debt_abroad)),
            ("gov-debt-fx", fx(m.debt_fx_local())),
        ]
        .into_iter()
        .filter(|(_, v)| *v > 0.0)
        .map(|(k, v)| (i18n.tr(k), money_short(i18n, v)))
        .chain(std::iter::once((
            i18n.tr("tile-debt-interest"),
            known.map_or(unknown.clone(), |g| {
                money_short(i18n, g.debt_interest() * WEEKS)
            }),
        )))
        // Reparations and war debts: owed, and not in the figure above.
        .chain((g.owed_governments > 0.0).then(|| {
            (
                i18n.tr("gov-debt-governments"),
                money_short(i18n, g.owed_governments),
            )
        }))
        .collect();
    }
    out.push(debt);
    out.push(simple(
        "inflation",
        g.map_or(unknown.clone(), |g| percent(fx(g.money.inflation))),
        None,
        vec![i18n.tr("tile-inflation-tip")],
    ));
    out.push(simple(
        "policy-rate",
        g.map_or(unknown.clone(), |g| percent(fx(g.money.policy_rate))),
        None,
        vec![i18n.tr("tile-policy-rate-tip")],
    ));
    let laws = x.snap.laws.as_deref();
    let mut legitimacy = simple(
        "legitimacy",
        laws.map_or(unknown.clone(), |l| {
            pct(i18n, f64::from(l.legitimacy) / 1000.0)
        }),
        laws.map(|l| f32::from(l.legitimacy) / 1000.0),
        vec![i18n.tr("tile-legitimacy-tip")],
    );
    if let Some(l) = laws {
        legitimacy.1.tip.breakdown = legitimacy_parts(i18n, l);
        if !legitimacy.1.tip.breakdown.is_empty() {
            let first = laplace_schelling::calendar::Date::new(x.snap.date.year, 1, 1);
            let date = bf_i18n::Arg::String(crate::text::date_short(i18n, first));
            let note = i18n.tr_args("tile-legitimacy-parts", &[("date", date)]);
            legitimacy.1.tip.summary.push(note);
        }
    }
    out.push(legitimacy);
    let mut movements = simple(
        "movements",
        laws.map_or(unknown.clone(), |l| i18n.int(l.movements.len() as i64)),
        None,
        vec![i18n.tr("tile-movements-tip")],
    );
    if let (Some(l), Some(cat)) = (laws, crate::laws_view::Catalogue::shared())
        && let Some(view) = cat.country(&l.tag, Some(l))
    {
        movements.1.tip.breakdown = l
            .movements
            .iter()
            .map(|(k, m)| {
                (
                    i18n.tr(&format!("movement-{}", view.movement_key(usize::from(*k)))),
                    pct(i18n, f64::from(m.support) / 1000.0),
                )
            })
            .collect();
    }
    out.push(movements);
    let journal = x.snap.journal.as_deref();
    out.push(simple(
        "works",
        journal.map_or(unknown.clone(), |j| {
            i18n.int((j.works.public + j.works.private) as i64)
        }),
        None,
        vec![journal.map_or(String::new(), |j| {
            i18n.tr_args(
                "outliner-works-count",
                &[
                    ("public", Arg::String(i18n.int(j.works.public as i64))),
                    ("private", Arg::String(i18n.int(j.works.private as i64))),
                ],
            )
        })],
    ));
    // The focus, or the technology the country is closest to on its own.
    let research = journal.and_then(|j| j.research.first());
    let tech = research
        .and_then(|r| x.tree?.techs.get(usize::from(r.tech)))
        .map(|t| i18n.tr(&format!("tech-{}", t.key)));
    out.push(simple(
        "research",
        research.map_or(unknown.clone(), |r| pct(i18n, f64::from(r.progress))),
        research.map(|r| r.progress),
        vec![tech.unwrap_or_else(|| i18n.tr("outliner-research-none"))],
    ));
    out
}

fn rank(i18n: &I18n, r: usize) -> String {
    i18n.tr_args("bar-rank", &[("rank", Arg::String(r.to_string()))])
}

fn pct(i18n: &I18n, share: f64) -> String {
    let v = share * 100.0;
    let digits = if v < 10.0 { 1 } else { 0 };
    i18n.tr_args(
        "bar-percent",
        &[("value", Arg::String(i18n.decimal(v, digits)))],
    )
}

fn years(i18n: &I18n, v: f64) -> String {
    i18n.tr_args("bar-years", &[("value", Arg::String(i18n.decimal(v, 1)))])
}

/// Figures of the country `p`: the simulation's during a campaign, read once a month.
fn items(i18n: &I18n, world: &World, p: usize) -> (Vec<Item>, Vec<Item>, Vec<Item>) {
    let c = &world.countries[p];
    let table = world.figures();
    let f = &table.countries[p];
    let live = matches!(table.source, Source::Live { .. });
    let unknown = i18n.tr("bar-unknown");
    let social = social_source(i18n, table.source);
    // Life expectancy: the simulation's last closed year once there is one (the chart's source
    // too); the 1925 data, said so, before it.
    let mut life_source = if f.life_simulated {
        vec![i18n.tr("hud-life-simulated")]
    } else if live {
        vec![i18n.tr("hud-life-scenario"), i18n.tr("source-social")]
    } else {
        vec![i18n.tr("source-social")]
    };
    if p >= world.scenario_countries && !f.life_simulated {
        life_source.insert(0, i18n.tr("hud-life-inherited"));
    }
    let economy = economy_source(i18n, table.source);
    let unit = money_unit(i18n, table.source);
    let due = i18n.tr("hud-due-to");
    let pop = f.population;
    let gdppc = f.gdp_per_capita();
    let tip = |title: &str,
               value: &str,
               summary: Vec<String>,
               breakdown: Vec<(String, String)>,
               footer: Vec<String>| Tip {
        title: i18n.tr(title),
        value: value.to_owned(),
        summary,
        breakdown,
        footer,
        series: None,
        change: None,
        chart_first: false,
    };

    // Row 1: headline indicators with bars.
    let quality_value = f
        .quality
        .map_or(unknown.clone(), |q| i18n.decimal(q.index, 1));
    let quality_breakdown = match f.quality {
        Some(q) => vec![
            (
                format!(
                    "{} ({})",
                    i18n.tr("bar-quality-income"),
                    money_exact(i18n, gdppc)
                ),
                i18n.decimal(q.income, 2),
            ),
            (
                format!(
                    "{} ({})",
                    i18n.tr("bar-quality-health"),
                    f.life_expectancy
                        .map_or(unknown.clone(), |l| years(i18n, l))
                ),
                i18n.decimal(q.health, 2),
            ),
            (
                format!(
                    "{} ({})",
                    i18n.tr("bar-quality-education"),
                    f.literacy.map_or(unknown.clone(), |l| pct(i18n, l))
                ),
                i18n.decimal(q.education, 2),
            ),
        ],
        None => vec![],
    };
    let mut quality_summary = vec![i18n.tr("bar-quality-tip")];
    if f.quality.is_none() {
        quality_summary.push(i18n.tr("bar-quality-missing"));
    } else if live && !f.life_simulated {
        quality_summary.push(i18n.tr("hud-quality-life-scenario"));
    }
    if !quality_breakdown.is_empty() {
        quality_summary.push(due.clone());
    }
    let row1 = vec![
        Item {
            icon: Icon::Heart,
            value: quality_value.clone(),
            bar: f.quality.map(|q| (q.index / 100.0) as f32),
            flow: None,
            tip: tip(
                "bar-quality",
                &quality_value,
                quality_summary,
                quality_breakdown,
                vec![
                    f.rank_quality.map(|r| rank(i18n, r)).unwrap_or_default(),
                    social.clone(),
                ],
            ),
        },
        {
            let v = f.literacy.map_or(unknown.clone(), |l| pct(i18n, l));
            Item {
                icon: Icon::Book,
                bar: f.literacy.map(|l| l as f32),
                flow: None,
                tip: tip(
                    "bar-literacy",
                    &v,
                    vec![i18n.tr("bar-literacy-tip")],
                    vec![],
                    vec![social.clone()],
                ),
                value: v,
            }
        },
        {
            let v = f
                .life_expectancy
                .map_or(unknown.clone(), |l| years(i18n, l));
            Item {
                icon: Icon::Hourglass,
                bar: None,
                flow: None,
                tip: tip(
                    "bar-life",
                    &v,
                    vec![i18n.tr("bar-life-tip")],
                    vec![],
                    life_source,
                ),
                value: v,
            }
        },
        {
            let v = f.urbanization.map_or(unknown.clone(), |u| pct(i18n, u));
            Item {
                icon: Icon::City,
                bar: f.urbanization.map(|u| u as f32),
                flow: None,
                tip: tip(
                    "bar-urban",
                    &v,
                    vec![i18n.tr("bar-urban-tip")],
                    vec![],
                    vec![social.clone()],
                ),
                value: v,
            }
        },
        {
            let v = money_exact(i18n, gdppc);
            Item {
                icon: Icon::Coin,
                bar: None,
                flow: None,
                tip: tip(
                    "hud-per-capita",
                    &v,
                    vec![i18n.tr("hud-per-capita-tip"), unit.clone()],
                    vec![],
                    economy.clone(),
                ),
                value: v,
            }
        },
    ];

    // Row 2: size of the country.
    let gdp = money_short(i18n, f.gdp);
    let population = i18n.compact_short(pop);
    let has_colonies = c.has_colonies();
    let split = |metro: String, colonies: String, total: String| -> Vec<(String, String)> {
        if has_colonies {
            vec![
                (i18n.tr("hud-metropole"), metro),
                (i18n.tr("hud-colonies"), colonies),
                (i18n.tr("hud-total"), total),
            ]
        } else {
            vec![]
        }
    };
    let density = i18n.tr_args(
        "hud-density-value",
        &[(
            "value",
            Arg::String(i18n.decimal(pop / c.area_km2.max(1.0), 1)),
        )],
    );
    let area = i18n.tr_args(
        "stat-area-value",
        &[("value", Arg::String(i18n.compact_short(c.area_km2)))],
    );
    let states = i18n.int(c.states.len() as i64);
    let area_of = |v: f64| {
        i18n.tr_args(
            "stat-area-value",
            &[("value", Arg::String(i18n.compact_short(v)))],
        )
    };
    let row2 = vec![
        Item {
            icon: Icon::Chart,
            bar: None,
            flow: None,
            tip: tip(
                "bar-gdp",
                &gdp,
                [
                    vec![i18n.tr("bar-gdp-tip"), unit.clone()],
                    if live && has_colonies {
                        vec![i18n.tr("hud-gdp-split")]
                    } else {
                        vec![]
                    },
                    vec![due.clone()],
                ]
                .concat(),
                [
                    vec![
                        (i18n.tr("bar-population"), i18n.compact(pop)),
                        (
                            i18n.tr("hud-per-capita"),
                            format!("× {}", money_exact(i18n, gdppc)),
                        ),
                    ],
                    split(
                        money_short(i18n, f.gdp),
                        money_short(i18n, f.colonial_gdp),
                        money_short(i18n, f.total_gdp()),
                    ),
                ]
                .concat(),
                [vec![rank(i18n, f.rank_gdp)], economy.clone()].concat(),
            ),
            value: gdp,
        },
        Item {
            icon: Icon::People,
            bar: None,
            flow: None,
            tip: tip(
                "bar-population",
                &population,
                vec![i18n.tr("bar-population-tip"), i18n.int(pop as i64)],
                split(
                    i18n.compact(pop),
                    i18n.compact(f.colonial_population),
                    i18n.compact(f.total_population()),
                ),
                vec![rank(i18n, f.rank_population), economy[0].clone()],
            ),
            value: population,
        },
        Item {
            icon: Icon::Density,
            bar: None,
            flow: None,
            tip: tip(
                "hud-density",
                &density,
                vec![i18n.tr("hud-density-tip")],
                vec![],
                vec![],
            ),
            value: density,
        },
        Item {
            icon: Icon::Map,
            bar: None,
            flow: None,
            tip: tip(
                "hud-area",
                &area,
                vec![
                    i18n.tr("hud-area-tip"),
                    i18n.tr_args(
                        "stat-area-value",
                        &[("value", Arg::String(i18n.int(c.area_km2.round() as i64)))],
                    ),
                ],
                split(
                    area_of(c.area_km2),
                    area_of(c.colonial_area_km2),
                    area_of(c.area_km2 + c.colonial_area_km2),
                ),
                vec![],
            ),
            value: area,
        },
        Item {
            icon: Icon::Grid,
            bar: None,
            flow: None,
            tip: tip(
                "hud-states",
                &states,
                vec![i18n.tr("hud-states-tip")],
                split(
                    i18n.int(c.states.len() as i64),
                    i18n.int(c.colonial_states.len() as i64),
                    i18n.int((c.states.len() + c.colonial_states.len()) as i64),
                ),
                vec![],
            ),
            value: states,
        },
    ];

    // Row 3: place in the world.
    let gdp_share = pct(i18n, f.total_gdp() / table.world_gdp.max(1.0));
    let pop_share = pct(i18n, f.total_population() / table.world_population.max(1.0));
    let rank_value =
        |r: usize| i18n.tr_args("hud-rank-value", &[("rank", Arg::String(r.to_string()))]);
    let quality_rank = f.rank_quality.map_or(unknown.clone(), rank_value);
    let population_rank = rank_value(f.rank_population);
    let subjects: Vec<(String, String)> = c
        .subjects
        .iter()
        .map(|&s| {
            let sc = &world.countries[s];
            (country_name(i18n, sc.tag()), status_line(i18n, world, sc))
        })
        .collect();
    let subjects_value = i18n.int(subjects.len() as i64);
    let row3 = vec![
        Item {
            icon: Icon::Pie,
            bar: None,
            flow: None,
            tip: tip(
                "hud-gdp-share",
                &gdp_share,
                vec![
                    i18n.tr("hud-gdp-share-tip"),
                    i18n.tr("hud-includes-colonies"),
                ],
                vec![],
                [
                    vec![i18n.tr_args(
                        "hud-world-total",
                        &[("value", Arg::String(money_short(i18n, table.world_gdp)))],
                    )],
                    economy.clone(),
                ]
                .concat(),
            ),
            value: gdp_share,
        },
        Item {
            icon: Icon::Globe,
            bar: None,
            flow: None,
            tip: tip(
                "hud-pop-share",
                &pop_share,
                vec![
                    i18n.tr("hud-pop-share-tip"),
                    i18n.tr("hud-includes-colonies"),
                ],
                vec![],
                vec![i18n.tr_args(
                    "hud-world-total",
                    &[("value", Arg::String(i18n.compact(table.world_population)))],
                )],
            ),
            value: pop_share,
        },
        Item {
            icon: Icon::Heart,
            bar: None,
            flow: None,
            tip: tip(
                "hud-rank-quality",
                &quality_rank,
                vec![i18n.tr("bar-quality-tip")],
                vec![],
                vec![],
            ),
            value: quality_rank,
        },
        Item {
            icon: Icon::People,
            bar: None,
            flow: None,
            tip: tip(
                "hud-rank-population",
                &population_rank,
                vec![i18n.tr("bar-population-tip")],
                vec![],
                vec![],
            ),
            value: population_rank,
        },
        Item {
            icon: Icon::Crown,
            bar: None,
            flow: None,
            tip: tip(
                "hud-subjects",
                &subjects_value,
                vec![if subjects.is_empty() {
                    i18n.tr("hud-subjects-none")
                } else {
                    i18n.tr("hud-subjects-tip")
                }],
                subjects,
                vec![],
            ),
            value: subjects_value,
        },
    ];
    // The figures the simulation keeps year by year get their chart.
    let (mut row1, mut row2, row3) = (row1, row2, row3);
    let chart = |tip: &mut Tip, which: Figure| {
        tip.series = figure_series(i18n, table, p, which);
        tip.change = figure_change(i18n, table, p, which);
        tip.chart_first = tip.series.is_some();
        // The parts stand right under the chart: nothing is said before them.
        tip.summary.retain(|l| !tip.chart_first || *l != due);
        let place = match which {
            Figure::Gdp => f.rank_gdp,
            Figure::Population => f.rank_population,
            _ => return,
        };
        if tip.chart_first {
            let place = rank(i18n, place);
            tip.footer.retain(|l| *l != place);
            tip.breakdown.push((i18n.tr("hud-place"), place));
        }
    };
    chart(&mut row1[1].tip, Figure::Literacy);
    chart(&mut row1[2].tip, Figure::Life);
    chart(&mut row1[3].tip, Figure::Urban);
    chart(&mut row1[4].tip, Figure::GdpPerCapita);
    chart(&mut row2[0].tip, Figure::Gdp);
    chart(&mut row2[1].tip, Figure::Population);
    (row1, row2, row3)
}

#[allow(clippy::too_many_arguments)]
fn corner_panel(
    ui: &mut Ui,
    origin: Pos2,
    i18n: &I18n,
    world: &World,
    flags: &Flags,
    p: usize,
    extra: &Extra<'_>,
    out: &mut BarResponse,
) {
    let (row1, row2, row3) = items(i18n, world, p);
    // Every block by its key; the panel takes the ones chosen, in their order.
    let mut all: Vec<(&'static str, Item)> = super::tiles::FIGURES
        .iter()
        .copied()
        .zip(row1.into_iter().chain(row2).chain(row3))
        .collect();
    let mut extra_all = extra_items(i18n, extra, world.countries[p].has_colonies());
    // The money blocks kept year by year get their chart too.
    let table = world.figures();
    for (key, item) in &mut extra_all {
        let which = match *key {
            "debt" => Figure::Debt,
            "treasury" => Figure::Treasury,
            "inflation" => Figure::Inflation,
            "policy-rate" => Figure::Rate,
            _ => continue,
        };
        item.tip.series = figure_series(i18n, table, p, which);
        item.tip.change = figure_change(i18n, table, p, which);
    }
    all.extend(extra_all);
    let mut chosen: Vec<(&'static str, Item)> = Vec::new();
    for key in extra.tiles {
        if let Some(i) = all.iter().position(|(k, _)| k == key) {
            chosen.push(all.swap_remove(i));
        }
    }
    let size = corner_size(chosen.len());
    let banner = Rect::from_min_size(origin, BANNER);
    let panel = Rect::from_min_size(
        Pos2::new(banner.right() - 6.0, banner.top()),
        Vec2::new(size.x - BANNER.x + 6.0, size.y),
    );

    // One card behind the flag and the figures; it also blocks clicks from reaching the map.
    bf_ui_kit::paint_card(ui, panel.union(banner));
    // The banner is part of it.
    let ui = &mut figures_ui(ui, panel.union(banner));
    ui.interact(
        panel,
        ui.make_persistent_id("hud-panel"),
        Sense::click_and_drag(),
    );
    let left = panel.left() + 6.0 + PAD;
    let rows_top = panel.top() + PAD;
    let rule = |ui: &Ui, y: f32| {
        ui.painter().hline(
            (left - 2.0)..=(panel.right() - PAD),
            y,
            Stroke::new(1.0, d::FOLDER_EDGE),
        );
    };

    // The first row large, with a bar for the shares; the others compact.
    for (n, (key, item)) in chosen.iter().enumerate() {
        let (row, col) = (n / COLS, n % COLS);
        let cell = if row == 0 {
            Rect::from_min_size(
                Pos2::new(left + COL_W * col as f32, rows_top),
                Vec2::new(COL_W - 6.0, ROW1_H - 4.0),
            )
        } else {
            Rect::from_min_size(
                Pos2::new(
                    left + COL_W * col as f32,
                    rows_top + ROW1_H + 2.0 + ROW_H * (row - 1) as f32,
                ),
                Vec2::new(COL_W - 6.0, ROW_H - 2.0),
            )
        };
        // A bar only where the figure has a known ceiling; its track stays when the data lacks.
        let track = super::tiles::SHARES.contains(key);
        let open = super::tiles::def(key).and_then(|d| d.open);
        let change = change_of(i18n, table, p, key);
        if cell_ui(ui, i18n, cell, item, row == 0, track, open, key, change) {
            out.open = open;
        }
    }
    if chosen.len() > COLS {
        rule(ui, rows_top + ROW1_H);
    }

    banner_ui(ui, banner, i18n, world, flags, p, out);
}

/// Side of the alert beside a surplus the interest eats.
const ALERT: f32 = 13.0;

/// Side of the arrow that says whether a figure rose or fell.
const CHANGE: f32 = 8.0;

/// What the last closed year of a figure did against the year before.
struct Change {
    up: bool,
    /// Whether that is good for the country; `None` where it is neither.
    good: Option<bool>,
    /// Both years with their values.
    line: String,
}

/// The change of the block `key`; `None` for a block the simulation does not keep by year,
/// without two years in a row, and where both years read the same.
fn change_of(
    i18n: &I18n,
    table: &crate::world::FigureTable,
    p: usize,
    key: &str,
) -> Option<Change> {
    // Whether a rise is good: a debt and an inflation are not to grow, and a population or a
    // city is only larger.
    let (which, rise) = match key {
        "population" => (Figure::Population, None),
        "gdp" => (Figure::Gdp, Some(true)),
        "per-capita" => (Figure::GdpPerCapita, Some(true)),
        "literacy" => (Figure::Literacy, Some(true)),
        "urban" => (Figure::Urban, None),
        "life" => (Figure::Life, Some(true)),
        "debt" => (Figure::Debt, Some(false)),
        "inflation" => (Figure::Inflation, Some(false)),
        _ => return None,
    };
    let (kind, points, _) = figure_points(table, p, which)?;
    let [.., (before, was), (year, now)] = points[..] else {
        return None;
    };
    let (old, new) = (write_value(i18n, kind, was), write_value(i18n, kind, now));
    if year != before + 1 || old == new {
        return None;
    }
    let up = now > was;
    let line = i18n.tr_args(
        "hud-change-line",
        &[
            ("year", Arg::String(year.to_string())),
            ("now", Arg::String(new)),
            ("before", Arg::String(before.to_string())),
            ("was", Arg::String(old)),
        ],
    );
    Some(Change {
        up,
        good: rise.map(|r| r == up),
        line,
    })
}

/// Draws a block; true when it was clicked and it opens a screen.
#[allow(clippy::too_many_arguments)]
fn cell_ui(
    ui: &mut Ui,
    i18n: &I18n,
    cell: Rect,
    item: &Item,
    headline: bool,
    track: bool,
    open: Option<super::tiles::Open>,
    key: &str,
    change: Option<Change>,
) -> bool {
    let opens = open.is_some();
    let response = ui.interact(
        cell,
        ui.make_persistent_id(("hud-cell", key)),
        if opens {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let short = item.flow.as_ref().and_then(|f| f.short.as_deref());
    let a11y = match short {
        Some(short) => format!("{}: {}. {short}", item.tip.title, item.value),
        None => format!("{}: {}", item.tip.title, item.value),
    };
    response.widget_info(|| {
        let role = if opens {
            egui::Role::Button
        } else {
            egui::Role::Label
        };
        egui::WidgetInfo::labeled(role, true, a11y.clone())
    });
    let painter = ui.painter();
    // Only what a click opens lights up. The red of a deficit is an ink for paper, not for the
    // card: the week's result has a slip under it.
    let under = match (item.flow.is_some(), opens && response.hovered()) {
        (true, true) => Some(d::PAPER_HOVER),
        (true, false) => Some(d::PAPER),
        (false, true) => Some(d::FOLDER_HOVER),
        (false, false) => None,
    };
    if let Some(under) = under {
        painter.rect_filled(cell.expand(2.0), radius::SM, under);
    }
    // The bars under the number take the height the large icon would.
    let bars = headline && item.flow.is_some();
    let icon_size = if headline && !bars { 22.0 } else { 16.0 };
    let icon_rect = Rect::from_min_size(
        Pos2::new(
            cell.left() + 2.0,
            cell.top()
                + if bars {
                    1.0
                } else if headline {
                    4.0
                } else {
                    (cell.height() - 16.0) / 2.0
                },
        ),
        Vec2::splat(icon_size),
    );
    paint_icon(
        ui,
        item.icon,
        icon_rect,
        if headline {
            d::INK
        } else {
            d::INK_MUTED_ON_FOLDER
        },
    );
    let tx = icon_rect.right() + if headline { 8.0 } else { 6.0 };
    // The value at its size when it fits; smaller, then cut, when it does not.
    let alert = if short.is_some() { ALERT + 4.0 } else { 0.0 };
    let arrow = if change.is_some() { CHANGE + 3.0 } else { 0.0 };
    let room = cell.right() - tx - 2.0 - alert - arrow;
    let tone = match &item.flow {
        Some(f) if f.negative => d::STAMP,
        Some(_) => d::INK_POSITIVE,
        None => d::INK,
    };
    let (mut size, floor) = if headline { (16.0, 12.0) } else { (13.0, 11.0) };
    let painter = ui.painter();
    while size > floor
        && painter
            .layout_no_wrap(item.value.clone(), typed_bold(size), d::INK)
            .size()
            .x
            > room
    {
        size -= 1.0;
    }
    let (galley, _) = super::journal::one_line(painter, &item.value, typed_bold(size), tone, room);
    let written = galley.size().x;
    painter.galley(
        Pos2::new(tx, icon_rect.center().y - galley.size().y / 2.0),
        galley,
        tone,
    );
    if let Some(c) = &change {
        let at = Pos2::new(tx + written + 3.0 + CHANGE / 2.0, icon_rect.center().y);
        let mark = Rect::from_center_size(at, Vec2::splat(CHANGE));
        bf_ui_kit::figures::paint_change(ui, mark, c.up, c.good);
    }
    if short.is_some() {
        let at = Pos2::new(cell.right() - 1.0 - ALERT / 2.0, icon_rect.center().y);
        let mark = Rect::from_center_size(at, Vec2::splat(ALERT));
        paint_icon(ui, Icon::Alert, mark, d::STAMP);
    }
    if let Some(f) = item.flow.as_ref().filter(|_| bars) {
        let plot = Rect::from_min_max(
            Pos2::new(cell.left() + 2.0, icon_rect.bottom() + 3.0),
            Pos2::new(cell.right() - 2.0, cell.bottom() - 1.0),
        );
        let ahead = f.weeks.ahead();
        let weeks = f.weeks.shown().iter().chain(ahead);
        let values: Vec<f64> = weeks.map(|w| w.primary).collect();
        let slots = crate::budget_weeks::SHOWN;
        bf_ui_kit::paint_flow(ui, plot, &values, ahead.len(), slots);
    }
    if headline && track {
        let track = Rect::from_min_size(
            Pos2::new(tx, cell.bottom() - 10.0),
            Vec2::new(cell.right() - tx - 6.0, 6.0),
        );
        painter.rect_filled(track, 0.0, d::FOLDER_TAB);
        if let Some(f) = item.bar {
            let mut fill = track;
            fill.set_width(track.width() * f.clamp(0.0, 1.0));
            dossier::hatched_bar(ui, fill, bar_color(f));
        }
    }
    let response = if opens {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    response
        .on_hover_ui(|ui| {
            tooltip(ui, i18n, item);
            if let Some(c) = &change {
                ui.add_space(space::XS);
                bf_ui_kit::small(ui, &c.line);
            }
            if let Some(open) = open {
                ui.add_space(space::XS);
                ui.label(
                    egui::RichText::new(i18n.tr(open.hint()))
                        .font(sans_semibold(size::SMALL))
                        .color(color::ACCENT),
                );
            }
        })
        .clicked()
}

/// Low values red, middle blue, high green: readable at a glance without reading the number.
fn bar_color(f: f32) -> Color32 {
    if f < 0.33 {
        color::DANGER
    } else if f < 0.66 {
        color::ACCENT
    } else {
        color::POSITIVE
    }
}

fn tooltip(ui: &mut Ui, i18n: &I18n, item: &Item) {
    let (icon, tip) = (item.icon, &item.tip);
    ui.set_max_width(340.0);
    ui.spacing_mut().item_spacing.y = space::XS + 1.0;
    ui.spacing_mut().interact_size.y = 16.0;
    ui.horizontal(|ui| {
        bf_ui_kit::icon(ui, icon, 18.0, color::ACCENT);
        ui.label(
            egui::RichText::new(&tip.title)
                .font(sans_semibold(size::BODY))
                .color(color::TEXT),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(&tip.value)
                    .font(sans_semibold(size::BODY))
                    .color(color::ACCENT),
            );
        });
    });
    if let Some(c) = &tip.change {
        let ink = match c.good {
            Some(true) => color::POSITIVE,
            Some(false) => color::DANGER,
            None => color::TEXT_MUTED,
        };
        let text = egui::RichText::new(&c.text)
            .font(sans_semibold(size::SMALL))
            .color(ink);
        // In a row: loose in the tip, a line centred in height takes all the screen leaves.
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(text)
            });
        });
    }
    bf_ui_kit::divider(ui);
    if tip.chart_first {
        if let Some(series) = &tip.series {
            series.show(ui);
        }
        tip_parts(ui, tip);
        let notes: Vec<&str> = (tip.summary.iter().chain(&tip.footer))
            .map(|l| l.trim_end_matches('.'))
            .filter(|l| !l.is_empty())
            .collect();
        small_lines(ui, std::iter::once(&notes.join(" · ")));
        return;
    }
    for line in tip.summary.iter().filter(|l| !l.is_empty()) {
        ui.label(
            egui::RichText::new(line)
                .font(sans(size::SMALL))
                .color(color::TEXT),
        );
    }
    tip_parts(ui, tip);
    if let Some(series) = &tip.series {
        series.show(ui);
    }
    if let Some(f) = &item.flow {
        ui.add_space(space::XS);
        super::primary::chart(ui, i18n, &f.weeks, 48.0, false);
    }
    small_lines(ui, tip.footer.iter());
}

/// The parts the value comes from, a row each.
fn tip_parts(ui: &mut Ui, tip: &Tip) {
    for (label, value) in &tip.breakdown {
        ui.horizontal(|ui| {
            ui.add_space(space::MD);
            ui.label(
                egui::RichText::new(label)
                    .font(sans(size::SMALL))
                    .color(color::TEXT_MUTED),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(value)
                        .font(sans_semibold(size::SMALL))
                        .color(color::ACCENT),
                );
            });
        });
    }
}

/// The place in the world, the sources and what else is only for who asks, at a tip's end.
fn small_lines<'a>(ui: &mut Ui, lines: impl Iterator<Item = &'a String>) {
    let mut lines = lines.filter(|l| !l.is_empty()).peekable();
    if lines.peek().is_some() {
        ui.add_space(space::XS);
    }
    for line in lines {
        ui.label(
            egui::RichText::new(line)
                .font(sans(size::CAPTION))
                .color(color::TEXT_FAINT),
        );
    }
}

fn banner_ui(
    ui: &mut Ui,
    banner: Rect,
    i18n: &I18n,
    world: &World,
    flags: &Flags,
    p: usize,
    out: &mut BarResponse,
) {
    let c = &world.countries[p];
    let rank_gdp = world.figures().countries[p].rank_gdp;
    let response = ui.interact(banner, ui.make_persistent_id("hud-banner"), Sense::click());
    // A print of the flag on a white mount, laid on the card.
    let mount = banner.shrink(5.0);
    ui.painter().add(shadow::BANNER.as_shape(mount, 0.0));
    ui.painter().rect_filled(mount, 0.0, d::MOUNT);
    let print = mount.shrink(3.0);
    paint_flag(ui, print, flags, c, d::SEPARATOR);
    if response.hovered() {
        ui.painter().rect_filled(print, 0.0, color::IMAGE_HOVER);
    }

    // Economic rank medallion under the banner.
    let center = Pos2::new(banner.center().x, banner.bottom() + 12.0);
    let medal = Rect::from_center_size(center, Vec2::splat(34.0));
    let medal_response = ui.interact(medal, ui.make_persistent_id("hud-medal"), Sense::click());
    let painter = ui.painter();
    painter.circle(center, 17.0, d::PAPER, Stroke::new(1.5, d::INK));
    painter.circle_stroke(center, 13.5, Stroke::new(1.0, d::SEPARATOR));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        rank_gdp.to_string(),
        typed_bold(size::MEDAL),
        d::INK,
    );
    let medal_tip = format!(
        "{}\n{}\n\n{}",
        i18n.tr_args(
            "hud-medal-tip",
            &[("rank", Arg::String(rank_gdp.to_string()))]
        ),
        i18n.tr(difficulty_key(world, c)),
        i18n.tr(super::tiles::Open::Country.hint())
    );
    if medal_response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(bf_ui_kit::tooltip_text(&medal_tip))
        .clicked()
    {
        out.open = Some(super::tiles::Open::Country);
    }

    let tip = format!(
        "{}\n{}\n{}\n\n{}",
        country_name(i18n, c.tag()),
        status_line(i18n, world, c),
        i18n.tr(&format!("government-{}", c.def.government)),
        i18n.tr("bar-country-tip")
    );
    let tip = keys::tip(ui.ctx(), &tip, id::COUNTRY);
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(bf_ui_kit::tooltip_text(&tip));
    if keys::pressed(ui, id::COUNTRY, &response) {
        out.open_country = true;
    }
}

/// What stopped the clock: `id` with the kind of the answer that is due.
fn stopped_words(i18n: &I18n, id: &str, u: &crate::urgent::Urgent) -> String {
    i18n.tr_args(
        &format!("{id}-{}", u.kind.key()),
        &[
            ("country", Arg::String(country_name(i18n, &u.from))),
            ("days", Arg::Num(u.days.unwrap_or_default() as f64)),
        ],
    )
}

/// Date and speed, in a panel at the top right.
fn time_panel(
    ui: &mut Ui,
    screen: Rect,
    origin: Pos2,
    i18n: &I18n,
    snap: &Snapshot,
    out: &mut BarResponse,
) {
    let button = TIME_BUTTON;
    let small = TIME_SMALL;
    let date_w = date_width(screen);
    let panel = Rect::from_min_size(origin, time_size(screen));
    super::frame(ui, panel, "time");
    ui.interact(
        panel,
        ui.make_persistent_id("hud-time"),
        Sense::click_and_drag(),
    );

    let y = panel.center().y;
    let mut x = panel.left() + PAD;
    let mut next = |w: f32, h: f32| {
        let r = Rect::from_min_size(Pos2::new(x, y - h / 2.0), Vec2::new(w, h));
        x += w + space::SM;
        r
    };
    let minus_rect = next(small, small);
    let date_rect = next(date_w, TIME_H - 14.0);
    let plus_rect = next(small, small);
    let pause_rect = next(button, button);
    let menu_rect = next(button, button);

    let mut at = |r: Rect, f: &mut dyn FnMut(&mut Ui)| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
        f(&mut child);
    };
    // Each button triggers its command; the tooltip shows the command's key.
    let command = |ui: &mut Ui, icon: Icon, side: f32, text: &str, cmd: &'static str, on: bool| {
        let tip = keys::tip(ui.ctx(), text, cmd);
        let response = tool_button(ui, icon, side, &tip, on);
        keys::pressed(ui, cmd, &response)
    };
    at(minus_rect, &mut |ui| {
        if command(
            ui,
            Icon::Minus,
            small,
            &i18n.tr("bar-speed-down"),
            id::SPEED_DOWN,
            false,
        ) {
            out.speed = Some(snap.speed.saturating_sub(1).max(1));
        }
    });
    at(plus_rect, &mut |ui| {
        if command(
            ui,
            Icon::Plus,
            small,
            &i18n.tr("bar-speed-up"),
            id::SPEED_UP,
            false,
        ) {
            out.speed = Some((snap.speed + 1).min(5));
        }
    });
    at(pause_rect, &mut |ui| {
        let (icon, tip) = if snap.paused {
            (Icon::Play, i18n.tr("bar-play"))
        } else {
            (Icon::Pause, i18n.tr("bar-pause"))
        };
        if command(ui, icon, button, &tip, id::PAUSE, true) {
            out.toggle_pause = true;
        }
    });
    at(menu_rect, &mut |ui| {
        if command(
            ui,
            Icon::Menu,
            button,
            &i18n.tr("bar-menu"),
            id::MENU,
            false,
        ) {
            out.open_menu = true;
        }
    });

    let response = ui.interact(date_rect, ui.make_persistent_id("hud-date"), Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(date_rect, radius::MD, color::SURFACE_HOVER);
    }
    // The full size when it fits; smaller on a narrow screen; the short form when even the
    // smallest long one does not.
    let fits = |text: &str, font: f32| {
        painter
            .layout_no_wrap(text.to_owned(), stamp(font), d::STAMP)
            .size()
            .x
            <= date_w - 4.0
    };
    let mut date = date_long(i18n, snap.date);
    if !fits(&date, 13.0) {
        date = crate::text::date_short(i18n, snap.date);
    }
    let mut font = 19.0;
    while font > 13.0 && !fits(&date, font) {
        font -= 1.0;
    }
    painter.text(
        Pos2::new(date_rect.center().x, date_rect.top() + 15.0),
        Align2::CENTER_CENTER,
        date,
        stamp(font),
        d::STAMP,
    );
    let stopped = snap.stopped.first().filter(|_| snap.paused);
    if snap.paused {
        // Stopped by itself: what for, in red.
        let (text, ink) = stopped.map_or_else(
            || (i18n.tr("game-paused"), d::INK),
            |u| (stopped_words(i18n, "bar-stopped", u), d::STAMP),
        );
        painter.text(
            Pos2::new(date_rect.center().x, date_rect.bottom() - 9.0),
            Align2::CENTER_CENTER,
            text,
            typed_bold(size::TIP),
            ink,
        );
    } else {
        let pip = Vec2::new(16.0, 4.0);
        let total = pip.x * 5.0 + 4.0 * 4.0;
        for i in 0..5u8 {
            let min = Pos2::new(
                date_rect.center().x - total / 2.0 + i as f32 * (pip.x + 4.0),
                date_rect.bottom() - 11.0,
            );
            let fill = if i < snap.speed { d::INK } else { d::SEPARATOR };
            painter.rect_filled(Rect::from_min_size(min, pip), radius::XS, fill);
        }
    }
    let mut why = String::new();
    if stopped.is_some() {
        for u in &snap.stopped {
            why += &stopped_words(i18n, "bar-stopped-tip", u);
            why.push('\n');
        }
        why += &i18n.tr("bar-stopped-resume");
        why.push('\n');
    }
    let tip = format!(
        "{why}{}\n{}",
        i18n.tr_args("bar-date-tip", &[("speed", Arg::Num(snap.speed as f64))]),
        i18n.tr_args(
            "hud-engine",
            &[
                ("tick", Arg::String(i18n.int(snap.tick as i64))),
                ("hash", Arg::String(snap.hash.clone())),
            ],
        )
    );
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(bf_ui_kit::tooltip_text(&tip))
        .clicked()
    {
        out.toggle_pause = true;
    }
}

/// A figure the simulation records each year (`live::YearPoint`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Figure {
    Population,
    Gdp,
    GdpPerCapita,
    Literacy,
    Urban,
    Life,
    Debt,
    Treasury,
    Inflation,
    Rate,
}

/// The sign before a change written with one decimal; none where it rounds to zero.
fn change_sign(d: f64) -> &'static str {
    match (d * 10.0).round() {
        x if x > 0.0 => "+",
        x if x < 0.0 => "−",
        _ => "",
    }
}

/// The series of a figure, its points by year, and whether the country has colonies.
type FigurePoints = (SeriesKind, Vec<(i32, f64)>, bool);

/// The closed years of a figure of country `p`, the oldest first, how its values read and
/// whether they are the metropole's own; `None` outside a campaign. The yearly record counts the
/// whole market: with colonies it is not the metropole the blocks show, so a country with colonies
/// has the metropole's own numbers, from the year the simulation began to keep them apart.
fn figure_points(
    table: &crate::world::FigureTable,
    p: usize,
    which: Figure,
) -> Option<FigurePoints> {
    if !matches!(table.source, Source::Live { .. }) {
        return None;
    }
    let colonies = table
        .countries
        .get(p)
        .is_some_and(|f| f.colonial_population > 0.0);
    let history = table.history.get(p).map(Vec::as_slice).unwrap_or(&[]);
    type Read = fn(&crate::live::YearPoint, bool) -> Option<f64>;
    let (kind, value): (SeriesKind, Read) = match which {
        Figure::Population => (SeriesKind::Count, |h, c| {
            if c {
                h.series.map(|s| s.population_metro)
            } else {
                Some(h.population)
            }
        }),
        Figure::Gdp => (SeriesKind::Money, |h, c| {
            if c {
                h.series.map(|s| s.gdp_metro)
            } else {
                Some(h.gdp)
            }
        }),
        Figure::GdpPerCapita => (SeriesKind::Money, |h, c| {
            let (gdp, pop) = if c {
                let s = h.series?;
                (s.gdp_metro, s.population_metro)
            } else {
                (h.gdp, h.population)
            };
            (pop > 0.0).then_some(gdp / pop)
        }),
        Figure::Literacy => (SeriesKind::Share, |h, c| {
            if c {
                h.series.map(|s| s.literacy_metro)
            } else {
                Some(h.literacy)
            }
        }),
        Figure::Urban => (SeriesKind::Share, |h, c| {
            if c {
                h.series.map(|s| s.urban_metro)
            } else {
                Some(h.urban)
            }
        }),
        // The metropole's, as the block's number (`FigureTable::live`).
        Figure::Life => (SeriesKind::Years, |h, _| h.series.map(|s| s.life_metro)),
        Figure::Debt => (SeriesKind::Money, |h, _| h.series.map(|s| s.debt)),
        Figure::Treasury => (SeriesKind::Money, |h, _| h.series.map(|s| s.treasury)),
        Figure::Inflation => (SeriesKind::Percent, |h, _| h.series.map(|s| s.inflation)),
        Figure::Rate => (SeriesKind::Percent, |h, _| h.series.map(|s| s.rate)),
    };
    let points = history
        .iter()
        .filter_map(|h| Some((h.year, value(h, colonies)?)))
        .collect();
    Some((kind, points, colonies))
}

/// A value of a figure as its block writes it.
fn write_value(i18n: &I18n, kind: SeriesKind, v: f64) -> String {
    match kind {
        SeriesKind::Count => i18n.compact(v),
        SeriesKind::Money => crate::text::money_short(i18n, v),
        SeriesKind::Share => pct(i18n, v),
        SeriesKind::Percent => crate::text::pct_text(i18n, i18n.decimal(v, 1)),
        SeriesKind::Years => i18n.tr_args(
            "hud-series-years",
            &[("n", Arg::String(i18n.decimal(v, 1)))],
        ),
    }
}

/// The chart of a figure of country `p`, built from its closed years; `None` outside a
/// campaign. With colonies the years are the metropole's, and a line says so.
fn figure_series(
    i18n: &I18n,
    table: &crate::world::FigureTable,
    p: usize,
    which: Figure,
) -> Option<Trend> {
    let (kind, mut points, colonies) = figure_points(table, p, which)?;
    let write = |v: f64| write_value(i18n, kind, v);
    // The scale has no room for the units in words.
    let mark = |v: f64| match kind {
        SeriesKind::Count => i18n.compact_short(v),
        SeriesKind::Percent => crate::text::pct_text(i18n, i18n.decimal(v, 0)),
        SeriesKind::Years => i18n.decimal(v, 0),
        _ => write(v),
    };
    let pace = match which {
        Figure::Gdp => paces(table, p),
        _ => Vec::new(),
    };
    if points.len() < YEARS_FOR_A_LINE && pace.len() >= 2 {
        let names = pace.iter().map(|x| crate::text::month_year(i18n, x.0));
        let dated = pace.iter().map(|&((y, m), v)| (y * 12 + i32::from(m), v));
        let top = pace.iter().map(|x| x.1.abs()).fold(0.0, f64::max);
        let mut t = Trend::dated(dated.collect(), names.collect(), top * 0.1, mark);
        t.texts = pace.iter().map(|x| write(x.1)).collect();
        t.lines.push(i18n.tr("hud-series-pace"));
        if colonies {
            t.lines.push(i18n.tr("hud-series-pace-colonies"));
        }
        return Some(t);
    }
    let mut lines = Vec::new();
    if points.len() >= 2 {
        let lo = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let hi = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        let (last, before) = (points[points.len() - 1].1, points[points.len() - 2].1);
        let change = write_change(i18n, kind, before, last);
        lines.push(i18n.tr_args(
            "hud-series-stats",
            &[
                ("low", Arg::String(write(lo))),
                ("high", Arg::String(write(hi))),
                ("year", Arg::String(points[points.len() - 1].0.to_string())),
                ("change", Arg::String(change)),
            ],
        ));
        lines.push(i18n.tr_args(
            "hud-series-scope",
            &[
                ("from", Arg::String(points[0].0.to_string())),
                ("to", Arg::String(points[points.len() - 1].0.to_string())),
            ],
        ));
    } else {
        // The months come first where the simulation reads them.
        lines.push(i18n.tr(match which {
            Figure::Gdp if table.paced => "hud-series-soon",
            _ => "hud-series-few",
        }));
    }
    if colonies
        && matches!(
            which,
            Figure::Population
                | Figure::Gdp
                | Figure::GdpPerCapita
                | Figure::Literacy
                | Figure::Urban
                | Figure::Life
        )
    {
        lines.push(i18n.tr("hud-series-metro"));
    }
    let top = points.iter().map(|p| p.1.abs()).fold(0.0, f64::max);
    // Five points for a share, a tenth of the highest value for a count or a sum.
    let floor = match kind {
        SeriesKind::Share => 0.05,
        SeriesKind::Percent => 5.0,
        SeriesKind::Years => 5.0,
        _ => top * 0.1,
    };
    // The year under way ends the line, at the pace of its last month; a metropole has none alone.
    let now = (pace.last().copied()).filter(|&((y, _), _)| {
        !colonies && points.len() >= 2 && points.last().is_some_and(|last| last.0 < y)
    });
    if let Some((month, v)) = now {
        points.push((month.0, v));
        let month = Arg::String(crate::text::month_year(i18n, month));
        lines.push(i18n.tr_args("hud-series-now", &[("month", month)]));
    }
    let mut t = Trend::new(points, lines, floor, mark);
    t.texts = t.points.iter().map(|q| write(q.1)).collect();
    if let (Some((month, _)), Some(text)) = (now, t.texts.last_mut()) {
        text.push_str(&format!(" · {}", crate::text::month_year(i18n, month)));
    }
    Some(t)
}

/// The closed years a line of years asks for; the months tell the story before that.
const YEARS_FOR_A_LINE: usize = 3;
/// The months a pace is averaged over to compare it with the same months of the year before.
const QUARTER: usize = 3;

/// The months the pace of the country's GDP was read in, the oldest first.
fn paces(table: &crate::world::FigureTable, p: usize) -> Vec<((i32, u8), f64)> {
    let v = table.pace.get(p).map(Vec::as_slice).unwrap_or(&[]);
    let (year, month) = table.month;
    let next = year * 12 + i32::from(month) - 1;
    let of = |k: usize| next - (v.len() - k) as i32;
    (v.iter().enumerate())
        .map(|(k, v)| {
            let at = of(k);
            ((at.div_euclid(12), at.rem_euclid(12) as u8 + 1), *v)
        })
        .collect()
}

/// How a value moved, as its kind is told: a share in points, a count or a sum in percent.
fn write_change(i18n: &I18n, kind: SeriesKind, before: f64, now: f64) -> String {
    let in_points = |d: f64| {
        let value = format!("{}{}", change_sign(d), i18n.decimal(d.abs(), 1));
        i18n.tr_args("hud-series-points", &[("value", Arg::String(value))])
    };
    match kind {
        SeriesKind::Share => in_points((now - before) * 100.0),
        SeriesKind::Percent => in_points(now - before),
        SeriesKind::Years => {
            let d = now - before;
            format!("{}{}", change_sign(d), i18n.decimal(d.abs(), 1))
        }
        _ if before > 0.0 => {
            let d = (now / before - 1.0) * 100.0;
            let d = (change_sign(d), i18n.decimal(d.abs(), 1));
            format!("{}{}", d.0, crate::text::pct_text(i18n, d.1))
        }
        _ => "—".into(),
    }
}

/// How a figure moved: the GDP over twelve months, or since the first one read before there are as
/// many; the others over the last closed year.
fn figure_change(
    i18n: &I18n,
    table: &crate::world::FigureTable,
    p: usize,
    which: Figure,
) -> Option<Moved> {
    let (kind, points, _) = figure_points(table, p, which)?;
    let mean = |v: &[((i32, u8), f64)]| v.iter().map(|x| x.1).sum::<f64>() / v.len() as f64;
    let pace = match which {
        Figure::Gdp => paces(table, p),
        _ => Vec::new(),
    };
    let (id, when, before, now) = if pace.len() >= 12 + QUARTER {
        let (a, b) = (pace.len() - 12 - QUARTER, pace.len() - QUARTER);
        let (a, b) = (mean(&pace[a..a + QUARTER]), mean(&pace[b..]));
        ("hud-change-year", String::new(), a, b)
    } else if pace.len() >= 2 {
        let first = crate::text::month_year(i18n, pace[0].0);
        ("hud-change-since", first, pace[0].1, pace[pace.len() - 1].1)
    } else if let [.., before, last] = points[..] {
        ("hud-change-in", last.0.to_string(), before.1, last.1)
    } else {
        return None;
    };
    let value = write_change(i18n, kind, before, now);
    let up = match value.chars().next() {
        Some('+') => Some(true),
        Some('−') => Some(false),
        _ => None,
    };
    let good = match which {
        Figure::Debt => up.map(|u| !u),
        // Neither is good by itself.
        Figure::Inflation | Figure::Rate | Figure::Population | Figure::Urban => None,
        _ => up,
    };
    let args = [("value", Arg::String(value)), ("when", Arg::String(when))];
    Some(Moved {
        text: i18n.tr_args(id, &args),
        good,
    })
}

/// The chart of a figure, as the HUD's tips draw it, for another panel's hover (the country
/// panel's headline numbers); nothing outside a campaign.
pub fn figure_chart(ui: &mut Ui, i18n: &I18n, world: &World, p: usize, which: Figure) {
    if let Some(s) = figure_series(i18n, world.figures(), p, which) {
        ui.set_max_width(340.0);
        s.show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of one country, in May 1926, with the pace of its last months.
    fn paced(pace: Vec<f64>) -> crate::world::FigureTable {
        let mut t = crate::world::FigureTable::scenario(&[]);
        t.source = Source::Live {
            gdp_year: Some(1925),
        };
        t.pace = vec![pace];
        t.paced = true;
        t.month = (1926, 5);
        t
    }

    fn english() -> I18n {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n");
        I18n::load(&dir, bf_i18n::Locale::En).expect("texts")
    }

    #[test]
    fn the_months_of_the_pace_end_with_the_one_before_today() {
        let t = paced((0..15).map(f64::from).collect());
        let months = paces(&t, 0);
        assert_eq!(months[0], ((1925, 2), 0.0));
        assert_eq!(months[10], ((1925, 12), 10.0));
        assert_eq!(months[11], ((1926, 1), 11.0));
        assert_eq!(months[14], ((1926, 4), 14.0));
    }

    #[test]
    fn the_gdp_moves_since_the_first_month_and_then_over_a_year() {
        let i18n = english();
        let change = |v: Vec<f64>| figure_change(&i18n, &paced(v), 0, Figure::Gdp);
        assert_eq!(change(vec![100.0]), None);
        let c = change(vec![100.0, 90.0, 95.0]).expect("three months");
        assert_eq!(c.good, Some(false));
        assert!(c.text.contains("5.0") && c.text.contains("since"), "{c:?}");
        // The months between do not count, only the same three of the year before.
        let mut year = vec![100.0; 3];
        year.extend([10.0; 9]);
        year.extend([110.0; 3]);
        let c = change(year).expect("a year");
        assert_eq!(c.good, Some(true));
        assert!(c.text.contains("10.0") && c.text.contains("12"), "{c:?}");
    }

    #[test]
    fn two_months_already_draw_the_gdp() {
        let i18n = english();
        let few = figure_series(&i18n, &paced(vec![1.0e9]), 0, Figure::Gdp).expect("a chart");
        assert!(few.points.is_empty());
        assert_eq!(few.lines, [i18n.tr("hud-series-soon")]);
        let t = figure_series(&i18n, &paced(vec![1.0e9, 1.1e9]), 0, Figure::Gdp).expect("a chart");
        assert_eq!(t.points.len(), 2);
        assert_eq!(t.points[1].0 - t.points[0].0, 1);
    }

    /// The tip of a figure as the bar builds it, at an age of the campaign.
    fn tip_of(i18n: &I18n, table: &crate::world::FigureTable, which: Figure) -> Item {
        let tip = Tip {
            title: "Figure".into(),
            value: "US$ 118 bi".into(),
            summary: vec!["What it is".into()],
            breakdown: vec![("Part".into(), "1".into()), ("Place".into(), "2nd".into())],
            footer: vec!["Where it comes from".into()],
            series: figure_series(i18n, table, 0, which),
            change: figure_change(i18n, table, 0, which),
            chart_first: true,
        };
        Item {
            icon: Icon::Chart,
            value: tip.value.clone(),
            bar: None,
            tip,
            flow: None,
        }
    }

    /// With the change written under the value, the tip is as tall as what it holds, and its last
    /// line is on the screen: on the first days, with months read and with years closed.
    #[test]
    fn a_tip_with_a_change_is_as_tall_as_what_it_holds() {
        use egui_kittest::kittest::{Queryable, by};
        let year = |k: i32| crate::live::YearPoint {
            year: 1925 + k,
            population: 30.0e6 + 1.0e5 * f64::from(k),
            gdp: 1.0e11 + 1.0e9 * f64::from(k),
            literacy: 0.3 + 0.01 * f64::from(k),
            urban: 0.2 + 0.01 * f64::from(k),
            series: None,
        };
        let pace = |n: i32| (0..n).map(|k| 1.0e11 + 1.0e9 * f64::from(k)).collect();
        let mut closed = paced(pace(48));
        closed.history = vec![(0..4).map(year).collect()];
        let cases = [
            ("the first day", paced(pace(1)), vec![Figure::Gdp]),
            ("two months", paced(pace(2)), vec![Figure::Gdp]),
            ("a year of months", paced(pace(16)), vec![Figure::Gdp]),
            (
                "closed years",
                closed,
                vec![
                    Figure::Gdp,
                    Figure::GdpPerCapita,
                    Figure::Population,
                    Figure::Literacy,
                    Figure::Urban,
                ],
            ),
        ];
        let mut out = Vec::new();
        for (case, table, figures) in &cases {
            for &which in figures {
                for size in [Vec2::new(1280.0, 720.0), Vec2::new(1920.0, 1080.0)] {
                    let i18n = english();
                    let height = |changed: bool| {
                        let mut item = tip_of(&i18n, table, which);
                        let had = item.tip.change.is_some();
                        if !changed {
                            item.tip.change = None;
                        }
                        let mut h =
                            egui_kittest::Harness::builder()
                                .with_size(size)
                                .build_ui(|ui| {
                                    bf_ui_kit::theme::install(ui.ctx());
                                    ui.add_space(40.0);
                                    ui.button("block")
                                        .on_hover_ui(|ui| tooltip(ui, &i18n, &item));
                                });
                        h.run_steps(3);
                        let at = h.get_by_label("block").rect().center();
                        h.event(egui::Event::PointerMoved(at));
                        for _ in 0..8 {
                            h.step();
                        }
                        let foot = h
                            .query_all(by().label_contains("Where it comes from"))
                            .next()
                            .map(|n| n.rect());
                        let value = h
                            .query_all(by().label("US$ 118 bi"))
                            .next()
                            .map(|n| n.rect());
                        (had, value.zip(foot), h.ctx.content_rect())
                    };
                    let (had, with, screen) = height(true);
                    let (_, without, _) = height(false);
                    // One month has nothing to compare with.
                    let first = *case == "the first day";
                    let case = format!("{case}, {size}");
                    if had == first {
                        out.push(format!("{case}: change {had}"));
                    }
                    let (Some((top, foot)), Some((top0, foot0))) = (with, without) else {
                        out.push(format!("{case}: no tip, or no sources in it"));
                        continue;
                    };
                    if !screen.contains_rect(foot) || !screen.contains_rect(top) {
                        out.push(format!("{case}: from {top:?} to {foot:?}"));
                    }
                    let taller = (foot.bottom() - top.top()) - (foot0.bottom() - top0.top());
                    if !(0.0..=28.0).contains(&taller) {
                        out.push(format!("{case}: the change takes {taller} of height"));
                    }
                }
            }
        }
        assert!(out.is_empty(), "{}", out.join("\n"));
    }

    #[test]
    fn a_change_that_rounds_to_zero_has_no_sign() {
        assert_eq!([0.04, -0.04, 0.0].map(change_sign), ["", "", ""]);
        assert_eq!([0.06, -0.06].map(change_sign), ["+", "−"]);
    }
}
