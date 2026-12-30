//! The queue of public works in the Works tab: works alike that follow one another are one line,
//! moved and taken out together, and it opens on them one by one. Hundreds of works are a few
//! lines, 25 to a page, found by name, by state and by building.

use std::collections::{BTreeMap, BTreeSet};

use bf_i18n::{Arg, I18n};
use bf_sim::econ::levers::WorkKey;
use bf_sim::game::GameCommand;
use bf_ui_kit::list::folded;
use bf_ui_kit::tokens::{size, space};
use bf_ui_kit::{Button, ButtonSize, ink};
use egui::{Align, Layout, Rect, Sense, Ui, pos2, vec2};
use laplace_schelling::calendar::Date;

use super::build_lens::{choice, hint, month, name_of};
use super::government::TabContext;
use super::list_tools;
use super::works::{
    BAR, Columns, ROW, aside, cell, dated, name_cell, progress_bar, share, state_name,
};
use crate::keys;
use crate::text::money;
use crate::works_view::{WorkRow, WorksView};
use crate::world::World;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// The n-th run of works of a building (kind) in a region.
type Run = (u32, u16, usize);

/// Digits of a field that asks for how many, or for a place.
const DIGITS: f32 = 64.0;
/// Room of the "× 424" after the name.
const TIMES: f32 = 52.0;

/// What the queue keeps between frames.
#[derive(Clone, Debug, Default)]
pub struct QueueUi {
    search: String,
    state: Option<u16>,
    kind: Option<u16>,
    page: usize,
    /// The line open on its works one by one, and their page.
    open: Option<Run>,
    inside: usize,
    /// How many of the line open to move, and to what place.
    some: String,
    to: String,
    /// The line being taken out, and how many of its works.
    cancel: Option<(Run, String)>,
}

/// Works alike that follow one another.
struct Group<'a> {
    run: Run,
    /// Place of the first, from zero.
    from: usize,
    rows: &'a [&'a WorkRow],
}

impl Group<'_> {
    fn n(&self) -> usize {
        self.rows.len()
    }
}

fn groups<'a>(rows: &'a [&'a WorkRow]) -> Vec<Group<'a>> {
    let mut seen = BTreeMap::<(u32, u16), usize>::new();
    let mut from = 0;
    let alike =
        |a: &&WorkRow, b: &&WorkRow| (a.key.region, a.key.kind) == (b.key.region, b.key.kind);
    rows.chunk_by(alike)
        .map(|rows| {
            let key = rows[0].key;
            let nth = seen.entry((key.region, key.kind)).or_default();
            let group = Group {
                run: (key.region, key.kind, *nth),
                from,
                rows,
            };
            *nth += 1;
            from += rows.len();
            group
        })
        .collect()
}

/// The first `n` works from `from`, put before the place `to` of those left without them.
fn moved(keys: &[WorkKey], from: usize, n: usize, to: usize) -> Vec<WorkKey> {
    let mut all = keys.to_vec();
    let taken: Vec<WorkKey> = all.drain(from..from + n).collect();
    let to = to.min(all.len());
    all.splice(to..to, taken);
    all
}

/// What taking the last `n` works of a line out of the queue does.
struct Leaving {
    keys: Vec<WorkKey>,
    /// Of works with the same key the simulation takes the last of the queue: some of those that
    /// leave stand after this line.
    elsewhere: bool,
    /// Construction points delivered to those that leave, and what they cost at today's price.
    points: f64,
    cost: f64,
}

fn leaving(rows: &[&WorkRow], g: &Group<'_>, n: usize) -> Leaving {
    let mut out = Leaving {
        keys: g.rows.iter().rev().take(n).map(|r| r.key).collect(),
        elsewhere: false,
        points: 0.0,
        cost: 0.0,
    };
    let mut gone = BTreeSet::new();
    for key in &out.keys {
        let last = (0..rows.len()).rfind(|i| rows[*i].key == *key && !gone.contains(i));
        let Some(i) = last else {
            continue;
        };
        gone.insert(i);
        out.elsewhere |= i >= g.from + g.n();
        let (done, all) = rows[i].points;
        out.points += done;
        if all > done {
            out.cost += done * rows[i].cost_left / (all - done);
        }
    }
    out
}

/// "set. 1927 – nov. 1931": when the first and the last of a line are ready.
fn dates(i18n: &I18n, today: Date, rows: &[&WorkRow]) -> String {
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return String::new();
    };
    if first.stopped {
        return i18n.tr("works-stopped-occupied");
    }
    if rows.len() == 1 || first.weeks.is_none() {
        return dated(i18n, today, first.weeks);
    }
    let short = |w: Option<i64>| match w {
        Some(w) => month(i18n, today, w),
        None => i18n.tr("works-ready-far"),
    };
    let (a, b) = (short(first.weeks), short(last.weeks));
    if a == b { a } else { format!("{a} – {b}") }
}

/// When the last of the works is ready; `None` with none that has a date to come to.
pub(super) fn ends(i18n: &I18n, today: Date, view: &WorksView) -> Option<String> {
    let mut going = view.rows.iter().filter(|r| !r.stopped).peekable();
    going.peek()?;
    let last = going.try_fold(0, |last, r| r.weeks.map(|w| last.max(w)));
    Some(dated(i18n, today, last))
}

fn ready_tip(i18n: &I18n, r: &WorkRow) -> String {
    let cost = ("cost", arg(money(i18n, r.cost_left)));
    match r.weeks {
        Some(weeks) => {
            let weeks = ("weeks", Arg::Num(weeks as f64));
            let full = ("full", Arg::Num(r.weeks_full as f64));
            i18n.tr_args("works-ready-tip", &[weeks, full, cost])
        }
        None if r.stopped => i18n.tr_args("works-stopped-tip", &[cost]),
        None => i18n.tr_args("works-ready-far-tip", &[cost]),
    }
}

fn work_name(i18n: &I18n, world: Option<&World>, r: &WorkRow) -> String {
    super::monuments::work_name(i18n, world, &r.building, r.state)
}

fn small(ui: &mut Ui, label: &str) -> egui::Response {
    Button::secondary(label).size(ButtonSize::Small).show(ui)
}

fn number(text: &str) -> Option<usize> {
    text.trim().parse::<usize>().ok().filter(|n| *n > 0)
}

/// The search and the two filters over a long queue, and the lines they leave.
fn tools<'g, 'a>(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    st: &mut QueueUi,
    all: &'g [Group<'a>],
) -> Vec<&'g Group<'a>> {
    let mut states: Vec<(Option<u16>, String)> = (all.iter().map(|g| g.rows[0].state))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|s| (Some(s), state_name(i18n, world, s)))
        .collect();
    let mut kinds: Vec<(Option<u16>, String)> = (all.iter())
        .map(|g| (g.run.1, &g.rows[0].building))
        .collect::<BTreeMap<_, _>>()
        .into_iter()
        .map(|(k, b)| (Some(k), i18n.tr(&format!("building-{b}"))))
        .collect();
    // What was asked for left the queue: the whole of it again.
    if !states.iter().any(|(s, _)| *s == st.state) {
        st.state = None;
    }
    if !kinds.iter().any(|(k, _)| *k == st.kind) {
        st.kind = None;
    }
    let narrowed = |st: &QueueUi| !st.search.is_empty() || st.state.is_some() || st.kind.is_some();
    if all.len() <= bf_ui_kit::list::LONG && !narrowed(st) {
        return all.iter().collect();
    }
    states.sort_by(|a, b| a.1.cmp(&b.1));
    states.insert(0, (None, i18n.tr("build-queue-state-all")));
    kinds.sort_by(|a, b| a.1.cmp(&b.1));
    kinds.insert(0, (None, i18n.tr("works-queue-any-kind")));
    let before = (st.search.clone(), st.state, st.kind);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::SM;
        let field = bf_ui_kit::text_field(ui, &mut st.search, 220.0);
        hint(ui, &field, &st.search, &i18n.tr("build-search-queue"));
        if keys::single(ui, "works.queue.search", 'H', field.rect) {
            field.request_focus();
        }
        let label = name_of(&states, st.state);
        if let Some(s) = choice(
            ui,
            ("works-state", 'E'),
            &label,
            "",
            180.0,
            st.state,
            &states,
        ) {
            st.state = s;
        }
        let label = name_of(&kinds, st.kind);
        if let Some(k) = choice(ui, ("works-kind", 'B'), &label, "", 180.0, st.kind, &kinds) {
            st.kind = k;
        }
        if narrowed(st) {
            let b = Button::ghost(&i18n.tr("list-tools-clear"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::single(ui, "works.queue.clear", 'X', b.rect) {
                st.search.clear();
                st.state = None;
                st.kind = None;
            }
        }
    });
    if before != (st.search.clone(), st.state, st.kind) {
        st.page = 0;
        st.cancel = None;
    }
    let needle = folded(st.search.trim());
    let shown: Vec<&Group<'_>> = (all.iter())
        .filter(|g| st.state.is_none_or(|s| g.rows[0].state == s))
        .filter(|g| st.kind.is_none_or(|k| g.run.1 == k))
        .filter(|g| {
            let r = g.rows[0];
            needle.is_empty()
                || folded(&work_name(i18n, world, r)).contains(&needle)
                || folded(&state_name(i18n, world, r.state)).contains(&needle)
        })
        .collect();
    if narrowed(st) {
        let works = |all: &mut dyn Iterator<Item = usize>| all.sum::<usize>();
        let n = works(&mut shown.iter().map(|g| g.n()));
        let total = works(&mut all.iter().map(Group::n));
        bf_ui_kit::small(ui, &list_tools::count(i18n, n, total));
    }
    shown
}

/// What the player did with a line.
enum Act {
    /// Puts so many of its works, from the first, at a place of the queue without them.
    Move {
        group: usize,
        n: usize,
        to: usize,
    },
    Cancel {
        group: usize,
        n: usize,
    },
}

/// The queue in the order shown (`rows`); the order that comes of what the player did, if any.
pub(super) fn show(
    ui: &mut Ui,
    cx: &mut TabContext<'_>,
    rows: &[&WorkRow],
    ordered: bool,
    width: f32,
) -> Option<Vec<WorkKey>> {
    let i18n = cx.i18n;
    let world = cx.world;
    if rows.is_empty() {
        cx.works.queue = QueueUi::default();
        bf_ui_kit::muted(ui, &i18n.tr("works-none"));
        return None;
    }
    let st = &mut cx.works.queue;
    let all = groups(rows);
    let there = |run: &Run| all.iter().any(|g| g.run == *run);
    st.open = st.open.filter(there);
    if st.cancel.as_ref().is_some_and(|(run, _)| !there(run)) {
        st.cancel = None;
    }
    let shown = tools(ui, i18n, world, st, &all);
    if shown.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("build-queue-none-found"));
        return None;
    }

    let cols = Columns::of_queue(ui, width, rows.len());
    let page_before = st.page;
    let page = list_tools::pages(ui, i18n, "works", shown.len(), &mut st.page);
    let list_top = ui.cursor().top();
    head(ui, i18n, &cols, width);
    let mut act: Option<Act> = None;
    for (i, g) in shown[page].iter().enumerate() {
        let place = all.partition_point(|o| o.from < g.from);
        let line = Line {
            i18n,
            world,
            today: cx.snap.date,
            cols: &cols,
            width,
            rows,
            all: &all,
            ordered,
        };
        if let Some(a) = line.show(ui, st, g, place, i % 2 == 0) {
            act = Some(a);
        }
    }
    if list_tools::pages_below(ui, i18n, "works", shown.len(), &mut st.page) {
        let top = Rect::from_min_size(pos2(ui.min_rect().left(), list_top), vec2(1.0, 1.0));
        ui.scroll_to_rect(top, Some(Align::Min));
    }
    let keys_now: Vec<WorkKey> = rows.iter().map(|r| r.key).collect();
    let order = match act {
        None => None,
        Some(Act::Move { group, n, to }) => {
            let g = &all[group];
            // It stands elsewhere now, maybe joined to another line; the page goes with it.
            st.open = None;
            st.cancel = None;
            let order = moved(&keys_now, g.from, n, to);
            if shown.len() == all.len() {
                let first = to.min(rows.len() - n);
                st.page = page_with(&order, first);
            }
            Some(order)
        }
        Some(Act::Cancel { group, n }) => {
            let g = &all[group];
            let out = leaving(rows, g, n);
            for work in &out.keys {
                cx.commands.push(GameCommand::CancelWork {
                    tag: cx.tag.to_owned(),
                    work: *work,
                });
            }
            st.cancel = None;
            // The simulation takes the last of those alike: an order the player set puts the
            // place of this line, and not theirs, to an end.
            (out.elsewhere && ordered).then(|| {
                let mut order = keys_now;
                order.drain(g.from + g.n() - n..g.from + g.n());
                order
            })
        }
    };
    if st.page != page_before {
        st.cancel = None;
        ui.ctx().request_repaint();
    }
    order
}

/// The page that shows the work at `place` once the queue has the `order`.
fn page_with(order: &[WorkKey], place: usize) -> usize {
    let same = |a: &WorkKey, b: &WorkKey| (a.region, a.kind) == (b.region, b.kind);
    let lines = order[..=place.min(order.len() - 1)].chunk_by(same).count();
    list_tools::page_of(lines - 1)
}

fn head(ui: &mut Ui, i18n: &I18n, cols: &Columns, width: f32) {
    let (head, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let muted = ink(ui).text_muted;
    let mut x = head.left() + cols.num;
    for (key, w) in [
        ("works-col-building", cols.building),
        ("works-col-state", cols.state),
        ("works-col-progress", cols.progress),
        ("works-col-ready", cols.ready),
    ] {
        name_cell(ui, head.top(), x, w, &i18n.tr(key), muted);
        x += w;
    }
}

/// What a line is drawn from.
struct Line<'a> {
    i18n: &'a I18n,
    world: Option<&'a World>,
    today: Date,
    cols: &'a Columns,
    width: f32,
    rows: &'a [&'a WorkRow],
    all: &'a [Group<'a>],
    ordered: bool,
}

impl Line<'_> {
    /// Draws the line of `g`, the `place`-th of the queue, and what is open under it.
    fn show(
        &self,
        ui: &mut Ui,
        st: &mut QueueUi,
        g: &Group<'_>,
        place: usize,
        band: bool,
    ) -> Option<Act> {
        let (i18n, cols) = (self.i18n, self.cols);
        let first = g.rows[0];
        let n = g.n();
        let sense = if n > 1 {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (line, row) = ui.allocate_exact_size(vec2(self.width, ROW), sense);
        if band {
            bf_ui_kit::band(ui, line);
        }
        let mut name = work_name(i18n, self.world, first);
        if first.fixed {
            name = i18n.tr_args("works-fixed", &[("building", arg(name))]);
        }
        let state = state_name(i18n, self.world, first.state);
        let (top, tint) = (line.top(), ink(ui).text);
        let mut x = line.left();
        let number = (g.from + 1).to_string();
        let muted = ink(ui).text_muted;
        cell(ui, top, x, cols.num - space::SM, &number, muted, true);
        x += cols.num;
        let mut room = cols.building - space::SM;
        let open = st.open == Some(g.run);
        if n > 1 {
            const ARROW: f32 = 14.0;
            super::defence_table::arrow(ui, pos2(x + 4.0, line.center().y), open);
            let times = format!("× {n}");
            let at = x + room - TIMES;
            cell(ui, top, at, TIMES, &times, tint, true);
            name_cell(ui, top, x + ARROW, room - TIMES - ARROW, &name, tint);
            room = 0.0;
        }
        if room > 0.0 {
            name_cell(ui, top, x, room, &name, tint);
        }
        x += cols.building;
        name_cell(ui, top, x, cols.state - space::SM, &state, tint);
        x += cols.state;
        self.progress(ui, line, x, first, ("works-progress", g.from));
        x += cols.progress;
        let when = dates(i18n, self.today, g.rows);
        cell(ui, top, x, cols.ready, &when, tint, false);
        let mut tip = ready_tip(i18n, first);
        if n > 1 {
            let cost: f64 = g.rows.iter().map(|r| r.cost_left).sum();
            let args = [
                ("n", Arg::Num(n as f64)),
                ("cost", arg(money(i18n, cost))),
                ("first", arg(tip)),
            ];
            tip = i18n.tr_args("works-queue-tip", &args);
        }
        self.over(ui, line, x, cols.ready, ("works-ready", g.from), &tip);
        if n > 1 {
            let label = format!("{name}, {state}, × {n}");
            row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            let id = format!("works.open.{}.{}.{}", g.run.0, g.run.1, g.run.2);
            if row.clicked() || keys::item(ui, 'O', id, &number, line) {
                st.open = (!open).then_some(g.run);
                st.inside = 0;
                st.some = "1".into();
                st.to.clear();
            }
        }
        let mut act = self.buttons(ui, st, g, place, line);
        if st.cancel.as_ref().is_some_and(|(run, _)| *run == g.run) {
            act = self.cancel(ui, st, g, place).or(act);
        }
        if st.open == Some(g.run) {
            act = self.inside(ui, st, g, place).or(act);
        }
        act
    }

    fn progress(&self, ui: &mut Ui, line: Rect, x: f32, r: &WorkRow, id: (&str, usize)) {
        let bar = Rect::from_min_size(pos2(x, line.center().y - 3.0), vec2(BAR, 6.0));
        progress_bar(ui, bar, r.progress);
        let (at, w) = (
            x + BAR + space::SM,
            self.cols.progress - BAR - 2.0 * space::SM,
        );
        let done = share(self.i18n, r.progress);
        let tint = ink(ui).text;
        cell(ui, line.top(), at, w, &done, tint, false);
        let points = |x: f64| arg(self.i18n.int(x.round() as i64));
        let args = [("done", points(r.points.0)), ("points", points(r.points.1))];
        let tip = self.i18n.tr_args("works-progress-tip", &args);
        self.over(ui, line, x, self.cols.progress, id, &tip);
    }

    /// The tip over the cell of `line` that starts at `x`.
    fn over(&self, ui: &mut Ui, line: Rect, x: f32, w: f32, id: (&str, usize), tip: &str) {
        let r = Rect::from_min_size(pos2(x, line.top()), vec2(w, ROW));
        ui.interact(r, ui.make_persistent_id(id), Sense::hover())
            .on_hover_text(bf_ui_kit::tooltip_text(tip));
    }

    /// Up, down and out, for all the works of the line.
    fn buttons(
        &self,
        ui: &mut Ui,
        st: &mut QueueUi,
        g: &Group<'_>,
        place: usize,
        line: Rect,
    ) -> Option<Act> {
        let (i18n, cols) = (self.i18n, self.cols);
        let r = line.with_min_x(line.right() - cols.buttons);
        aside(ui, r, Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            let id = |d: &str| format!("works.{d}.{place}");
            let number = (place + 1).to_string();
            let label = i18n.tr("works-cancel");
            let out = bf_ui_kit::close_button(ui, &label, &label);
            if out.clicked() || keys::item(ui, 'C', id("cancel"), &number, out.rect) {
                let now = st.cancel.take();
                st.cancel =
                    (now.is_none_or(|(run, _)| run != g.run)).then(|| (g.run, "1".to_owned()));
            }
            let last = self.all.len() - 1;
            let step = |ui: &mut Ui, sign: &str, on: bool, tip: &str| {
                Button::ghost(sign)
                    .size(ButtonSize::Small)
                    .enabled(on)
                    .show(ui)
                    .on_hover_text(i18n.tr(tip))
            };
            let (above, below) = (place > 0, place < last);
            let to_end = cols.ends && step(ui, "↓↓", below, "works-to-end").clicked();
            let down = step(ui, "↓", below, "works-down");
            let up = step(ui, "↑", above, "works-up");
            let to_top = cols.ends && step(ui, "↑↑", above, "works-to-top").clicked();
            // With Shift an arrow goes all the way: narrow windows have no other button for it.
            let far = ui.input(|input| input.modifiers.shift);
            let up = up.clicked() || keys::item(ui, 'U', id("up"), &number, up.rect);
            let down = down.clicked() || keys::item(ui, 'J', id("down"), &number, down.rect);
            let to = if above && (to_top || (up && far)) {
                0
            } else if below && (to_end || (down && far)) {
                self.rows.len() - g.n()
            } else if above && up {
                self.all[place - 1].from
            } else if below && down {
                // Past the whole of the line under it.
                g.from + self.all[place + 1].n()
            } else {
                return None;
            };
            Some(Act::Move {
                group: place,
                n: g.n(),
                to,
            })
        })
    }

    /// How many leave, and what is lost with them, before anything does.
    fn cancel(&self, ui: &mut Ui, st: &mut QueueUi, g: &Group<'_>, place: usize) -> Option<Act> {
        let i18n = self.i18n;
        let (_, typed) = st.cancel.as_mut()?;
        let mut sure = false;
        let mut keep = false;
        let mut asked = None;
        ui.indent(("works-cancel", place), |ui| {
            if g.n() > 1 {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = space::SM;
                    bf_ui_kit::body(ui, &i18n.tr("works-cancel-many"));
                    let some = [1, 10].into_iter().filter(|n| *n < g.n());
                    for n in some.chain([g.n()]) {
                        let all = [("n", arg(n.to_string()))];
                        let label = if n == g.n() {
                            i18n.tr_args("works-cancel-all", &all)
                        } else {
                            n.to_string()
                        };
                        let b = small(ui, &label);
                        let id = format!("works.cancel.n.{n}");
                        let key = if n == g.n() { "all" } else { &label };
                        if b.clicked() || keys::item(ui, 'Q', id, key, b.rect) {
                            *typed = n.to_string();
                        }
                    }
                    bf_ui_kit::text_field(ui, typed, DIGITS)
                        .on_hover_text(i18n.tr("works-cancel-type"));
                });
            }
            asked = number(typed).filter(|n| *n <= g.n());
            let Some(n) = asked else {
                let most = [("n", arg(g.n().to_string()))];
                bf_ui_kit::warn(ui, &i18n.tr_args("works-cancel-range", &most));
                keep = self.keep(ui);
                return;
            };
            let out = leaving(self.rows, g, n);
            // Under one point the number would say nothing is lost.
            if out.points > 0.0 {
                let args = [
                    ("points", arg(i18n.int(out.points.ceil() as i64))),
                    ("cost", arg(money(i18n, out.cost))),
                ];
                bf_ui_kit::warn(ui, &i18n.tr_args("works-cancel-lost", &args));
            } else {
                bf_ui_kit::small(ui, &i18n.tr("works-cancel-free"));
            }
            if out.elsewhere && !self.ordered {
                bf_ui_kit::small(ui, &i18n.tr("works-cancel-elsewhere"));
            }
            ui.horizontal(|ui| {
                let label = i18n.tr_args("works-cancel-yes", &[("n", Arg::Num(n as f64))]);
                let yes = Button::danger(&label).size(ButtonSize::Small).show(ui);
                sure = yes.clicked() || keys::single(ui, "works.cancel.yes", 'Y', yes.rect);
                keep = self.keep(ui);
            });
        });
        if keep {
            st.cancel = None;
            return None;
        }
        asked
            .filter(|_| sure)
            .map(|n| Act::Cancel { group: place, n })
    }

    fn keep(&self, ui: &mut Ui) -> bool {
        let no = Button::ghost(&self.i18n.tr("works-keep"))
            .size(ButtonSize::Small)
            .show(ui);
        no.clicked() || keys::single(ui, "works.cancel.no", 'N', no.rect)
    }

    /// The works of the line one by one, and a part of them to another place.
    fn inside(&self, ui: &mut Ui, st: &mut QueueUi, g: &Group<'_>, place: usize) -> Option<Act> {
        let (i18n, cols) = (self.i18n, self.cols);
        let mut act = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::SM;
            ui.add_space(cols.num);
            bf_ui_kit::small(ui, &i18n.tr("works-move-some"));
            bf_ui_kit::text_field(ui, &mut st.some, DIGITS);
            bf_ui_kit::small(ui, &i18n.tr("works-move-to"));
            let to = bf_ui_kit::text_field(ui, &mut st.to, DIGITS);
            let entered = to.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let asked = number(&st.some).filter(|n| *n <= g.n()).zip(number(&st.to));
            let b = Button::secondary(&i18n.tr("build-queue-move-go"))
                .size(ButtonSize::Small)
                .enabled(asked.is_some())
                .show(ui);
            let go = b.clicked() || entered || keys::single(ui, "works.move", 'G', b.rect);
            if let Some((n, to)) = asked.filter(|_| go) {
                let to = (to - 1).min(self.rows.len() - n);
                act = Some(Act::Move {
                    group: place,
                    n,
                    to,
                });
            }
        });
        let shown = list_tools::pages(ui, i18n, "works-inside", g.n(), &mut st.inside);
        for i in shown {
            let r = g.rows[i];
            let (line, _) = ui.allocate_exact_size(vec2(self.width, ROW), Sense::hover());
            let muted = ink(ui).text_muted;
            let number = (g.from + i + 1).to_string();
            let mut x = line.left() + cols.num;
            cell(ui, line.top(), x, cols.num, &number, muted, true);
            let left = [("cost", arg(money(i18n, r.cost_left)))];
            let left = i18n.tr_args("build-queue-cost", &left);
            let room = cols.names() - cols.num - 2.0 * space::MD;
            let at = x + cols.num + space::MD;
            name_cell(ui, line.top(), at, room, &left, muted);
            x += cols.names();
            self.progress(ui, line, x, r, ("works-inside-progress", g.from + i));
            x += cols.progress;
            let when = dates(i18n, self.today, &[r]);
            cell(ui, line.top(), x, cols.ready, &when, muted, false);
            let id = ("works-inside-ready", g.from + i);
            self.over(ui, line, x, cols.ready, id, &ready_tip(i18n, r));
        }
        bf_ui_kit::gap(ui, size::SMALL);
        act
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laplace_schelling::Fixed;

    fn row(region: u32, points: i64, done: f64) -> WorkRow {
        WorkRow {
            key: WorkKey {
                region,
                kind: 2,
                method: 0,
                points: Fixed::from_int(points),
            },
            building: "port".into(),
            state: region as u16,
            category: None,
            progress: done / points as f64,
            points: (done, points as f64),
            weeks: None,
            weeks_full: 0,
            cost_left: 2.0 * (points as f64 - done),
            fixed: false,
            stopped: false,
        }
    }

    #[test]
    fn works_alike_that_follow_one_another_are_one_line() {
        let all = [
            row(1, 100, 50.0),
            row(1, 120, 0.0),
            row(2, 100, 0.0),
            row(1, 100, 10.0),
        ];
        let rows: Vec<&WorkRow> = all.iter().collect();
        let lines = groups(&rows);
        let shape: Vec<_> = lines.iter().map(|g| (g.run, g.from, g.n())).collect();
        assert_eq!(
            shape,
            [((1, 2, 0), 0, 2), ((2, 2, 0), 2, 1), ((1, 2, 1), 3, 1)]
        );
    }

    /// What is told lost is of the works the simulation takes: the last with the same key, even
    /// after another line.
    #[test]
    fn what_is_lost_is_of_the_works_that_leave() {
        let all = [
            row(1, 100, 50.0),
            row(1, 120, 0.0),
            row(2, 100, 0.0),
            row(1, 100, 10.0),
        ];
        let rows: Vec<&WorkRow> = all.iter().collect();
        let lines = groups(&rows);
        let one = leaving(&rows, &lines[0], 1);
        assert_eq!(
            (one.keys.as_slice(), one.points, one.elsewhere),
            (&[all[1].key][..], 0.0, false)
        );
        let both = leaving(&rows, &lines[0], 2);
        assert_eq!((both.points, both.cost, both.elsewhere), (10.0, 20.0, true));
    }

    #[test]
    fn a_line_moves_whole() {
        let all = [
            row(1, 100, 0.0),
            row(1, 100, 0.0),
            row(2, 100, 0.0),
            row(3, 100, 0.0),
        ];
        let keys: Vec<WorkKey> = all.iter().map(|r| r.key).collect();
        let regions = |k: Vec<WorkKey>| k.iter().map(|k| k.region).collect::<Vec<_>>();
        assert_eq!(regions(moved(&keys, 0, 2, 1)), [2, 1, 1, 3]);
        assert_eq!(regions(moved(&keys, 3, 1, 0)), [3, 1, 1, 2]);
        assert_eq!(regions(moved(&keys, 0, 2, 99)), [2, 3, 1, 1]);
    }
}
