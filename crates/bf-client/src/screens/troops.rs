//! The troops' screen, over the map: on the left the places men stand in, the one that needs the
//! player first; beside each front on the map the same place in short; at the foot how many are
//! chosen at a time and what is chosen. Choosing men and clicking a place, on the map or in the
//! list, sends them there; pointing at it says first what the order does to every place it
//! touches, when they arrive and what holds them back.
//!
//! The figures are the simulation's (`crate::troops_view`, `crate::troops_plan`). An order that
//! leaves a front with nobody, or men with no date of arrival, asks a second step.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::contingents::{
    COHESION_WEEKS, CountryContingents, MOST, NAME_CHARS, Refusal, SIZES,
};
use bf_sim::war::fronts::Place;
use bf_sim::war::moves::Destination;
use bf_ui_kit::build::{TableRow, table};
use bf_ui_kit::list::folded;
use bf_ui_kit::seals::{GroupRow, Plate, Tone, UnitRow, lead};
use bf_ui_kit::tokens::{control, space};
use bf_ui_kit::{Button, ButtonSize, dossier, ink, palette};
use egui::{Align, Color32, Layout, Pos2, Rect, Ui, pos2, vec2};
use laplace_schelling::calendar::Date;

use super::fronts::{self, FrontsUi, state_name};
use super::map_pick::{Purpose, Request};
use crate::fronts_view::{Arrival, FrontRow, FrontsView, days_until};
use crate::hud::GAP;
use crate::keys::{self, Tip};
use crate::map::front_lines::Target;
use crate::map::{Camera, MapData, MapView};
use crate::text::{country_name, date_short, share_text};
use crate::troops_plan::{Ask, Holds, Plan, Plans};
use crate::troops_view::{
    Alike, Card, Density, Group, Sign, Size, Spot, Unit, cards, changes, groups, reserve_a_week,
    units,
};
use crate::war_view::WarView;
use crate::world::World;

/// From this width of screen on, the panel is wider.
const WIDE: f32 = 1500.0;
/// The room of the places with no line on the map.
const TRAY: f32 = 230.0;
/// The parts a contingent is cut into from here.
const PARTS: [u8; 3] = [2, 3, 4];

/// How many a click on "choose" takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Step {
    #[default]
    One,
    Five,
    Ten,
    All,
    /// The number in the field.
    Typed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Order {
    #[default]
    Cohesion,
    Men,
    Number,
}

/// Those a click on "choose" took from a group: the step may still change how many.
#[derive(Clone, Debug)]
struct Armed {
    at: Spot,
    alike: Alike,
    n: usize,
}

/// The last order given here.
#[derive(Clone, Debug)]
struct Sent {
    ids: BTreeSet<u32>,
    to: Spot,
}

/// What the screen keeps between frames.
#[derive(Clone, Debug, Default)]
pub struct Lens {
    /// The place open in the panel, and the group of it open one by one.
    pub open: Option<Spot>,
    alike: Option<Alike>,
    /// Those on their way are open.
    coming: bool,
    /// The places to send to are open.
    sending: bool,
    pub chosen: BTreeSet<u32>,
    armed: Option<Armed>,
    step: Step,
    typed: String,
    /// The place an order waits for its second step to go to.
    confirm: Option<Spot>,
    search: String,
    order: Order,
    page: usize,
    anchor: Option<u32>,
    naming: Option<(u32, String)>,
    goal: Option<(u8, String)>,
    disband: bool,
    last: Option<Sent>,
    /// The army the last order was given on: until the simulation answers with another, those
    /// sent still stand in it where they stood.
    gone: Option<(Arc<FrontsView>, BTreeSet<u32>)>,
    strip_height: Option<f32>,
    /// The question last sent.
    pub sent: Option<Ask>,
    /// The map is still to frame the fronts.
    pub to_frame: bool,
    /// Drawing a front, its objective and what waits for a second step.
    pub fronts: FrontsUi,
    /// Where each theatre stands on the map, worked out again with each reading of the army.
    stands: BTreeMap<u8, Option<Pos2>>,
    stands_of: Option<Arc<FrontsView>>,
}

impl Lens {
    pub fn new(open: Option<Spot>) -> Self {
        Self {
            open,
            ..Self::default()
        }
    }

    /// Opened again as it was left, or as `new` asks: what a front has half drawn is kept unless
    /// `new` brings its own.
    pub fn again(self, mut new: Self) -> Self {
        let asked = &new.fronts;
        let fresh = new.open.is_none() && asked.draft.is_none() && asked.pick.is_none();
        let mut lens = if fresh {
            self
        } else {
            if new.fronts.draft.is_none() {
                new.fronts.draft = self.fronts.draft;
            }
            new
        };
        (lens.sent, lens.gone, lens.to_frame) = (None, None, true);
        lens
    }

    /// The states of a front were chosen on the map: its list opens, to be saved.
    pub fn drawn(&mut self, draft: fronts::Draft) {
        self.go(draft.front.map(Spot::Front));
        self.fronts.draft = Some(draft);
        self.fronts.show_draft = true;
    }

    /// The objective of `front` was chosen on the map.
    pub fn aimed(&mut self, front: u32, state: u16) {
        self.go(Some(Spot::Front(front)));
        self.fronts.objective = Some((front, state));
    }

    pub fn strip_height(&self) -> Option<f32> {
        self.strip_height
    }

    /// The question to send: the journeys of those chosen.
    pub fn ask(&self) -> Option<Ask> {
        let ids = self.chosen.clone();
        (!ids.is_empty()).then_some(Ask { ids })
    }

    /// Opens a place of the list.
    fn go(&mut self, to: Option<Spot>) {
        self.open = to;
        (self.alike, self.coming, self.sending) = (None, false, false);
        (self.confirm, self.goal, self.disband) = (None, None, false);
        self.list_again();
    }

    fn list_again(&mut self) {
        (self.page, self.anchor, self.naming) = (0, None, None);
        self.search.clear();
    }

    fn clear(&mut self) {
        self.chosen.clear();
        (self.armed, self.confirm, self.disband) = (None, None, false);
        self.sending = false;
    }

    /// Whether an order waits for its second step.
    fn asking(&self) -> bool {
        self.confirm.is_some() || (self.disband && !self.chosen.is_empty())
    }

    /// One level up; false at the first, with nothing chosen.
    pub fn back(&mut self) -> bool {
        if self.confirm.take().is_some() || std::mem::take(&mut self.disband) {
            return true;
        }
        if self.fronts.draft.take().is_some() || self.fronts.settle() {
            return true;
        }
        if std::mem::take(&mut self.sending) {
            return true;
        }
        if self.alike.take().is_some() {
            self.list_again();
            return true;
        }
        if !self.chosen.is_empty() {
            self.clear();
            return true;
        }
        let open = self.open.is_some() || self.coming;
        self.go(None);
        open
    }

    /// Drops what the army no longer has.
    fn keep(&mut self, v: &Arc<FrontsView>, units: &[Unit<'_>]) {
        if self
            .gone
            .as_ref()
            .is_some_and(|(at, _)| !Arc::ptr_eq(at, v))
        {
            self.gone = None;
        }
        let free: BTreeSet<u32> = (units.iter())
            .filter(|u| u.free() && !self.is_gone(u.row.id))
            .map(|u| u.row.id)
            .collect();
        self.chosen.retain(|id| free.contains(id));
        if self.chosen.is_empty() {
            (self.confirm, self.disband) = (None, false);
        }
        if let Some(Spot::Front(id)) = self.open
            && v.front(id).is_none()
        {
            self.go(None);
        }
        let named = |id: u32| units.iter().any(|u| u.row.id == id);
        if self.naming.as_ref().is_some_and(|n| !named(n.0)) {
            self.naming = None;
        }
    }

    fn is_gone(&self, id: u32) -> bool {
        (self.gone.as_ref()).is_some_and(|(_, ids)| ids.contains(&id))
    }

    fn amount(&self) -> usize {
        match self.step {
            Step::One => 1,
            Step::Five => 5,
            Step::Ten => 10,
            Step::All => usize::MAX,
            Step::Typed => self.typed.trim().parse().unwrap_or(0),
        }
    }

    /// Takes the next of a group, as many as the step says.
    fn take(&mut self, at: &Spot, g: &Group) {
        let n = self.amount();
        let next: Vec<u32> = (g.ids.iter().copied())
            .filter(|id| !self.chosen.contains(id) && !self.is_gone(*id))
            .take(n)
            .collect();
        let before = (self.armed.take())
            .filter(|a| a.at == *at && a.alike == g.alike)
            .map_or(0, |a| a.n);
        self.armed = Some(Armed {
            at: at.clone(),
            alike: g.alike.clone(),
            n: before + next.len(),
        });
        self.chosen.extend(next);
        self.confirm = None;
    }

    /// The step changed: those of the group chosen last become as many as it says.
    fn restep(&mut self, units: &[Unit<'_>]) {
        let n = self.amount();
        let Some(a) = self.armed.clone().filter(|_| n > 0) else {
            return;
        };
        let all = groups(units, &a.at);
        let Some(g) = all.iter().find(|g| g.alike == a.alike) else {
            return;
        };
        for id in &g.ids {
            self.chosen.remove(id);
        }
        self.armed = None;
        self.take(&a.at, g);
    }

    /// The same number of the same group stands ready again after an order.
    fn rearm(&mut self, units: &[Unit<'_>]) {
        let Some(a) = self.armed.clone() else {
            return;
        };
        let all = groups(units, &a.at);
        let next: Vec<u32> = (all.iter().filter(|g| g.alike == a.alike))
            .flat_map(|g| g.ids.iter().copied())
            .filter(|id| !self.is_gone(*id))
            .take(a.n)
            .collect();
        self.armed = (!next.is_empty()).then_some(Armed { n: next.len(), ..a });
        self.chosen.extend(next);
    }

    /// Toggles one of the list; with Shift, all from the last one to it.
    fn mark(&mut self, id: u32, list: &[u32], range: bool) {
        let place = |id: u32| list.iter().position(|x| *x == id);
        match (self.anchor.filter(|_| range).and_then(place)).zip(place(id)) {
            Some((a, b)) => self.chosen.extend(&list[a.min(b)..=a.max(b)]),
            None if self.chosen.contains(&id) => {
                self.chosen.remove(&id);
            }
            None => {
                self.chosen.insert(id);
            }
        }
        self.anchor = Some(id);
        (self.armed, self.confirm, self.disband) = (None, None, false);
        self.naming = None;
    }
}

pub struct Sources<'a> {
    pub i18n: &'a I18n,
    pub world: &'a World,
    pub map: &'a MapData,
    pub view: &'a MapView,
    pub map_rect: Rect,
    pub army: Option<&'a Arc<FrontsView>>,
    pub war: Option<&'a WarView>,
    pub plans: Option<&'a Plans>,
    pub date: Date,
    /// The rule of the goals of the theatres is on.
    pub goals: bool,
    /// The line the player clicked on the map, with the enemy across it, and the front the
    /// pointer is on.
    pub clicked: Option<(Target, Option<String>)>,
    pub over: Option<Target>,
}

#[derive(Default)]
pub struct Shut {
    pub commands: Vec<GameCommand>,
    /// A command that leaves line uncovered was confirmed: a restore point first.
    pub gap: bool,
    pub close: bool,
    pub frame: Option<Vec<u16>>,
    pub peace: Option<String>,
}

/// Where the parts of the screen stand on `screen`, under the HUD's `panels`.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub panel: Rect,
    pub strip: Rect,
    /// The map left between them.
    pub map: Rect,
}

pub fn places(screen: Rect, panels: &[Rect], strip: Option<f32>) -> Places {
    let area = screen.shrink(GAP);
    let left = if screen.width() >= WIDE { 340.0 } else { 300.0 };
    let under = |from: f32, to: f32| {
        (panels.iter())
            .filter(|p| p.right() > from && p.left() < to && p.center().y < screen.center().y)
            .fold(area.top(), |y, p| y.max(p.bottom() + GAP))
    };
    let panel = Rect::from_min_max(
        pos2(area.left(), under(area.left(), area.left() + left)),
        pos2(area.left() + left, area.bottom()),
    );
    let from = panel.right() + GAP;
    let height = strip.unwrap_or(92.0);
    let strip = Rect::from_min_max(pos2(from, area.bottom() - height), area.max);
    let map = Rect::from_min_max(
        pos2(from, under(from, area.right())),
        pos2(area.right(), strip.top() - GAP),
    );
    Places { panel, strip, map }
}

fn arg(s: impl Into<String>) -> Arg<'static> {
    Arg::String(s.into())
}

fn count(n: usize) -> Arg<'static> {
    Arg::Num(n as f64)
}

/// What every part of the screen reads.
struct Frame<'a> {
    src: &'a Sources<'a>,
    v: &'a Arc<FrontsView>,
    units: Vec<Unit<'a>>,
    cards: Vec<Card>,
    /// The journeys of those chosen, once read.
    plans: Option<&'a Plans>,
}

impl Frame<'_> {
    fn tr(&self, id: &str) -> String {
        self.src.i18n.tr(id)
    }

    fn with(&self, id: &str, args: &[(&str, Arg<'_>)]) -> String {
        self.src.i18n.tr_args(id, args)
    }

    fn men(&self, n: u64) -> String {
        self.src.i18n.compact_short(n as f64)
    }

    fn whole(&self, n: u64) -> String {
        self.src.i18n.int(n as i64)
    }

    fn share(&self, x: f64) -> String {
        share_text(self.src.i18n, x, 0)
    }

    /// "5 contingents", or divisions.
    fn count(&self, n: usize) -> String {
        self.with("troops-count", &[("n", count(n)), fronts::army(self.v)])
    }

    fn card(&self, at: &Spot) -> Option<&Card> {
        self.cards.iter().find(|c| c.at == *at)
    }

    /// The state with most of a front's line: it names the front.
    fn chief(&self, f: &FrontRow) -> Option<u16> {
        let km = |s: &u16| {
            let of = self.v.line.iter().filter(|l| l.state == *s);
            of.map(|l| l.km).sum::<f64>()
        };
        (f.states.iter())
            .max_by(|a, b| km(a).total_cmp(&km(b)).then(b.cmp(a)))
            .copied()
    }

    fn name(&self, at: &Spot) -> String {
        let i18n = self.src.i18n;
        match at {
            Spot::Gap(e) => self.with("troops-gap", &[("enemy", arg(country_name(i18n, e)))]),
            Spot::Front(id) => {
                let Some(f) = self.v.front(*id) else {
                    return self.tr("fronts-place-gone");
                };
                match self.chief(f) {
                    Some(s) => state_name(i18n, Some(self.src.world), s),
                    None => {
                        let enemy = arg(country_name(i18n, &f.enemy));
                        self.with("troops-over", &[("enemy", enemy)])
                    }
                }
            }
            Spot::Theatre(t) => match self.v.theatres.get(usize::from(*t)) {
                Some(key) => self.tr(&format!("theatre-{key}")),
                None => String::new(),
            },
            Spot::Reserve => self.tr("troops-reserve"),
            Spot::Idle => self.tr("troops-idle"),
        }
    }

    /// The whole name of a place, where the short one leaves something out.
    fn tip(&self, at: &Spot) -> Option<String> {
        match at {
            Spot::Front(id) => Some(fronts::place_name(self.src.i18n, self.v, Place::Front(*id))),
            Spot::Reserve => Some(self.tr("troops-reserve-tip")),
            Spot::Idle => Some(self.tr("troops-idle-tip")),
            Spot::Gap(_) | Spot::Theatre(_) => None,
        }
    }

    fn tint(&self, at: &Spot) -> Color32 {
        match at {
            Spot::Gap(_) => palette::fill(palette::map::UNCOVERED),
            Spot::Front(id) => {
                let colour = self.v.front(*id).map(|f| palette::map::FRONTS[f.colour]);
                palette::fill(colour.unwrap_or(palette::map::UNCOVERED))
            }
            _ => palette::map::label_ink(150),
        }
    }

    fn figure(&self, c: &Card, map: bool) -> String {
        if matches!(c.at, Spot::Gap(_)) {
            let km = arg(self.src.i18n.int(c.km.round() as i64));
            return self.with("troops-gap-km", &[("km", km)]);
        }
        let men = ("men", arg(self.men(c.men)));
        match c.enemy {
            Some(e) => {
                let id = if map {
                    "troops-sides-map"
                } else {
                    "troops-sides"
                };
                self.with(id, &[men, ("enemy", arg(self.men(e)))])
            }
            None => self.men(c.men),
        }
    }

    fn sign(&self, c: &Card) -> Option<String> {
        Some(match c.sign? {
            Sign::Uncovered => return None,
            Sign::Empty => self.tr("troops-sign-empty"),
            Sign::Over => self.tr("troops-sign-over"),
            Sign::LostGround { reinforced: true } => self.tr("troops-sign-lost-reinforced"),
            Sign::LostGround { .. } => self.tr("troops-sign-lost"),
            Sign::Fewer => self.tr("troops-sign-fewer"),
            Sign::Crowded => self.tr("troops-sign-crowded"),
            Sign::BelowGoal => {
                let short = c.goal.map_or(0, |g| g.missing);
                let men = [("men", arg(self.men(u64::from(short))))];
                self.with("troops-sign-goal", &men)
            }
        })
    }

    fn density(&self, c: &Card) -> Option<String> {
        let how = match c.density? {
            Density::Thin => "thin",
            Density::Enough => "enough",
            Density::Crowded => "crowded",
        };
        let n = arg(self.src.i18n.int((c.men as f64 / c.km).round() as i64));
        let full = self.src.war.map_or(0.0, |w| w.full_line_men_km);
        let full = arg(self.src.i18n.int(full.round() as i64));
        let args = [("n", n), ("how", Arg::Str(how)), ("full", full)];
        Some(self.with("troops-density", &args))
    }

    fn coming(&self, c: &Card) -> Option<String> {
        if c.coming == 0 {
            return None;
        }
        let men = ("men", arg(self.men(c.coming)));
        Some(match c.next {
            Some(Arrival::In { weeks, .. }) => {
                let weeks = ("weeks", Arg::Num(f64::from(weeks)));
                self.with("troops-coming-in", &[men, weeks])
            }
            _ => self.with("troops-coming", &[men]),
        })
    }

    fn lines(&self, c: &Card) -> Vec<(Tone, String)> {
        let mut out = Vec::new();
        if matches!(c.at, Spot::Gap(_)) {
            out.push((Tone::Act, self.tr("troops-gap-act")));
            return out;
        }
        if let Spot::Front(id) = c.at
            && let Some(f) = self.v.front(id).filter(|f| !f.states.is_empty())
        {
            let order = if f.attack {
                "troops-attack"
            } else {
                "troops-hold"
            };
            let order = self.tr(order);
            let line = match self.density(c) {
                Some(d) => format!("{order} · {d}"),
                None => order,
            };
            out.push((Tone::Quiet, line));
        }
        out.extend(self.coming(c).map(|t| (Tone::Quiet, t)));
        out.extend(self.sign(c).map(|t| (Tone::Alarm, t)));
        out
    }

    fn plan(&self, to: &Spot) -> Option<&Plan> {
        self.plans?.to.get(to)
    }

    /// What a click on `to` does with those chosen, in a line; `None` where they stand already.
    fn act(&self, to: &Spot, short: bool) -> Option<(Tone, String)> {
        if self.plans.is_none() {
            return Some((Tone::Quiet, self.tr("troops-reading")));
        }
        let p = self.plan(to)?;
        if p.going == 0 {
            return Some((Tone::Quiet, self.tr("troops-here-none")));
        }
        Some(match p.arrival {
            Arrival::Undated => (Tone::Alarm, self.tr("troops-here-undated")),
            Arrival::In { weeks, .. } => {
                let weeks = [("weeks", Arg::Num(f64::from(weeks)))];
                (Tone::Act, self.with("troops-here-weeks", &weeks))
            }
            _ if short => (Tone::Act, self.tr("troops-here")),
            _ => (Tone::Act, self.tr("troops-here-now")),
        })
    }

    fn chosen_men(&self, ids: &BTreeSet<u32>) -> u64 {
        let of = self.units.iter().filter(|u| ids.contains(&u.row.id));
        of.map(|u| u.row.men).sum()
    }

    fn cc(&self) -> Option<&CountryContingents> {
        self.v.contingents.as_ref()
    }
}

/// The order that sends `ids` to `to`.
fn order(v: &FrontsView, ids: Vec<u32>, to: &Spot) -> Option<GameCommand> {
    let tag = v.tag.clone();
    if let Spot::Theatre(t) = to {
        return Some(GameCommand::MoveContingents {
            tag,
            contingents: ids,
            to: Destination::Theatre(*t),
        });
    }
    Some(GameCommand::SendDivisions {
        tag,
        divisions: ids,
        to: to.place()?,
    })
}

/// Sends each of `ids` that did not leave yet back to where it stood.
fn call_back(f: &Frame<'_>, ids: &BTreeSet<u32>) -> Vec<GameCommand> {
    let mut by: BTreeMap<Spot, Vec<u32>> = BTreeMap::new();
    for u in f.units.iter().filter(|u| ids.contains(&u.row.id)) {
        if let Some(from) = &u.from {
            by.entry(from.clone()).or_default().push(u.row.id);
        }
    }
    let back = by.into_iter().filter_map(|(to, ids)| order(f.v, ids, &to));
    back.collect()
}

impl Lens {
    /// A click on a place, on the map or in the list.
    fn click(&mut self, f: &Frame<'_>, at: &Spot, out: &mut Shut) {
        if let Spot::Gap(enemy) = at {
            let open: Vec<u16> = f.src.view.fronts.open_states(enemy).collect();
            let enemy = enemy.clone();
            let front = None;
            self.fronts.pick = Some(Request::states(Purpose::FrontStates { front, enemy }, open));
            return;
        }
        if self.chosen.is_empty() {
            self.go(Some(at.clone()));
            return;
        }
        // The panel waits for a yes or a no: the map gives no order meanwhile.
        if self.asking() {
            return;
        }
        let Some(p) = f.plan(at).filter(|p| p.going > 0) else {
            return;
        };
        let after = changes(f.v, f.src.war, &self.chosen, at);
        if p.arrival == Arrival::Undated || after.iter().any(|c| c.empties()) {
            self.confirm = Some(at.clone());
            self.sending = false;
            return;
        }
        self.send(f, at, out);
    }

    fn send(&mut self, f: &Frame<'_>, to: &Spot, out: &mut Shut) {
        // Those there already stay; the simulation leaves those with no way where they are.
        let going = |u: &&Unit<'_>| self.chosen.contains(&u.row.id) && u.free() && u.at != *to;
        let ids: BTreeSet<u32> = (f.units.iter().filter(going)).map(|u| u.row.id).collect();
        let Some(command) = order(f.v, ids.iter().copied().collect(), to) else {
            return;
        };
        out.commands.push(command);
        let mut gone = self.gone.take().map(|g| g.1).unwrap_or_default();
        gone.extend(&ids);
        self.gone = Some((Arc::clone(f.v), gone));
        self.last = Some(Sent {
            ids,
            to: to.clone(),
        });
        self.chosen.clear();
        (self.confirm, self.sending) = (None, false);
        self.rearm(&f.units);
    }
}

/// Draws the screen; the map under it is already drawn.
pub fn show(ui: &mut Ui, at: &Places, src: &Sources<'_>, lens: &mut Lens) -> Shut {
    let mut out = Shut::default();
    let Some(v) = src
        .army
        .filter(|v| !v.divisions.is_empty() || !v.enemies.is_empty())
    else {
        lens.strip_height.get_or_insert(92.0);
        super::build_lens::column(ui, at.panel, "troops-panel", |ui| {
            title(ui, src.i18n, lens, None, &mut out);
            bf_ui_kit::muted(ui, &src.i18n.tr("contingents-none"));
        });
        return out;
    };
    let read = units(v);
    lens.keep(v, &read);
    let ask = lens.ask();
    let plans = src
        .plans
        .filter(|p| ask.as_ref().is_some_and(|a| p.fresh(a, v)));
    let f = Frame {
        src,
        v,
        units: read,
        cards: cards(v, src.war),
        plans,
    };
    if let Some((target, enemy)) = &src.clicked {
        let spot = match target {
            Target::Front(id) => Some(Spot::Front(*id)),
            Target::Uncovered => enemy.clone().map(Spot::Gap),
        };
        if let Some(spot) = spot {
            lens.click(&f, &spot, &mut out);
        }
    }
    let mut hovered = match src.over {
        Some(Target::Front(id)) => Some(Spot::Front(id)),
        _ => None,
    };
    super::build_lens::column(ui, at.panel, "troops-panel", |ui| {
        panel(ui, &f, lens, &mut hovered, &mut out);
    });
    let used = super::build_lens::column(ui, at.strip, "troops-strip", |ui| {
        strip(ui, &f, lens, &mut out);
    });
    if (lens.strip_height).is_none_or(|h| (h - used).abs() > 0.5) {
        lens.strip_height = Some(used);
        ui.ctx().request_repaint();
    }
    seals(ui, &f, at.map, lens, &mut hovered, &mut out);
    if let Some(to) = hovered
        && !lens.chosen.is_empty()
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
    {
        slip(ui, &f, &lens.chosen, &to, pointer, at.map);
    }
    out
}

/// The path to what is open, the way up and the way out.
fn title(ui: &mut Ui, i18n: &I18n, lens: &mut Lens, names: Option<Vec<String>>, out: &mut Shut) {
    let deep = names.is_some();
    let path = std::iter::once(i18n.tr("troops-title")).chain(names.into_iter().flatten());
    let path = path.collect::<Vec<_>>();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        if deep {
            let b = Button::ghost("‹").size(ButtonSize::Small).show(ui);
            let b = b.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("troops-back")));
            if b.clicked() || keys::single(ui, "troops.back", 'B', b.rect) {
                lens.up();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (label, tip) = (i18n.tr("troops-close"), i18n.tr("troops-close-tip"));
            let b = bf_ui_kit::close_button(ui, &label, &tip);
            out.close |= b.clicked() || keys::single(ui, "troops.close", 'F', b.rect);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                dossier::stamped_title_within(ui, path.last().map_or("", |t| t.as_str()));
            });
        });
    });
    if path.len() > 1 {
        bf_ui_kit::small(ui, &path.join(" › "));
    }
}

impl Lens {
    /// The way up of the title: what is chosen stays chosen.
    fn up(&mut self) {
        if std::mem::take(&mut self.sending) || self.confirm.take().is_some() {
            return;
        }
        if self.alike.take().is_some() {
            self.list_again();
            return;
        }
        self.go(None);
    }
}

fn panel(ui: &mut Ui, f: &Frame<'_>, lens: &mut Lens, hovered: &mut Option<Spot>, out: &mut Shut) {
    let i18n = f.src.i18n;
    if let Some(to) = lens.confirm.clone() {
        title(
            ui,
            i18n,
            lens,
            Some(vec![f.tr("troops-confirm-title")]),
            out,
        );
        return confirm(ui, f, lens, &to, out);
    }
    if lens.sending && !lens.chosen.is_empty() {
        title(ui, i18n, lens, Some(vec![f.tr("troops-send")]), out);
        return destinations(ui, f, lens, hovered, out);
    }
    if lens.coming {
        title(ui, i18n, lens, Some(vec![f.tr("troops-under-way")]), out);
        return under_way(ui, f, out);
    }
    let Some(at) = lens.open.clone() else {
        title(ui, i18n, lens, None, out);
        return every_place(ui, f, lens, hovered, out);
    };
    let here = groups(&f.units, &at);
    if let Some(alike) = lens.alike.clone() {
        if let Some(g) = here.iter().find(|g| g.alike == alike) {
            title(ui, i18n, lens, Some(vec![f.name(&at), kind(f, g)]), out);
            // On a short screen the orders at the foot go under the edge: the page rolls.
            let bottom = ui.max_rect().bottom();
            return dossier::scroll(ui, ("troops-one", at.clone()), |ui| {
                one_by_one(ui, f, lens, (&at, bottom), g, out);
            });
        }
        lens.alike = None;
    }
    title(ui, i18n, lens, Some(vec![f.name(&at)]), out);
    place(ui, f, lens, &at, &here, out);
}

/// The first page: every place, and those on their way.
fn every_place(
    ui: &mut Ui,
    f: &Frame<'_>,
    lens: &mut Lens,
    hovered: &mut Option<Spot>,
    out: &mut Shut,
) {
    if f.cc().is_some_and(|c| c.estimated) {
        bf_ui_kit::small(ui, &f.tr("fronts-estimated"));
    }
    dossier::scroll(ui, "troops-places", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut clicked = None;
        // A landing under way is one more place of this list, once the simulation has landings.
        for (k, c) in f.cards.iter().enumerate() {
            let r = card_row(ui, f, lens, c);
            let key = (k + 1).to_string();
            if r.clicked() || keys::item(ui, 'T', format!("troops.place.{k}"), &key, r.rect) {
                clicked = Some(c.at.clone());
            }
            if r.hovered() {
                *hovered = Some(c.at.clone());
            }
        }
        if let Some(at) = clicked {
            lens.click(f, &at, out);
        }
        let moving: Vec<&Unit<'_>> = f.units.iter().filter(|u| u.row.moving()).collect();
        if !moving.is_empty() {
            let men: u64 = moving.iter().map(|u| u.row.men).sum();
            let plate = Plate {
                name: &f.tr("troops-under-way"),
                figure: &f.men(men),
                lines: &[(Tone::Quiet, f.count(moving.len()))],
                tint: Color32::TRANSPARENT,
                picked: false,
            };
            let r = plate.row(ui);
            if r.clicked() || keys::single(ui, "troops.coming", 'I', r.rect) {
                lens.go(None);
                lens.coming = true;
            }
        }
        ui.spacing_mut().item_spacing.y = space::XS;
        if !f.v.enemies.is_empty() {
            ui.add_space(space::SM);
            bf_ui_kit::caption(ui, &f.tr("troops-new"));
            ui.horizontal_wrapped(|ui| {
                for (k, e) in f.v.enemies.iter().enumerate() {
                    let enemy = arg(crate::text::with_article(f.src.i18n, e));
                    let label = f.with("troops-new-against", &[("enemy", enemy)]);
                    let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
                    let id = format!("troops.new.{e}");
                    if b.clicked() || keys::item(ui, 'A', id, &(k + 1).to_string(), b.rect) {
                        lens.click(f, &Spot::Gap(e.clone()), out);
                    }
                }
            });
        }
        draft(ui, f, lens, out);
    });
}

/// The front being drawn, in a list: back from the map to be saved.
fn draft(ui: &mut Ui, f: &Frame<'_>, lens: &mut Lens, out: &mut Shut) {
    if lens.fronts.draft.is_none() {
        return;
    }
    let mut did = fronts::Out::default();
    let world = Some(f.src.world);
    let state = &mut lens.fronts;
    let r = ui.scope(|ui| fronts::draft_list(ui, f.src.i18n, world, f.v, state, &mut did));
    if std::mem::take(&mut lens.fronts.show_draft) {
        r.response.scroll_to_me(Some(Align::TOP));
    }
    out.absorb(did);
}

impl Shut {
    fn absorb(&mut self, did: fronts::Out) {
        self.commands.extend(did.commands);
        self.gap |= did.gap;
        self.frame = did.frame.or(self.frame.take());
        self.peace = did.peace.or(self.peace.take());
    }
}

/// A place as a row, with what a click does to those chosen.
fn card_row(ui: &mut Ui, f: &Frame<'_>, lens: &Lens, c: &Card) -> egui::Response {
    let mut lines = f.lines(c);
    if !lens.chosen.is_empty() && !matches!(c.at, Spot::Gap(_)) {
        lines.extend(f.act(&c.at, false));
    }
    let picked = f
        .units
        .iter()
        .any(|u| lens.chosen.contains(&u.row.id) && u.at == c.at);
    let plate = Plate {
        name: &f.name(&c.at),
        figure: &f.figure(c, false),
        lines: &lines,
        tint: f.tint(&c.at),
        picked,
    };
    let r = plate.row(ui);
    match f.tip(&c.at).filter(|_| lens.chosen.is_empty()) {
        Some(tip) => r.on_hover_text(bf_ui_kit::tooltip_text(&tip)),
        None => r,
    }
}

/// Where those chosen may go.
fn destinations(
    ui: &mut Ui,
    f: &Frame<'_>,
    lens: &mut Lens,
    hovered: &mut Option<Spot>,
    out: &mut Shut,
) {
    let men = arg(f.whole(f.chosen_men(&lens.chosen)));
    bf_ui_kit::small(ui, &f.with("troops-send-title", &[("men", men)]));
    let Some(plans) = f.plans else {
        bf_ui_kit::muted(ui, &f.tr("troops-reading"));
        return;
    };
    let mut clicked = None;
    dossier::scroll(ui, "troops-destinations", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (k, at) in plans.to.keys().enumerate() {
            let c = f.card(at);
            let figure = c.map_or_else(|| f.men(0), |c| f.figure(c, false));
            let mut lines: Vec<(Tone, String)> = Vec::new();
            lines.extend(c.and_then(|c| f.coming(c)).map(|t| (Tone::Quiet, t)));
            lines.extend(f.act(at, false));
            if f.plan(at).is_some_and(|p| p.going > 0 && p.lost == 0) {
                let after = changes(f.v, f.src.war, &lens.chosen, at);
                let after = after.first().map_or(0, |c| c.after);
                let mut line = f.with("troops-then", &[("men", arg(f.men(after)))]);
                if let Some(km) = c.map(|c| c.km).filter(|km| *km > 0.0) {
                    let n = (after as f64 / km).round() as i64;
                    let n = [("n", arg(f.src.i18n.int(n)))];
                    line = format!("{line} · {}", f.with("troops-then-km", &n));
                }
                lines.push((Tone::Quiet, line));
            }
            let what = match at {
                Spot::Theatre(_) => Some("troops-theatre-what"),
                Spot::Reserve => Some("troops-reserve-tip"),
                Spot::Idle => Some("troops-idle-tip"),
                Spot::Front(_) | Spot::Gap(_) => None,
            };
            lines.extend(what.map(|id| (Tone::Quiet, f.tr(id))));
            let plate = Plate {
                name: &f.name(at),
                figure: &figure,
                lines: &lines,
                tint: f.tint(at),
                picked: false,
            };
            let r = plate.row(ui);
            let key = (k + 1).to_string();
            if r.clicked() || keys::item(ui, 'T', format!("troops.to.{k}"), &key, r.rect) {
                clicked = Some(at.clone());
            }
            if r.hovered() {
                *hovered = Some(at.clone());
            }
        }
    });
    if let Some(at) = clicked {
        lens.click(f, &at, out);
    }
}

/// Those on their way, by where they left and where they go.
fn under_way(ui: &mut Ui, f: &Frame<'_>, out: &mut Shut) {
    type Way = (Spot, Spot, Arrival, bool);
    let mut ways: Vec<(Way, Vec<&Unit<'_>>)> = Vec::new();
    for u in f.units.iter().filter(|u| u.row.moving()) {
        let from = u.from.clone().unwrap_or_else(|| u.row.came_from());
        let way = (from, u.at.clone(), u.row.arrival, u.row.under_way);
        match ways.iter_mut().find(|(w, _)| *w == way) {
            Some((_, list)) => list.push(u),
            None => ways.push((way, vec![u])),
        }
    }
    ways.sort_by_key(|((_, _, a, _), _)| match a {
        Arrival::In { weeks, .. } => (0, *weeks),
        _ => (1, 0),
    });
    dossier::scroll(ui, "troops-under-way", |ui| {
        for (k, ((from, to, arrival, left), list)) in ways.iter().enumerate() {
            let args = [("from", arg(f.name(from))), ("to", arg(f.name(to)))];
            let men: u64 = list.iter().map(|u| u.row.men).sum();
            let mut lines = vec![(Tone::Quiet, f.count(list.len()))];
            lines.push(arrives(f, *arrival));
            if *left {
                lines.push((Tone::Quiet, f.tr("troops-way-left")));
            }
            let plate = Plate {
                name: &f.with("troops-way", &args),
                figure: &f.men(men),
                lines: &lines,
                tint: f.tint(to),
                picked: false,
            };
            plate.still(ui);
            if !left {
                let label = f.tr("troops-way-back");
                let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
                let id = format!("troops.back.{k}");
                if b.clicked() || keys::item(ui, 'V', id, &(k + 1).to_string(), b.rect) {
                    let ids = list.iter().map(|u| u.row.id).collect();
                    out.commands.extend(call_back(f, &ids));
                }
            }
        }
        if ways.is_empty() {
            bf_ui_kit::muted(ui, &f.tr("troops-none-here"));
        }
    });
}

/// When those that go are there.
fn arrives(f: &Frame<'_>, a: Arrival) -> (Tone, String) {
    match a {
        Arrival::In { weeks, .. } => {
            let days = days_until(f.src.date, weeks);
            let date = Date::from_days(f.src.date.to_days() + days);
            let args = [("date", arg(date_short(f.src.i18n, date)))];
            (Tone::Quiet, f.with("troops-arrives", &args))
        }
        Arrival::There => (Tone::Quiet, f.tr("troops-arrives-now")),
        Arrival::Undated => (Tone::Alarm, f.tr("troops-arrives-undated")),
        Arrival::NoWay => (Tone::Alarm, f.tr("troops-here-none")),
    }
}

/// What an order does to every place it touches, before it is given.
fn effect(ui: &mut Ui, f: &Frame<'_>, ids: &BTreeSet<u32>, to: &Spot) {
    let Some(p) = f.plan(to) else {
        let words = if f.plans.is_some() {
            "troops-origin"
        } else {
            "troops-reading"
        };
        bf_ui_kit::small(ui, &f.tr(words));
        return;
    };
    if p.going == 0 {
        bf_ui_kit::warn(ui, &f.tr("troops-here-none"));
        return;
    }
    let (tone, when) = arrives(f, p.arrival);
    if tone == Tone::Alarm {
        bf_ui_kit::warn(ui, &when);
    } else {
        bf_ui_kit::small(ui, &when);
    }
    let theatre = |key: &str| arg(f.tr(&format!("theatre-{key}")));
    let held = p.holds.as_ref().map(|h| match h {
        Holds::Distance => f.tr("troops-holds-distance"),
        Holds::Embark { theatre: t, ports } => f.with(
            "troops-holds-embark",
            &[
                ("ports", Arg::Num(f64::from(*ports))),
                ("theatre", theatre(t)),
            ],
        ),
        Holds::Land { theatre: t, ports } => f.with(
            "troops-holds-land",
            &[
                ("ports", Arg::Num(f64::from(*ports))),
                ("theatre", theatre(t)),
            ],
        ),
        Holds::Cut { zone, by } => f.with(
            "troops-holds-cut",
            &[
                ("zone", arg(f.tr(&format!("sea-zone-{zone}")))),
                ("by", arg(country_name(f.src.i18n, by))),
            ],
        ),
    });
    if let Some(held) = held {
        bf_ui_kit::small(ui, &held);
    }
    if p.lost > 0 {
        bf_ui_kit::warn(ui, &f.with("troops-lost", &[("n", count(p.lost))]));
    }
    // With no date, or with some that stay, what each place would have is not known.
    if p.arrival == Arrival::Undated || p.lost > 0 {
        return;
    }
    let all = changes(f.v, f.src.war, ids, to);
    let words: Vec<(String, [String; 3], bool)> = (all.iter())
        .map(|c| {
            let on_way = c.coming.saturating_sub(c.now);
            let coming = match on_way {
                0 => f.men(0),
                n => format!("+{}", f.men(n)),
            };
            let men = [f.men(c.now), coming, f.men(c.after)];
            (f.name(&c.at), men, c.alarm())
        })
        .collect();
    let rows: Vec<TableRow<'_>> = (words.iter())
        .map(|(name, [now, coming, after], alarm)| TableRow {
            name,
            cells: [
                (now.as_str(), false),
                (coming.as_str(), false),
                (after.as_str(), *alarm),
            ],
        })
        .collect();
    let place = f.tr("troops-col-place");
    let heads = ["now", "coming", "after"].map(|k| f.tr(&format!("troops-col-{k}")));
    table(ui, &place, heads.each_ref().map(String::as_str), &rows);
    let enemy = all.first().and_then(|c| c.enemy);
    if let Some(e) = enemy {
        bf_ui_kit::small(ui, &f.with("troops-enemy", &[("men", arg(f.men(e)))]));
    }
    if let Some([now, after]) = reserve_a_week(f.v, ids, to) {
        let args = [("now", count(now)), ("after", arg(f.count(after)))];
        bf_ui_kit::small(ui, &f.with("troops-reserve-week", &args));
    }
    if p.arrival != Arrival::There {
        bf_ui_kit::small(ui, &f.tr("troops-after-leaving"));
    }
}

fn slip(ui: &Ui, f: &Frame<'_>, ids: &BTreeSet<u32>, to: &Spot, pointer: Pos2, room: Rect) {
    const WIDTH: f32 = 360.0;
    if matches!(to, Spot::Gap(_)) {
        return;
    }
    let x = if pointer.x + 24.0 + WIDTH <= room.right() {
        pointer.x + 24.0
    } else {
        pointer.x - 24.0 - WIDTH
    };
    egui::Area::new(egui::Id::NULL.with("bf-troops-slip"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos2(x, pointer.y + 12.0))
        .constrain_to(room)
        .show(ui.ctx(), |ui| {
            bf_ui_kit::overlay(ui, |ui| {
                ui.set_width(WIDTH - space::LG * 2.0);
                ui.spacing_mut().item_spacing.y = space::XS;
                let args = [
                    ("men", arg(f.men(f.chosen_men(ids)))),
                    ("place", arg(f.name(to))),
                ];
                bf_ui_kit::heading(ui, &f.with("troops-slip-title", &args));
                effect(ui, f, ids, to);
            });
        });
}

/// The second step of an order that empties a front, or whose men have no date of arrival.
fn confirm(ui: &mut Ui, f: &Frame<'_>, lens: &mut Lens, to: &Spot, out: &mut Shut) {
    dossier::scroll(ui, "troops-confirm", |ui| {
        ui.spacing_mut().item_spacing.y = space::SM;
        let men = arg(f.whole(f.chosen_men(&lens.chosen)));
        let args = [("men", men), ("place", arg(f.name(to)))];
        bf_ui_kit::heading(ui, &f.with("troops-slip-title", &args));
        for c in changes(f.v, f.src.war, &lens.chosen, to) {
            if c.empties() {
                let place = [("place", arg(f.name(&c.at)))];
                bf_ui_kit::warn(ui, &f.with("troops-confirm-empty", &place));
            }
        }
        effect(ui, f, &lens.chosen, to);
        ui.horizontal_wrapped(|ui| {
            let can = f.plan(to).is_some_and(|p| p.going > 0);
            let label = f.tr("troops-confirm-yes");
            let yes = Button::primary(&label).size(ButtonSize::Small).enabled(can);
            let yes = yes.show(ui);
            if can && (yes.clicked() || keys::single(ui, "troops.confirm.yes", 'Y', yes.rect)) {
                out.gap = true;
                lens.send(f, to, out);
            }
            let label = f.tr("troops-confirm-no");
            let no = Button::ghost(&label).size(ButtonSize::Small).show(ui);
            if no.clicked() || keys::single(ui, "troops.confirm.no", 'N', no.rect) {
                lens.confirm = None;
            }
        });
    });
}

/// What a group is called.
fn kind(f: &Frame<'_>, g: &Group) -> String {
    let size = |s: Size| {
        let id = match s {
            Size::Large => "troops-size-large",
            Size::Middle => "troops-size-middle",
            Size::Small => "troops-size-small",
        };
        ("size", arg(f.tr(id)))
    };
    match &g.alike {
        Alike::Kind {
            unit,
            generation,
            size: s,
        } => f.with(
            "troops-kind",
            &[
                ("unit", arg(f.tr(&format!("unit-{unit}")))),
                ("n", Arg::Num(f64::from(*generation) + 1.0)),
                size(*s),
            ],
        ),
        Alike::Mixed(s) => f.with("troops-mixed", &[size(*s)]),
        Alike::Named(id) => f
            .units
            .iter()
            .find(|u| u.row.id == *id)
            .map_or_else(String::new, |u| short_name(f, u)),
    }
}

/// The name the player gave, or the number.
fn short_name(f: &Frame<'_>, u: &Unit<'_>) -> String {
    let number = || {
        let id = arg((u.row.id + 1).to_string());
        f.with("troops-number", &[("id", id)])
    };
    u.row.name.clone().unwrap_or_else(number)
}

/// One place: what is ordered of it, and its men in groups.
fn place(ui: &mut Ui, f: &Frame<'_>, lens: &mut Lens, at: &Spot, here: &[Group], out: &mut Shut) {
    dossier::scroll(ui, ("troops-place", at.clone()), |ui| {
        ui.spacing_mut().item_spacing.y = space::XS;
        let card = f.card(at);
        match at {
            Spot::Front(id) => {
                if let Some(front) = f.v.front(*id) {
                    front_page(ui, f, lens, front, card, out);
                }
            }
            Spot::Theatre(t) => theatre_page(ui, f, lens, *t, card, out),
            Spot::Reserve => {
                bf_ui_kit::small(ui, &f.tr("troops-reserve-tip"));
            }
            Spot::Idle => {
                bf_ui_kit::small(ui, &f.tr("troops-idle-tip"));
            }
            Spot::Gap(_) => {}
        }
        if let Some(coming) = card.and_then(|c| f.coming(c)) {
            bf_ui_kit::small(ui, &coming);
        }
        ui.add_space(space::XS);
        if here.is_empty() {
            bf_ui_kit::muted(ui, &f.tr("troops-none-here"));
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        for (k, g) in here.iter().enumerate() {
            group(ui, f, lens, at, g, k + 1);
        }
        // Under a front's groups goes what was fought there: its battles, then the week's dead,
        // wounded and sick, each with its cause and what answers it (rules `battles` and
        // `front_attrition`). Until the simulation has them there is nothing to show.
    });
}

fn group(ui: &mut Ui, f: &Frame<'_>, lens: &mut Lens, at: &Spot, g: &Group, nth: usize) {
    let unit = (g.ids.first())
        .and_then(|id| f.units.iter().find(|u| u.row.id == *id))
        .map_or("infantry", |u| u.row.unit.as_str());
    let of = [
        ("count", arg(f.count(g.ids.len()))),
        ("men", arg(f.whole(g.men))),
    ];
    let mut line = f.with("troops-count-men", &of);
    if f.cc().is_some() {
        let (mean, least) = (f.share(g.cohesion.0), f.share(g.cohesion.1));
        let id = if mean == least {
            "troops-cohesion-group"
        } else {
            "troops-cohesion-least"
        };
        let args = [("share", arg(mean)), ("least", arg(least))];
        line = format!("{line} · {}", f.with(id, &args));
    }
    let picked = g.ids.iter().filter(|id| lens.chosen.contains(id)).count();
    let left = (g.ids.iter())
        .filter(|id| !lens.chosen.contains(id) && !lens.is_gone(**id))
        .count();
    let n = lens.amount().min(left);
    let id = if picked > 0 {
        "troops-choose-more"
    } else {
        "troops-choose"
    };
    let row = GroupRow {
        unit,
        name: &kind(f, g),
        line: &line,
        picked: picked > 0,
        choose: &if left == 0 && picked > 0 {
            f.tr("troops-choose-all")
        } else {
            f.with(id, &[("n", count(n))])
        },
        can: n > 0,
        open: &f.tr("troops-open"),
    };
    let shown = row.show(ui);
    let key = nth.to_string();
    let tip = bf_ui_kit::tooltip_text(&f.tr("troops-chosen-tip"));
    let choose = shown.choose.on_hover_text(tip);
    let id = format!("troops.choose.{nth}");
    if n > 0 && (choose.clicked() || keys::item(ui, 'K', id, &key, choose.rect)) {
        lens.take(at, g);
    }
    let id = format!("troops.open.{nth}");
    if shown.open.clicked() || keys::item(ui, 'V', id, &key, shown.open.rect) {
        lens.alike = Some(g.alike.clone());
        lens.list_again();
    }
}

/// A front: its line, its order, its objective, and drawing it again.
fn front_page(
    ui: &mut Ui,
    f: &Frame<'_>,
    lens: &mut Lens,
    front: &FrontRow,
    card: Option<&Card>,
    out: &mut Shut,
) {
    let i18n = f.src.i18n;
    let world = Some(f.src.world);
    let mut did = fronts::Out::default();
    let n = "1";
    if front.states.is_empty() {
        fronts::no_line(ui, i18n, (f.v, f.src.war), front, n, &mut did);
        out.absorb(did);
        return;
    }
    let args = [
        ("enemy", arg(country_name(i18n, &front.enemy))),
        ("km", arg(i18n.int(front.km.round() as i64))),
        ("count", arg(f.count(card.map_or(0, |c| c.n)))),
    ];
    bf_ui_kit::small(ui, &f.with("troops-front-line", &args));
    if let Some(c) = card {
        if c.enemy.is_some() {
            bf_ui_kit::small(ui, &f.figure(c, false));
        }
        if let Some(d) = f.density(c) {
            let r = bf_ui_kit::small(ui, &d);
            if let Some(w) = f.src.war {
                let whole = |x: f64| arg(i18n.int(x.round() as i64));
                let args = [
                    ("full", whole(w.full_line_men_km)),
                    ("dense", whole(w.dense_men_km)),
                ];
                let tip = f.with("troops-density-tip", &args);
                r.on_hover_text(bf_ui_kit::tooltip_text(&tip));
            }
        }
        if let Some(s) = f.sign(c) {
            bf_ui_kit::warn(ui, &s);
        }
    }
    ui.horizontal_wrapped(|ui| {
        let id = ('P', format!("fronts.posture.{}", front.id), n);
        if let Some(attack) = super::war::posture(ui, i18n, id, Some(front.attack), true) {
            did.commands.push(GameCommand::SetFrontPosture {
                tag: f.v.tag.clone(),
                front: front.id,
                attack,
            });
        }
        let label = f.tr("troops-redraw");
        let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
        let id = format!("fronts.draw.{}", front.id);
        if b.clicked() || keys::item(ui, 'D', id, n, b.rect) {
            let of = Purpose::FrontStates {
                front: Some(front.id),
                enemy: front.enemy.clone(),
            };
            lens.fronts.pick = Some(Request::states(of, front.states.iter().copied()));
        }
        let (edit, delete) = fronts::more(ui, i18n, front.id, n);
        if edit {
            lens.fronts.edit(front);
        }
        if delete {
            lens.fronts.ask_delete(f.v, front);
        }
    });
    lens.fronts.aim(ui, (i18n, world), f.v, front, n, &mut did);
    fronts::confirm_front(ui, i18n, f.v, &mut lens.fronts, front.id, &mut did);
    out.absorb(did);
    draft(ui, f, lens, out);
}

/// A theatre: its goal, and the size of the contingents to come.
fn theatre_page(
    ui: &mut Ui,
    f: &Frame<'_>,
    lens: &mut Lens,
    theatre: u8,
    card: Option<&Card>,
    out: &mut Shut,
) {
    let Some(cc) = f.cc() else {
        return;
    };
    let small = ButtonSize::Small;
    if f.src.goals {
        let goal = card.and_then(|c| c.goal);
        if let Some(g) = goal {
            let men = [("men", arg(f.whole(u64::from(g.asked))))];
            bf_ui_kit::small(ui, &f.with("troops-goal-now", &men));
            if g.missing > 0 {
                let men = [("men", arg(f.whole(u64::from(g.missing))))];
                bf_ui_kit::warn(ui, &f.with("troops-goal-short", &men));
            } else {
                bf_ui_kit::small(ui, &f.tr("troops-goal-met"));
            }
        }
        if let Some(c) = card.filter(|_| goal.is_none()) {
            let men = [("men", arg(f.whole(c.men)))];
            bf_ui_kit::small(ui, &f.with("troops-goal-today", &men));
        }
        let tip = bf_ui_kit::tooltip_text(&f.tr("troops-goal-tip"));
        bf_ui_kit::caption(ui, &f.tr("troops-goal")).on_hover_text(tip);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            if lens.goal.as_ref().is_none_or(|g| g.0 != theatre) {
                let now = goal.map_or_else(String::new, |g| (g.asked / 1000).to_string());
                lens.goal = Some((theatre, now));
            }
            let Some((_, text)) = &mut lens.goal else {
                return;
            };
            let field = bf_ui_kit::text_field(ui, text, 60.0);
            text.retain(|c| c.is_ascii_digit());
            text.truncate(5);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let asked: Option<u32> = text.parse().ok();
            let can = asked.is_some_and(|m| goal.is_none_or(|g| g.asked != m * 1000));
            let label = f.tr("troops-goal-set");
            let b = Button::secondary(&label).size(small).enabled(can).show(ui);
            let key = can && keys::single(ui, "troops.goal.set", 'S', b.rect);
            let mut men = None;
            if can && (b.clicked() || key || enter) {
                men = Some(asked.map(|m| m * 1000));
            }
            if goal.is_some() {
                let label = f.tr("troops-goal-none");
                let b = Button::ghost(&label).size(small).show(ui);
                if b.clicked() || keys::single(ui, "troops.goal.none", 'N', b.rect) {
                    men = Some(None);
                    text.clear();
                }
            }
            if let Some(men) = men {
                out.commands.push(GameCommand::SetTheatreGoal {
                    tag: f.v.tag.clone(),
                    theatre,
                    men,
                });
            }
        });
    }
    let tip = bf_ui_kit::tooltip_text(&f.tr("troops-new-size-tip"));
    bf_ui_kit::caption(ui, &f.tr("troops-new-size")).on_hover_text(tip);
    let mut size = cc.size;
    let options = SIZES.map(|s| (s, s.to_string()));
    let ids = SIZES.map(|s| s.to_string());
    let tips = ids
        .each_ref()
        .map(|s| Tip::Item('A', format!("troops.size.{s}"), s.as_str()));
    if keys::segmented(ui, &mut size, &options, &tips) && size != cc.size {
        out.commands.push(GameCommand::SetContingentSize {
            tag: f.v.tag.clone(),
            size,
        });
    }
}

/// The height a list of the fewest rows takes with the orders under it.
const ORDERS_FIT: f32 = 460.0;

/// A group one by one: a page of rows that fits the panel, and the orders over those chosen.
fn one_by_one(
    ui: &mut Ui,
    f: &Frame<'_>,
    lens: &mut Lens,
    (at, bottom): (&Spot, f32),
    g: &Group,
    out: &mut Shut,
) {
    let i18n = f.src.i18n;
    // The orders at the foot keep their room: the page is what is left of the panel.
    let foot = lens.chosen.iter().any(|id| g.ids.contains(id));
    if foot && bottom - ui.cursor().top() < ORDERS_FIT {
        // The bar's room: it would lie over the men.
        ui.set_max_width(ui.available_width() - space::MD);
    }
    let asked = folded(lens.search.trim());
    let mut list: Vec<&Unit<'_>> = (g.ids.iter())
        .filter_map(|id| f.units.iter().find(|u| u.row.id == *id))
        .filter(|u| {
            let name = folded(&short_name(f, u));
            let number = (u.row.id + 1).to_string();
            asked.is_empty() || name.contains(&asked) || number.contains(&asked)
        })
        .collect();
    match lens.order {
        // As the group is chosen from.
        Order::Cohesion => {}
        Order::Men => list.sort_by_key(|u| (std::cmp::Reverse(u.row.men), u.row.id)),
        Order::Number => list.sort_by_key(|u| u.row.id),
    }
    let ids: Vec<u32> = list.iter().map(|u| u.row.id).collect();
    let below = control::HEIGHT_SM + space::SM + if foot { 160.0 } else { 0.0 };
    if g.ids.len() > 1 {
        let field = bf_ui_kit::text_field(ui, &mut lens.search, ui.available_width() - 28.0);
        if lens.search.is_empty() && !field.has_focus() {
            let words = f.tr("troops-search");
            bf_ui_kit::build::field_hint(ui, field.rect, &words);
        }
        if field.changed() {
            (lens.page, lens.anchor) = (0, None);
        }
        let options = [
            (Order::Cohesion, f.tr("troops-order-cohesion")),
            (Order::Men, f.tr("troops-order-men")),
            (Order::Number, f.tr("troops-order-number")),
        ];
        let tips = ["1", "2", "3"].map(|k| Tip::Item('O', format!("troops.order.{k}"), k));
        if keys::segmented(ui, &mut lens.order, &options, &tips) {
            (lens.page, lens.anchor) = (0, None);
        }
        if !asked.is_empty() {
            let found = super::list_tools::count(i18n, list.len(), g.ids.len());
            bf_ui_kit::small(ui, &found);
        }
    }
    let heads = ["number", "cohesion", "men"].map(|k| f.tr(&format!("troops-order-{k}")));
    ui.spacing_mut().item_spacing.y = 0.0;
    UnitRow::heads(ui, heads.each_ref().map(String::as_str));
    let room = bottom - ui.cursor().top() - below;
    let fits = ((room / UnitRow::HEIGHT).floor().max(4.0)) as usize;
    let pages = list.len().div_ceil(fits).max(1);
    lens.page = lens.page.min(pages - 1);
    let shift = ui.input(|i| i.modifiers.shift);
    let shown = list.iter().enumerate().skip(lens.page * fits).take(fits);
    let mut marked = None;
    for (k, (_, u)) in shown.enumerate() {
        let name = short_name(f, u);
        let name = if u.pinned {
            f.with("troops-pinned", &[("name", arg(name))])
        } else {
            name
        };
        let row = UnitRow {
            name: &name,
            cohesion: &f.share(u.cohesion),
            men: &f.whole(u.row.men),
            marked: lens.chosen.contains(&u.row.id),
            held: !u.free() || lens.is_gone(u.row.id),
        };
        let r = row.show(ui);
        let key = (k + 1).to_string();
        let id = format!("troops.unit.{k}");
        let free = u.free() && !lens.is_gone(u.row.id);
        if free && (r.clicked() || keys::item(ui, 'U', id, &key, r.rect)) {
            marked = Some(u.row.id);
        }
    }
    if let Some(id) = marked {
        lens.mark(id, &ids, shift);
    }
    ui.spacing_mut().item_spacing.y = space::XS;
    if list.is_empty() {
        bf_ui_kit::muted(ui, &f.tr("troops-none-here"));
    }
    let seen: BTreeSet<u32> = (ids.iter().skip(lens.page * fits).take(fits))
        .copied()
        .collect();
    if pages > 1 {
        ui.horizontal(|ui| {
            for (label, key, on) in [("‹", "1", lens.page > 0), ("›", "2", lens.page + 1 < pages)]
            {
                let b = Button::ghost(label).size(ButtonSize::Small).enabled(on);
                let b = b.show(ui);
                let id = format!("troops.page.{key}");
                if on && (b.clicked() || keys::item(ui, 'G', id, key, b.rect)) {
                    lens.page = if key == "1" {
                        lens.page - 1
                    } else {
                        lens.page + 1
                    };
                }
            }
            let args = [("page", count(lens.page + 1)), ("pages", count(pages))];
            let tip = bf_ui_kit::tooltip_text(&f.tr("troops-range-tip"));
            bf_ui_kit::small(ui, &f.with("troops-page", &args)).on_hover_text(tip);
        });
    }
    let hidden = lens.chosen.iter().filter(|id| !seen.contains(id)).count();
    if hidden > 0 {
        bf_ui_kit::small(ui, &f.with("troops-hidden", &[("n", count(hidden))]));
    }
    if let (Some(cc), true) = (f.cc(), foot) {
        orders(ui, f, i18n, lens, (at, cc), out);
    }
}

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

/// Joining, cutting, naming, disbanding and pinning those chosen. What the simulation would refuse
/// is off, with its reason.
fn orders(
    ui: &mut Ui,
    f: &Frame<'_>,
    i18n: &I18n,
    lens: &mut Lens,
    (at, cc): (&Spot, &CountryContingents),
    out: &mut Shut,
) {
    let ids: Vec<u32> = lens.chosen.iter().copied().collect();
    let tag = f.v.tag.clone();
    let small = ButtonSize::Small;
    bf_ui_kit::divider(ui);
    if lens.naming.is_some() {
        name_field(ui, f, lens, out);
        return;
    }
    if lens.disband {
        let args = [
            ("count", arg(f.count(ids.len()))),
            ("men", arg(f.whole(f.chosen_men(&lens.chosen)))),
        ];
        bf_ui_kit::warn(ui, &f.with("troops-disband-ask", &args));
        ui.horizontal(|ui| {
            let label = f.tr("troops-disband-yes");
            let b = Button::danger(&label).size(small).show(ui);
            if b.clicked() || keys::single(ui, "troops.disband.yes", 'Y', b.rect) {
                out.commands.push(GameCommand::DisbandContingents {
                    tag: tag.clone(),
                    contingents: ids.clone(),
                });
                lens.clear();
            }
            let label = f.tr("troops-disband-no");
            let b = Button::ghost(&label).size(small).show(ui);
            if b.clicked() || keys::single(ui, "troops.disband.no", 'N', b.rect) {
                lens.disband = false;
            }
        });
        return;
    }
    let largest = (cc.list.iter())
        .filter(|c| lens.chosen.contains(&c.id))
        .max_by_key(|c| (c.elements(), std::cmp::Reverse(c.id)))
        .map_or(ids[0], |c| c.id);
    let split = cc.check_split(&ids, PARTS[0]);
    let on_front = split == Err(Refusal::OnFront);
    if on_front {
        bf_ui_kit::small(ui, &f.tr("troops-front-held"));
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
        if on_front {
            let label = f.tr("troops-to-reserve");
            let b = Button::secondary(&label).size(small).show(ui);
            if b.clicked() || keys::single(ui, "troops.reserve", 'H', b.rect) {
                lens.click(f, &Spot::Reserve, out);
            }
        } else {
            let merge = cc.check_merge(&ids, largest);
            let label = f.tr("troops-merge");
            let b = Button::secondary(&label).size(small).enabled(merge.is_ok());
            let b = b.show(ui);
            if merge.is_ok() && (b.clicked() || keys::single(ui, "troops.merge", 'J', b.rect)) {
                out.commands.push(GameCommand::MergeContingents {
                    tag: tag.clone(),
                    contingents: ids.clone(),
                    into: largest,
                });
                lens.clear();
            }
            for parts in PARTS {
                let can = cc.check_split(&ids, parts);
                let id = if parts == PARTS[0] {
                    "troops-split"
                } else {
                    "troops-split-short"
                };
                let label = f.with(id, &[("parts", Arg::Num(f64::from(parts)))]);
                let why = can.err().map(|r| refused(i18n, r)).unwrap_or_default();
                let b = Button::secondary(&label).size(small).enabled(can.is_ok());
                let b = b
                    .show(ui)
                    .on_disabled_hover_text(bf_ui_kit::tooltip_text(&why));
                let id = format!("troops.split.{parts}");
                let key = parts.to_string();
                if can.is_ok() && (b.clicked() || keys::item(ui, 'S', id, &key, b.rect)) {
                    out.commands.push(GameCommand::SplitContingents {
                        tag: tag.clone(),
                        contingents: ids.clone(),
                        parts,
                    });
                    lens.clear();
                }
            }
            if let Some(parts) = u8::try_from(ids.len()).ok().filter(|n| *n > 1) {
                let can = cc.check_regroup(&ids, parts);
                let label = f.tr("troops-regroup");
                let b = Button::secondary(&label).size(small).enabled(can.is_ok());
                let tip = f.with("troops-regroup-tip", &[("n", count(ids.len()))]);
                let why = (can.as_ref().err()).map_or_else(String::new, |r| refused(i18n, *r));
                let b = (b.show(ui).on_hover_text(bf_ui_kit::tooltip_text(&tip)))
                    .on_disabled_hover_text(bf_ui_kit::tooltip_text(&why));
                if can.is_ok() && (b.clicked() || keys::single(ui, "troops.regroup", 'R', b.rect)) {
                    out.commands.push(GameCommand::RegroupContingents {
                        tag: tag.clone(),
                        contingents: ids.clone(),
                        parts,
                    });
                    lens.clear();
                }
            }
        }
        if let [one] = ids[..] {
            let label = f.tr("troops-name");
            let b = Button::secondary(&label).size(small).show(ui);
            if b.clicked() || keys::single(ui, "troops.name", 'N', b.rect) {
                let name = cc.get(one).and_then(|c| c.name.clone());
                lens.naming = Some((one, name.unwrap_or_default()));
                ui.memory_mut(|m| m.request_focus(field_id()));
            }
        }
        if f.src.goals && matches!(at, Spot::Theatre(_)) {
            let on = !(cc.list.iter())
                .filter(|c| lens.chosen.contains(&c.id))
                .all(|c| c.pinned);
            let label = f.tr(if on { "troops-pin" } else { "troops-unpin" });
            let tip = bf_ui_kit::tooltip_text(&f.tr("troops-pin-tip"));
            let b = Button::secondary(&label).size(small).show(ui);
            let b = b.on_hover_text(tip);
            if b.clicked() || keys::single(ui, "troops.pin", 'P', b.rect) {
                out.commands.push(GameCommand::PinContingents {
                    tag: tag.clone(),
                    contingents: ids.clone(),
                    on,
                });
            }
        }
        let label = f.tr("troops-disband");
        let b = Button::ghost(&label).size(small).show(ui);
        if b.clicked() || keys::single(ui, "troops.disband", 'D', b.rect) {
            lens.disband = true;
        }
    });
    if on_front {
        return;
    }
    // What joining comes to, or why it cannot be done.
    match cc.check_merge(&ids, largest) {
        Ok(cohesion) => {
            let of = || (f.units.iter()).filter(|u| ids.contains(&u.row.id));
            let men = of().map(|u| u.row.men).sum::<u64>();
            let mean = of().map(|u| u.cohesion * u.row.men as f64).sum::<f64>() / men.max(1) as f64;
            let args = [
                ("n", count(ids.len())),
                ("men", arg(f.men(men))),
                ("from", arg(f.share(mean))),
                ("to", arg(f.share(cohesion.to_f64_lossy()))),
                ("weeks", Arg::Num(COHESION_WEEKS as f64)),
            ];
            bf_ui_kit::small(ui, &f.with("troops-merge-said", &args));
        }
        Err(Refusal::Missing) => {
            bf_ui_kit::small(ui, &f.tr("contingents-no-pair"));
            if let Err(r) = split {
                bf_ui_kit::small(
                    ui,
                    &f.with("troops-split-no", &[("why", arg(refused(i18n, r)))]),
                );
            }
        }
        Err(r) => {
            bf_ui_kit::small(ui, &refused(i18n, r));
        }
    }
}

fn field_id() -> egui::Id {
    egui::Id::unique("troops.name.field")
}

/// The field of the name: Enter or the button saves it, Escape leaves it as it was.
fn name_field(ui: &mut Ui, f: &Frame<'_>, lens: &mut Lens, out: &mut Shut) {
    let Some((id, text)) = &mut lens.naming else {
        return;
    };
    // Escape belongs to the field: it does not go up a level.
    let mut close = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let hint = f.tr("contingents-name-field");
    let field = egui::TextEdit::singleline(text)
        .id(field_id())
        .font(bf_ui_kit::theme::sans_medium(bf_ui_kit::tokens::size::BODY))
        .text_color(ink(ui).text)
        .hint_text(hint)
        .char_limit(NAME_CHARS)
        .event_filter(egui::EventFilter {
            horizontal_arrows: true,
            escape: true,
            ..Default::default()
        });
    let field = ui.add_sized([ui.available_width(), control::HEIGHT_SM], field);
    let mut save = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.horizontal(|ui| {
        let label = f.tr("contingents-name-save");
        let b = Button::primary(&label).size(ButtonSize::Small).show(ui);
        save |= b.clicked() || keys::single(ui, "troops.name.save", 'Y', b.rect);
        let label = f.tr("contingents-name-cancel");
        let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
        close |= b.clicked() || keys::single(ui, "troops.name.cancel", 'N', b.rect);
    });
    let most = [("most", Arg::Num(NAME_CHARS as f64))];
    bf_ui_kit::small(ui, &f.with("contingents-name-help", &most));
    if save {
        let name = text.trim();
        out.commands.push(GameCommand::NameContingent {
            tag: f.v.tag.clone(),
            contingent: *id,
            name: (!name.is_empty()).then(|| name.to_owned()),
        });
        // Named, it leaves the group it was opened in.
        let id = *id;
        lens.alike = (!name.is_empty()).then_some(Alike::Named(id));
    }
    if save || close {
        ui.memory_mut(|m| m.surrender_focus(field_id()));
        lens.naming = None;
    }
}

/// The height of the field in the strip.
const FIELD_H: f32 = 40.0;

/// How many at a time, what is chosen and the last order.
fn strip(ui: &mut Ui, f: &Frame<'_>, lens: &mut Lens, out: &mut Shut) {
    let small = ButtonSize::Small;
    // The panel waits for a yes or a no: nothing here asks for something else.
    let asking = lens.asking();
    // The first line is as tall as its field from the start, or the words before it stand higher.
    let line = std::mem::replace(&mut ui.spacing_mut().interact_size.y, FIELD_H);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().interact_size.y = line;
        bf_ui_kit::small(ui, &f.tr("troops-step"));
        let options = [
            (Step::One, "1".to_owned()),
            (Step::Five, "5".to_owned()),
            (Step::Ten, "10".to_owned()),
            (Step::All, f.tr("troops-step-all")),
        ];
        let tips = ["1", "5", "0", "T"].map(|k| Tip::Item('W', format!("troops.step.{k}"), k));
        if keys::segmented(ui, &mut lens.step, &options, &tips) {
            lens.typed.clear();
            lens.restep(&f.units);
        }
        let field = ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            bf_ui_kit::text_field(ui, &mut lens.typed, 64.0)
        });
        let field = field.inner;
        if lens.typed.is_empty() && !field.has_focus() {
            let words = f.tr("troops-step-other");
            bf_ui_kit::build::field_hint(ui, field.rect, &words);
        }
        if field.changed() {
            lens.typed.retain(|c| c.is_ascii_digit());
            lens.typed.truncate(3);
            lens.step = if lens.typed.is_empty() {
                Step::One
            } else {
                Step::Typed
            };
            lens.restep(&f.units);
        }
        ui.add_space(space::LG);
        let men: u64 = f.units.iter().map(|u| u.row.men).sum();
        if lens.chosen.is_empty() {
            let args = [
                ("count", arg(f.count(f.units.len()))),
                ("men", arg(f.whole(men))),
            ];
            bf_ui_kit::small(ui, &f.with("troops-count-men", &args));
            return;
        }
        let args = [
            ("chosen", count(lens.chosen.len())),
            ("men", arg(f.whole(f.chosen_men(&lens.chosen)))),
        ];
        let words = f.with("troops-chosen", &args);
        let tip = bf_ui_kit::tooltip_text(&f.tr("troops-chosen-tip"));
        bf_ui_kit::small(ui, &words).on_hover_text(tip);
        if asking {
            return;
        }
        let label = f.tr(if lens.sending {
            "troops-send-back"
        } else {
            "troops-send"
        });
        let b = Button::primary(&label).size(small).show(ui);
        if b.clicked() || keys::single(ui, "troops.send", 'M', b.rect) {
            lens.sending = !lens.sending;
        }
        let label = f.tr("troops-clear");
        let b = Button::ghost(&label).size(small).show(ui);
        if b.clicked() || keys::single(ui, "troops.clear", 'L', b.rect) {
            lens.clear();
        }
    });
    ui.spacing_mut().interact_size.y = line;
    ui.horizontal_wrapped(|ui| {
        // Those on their way have the same order to take back, each in its line.
        let last = lens.last.clone().filter(|_| !asking && !lens.coming);
        let told = last.is_some();
        if let Some(last) = last {
            let args = [
                ("count", arg(f.count(last.ids.len()))),
                ("place", arg(f.name(&last.to))),
            ];
            bf_ui_kit::small(ui, &f.with("troops-order-last", &args));
            // Only those the simulation knows of and that did not leave yet.
            let still = (f.units.iter()).any(|u| {
                last.ids.contains(&u.row.id) && u.from.is_some() && !lens.is_gone(u.row.id)
            });
            if still {
                let label = f.tr("troops-undo");
                let tip = bf_ui_kit::tooltip_text(&f.tr("troops-undo-tip"));
                let b = Button::ghost(&label)
                    .size(small)
                    .show(ui)
                    .on_hover_text(tip);
                if b.clicked() || keys::single(ui, "troops.undo", 'Z', b.rect) {
                    out.commands.extend(call_back(f, &last.ids));
                    lens.last = None;
                }
            }
        }
        let hint = if lens.chosen.is_empty() {
            "troops-pick-hint"
        } else {
            "troops-aim-hint"
        };
        // One text: two that wrap one after the other would share a line.
        // Nor under an order just given: the strip would grow over the map.
        let hint = (!asking && !told).then(|| f.tr(hint));
        let enemy = f.cards.iter().any(|c| c.enemy.is_some());
        let legend = enemy.then(|| f.tr("troops-legend"));
        let words: Vec<String> = hint.into_iter().chain(legend).collect();
        bf_ui_kit::small(ui, &words.join(" "));
    });
}

/// The places beside their lines on the map, and those with no line in the corner.
fn seals(
    ui: &mut Ui,
    f: &Frame<'_>,
    room: Rect,
    lens: &mut Lens,
    hovered: &mut Option<Spot>,
    out: &mut Shut,
) {
    let src = f.src;
    let Some(camera) = src.view.camera else {
        return;
    };
    let mut taken: Vec<Rect> = Vec::new();
    let mut clicked = None;
    // From the foot up, in the corner.
    let mut foot = room.bottom();
    for at in [Spot::Idle, Spot::Reserve] {
        let Some(c) = f.card(&at) else {
            continue;
        };
        let (name, figure) = (f.name(&at), f.figure(c, true));
        let lines = short(f, lens, c);
        let plate = seal(f, lens, c, &name, &figure, &lines);
        let size = plate.size(ui).max(vec2(TRAY.min(room.width()), 0.0));
        let min = pos2(room.right() - size.x, foot - size.y);
        let rect = Rect::from_min_size(min, size);
        if rect.top() < room.top() {
            continue;
        }
        foot = rect.top() - space::XS;
        taken.push(rect);
        let r = plate.on_map(ui, egui::Id::NULL.with(("troops-seal", &at)), rect);
        if r.clicked() {
            clicked = Some(at.clone());
        }
        if r.hovered() {
            *hovered = Some(at);
        }
    }
    if (lens.stands_of.as_ref()).is_none_or(|of| !Arc::ptr_eq(of, f.v)) {
        lens.stands_of = Some(Arc::clone(f.v));
        lens.stands.clear();
    }
    for c in &f.cards {
        let stands = match &c.at {
            Spot::Gap(e) => src.view.fronts.gap_at(e),
            Spot::Front(id) => src.view.fronts.front_at(*id),
            Spot::Theatre(t) => theatre_at(f, lens, *t),
            Spot::Reserve | Spot::Idle => None,
        };
        let Some(stands) = stands else {
            continue;
        };
        let (name, figure) = (f.name(&c.at), f.figure(c, true));
        let lines = short(f, lens, c);
        let plate = seal(f, lens, c, &name, &figure, &lines);
        let size = plate.size(ui);
        let at: (Rect, &Camera) = (src.map_rect, &camera);
        // With no room beside its line, the panel still lists it.
        let Some((rect, line)) = src.view.fronts.beside(at, stands, size, room, &taken) else {
            continue;
        };
        taken.push(rect);
        lead(ui, rect, line);
        let r = plate.on_map(ui, egui::Id::NULL.with(("troops-seal", &c.at)), rect);
        if r.clicked() {
            clicked = Some(c.at.clone());
        }
        if r.hovered() {
            *hovered = Some(c.at.clone());
        }
    }
    if let Some(at) = clicked {
        lens.click(f, &at, out);
    }
}

fn seal<'a>(
    f: &Frame<'_>,
    lens: &Lens,
    c: &Card,
    name: &'a str,
    figure: &'a str,
    lines: &'a [(Tone, String)],
) -> Plate<'a> {
    let origin = f
        .units
        .iter()
        .any(|u| lens.chosen.contains(&u.row.id) && u.at == c.at);
    let open = lens.chosen.is_empty() && lens.open.as_ref() == Some(&c.at);
    let asked = lens.confirm.as_ref() == Some(&c.at);
    Plate {
        name,
        figure,
        lines,
        tint: f.tint(&c.at),
        picked: origin || open || asked,
    }
}

/// What a place says on the map: what is wrong, or what a click does.
fn short(f: &Frame<'_>, lens: &Lens, c: &Card) -> Vec<(Tone, String)> {
    if matches!(c.at, Spot::Gap(_)) {
        return Vec::new();
    }
    if lens.chosen.is_empty() {
        let sign = f.sign(c).map(|t| (Tone::Alarm, t));
        let line = sign.or_else(|| f.coming(c).map(|t| (Tone::Quiet, t)));
        return line.into_iter().collect();
    }
    if lens.confirm.as_ref() == Some(&c.at) {
        return vec![(Tone::Quiet, f.tr("troops-destination"))];
    }
    let origin = (f.units.iter()).any(|u| lens.chosen.contains(&u.row.id) && u.at == c.at);
    if lens.asking() && !origin {
        return Vec::new();
    }
    match f.act(&c.at, true) {
        Some(act) => vec![act],
        None => vec![(Tone::Quiet, f.tr("troops-origin"))],
    }
}

/// Where a theatre's men stand on the map: on the player's own land in it, or in the middle of it.
fn theatre_at(f: &Frame<'_>, lens: &mut Lens, theatre: u8) -> Option<[Pos2; 2]> {
    let src = f.src;
    let at = *lens.stands.entry(theatre).or_insert_with(|| {
        let theatres = src.world.theatres.as_deref()?;
        let all = || {
            let of = src.world.states.iter().map(|s| s.def.id);
            of.filter(|s| theatres.of(*s) == Some(theatre))
        };
        let me = src.world.countries.iter().find(|c| c.tag() == f.v.tag);
        let own: BTreeSet<u16> = (me.into_iter())
            .flat_map(|c| c.states.iter().chain(&c.colonial_states))
            .filter_map(|s| Some(src.world.states.get(*s)?.def.id))
            .collect();
        let mine: Vec<u16> = all().filter(|s| own.contains(s)).collect();
        let states = if mine.is_empty() {
            all().collect()
        } else {
            mine
        };
        crate::map::garrison_marks::anchor(src.world, src.map, &states)
    });
    at.map(|p| [p, p])
}

/// The panels of the screen keep the clicks on them; the height the content took.
pub fn covers(at: &Places, pos: Pos2) -> bool {
    at.panel.contains(pos) || at.strip.contains(pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_screen_leaves_the_map_its_room() {
        for (w, h) in [(1280.0, 720.0), (1440.0, 860.0), (1920.0, 1080.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
            let top = Rect::from_min_size(pos2(8.0, 8.0), vec2(400.0, 90.0));
            let at = places(screen, &[top], Some(92.0));
            assert!(at.panel.top() > top.bottom());
            assert!(!at.panel.intersects(at.map) && !at.strip.intersects(at.map));
            assert!(
                at.map.width() > w * 0.6 && at.map.height() > h * 0.6,
                "{at:?}"
            );
        }
    }

    #[test]
    fn the_step_says_how_many_of_a_group() {
        let g = Group {
            alike: Alike::Mixed(Size::Small),
            ids: (0..8).collect(),
            men: 8000,
            cohesion: (1.0, 1.0),
        };
        let mut lens = Lens::new(None);
        lens.take(&Spot::Reserve, &g);
        assert_eq!(lens.chosen.len(), 1);
        lens.step = Step::Five;
        lens.take(&Spot::Reserve, &g);
        assert_eq!(lens.chosen.len(), 6);
        assert_eq!(lens.armed.as_ref().map(|a| a.n), Some(6));
        lens.step = Step::All;
        lens.take(&Spot::Reserve, &g);
        assert_eq!(lens.chosen.len(), 8);
        // Marking one by hand ends the count of the group.
        lens.mark(3, &g.ids, false);
        assert!(lens.armed.is_none() && !lens.chosen.contains(&3));
        lens.mark(1, &g.ids, true);
        assert!(lens.chosen.contains(&3));
    }
}
