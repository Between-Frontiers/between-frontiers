//! The army by theatre, on the first page of the Defence folder: a line for each theatre with
//! men, which opens on its contingents (switch `contingents`), and at the foot the orders over
//! those marked: join them, cut them, name one. What an order comes to is said before the click;
//! one the simulation would refuse is off, with its reason. Where they fight is ordered in the
//! war window's "Fronts" tab, and the foot leads there.

use std::collections::{BTreeMap, BTreeSet};

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::contingents::{COHESION_WEEKS, Contingent, MOST, NAME_CHARS, Refusal, Stand};
use bf_sim::war::fronts::Place;
use bf_ui_kit::theme::{sans, sans_medium, sans_semibold};
use bf_ui_kit::tokens::{control, size, space};
use bf_ui_kit::{Button, ButtonSize, figure, ink, paint_row_rule, paint_rule, picked_row, troops};
use egui::{Align, Pos2, Rect, Sense, Ui, Vec2};

use super::budget::pct;
use super::defence_table::{TICK, arrow, tick, under_pointer};
use super::fronts::{arrival, division_name, place_name};
use super::government::TabContext;
use super::journal::put_line;
use super::list_tools::{self, ListTools};
use crate::fronts_view::{DivisionRow, FrontsView};
use crate::keys;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

const ROW_H: f32 = 26.0;
/// Room of the arrow, of the box and of the engraving at the left of a name.
const ARROW_W: f32 = 18.0;
const BOX_W: f32 = TICK + space::SM;
const ICON_W: f32 = 24.0;
/// How tall [`foot`] is: the orders, and what they come to.
pub const FOOT_H: f32 = space::SM + control::HEIGHT_SM + space::XS + TOLD_H;
const TOLD_H: f32 = 22.0;
/// The parts a contingent is cut into from here.
const PARTS: [u8; 3] = [2, 3, 4];

/// What the player set on the army by theatre.
#[derive(Clone, Debug, Default)]
pub struct ContingentsUi {
    pub marked: BTreeSet<u32>,
    /// The theatres turned from how they first show: open where there is only one.
    turned: BTreeSet<String>,
    /// The last line clicked, for a range with Shift.
    anchor: Option<u32>,
    /// The contingent being named and the name typed.
    naming: Option<(u32, String)>,
    /// Those the search and the filter leave, in the order asked: written over the heads for the
    /// lines under them.
    found: Option<Vec<u32>>,
    /// How many of those marked the search or the filter hides: the orders take them all the same.
    hidden: usize,
}

/// A theatre and its contingents, by number.
struct Group<'a> {
    key: &'a str,
    rows: Vec<&'a DivisionRow>,
}

/// The theatres with contingents, in the order of the map's list.
fn groups(v: &FrontsView) -> Vec<Group<'_>> {
    let Some(cc) = &v.contingents else {
        return Vec::new();
    };
    let mut by: BTreeMap<u8, Group<'_>> = BTreeMap::new();
    for (c, d) in cc.list.iter().zip(&v.divisions) {
        let key = d.theatre.as_deref().unwrap_or_default();
        let rows = Vec::new();
        let group = by.entry(c.theatre).or_insert(Group { key, rows });
        group.rows.push(d);
    }
    by.into_values().collect()
}

fn theatre(i18n: &I18n, key: &str) -> String {
    super::lens_panel::theatre_name(i18n, key)
}

/// Drops what is gone from the marks.
fn keep(st: &mut ContingentsUi, v: &FrontsView) {
    let there = |id: &u32| v.divisions.iter().any(|d| d.id == *id);
    st.marked.retain(there);
    st.anchor = st.anchor.filter(there);
    if st.naming.as_ref().is_some_and(|(id, _)| !there(id)) {
        st.naming = None;
    }
}

/// Where each column ends, from the left edge of a line: the name, the contingents, the men and
/// where they stand.
fn columns(width: f32) -> [f32; 4] {
    [0.42, 0.53, 0.66, 1.0].map(|x| x * width)
}

/// The search, the filter and the order over every contingent, whatever theatre is open.
fn tools(ui: &mut Ui, i18n: &I18n, v: &FrontsView, st: &mut ContingentsUi) {
    keep(st, v);
    let all: Vec<&DivisionRow> = groups(v).into_iter().flat_map(|g| g.rows).collect();
    let left = ListTools::new("contingents", all)
        .own(i18n.tr("list-contingents-number"))
        .filter(i18n.tr("list-marked"), |d| st.marked.contains(&d.id))
        .filter(i18n.tr("list-contingents-front"), |d| {
            matches!(d.place, Stand::Front(_)) && !d.moving()
        })
        .filter(i18n.tr("fronts-show-moving"), |d| d.moving())
        .filter(i18n.tr("contingents-stationed"), |d| {
            d.place == Stand::Theatre && !d.moving()
        })
        .sort(i18n.tr("list-most-men"), |a, b| b.men.cmp(&a.men))
        .show(ui, i18n, |d| {
            let place = theatre(i18n, d.theatre.as_deref().unwrap_or_default());
            let stands = standing(i18n, v, d);
            format!("{} {place} {stands}", division_name(i18n, v, d))
        });
    let found: Vec<u32> = left.iter().map(|d| d.id).collect();
    st.hidden = st.marked.iter().filter(|id| !found.contains(id)).count();
    st.found = Some(found);
}

/// The tools of the list and the heads of the columns.
pub fn heads(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    if let Some(v) = cx.snap.army.as_deref() {
        tools(ui, i18n, v, &mut cx.orders.contingents);
    }
    let size = Vec2::new(ui.available_width(), ROW_H - space::XS);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    // As wide as the lines, which leave room for the scroll bar.
    let gutter = if cx.orders.strip_scrolls {
        0.0
    } else {
        super::government::SCROLL_GUTTER
    };
    let [name, count, men, state] = columns(rect.width() - gutter);
    let look = || (sans(size::SMALL), ink(ui).text_muted);
    let at = |x: f32| Pos2::new(rect.left() + x, rect.center().y);
    let write = |key: &str, x: f32, align: Align, room: f32| {
        put_line(ui, &i18n.tr(key), look(), at(x), align, room);
    };
    write("contingents-col-theatre", space::SM, Align::Min, name);
    write("contingents-col-count", count, Align::Max, count - name);
    write("forces-col-men", men, Align::Max, men - count);
    write("contingents-col-state", state, Align::Max, state - men);
    paint_rule(ui, rect, rect.bottom());
}

/// The lines: each theatre, and its contingents where it is open.
pub fn rows(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let Some(v) = cx.snap.army.as_deref() else {
        return;
    };
    let st = &mut cx.orders.contingents;
    keep(st, v);
    let mut groups = groups(v);
    if groups.is_empty() {
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::muted(ui, &i18n.tr("contingents-none"));
        return;
    }
    let alone = groups.len() == 1;
    // Each theatre keeps those the search left, in the order asked; one with none leaves the list.
    if let Some(found) = st.found.take() {
        let place: BTreeMap<u32, usize> = found.into_iter().zip(0..).collect();
        for g in &mut groups {
            g.rows.retain(|d| place.contains_key(&d.id));
            g.rows.sort_by_key(|d| place[&d.id]);
        }
        groups.retain(|g| !g.rows.is_empty());
    }
    let narrowed = list_tools::narrows(ui.ctx(), "contingents");
    let spacing = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    // What a search finds is in sight.
    let open: Vec<bool> = (groups.iter())
        .map(|g| narrowed || alone != st.turned.contains(g.key))
        .collect();
    // A range goes over the lines in sight.
    let shown: Vec<u32> = (groups.iter().zip(&open))
        .filter(|(_, open)| **open)
        .flat_map(|(g, _)| g.rows.iter().map(|d| d.id))
        .collect();
    let mut nth = 0;
    for (k, (g, open)) in groups.iter().zip(&open).enumerate() {
        theatre_row(ui, i18n, g, (k + 1, *open, narrowed), st);
        if *open {
            for d in &g.rows {
                nth += 1;
                contingent_row(ui, i18n, v, d, nth, &shown, st);
            }
        }
    }
    if v.contingents.as_ref().is_some_and(|c| c.estimated) {
        ui.add_space(space::SM);
        bf_ui_kit::small(ui, &i18n.tr("fronts-estimated"));
    }
    ui.spacing_mut().item_spacing.y = spacing;
}

fn theatre_row(
    ui: &mut Ui,
    i18n: &I18n,
    g: &Group<'_>,
    (nth, open, narrowed): (usize, bool, bool),
    st: &mut ContingentsUi,
) {
    let name = theatre(i18n, g.key);
    let men = |f: fn(&DivisionRow) -> bool| -> u64 {
        g.rows.iter().filter(|d| f(d)).map(|d| d.men).sum()
    };
    let all = men(|_| true);
    let on_front = |d: &DivisionRow| matches!(d.place, Stand::Front(_)) && !d.moving();
    let state: Vec<String> = [
        ("contingents-fighting", men(on_front)),
        ("contingents-moving", men(DivisionRow::moving)),
    ]
    .into_iter()
    .filter(|(_, men)| *men > 0)
    .map(|(key, men)| i18n.tr_args(key, &[("men", arg(i18n.int(men as i64)))]))
    .collect();
    let state = state.join(" · ");
    let marked = g.rows.iter().filter(|d| st.marked.contains(&d.id)).count();
    let note = (marked > 0 && !open)
        .then(|| i18n.tr_args("contingents-marked-in", &[("n", Arg::Num(marked as f64))]));

    let size = Vec2::new(ui.available_width(), ROW_H);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let count = i18n.int(g.rows.len() as i64);
    let total = [
        ("n", Arg::Num(g.rows.len() as f64)),
        ("men", arg(i18n.int(all as i64))),
    ];
    let said = format!("{name}: {}", i18n.tr_args("contingents-total", &total));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::DisclosureTriangle, true, open, &said)
    });
    under_pointer(ui, rect, &response);
    let y = rect.center().y;
    let at = |x: f32| Pos2::new(rect.left() + x, y);
    arrow(ui, at(ARROW_W / 2.0), open);
    let [name_end, count_end, men_end, end] = columns(rect.width());
    let look = |tint| (sans_semibold(size::BODY), tint);
    let inks = ink(ui);
    let x = ARROW_W + BOX_W;
    let wide = put_line(ui, &name, look(inks.text), at(x), Align::Min, name_end - x);
    if let Some(note) = note {
        let from = x + wide + space::SM;
        let small = (sans(size::SMALL), inks.text_muted);
        put_line(ui, &note, small, at(from), Align::Min, name_end - from);
    }
    let bold = (figure(ui, sans_semibold(size::BODY)), inks.text);
    let room = count_end - name_end;
    put_line(ui, &count, bold.clone(), at(count_end), Align::Max, room);
    let room = men_end - count_end;
    put_line(
        ui,
        &i18n.int(all as i64),
        bold,
        at(men_end),
        Align::Max,
        room,
    );
    let room = end - men_end - space::LG;
    let small = (sans(size::SMALL), inks.text_muted);
    put_line(ui, &state, small, at(end), Align::Max, room);
    paint_rule(ui, rect, rect.bottom());

    // The box marks all of the theatre; the rest of the line opens it.
    let center = at(ARROW_W + TICK / 2.0);
    let all_marked = marked == g.rows.len();
    let hit = Rect::from_center_size(center, Vec2::splat(ROW_H - space::XS));
    let id = ui.make_persistent_id(("contingents-all", g.key));
    let mark = ui.interact(hit, id, Sense::click());
    // Of a list the player narrowed, the box takes those in sight, and says so.
    let label = if narrowed {
        let n = ("n", Arg::Num(g.rows.len() as f64));
        i18n.tr_args("list-contingents-mark", &[n, ("theatre", arg(name))])
    } else {
        i18n.tr_args("contingents-mark-all", &[("theatre", arg(name))])
    };
    mark.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, all_marked, &label));
    tick(ui, center, all_marked);
    let mark = mark
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(bf_ui_kit::tooltip_text(&label));
    let key = nth.to_string();
    if mark.clicked() || keys::item(ui, 'A', format!("contingents.all.{}", g.key), &key, hit) {
        for d in &g.rows {
            if all_marked {
                st.marked.remove(&d.id);
            } else {
                st.marked.insert(d.id);
            }
        }
        st.naming = None;
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let id = format!("contingents.open.{}", g.key);
    let pressed = response.clicked() || keys::item(ui, 'G', id, &key, rect);
    // Under a search every theatre stays open: a press would only show once it is over.
    if pressed && !narrowed && !st.turned.remove(g.key) {
        st.turned.insert(g.key.to_owned());
    }
}

fn contingent<'a>(v: &'a FrontsView, id: u32) -> Option<&'a Contingent> {
    v.contingents.as_ref()?.get(id)
}

fn share(i18n: &I18n, cohesion: laplace_schelling::Fixed) -> String {
    pct(i18n, cohesion.to_f64_lossy() * 100.0, 0)
}

/// Where a contingent stands or goes; the theatre is the line over it.
fn standing(i18n: &I18n, v: &FrontsView, d: &DivisionRow) -> String {
    let place = match d.place {
        Stand::Theatre => i18n.tr("contingents-stationed"),
        Stand::Front(f) => place_name(i18n, v, Place::Front(f)),
        Stand::Reserve => place_name(i18n, v, Place::Reserve),
        Stand::Idle => place_name(i18n, v, Place::Idle),
    };
    arrival(i18n, place, d.arrival)
}

fn contingent_row(
    ui: &mut Ui,
    i18n: &I18n,
    v: &FrontsView,
    d: &DivisionRow,
    nth: usize,
    shown: &[u32],
    st: &mut ContingentsUi,
) {
    let size = Vec2::new(ui.available_width(), ROW_H);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let on = st.marked.contains(&d.id);
    let name = division_name(i18n, v, d);
    let men = i18n.int(d.men as i64);
    let place = standing(i18n, v, d);
    let whole = laplace_schelling::Fixed::ONE;
    let loose = contingent(v, d.id)
        .map(|c| c.cohesion)
        .filter(|c| *c < whole);
    let state = match loose {
        Some(c) => {
            let args = [("place", arg(place)), ("share", arg(share(i18n, c)))];
            i18n.tr_args("contingents-cohesion", &args)
        }
        None => place,
    };
    let men_said = i18n.tr_args("fronts-men", &[("men", arg(men.clone()))]);
    let said = format!("{name}: {men_said} · {state}");
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &said));
    let inks = ink(ui);
    if on {
        picked_row(ui, rect);
    }
    under_pointer(ui, rect, &response);
    let at = |x: f32| Pos2::new(rect.left() + x, rect.center().y);
    let mut x = ARROW_W + space::SM;
    tick(ui, at(x + TICK / 2.0), on);
    x += BOX_W;
    let icon = Rect::from_center_size(at(x + ICON_W / 2.0), Vec2::splat(ICON_W - space::XS));
    troops::paint(ui, &d.unit, icon, inks.text);
    x += ICON_W + space::XS;
    let [_, count_end, men_end, end] = columns(rect.width());
    let body = || (sans(size::BODY), inks.text);
    // It has no number of contingents: the name takes that room too.
    put_line(
        ui,
        &name,
        body(),
        at(x),
        Align::Min,
        count_end - x - space::SM,
    );
    let digits = (figure(ui, sans(size::BODY)), inks.text);
    put_line(
        ui,
        &men,
        digits,
        at(men_end),
        Align::Max,
        men_end - count_end,
    );
    let small = (sans(size::SMALL), inks.text_muted);
    let room = end - men_end - space::LG;
    put_line(ui, &state, small, at(end), Align::Max, room);
    paint_row_rule(ui, rect);
    let mut tip = format!("{name}\n{state}");
    if loose.is_some() {
        let weeks = [("weeks", Arg::Num(COHESION_WEEKS as f64))];
        tip = format!(
            "{tip}\n{}",
            i18n.tr_args("contingents-cohesion-tip", &weeks)
        );
    }
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(bf_ui_kit::tooltip_text(&tip));
    let id = format!("contingents.mark.{}", d.id);
    if response.clicked() || keys::item(ui, 'D', id, &nth.to_string(), rect) {
        let place = |id: u32| shown.iter().position(|x| *x == id);
        let from = st.anchor.filter(|_| ui.input(|i| i.modifiers.shift));
        match from.and_then(place).zip(place(d.id)) {
            Some((a, b)) => st.marked.extend(&shown[a.min(b)..=a.max(b)]),
            None if on => {
                st.marked.remove(&d.id);
            }
            None => {
                st.marked.insert(d.id);
            }
        }
        st.anchor = Some(d.id);
        st.naming = None;
    }
}

/// What the simulation says of an order it would refuse, in the line under the buttons.
fn refused(i18n: &I18n, r: Refusal) -> String {
    let most = [("most", Arg::Num(MOST as f64))];
    match r {
        Refusal::Missing => i18n.tr("contingents-no-gone"),
        Refusal::OnFront => i18n.tr("contingents-no-front"),
        Refusal::Moving => i18n.tr("contingents-no-moving"),
        Refusal::Apart => i18n.tr("contingents-no-apart"),
        Refusal::TooSmall => i18n.tr("contingents-no-small"),
        Refusal::TooMany => i18n.tr_args("contingents-no-many", &most),
    }
}

/// The orders over what is marked, and under them what they come to; with nothing marked, the
/// total and what marking is for.
pub fn foot(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let Some(v) = cx.snap.army.as_deref() else {
        return;
    };
    let Some(cc) = &v.contingents else {
        return;
    };
    keep(&mut cx.orders.contingents, v);
    let area = ui.max_rect();
    bf_ui_kit::paint_rule(ui, area, area.top());
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(space::SM);
    let st = &mut cx.orders.contingents;
    if st.naming.is_some() {
        name_field(ui, i18n, cx.tag, st, cx.commands);
        return;
    }
    let ids: Vec<u32> = st.marked.iter().copied().collect();
    let chosen = |d: &&DivisionRow| st.marked.contains(&d.id);
    let line = Vec2::new(ui.available_width(), control::HEIGHT_SM);
    if ids.is_empty() {
        let men: u64 = v.divisions.iter().map(|d| d.men).sum();
        let args = [
            ("n", Arg::Num(v.divisions.len() as f64)),
            ("men", arg(i18n.int(men as i64))),
        ];
        let (rect, response) = ui.allocate_exact_size(line, Sense::hover());
        let text = i18n.tr_args("contingents-total", &args);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
        let look = (sans_semibold(size::BODY), ink(ui).text);
        let at = rect.left_center() + Vec2::new(space::SM, 0.0);
        put_line(ui, &text, look, at, Align::Min, rect.width() - space::SM);
        ui.add_space(space::XS);
        told(ui, &i18n.tr("contingents-hint"), None);
        return;
    }
    // The largest takes the others in; of equals, the oldest.
    let largest = (cc.list.iter())
        .filter(|c| st.marked.contains(&c.id))
        .max_by_key(|c| (c.elements(), std::cmp::Reverse(c.id)))
        .map_or(ids[0], |c| c.id);
    let merge = cc.check_merge(&ids, largest);
    let men: u64 = v.divisions.iter().filter(chosen).map(|d| d.men).sum();
    let mut clear = false;
    ui.allocate_ui(line, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            fn small(b: Button<'_>) -> Button<'_> {
                b.size(ButtonSize::Small)
            }
            let b = small(Button::secondary(&i18n.tr("contingents-merge")))
                .enabled(merge.is_ok())
                .show(ui)
                .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("contingents-merge-tip")));
            if merge.is_ok() && (b.clicked() || keys::single(ui, "contingents.merge", 'J', b.rect))
            {
                cx.commands.push(GameCommand::MergeContingents {
                    tag: cx.tag.to_owned(),
                    contingents: ids.clone(),
                    into: largest,
                });
                st.marked = BTreeSet::from([largest]);
            }
            for parts in PARTS {
                let n = [("parts", Arg::Num(f64::from(parts)))];
                let key = if parts == PARTS[0] {
                    "contingents-split"
                } else {
                    "contingents-split-short"
                };
                let can = cc.check_split(&ids, parts);
                let tip = i18n.tr_args(
                    "contingents-split-tip",
                    &[
                        ("n", Arg::Num(ids.len() as f64)),
                        ("parts", Arg::Num(f64::from(parts))),
                        ("men", arg(i18n.int(men as i64 / i64::from(parts)))),
                    ],
                );
                let why = can.err().map(|r| refused(i18n, r)).unwrap_or_default();
                let b = small(Button::secondary(&i18n.tr_args(key, &n)))
                    .enabled(can.is_ok())
                    .show(ui)
                    .on_hover_text(bf_ui_kit::tooltip_text(&tip))
                    .on_disabled_hover_text(bf_ui_kit::tooltip_text(&why));
                let id = format!("contingents.split.{parts}");
                if can.is_ok()
                    && (b.clicked() || keys::item(ui, 'S', id, &parts.to_string(), b.rect))
                {
                    cx.commands.push(GameCommand::SplitContingents {
                        tag: cx.tag.to_owned(),
                        contingents: ids.clone(),
                        parts,
                    });
                    clear = true;
                }
            }
            let one = ids.len() == 1;
            let b = small(Button::secondary(&i18n.tr("contingents-name")))
                .enabled(one)
                .show(ui)
                .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("contingents-name-tip")))
                .on_disabled_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("contingents-name-one")));
            if one && (b.clicked() || keys::single(ui, "contingents.name", 'N', b.rect)) {
                let name = contingent(v, ids[0]).and_then(|c| c.name.clone());
                st.naming = Some((ids[0], name.unwrap_or_default()));
                ui.memory_mut(|m| m.request_focus(field_id()));
            }
            let b = small(Button::ghost(&i18n.tr("contingents-clear"))).show(ui);
            clear |= b.clicked() || keys::single(ui, "contingents.clear", 'L', b.rect);
        });
    });
    if clear {
        st.marked.clear();
    }
    ui.add_space(space::XS);
    let args = [
        ("n", Arg::Num(ids.len() as f64)),
        ("men", arg(i18n.int(men as i64))),
    ];
    let mut chosen = i18n.tr_args("contingents-chosen", &args);
    if st.hidden > 0 {
        let n = [("n", Arg::Num(st.hidden as f64))];
        chosen = format!("{chosen} {}", i18n.tr_args("list-contingents-hidden", &n));
    }
    // What keeps them from any order comes before what joining needs.
    let held = cc.check_split(&ids, PARTS[0]).err();
    let held = held.filter(|r| matches!(r, Refusal::OnFront | Refusal::Moving));
    let (then, leads) = match held.map_or(merge, Err) {
        Ok(cohesion) => {
            let into = v.divisions.iter().find(|d| d.id == largest);
            let into = into.map_or_else(String::new, |d| division_name(i18n, v, d));
            let args = [("into", arg(into)), ("share", arg(share(i18n, cohesion)))];
            (i18n.tr_args("contingents-merge-said", &args), false)
        }
        Err(Refusal::Missing) => (i18n.tr("contingents-no-pair"), false),
        Err(r) => (refused(i18n, r), r == Refusal::OnFront),
    };
    let link = leads.then(|| i18n.tr("contingents-to-fronts"));
    if told(ui, &format!("{chosen}. {then}"), link.as_deref()) {
        *cx.open_routes = true;
    }
}

/// The line under the orders, cut with the whole in its tip, and a link after it; whether the link
/// was pressed.
fn told(ui: &mut Ui, text: &str, link: Option<&str>) -> bool {
    let size = Vec2::new(ui.available_width(), TOLD_H);
    let mut pressed = false;
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(Align::Center), |ui| {
        if let Some(link) = link {
            let b = bf_ui_kit::link(ui, link);
            pressed = b.clicked() || keys::single(ui, "contingents.fronts", 'R', b.rect);
        }
        let size = Vec2::new(ui.available_width(), TOLD_H);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
        let look = (sans(size::SMALL), ink(ui).text_muted);
        let at = rect.left_center() + Vec2::new(space::SM, 0.0);
        put_line(ui, text, look, at, Align::Min, rect.width() - space::MD);
        response.on_hover_text(bf_ui_kit::tooltip_text(text));
    });
    pressed
}

fn field_id() -> egui::Id {
    egui::Id::unique("contingents.name.field")
}

/// The field of the name, in the place of the orders: Enter or the button saves it, Escape leaves
/// it as it was.
fn name_field(
    ui: &mut Ui,
    i18n: &I18n,
    tag: &str,
    st: &mut ContingentsUi,
    commands: &mut Vec<GameCommand>,
) {
    let Some((id, text)) = &mut st.naming else {
        return;
    };
    // Escape belongs to the field: it does not reach Back.
    let mut close = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let mut save = false;
    let line = Vec2::new(ui.available_width(), control::HEIGHT_SM);
    ui.allocate_ui(line, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            let wide = (ui.available_width() - 220.0).clamp(120.0, 320.0);
            let field = egui::TextEdit::singleline(text)
                .id(field_id())
                .font(sans_medium(size::BODY))
                .text_color(ink(ui).text)
                .hint_text(i18n.tr("contingents-name-field"))
                .char_limit(NAME_CHARS)
                .event_filter(egui::EventFilter {
                    horizontal_arrows: true,
                    escape: true,
                    ..Default::default()
                });
            let field = ui.add_sized([wide, control::HEIGHT_SM], field);
            save = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let b = Button::primary(&i18n.tr("contingents-name-save"))
                .size(ButtonSize::Small)
                .show(ui);
            save |= b.clicked() || keys::single(ui, "contingents.name.save", 'Y', b.rect);
            let b = Button::ghost(&i18n.tr("contingents-name-cancel"))
                .size(ButtonSize::Small)
                .show(ui);
            close |= b.clicked() || keys::single(ui, "contingents.name.cancel", 'N', b.rect);
        });
    });
    ui.add_space(space::XS);
    let most = [("most", Arg::Num(NAME_CHARS as f64))];
    told(ui, &i18n.tr_args("contingents-name-help", &most), None);
    if save {
        let name = text.trim();
        commands.push(GameCommand::NameContingent {
            tag: tag.to_owned(),
            contingent: *id,
            name: (!name.is_empty()).then(|| name.to_owned()),
        });
    }
    if save || close {
        ui.memory_mut(|m| m.surrender_focus(field_id()));
        st.naming = None;
    }
}
