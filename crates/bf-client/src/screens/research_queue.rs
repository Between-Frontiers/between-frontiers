//! The way to the technology the player set as the goal: what is still missing, in the order the
//! simulation researches it (`TechTree::way_to`), as one line above the tree, always there so that
//! the tree never moves. What only a nuclear programme opens is no work for the laboratories: the
//! queue stops there, says why and leads to the programme.

use bf_i18n::{Arg, I18n};
use bf_sim::research::{Stage, TechTree};
use bf_ui_kit::theme::sans_medium;
use bf_ui_kit::tokens::{color, size, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::{Popup, Ui};

use super::research::{ResearchResponse, TreeCamera, closed_by_programme};
use crate::keys::{self, id};
use crate::research_pace::{self, Step};
use crate::sim::ResearchView;

/// What is still to research for the goal.
#[derive(Clone, Debug, PartialEq)]
pub struct Queue {
    pub goal: usize,
    /// What research reaches as things stand, in order; the goal last, unless the way is blocked.
    pub steps: Vec<usize>,
    /// Only with a nuclear programme, which the country does not have.
    pub blocked: Vec<usize>,
    /// The blocked ones and what waits behind them, in order.
    pub rest: Vec<usize>,
}

impl Queue {
    /// `None` without a goal, or once it is understood.
    pub fn read(tree: &TechTree, view: &ResearchView) -> Option<Self> {
        Self::to(tree, view, usize::from(view.focus?))
    }

    /// The way to `goal`, set or not. `None` once it is understood.
    pub fn to(tree: &TechTree, view: &ResearchView, goal: usize) -> Option<Self> {
        if *view.stages.get(goal)? != Stage::Unknown {
            return None;
        }
        let mut q = Self {
            goal,
            steps: Vec::new(),
            blocked: Vec::new(),
            rest: Vec::new(),
        };
        // Each comes after what it requires, so what holds it back is already sorted.
        for t in tree.way_to(&view.stages, goal) {
            let waits = |r: &u16| q.rest.contains(&usize::from(*r));
            if closed_by_programme(tree, view, t) {
                q.blocked.push(t);
                q.rest.push(t);
            } else if tree.techs[t].requires.iter().any(waits) {
                q.rest.push(t);
            } else {
                q.steps.push(t);
            }
        }
        Some(q)
    }

    pub fn holds(&self, t: usize) -> bool {
        self.steps.contains(&t) || self.rest.contains(&t)
    }

    /// What the laboratories work on this month.
    pub fn now(&self) -> Option<usize> {
        self.steps.first().copied()
    }

    /// Research alone does not reach the goal.
    pub fn stopped(&self) -> bool {
        !self.blocked.is_empty()
    }

    /// Everything still missing, whatever holds it back, in the order of its numbers.
    pub fn all(&self) -> impl Iterator<Item = usize> + '_ {
        self.steps.iter().chain(&self.rest).copied()
    }

    /// The months of the steps research reaches.
    pub fn plan(&self, tree: &TechTree, view: &ResearchView) -> Vec<Step> {
        let points = f64::from(view.points);
        research_pace::plan(
            tree,
            &view.costs,
            &view.progress,
            points,
            view.date,
            &self.steps,
        )
    }
}

/// The goal a click put aside, offered back until the month turns.
pub(super) struct Swapped {
    from: u16,
    /// `None` where the goal was let go.
    to: Option<u16>,
    month: (i32, u8),
    /// The simulation has the new one: from now on another goal ends the offer.
    applied: bool,
}

impl Swapped {
    /// What choosing `to` puts aside: a goal still to reach. With the folders on, letting it go
    /// hands the choice back, and the folder's own button is the way back.
    pub(super) fn by(view: &ResearchView, to: Option<u16>) -> Option<Self> {
        let from = view.focus.filter(|&f| Some(f) != to)?;
        if to.is_none() && view.folder.is_some() {
            return None;
        }
        (view.stages.get(usize::from(from)) == Some(&Stage::Unknown)).then_some(Self {
            from,
            to,
            month: (view.date.year, view.date.month),
            applied: false,
        })
    }

    fn holds(&mut self, view: &ResearchView) -> bool {
        self.applied |= view.focus == self.to;
        self.month == (view.date.year, view.date.month) && (!self.applied || view.focus == self.to)
    }
}

fn name(i18n: &I18n, tree: &TechTree, t: usize) -> String {
    i18n.tr(&format!("tech-{}", tree.techs[t].key))
}

/// How far the science of `t` is, as a percentage.
pub(super) fn done(i18n: &I18n, view: &ResearchView, t: usize) -> String {
    let done = f64::from(view.progress[t].clamp(0.0, 1.0)) * 100.0;
    super::budget::pct(i18n, done, 0)
}

/// "≈ 5 years and 8 months"; whole years from ten on.
fn span(i18n: &I18n, months: u32) -> String {
    let months = months.max(1);
    let (y, m) = (months / 12, months % 12);
    let n = |v: u32| Arg::Num(f64::from(v));
    if y >= 10 {
        let y = (months + 6) / 12;
        i18n.tr_args("research-span-years", &[("y", n(y))])
    } else if y == 0 {
        i18n.tr_args("research-span-months", &[("m", n(m))])
    } else if m == 0 {
        i18n.tr_args("research-span-years", &[("y", n(y))])
    } else {
        i18n.tr_args("research-span", &[("y", n(y)), ("m", n(m))])
    }
}

/// Past this many months the line tells the year of arrival, not the time.
const FAR_OFF: u32 = 10 * 12;

/// The points of a step as every text writes them.
fn whole(points: f64) -> i64 {
    points.round() as i64
}

/// The points of a plan: the sum of its steps as written, so that the list and its total agree.
fn total(plan: &[Step]) -> i64 {
    plan.iter().map(|s| whole(s.points)).sum()
}

/// The head of the line.
fn head(
    i18n: &I18n,
    tree: &TechTree,
    view: &ResearchView,
    q: &Queue,
    plan: &[Step],
    count: bool,
) -> String {
    let goal = Arg::String(name(i18n, tree, q.goal));
    let mut text = i18n.tr_args("research-queue-goal", &[("goal", goal)]);
    let mut add = |part: String| {
        text.push_str(" · ");
        text.push_str(&part);
    };
    let Some(last) = q.steps.last() else {
        add(i18n.tr("research-queue-stopped"));
        return text;
    };
    if count {
        let n = Arg::Num(q.steps.len() as f64);
        add(i18n.tr_args("research-queue-count", &[("n", n)]));
    }
    match plan.last().filter(|s| s.tech == *last).map(|s| s.until) {
        Some(m) if q.stopped() => {
            let year = research_pace::year_after(view.date, m).to_string();
            add(i18n.tr_args("research-queue-until", &[("year", Arg::String(year))]));
        }
        Some(m) if m > FAR_OFF => {
            let year = research_pace::year_after(view.date, m).to_string();
            add(i18n.tr_args("research-queue-by", &[("year", Arg::String(year))]));
        }
        Some(m) => add(span(i18n, m)),
        None if view.points > 0.0 => add(i18n.tr("research-span-century")),
        None => {}
    }
    text
}

/// The sum behind the time: each step with its points and months, how many points a month go to new
/// science, what makes a step dearer, and the order.
fn sums(i18n: &I18n, tree: &TechTree, view: &ResearchView, q: &Queue, plan: &[Step]) -> String {
    let points = |p: i64| Arg::String(i18n.int(p));
    let mut lines: Vec<String> = Vec::new();
    for (k, s) in plan.iter().enumerate() {
        lines.push(i18n.tr_args(
            "research-queue-step",
            &[
                ("n", Arg::String((k + 1).to_string())),
                ("name", Arg::String(name(i18n, tree, s.tech))),
                ("points", points(whole(s.points))),
                ("span", Arg::String(span(i18n, s.months))),
            ],
        ));
    }
    if let [_, .., last] = plan {
        lines.push(i18n.tr_args(
            "research-queue-sum",
            &[
                ("points", points(total(plan))),
                ("span", Arg::String(span(i18n, last.until))),
            ],
        ));
    }
    if !plan.is_empty() {
        let all = f64::from(view.points);
        let said = |p: f64| Arg::String(i18n.decimal(p, 1));
        lines.push(i18n.tr_args(
            "research-queue-pace",
            &[
                ("science", said(all * research_pace::SCIENCE_SHARE)),
                ("points", said(all)),
            ],
        ));
    }
    let early: Vec<String> = plan
        .iter()
        .filter_map(|s| {
            let name = Arg::String(name(i18n, tree, s.tech));
            let year = Arg::String(s.early?.to_string());
            Some(i18n.tr_args(
                "research-queue-early-one",
                &[("name", name), ("year", year)],
            ))
        })
        .collect();
    if !early.is_empty() {
        let list = Arg::String(early.join(", "));
        lines.push(i18n.tr_args("research-queue-early", &[("list", list)]));
    }
    lines.push(i18n.tr("research-queue-rule"));
    if q.stopped() {
        lines.push(i18n.tr("research-queue-rule-stopped"));
    }
    lines.join("\n")
}

/// When the queue comes to `t` and what it takes by then, in the numbers of the line's sum. `None`
/// for one that is not on the way, or waits behind the block.
pub(super) fn turn(
    i18n: &I18n,
    tree: &TechTree,
    view: &ResearchView,
    q: &Queue,
    t: usize,
) -> Option<String> {
    let plan = q.plan(tree, view);
    let s = plan.iter().find(|s| s.tech == t)?;
    let year = |m: u32| research_pace::year_after(view.date, m);
    let (from, to) = (year(s.until - s.months), year(s.until));
    let years = if from == to {
        to.to_string()
    } else {
        format!("{from}–{to}")
    };
    Some(i18n.tr_args(
        "research-cost-turn",
        &[
            ("years", Arg::String(years)),
            ("points", Arg::String(i18n.int(whole(s.points)))),
            ("span", Arg::String(span(i18n, s.months))),
        ],
    ))
}

/// What `t` still takes, itself counted, in the numbers of the line: "4 technologies · 1,030 points
/// to reach science".
pub(super) fn takes(i18n: &I18n, tree: &TechTree, view: &ResearchView, t: usize) -> Option<String> {
    let q = Queue::to(tree, view, t)?;
    let plan = q.plan(tree, view);
    if q.steps.is_empty() {
        return None;
    }
    let n = Arg::Num(q.steps.len() as f64);
    let count = i18n.tr_args("research-queue-count", &[("n", n)]);
    if plan.len() < q.steps.len() {
        return Some(count);
    }
    let key = if q.stopped() {
        "research-points-until-block"
    } else {
        "research-points-to-science"
    };
    let points = Arg::String(i18n.int(total(&plan)));
    Some(format!(
        "{count} · {}",
        i18n.tr_args(key, &[("points", points)])
    ))
}

/// How the line says which goal was put aside.
#[derive(Clone, Copy, PartialEq)]
enum Before {
    Whole,
    /// The beginning of its name.
    Short,
    /// Only the way back, with the name in its tip.
    Tip,
}

/// How much of the line there is room for, from the whole of it down.
#[derive(Clone, Copy)]
struct Shape {
    /// Steps after the one in progress shown by name.
    next: usize,
    /// What waits behind the block is shown by name too.
    behind: bool,
    /// The step in progress says its name.
    named: bool,
    /// How many technologies the goal takes: the queue tells it too.
    count: bool,
    before: Before,
    /// The warning of the block says the whole of it.
    whole: bool,
}

/// The shapes of a line of `steps`, from the most it can say to the least.
fn shapes(steps: usize) -> Vec<Shape> {
    let full = Shape {
        next: 0,
        behind: false,
        named: true,
        count: true,
        before: Before::Whole,
        whole: true,
    };
    let last = steps.saturating_sub(1);
    let mut out = vec![Shape {
        next: last,
        behind: true,
        ..full
    }];
    out.extend((1..=last.max(1)).rev().map(|next| Shape { next, ..full }));
    let next = 1;
    let before = Before::Tip;
    out.extend([
        Shape {
            next,
            before: Before::Short,
            ..full
        },
        Shape {
            next,
            before,
            ..full
        },
        Shape {
            next,
            before,
            whole: false,
            ..full
        },
        Shape { before, ..full },
        Shape {
            before,
            whole: false,
            ..full
        },
        Shape {
            before,
            whole: false,
            count: false,
            ..full
        },
        Shape {
            before,
            whole: false,
            count: false,
            named: false,
            ..full
        },
    ]);
    out
}

/// The beginning of a long name.
fn beginning(name: &str) -> String {
    const LETTERS: usize = 14;
    if name.chars().count() <= LETTERS + 2 {
        return name.to_owned();
    }
    let start: String = name.chars().take(LETTERS).collect();
    format!("{}…", start.trim_end())
}

/// Between the way back and the way out, so that one is not hit for the other.
const APART: f32 = space::XL;

/// The line of the goal: how it stands, what is done now, what follows, and the way out of it.
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    tree: &TechTree,
    view: &ResearchView,
    queue: Option<&Queue>,
    camera: &mut TreeCamera,
    out: &mut ResearchResponse,
) {
    if !camera.swapped.as_mut().is_some_and(|s| s.holds(view)) {
        camera.swapped = None;
    }
    let height = bf_ui_kit::tokens::control::HEIGHT_SM;
    ui.horizontal(|ui| {
        ui.set_min_height(height);
        let gap = ui.spacing().item_spacing.x;
        // The way out: with the folders on, the folder's own button over the line hands it back.
        let clear =
            (view.focus.is_some() && view.folder.is_none()).then(|| i18n.tr("research-unset-goal"));
        let before = camera
            .swapped
            .as_ref()
            .map(|s| name(i18n, tree, usize::from(s.from)));
        let undo = i18n.tr("research-undo");
        let said_before = |b: Before| {
            let name = before.as_ref()?;
            let name = match b {
                Before::Whole => name.clone(),
                Before::Short => beginning(name),
                Before::Tip => return None,
            };
            Some(i18n.tr_args("research-before", &[("goal", Arg::String(name))]))
        };
        let tail = |ui: &Ui, shape: Shape| {
            let mut w = clear.as_ref().map_or(0.0, |c| wide(ui, c) + gap);
            if before.is_some() {
                w += wide(ui, &undo) + gap + APART;
                w += said_before(shape.before).map_or(0.0, |b| wide(ui, &b) + gap);
            }
            w
        };
        let room = ui.available_width();
        let shape;
        if let Some(q) = queue {
            let plan = q.plan(tree, view);
            let said = |shape: Shape| head(i18n, tree, view, q, &plan, shape.count);
            let stop = |shape: Shape| {
                i18n.tr(match (view.programmes, shape.whole) {
                    (true, true) => "research-needs-programme",
                    (true, false) => "research-needs-programme-short",
                    (false, true) => "research-programme-off",
                    (false, false) => "research-programme-off-short",
                })
            };
            let pieces = |shape: Shape| pieces(i18n, tree, view, q, shape);
            let width = |ui: &Ui, shape: Shape| {
                let arrow = wide(ui, "›") + gap;
                let p = pieces(shape);
                let chips = p.steps.iter().chain(&p.behind);
                let mut w: f32 = chips.map(|(_, l)| chip_width(ui, l) + arrow).sum();
                for left in [p.hidden, p.left].into_iter().filter(|&n| n > 0) {
                    // The mark of what opens takes as much as an arrow.
                    w += chip_width(ui, &format!("+{left}")) + 2.0 * arrow;
                }
                if q.stopped() {
                    w += wide(ui, &stop(shape)) + size::BODY + space::XS + arrow;
                }
                w + tail(ui, shape) + gap
            };
            let all_shapes = shapes(q.steps.len());
            shape = (all_shapes.iter())
                .find(|s| wide(ui, &said(**s)) + width(ui, **s) <= room)
                .or(all_shapes.last())
                .copied()
                .expect("a shape");
            let text = said(shape);
            let tip = sums(i18n, tree, view, q, &plan);
            let length = wide(ui, &text);
            let most = (room - width(ui, shape)).clamp(80.0, length.max(80.0));
            bf_ui_kit::noted(ui, &tip, |ui| {
                ui.set_max_width(most);
                bf_ui_kit::small_in(ui, &text, 1)
            });
            let p = pieces(shape);
            let mut arrow = false;
            let mut then = |ui: &mut Ui| {
                if std::mem::replace(&mut arrow, true) {
                    bf_ui_kit::small(ui, "›");
                }
            };
            for (t, label) in &p.steps {
                then(ui);
                chip(ui, tree, *t, label, camera);
            }
            // The rest is told where it belongs: before the block and behind it.
            if p.hidden > 0 {
                then(ui);
                let label = format!("+{}", p.hidden);
                whole_queue(ui, i18n, tree, view, q, &plan, &label, "all", camera);
            }
            if q.stopped() {
                then(ui);
                let list: Vec<String> = q.blocked.iter().map(|&t| name(i18n, tree, t)).collect();
                let list = [("list", Arg::String(list.join(", ")))];
                if view.programmes {
                    let link = bf_ui_kit::warn_link(ui, &stop(shape));
                    let tip = i18n.tr_args("research-queue-blocked", &list);
                    let link = link.on_hover_text(bf_ui_kit::tooltip_text(&tip));
                    if link.clicked()
                        || keys::item(ui, 'Q', "research.queue.programme".into(), "p", link.rect)
                    {
                        out.programme = true;
                    }
                } else {
                    let tip = i18n.tr_args("research-queue-blocked-off", &list);
                    bf_ui_kit::warn(ui, &stop(shape)).on_hover_text(bf_ui_kit::tooltip_text(&tip));
                }
            }
            for (t, label) in &p.behind {
                then(ui);
                chip(ui, tree, *t, label, camera);
            }
            if p.left > 0 {
                then(ui);
                let label = format!("+{}", p.left);
                whole_queue(ui, i18n, tree, view, q, &plan, &label, "rest", camera);
            }
        } else {
            shape = shapes(0)[0];
            let text = match view.focus {
                Some(t) => i18n.tr_args(
                    "research-goal-reached",
                    &[("goal", Arg::String(name(i18n, tree, usize::from(t))))],
                ),
                None => i18n.tr("research-no-goal"),
            };
            let most = room - tail(ui, shape) - gap;
            ui.scope(|ui| {
                ui.set_max_width(most);
                bf_ui_kit::small_in(ui, &text, 1);
            });
        }
        let mut let_go = false;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(label) = &clear {
                let link = bf_ui_kit::link(ui, label);
                let link = link.on_hover_text(keys::tip(ui.ctx(), label, id::RESEARCH_CLEAR_FOCUS));
                if keys::pressed(ui, id::RESEARCH_CLEAR_FOCUS, &link)
                    || keys::fired(ui.ctx(), id::RESEARCH_CLEAR_FOCUS)
                {
                    out.focus = Some(None);
                    let_go = true;
                }
            }
            if let (Some(name), Some(s)) = (&before, &camera.swapped) {
                if clear.is_some() {
                    ui.add_space(APART);
                }
                let link = bf_ui_kit::link(ui, &undo);
                let tip = [("goal", Arg::String(name.clone()))];
                let tip = i18n.tr_args("research-undo-tip", &tip);
                let link = link.on_hover_text(bf_ui_kit::tooltip_text(&tip));
                let from = s.from;
                if link.clicked() || keys::item(ui, 'Q', "research.undo".into(), "u", link.rect) {
                    out.focus = Some(Some(from));
                    camera.swapped = None;
                }
                if let Some(text) = said_before(shape.before) {
                    bf_ui_kit::small(ui, &text);
                }
            }
        });
        if let_go {
            camera.swapped = Swapped::by(view, None);
        }
    });
}

/// A step on the line: its click brings the card.
fn chip(ui: &mut Ui, tree: &TechTree, t: usize, label: &str, camera: &mut TreeCamera) {
    let chip = Button::secondary(label).size(ButtonSize::Small).show(ui);
    let key = &tree.techs[t].key;
    if chip.clicked() || keys::item(ui, 'Q', format!("research.queue.{key}"), key, chip.rect) {
        camera.bring(t);
    }
}

/// What the line shows of the way, in order: steps, how many it leaves out before the block, and
/// the same behind the block.
struct Pieces {
    steps: Vec<(usize, String)>,
    hidden: usize,
    behind: Vec<(usize, String)>,
    left: usize,
}

fn pieces(i18n: &I18n, tree: &TechTree, view: &ResearchView, q: &Queue, shape: Shape) -> Pieces {
    let now = i18n.tr("research-now");
    let shown = q.steps.len().min(1 + shape.next);
    // The goal is named at the head of the line.
    let later = |k: usize, t: usize| {
        if t == q.goal {
            format!("{} · {}", k + 1, i18n.tr("research-goal"))
        } else {
            format!("{} · {}", k + 1, name(i18n, tree, t))
        }
    };
    let steps = q.steps[..shown]
        .iter()
        .enumerate()
        .map(|(k, &t)| {
            let label = if k == 0 && (t == q.goal || !shape.named) {
                format!("{now} · {}", done(i18n, view, t))
            } else if k == 0 {
                format!("{now} · {} · {}", name(i18n, tree, t), done(i18n, view, t))
            } else {
                later(k, t)
            };
            (t, label)
        })
        .collect();
    // The goal alone behind the block is already named at the head of the line.
    let rest: &[usize] = if q.rest == [q.goal] { &[] } else { &q.rest };
    let named = if shape.behind { rest } else { &[] };
    let behind = (named.iter().enumerate())
        .map(|(k, &t)| (t, later(q.steps.len() + k, t)))
        .collect();
    Pieces {
        steps,
        hidden: q.steps.len() - shown,
        behind,
        left: rest.len() - named.len(),
    }
}

/// "+N": the whole way, open over the tree; a step brings its card to the middle.
#[allow(clippy::too_many_arguments)]
fn whole_queue(
    ui: &mut Ui,
    i18n: &I18n,
    tree: &TechTree,
    view: &ResearchView,
    q: &Queue,
    plan: &[Step],
    label: &str,
    id: &str,
    camera: &mut TreeCamera,
) {
    let b = Button::secondary(label)
        .size(ButtonSize::Small)
        .menu()
        .show(ui)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("research-queue-all")));
    if keys::item(ui, 'Q', format!("research.queue.{id}"), id, b.rect) {
        Popup::toggle_id(ui.ctx(), Popup::default_response_id(&b));
    }
    let title = |k: usize, t: usize| {
        let mut label = format!("{} · {}", k + 1, name(i18n, tree, t));
        if q.now() == Some(t) {
            let now = i18n.tr("research-now");
            label = format!("{label} · {now} · {}", done(i18n, view, t));
        } else if t == q.goal {
            label = format!("{label} · {}", i18n.tr("research-goal"));
        }
        label
    };
    // Each step with the year it ends in, and what waits behind the block without one.
    let rows: Vec<(usize, String, Option<String>)> = q
        .all()
        .enumerate()
        .map(|(k, t)| {
            let year = plan.get(k).map(|s| {
                let year = research_pace::year_after(view.date, s.until).to_string();
                i18n.tr_args("research-queue-year", &[("year", Arg::String(year))])
            });
            (t, title(k, t), year)
        })
        .collect();
    Popup::menu(&b).show(|ui| {
        let row = |(_, label, year): &(usize, String, Option<String>)| {
            wide(ui, label) + year.as_ref().map_or(0.0, |y| wide(ui, y) + space::XL)
        };
        let width = rows.iter().map(row).fold(0.0, f32::max) + 2.0 * space::MD;
        for (k, (t, label, year)) in rows.iter().enumerate() {
            if k == q.steps.len() {
                bf_ui_kit::warn(ui, &blocked_by(i18n, view));
            }
            let row = Button::ghost(label)
                .size(ButtonSize::Small)
                .align_left()
                .width(width)
                .end(year.as_deref())
                .faint(k >= q.steps.len())
                .show(ui);
            if row.clicked() {
                camera.bring(*t);
                ui.close();
            }
        }
    });
}

/// What stops the way.
pub(super) fn blocked_by(i18n: &I18n, view: &ResearchView) -> String {
    i18n.tr(if view.programmes {
        "research-needs-programme"
    } else {
        "research-programme-off"
    })
}

/// The width of `text` as a link or a small line.
fn wide(ui: &Ui, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), sans_medium(size::SMALL), color::TEXT)
        .size()
        .x
}

/// The width a small button takes for `label`, with the gap after it.
fn chip_width(ui: &Ui, label: &str) -> f32 {
    wide(ui, label) + 2.0 * space::MD + ui.spacing().item_spacing.x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The total is the sum of the points written beside the steps.
    #[test]
    fn the_total_is_the_sum_of_what_is_written() {
        let step = |points: f64| Step {
            tech: 0,
            points,
            months: 1,
            until: 1,
            early: None,
        };
        let plan = [step(10.4), step(10.4), step(10.4)];
        assert_eq!(total(&plan), 30);
    }

    /// The time is told in months, years and months, then whole years.
    #[test]
    fn the_span_reads_in_both_languages() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let i18n = I18n::load(&root.join("assets/i18n"), bf_i18n::Locale::PtBr).expect("texts");
        assert_eq!(span(&i18n, 1), "≈ 1 mês");
        assert_eq!(span(&i18n, 68), "≈ 5 anos e 8 meses");
        assert_eq!(span(&i18n, 13), "≈ 1 ano e 1 mês");
        assert_eq!(span(&i18n, 24), "≈ 2 anos");
        assert_eq!(span(&i18n, 127), "≈ 11 anos");
    }
}
