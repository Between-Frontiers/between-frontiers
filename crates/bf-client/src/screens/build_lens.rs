//! The lens of works: the map is the list of states. On the left the buildings, what the country
//! lacks first; at the foot the order (how many a click adds, urgent, undo) and what it does to the
//! goods; on the right the public queue, to be put in another order; beside the pointer, what the
//! state under it says of the building. A click on a state adds the lot, a right click takes it out.
//!
//! Everything shown is worked out beside the simulation (`crate::build_lens`), and what is asked for
//! goes back as [`BuildOrder`]s.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::levers::WorkKey;
use bf_sim::economy::BUILDING_GROUPS;
use bf_ui_kit::build::{KindRow, QueueRow, TableRow, landing, sample, table};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize, dossier};
use egui::{Popup, Rect, Response, Sense, Ui, Vec2, pos2, vec2};
use laplace_schelling::calendar::Date;

use super::works::{ready, share, state_name};
use crate::build_balance::{Cover, When};
use crate::build_lens::{Ask, Closed, GoodCell, KindLine, Lack, LensView, LotLine, PlaceLine};
use crate::build_orders::BuildOrder;
use crate::good_situation::{Situation, Why};
use crate::hud::GAP;
use crate::keys;
use crate::refusals::work_text;
use crate::text::{folded, money_short, month_year};
use crate::works_view::{WorkRow, WorksView};
use crate::world::World;

/// The works a click may add.
const LOTS: [u8; 3] = [1, 5, 10];

/// From this width of screen on, the columns are wider and the strip has its notes at its side.
const WIDE: f32 = 1500.0;
/// The widest strip.
const STRIP: f32 = 900.0;
/// The height of the catalogue put away.
const FOLDED: f32 = 86.0;
/// A state smaller than this on the screen, on average, with the country whole: the country is
/// large, and the list gives way to the map once a building is chosen.
const SMALL_STATE: f32 = 90.0;
/// The goods the strip shows, the building's own first.
const GOODS: usize = 4;

/// The order the buildings are listed in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Needed,
    Name,
    Cost,
}

/// The order the queue is shown in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shown {
    #[default]
    Place,
    State,
    Name,
    End,
}

/// Whether the list of buildings is put away while one is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fold {
    /// In a large country.
    #[default]
    Auto,
    Open,
    Shut,
}

/// Works of the queue shown together: the n-th run of `kind` in `region`, or in [`MANY`] states.
type Run = (u32, u16, usize);

/// In the place of the region, of works that follow one another in more than one state.
const MANY: u32 = u32::MAX;

/// What the lens keeps between frames.
#[derive(Clone, Debug)]
pub struct Lens {
    pub kind: Option<u16>,
    pub lot: u8,
    pub top: bool,
    /// The last state under the pointer (map state id).
    state: Option<u16>,
    search: String,
    sector: Option<u8>,
    order: Order,
    /// Those nobody lacks are listed too.
    rest: bool,
    fold: Fold,
    /// The country is large ([`SMALL_STATE`]).
    large: bool,
    /// The state clicked that lacks a local good and refuses the building chosen (map state id).
    pin: Option<u16>,
    /// The building chosen before this one, left to give a state its transport or electricity.
    back: Option<u16>,
    queue_search: String,
    queue_state: Option<u16>,
    shown: Shown,
    /// The run whose actions are open, whether they are of all its works, and the place typed.
    open: Option<Run>,
    /// The state open inside it, where it has more than one.
    inner: Option<Run>,
    whole: bool,
    to: String,
    /// The run whose paid works wait for the second click.
    drop: Option<Run>,
    dragged: Option<Run>,
    strip_height: Option<f32>,
    /// The question last sent.
    pub sent: Option<Ask>,
    /// The map is still to frame the country.
    pub to_frame: bool,
}

impl Lens {
    pub fn new(kind: Option<u16>) -> Self {
        Self {
            kind,
            lot: 1,
            top: false,
            state: None,
            search: String::new(),
            sector: None,
            order: Order::default(),
            rest: false,
            fold: Fold::default(),
            large: false,
            pin: None,
            back: None,
            queue_search: String::new(),
            queue_state: None,
            shown: Shown::default(),
            open: None,
            inner: None,
            whole: true,
            to: String::new(),
            drop: None,
            dragged: None,
            strip_height: None,
            sent: None,
            to_frame: true,
        }
    }

    /// The list of buildings is put away.
    pub fn folded(&self) -> bool {
        self.kind.is_some() && (self.fold == Fold::Shut || self.fold == Fold::Auto && self.large)
    }

    /// Takes in how the country looks whole: its size on the screen, and its states.
    pub fn measure(&mut self, size: Vec2, states: usize) {
        self.large = size.x * size.y < SMALL_STATE * SMALL_STATE * states as f32;
    }

    pub fn large(&self) -> bool {
        self.large
    }

    fn pick(&mut self, kind: Option<u16>) {
        self.kind = kind;
        self.fold = Fold::Auto;
        self.back = None;
        self.pin = None;
    }

    /// The question to send: the state is the one under the pointer, or the last that was.
    pub fn ask(&mut self, hovered: Option<u16>, view: Option<&LensView>) -> Ask {
        let mine = |s: &u16| view.is_some_and(|v| v.place(*s).is_some());
        self.state = hovered.filter(mine).or(self.state).or_else(|| {
            let open = |p: &&PlaceLine| p.refusal.is_none();
            view?.places.iter().find(open).map(|p| p.state)
        });
        Ask {
            kind: self.kind,
            state: self.state,
            lot: self.lot,
            top: self.top,
        }
    }

    /// The order of a click on `state`, or of a right click where `out`. On a state that lacks a
    /// local good and refuses the building, the click asks what serves there.
    pub fn click(&mut self, view: &LensView, state: u16, out: bool) -> Option<BuildOrder> {
        let kind = self.kind?;
        let place = view.place(state)?;
        // The view may still answer the building chosen before.
        let fresh = view.ask().kind == self.kind;
        let (region, n) = (place.region, usize::from(self.lot));
        if out {
            return Some(BuildOrder::Unbuild { region, kind, n });
        }
        let takes = fresh && place.refusal.is_none();
        self.pin = (fresh && !takes && place.short.is_some()).then_some(state);
        takes.then_some(BuildOrder::Build {
            region,
            kind,
            n,
            top: self.top,
        })
    }
}

/// What the map shows for what was read.
pub fn marks(
    i18n: &I18n,
    view: &LensView,
    kind: Option<u16>,
) -> crate::map::build_marks::BuildMarks {
    use crate::map::build_marks::{BuildMarks, Short, StateMark};
    let states = (view.places.iter()).map(|p| {
        // The works of this building that are missing where it goes up; elsewhere, how much.
        let lack = p.short.as_ref().and_then(|l| match l.works {
            Some(0) => None,
            Some(n) if p.refusal.is_none() => {
                let n = Arg::Num(f64::from(n));
                Some(i18n.tr_args("build-mark-works", &[("n", n)]))
            }
            _ => Some(share(i18n, l.share)),
        });
        let short = p.short.as_ref().map(|l| match l.when {
            When::Today => Short::Now,
            When::Queue | When::Order => {
                Short::Queue(if l.good == "electricity" { 'E' } else { 'T' })
            }
        });
        let mark = StateMark {
            has: u32::try_from(p.has).unwrap_or(0),
            queued: p.queued,
            urgent: p.first,
            blocked: kind.is_some() && p.refusal.is_some(),
            short,
            lack,
        };
        (p.state, mark)
    });
    BuildMarks {
        states: states.collect(),
    }
}

pub struct Sources<'a> {
    pub i18n: &'a I18n,
    pub world: &'a World,
    pub view: Option<&'a LensView>,
    pub works: Option<&'a WorksView>,
    pub date: Date,
    /// The state under the pointer (map state id), and the pointer.
    pub hovered: Option<(u16, egui::Pos2)>,
}

#[derive(Default)]
pub struct Shut {
    pub orders: Vec<BuildOrder>,
    /// Back to the order of arrival.
    pub arrival: bool,
    pub close: bool,
    pub research: bool,
}

/// Where the parts of the lens stand on `screen`, under the HUD's `panels`.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub catalogue: Rect,
    pub queue: Rect,
    pub strip: Rect,
    /// The map left between them.
    pub map: Rect,
}

/// `folded`: the list of buildings is put away.
pub fn places(screen: Rect, panels: &[Rect], strip: Option<f32>, folded: bool) -> Places {
    let area = screen.shrink(GAP);
    let (left, right) = if screen.width() >= WIDE {
        (340.0, 360.0)
    } else {
        (292.0, 304.0)
    };
    // Under what the HUD has at the top of the column.
    let under = |from: f32, to: f32| {
        (panels.iter())
            .filter(|p| p.right() > from && p.left() < to && p.center().y < screen.center().y)
            .fold(area.top(), |y, p| y.max(p.bottom() + GAP))
    };
    let catalogue = Rect::from_min_max(
        pos2(area.left(), under(area.left(), area.left() + left)),
        pos2(area.left() + left, area.bottom()),
    );
    let from = area.right() - right;
    let queue = Rect::from_min_max(pos2(from, under(from, area.right())), area.max);
    let room = egui::Rangef::new(catalogue.right() + GAP, queue.left() - GAP);
    let width = room.span().min(STRIP);
    let height = strip.unwrap_or(190.0);
    let strip = Rect::from_min_size(
        pos2(room.center() - width / 2.0, area.bottom() - height),
        vec2(width, height),
    );
    let top = under(room.min, room.max);
    let mut map = Rect::from_min_max(pos2(room.min, top), pos2(room.max, strip.top() - GAP));
    let mut catalogue = catalogue;
    if folded {
        catalogue.max.y = catalogue.top() + FOLDED;
        map.min.x = area.left();
    }
    Places {
        catalogue,
        queue,
        strip,
        map,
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

fn building_name(i18n: &I18n, key: &str) -> String {
    i18n.tr(&format!("building-{key}"))
}

/// Draws the panels of the lens; the map under them is already drawn.
pub fn show(ui: &mut Ui, at: &Places, src: &Sources<'_>, lens: &mut Lens) -> Shut {
    let mut out = Shut::default();
    column(ui, at.catalogue, "build-catalogue", |ui| {
        if at.catalogue.height() <= FOLDED {
            put_away(ui, src, lens, &mut out);
        } else {
            catalogue(ui, src, lens, &mut out);
        }
    });
    column(ui, at.queue, "build-queue", |ui| {
        queue(ui, src, lens, &mut out);
    });
    let used = column(ui, at.strip, "build-strip", |ui| {
        strip(ui, src, lens, &mut out);
    });
    if (lens.strip_height).is_none_or(|h| (h - used).abs() > 0.5) {
        lens.strip_height = Some(used);
        ui.ctx().request_repaint();
    }
    if let Some((state, pointer)) = src.hovered {
        slip(ui, src, lens, state, pointer, at.map);
    }
    out
}

impl Lens {
    pub fn strip_height(&self) -> Option<f32> {
        self.strip_height
    }
}

/// A panel over the map that keeps the clicks on it; the height its content took.
pub(super) fn column(ui: &mut Ui, rect: Rect, name: &str, add: impl FnOnce(&mut Ui)) -> f32 {
    keys::cover(ui, rect);
    super::frame(ui, rect, name);
    let id = egui::Id::NULL.with(("bf-over-map", name));
    ui.interact(rect, id, Sense::click_and_drag());
    let inner = rect.shrink(space::MD);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    child.spacing_mut().item_spacing.y = space::XS;
    add(&mut child);
    child.min_rect().bottom() - inner.top() + space::MD * 2.0
}

/// A button that opens a list of `options` under it; the option picked.
pub(super) fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    (id, letter): (&str, char),
    label: &str,
    tip: &str,
    width: f32,
    now: T,
    options: &[(T, String)],
) -> Option<T> {
    let mut picked = None;
    let mut b = Button::secondary(label)
        .size(ButtonSize::Small)
        .width(width)
        .menu()
        .show(ui);
    if !tip.is_empty() {
        b = b.on_hover_text(bf_ui_kit::tooltip_text(tip));
    }
    if keys::item(ui, 'V', format!("build.{id}"), &letter.to_string(), b.rect) {
        Popup::toggle_id(ui.ctx(), Popup::default_response_id(&b));
    }
    Popup::menu(&b).show(|ui| {
        let scroll = egui::ScrollArea::vertical().id_salt(("build-choice", id));
        scroll.max_height(300.0).show(ui, |ui| {
            for (value, name) in options {
                let entry = if *value == now {
                    Button::secondary(name)
                } else {
                    Button::ghost(name)
                };
                let entry = entry.size(ButtonSize::Small).align_left();
                if entry.show(ui).clicked() {
                    picked = Some(*value);
                }
            }
        });
    });
    picked
}

fn close(ui: &mut Ui, i18n: &I18n, out: &mut Shut) {
    let (label, tip) = (i18n.tr("build-close"), i18n.tr("build-close-tip"));
    let b = bf_ui_kit::close_button(ui, &label, &tip);
    out.close |= b.clicked() || keys::single(ui, "build.close", 'X', b.rect);
}

/// The title of a column, in the room that `end`, laid from the right, leaves it.
pub(super) fn titled(ui: &mut Ui, title: &str, end: impl FnOnce(&mut Ui)) {
    const HEIGHT: f32 = 40.0;
    let line = vec2(ui.available_width(), HEIGHT);
    let right = egui::Layout::right_to_left(egui::Align::Center);
    ui.allocate_ui_with_layout(line, right, |ui| {
        end(ui);
        let left = egui::Layout::left_to_right(egui::Align::Center);
        ui.with_layout(left, |ui| dossier::stamped_title_within(ui, title));
    });
}

/// The month a work `weeks` from now is ready, short: "nov. 1927".
pub(super) fn month(i18n: &I18n, today: Date, weeks: i64) -> String {
    let d = Date::from_days(today.to_days() + weeks.max(0) * 7);
    month_year(i18n, (d.year, d.month))
}

/// The list put away: the building chosen, and the way back to the list.
fn put_away(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens, out: &mut Shut) {
    let i18n = src.i18n;
    let kind = (src.view).and_then(|v| v.kinds.iter().find(|k| Some(k.kind) == lens.kind));
    let name = kind.map_or_else(String::new, |k| building_name(i18n, &k.building));
    ui.horizontal(|ui| {
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| {
            close(ui, i18n, out);
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.with_layout(left, |ui| {
                bf_ui_kit::heading(ui, &name);
            });
        });
    });
    let b = Button::secondary(&i18n.tr("build-change"))
        .size(ButtonSize::Small)
        .width(ui.available_width())
        .show(ui);
    if b.clicked() || keys::single(ui, "build.change", 'T', b.rect) {
        lens.fold = Fold::Open;
    }
}

/// The buildings.
fn catalogue(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens, out: &mut Shut) {
    let i18n = src.i18n;
    titled(ui, &i18n.tr("build-title"), |ui| {
        close(ui, i18n, out);
        if lens.kind.is_some() {
            let label = i18n.tr("build-fold");
            let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
            let b = b.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("build-fold-tip")));
            if b.clicked() || keys::single(ui, "build.change", 'T', b.rect) {
                lens.fold = Fold::Shut;
            }
        }
    });
    let Some(view) = src.view else {
        bf_ui_kit::muted(ui, &i18n.tr("build-waiting"));
        return;
    };
    let width = ui.available_width();
    let field = bf_ui_kit::text_field(ui, &mut lens.search, width);
    hint(ui, &field, &lens.search, &i18n.tr("build-search"));
    if keys::single(ui, "build.search", 'B', field.rect) {
        field.request_focus();
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        let half = (width - space::XS) / 2.0;
        let orders = [
            (Order::Needed, i18n.tr("build-order-needed")),
            (Order::Name, i18n.tr("build-order-name")),
            (Order::Cost, i18n.tr("build-order-cost")),
        ];
        let label = name_of(&orders, lens.order);
        let tip = i18n.tr("build-order-tip");
        if let Some(o) = choice(ui, ("order", 'O'), &label, &tip, half, lens.order, &orders) {
            lens.order = o;
        }
        let mut sectors = vec![(None, i18n.tr("build-sector-all"))];
        sectors.extend(BUILDING_GROUPS.iter().enumerate().map(|(i, g)| {
            let name = i18n.tr(&format!("building-group-{g}"));
            (Some(i as u8), name)
        }));
        let label = name_of(&sectors, lens.sector);
        if let Some(s) = choice(ui, ("sector", 'S'), &label, "", half, lens.sector, &sectors) {
            lens.sector = s;
        }
    });
    let needle = folded(lens.search.trim());
    let mut rows: Vec<(&KindLine, String)> = (view.kinds.iter())
        .filter(|k| lens.sector.is_none_or(|s| s == k.group))
        .map(|k| (k, building_name(i18n, &k.building)))
        .filter(|(k, name)| {
            let good = k.good.as_ref().map(|g| folded(&good_name(i18n, g)));
            needle.is_empty()
                || folded(name).contains(&needle)
                || good.is_some_and(|g| g.contains(&needle))
        })
        .collect();
    match lens.order {
        Order::Needed => rows.sort_by(|(a, x), (b, y)| {
            let rank = |k: &KindLine| (!k.wanted(), k.closed.is_some());
            let gap = b.gap.total_cmp(&a.gap);
            rank(a).cmp(&rank(b)).then(gap).then(x.cmp(y))
        }),
        Order::Name => rows.sort_by(|(_, x), (_, y)| x.cmp(y)),
        Order::Cost => rows.sort_by(|(a, x), (b, y)| {
            let closed = a.closed.is_some().cmp(&b.closed.is_some());
            closed.then(a.cost.total_cmp(&b.cost)).then(x.cmp(y))
        }),
    }
    // Only the list of what is missing leaves out what is not; a search looks everywhere.
    let folds = lens.order == Order::Needed && needle.is_empty();
    let wanted = rows.iter().filter(|(k, _)| k.wanted()).count();
    let hidden = if folds { rows.len() - wanted } else { 0 };
    let left = super::list_tools::count(i18n, rows.len(), view.kinds.len());
    bf_ui_kit::small(ui, &format!("{} · {left}", i18n.tr("build-heads")));
    dossier::scroll(ui, "build-kinds", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if rows.is_empty() {
            bf_ui_kit::muted(ui, &i18n.tr("build-none-found"));
        }
        for (i, (k, name)) in rows.iter().enumerate() {
            if hidden > 0 && i == wanted {
                let key = if lens.rest {
                    "build-rest-hide"
                } else {
                    "build-rest-show"
                };
                let label = i18n.tr_args(key, &[("n", count(hidden))]);
                bf_ui_kit::gap(ui, space::XS);
                let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
                if b.clicked() || keys::single(ui, "build.rest", 'D', b.rect) {
                    lens.rest = !lens.rest;
                }
                bf_ui_kit::gap(ui, space::XS);
            }
            if hidden > 0 && i >= wanted && !lens.rest && lens.kind != Some(k.kind) {
                continue;
            }
            let (line, alarm) = kind_line(i18n, k);
            let cost = if k.cost > 0.0 {
                money_short(i18n, k.cost)
            } else {
                String::new()
            };
            let row = KindRow {
                name,
                cost: &cost,
                line: &line,
                alarm,
                closed: k.closed.is_some(),
                picked: lens.kind == Some(k.kind),
            };
            let r = ui.push_id(k.kind, |ui| row.show(ui)).inner;
            let id = format!("build.kind.{}", k.building);
            if r.clicked() || keys::item(ui, 'C', id, name, r.rect) {
                // A second click lets the building go.
                lens.pick((lens.kind != Some(k.kind)).then_some(k.kind));
            }
        }
    });
}

/// The words of an empty field, over it.
pub(super) fn hint(ui: &Ui, field: &Response, value: &str, words: &str) {
    if value.is_empty() && !field.has_focus() {
        bf_ui_kit::build::field_hint(ui, field.rect, words);
    }
}

pub(super) fn name_of<T: PartialEq>(options: &[(T, String)], now: T) -> String {
    let name = options.iter().find(|(v, _)| *v == now);
    name.map_or_else(String::new, |(_, n)| n.clone())
}

/// How the country stands of what the building makes, and whether that is a warning.
fn kind_line(i18n: &I18n, k: &KindLine) -> (String, bool) {
    match &k.closed {
        Some(Closed::Tech(t)) => {
            let tech = arg(i18n.tr(&format!("tech-{t}")));
            return (i18n.tr_args("build-line-tech", &[("tech", tech)]), false);
        }
        Some(Closed::NoRoom) => return (i18n.tr("build-line-no-room"), false),
        None => {}
    }
    let Some(good) = &k.good else {
        return (i18n.tr("build-line-service"), false);
    };
    let name = ("good", arg(good_name(i18n, good)));
    if let Some((n @ 1.., fits)) = k.states_short {
        let args = [name, ("n", count(n)), ("fits", count(fits))];
        let key = if fits == 0 {
            "build-line-states-none"
        } else {
            "build-line-states"
        };
        return (i18n.tr_args(key, &args), fits > 0);
    }
    if k.gap > 0.0 && k.states_short.is_none() {
        let gap = ("gap", arg(money_short(i18n, k.gap)));
        let n = ("n", Arg::Num(k.levels.ceil().max(1.0)));
        return match (k.cover, &k.starved) {
            (Cover::Whole, _) => (i18n.tr_args("build-line-covered", &[name]), false),
            (Cover::Starved(_), Some(input)) => {
                let input = ("input", arg(good_name(i18n, input)));
                (i18n.tr_args("build-line-starved", &[name, input]), true)
            }
            _ if k.situation == Situation::Abroad => {
                (i18n.tr_args("build-line-abroad", &[name, gap]), false)
            }
            _ => (i18n.tr_args("build-line-short", &[name, gap, n]), true),
        };
    }
    let key = if k.situation == Situation::Plenty {
        "build-line-plenty"
    } else {
        "build-line-even"
    };
    (i18n.tr_args(key, &[name]), false)
}

/// The order: what a click does, and what comes of it.
fn strip(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens, out: &mut Shut) {
    let i18n = src.i18n;
    let kind = (src.view).and_then(|v| v.kinds.iter().find(|k| Some(k.kind) == lens.kind));
    let title = kind.map_or_else(
        || i18n.tr("build-choose"),
        |k| building_name(i18n, &k.building),
    );
    let controls = |ui: &mut Ui, lens: &mut Lens, out: &mut Shut| {
        let options = LOTS.map(|n| (n, format!("×{n}")));
        let (_, rects) = bf_ui_kit::segmented_rects(ui, &mut lens.lot, &options);
        for (n, rect) in LOTS.into_iter().zip(rects) {
            if keys::item(ui, 'N', format!("build.lot.{n}"), &n.to_string(), rect) {
                lens.lot = n;
            }
        }
        let occupied = lot_of(src, lens).is_some_and(|l| l.occupied);
        let label = i18n.tr("build-urgent");
        let urgent = if lens.top {
            Button::primary(&label)
        } else {
            Button::secondary(&label)
        };
        let tip = i18n.tr(if occupied {
            "build-lot-occupied"
        } else {
            "build-urgent-tip"
        });
        let b = (urgent.size(ButtonSize::Small).enabled(!occupied).show(ui))
            .on_hover_text(bf_ui_kit::tooltip_text(&tip))
            .on_disabled_hover_text(bf_ui_kit::tooltip_text(&tip));
        if b.clicked() || (!occupied && keys::single(ui, "build.urgent", 'U', b.rect)) {
            lens.top = !lens.top;
        }
        let done = src.view.map_or(0, |v| v.done);
        let undo = Button::secondary(&i18n.tr("build-undo"))
            .size(ButtonSize::Small)
            .icon(bf_ui_kit::Icon::Undo)
            .enabled(done > 0)
            .show(ui)
            .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("build-undo-tip")));
        if done > 0 && (undo.clicked() || keys::single(ui, "build.undo", 'Z', undo.rect)) {
            out.orders.push(BuildOrder::Undo);
        }
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::MD;
        // Before the name, whose length changes: the buttons stay where the hand left them.
        if kind.is_some() {
            controls(ui, lens, out);
        }
        bf_ui_kit::heading(ui, &title);
    });
    let Some(kind) = kind else {
        bf_ui_kit::small(ui, &i18n.tr("build-choose-help"));
        legend(ui, i18n);
        return;
    };
    if let Some(closed) = &kind.closed {
        bf_ui_kit::warn(ui, &kind_line(i18n, kind).0);
        if matches!(closed, Closed::Tech(_)) {
            let label = i18n.tr("build-research");
            let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
            out.research |= b.clicked() || keys::single(ui, "build.research", 'P', b.rect);
        }
        legend(ui, i18n);
        return;
    }
    let lot = lot_of(src, lens);
    bf_ui_kit::body(ui, &makes(i18n, kind, lot));
    let Some(lot) = lot else {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args("build-help", &[("n", Arg::Num(f64::from(lens.lot)))]),
        );
        mend(ui, src, lens);
        legend(ui, i18n);
        return;
    };
    let goods = |ui: &mut Ui| goods(ui, src, lot);
    let mut notes = |ui: &mut Ui| {
        notes(ui, src, kind, lot);
        rivals(ui, src, lens);
    };
    if ui.available_width() >= 700.0 {
        bf_ui_kit::columns_by(ui, &[0.56, 0.44], |cols| {
            goods(&mut cols[0]);
            notes(&mut cols[1]);
        });
    } else {
        goods(ui);
        notes(ui);
    }
    pinned(ui, src, lens);
    mend(ui, src, lens);
    legend(ui, i18n);
}

/// The states short of transport or of electricity, and the building that gives it: a click
/// chooses it, and the one chosen before waits to be taken up again. Of the whole country, not of
/// the state under the pointer, which changes on the way from the map to the button.
fn mend(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens) {
    let i18n = src.i18n;
    let Some(view) = src.view else {
        return;
    };
    let makes = |good: &str| -> Vec<&KindLine> {
        let of = |k: &&KindLine| k.closed.is_none() && k.good.as_deref() == Some(good);
        view.kinds.iter().filter(of).collect()
    };
    let mut lacks: Vec<(&str, When, Vec<u16>)> = Vec::new();
    for p in view.places.iter() {
        let Some(Lack { when, good, .. }) = &p.short else {
            continue;
        };
        match lacks.iter_mut().find(|(g, w, _)| g == good && w == when) {
            Some((.., states)) => states.push(p.state),
            None => lacks.push((good.as_str(), *when, vec![p.state])),
        }
    }
    lacks.sort_by_key(|(_, when, states)| (*when, std::cmp::Reverse(states.len())));
    let mut seen: Vec<&str> = Vec::new();
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::SM, space::XS);
        for (good, when, states) in &lacks {
            let makers = makes(good);
            // Its own building chosen, the map already says where.
            let ours = makers.iter().any(|k| Some(k.kind) == lens.kind);
            if makers.is_empty() || ours || seen.contains(good) {
                continue;
            }
            seen.push(good);
            let name = ("good", arg(good_name(i18n, good)));
            let line = match (states.as_slice(), when) {
                ([one], When::Today) => {
                    let state = ("state", arg(state_name(i18n, Some(src.world), *one)));
                    i18n.tr_args("build-mend-one", &[name, state])
                }
                ([one], _) => {
                    let state = ("state", arg(state_name(i18n, Some(src.world), *one)));
                    i18n.tr_args("build-mend-one-queue", &[name, state])
                }
                (many, When::Today) => {
                    i18n.tr_args("build-mend-many", &[name, ("n", count(many.len()))])
                }
                (many, _) => {
                    i18n.tr_args("build-mend-many-queue", &[name, ("n", count(many.len()))])
                }
            };
            bf_ui_kit::small(ui, &line);
            let label = match makers.as_slice() {
                [k] => {
                    let building = ("building", arg(building_name(i18n, &k.building)));
                    i18n.tr_args("build-mend-choose", &[building])
                }
                _ => i18n.tr("build-mend-makers"),
            };
            let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
            if b.clicked() || keys::item(ui, 'J', format!("build.mend.{good}"), good, b.rect) {
                chosen = Some((*good, makers.first().map(|k| k.kind), makers.len()));
            }
        }
        let back = lens
            .back
            .and_then(|b| view.kinds.iter().find(|k| k.kind == b));
        if let Some(k) = back {
            let building = [("building", arg(building_name(i18n, &k.building)))];
            let label = i18n.tr_args("build-mend-back", &building);
            let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
            if b.clicked() || keys::single(ui, "build.back", 'K', b.rect) {
                lens.pick(Some(k.kind));
            }
        }
    });
    match chosen {
        Some((_, kind @ Some(_), 1)) => {
            let back = lens.back.or(lens.kind);
            lens.pick(kind);
            lens.back = back;
        }
        // More than one makes it: the list, with those alone.
        Some((good, ..)) => {
            lens.search = good_name(i18n, good);
            lens.sector = None;
            lens.fold = Fold::Open;
        }
        None => {}
    }
}

/// The lot read, while it answers the building chosen.
fn lot_of<'a>(src: &Sources<'a>, lens: &Lens) -> Option<&'a LotLine> {
    let view = src.view?;
    let same = view.ask().kind == lens.kind;
    view.lot.as_deref().filter(|_| same)
}

/// "+3,2 mi", "−1,0 mi": a sum of the year with its sign.
fn signed(i18n: &I18n, x: f64) -> String {
    let text = i18n.compact_short(x.abs());
    if x.abs() < 0.5 {
        "0".into()
    } else if x < 0.0 {
        format!("−{text}")
    } else {
        format!("+{text}")
    }
}

/// The figures of a row of the table: today, with the queue, with the order.
type Figures = [(String, bool); 3];

/// What the building makes, then what it takes. A good that stays in its state is of the state under
/// the pointer; with none, what it makes is of all the states that lack it.
fn goods(ui: &mut Ui, src: &Sources<'_>, lot: &LotLine) {
    let i18n = src.i18n;
    let cells = |g: &GoodCell| {
        let b = &g.balance;
        let short = |when| g.short.is_some_and(|s| s <= when);
        [
            (signed(i18n, b.today), short(When::Today)),
            (signed(i18n, b.queue), b.queue < 0.0 && short(When::Queue)),
            (signed(i18n, b.order), b.order < 0.0 && short(When::Order)),
        ]
    };
    let (mut made, mut taken): (Vec<(String, Figures)>, Vec<_>) = Default::default();
    // What will be missing before what will not.
    let mut list: Vec<&GoodCell> = lot.goods.iter().collect();
    list.sort_by_key(|g| g.short.is_none());
    for g in list {
        let side = if g.made { &mut made } else { &mut taken };
        side.push((good_name(i18n, &g.good), cells(g)));
    }
    let state = state_name(i18n, Some(src.world), lot.state);
    let pointed = src.hovered.is_some_and(|(s, _)| s == lot.state);
    for ((good, price), line) in lot.local.iter().zip(&lot.order.local) {
        if line.per_level == 0.0 {
            continue;
        }
        let name = good_name(i18n, good);
        let b = &line.balance;
        let of = |x: f64, when| (signed(i18n, x * price), line.short(when));
        let here = [
            of(b.today, When::Today),
            of(b.queue, When::Queue),
            of(b.order, When::Order),
        ];
        let lacks: Vec<_> = (src.view.iter().flat_map(|v| v.places.iter()))
            .filter_map(|p| p.short.as_ref().filter(|l| l.good == *good))
            .collect();
        if line.per_level < 0.0 {
            taken.insert(0, (format!("{name} · {state}"), here));
        } else if pointed || lacks.is_empty() {
            made.push((format!("{name} · {state}"), here));
        } else {
            // One state's surplus does not serve another: only what is missing is added up.
            let sum = |of: fn(&Lack) -> f64| -lacks.iter().map(|l| of(l)).sum::<f64>();
            let (today, queue) = (sum(|l| l.today), sum(|l| l.queue));
            let args = [("good", arg(name)), ("n", count(lacks.len()))];
            let figures = [
                (signed(i18n, today), today < -0.5),
                (signed(i18n, queue), queue < -0.5),
                ("—".to_owned(), false),
            ];
            made.push((i18n.tr_args("build-table-lacking", &args), figures));
        }
    }
    let r = ui.scope(|ui| {
        for (key, rows) in [("build-table-makes", &made), ("build-table-takes", &taken)] {
            if !rows.is_empty() {
                draw(ui, i18n, &i18n.tr(key), &rows[..rows.len().min(GOODS)]);
            }
        }
    });
    let tip = i18n.tr("build-table-tip");
    r.response.on_hover_text(bf_ui_kit::tooltip_text(&tip));
}

fn draw(ui: &mut Ui, i18n: &I18n, name: &str, rows: &[(String, Figures)]) {
    let heads = [
        "build-table-today",
        "build-table-queue",
        "build-table-order",
    ];
    let heads = heads.map(|k| i18n.tr(k));
    let rows: Vec<TableRow<'_>> = (rows.iter())
        .map(|(name, cells)| TableRow {
            name,
            cells: cells
                .each_ref()
                .map(|(text, short)| (text.as_str(), *short)),
        })
        .collect();
    table(ui, name, heads.each_ref().map(String::as_str), &rows);
}

/// What one work of the building gives: its product, and whether it stays in the state.
fn makes(i18n: &I18n, k: &KindLine, lot: Option<&LotLine>) -> String {
    let Some(good) = &k.good else {
        return i18n.tr("build-makes-nothing");
    };
    // At the productivity of the state, where one is known.
    let main = lot.and_then(|l| {
        let local = (l.local.iter().zip(&l.order.local))
            .find(|((g, _), _)| g == good)
            .map(|((_, price), line)| price * line.per_level);
        local.or_else(|| Some(l.goods.iter().find(|c| c.good == *good)?.level))
    });
    let sum = arg(money_short(i18n, main.unwrap_or(k.made)));
    let key = if k.states_short.is_some() {
        "build-makes-local"
    } else {
        "build-makes"
    };
    i18n.tr_args(key, &[("good", arg(good_name(i18n, good))), ("sum", sum)])
}

/// The buildings that make the same good, one work of each in the same state: what it costs, what
/// it makes and takes in a year, and when it would be ready.
fn rivals(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens) {
    let i18n = src.i18n;
    let Some(view) = src.view.filter(|v| v.ask().kind == lens.kind) else {
        return;
    };
    let Some(first) = view.rivals.first() else {
        return;
    };
    let line = |l: &LotLine| (view.kinds.iter()).find(|k| k.kind == l.order.kind);
    let rows: Vec<(String, [String; 4])> = (view.rivals.iter())
        .filter_map(|l| {
            let name = building_name(i18n, &line(l)?.building);
            let (made, taken) = l.flows();
            let sum = |x: f64| i18n.compact_short(x);
            if l.order.works.is_empty() {
                let args = [("building", arg(name))];
                let none = || "—".to_owned();
                let name = i18n.tr_args("build-rival-refused", &args);
                return Some((name, [none(), sum(made), sum(taken), none()]));
            }
            let end = (l.weeks.0)
                .map_or_else(|| i18n.tr("works-ready-far"), |w| ready(i18n, src.date, w));
            Some((name, [sum(l.cost), sum(made), sum(taken), end]))
        })
        .collect();
    let rows: Vec<TableRow<'_, 4>> = (rows.iter())
        .map(|(name, cells)| TableRow {
            name,
            cells: cells.each_ref().map(|t| (t.as_str(), false)),
        })
        .collect();
    let heads = ["cost", "makes", "takes", "ready"].map(|k| i18n.tr(&format!("build-rival-{k}")));
    let state = arg(state_name(i18n, Some(src.world), first.state));
    let title = i18n.tr_args("build-rival-title", &[("state", state)]);
    let heads = heads.each_ref().map(String::as_str);
    ui.scope(|ui| table(ui, &title, heads, &rows))
        .response
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("build-rival-tip")));
    let picked = lens.kind;
    let others = (view.rivals.iter())
        .filter(|l| Some(l.order.kind) != picked)
        .filter_map(line);
    choose(ui, i18n, lens, others);
}

/// Buttons that choose one of `kinds`; the one chosen before waits to be taken up again.
fn choose<'a>(
    ui: &mut Ui,
    i18n: &I18n,
    lens: &mut Lens,
    kinds: impl Iterator<Item = &'a KindLine>,
) {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::SM, space::XS);
        for k in kinds {
            let building = [("building", arg(building_name(i18n, &k.building)))];
            let label = i18n.tr_args("build-mend-choose", &building);
            let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
            let id = format!("build.choose.{}", k.building);
            if b.clicked() || keys::item(ui, 'R', id, &k.building, b.rect) {
                chosen = Some(k.kind);
            }
        }
    });
    if chosen.is_some() {
        let back = lens.back.or(lens.kind);
        lens.pick(chosen);
        lens.back = back;
    }
}

/// How much a state is short of, and what the building chosen does about it.
fn lack_lines(i18n: &I18n, l: &Lack) -> (String, Option<String>) {
    let good = ("good", arg(good_name(i18n, &l.good)));
    let (key, sum) = match l.when {
        When::Today => ("build-lack", l.today),
        _ => ("build-lack-queue", l.queue),
    };
    let sum = ("sum", arg(money_short(i18n, sum)));
    let part = ("share", arg(share(i18n, l.share)));
    let works = l.works.map(|n| match n {
        0 => i18n.tr("build-lack-covered"),
        n => i18n.tr_args("build-lack-works", &[("n", Arg::Num(f64::from(n)))]),
    });
    (i18n.tr_args(key, &[good, sum, part]), works)
}

/// The names of the buildings that make what a state is short of and go up in it.
fn fitting<'a>(view: &'a LensView, l: &'a Lack) -> impl Iterator<Item = &'a KindLine> {
    view.kinds.iter().filter(|k| l.makers.contains(&k.kind))
}

/// The state clicked that lacks what the building gives and does not take it: why, and what to
/// build there instead.
fn pinned(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens) {
    let i18n = src.i18n;
    let Some(view) = src.view.filter(|v| v.ask().kind == lens.kind) else {
        return;
    };
    let place = lens.pin.and_then(|s| view.place(s));
    let Some((p, l, why)) = place.and_then(|p| Some((p, p.short.as_ref()?, p.refusal?))) else {
        return;
    };
    let state = state_name(i18n, Some(src.world), p.state);
    let line = format!(
        "{state}: {}. {}.",
        lack_lines(i18n, l).0,
        work_text(i18n, why)
    );
    bf_ui_kit::warn(ui, &line);
    if l.makers.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("build-lack-nothing"));
    }
    choose(ui, i18n, lens, fitting(view, l));
}

/// What holds back the plants there are: to be said before more of them are built.
fn held(i18n: &I18n, k: &KindLine) -> Option<String> {
    let good = ("good", arg(good_name(i18n, k.good.as_deref()?)));
    Some(match k.held.as_ref()? {
        Why::NoWorkers(x) => {
            let args = [good, ("share", arg(share(i18n, *x)))];
            i18n.tr_args("build-held-workers", &args)
        }
        Why::NoInput(x, input) => {
            let args = [
                good,
                ("share", arg(share(i18n, *x))),
                ("input", arg(good_name(i18n, input))),
            ];
            i18n.tr_args("build-held-input", &args)
        }
        Why::Idle(_) | Why::Unsold | Why::NobodyAsks => i18n.tr_args("build-held-buyers", &[good]),
        Why::NobodyMakes | Why::AtLimit | Why::Dear => return None,
    })
}

fn notes(ui: &mut Ui, src: &Sources<'_>, kind: &KindLine, lot: &LotLine) {
    let i18n = src.i18n;
    if let Some(line) = held(i18n, kind) {
        bf_ui_kit::warn(ui, &line);
    }
    // The input that goes missing first, or the product that is in excess.
    let first = (lot.goods.iter())
        .filter(|g| !g.made)
        .filter_map(|g| Some((g.short?, &g.good)))
        .min_by_key(|(when, _)| *when);
    if let Some((when, good)) = first {
        let key = match when {
            When::Today => "build-warn-missing-today",
            When::Queue => "build-warn-missing-queue",
            When::Order => "build-warn-missing",
        };
        let good = arg(good_name(i18n, good));
        bf_ui_kit::warn(ui, &i18n.tr_args(key, &[("good", good)]));
    } else if kind.held.is_none()
        && let Some(g) = lot.goods.iter().find(|g| g.made)
        && g.balance.today < 0.0
        && g.balance.queue > 0.0
    {
        let good = arg(good_name(i18n, &g.good));
        bf_ui_kit::warn(ui, &i18n.tr_args("build-warn-glut", &[("good", good)]));
    }
    let state = arg(state_name(i18n, Some(src.world), lot.state));
    let n = lot.order.works.len();
    // The table is of the plants at full output.
    if n > 0 && lot.order.local.iter().any(|l| l.short(When::Order)) {
        bf_ui_kit::small(ui, &i18n.tr("build-lot-local-loss"));
    }
    if n == 0 {
        if let Some(why) = lot.order.refusal {
            bf_ui_kit::small(ui, &work_text(i18n, why));
        }
        return;
    }
    let cost = ("cost", arg(money_short(i18n, lot.cost)));
    let mut line = i18n.tr_args("build-lot-line", &[("state", state), ("n", count(n)), cost]);
    let when = |w: i64| ready(i18n, src.date, w);
    let ends = match lot.weeks {
        (Some(a), Some(b)) if when(a) == when(b) => {
            i18n.tr_args("build-lot-ready", &[("from", arg(when(a)))])
        }
        (Some(a), Some(b)) => i18n.tr_args(
            "build-lot-ready-many",
            &[("from", arg(when(a))), ("to", arg(when(b)))],
        ),
        _ => i18n.tr("build-lot-far"),
    };
    line = format!("{line}. {ends}.");
    if lot.private_before > 0 {
        let more = i18n.tr_args("build-lot-private", &[("n", count(lot.private_before))]);
        line = format!("{line} {more}.");
    }
    bf_ui_kit::small(ui, &line);
    if let Some(done) = lot.lifts {
        let done = arg(share(i18n, done));
        bf_ui_kit::small(ui, &i18n.tr_args("build-lot-lifts", &[("share", done)]));
    }
}

/// The colours of the map, in one row.
fn legend(ui: &mut Ui, i18n: &I18n) {
    use bf_ui_kit::palette::map as colors;
    bf_ui_kit::gap(ui, space::XS);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::SM, space::XS);
        let mark = vec2(16.0, 12.0);
        for (key, [r, g, b], hatched) in [
            ("build-legend-open", colors::BUILD_OPEN, false),
            ("build-legend-queued", colors::BUILD_QUEUED, false),
            ("build-legend-closed", colors::BUILD_CLOSED, true),
        ] {
            let at = bf_ui_kit::legend_item(ui, mark, &i18n.tr(key), "");
            sample(ui, at, [r, g, b], hatched);
        }
        let label = i18n.tr("build-legend-short");
        let at = bf_ui_kit::legend_item(ui, Vec2::splat(18.0), &label, "");
        let short = crate::map::build_marks::Short::Now;
        crate::map::build_marks::paint_short(ui.painter(), at.center(), short);
    });
}

/// What the state under the pointer says, beside the pointer.
fn slip(ui: &Ui, src: &Sources<'_>, lens: &Lens, state: u16, pointer: egui::Pos2, room: Rect) {
    const WIDTH: f32 = 340.0;
    let i18n = src.i18n;
    let Some(place) = src.view.and_then(|v| v.place(state)) else {
        return;
    };
    // On the side of the pointer with the most room, so that it covers what lies ahead the least.
    let right = pointer.x + 24.0 + WIDTH <= room.right();
    let x = if right {
        pointer.x + 24.0
    } else {
        pointer.x - 24.0 - WIDTH
    };
    egui::Area::new(egui::Id::NULL.with("bf-build-slip"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos2(x, pointer.y + 12.0))
        .constrain_to(room)
        .show(ui.ctx(), |ui| {
            bf_ui_kit::overlay(ui, |ui| {
                ui.set_width(WIDTH - space::LG * 2.0);
                ui.spacing_mut().item_spacing.y = space::XS;
                bf_ui_kit::heading(ui, &state_name(i18n, Some(src.world), state));
                let Some(_) = lens.kind else {
                    bf_ui_kit::small(ui, &i18n.tr("build-choose"));
                    return;
                };
                let has = u32::try_from(place.has).unwrap_or(0);
                let args = [
                    ("has", Arg::Num(f64::from(has))),
                    ("queued", arg(place.queued.to_string())),
                ];
                bf_ui_kit::small(ui, &i18n.tr_args("build-place-count", &args));
                if let Some(why) = place.refusal {
                    bf_ui_kit::warn(ui, &work_text(i18n, why));
                }
                if let Some(l) = &place.short {
                    let (line, works) = lack_lines(i18n, l);
                    bf_ui_kit::warn(ui, &line);
                    match (place.refusal, works) {
                        (None, Some(works)) => {
                            bf_ui_kit::body(ui, &works);
                        }
                        (Some(_), _) => elsewhere(ui, src, l),
                        _ => {}
                    }
                }
                let lot = lot_of(src, lens).filter(|l| l.state == state);
                let Some(lot) = lot else {
                    return;
                };
                local(ui, i18n, lot);
                let n = lot.order.works.len();
                if n == 0 {
                    return;
                }
                let click = [("n", count(n))];
                bf_ui_kit::body(ui, &i18n.tr_args("build-place-click", &click));
                if lot.top && !lot.occupied {
                    bf_ui_kit::small(ui, &i18n.tr("build-place-top"));
                }
                if n < usize::from(lot.lot) {
                    let args = [("n", arg(n.to_string()))];
                    bf_ui_kit::warn(ui, &i18n.tr_args("build-place-fewer", &args));
                }
            });
        });
}

/// In a state that refuses the building: the others that give it what it lacks.
fn elsewhere(ui: &mut Ui, src: &Sources<'_>, l: &Lack) {
    let i18n = src.i18n;
    let kinds = src.view.into_iter().flat_map(|v| fitting(v, l));
    let names: Vec<String> = kinds.map(|k| building_name(i18n, &k.building)).collect();
    if names.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("build-lack-nothing"));
    } else {
        let args = [("buildings", arg(names.join(", ")))];
        bf_ui_kit::body(ui, &i18n.tr_args("build-lack-serves", &args));
    }
}

/// How much of the transport and of the electricity of the state its plants use.
fn local(ui: &mut Ui, i18n: &I18n, lot: &LotLine) {
    let rows: Vec<(String, Figures)> = (lot.local.iter().zip(&lot.order.local))
        .map(|((key, _), line)| {
            let cells = [When::Today, When::Queue, When::Order].map(|when| {
                let (asked, there) = line.use_of(when);
                let text = if there > 1e-9 {
                    share(i18n, asked / there)
                } else if asked > 1e-9 {
                    i18n.tr("build-no-supply")
                } else {
                    "—".into()
                };
                (text, line.short(when))
            });
            (good_name(i18n, key), cells)
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    draw(ui, i18n, &i18n.tr("build-table-state"), &rows);
    match lot.order.fits {
        Some(n @ 1..) => {
            let n = [("n", Arg::Num(n as f64))];
            bf_ui_kit::small(ui, &i18n.tr_args("build-lot-fits", &n));
        }
        Some(_) => {
            bf_ui_kit::warn(ui, &i18n.tr("build-lot-fits-none"));
        }
        None => {}
    }
}

/// Works of a building that follow one another in the queue, in one state or in many.
struct Group<'a> {
    run: Run,
    /// Place of the first, from zero.
    from: usize,
    rows: &'a [WorkRow],
    name: String,
    /// The state, or how many they are.
    state: String,
}

impl Group<'_> {
    fn many(&self) -> bool {
        self.run.0 == MANY
    }

    /// The keys a move takes: all of them, or the first alone.
    fn keys(&self, whole: bool) -> Vec<WorkKey> {
        let n = if whole { self.rows.len() } else { 1 };
        self.rows.iter().take(n).map(|r| r.key).collect()
    }

    /// The keys taken out of the queue: all of them, or the last alone, the least advanced. The
    /// first may have points paid, and its key be another.
    fn leaving(&self, whole: bool) -> Vec<WorkKey> {
        let n = if whole { self.rows.len() } else { 1 };
        self.rows.iter().rev().take(n).map(|r| r.key).collect()
    }

    /// The most paid of the works [`Self::leaving`] takes, 0–1.
    fn paid(&self, whole: bool) -> f64 {
        let n = if whole { self.rows.len() } else { 1 };
        let done = self.rows.iter().rev().take(n).map(|r| r.progress);
        done.fold(0.0, f64::max)
    }
}

/// The works that follow one another: of a building in a state or, where `joined`, of a building
/// whatever the state.
fn groups<'a>(src: &Sources<'a>, rows: &'a [WorkRow], joined: bool) -> Vec<Group<'a>> {
    let mut seen = std::collections::BTreeMap::<(u32, u16), usize>::new();
    let mut from = 0;
    let alike = |a: &WorkRow, b: &WorkRow| {
        a.key.kind == b.key.kind
            && (joined || a.key.region == b.key.region)
            && a.stopped == b.stopped
    };
    (rows.chunk_by(alike))
        .map(|rows| {
            let key = rows[0].key;
            let states: std::collections::BTreeSet<u32> =
                rows.iter().map(|r| r.key.region).collect();
            let (region, state) = match states.len() {
                1 => {
                    let name = state_name(src.i18n, Some(src.world), rows[0].state);
                    (key.region, name)
                }
                n => {
                    let n = [("n", count(n))];
                    (MANY, src.i18n.tr_args("build-queue-states", &n))
                }
            };
            let nth = seen.entry((region, key.kind)).or_default();
            let group = Group {
                run: (region, key.kind, *nth),
                from,
                rows,
                name: building_name(src.i18n, &rows[0].building),
                state,
            };
            *nth += 1;
            from += rows.len();
            group
        })
        .collect()
}

/// The states of works in many of them, in the order of the queue.
fn inside<'a>(src: &Sources<'a>, g: &Group<'a>) -> Vec<Group<'a>> {
    let mut all = groups(src, g.rows, false);
    for one in &mut all {
        one.from += g.from;
    }
    all
}

/// The place, among the works left without them, of those of `group` put before the place `to`.
fn without(group: &Group<'_>, n: usize, to: usize) -> usize {
    let taken = (group.from..group.from + n).filter(|i| *i < to).count();
    to - taken
}

/// The public queue.
fn queue(ui: &mut Ui, src: &Sources<'_>, lens: &mut Lens, out: &mut Shut) {
    let i18n = src.i18n;
    let rows = src.works.map_or(&[][..], |w| &w.rows);
    let needle = folded(lens.queue_search.trim());
    // Looked at by state, each state has its row.
    let whole = needle.is_empty() && lens.queue_state.is_none() && lens.shown == Shown::Place;
    let groups = groups(src, rows, whole);
    let mut shown: Vec<&Group<'_>> = (groups.iter())
        .filter(|g| lens.queue_state.is_none_or(|s| g.rows[0].state == s))
        .filter(|g| {
            needle.is_empty()
                || folded(&g.name).contains(&needle)
                || folded(&g.state).contains(&needle)
        })
        .collect();
    let end = |g: &Group<'_>| g.rows.last().and_then(|r| r.weeks).unwrap_or(i64::MAX);
    match lens.shown {
        Shown::Place => {}
        Shown::State => shown.sort_by(|a, b| a.state.cmp(&b.state)),
        Shown::Name => shown.sort_by(|a, b| a.name.cmp(&b.name)),
        Shown::End => shown.sort_by_key(|g| end(g)),
    }
    titled(ui, &i18n.tr("build-queue-title"), |ui| {
        let n: usize = shown.iter().map(|g| g.rows.len()).sum();
        let args = [
            ("n", arg(n.to_string())),
            ("total", arg(rows.len().to_string())),
        ];
        bf_ui_kit::small(ui, &i18n.tr_args("build-queue-shown", &args));
    });
    if let Some(w) = src.works {
        match super::works::bottleneck_line(i18n, w) {
            Some(line) if !rows.is_empty() => {
                bf_ui_kit::warn(ui, &line);
            }
            _ if !rows.is_empty() => {
                let pace = [("share", arg(share(i18n, w.pace)))];
                bf_ui_kit::small(ui, &i18n.tr_args("build-queue-pace", &pace));
            }
            _ => {}
        }
    }
    if rows.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("build-queue-empty"));
        return;
    }
    let width = ui.available_width();
    let field = bf_ui_kit::text_field(ui, &mut lens.queue_search, width);
    hint(
        ui,
        &field,
        &lens.queue_search,
        &i18n.tr("build-search-queue"),
    );
    if keys::single(ui, "build.queue.search", 'F', field.rect) {
        field.request_focus();
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        let half = (width - space::XS) / 2.0;
        let ids: std::collections::BTreeSet<u16> = rows.iter().map(|r| r.state).collect();
        let mut states: Vec<(Option<u16>, String)> = (ids.into_iter())
            .map(|id| (Some(id), state_name(i18n, Some(src.world), id)))
            .collect();
        states.sort_by(|a, b| a.1.cmp(&b.1));
        states.insert(0, (None, i18n.tr("build-queue-state-all")));
        // The works of the state shown are over: the whole queue again.
        if !states.iter().any(|(s, _)| *s == lens.queue_state) {
            lens.queue_state = None;
        }
        let now = lens.queue_state;
        let label = name_of(&states, now);
        if let Some(s) = choice(ui, ("queue-state", 'E'), &label, "", half, now, &states) {
            lens.queue_state = s;
        }
        let orders = [
            (Shown::Place, i18n.tr("build-queue-by-place")),
            (Shown::State, i18n.tr("build-queue-by-state")),
            (Shown::Name, i18n.tr("build-queue-by-name")),
            (Shown::End, i18n.tr("build-queue-by-end")),
        ];
        let label = name_of(&orders, lens.shown);
        let tip = i18n.tr("build-queue-by-tip");
        let now = lens.shown;
        if let Some(o) = choice(ui, ("queue-order", 'Q'), &label, &tip, half, now, &orders) {
            lens.shown = o;
        }
    });
    let page = super::list_tools::paged(ui, i18n, "build-works", shown.len(), None);
    // The foot keeps its room under the list.
    let ordered = src.works.is_some_and(|w| w.ordered);
    let foot = if ordered { 58.0 } else { 26.0 };
    let list = ui.available_rect_before_wrap();
    let list = list.with_max_y(list.bottom() - foot);
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        dossier::scroll(ui, "build-works", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if shown.is_empty() {
                bf_ui_kit::muted(ui, &i18n.tr("build-queue-none-found"));
            }
            let mut places: Vec<(Rect, usize, usize)> = Vec::new();
            for g in &shown[page] {
                let row = run(ui, src, lens, g, rows.len(), out);
                places.push((row, g.from, g.rows.len()));
            }
            let moved = lens.dragged.and_then(|d| shown.iter().find(|g| g.run == d));
            match moved {
                Some(g) => drop_at(ui, lens, g, &places, out),
                None => lens.dragged = None,
            }
        });
    });
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(Rect::from_min_max(
            pos2(list.left(), list.bottom() + space::XS),
            pos2(list.right(), list.bottom() + foot),
        )),
        |ui| {
            let cost = src.works.map_or(0.0, WorksView::cost_left);
            let total = i18n.tr_args("build-queue-total", &[("n", count(rows.len()))]);
            let left = [("cost", arg(money_short(i18n, cost)))];
            let line = format!("{total} · {}", i18n.tr_args("build-queue-cost", &left));
            bf_ui_kit::small(ui, &line);
            if ordered {
                let label = i18n.tr("build-queue-arrival");
                let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
                out.arrival |= b.clicked() || keys::single(ui, "build.queue.arrival", 'A', b.rect);
            }
        },
    );
}

/// A row being dragged: the mark of where it lands, and the order when it is let go.
fn drop_at(
    ui: &Ui,
    lens: &mut Lens,
    group: &Group<'_>,
    places: &[(Rect, usize, usize)],
    out: &mut Shut,
) {
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let (Some(pointer), Some(last)) = (pointer, places.last()) else {
        lens.dragged = None;
        return;
    };
    let under = places.iter().find(|(r, ..)| pointer.y < r.center().y);
    let (y, to) = under.map_or_else(
        || (last.0.bottom(), last.1 + last.2),
        |(r, from, _)| (r.top(), *from),
    );
    if ui.input(|i| i.pointer.any_down()) {
        landing(ui, last.0.x_range(), y);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        // Near an edge of the list, it goes on under the row.
        let view = ui.clip_rect();
        let push = if pointer.y < view.top() + 24.0 {
            8.0
        } else if pointer.y > view.bottom() - 24.0 {
            -8.0
        } else {
            0.0
        };
        if push != 0.0 {
            ui.scroll_with_delta(vec2(0.0, push));
            ui.ctx().request_repaint();
        }
        return;
    }
    lens.dragged = None;
    let n = group.rows.len();
    let to = without(group, n, to);
    if to != group.from {
        out.orders.push(BuildOrder::Move {
            keys: group.keys(true),
            from: group.from,
            to,
        });
    }
}

/// One run of works, and its actions while it is open; where its row stands.
fn run(
    ui: &mut Ui,
    src: &Sources<'_>,
    lens: &mut Lens,
    g: &Group<'_>,
    total: usize,
    out: &mut Shut,
) -> Rect {
    let i18n = src.i18n;
    let n = g.rows.len();
    let place = format!("{}º", g.from + 1);
    let place = if i18n.locale() == bf_i18n::Locale::En {
        (g.from + 1).to_string()
    } else {
        place
    };
    let state = ("state", arg(g.state.clone()));
    let times = ("n", arg(n.to_string()));
    let first = &g.rows[0];
    let detail = if first.stopped {
        i18n.tr_args("build-queue-stopped", &[state, times])
    } else if first.progress >= 0.005 && !g.many() {
        let done = ("share", arg(share(i18n, first.progress)));
        i18n.tr_args("build-queue-done", &[state, times, done])
    } else {
        i18n.tr_args("build-queue-count", &[state, times])
    };
    let end = match g.rows.last().and_then(|r| r.weeks) {
        Some(w) => month(i18n, src.date, w),
        None if first.stopped => "—".into(),
        None => i18n.tr("works-ready-far"),
    };
    let open = lens.open == Some(g.run);
    let row = QueueRow {
        place: &place,
        name: &g.name,
        detail: &detail,
        end: &end,
        open,
        grip: lens.shown == Shown::Place && total > n,
    };
    let tip = i18n.tr("build-queue-grip");
    let shown = ui.push_id(g.run, |ui| row.show(ui, &tip)).inner;
    let at = shown.row.rect;
    let id = format!("build.run.{}.{}.{}", g.run.0, g.run.1, g.run.2);
    if shown.row.clicked() || keys::item(ui, 'R', id, &g.name, at) {
        lens.open = (!open).then_some(g.run);
        lens.inner = None;
        lens.whole = true;
        lens.drop = None;
        lens.to.clear();
    }
    if shown.grip.is_some_and(|r| r.drag_started()) {
        lens.dragged = Some(g.run);
    }
    if lens.open == Some(g.run) {
        bf_ui_kit::gap(ui, space::XS);
        actions(ui, src, lens, g, total, out);
        if g.many() && lens.inner.is_none() {
            bf_ui_kit::small(ui, &i18n.tr("build-queue-inside"));
        }
        bf_ui_kit::gap(ui, space::XS);
        if g.many() {
            for one in inside(src, g) {
                state_row(ui, src, lens, &one, total, out);
            }
        }
        bf_ui_kit::gap(ui, space::SM);
    }
    at
}

/// A state of works in many of them, and what can be done with those of it alone.
fn state_row(
    ui: &mut Ui,
    src: &Sources<'_>,
    lens: &mut Lens,
    g: &Group<'_>,
    total: usize,
    out: &mut Shut,
) {
    let i18n = src.i18n;
    let args = [
        ("state", arg(g.state.clone())),
        ("n", arg(g.rows.len().to_string())),
    ];
    let label = i18n.tr_args("build-queue-count", &args);
    let end = match g.rows.last().and_then(|r| r.weeks) {
        Some(w) => month(i18n, src.date, w),
        None if g.rows[0].stopped => "—".into(),
        None => i18n.tr("works-ready-far"),
    };
    let open = lens.inner == Some(g.run);
    let words = format!("{label} · {end}");
    let entry = if open {
        Button::secondary(&words)
    } else {
        Button::ghost(&words)
    };
    let b = (entry.size(ButtonSize::Small).align_left())
        .width(ui.available_width())
        .show(ui);
    let id = format!("build.state.{}.{}.{}", g.run.0, g.run.1, g.run.2);
    if b.clicked() || keys::item(ui, 'R', id, &g.state, b.rect) {
        lens.inner = (!open).then_some(g.run);
        lens.whole = true;
        lens.drop = None;
        lens.to.clear();
    }
    if lens.inner == Some(g.run) {
        actions(ui, src, lens, g, total, out);
        bf_ui_kit::gap(ui, space::XS);
    }
}

/// What can be done with a run: one of its works or all, to the top, up, down, to a place, out.
fn actions(
    ui: &mut Ui,
    src: &Sources<'_>,
    lens: &mut Lens,
    g: &Group<'_>,
    total: usize,
    out: &mut Shut,
) {
    let i18n = src.i18n;
    // Of the works in many states, those of the state open have the actions.
    if g.many() && lens.inner.is_some() {
        return;
    }
    ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
    let n = g.rows.len();
    if n > 1 {
        let all = i18n.tr_args("build-queue-all", &[("n", arg(n.to_string()))]);
        let options = [(true, all), (false, i18n.tr("build-queue-one"))];
        let (changed, rects) = bf_ui_kit::segmented_rects(ui, &mut lens.whole, &options);
        for (whole, rect) in [true, false].into_iter().zip(rects) {
            let id = format!("build.run.whole.{whole}");
            if keys::item(ui, 'M', id, if whole { "all" } else { "1" }, rect) {
                lens.whole = whole;
            }
        }
        if changed {
            lens.drop = None;
        }
    }
    let whole = lens.whole || n == 1;
    let taken = if whole { n } else { 1 };
    let mut go = |to: usize| {
        out.orders.push(BuildOrder::Move {
            keys: g.keys(whole),
            from: g.from,
            to,
        });
    };
    let small = |ui: &mut Ui, key: &str, on: bool, letter: char| {
        let label = i18n.tr(key);
        let b = Button::secondary(&label).size(ButtonSize::Small);
        let b = b.enabled(on).show(ui);
        on && (b.clicked() || keys::item(ui, 'M', key.to_owned(), &letter.to_string(), b.rect))
    };
    let rest = total - taken;
    let mut moved = false;
    ui.horizontal_wrapped(|ui| {
        if small(ui, "build-queue-top", g.from > 0, 'T') {
            go(0);
            moved = true;
        }
        if small(ui, "build-queue-up", g.from > 0, 'U') {
            go(g.from - 1);
            moved = true;
        }
        if small(ui, "build-queue-down", g.from < rest, 'D') {
            go(g.from + 1);
            moved = true;
        }
    });
    if rest > 0 {
        ui.horizontal(|ui| {
            bf_ui_kit::small(ui, &i18n.tr("build-queue-move"));
            let field = bf_ui_kit::text_field(ui, &mut lens.to, 64.0);
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let to = lens.to.trim().parse::<usize>().ok().filter(|t| *t > 0);
            if small(ui, "build-queue-move-go", to.is_some(), 'G') || (entered && to.is_some()) {
                go((to.unwrap_or(1) - 1).min(rest));
                moved = true;
            }
        });
    }
    if moved {
        // The run stands elsewhere now, maybe joined to another.
        lens.open = None;
        lens.inner = None;
    }
    if g.many() {
        // Taken out state by state: a click never empties the queue of a whole country.
        return;
    }
    let paid = g.paid(whole);
    let sure = lens.drop == Some(g.run);
    if sure {
        let paid = [("share", arg(share(i18n, paid)))];
        bf_ui_kit::warn(ui, &i18n.tr_args("build-queue-drop-paid", &paid));
    }
    let label = i18n.tr(if sure {
        "build-queue-drop-sure"
    } else {
        "build-queue-drop"
    });
    let b = Button::danger(&label).size(ButtonSize::Small).show(ui);
    if b.clicked() || keys::item(ui, 'M', "build.run.drop".into(), "x", b.rect) {
        if paid > 0.0 && !sure {
            lens.drop = Some(g.run);
        } else {
            out.orders.push(BuildOrder::Drop {
                keys: g.leaving(whole),
            });
            lens.drop = None;
            lens.inner = None;
            if lens.open == Some(g.run) {
                lens.open = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laplace_schelling::Fixed;

    fn row(points: i64, progress: f64) -> WorkRow {
        WorkRow {
            key: WorkKey {
                region: 1,
                kind: 2,
                method: 0,
                points: Fixed::from_int(points),
            },
            building: "port".into(),
            state: 1,
            category: None,
            progress,
            points: (0.0, 0.0),
            weeks: None,
            weeks_full: 0,
            cost_left: 0.0,
            fixed: false,
            stopped: false,
        }
    }

    /// The cost of a work changes with the months, so works shown together may have other keys:
    /// one taken out is the last, whose points were asked about, never the first under way.
    #[test]
    fn one_work_taken_out_is_the_least_advanced() {
        let rows = [row(100, 0.6), row(120, 0.0)];
        let group = Group {
            run: (1, 2, 0),
            from: 0,
            rows: &rows,
            name: String::new(),
            state: String::new(),
        };
        assert_eq!(group.leaving(false), [rows[1].key]);
        assert_eq!(group.paid(false), 0.0);
        assert_eq!(group.leaving(true).len(), 2);
        assert_eq!(group.paid(true), 0.6);
        assert_eq!(group.keys(false), [rows[0].key]);
    }
}
