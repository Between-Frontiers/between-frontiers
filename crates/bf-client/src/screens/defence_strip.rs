//! The gauges at the top of the defence folder: the whole country's forces in one row, each with
//! what is behind it, and a click on one goes to the lines that explain it. Only what is short of
//! its limit is red: the worst type, not the average that hides it.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::icons::{Icon, paint_icon};
use bf_ui_kit::theme::{sans, typed_bold};
use bf_ui_kit::tokens::{radius, size, space};
use bf_ui_kit::{figure, ink};
use egui::{Pos2, Rect, Sense, Ui, Vec2};

use super::budget::{WEEKS, of_gdp, pct};
use super::forces::{Page, Step, good_name};
use super::government::TabContext;
use crate::forces_view::{ForceRow, ForcesView};
use crate::text::{money_short, pct_read};

/// Equipment and training under this share of what is due raise the alarm.
pub(super) const SHORT: f64 = 0.8;
/// From this share up a type reads 100 %.
const FULL: f64 = 0.995;
/// Weeks of combat in the depot under which the ammunition does.
const FEW_WEEKS: f64 = 8.0;
/// Share of the reserve without equipment above which the call-up does.
const BARE: f64 = 0.01;
/// Share of the men in service from which the types that are short turn the gauge red: a handful
/// of old aircraft is still named, in plain ink.
const MINOR: f64 = 0.01;
/// Side of the icon beside a gauge's name, and the height of the bar at its foot.
const ICON: f32 = 16.0;
const BAR_H: f32 = 6.0;
/// Room at the left and at the right of what a cell writes.
const PAD: f32 = space::SM + space::XS;
/// Width of the drawer of the reserve.
const DRAWER_W: f32 = 360.0;

/// Lines of the folder a gauge leads to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spot {
    #[default]
    Units,
    Orders,
    Reserve,
    Kit,
    Ammunition,
    Goods,
    Depot,
    Levels,
}

impl Gauge {
    /// The detail is written in the cell, and not only on hover.
    fn speaks(&self) -> bool {
        !self.detail.is_empty() && (!self.quiet || self.alarm.is_some())
    }
}

impl Spot {
    fn page(self) -> Page {
        match self {
            Spot::Units | Spot::Orders => Page::Strength,
            Spot::Reserve | Spot::Levels => Page::People,
            Spot::Kit | Spot::Ammunition | Spot::Goods | Spot::Depot => Page::Supplies,
        }
    }
}

fn spot_id() -> egui::Id {
    egui::Id::unique("forces.strip.spot")
}

/// Called where the lines of `spot` start: scrolls to them when a gauge asked.
pub fn land(ui: &mut Ui, spot: Spot) {
    let asked = ui.data(|d| d.get_temp::<Spot>(spot_id()));
    if asked == Some(spot) {
        ui.data_mut(|d| d.remove_temp::<Spot>(spot_id()));
        ui.scroll_to_cursor(Some(egui::Align::TOP));
    }
}

/// Where a gauge leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum To {
    Spot(Spot),
    /// A row of the table, by its place in [`ForcesView::rows`].
    Type(usize),
    /// The support of the war, in its window.
    War,
    /// The drawer of the reserve, under the gauge.
    Reserve,
}

struct Gauge {
    key: &'static str,
    icon: Icon,
    /// What the name says where it is not the key's own text.
    name: Option<String>,
    /// How full the bar at the foot is; `None`, no bar.
    bar: Option<f64>,
    value: String,
    /// The line under the number, the longest wording first; the cell has room for the last one.
    /// Empty, there is none.
    detail: Vec<String>,
    /// The detail speaks only on hover: at war the strip keeps the lines that ask for something.
    quiet: bool,
    /// The detail names what is short, alarm or not: the mark goes before it.
    marked: bool,
    /// Why it is red; `None`, it is not.
    alarm: Option<String>,
    /// The number itself is short, and not only the type the detail names.
    value_short: bool,
    to: To,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn count(n: f64) -> Arg<'static> {
    Arg::Num(n)
}

/// What `of` gives, weighted by the men of each row; a surplus of one type does not make up for
/// what another lacks. `None` without men.
pub(super) fn average(rows: &[ForceRow], of: impl Fn(&ForceRow) -> f64) -> Option<f64> {
    let men: f64 = rows.iter().map(|r| r.men as f64).sum();
    let sum: f64 = rows.iter().map(|r| r.men as f64 * of(r).min(1.0)).sum();
    (men > 0.0).then(|| sum / men)
}

/// The row furthest below what is due, by `of`.
pub(super) fn worst(rows: &[ForceRow], of: impl Fn(&ForceRow) -> f64) -> Option<(&ForceRow, f64)> {
    rows.iter()
        .filter(|r| r.men > 0)
        .map(|r| (r, of(r)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The equipment held over what the type makes good: in a country held to the standard of 1925,
/// having that share is having all.
pub(super) fn equipped(r: &ForceRow) -> f64 {
    r.equipment / r.standard.filter(|s| *s > 0.0).unwrap_or(1.0)
}

/// Every type reads the same share, and it is no alarm: there is nothing to compare.
pub(super) fn uniform(rows: &[ForceRow], of: impl Fn(&ForceRow) -> f64) -> bool {
    let read = |r: &ForceRow| (of(r) * 100.0).round();
    let mut shares = rows.iter().filter(|r| r.men > 0).map(read);
    let Some(first) = shares.next() else {
        return true;
    };
    first >= SHORT * 100.0 && shares.all(|x| x == first)
}

/// The types under [`SHORT`] of what is due: how many, and their men.
fn short_of(rows: &[ForceRow], due: impl Fn(&ForceRow) -> f64) -> (usize, i64) {
    let short = rows.iter().filter(|r| r.men > 0 && due(r) < SHORT);
    short.fold((0, 0), |(n, men), r| (n + 1, men + r.men))
}

fn unit_name(i18n: &I18n, r: &ForceRow) -> String {
    if r.called_up {
        // The cell has no room for "Infantry (reservists)".
        i18n.tr("defence-gauge-reservists")
    } else {
        i18n.tr(&format!("unit-{}", r.unit))
    }
}

/// A gauge of a quality of the forces: the average, and under it the worst type, or how many are
/// short where there are several. How many men those have says only whether it is red.
fn quality(
    i18n: &I18n,
    rows: &[ForceRow],
    (key, icon): (&'static str, Icon),
    shown: fn(&ForceRow) -> f64,
    due: fn(&ForceRow) -> f64,
) -> Option<Gauge> {
    let all = average(rows, shown)?;
    let (row, share) = worst(rows, due)?;
    let at = rows.iter().position(|r| std::ptr::eq(r, row))?;
    let (types, men) = short_of(rows, due);
    let limit = || ("limit", arg(pct(i18n, SHORT * 100.0, 0)));
    let detail = if share >= FULL {
        // Every type at its full: no type to name.
        Vec::new()
    } else if types > 1 {
        let args = [
            limit(),
            ("n", count(types as f64)),
            ("men", arg(i18n.int(men))),
        ];
        ["defence-gauge-short-types", "defence-gauge-short-few"]
            .map(|key| i18n.tr_args(key, &args))
            .to_vec()
    } else {
        let share = || ("share", arg(pct(i18n, shown(row) * 100.0, 0)));
        let unit = ("unit", arg(unit_name(i18n, row)));
        vec![
            i18n.tr_args("defence-gauge-worst", &[unit, share()]),
            i18n.tr_args("defence-gauge-worst-short", &[share()]),
        ]
    };
    let in_service: i64 = rows.iter().map(|r| r.men).sum();
    let many = types > 0 && men as f64 >= in_service as f64 * MINOR;
    Some(Gauge {
        key,
        icon,
        name: None,
        bar: (all < FULL).then_some(all),
        value: pct(i18n, all * 100.0, 0),
        detail,
        quiet: false,
        marked: types > 0,
        alarm: many.then(|| i18n.tr_args("defence-alarm-share", &[limit()])),
        value_short: average(rows, due).is_some_and(|x| x < SHORT),
        // To the worst type, or to the table where every one is at its full.
        to: if share < FULL {
            To::Type(at)
        } else {
            To::Spot(Spot::Units)
        },
    })
}

fn gauges(cx: &TabContext<'_>, f: &ForcesView) -> Vec<Gauge> {
    let i18n = cx.i18n;
    let int = |n: i64| i18n.int(n);
    let calm = |(key, icon), value, detail: String, spot| Gauge {
        key,
        icon,
        name: None,
        bar: None,
        value,
        detail: Some(detail).filter(|d| !d.is_empty()).into_iter().collect(),
        quiet: f.at_war,
        marked: false,
        alarm: None,
        value_short: false,
        to: To::Spot(spot),
    };
    // With men in formation, the gauge leads to the orders they come from.
    let coming = f.forming_men(None);
    let (forming, men_to) = if coming > 0 {
        let text = i18n.tr_args("defence-gauge-forming", &[("men", arg(int(coming)))]);
        (text, Spot::Orders)
    } else {
        (String::new(), Spot::Units)
    };
    let mut men = calm(
        ("defence-gauge-men", Icon::Helmet),
        int(f.men),
        forming,
        men_to,
    );
    // Over a table held to one domain, the strip still counts the whole country.
    if cx.orders.page == Page::Strength && cx.orders.table.filter.is_some() {
        men.name = Some(i18n.tr("defence-gauge-men-country"));
    }
    let mut out = vec![
        men,
        Gauge {
            key: "defence-gauge-reserve",
            icon: Icon::People,
            name: None,
            bar: None,
            value: int(f.reserve),
            // None left, no classes to open.
            detail: (f.reserve > 0)
                .then(|| i18n.tr("defence-reserve-classes"))
                .into_iter()
                .collect(),
            quiet: f.at_war,
            marked: false,
            alarm: None,
            value_short: false,
            to: To::Reserve,
        },
    ];
    let rows = &f.rows;
    out.extend(quality(
        i18n,
        rows,
        ("defence-gauge-equipment", Icon::Shield),
        |r| r.equipment,
        equipped,
    ));
    // The same in every type: the table says it, and the strip has nothing to compare.
    if !uniform(rows, |r| r.training) {
        out.extend(quality(
            i18n,
            rows,
            ("defence-gauge-training", Icon::Book),
            |r| r.training,
            |r| r.training,
        ));
    }
    // In peace no front asks for ammunition; at war without a reading there is nothing to say.
    if let Some(a) = &f.ammunition {
        let left = a.weeks_left.unwrap_or(a.weeks_alone);
        let few = left < FEW_WEEKS;
        let weeks = arg(i18n.decimal(left, 1));
        let share = arg(pct(i18n, a.share * 100.0, 0));
        out.push(Gauge {
            key: "defence-gauge-ammunition",
            icon: Icon::Hourglass,
            name: None,
            bar: None,
            value: i18n.tr_args("defence-gauge-weeks", &[("weeks", weeks)]),
            detail: vec![i18n.tr_args("defence-gauge-front", &[("share", share)])],
            quiet: false,
            marked: false,
            alarm: few.then(|| i18n.tr_args("defence-alarm-weeks", &[("weeks", count(FEW_WEEKS))])),
            value_short: few,
            to: To::Spot(Spot::Ammunition),
        });
    } else if !f.at_war {
        out.push(calm(
            ("defence-gauge-ammunition", Icon::Hourglass),
            "—".into(),
            i18n.tr("defence-gauge-war-only"),
            Spot::Goods,
        ));
    }
    if let Some((Some(equipped), reserve)) = f.kit {
        let bare = reserve.saturating_sub(equipped);
        let short = bare as f64 > reserve as f64 * BARE;
        // The good furthest short sets the pace.
        let detail = f.kit_short.first().map(|k| {
            let men = |n: i64| ("men", arg(int(n)));
            if k.week > 0 && !f.at_war {
                return i18n.tr_args("defence-gauge-kit-pace", &[men(k.week)]);
            }
            let good = good_name(i18n, cx.catalogue, k.good).to_lowercase();
            let sign = if k.week < 0 { "−" } else { "" };
            let week = format!("{sign}{}", int(k.week.abs()));
            let args = [("good", arg(good)), ("men", arg(week))];
            i18n.tr_args("defence-gauge-kit-good", &args)
        });
        let value = if bare > 0 && bare == reserve {
            i18n.tr("defence-gauge-kit-all")
        } else {
            int(i64::try_from(bare).unwrap_or(i64::MAX))
        };
        out.push(Gauge {
            key: "defence-gauge-kit",
            icon: Icon::Letter,
            name: None,
            bar: None,
            value,
            detail: detail.filter(|_| bare > 0).into_iter().collect(),
            quiet: false,
            marked: false,
            alarm: short.then(|| {
                let limit = arg(pct(i18n, BARE * 100.0, 0));
                i18n.tr_args("defence-alarm-kit", &[("limit", limit)])
            }),
            value_short: short,
            to: To::Spot(Spot::Kit),
        });
    }
    let gdp = cx.view.map_or(0.0, |v| v.gdp_last_year);
    out.push(calm(
        ("defence-gauge-depot", Icon::Grid),
        money_short(i18n, f.depot),
        String::new(),
        Spot::Depot,
    ));
    let week = || ("week", arg(money_short(i18n, f.weekly_goods)));
    let week_only = i18n.tr_args("defence-gauge-goods-week", &[week()]);
    let mut goods = calm(
        ("defence-gauge-goods", Icon::Coins),
        if gdp > 0.0 {
            let share = arg(of_gdp(i18n, f.weekly_goods * WEEKS, gdp));
            i18n.tr_args("defence-gauge-goods-gdp", &[("share", share)])
        } else {
            "—".into()
        },
        week_only,
        Spot::Goods,
    );
    // The GDP is of the whole market (`war/budget.rs`): with colonies, more than the country's.
    if f.colonies && gdp > 0.0 {
        goods.quiet = false;
        goods.detail = vec![
            i18n.tr_args("defence-gauge-goods-colonies", &[week()]),
            i18n.tr("defence-gauge-goods-colonies-short"),
        ];
    }
    out.push(goods);
    if let Some(l) = &f.levels {
        let called = arg(int(l.called));
        out.push(calm(
            ("defence-gauge-level", Icon::Star),
            i18n.tr(&format!("levels-name-{}", l.level())),
            i18n.tr_args("defence-gauge-called", &[("men", called)]),
            Spot::Levels,
        ));
    }
    // The war whose support is the lowest: the one that would end first.
    let war = cx.snap.war.as_deref();
    let lowest = war.and_then(|w| {
        let ours = w.wars.iter().filter_map(|x| x.support[0].as_ref());
        ours.min_by_key(|s| s.value).map(|s| (w, s))
    });
    if let Some((w, s)) = lowest {
        let per_mille = |x: i32| arg(pct_read(i18n, (f64::from(x) / 10.0).round()));
        let detail = match s.countdown {
            Some(n) => i18n.tr_args("defence-gauge-falls", &[("weeks", count(f64::from(n)))]),
            // Already where it tends to: nothing to say.
            None if (f64::from(s.target - s.value) / 10.0).abs() < 0.5 => String::new(),
            None => i18n.tr_args("defence-gauge-tends", &[("target", per_mille(s.target))]),
        };
        let low = w.thresholds.filter(|(_, collapse)| s.value < *collapse);
        out.push(Gauge {
            key: "defence-gauge-support",
            icon: Icon::Heart,
            name: None,
            bar: None,
            value: pct(i18n, f64::from(s.value) / 10.0, 0),
            quiet: s.countdown.is_none(),
            detail: Some(detail).filter(|d| !d.is_empty()).into_iter().collect(),
            marked: false,
            alarm: low.map(|(_, collapse)| {
                i18n.tr_args("defence-alarm-support", &[("limit", per_mille(collapse))])
            }),
            value_short: low.is_some(),
            to: To::War,
        });
    }
    out
}

/// Where the gauges go: each row as places in the list, and the width of each column, the same in
/// every row. As few rows as show every name and number whole; the room left goes first to the
/// longer details, from the left, then to all. `kit`: the place of the reserve without arms, which stands by the
/// reserve in one row and under it in several. `needs`: the least a gauge asks and what it would
/// use.
fn arrange(needs: &[[f32; 2]], kit: Option<usize>, width: f32) -> (Vec<Vec<usize>>, Vec<f32>) {
    let n = needs.len();
    let mut last = (Vec::new(), Vec::new());
    for rows in 1..=n {
        let per_row = n.div_ceil(rows);
        if last
            .0
            .first()
            .is_some_and(|r: &Vec<usize>| r.len() == per_row)
        {
            continue;
        }
        let mut order: Vec<usize> = (0..n).collect();
        if let Some(k) = kit {
            let to = if rows == 1 { 2 } else { per_row + 1 };
            if to < n {
                order.remove(k);
                order.insert(to, k);
            }
        }
        let lines: Vec<Vec<usize>> = order.chunks(per_row).map(<[usize]>::to_vec).collect();
        let most = |c: usize, at: usize| {
            let column = lines.iter().filter_map(|l| l.get(c));
            column.map(|i| needs[*i][at]).fold(0.0, f32::max)
        };
        let least: Vec<f32> = (0..per_row).map(|c| most(c, 0)).collect();
        let sum: f32 = least.iter().sum();
        let fits = sum <= width;
        let mut wide = least;
        if fits {
            // Part of what a detail asks shows nothing: a column has all of it or none.
            let mut free = width - sum;
            for (c, w) in wide.iter_mut().enumerate() {
                let more = most(c, 1) - *w;
                if more <= free {
                    *w += more;
                    free -= more;
                }
            }
            wide.iter_mut().for_each(|w| *w += free / per_row as f32);
        } else {
            wide.iter_mut().for_each(|w| *w *= width / sum);
        }
        last = (lines, wide);
        if fits {
            break;
        }
    }
    last
}

/// What a gauge asks to be written whole, and with the longest of its details.
fn needs(ui: &Ui, i18n: &I18n, g: &Gauge) -> [f32; 2] {
    let small = sans(size::SMALL);
    let big = figure(ui, typed_bold(size::BODY_LG));
    let across = |text: &str, font: &egui::FontId| {
        ui.fonts_mut(|f| {
            f.layout_no_wrap(text.to_owned(), font.clone(), ink(ui).text)
                .size()
                .x
        })
    };
    let mark = |on: bool| if on { size::BODY + space::XS } else { 0.0 };
    let name = ICON + space::XS + across(&name_of(i18n, g), &small);
    let value = mark(g.value_short) + across(&g.value, &big) + space::MD;
    let detail = |text: Option<&String>| {
        let text = text.filter(|_| g.speaks());
        text.map_or(0.0, |t| mark(g.marked) + across(t, &small) + space::XS)
    };
    [g.detail.last(), g.detail.first()].map(|d| name.max(value).max(detail(d)).ceil() + PAD + 1.0)
}

/// The strip, in as many rows as the width asks.
pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let list = gauges(cx, f);
    let width = ui.available_width();
    let asked: Vec<[f32; 2]> = list.iter().map(|g| needs(ui, cx.i18n, g)).collect();
    let kit = list.iter().position(|g| g.key == "defence-gauge-kit");
    let (rows, wide) = arrange(&asked, kit, width);
    let line = |ui: &Ui, font: egui::FontId| ui.fonts_mut(|f| f.row_height(&font));
    let small = line(ui, sans(size::SMALL));
    let big = line(ui, typed_bold(size::BODY_LG));
    // A row where no gauge has a detail or a bar does not keep their room.
    let high: Vec<f32> = rows
        .iter()
        .map(|row| {
            let any = |of: fn(&Gauge) -> bool| row.iter().any(|i| of(&list[*i]));
            let detail = if any(Gauge::speaks) { small } else { 0.0 };
            let bar = if any(|g| g.bar.is_some()) {
                BAR_H + space::XXS
            } else {
                0.0
            };
            small + big + detail + bar + space::XS * 2.0
        })
        .collect();
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(width, high.iter().sum::<f32>() + space::XS),
        Sense::hover(),
    );
    let rule = egui::Stroke::new(1.0, ink(ui).border);
    let mut top = area.top();
    let cells = rows.iter().zip(&high).flat_map(|(row, high)| {
        let y = top;
        top += high;
        let mut x = area.left();
        row.iter()
            .zip(&wide)
            .enumerate()
            .map(move |(c, (i, wide))| {
                let cell = Rect::from_min_size(Pos2::new(x, y), Vec2::new(*wide, *high));
                x += wide;
                (c, *i, cell)
            })
    });
    let cells: Vec<(usize, usize, Rect)> = cells.collect();
    for (column, i, cell) in cells {
        let g = &list[i];
        if column > 0 {
            ui.painter()
                .vline(cell.left(), cell.shrink(space::XS).y_range(), rule);
        }
        let response = gauge(ui, cx.i18n, cell, g);
        match g.to {
            To::Reserve => {
                egui::Popup::menu(&response)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| reserve(ui, cx, f));
            }
            To::War if response.clicked() => *cx.open_war = true,
            To::Spot(spot) if response.clicked() => go(ui, cx, spot),
            To::Type(row) if response.clicked() => {
                go(ui, cx, Spot::Units);
                cx.orders.table.reveal(&f.rows[row]);
            }
            To::War | To::Spot(_) | To::Type(_) => {}
        }
    }
    ui.painter().hline(area.x_range(), area.bottom(), rule);
}

/// To the lines of `spot`.
fn go(ui: &Ui, cx: &mut TabContext<'_>, spot: Spot) {
    cx.orders.page = spot.page();
    cx.orders.step = match spot {
        Spot::Orders => Step::Orders,
        _ => Step::Table,
    };
    ui.data_mut(|d| d.insert_temp(spot_id(), spot));
}

/// The reservists a mobilization can call now: the reserve, up to the ceiling of the men in
/// uniform.
fn callable(f: &ForcesView) -> i64 {
    let left = f.room.map(|r| i64::try_from(r.left()).unwrap_or(i64::MAX));
    f.reserve.min(left.unwrap_or(i64::MAX))
}

/// The drawer of the reserve: the class that left last and the older ones, how many can be
/// called, equipped and when they are ready, and the ways to all the classes and to the
/// mobilization.
fn reserve(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let i18n = cx.i18n;
    ui.set_width(DRAWER_W);
    bf_ui_kit::heading(ui, &i18n.tr("defence-gauge-reserve"));
    let cohorts = f.service.as_ref().map_or(&[][..], |s| &s.cohorts);
    if let [(year, men, training), older @ ..] = cohorts {
        let sum: u64 = older.iter().map(|c| c.1).sum();
        if let Some((last, ..)) = older.first() {
            let key = i18n.tr_args("defence-reserve-older", &[("year", arg(last.to_string()))]);
            bf_ui_kit::stat_row(ui, &key, &i18n.int(sum as i64));
        }
        let key = i18n.tr_args("defence-reserve-class", &[("year", arg(year.to_string()))]);
        let tip = i18n.tr_args(
            "defence-reserve-training",
            &[("share", arg(pct(i18n, training * 100.0, 0)))],
        );
        bf_ui_kit::stat_row_label(ui, &key, &i18n.int(*men as i64))
            .on_hover_text(bf_ui_kit::tooltip_text(&tip));
    }
    let can = callable(f);
    if let Some(r) = &f.room {
        // The number of the gauge over the drawer is not written again.
        let value = if can > 0 && can == f.reserve {
            i18n.tr("defence-reserve-every")
        } else {
            i18n.int(can)
        };
        bf_ui_kit::stat_row(ui, &i18n.tr("defence-reserve-callable"), &value);
        if can < f.reserve {
            let top = arg(i18n.int(i64::try_from(r.top).unwrap_or(i64::MAX)));
            bf_ui_kit::small(
                ui,
                &i18n.tr_args("defence-reserve-ceiling", &[("top", top)]),
            );
        }
    }
    if let Some((Some(equipped), _)) = f.kit {
        let men = i64::try_from(equipped).unwrap_or(i64::MAX).min(f.reserve);
        let value = if men > 0 && men == f.reserve {
            i18n.tr("defence-reserve-every")
        } else {
            i18n.int(men)
        };
        bf_ui_kit::stat_row(ui, &i18n.tr("defence-reserve-kit"), &value);
    }
    let weeks = [("weeks", count(f64::from(f.report_weeks)))];
    let weeks = i18n.tr_args("defence-reserve-weeks", &weeks);
    bf_ui_kit::stat_row(ui, &i18n.tr("defence-reserve-ready"), &weeks);
    bf_ui_kit::gap(ui, space::SM);
    ui.horizontal(|ui| {
        let classes = !cohorts.is_empty();
        if classes && bf_ui_kit::link(ui, &i18n.tr("defence-reserve-all")).clicked() {
            go(ui, cx, Spot::Reserve);
            ui.close();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if f.levels.is_some() {
                if bf_ui_kit::link(ui, &i18n.tr("defence-reserve-level")).clicked() {
                    go(ui, cx, Spot::Levels);
                    ui.close();
                }
                return;
            }
            // Mobilized, the entry is where the reserve is sent home.
            let (key, on) = if f.mobilized {
                ("defence-reserve-mobilization", true)
            } else {
                ("defence-reserve-mobilize", can > 0)
            };
            let there = ui
                .add_enabled_ui(on, |ui| bf_ui_kit::link(ui, &i18n.tr(key)))
                .inner;
            let why = if f.reserve == 0 {
                "defence-reserve-none-left"
            } else {
                "defence-reserve-at-ceiling"
            };
            let there = there.on_disabled_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(why)));
            if there.clicked() {
                *cx.open_forces_entry = true;
                ui.close();
            }
        });
    });
}

fn name_of(i18n: &I18n, g: &Gauge) -> String {
    g.name.clone().unwrap_or_else(|| i18n.tr(g.key))
}

fn gauge(ui: &mut Ui, i18n: &I18n, cell: Rect, g: &Gauge) -> egui::Response {
    let response = ui.interact(
        cell,
        ui.make_persistent_id(("forces-gauge", g.key)),
        Sense::click(),
    );
    let name = name_of(i18n, g);
    let mut said = format!("{name}: {}", g.value);
    if let Some(detail) = g.detail.first() {
        said = format!("{said}. {detail}");
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &said));
    let inks = ink(ui);
    if response.hovered() {
        ui.painter().rect_filled(cell, radius::SM, inks.hover);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            cell,
            radius::SM,
            egui::Stroke::new(1.5, inks.accent),
            egui::StrokeKind::Inside,
        );
    }
    let left = cell.left() + space::SM;
    let room = cell.right() - left - space::XS;
    let mut y = cell.top() + space::XS;
    let small = sans(size::SMALL);
    let mut write =
        |ui: &Ui, text: &str, font: egui::FontId, tint, mark: Option<(Icon, _)>, room: f32| {
            let row = ui.fonts_mut(|f| f.row_height(&font));
            let mut x = left;
            if let Some((icon, tint)) = mark {
                let side = if icon == Icon::Alert {
                    row.min(size::BODY)
                } else {
                    ICON
                };
                let at = Rect::from_center_size(
                    Pos2::new(x + side / 2.0, y + row / 2.0),
                    Vec2::splat(side),
                );
                paint_icon(ui, icon, at, tint);
                x += side + space::XS;
            }
            let (galley, _) =
                super::journal::one_line(ui.painter(), text, font, tint, room - (x - left));
            ui.painter().galley(Pos2::new(x, y), galley, tint);
            y += row;
        };
    let icon = Some((g.icon, inks.text_muted));
    write(ui, &name, small.clone(), inks.text_muted, icon, room);
    let value = if g.value_short {
        inks.danger
    } else {
        inks.text
    };
    let big = figure(ui, typed_bold(size::BODY_LG));
    let [name_h, value_h] = [&small, &big].map(|font| ui.fonts_mut(|f| f.row_height(font)));
    let y_value = cell.top() + space::XS + name_h + value_h / 2.0;
    write(
        ui,
        &g.value,
        big,
        value,
        g.value_short.then_some((Icon::Alert, inks.danger)),
        room - space::MD,
    );
    if g.speaks() {
        let left = room - space::XS;
        let red = g.alarm.is_some() && g.marked;
        let tint = match (red, g.marked) {
            (true, _) => inks.danger,
            (false, true) => inks.text,
            (false, false) => inks.text_muted,
        };
        let mark = g.marked.then_some((Icon::Alert, tint));
        let free = left
            - if g.marked {
                size::BODY + space::XS
            } else {
                0.0
            };
        let fits = |text: &&String| {
            let whole = text.to_string();
            ui.fonts_mut(|f| f.layout_no_wrap(whole, small.clone(), tint).size().x) <= free
        };
        let text = g.detail.iter().find(fits).or(g.detail.last());
        if let Some(text) = text {
            write(ui, text, small.clone(), tint, mark, left);
        }
    }
    // The reserve opens here; the others lead to another place.
    let at = Pos2::new(cell.right() - space::SM, y_value);
    // A detail that ends in its own way in needs no second one.
    if !(g.speaks() && g.detail.iter().any(|d| d.ends_with('›'))) {
        super::defence_table::arrow(ui, at, g.to == To::Reserve);
    }
    if let Some(share) = g.bar {
        let track = Rect::from_min_max(
            Pos2::new(left, cell.bottom() - BAR_H - 1.0),
            Pos2::new(cell.right() - space::SM, cell.bottom() - 1.0),
        );
        let mut fill = track;
        fill.set_width(track.width() * share.clamp(0.0, 1.0) as f32);
        let tint = if g.value_short {
            inks.danger
        } else {
            inks.accent
        };
        ui.painter().rect_filled(track, radius::HAIR, inks.sunken);
        ui.painter().rect_filled(fill, radius::HAIR, tint);
    }
    let mut tip = i18n.tr(&format!("{}-tip", g.key));
    if let Some(detail) = g.detail.first() {
        tip = format!("{detail}\n\n{tip}");
    }
    if let Some(why) = &g.alarm {
        tip = format!("{tip}\n\n{why}");
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(bf_ui_kit::tooltip_text(&tip))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(unit: &str, men: i64, equipment: f64, standard: Option<f64>) -> ForceRow {
        ForceRow {
            unit: unit.into(),
            domain: bf_sim::war::Domain::Land,
            generation: 1,
            elements: 1.0,
            men,
            equipment,
            training: 1.0,
            called_up: false,
            standard,
            origin: crate::forces_view::MenOf::Home,
            lack: None,
        }
    }

    /// Britain in 1925: a handful of tanks without equipment does not move the average, and is
    /// still the one the gauge names.
    #[test]
    fn the_average_hides_what_the_worst_shows() {
        let rows = [
            row("infantry", 100_000, 1.4, None),
            row("armor", 1_000, 0.06, None),
        ];
        let all = average(&rows, |r| r.equipment).unwrap();
        assert!(all > 0.99 && all < 1.0, "{all}: a surplus does not count");
        let (r, share) = worst(&rows, equipped).unwrap();
        assert_eq!((r.unit.as_str(), share), ("armor", 0.06));
    }

    #[test]
    fn the_standard_of_1925_is_the_whole_of_what_is_due() {
        let rows = [
            row("infantry", 100, 0.5, Some(0.5)),
            row("artillery", 100, 0.7, None),
        ];
        assert_eq!(worst(&rows, equipped).unwrap().0.unit, "artillery");
        assert_eq!(average(&[], |r| r.equipment), None);
    }

    #[test]
    fn a_few_short_men_are_named_and_are_no_alarm() {
        let rows = [
            row("infantry", 100_000, 1.0, None),
            row("armor", 300, 0.06, None),
            row("fighter", 500, 0.4, None),
        ];
        assert_eq!(short_of(&rows, equipped), (2, 800));
        assert!(uniform(&rows, |r| r.training));
        assert!(!uniform(&rows, |r| r.equipment));
        assert!(!uniform(&rows[1..2], |r| r.equipment), "short in all");
    }

    #[test]
    fn the_gauges_take_the_rows_they_need() {
        let even = |n: usize| vec![[100.0, 120.0]; n];
        let (rows, wide) = arrange(&even(8), Some(4), 1000.0);
        assert_eq!(rows, [[0, 1, 4, 2, 3, 5, 6, 7]], "the kit by the reserve");
        assert!(wide.iter().all(|w| (w - 125.0).abs() < 0.01), "{wide:?}");
        let (rows, wide) = arrange(&even(9), Some(5), 700.0);
        let two: [&[usize]; 2] = [&[0, 1, 2, 3, 4], &[6, 5, 7, 8]];
        assert_eq!(rows, two, "the kit under the reserve");
        assert!((wide.iter().sum::<f32>() - 700.0).abs() < 0.01);
        // Room for one of the two longer details: the first has it whole.
        let (_, wide) = arrange(&[[100.0, 160.0], [100.0, 160.0]], None, 280.0);
        assert_eq!(wide, [170.0, 110.0]);
        assert_eq!(arrange(&even(3), None, 50.0).0.len(), 3);
        assert!(arrange(&[], None, 500.0).0.is_empty());
    }
}
