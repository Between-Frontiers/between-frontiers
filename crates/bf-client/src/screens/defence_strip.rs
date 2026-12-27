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
use super::forces::{Page, Step};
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
/// Share of the men in service from which a type can raise the alarm: a handful of old aircraft
/// says nothing of the forces.
const MINOR: f64 = 0.01;
/// Side of the icon beside a gauge's name, and the height of the bar at its foot.
const ICON: f32 = 16.0;
const BAR_H: f32 = 3.0;
/// The gauges a row holds, and the least width of one.
const PER_ROW: usize = 8;
const LEAST: f32 = 116.0;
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
    detail: String,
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

/// The rows with enough men to speak for the forces; all of them where none has.
fn telling(rows: &[ForceRow]) -> Vec<(usize, &ForceRow)> {
    let men: f64 = rows.iter().map(|r| r.men as f64).sum();
    let all = rows.iter().enumerate();
    all.filter(|(_, r)| r.men > 0 && r.men as f64 >= men * MINOR)
        .collect()
}

fn unit_name(i18n: &I18n, r: &ForceRow) -> String {
    if r.called_up {
        // The cell has no room for "Infantry (reservists)".
        i18n.tr("defence-gauge-reservists")
    } else {
        i18n.tr(&format!("unit-{}", r.unit))
    }
}

/// A gauge of a quality of the forces: the average, and the worst type under it.
fn quality(
    i18n: &I18n,
    rows: &[ForceRow],
    (key, icon): (&'static str, Icon),
    shown: fn(&ForceRow) -> f64,
    due: fn(&ForceRow) -> f64,
) -> Option<Gauge> {
    let all = average(rows, shown)?;
    let (at, row) = telling(rows)
        .into_iter()
        .min_by(|a, b| due(a.1).total_cmp(&due(b.1)))?;
    let share = due(row);
    let detail = i18n.tr_args(
        "defence-gauge-worst",
        &[
            ("unit", arg(unit_name(i18n, row))),
            ("share", arg(pct(i18n, shown(row) * 100.0, 0))),
        ],
    );
    // Every type at its full: no type to name.
    let detail = if share < FULL { detail } else { String::new() };
    let limit = arg(pct(i18n, SHORT * 100.0, 0));
    Some(Gauge {
        key,
        icon,
        name: None,
        bar: (all < FULL).then_some(all),
        value: pct(i18n, all * 100.0, 0),
        detail,
        alarm: (share < SHORT).then(|| i18n.tr_args("defence-alarm-share", &[("limit", limit)])),
        value_short: average(rows, due).is_some_and(|x| x < SHORT),
        // To the type the gauge names, or to the table where it names none.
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
    let calm = |(key, icon), value, detail, spot| Gauge {
        key,
        icon,
        name: None,
        bar: None,
        value,
        detail,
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
            detail: i18n.tr("defence-reserve-classes"),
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
    out.extend(quality(
        i18n,
        rows,
        ("defence-gauge-training", Icon::Book),
        |r| r.training,
        |r| r.training,
    ));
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
            detail: i18n.tr_args("defence-gauge-front", &[("share", share)]),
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
        let week = f.kit_short.first().map_or(0, |k| k.week);
        let detail = if week == 0 {
            String::new()
        } else {
            let sign = if week > 0 { "+" } else { "−" };
            let men = format!("{sign}{}", i18n.int(week.abs()));
            i18n.tr_args("defence-gauge-week", &[("men", arg(men))])
        };
        out.push(Gauge {
            key: "defence-gauge-kit",
            icon: Icon::Letter,
            name: None,
            bar: None,
            value: int(i64::try_from(bare).unwrap_or(i64::MAX)),
            detail,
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
    let week = arg(money_short(i18n, f.weekly_goods));
    out.push(calm(
        ("defence-gauge-goods", Icon::Coins),
        if gdp > 0.0 {
            let share = arg(of_gdp(i18n, f.weekly_goods * WEEKS, gdp));
            i18n.tr_args("defence-gauge-goods-gdp", &[("share", share)])
        } else {
            "—".into()
        },
        i18n.tr_args("defence-gauge-goods-week", &[("week", week)]),
        Spot::Goods,
    ));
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
            detail,
            alarm: low.map(|(_, collapse)| {
                i18n.tr_args("defence-alarm-support", &[("limit", per_mille(collapse))])
            }),
            value_short: low.is_some(),
            to: To::War,
        });
    }
    out
}

/// How many gauges go in a row: all of them in a row up to eight, else two even rows; fewer where
/// the window is narrow.
fn columns(gauges: usize, width: f32) -> usize {
    let fit = ((width / LEAST) as usize).max(1);
    let wanted = if gauges > PER_ROW {
        gauges.div_ceil(2)
    } else {
        gauges
    };
    if wanted <= fit {
        wanted.max(1)
    } else {
        // As many rows as it takes, with the gauges spread evenly.
        gauges.div_ceil(gauges.div_ceil(fit)).max(1)
    }
}

/// Whether every name and number fits a gauge `wide` across, with the room [`gauge`] gives them.
fn whole(ui: &Ui, i18n: &I18n, list: &[Gauge], wide: f32) -> bool {
    let room = wide - space::SM - space::XS;
    let small = sans(size::SMALL);
    let big = figure(ui, typed_bold(size::BODY_LG));
    let across = |text: String, font: &egui::FontId| {
        ui.fonts_mut(|f| f.layout_no_wrap(text, font.clone(), ink(ui).text).size().x)
    };
    list.iter().all(|g| {
        let mark = if g.value_short {
            size::BODY + space::XS
        } else {
            0.0
        };
        across(name_of(i18n, g), &small) <= room
            && across(g.value.clone(), &big) + mark <= room - space::MD
    })
}

/// The strip, in as many rows as the width asks.
pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, f: &ForcesView) {
    let list = gauges(cx, f);
    let width = ui.available_width();
    let one = columns(list.len(), width);
    // Two rows where one would cut a name or a number.
    let per_row = if one == list.len() && !whole(ui, cx.i18n, &list, width / one as f32) {
        list.len().div_ceil(2)
    } else {
        one
    };
    let wide = width / per_row as f32;
    let line = |ui: &Ui, font: egui::FontId| ui.fonts_mut(|f| f.row_height(&font));
    let small = line(ui, sans(size::SMALL));
    let big = line(ui, typed_bold(size::BODY_LG));
    let high = small * 2.0 + big + space::XS * 2.0;
    let rows = list.len().div_ceil(per_row);
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(width, high * rows as f32 + space::XS),
        Sense::hover(),
    );
    let rule = egui::Stroke::new(1.0, ink(ui).border);
    // The icons go on every gauge or on none: where one name has no room beside its own, the
    // names come first.
    let icons = list.iter().all(|g| {
        let name = ui.fonts_mut(|f| {
            f.layout_no_wrap(name_of(cx.i18n, g), sans(size::SMALL), ink(ui).text)
                .size()
                .x
        });
        name + ICON + space::XS <= wide - space::SM - space::XS
    });
    for (i, g) in list.iter().enumerate() {
        let at = Vec2::new((i % per_row) as f32 * wide, (i / per_row) as f32 * high);
        let cell = Rect::from_min_size(area.min + at, Vec2::new(wide, high));
        if i % per_row > 0 {
            ui.painter()
                .vline(cell.left(), cell.shrink(space::XS).y_range(), rule);
        }
        let response = gauge(ui, cx.i18n, cell, g, icons);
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
        bf_ui_kit::stat_row(ui, &i18n.tr("defence-reserve-callable"), &i18n.int(can));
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
        bf_ui_kit::stat_row(ui, &i18n.tr("defence-reserve-kit"), &i18n.int(men));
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

fn gauge(ui: &mut Ui, i18n: &I18n, cell: Rect, g: &Gauge, icons: bool) -> egui::Response {
    let response = ui.interact(
        cell,
        ui.make_persistent_id(("forces-gauge", g.key)),
        Sense::click(),
    );
    let name = name_of(i18n, g);
    let mut said = format!("{name}: {}", g.value);
    if !g.detail.is_empty() {
        said = format!("{said}. {}", g.detail);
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
        |ui: &Ui, text: &str, font: egui::FontId, tint, mark: Option<Icon>, room: f32| {
            let row = ui.fonts_mut(|f| f.row_height(&font));
            let mut x = left;
            if let Some(icon) = mark {
                let (side, tint) = if icon == Icon::Alert {
                    (row.min(size::BODY), inks.danger)
                } else {
                    (ICON, inks.text_muted)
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
    let icon = icons.then_some(g.icon);
    write(ui, &name, small.clone(), inks.text_muted, icon, room);
    let alarm = g.alarm.is_some();
    let value = if g.value_short {
        inks.danger
    } else {
        inks.text
    };
    let big = figure(ui, typed_bold(size::BODY_LG));
    let [name_h, value_h] = [&small, &big].map(|font| ui.fonts_mut(|f| f.row_height(font)));
    let y_value = cell.top() + space::XS + name_h + value_h / 2.0;
    let warn = |on: bool| on.then_some(Icon::Alert);
    write(
        ui,
        &g.value,
        big,
        value,
        warn(g.value_short),
        room - space::MD,
    );
    // The mark goes once: on the number when it is short itself, else on the type that is.
    let on_type = alarm && !g.value_short;
    let detail = if alarm { inks.danger } else { inks.text_muted };
    write(
        ui,
        &g.detail,
        small,
        detail,
        warn(on_type),
        room - space::XS,
    );
    // The reserve opens here; the others lead to another place.
    let at = Pos2::new(cell.right() - space::SM, y_value);
    super::defence_table::arrow(ui, at, g.to == To::Reserve);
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
    if !g.detail.is_empty() {
        tip = format!("{}\n\n{tip}", g.detail);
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
    fn the_gauges_spread_evenly() {
        assert_eq!(columns(8, 1000.0), 8);
        assert_eq!(columns(10, 1000.0), 5);
        assert_eq!(columns(8, 700.0), 4);
        assert_eq!(columns(9, 700.0), 5);
        assert_eq!(columns(7, 100.0), 1);
    }
}
