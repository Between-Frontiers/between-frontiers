//! A power line chosen on the map, in the lens of the systems (`map::power_lines`): from one state
//! to its neighbour, what a line there would do and cost, or how the one there stands, with one way
//! to give it up. Design rules: B1 and B2 for the words, B5 for the order as a button, D2 for the
//! choice on the map, D1 for the works kept in their own tab.

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::{Rect, Sense, Ui, Vec2};

use super::works::share;
use super::works_lines::{cancel, gwh, volts, what};
use crate::keys;
use crate::lines_view::{Border, LineOffer, LinesView, Nothing};
use crate::map::power_lines::{Target, Wires};
use crate::power_view::{MapLine, PowerView, Standing};
use crate::text::money;
use crate::world::World;

const WIDTH: f32 = 460.0;
/// Room of the button that lets go of the choice.
const CLEAR: f32 = 80.0;

pub struct Sources<'a> {
    pub i18n: &'a I18n,
    pub world: &'a World,
    /// What the player could string; `None` for who only watches.
    pub lines: Option<&'a LinesView>,
    pub tag: Option<&'a str>,
}

#[derive(Default)]
pub struct Response {
    pub command: Option<GameCommand>,
    /// Open the works at this line.
    pub open_works: Option<Border>,
    pub open_research: bool,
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

/// A line in words, for the tip and the card.
pub struct Words {
    /// "Saxony – Brandenburg".
    pub ends: String,
    /// "110 kV, 2 circuits".
    pub what: String,
    /// What it carries, and how it stands.
    pub stands: String,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn name(i18n: &I18n, world: &World, s: usize) -> String {
    (world.states.get(s)).map_or_else(|| "—".into(), |s| crate::text::state_name(i18n, &s.def))
}

fn ends(i18n: &I18n, world: &World, [a, b]: [usize; 2]) -> String {
    format!("{} – {}", name(i18n, world, a), name(i18n, world, b))
}

pub fn words(i18n: &I18n, world: &World, line: &MapLine) -> Words {
    let circuits = Arg::Num(f64::from(line.circuits));
    let class = arg(volts(&line.kv.to_string()));
    let stands = match line.standing {
        Standing::Working => i18n.tr("line-map-working"),
        Standing::Full => i18n.tr("line-map-full"),
        Standing::Fought => i18n.tr("line-map-fought"),
        Standing::Parted => i18n.tr("line-map-parted"),
        Standing::GoingUp => String::new(),
    };
    let mut parts: Vec<String> = Vec::new();
    if matches!(line.standing, Standing::Working | Standing::Full) {
        let used = if line.capacity > 0.0 {
            line.flow / line.capacity
        } else {
            0.0
        };
        parts.push(i18n.tr_args(
            "line-map-load",
            &[
                ("flow", arg(gwh(i18n, line.flow))),
                ("capacity", arg(gwh(i18n, line.capacity))),
                ("share", arg(share(i18n, used))),
            ],
        ));
    }
    parts.extend(Some(stands).filter(|s| !s.is_empty()));
    parts.extend(line.work.map(|w| {
        let first = line.standing == Standing::GoingUp;
        let key = match (w.asked, first) {
            (true, _) => "line-map-asked",
            (false, true) => "line-map-going-up",
            (false, false) => "line-map-stronger",
        };
        i18n.tr_args(key, &[("done", arg(share(i18n, w.done)))])
    }));
    Words {
        ends: ends(i18n, world, line.states),
        what: i18n.tr_args("line-map-what", &[("class", class), ("circuits", circuits)]),
        stands: parts.join("\n"),
    }
}

/// What a line between two states does to the systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joins {
    /// Two systems become one.
    Two { state: usize, with: usize },
    /// A state without a line comes into a system.
    In { state: usize, with: usize },
    /// Two states without a line start one.
    New,
    /// Both are in the same.
    Within(usize),
}

fn joins(view: &PowerView, [a, b]: [usize; 2]) -> Joins {
    let system = |s: usize| view.of.get(s).copied().flatten();
    let head = |i: usize| view.systems[i].head;
    match (system(a), system(b)) {
        (Some(x), Some(y)) if x == y => Joins::Within(head(x)),
        (Some(_), Some(y)) => Joins::Two {
            state: a,
            with: head(y),
        },
        (Some(x), None) => Joins::In {
            state: b,
            with: head(x),
        },
        (None, Some(y)) => Joins::In {
            state: a,
            with: head(y),
        },
        (None, None) => Joins::New,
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
    let mut out = Response::default();
    let i18n = src.i18n;
    let Some(view) = src.world.live_power.as_deref() else {
        return out;
    };
    if wires.from.is_none() && wires.picked.is_none() {
        return out;
    }
    let id = egui::Id::NULL.with("bf-line-map");
    let height: f32 = ui.ctx().data(|d| d.get_temp(id)).unwrap_or(150.0);
    let width = WIDTH.min(screen.width() - 2.0 * space::LG);
    let rect = crate::hud::at_foot(screen, Vec2::new(width, height), panels);
    keys::cover(ui, rect);
    super::frame(ui, rect, "line-map");
    ui.interact(rect, id.with("block"), Sense::click_and_drag());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(space::LG)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = space::XS;
    let top = ui.cursor().top();
    let title = match wires.picked {
        Some(states) => ends(i18n, src.world, states),
        None => i18n.tr("line-map-title"),
    };
    let mut clear = false;
    ui.horizontal_top(|ui| {
        // Two long names go on to a second row, beside the button.
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width() - CLEAR);
            bf_ui_kit::heading(ui, &title);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let b = Button::ghost(&i18n.tr("line-map-clear"))
                .size(ButtonSize::Small)
                .show(ui);
            clear = b.clicked() || keys::single(ui, "line.map.clear", 'L', b.rect);
        });
    });
    match (wires.picked, wires.from) {
        (Some(states), _) => chosen(ui, src, view, states, waiting, &mut out),
        (None, Some(from)) => {
            let from = [("state", arg(name(i18n, src.world, from)))];
            bf_ui_kit::small(ui, &i18n.tr_args("line-map-pick", &from));
        }
        (None, None) => {}
    }
    let used = ui.min_rect().bottom() - top + space::LG * 2.0;
    ui.ctx()
        .data_mut(|d| d.insert_temp(id, used.min(screen.height() * 0.6)));
    if clear {
        wires.choose_nothing();
        *waiting = None;
    }
    out
}

fn chosen(
    ui: &mut Ui,
    src: &Sources<'_>,
    view: &PowerView,
    states: [usize; 2],
    waiting: &mut Option<Border>,
    out: &mut Response,
) {
    let i18n = src.i18n;
    let line = view.line(states);
    if let Some(line) = line {
        let words = words(i18n, src.world, line);
        bf_ui_kit::body(ui, &words.what);
        bf_ui_kit::small(ui, &words.stands);
    }
    let (Some(lines), Some(tag)) = (src.lines, src.tag) else {
        return;
    };
    if let Some(line) = line
        && line.mine
        && let Some(work) = line.work
    {
        ui.horizontal_wrapped(|ui| {
            works_link(ui, i18n, line.border, out);
            if work.public && cancel(ui, i18n, waiting, line.border, "0") {
                out.command = Some(GameCommand::CancelLine {
                    tag: tag.to_owned(),
                    a: line.border.0,
                    b: line.border.1,
                });
            }
        });
        if !work.public {
            bf_ui_kit::small(ui, &i18n.tr("line-map-fund"));
        }
        return;
    }
    let ids = states.map(|s| (s + 1) as u16);
    let same = |o: &&LineOffer| [o.from, o.to] == ids || [o.to, o.from] == ids;
    if let Some(offer) = lines.all.iter().find(same) {
        preview(ui, src, view, offer, tag, out);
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
    bf_ui_kit::muted(ui, &text);
}

fn works_link(ui: &mut Ui, i18n: &I18n, border: Border, out: &mut Response) {
    let link = bf_ui_kit::link(ui, &i18n.tr("line-map-works"));
    if link.clicked() || keys::single(ui, "line.map.works", 'O', link.rect) {
        out.open_works = Some(border);
    }
}

/// What the line would do, what it brings, and the order.
fn preview(
    ui: &mut Ui,
    src: &Sources<'_>,
    view: &PowerView,
    o: &LineOffer,
    tag: &str,
    out: &mut Response,
) {
    let i18n = src.i18n;
    let called = |s: usize| arg(name(i18n, src.world, s));
    let does = match joins(
        view,
        [o.from, o.to].map(|s| usize::from(s).saturating_sub(1)),
    ) {
        Joins::Two { state, with } => i18n.tr_args(
            "line-map-joins-two",
            &[("state", called(state)), ("system", called(with))],
        ),
        Joins::In { state, with } => i18n.tr_args(
            "line-map-joins-in",
            &[("state", called(state)), ("system", called(with))],
        ),
        Joins::New => i18n.tr("line-map-joins-new"),
        Joins::Within(head) => i18n.tr_args("line-map-joins-within", &[("system", called(head))]),
    };
    bf_ui_kit::body(ui, &does);
    let brings = i18n.tr_args(
        "line-map-brings",
        &[
            ("to", called(usize::from(o.to).saturating_sub(1))),
            ("brings", arg(gwh(i18n, o.brings))),
            ("lack", arg(gwh(i18n, o.lack))),
            ("lost", arg(share(i18n, o.lost))),
        ],
    );
    bf_ui_kit::small(ui, &brings);
    bf_ui_kit::small(ui, &what(i18n, o));
    ui.horizontal_wrapped(|ui| {
        let cost = arg(money(i18n, o.cost));
        let build = Button::primary(&i18n.tr_args("lines-build", &[("cost", cost)])).show(ui);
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
        assert_eq!(joins(&v, [0, 3]), Joins::Two { state: 0, with: 2 });
        assert_eq!(joins(&v, [4, 0]), Joins::In { state: 4, with: 1 });
        assert_eq!(joins(&v, [0, 4]), Joins::In { state: 4, with: 1 });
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
