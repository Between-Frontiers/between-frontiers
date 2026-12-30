//! A power line chosen on the map, in the lens of the systems (`map::power_lines`): from one state
//! to its neighbour, what a line there would do and cost, or how the one there stands, with one way
//! to give it up. The tip of the line says what it is and how it stands; the card, when, how much,
//! to whom and at what cost. Design rules: B1 and B2 for the words, B5 for the order as a button,
//! D2 for the choice on the map, D1 for the works kept in their own tab.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::{Rect, Sense, Ui, Vec2};
use laplace_schelling::calendar::Date;

use super::works::{ready, share};
use super::works_lines::{
    also, build_button, cancel_label, costs, delivers, done, gwh, loses, say_verdict, shortages,
    volts, what,
};
use crate::keys;
use crate::lines_view::{Border, LineOffer, LineRow, LinesView, Nothing};
use crate::map::power_lines::{Target, Wires};
use crate::power_view::{MapLine, PowerView, Standing};
use crate::waiting as orders;
use crate::works_view::WorksView;
use crate::world::World;

const WIDTH: f32 = 460.0;
/// On a small screen it is narrower and takes the place of the strip of the lens, so that the map
/// keeps room beside it.
const NARROW: f32 = 1200.0;
const WIDTH_NARROW: f32 = 424.0;
/// How far from the middle of a node its ring goes.
pub const NODE: f32 = 8.0;
/// Room of the button that lets go of the choice.
const CLEAR: f32 = 80.0;

pub struct Sources<'a> {
    pub i18n: &'a I18n,
    pub world: &'a World,
    /// What the player could string; `None` for who only watches.
    pub lines: Option<&'a LinesView>,
    pub tag: Option<&'a str>,
    pub date: Date,
    /// The works of the government, to know whether a plant can be ordered.
    pub works: Option<&'a WorksView>,
    /// How many of the ends the line could have are out of the picture or under a panel, and where
    /// the others are on the screen: the card may lie over some.
    pub outside: usize,
    pub seen: Vec<egui::Pos2>,
}

#[derive(Default)]
pub struct Response {
    pub command: Option<GameCommand>,
    /// Open the works at this line.
    pub open_works: Option<Border>,
    pub open_research: bool,
    /// Open the order of a power plant in this map state.
    pub order_plant: Option<u16>,
    /// Bring every end the line could have into the picture.
    pub frame_ends: bool,
    /// Where the card lies, once its height is known.
    pub card: Option<Rect>,
}

pub fn narrow(screen: Rect) -> bool {
    screen.width() < NARROW
}

/// A click on a node or a line. The first node of the player's is where a line starts, the second
/// where it ends; false leaves the click to the map.
pub fn click(target: Target, view: &PowerView, wires: &mut Wires) -> bool {
    match (target, wires.from) {
        (Target::Line(states), _) => {
            wires.from = None;
            wires.picked = Some(states);
        }
        (Target::Node(s), Some(from)) if s == from => wires.choose_nothing(),
        (Target::Node(s), Some(from)) => {
            wires.from = None;
            wires.picked = Some([from, s]);
        }
        (Target::Node(s), None) if view.is_mine(s) => {
            wires.picked = None;
            wires.from = Some(s);
        }
        (Target::Node(_), None) => return false,
    }
    true
}

/// The end that power is to reach between the two chosen, for a line that is not up yet.
pub fn toward(view: &PowerView, lines: Option<&LinesView>, states: [usize; 2]) -> Option<usize> {
    let ([_, to], between) = ends(view, lines, states);
    (between == "→").then_some(to)
}

/// The other ends of the lines the player could string from a state, or into it.
pub fn valid(lines: Option<&LinesView>, from: usize) -> Vec<usize> {
    let ends = |o: &LineOffer| [o.from, o.to].map(|s| usize::from(s).saturating_sub(1));
    let other = |o| match ends(o) {
        [a, b] if a == from => Some(b),
        [a, b] if b == from => Some(a),
        _ => None,
    };
    lines.map_or_else(Vec::new, |l| l.all.iter().filter_map(other).collect())
}

/// A line in words, for its tip.
pub struct Words {
    /// "Saxony – Brandenburg".
    pub ends: String,
    /// "110 kV, 2 circuits".
    pub what: String,
    /// How it stands.
    pub stands: String,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn name(i18n: &I18n, world: &World, s: usize) -> String {
    (world.states.get(s)).map_or_else(|| "—".into(), |s| crate::text::state_name(i18n, &s.def))
}

/// The line the player could string between two states.
fn offered(lines: Option<&LinesView>, states: [usize; 2]) -> Option<&LineOffer> {
    let [a, b] = states.map(|s| (s + 1) as u16);
    let same = |o: &&LineOffer| [o.from, o.to] == [a, b] || [o.to, o.from] == [a, b];
    lines?.all.iter().find(same)
}

/// The two ends in the order they are named everywhere, and what stands between them: an arrow
/// where power is to go one way, a dash on a line that is up, also when a stronger one is offered.
fn ends(
    view: &PowerView,
    lines: Option<&LinesView>,
    states: [usize; 2],
) -> ([usize; 2], &'static str) {
    let line = view.line(states);
    let work = line.and_then(|l| l.work).map(|w| w.to);
    let offer = || offered(lines, states).map(|o| usize::from(o.to).saturating_sub(1));
    match (work.or_else(|| line.is_none().then(offer).flatten()), line) {
        (Some(to), _) if to == states[0] => ([states[1], to], "→"),
        (Some(_), _) | (None, None) => (states, "→"),
        (None, Some(l)) => (l.states, "–"),
    }
}

/// The heading of the card: a work on a line that is up is a reinforcement, and goes one way.
fn title(src: &Sources<'_>, view: &PowerView, states: [usize; 2]) -> ([String; 2], &'static str) {
    let called = |s: usize| name(src.i18n, src.world, s);
    let up = (view.line(states)).filter(|l| l.standing != Standing::GoingUp);
    let offer = || offered(src.lines, states).map(|o| usize::from(o.to).saturating_sub(1));
    let to = up.and_then(|l| l.work.map(|w| w.to).or_else(offer));
    if let Some(to) = to {
        let from = states[usize::from(states[0] == to)];
        let from = [("from", arg(called(from)))];
        let from = src.i18n.tr_args("line-map-reinforcement", &from);
        return ([from, called(to)], "→");
    }
    let (ends, between) = ends(view, src.lines, states);
    (ends.map(called), between)
}

/// "110 kV, 2 circuits".
fn build(i18n: &I18n, line: &MapLine) -> String {
    let class = arg(volts(&line.kv.to_string()));
    let circuits = Arg::Num(f64::from(line.circuits));
    i18n.tr_args("line-map-what", &[("class", class), ("circuits", circuits)])
}

/// Share of what the line can carry that it carried last week.
fn load(line: &MapLine) -> f64 {
    if line.capacity > 0.0 {
        line.flow / line.capacity
    } else {
        0.0
    }
}

/// How the line there stands; empty for one that is not up.
fn stands(i18n: &I18n, world: &World, line: &MapLine) -> String {
    match line.standing {
        Standing::Working => {
            let used = [
                ("flow", arg(gwh(i18n, line.flow))),
                ("capacity", arg(gwh(i18n, line.capacity))),
                ("share", arg(share(i18n, load(line)))),
            ];
            i18n.tr_args("line-map-working", &used)
        }
        Standing::Full => {
            let carried = [("flow", arg(gwh(i18n, line.flow)))];
            i18n.tr_args("line-map-full", &carried)
        }
        Standing::Fought => i18n.tr("line-map-fought"),
        Standing::Parted => {
            let owner = |s: usize| {
                let c = world.countries.get(world.states.get(s)?.owner?)?;
                Some(crate::text::country_name(i18n, c.tag()))
            };
            match line.states.map(owner) {
                [Some(a), Some(b)] if a != b => {
                    i18n.tr_args("line-map-parted", &[("a", arg(a)), ("b", arg(b))])
                }
                _ => i18n.tr("line-map-parted-ends"),
            }
        }
        Standing::GoingUp => String::new(),
    }
}

pub fn words(
    i18n: &I18n,
    world: &World,
    view: &PowerView,
    lines: Option<&LinesView>,
    line: &MapLine,
) -> Words {
    let stands = stands(i18n, world, line);
    let work = line.work.map(|w| {
        let first = line.standing == Standing::GoingUp;
        let key = match (w.asked, first) {
            (true, _) => "line-map-asked",
            (false, true) => "line-map-going-up",
            (false, false) => "line-map-stronger",
        };
        i18n.tr_args(key, &[("done", arg(done(i18n, w.done)))])
    });
    let parts: Vec<String> = (Some(stands).filter(|s| !s.is_empty()).into_iter())
        .chain(work)
        .collect();
    let ([a, b], between) = ends(view, lines, line.states);
    Words {
        ends: format!(
            "{} {between} {}",
            name(i18n, world, a),
            name(i18n, world, b)
        ),
        what: build(i18n, line),
        stands: parts.join("\n"),
    }
}

/// What a line between two states does to the systems, each by the state that names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joins {
    /// Two systems become one, of so many states.
    Two { systems: [usize; 2], states: usize },
    /// A state without a line comes into a system.
    In {
        state: usize,
        with: usize,
        states: usize,
    },
    /// Two states without a line start one.
    New,
    /// Both are in the same.
    Within(usize),
}

fn joins(view: &PowerView, [a, b]: [usize; 2]) -> Joins {
    let system = |s: usize| view.of.get(s).copied().flatten();
    let head = |i: usize| view.systems[i].head;
    let size = |i: usize| view.systems[i].states.len();
    let into = |state, i: usize| Joins::In {
        state,
        with: head(i),
        states: size(i) + 1,
    };
    match (system(a), system(b)) {
        (Some(x), Some(y)) if x == y => Joins::Within(head(x)),
        (Some(x), Some(y)) => Joins::Two {
            systems: [head(x), head(y)],
            states: size(x) + size(y),
        },
        (Some(x), None) => into(b, x),
        (None, Some(y)) => into(a, y),
        (None, None) => Joins::New,
    }
}

/// What changes once the line is up.
fn changes(i18n: &I18n, world: &World, view: &PowerView, states: [usize; 2]) -> String {
    let called = |s: usize| arg(name(i18n, world, s));
    let many = |n: usize| Arg::Num(n as f64);
    match joins(view, states) {
        Joins::Two {
            systems: [a, b],
            states,
        } => i18n.tr_args(
            "line-map-joins-two",
            &[("a", called(a)), ("b", called(b)), ("states", many(states))],
        ),
        Joins::In {
            state,
            with,
            states,
        } => i18n.tr_args(
            "line-map-joins-in",
            &[
                ("state", called(state)),
                ("system", called(with)),
                ("states", many(states)),
            ],
        ),
        Joins::New => i18n.tr("line-map-joins-new"),
        Joins::Within(head) => i18n.tr_args("line-map-joins-within", &[("system", called(head))]),
    }
}

/// Why no line can be asked for between two states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    /// This state is another country's.
    Foreign(usize),
    Apart,
    Unknown,
    /// Neither lacks power.
    Served,
    /// Nothing to spare at the other end, or the line there still has room.
    NoSpare,
}

fn refused(src: &Sources<'_>, view: &PowerView, lines: &LinesView, [a, b]: [usize; 2]) -> Refused {
    if let Some(s) = [a, b].into_iter().find(|&s| !view.is_mine(s)) {
        return Refused::Foreign(s);
    }
    let id = |s: usize| (s + 1) as u16;
    let near = |s: usize| src.world.states.get(s).map(|s| &s.def.neighbours[..]);
    if !near(a).is_some_and(|n| n.contains(&id(b))) {
        Refused::Apart
    } else if lines.nothing == Some(Nothing::Unknown) {
        Refused::Unknown
    } else if !lines.short.contains(&id(a)) && !lines.short.contains(&id(b)) {
        Refused::Served
    } else {
        Refused::NoSpare
    }
}

/// The card of the choice, at the foot of `screen`, clear of the HUD's `panels`.
pub fn panel(
    ui: &mut Ui,
    screen: Rect,
    panels: &[Rect],
    src: &Sources<'_>,
    wires: &mut Wires,
    waiting: &mut Option<Border>,
) -> Response {
    let on = super::large(ui.ctx());
    bf_ui_kit::larger(ui, on, |ui| card(ui, screen, panels, src, wires, waiting))
}

fn card(
    ui: &mut Ui,
    screen: Rect,
    panels: &[Rect],
    src: &Sources<'_>,
    wires: &mut Wires,
    waiting: &mut Option<Border>,
) -> Response {
    let mut out = Response::default();
    let i18n = src.i18n;
    let Some(view) = src.world.live_power.as_deref() else {
        return out;
    };
    if wires.from.is_none() && wires.picked.is_none() {
        return out;
    }
    let line = wires.picked.and_then(|states| view.line(states));
    // The work the player may give up, by its row in the list.
    let work = (line.filter(|l| l.mine && l.work.is_some()).zip(src.lines))
        .and_then(|(l, lines)| lines.going_up.iter().find(|r| r.border == l.border));
    // As tall as the choice asked for the last time it was drawn at this width.
    let id = egui::Id::NULL.with("bf-line-map");
    let choice = (wires.from, wires.picked);
    let measured = |width: f32| {
        let id = id.with((choice, width as u32));
        (id, ui.ctx().data(|d| d.get_temp::<f32>(id)))
    };
    let place = |width: f32, height: Option<f32>| {
        let size = Vec2::new(width, height.unwrap_or(150.0));
        if narrow(screen) {
            crate::hud::at_foot_left(screen, size, panels)
        } else {
            crate::hud::at_foot(screen, size, panels)
        }
    };
    let mut width = if super::large(ui.ctx()) {
        WIDTH * 1.17
    } else {
        WIDTH
    };
    // The two buttons of a work need the whole width, and so does what does not fit beside the
    // panels.
    if narrow(screen) && work.is_none() {
        let rect = place(WIDTH_NARROW, measured(WIDTH_NARROW).1);
        if !panels.iter().any(|p| p.intersects(rect)) {
            width = WIDTH_NARROW;
        }
    }
    let (height_id, height) = measured(width);
    let rect = place(width, height);
    out.card = height.map(|_| rect);
    keys::cover(ui, rect);
    super::frame(ui, rect, "line-map");
    ui.interact(rect, id.with("block"), Sense::click_and_drag());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(space::LG)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = space::XS;
    let top = ui.cursor().top();
    let mut clear = false;
    ui.horizontal_top(|ui| {
        // Two long names take a row each, beside the buttons.
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width() - CLEAR);
            match wires.picked {
                Some(states) => {
                    let ([a, b], between) = title(src, view, states);
                    bf_ui_kit::heading_ends(ui, [&a, &b], between);
                }
                None => {
                    bf_ui_kit::heading(ui, &i18n.tr("line-map-title"));
                }
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let label = i18n.tr("line-map-close");
            let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
            clear = b.clicked() || keys::single(ui, "line.map.clear", 'L', b.rect);
        });
    });
    match (wires.picked, wires.from) {
        (Some(states), _) => {
            let ids = states.map(|s| (s + 1) as u16);
            crate::refusals::here(ui, i18n, Some(src.world), |r| {
                matches!(r, crate::refusals::Dropped::Line { states, .. }
                    if *states == ids || [states[1], states[0]] == ids)
            });
            match work {
                Some(row) => going_up(ui, src, view, (states, row), waiting, &mut out),
                None => chosen(ui, src, view, states, &mut out),
            }
        }
        (None, Some(from)) => {
            let under = src.seen.iter().filter(|p| rect.expand(NODE).contains(**p));
            let outside = src.outside + under.count();
            pick_other(ui, src, from, (wires.valid.len(), outside), &mut out);
        }
        (None, None) => {}
    }
    let used = ui.min_rect().bottom() - top + space::LG * 2.0;
    let used = used.min(screen.height() * 0.6);
    ui.ctx().data_mut(|d| d.insert_temp(height_id, used));
    // What it covers and where it lies follow from its height.
    if height.is_none_or(|h| (h - used).abs() > 0.5) {
        ui.ctx().request_repaint();
    }
    if clear {
        wires.choose_nothing();
        *waiting = None;
    }
    out
}

/// One end is chosen: which states may be the other.
fn pick_other(
    ui: &mut Ui,
    src: &Sources<'_>,
    from: usize,
    (valid, outside): (usize, usize),
    out: &mut Response,
) {
    let i18n = src.i18n;
    let state = ("state", arg(name(i18n, src.world, from)));
    if valid == 0 {
        bf_ui_kit::body(ui, &i18n.tr_args("line-map-pick-none", &[state]));
        return;
    }
    let args = [state, ("n", Arg::Num(valid as f64))];
    bf_ui_kit::body(ui, &i18n.tr_args("line-map-pick", &args));
    bf_ui_kit::small(ui, &i18n.tr("line-map-pick-way"));
    if outside > 0 {
        let n = [("n", Arg::Num(outside as f64))];
        let link = bf_ui_kit::link(ui, &i18n.tr_args("line-map-outside", &n));
        out.frame_ends = link.clicked() || keys::single(ui, "line.map.ends", 'M', link.rect);
    }
}

/// A line of the player's going up: when, what it will carry and to whom, what it joins and what
/// giving it up costs.
fn going_up(
    ui: &mut Ui,
    src: &Sources<'_>,
    view: &PowerView,
    (states, row): ([usize; 2], &LineRow),
    waiting: &mut Option<Border>,
    out: &mut Response,
) {
    let i18n = src.i18n;
    let when = arg(ready(i18n, src.date, row.weeks));
    let of = |first, more| if row.reinforces { more } else { first };
    let how = if row.stopped {
        i18n.tr("line-map-stopped")
    } else if row.asked {
        i18n.tr_args(
            of("line-map-starts", "line-map-starts-more"),
            &[("when", when)],
        )
    } else {
        let done = arg(done(i18n, row.progress));
        let key = of("line-map-ready", "line-map-ready-more");
        i18n.tr_args(key, &[("done", done), ("when", when)])
    };
    // A work on a line in service: first how the line there stands.
    if let Some(line) = view
        .line(states)
        .filter(|l| l.standing != Standing::GoingUp)
    {
        let stands = stands(i18n, src.world, line);
        noted(ui, &build(i18n, line), |ui| bf_ui_kit::body(ui, &stands));
    }
    bf_ui_kit::body(ui, &how);
    let to = name(i18n, src.world, usize::from(row.to).saturating_sub(1));
    let brings = i18n.tr_args(
        of("line-map-will-bring", "line-map-will-bring-more"),
        &[("to", arg(to)), ("brings", arg(gwh(i18n, row.brings)))],
    );
    let tip = i18n.tr_args(
        "lines-what",
        &[
            ("class", arg(volts(&row.class))),
            ("circuits", Arg::Num(f64::from(row.circuits))),
            ("km", arg(i18n.int(row.km))),
        ],
    );
    noted(ui, &tip, |ui| bf_ui_kit::small(ui, &brings));
    bf_ui_kit::small(ui, &changes(i18n, src.world, view, states));
    if !row.public {
        noted(ui, &i18n.tr("lines-fund-tip"), |ui| {
            bf_ui_kit::small(ui, &i18n.tr("line-map-fund"))
        });
        works_link(ui, i18n, row.border, out);
        return;
    }
    give_up(ui, src, row, waiting, out);
}

/// The foot of the card of a work of the government's: what giving it up costs, and in one row the
/// button for it and the way to the works. The second click falls where the first did.
fn give_up(
    ui: &mut Ui,
    src: &Sources<'_>,
    row: &LineRow,
    waiting: &mut Option<Border>,
    out: &mut Response,
) {
    let i18n = src.i18n;
    let asked = *waiting == Some(row.border);
    let lost = loses(i18n, row.paid);
    // The ink of alarm waits for the first click.
    if asked && row.paid > 0.0 {
        bf_ui_kit::warn(ui, &lost);
    } else {
        bf_ui_kit::small(ui, &lost);
    }
    ui.horizontal(|ui| {
        if let Some(tag) = src.tag {
            let label = match asked {
                true => i18n.tr("lines-cancel-sure"),
                false => cancel_label(i18n, row),
            };
            let b = if asked && row.paid > 0.0 {
                Button::danger(&label)
            } else {
                Button::secondary(&label)
            };
            let b = b.size(ButtonSize::Small).show(ui);
            let (id, key) = match asked {
                true => ("line.map.cancel.yes", 'Y'),
                false => ("line.map.cancel", 'X'),
            };
            let pressed = b.clicked() || keys::single(ui, id, key, b.rect);
            if asked {
                let no = Button::ghost(&i18n.tr("works-keep"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if pressed {
                    out.command = Some(GameCommand::CancelLine {
                        tag: tag.to_owned(),
                        a: row.border.0,
                        b: row.border.1,
                    });
                }
                if pressed || no.clicked() || keys::single(ui, "line.map.cancel.no", 'N', no.rect) {
                    *waiting = None;
                }
            } else if pressed {
                *waiting = Some(row.border);
            }
        }
        works_link(ui, i18n, row.border, out);
    });
}

fn chosen(
    ui: &mut Ui,
    src: &Sources<'_>,
    view: &PowerView,
    states: [usize; 2],
    out: &mut Response,
) {
    let i18n = src.i18n;
    let line = view.line(states);
    if let Some(line) = line {
        let how = match line.standing {
            Standing::GoingUp => i18n.tr("line-map-theirs"),
            _ => stands(i18n, src.world, line),
        };
        noted(ui, &build(i18n, line), |ui| bf_ui_kit::body(ui, &how));
        if let Some(s) = view.system_of(states[0]).filter(|_| line.standing.serves()) {
            let args = [
                ("system", arg(name(i18n, src.world, s.head))),
                ("states", Arg::Num(s.states.len() as f64)),
                ("met", arg(share(i18n, s.used.met))),
            ];
            bf_ui_kit::small(ui, &i18n.tr_args("line-map-system", &args));
        }
    }
    let (Some(lines), Some(tag)) = (src.lines, src.tag) else {
        return;
    };
    if let Some(offer) = offered(src.lines, states) {
        if line.is_some() {
            bf_ui_kit::gap(ui, space::XS);
        }
        // The small card has room for what decides, and the rest goes to a tip.
        if narrow(ui.ctx().content_rect()) {
            preview_short(ui, src, view, offer, tag, out);
        } else {
            preview(ui, src, view, offer, tag, out);
        }
        return;
    }
    // A line that needs nothing more says how it stands, and only that.
    let why = refused(src, view, lines, states);
    let text = match why {
        Refused::Foreign(_) | Refused::Apart if line.is_some() => return,
        Refused::Foreign(s) => {
            let state = [("state", arg(name(i18n, src.world, s)))];
            i18n.tr_args("line-map-foreign", &state)
        }
        Refused::Apart => i18n.tr("line-map-apart"),
        Refused::Served if line.is_some() => i18n.tr("line-map-served-line"),
        Refused::Served => i18n.tr("line-map-served"),
        Refused::NoSpare if line.is_some() => i18n.tr("line-map-room"),
        Refused::NoSpare => i18n.tr("line-map-spare"),
        Refused::Unknown => {
            let tech = arg(i18n.tr(&format!("tech-{}", lines.tech)));
            let link = bf_ui_kit::link(ui, &i18n.tr_args("lines-none-tech", &[("tech", tech)]));
            out.open_research = link.clicked() || keys::single(ui, "line.map.tech", 'T', link.rect);
            return;
        }
    };
    if line.is_some() {
        bf_ui_kit::small(ui, &text);
    } else {
        bf_ui_kit::body(ui, &text);
    }
}

fn works_link(ui: &mut Ui, i18n: &I18n, border: Border, out: &mut Response) {
    let link = bf_ui_kit::link(ui, &i18n.tr("line-map-works"));
    if link.clicked() || keys::single(ui, "line.map.works", 'O', link.rect) {
        out.open_works = Some(border);
    }
}

/// What changes when the line is up, what it delivers and what still lacks there, what is lacking
/// today, another line on its way, what it costs beside a plant, when, and the order.
fn preview(
    ui: &mut Ui,
    src: &Sources<'_>,
    view: &PowerView,
    o: &LineOffer,
    tag: &str,
    out: &mut Response,
) {
    let i18n = src.i18n;
    let states = [o.from, o.to].map(|s| usize::from(s).saturating_sub(1));
    let small = |ui: &mut Ui, tip: &str, text: &str| {
        noted(ui, tip, |ui| bf_ui_kit::small(ui, text));
    };
    bf_ui_kit::body(ui, &changes(i18n, src.world, view, states));
    let tip = format!("{}. {}.", what(i18n, o), lost(i18n, o));
    small(ui, &tip, &delivers(i18n, o, false));
    small(ui, &i18n.tr("lines-lack-tip"), &shortages(i18n, o));
    let to = name(i18n, src.world, states[1]);
    if let Some(also) = also(i18n, o, to.clone(), src.date) {
        bf_ui_kit::small(ui, &also);
    }
    small(ui, &i18n.tr("lines-col-plant-tip"), &costs(i18n, o));
    order(ui, src, (o, to), tag, out);
}

/// [`preview`] for the small card: what decides in one row, the rest in its tip.
fn preview_short(
    ui: &mut Ui,
    src: &Sources<'_>,
    view: &PowerView,
    o: &LineOffer,
    tag: &str,
    out: &mut Response,
) {
    let i18n = src.i18n;
    let states = [o.from, o.to].map(|s| usize::from(s).saturating_sub(1));
    let when = arg(ready(i18n, src.date, o.weeks));
    let to = name(i18n, src.world, states[1]);
    let tip = [
        changes(i18n, src.world, view, states),
        delivers(i18n, o, false),
        shortages(i18n, o),
    ];
    let tip = (tip.into_iter())
        .chain(also(i18n, o, to.clone(), src.date))
        .chain([
            costs(i18n, o),
            format!("{}. {}.", what(i18n, o), lost(i18n, o)),
        ]);
    let tip: Vec<String> = tip.collect();
    let delivers = arg(delivers(i18n, o, true));
    let row = i18n.tr_args("line-map-short", &[("delivers", delivers), ("when", when)]);
    noted(ui, &tip.join("\n"), |ui| bf_ui_kit::body(ui, &row));
    order(ui, src, (o, to), tag, out);
}

/// Which is the cheaper, the line or a plant in the state `to`, and right under it the order, with
/// the way to the works beside it. When it would be ready is in the tip of the button.
fn order(
    ui: &mut Ui,
    src: &Sources<'_>,
    (o, to): (&LineOffer, String),
    tag: &str,
    out: &mut Response,
) {
    let i18n = src.i18n;
    if say_verdict(ui, i18n, (o, to), src.works, "line.map.plant") {
        out.order_plant = Some(o.to);
    }
    if let Some(d) = super::works_lines::ordered(ui.ctx(), o.border) {
        let state = |s: u16| name(i18n, src.world, usize::from(s).saturating_sub(1));
        let ends = [("from", arg(state(o.from))), ("to", arg(state(o.to)))];
        orders::row(ui, i18n, "map", &d, &i18n.tr_args("lines-way", &ends));
        works_link(ui, i18n, o.border, out);
        return;
    }
    orders::from_line(ui, i18n, orders::Order::Line);
    let card = ui.max_rect().expand(space::LG);
    ui.horizontal_wrapped(|ui| {
        let build = build_button(ui, i18n, o);
        let when = [("when", arg(ready(i18n, src.date, o.weeks)))];
        let key = if o.reinforces {
            "line-map-when-more"
        } else {
            "line-map-when"
        };
        bf_ui_kit::tip_over(&build, card, &i18n.tr_args(key, &when));
        if build.clicked() || keys::single(ui, "line.map.build", 'B', build.rect) {
            out.command = Some(GameCommand::BuildLine {
                tag: tag.to_owned(),
                a: o.border.0,
                b: o.border.1,
                class: o.class,
                circuits: o.circuits,
            });
        }
        works_link(ui, i18n, o.border, out);
    });
}

/// A row of the card with more in its tip, which stands over the card; on a small screen, where
/// that would hide the line, under the row.
fn noted(ui: &mut Ui, tip: &str, add: impl FnOnce(&mut Ui) -> egui::Response) {
    if narrow(ui.ctx().content_rect()) {
        bf_ui_kit::noted_under(ui, tip, add);
        return;
    }
    let card = ui.max_rect().expand(space::LG);
    bf_ui_kit::noted_over(ui, card, tip, add);
}

/// "5 % is lost on the way".
fn lost(i18n: &I18n, o: &LineOffer) -> String {
    i18n.tr_args("lines-lost", &[("lost", arg(share(i18n, o.lost)))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power_view::{System, Use};

    fn view() -> PowerView {
        let system = |states: &[usize], head| System {
            states: states.to_vec(),
            head,
            used: Use::default(),
        };
        PowerView {
            systems: vec![system(&[0, 1], 1), system(&[2, 3], 2)],
            of: vec![Some(0), Some(0), Some(1), Some(1), None, None, None],
            mine: vec![true, true, true, true, true, true, false],
            ..PowerView::default()
        }
    }

    #[test]
    fn a_line_joins_by_what_its_ends_have() {
        let v = view();
        let joined = Joins::In {
            state: 4,
            with: 1,
            states: 3,
        };
        assert_eq!(
            joins(&v, [0, 3]),
            Joins::Two {
                systems: [1, 2],
                states: 4
            }
        );
        assert_eq!(joins(&v, [4, 0]), joined);
        assert_eq!(joins(&v, [0, 4]), joined);
        assert_eq!(joins(&v, [4, 5]), Joins::New);
        assert_eq!(joins(&v, [2, 3]), Joins::Within(2));
    }

    #[test]
    fn two_clicks_choose_a_line_and_the_same_node_lets_go() {
        let (v, mut w) = (view(), Wires::default());
        assert!(
            !click(Target::Node(6), &v, &mut w),
            "another country's: the map's click"
        );
        assert!(click(Target::Node(0), &v, &mut w));
        assert_eq!((w.from, w.picked), (Some(0), None));
        assert!(click(Target::Node(0), &v, &mut w));
        assert_eq!((w.from, w.picked), (None, None));
        click(Target::Node(0), &v, &mut w);
        assert!(click(Target::Node(6), &v, &mut w), "the card says why not");
        assert_eq!((w.from, w.picked), (None, Some([0, 6])));
        assert!(click(Target::Line([2, 3]), &v, &mut w));
        assert_eq!(w.picked, Some([2, 3]));
    }
}
