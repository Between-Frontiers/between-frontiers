//! The stack of notices: paper discs one over another in a corner of the map, the first on top at
//! the right. Under the pointer they open in a row to the left, those near it grow, and the sheet
//! of the one pointed at lies under them. With the focus on a disc the arrows walk, Enter opens,
//! Delete takes a piece of news away and Escape closes.
//!
//! The disc a pointer is on is told by where it rests, never by where it was pushed to, and the
//! row opens around the disc the pointer came in by: the target does not run away.
//!
//! A notice that stands keeps its sheet out by itself until the player looks at it.

use std::collections::HashMap;

use egui::epaint::PathShape;
use egui::{
    Align2, Color32, EventFilter, Id, Key, Modifiers, Order, Pos2, Rect, Response, Sense, Shape,
    Stroke, Ui, Vec2, pos2, vec2,
};

use crate::components::{Button, ButtonSize};
use crate::icons::{Icon, close_button, paint_icon};
use crate::surface::one_line;
use crate::texture::{Grain, grain_shape};
use crate::theme::{sans, sans_medium, sans_semibold};
use crate::tokens::{color, dossier, night, radius, shadow, size, space};

/// Width of a disc at rest.
pub const DISC: f32 = 40.0;
/// Closed, the discs are no farther apart than this, and open, no nearer when there is room.
const STEP: f32 = 32.0;
const STEP_OPEN: f32 = DISC + space::SM;
/// How much a disc grows under the pointer, and how far from it the growth reaches.
const GROW: f32 = 0.55;
const REACH: f32 = 96.0;
/// From the top of the row to the sheet.
const SHEET_TOP: f32 = 76.0;
const SHEET_W: f32 = 330.0;
/// Seconds the sheet waits for the pointer on its way, and a title stays under an arrival.
const WAIT: f64 = 0.26;
const TAG: f64 = 4.0;
/// Share of the way left that a disc covers in a sixtieth of a second.
const EASE: f32 = 0.24;
/// The size of the last disc when every notice is in sight.
const QUIET: f32 = 0.7;
/// The last slot: those that did not fit, and the way to all that was told.
const MORE: &str = "+";

/// What a notice is to the player, told by the ring's colour and by the mark of the seal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Asks,
    Bad,
    Own,
    Good,
}

impl Tone {
    fn color(self) -> Color32 {
        match self {
            Tone::Asks => dossier::INK_ASKS,
            Tone::Bad => dossier::STAMP,
            Tone::Own => dossier::INK_HEADING,
            Tone::Good => dossier::INK_POSITIVE,
        }
    }
}

/// One notice, its texts already in the player's language.
#[derive(Clone, Debug)]
pub struct Disc {
    /// Tells it from the others, from one frame to the next.
    pub key: String,
    pub icon: Icon,
    pub tone: Tone,
    /// How many things it holds; more than one shows in the seal.
    pub count: usize,
    /// The share of the time to answer still left.
    pub left: Option<f32>,
    /// The same time in two words, written on the disc in place of the seal.
    pub wait: Option<String>,
    /// Not looked at yet.
    pub fresh: bool,
    /// Its sheet stays out, without the pointer, until the player goes where it leads or folds it.
    pub stand: bool,
    pub title: String,
    /// The nature, and since when.
    pub when: String,
    pub lines: Vec<String>,
    /// The button of the sheet; a click on the disc does the same. `None` when it leads nowhere.
    pub action: Option<String>,
    /// The player may take it away.
    pub news: bool,
}

/// The texts of the stack itself.
#[derive(Clone, Debug, Default)]
pub struct Words {
    pub name: String,
    pub remove: String,
    /// The button that folds a sheet that stands.
    pub fold: String,
    /// The notices that did not fit, and the button that shows them all.
    pub more: String,
    pub open_all: String,
}

/// What the stack remembers between frames.
#[derive(Clone, Debug, Default)]
pub struct Stack {
    /// Where the sheets must lie, when a panel beside the stack is not to be covered; without it,
    /// anywhere on the screen.
    pub room: Option<Rect>,
    /// The bars of the screen: a sheet that would cross one lies under it.
    pub bars: Vec<Rect>,
    /// The window that is open: the sheets lie beside it where there is room.
    pub window: Option<Rect>,
    open: bool,
    /// Escape closed it: it stays closed until the pointer leaves.
    shut: bool,
    /// The disc the row opened around.
    anchor: usize,
    picked: Option<String>,
    /// When the pointer left.
    left: Option<f64>,
    sheet: Option<Rect>,
    /// The title under the last arrival, and when it goes.
    tag: Option<(String, f64)>,
    /// Where each disc is drawn: across from the right end, down from the top, and its scale.
    at: HashMap<String, [f32; 3]>,
}

impl Stack {
    pub fn open(&self) -> bool {
        self.open
    }

    /// Closes it until the pointer leaves and comes back.
    pub fn close(&mut self) {
        self.open = false;
        self.shut = true;
        self.picked = None;
        self.left = None;
        self.sheet = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Open(String),
    Dismiss(String),
    /// Folded back into its disc, where it goes on waiting.
    Fold(String),
    /// Every notice of the session.
    More,
}

/// What came of a frame.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub act: Option<Act>,
    /// The disc whose sheet is out.
    pub seen: Option<String>,
    /// Where each disc lies, in the order given.
    pub discs: Vec<(String, Rect)>,
    pub sheet: Option<Rect>,
}

/// Where a disc lies: its middle at rest, the middle and the scale it is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    base: f32,
    x: f32,
    scale: f32,
}

/// The closed stack: `n` discs from the right end, as far apart as `width` allows.
fn closed(n: usize, right: f32, width: f32) -> Vec<Place> {
    let step = ((width - DISC) / n.saturating_sub(1).max(1) as f32).clamp(0.0, STEP);
    (0..n)
        .map(|i| {
            let x = right - DISC / 2.0 - step * i as f32;
            Place {
                base: x,
                x,
                scale: (1.0 - 0.05 * i as f32).max(0.8),
            }
        })
        .collect()
}

/// The open row around disc `anchor`, which stays where it was closed, like those at its right;
/// the ones at its left spread down to `least`. `pointer` is what makes them grow.
fn opened(rest: &[Place], anchor: usize, least: f32, pointer: f32) -> Vec<Place> {
    let n = rest.len();
    let anchor = anchor.min(n.saturating_sub(1));
    let Some(from) = rest.get(anchor).map(|p| p.base) else {
        return Vec::new();
    };
    let grown = DISC * (1.0 + GROW);
    let after = (n - 1 - anchor).max(1) as f32;
    let step = ((from - least - grown) / after).clamp(8.0, STEP_OPEN);
    let mut out: Vec<Place> = (0..n)
        .map(|i| {
            let base = if i <= anchor {
                rest[i].base
            } else {
                from - step * (i - anchor) as f32
            };
            let d = (pointer - base).abs();
            let wave = if d < REACH {
                (1.0 + (std::f32::consts::PI * d / REACH).cos()) / 2.0
            } else {
                0.0
            };
            Place {
                base,
                x: base,
                scale: 1.0 + GROW * wave,
            }
        })
        .collect();
    // The one pointed at stays on its base and those at its left make room for it; at its right
    // there is none to make.
    let on = nearest(&out, pointer);
    let mut push = 0.0;
    for i in on + 1..n {
        push += DISC * ((out[i - 1].scale + out[i].scale) / 2.0 - 1.0);
        out[i].x = (out[i].base - push).max(least + DISC * out[i].scale / 2.0);
    }
    out
}

/// The disc whose place at rest is nearest to `x`.
fn nearest(places: &[Place], x: f32) -> usize {
    let far = |p: &Place| (p.base - x).abs();
    (0..places.len())
        .min_by(|a, b| far(&places[*a]).total_cmp(&far(&places[*b])))
        .unwrap_or(0)
}

/// The square of a disc drawn at `x` with its top at `top`.
fn square(x: f32, top: f32, scale: f32) -> Rect {
    let side = DISC * scale;
    Rect::from_min_size(pos2(x - side / 2.0, top), Vec2::splat(side))
}

fn disc_id(key: &str) -> Id {
    Id::unique("bf-notice-stack").with(key)
}

/// Gives the keyboard to the first disc: its sheet opens and the arrows walk from it.
pub fn focus(ui: &Ui, discs: &[Disc]) {
    let first = discs.first().map_or(MORE, |d| d.key.as_str());
    ui.memory_mut(|m| m.request_focus(disc_id(first)));
}

/// Shows the stack in `dock`, its first disc at the right end; `hidden` more did not fit. The last
/// disc leads to every notice of the session, and stands there alone when there is no other.
/// `arrived` are the discs that came in sight in this frame, and `calm` asks for no movement.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    dock: Rect,
    discs: &[Disc],
    hidden: usize,
    words: &Words,
    state: &mut Stack,
    arrived: &[String],
    calm: bool,
) -> Shown {
    let mut keys: Vec<&str> = discs.iter().map(|d| d.key.as_str()).collect();
    keys.push(MORE);
    let n = keys.len();
    let screen = ui.ctx().content_rect();
    // A window made tiny, or put away, has no room for a sheet.
    if screen.width() < SHEET_W {
        return Shown::default();
    }
    let room = (state.room)
        .filter(|r| r.width() >= SHEET_W + space::XL)
        .unwrap_or(screen);
    let top = dock.top();
    let (now, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.1)));
    let least = screen.left() + space::MD;
    let rest = closed(n, dock.right(), dock.width());

    // Who the player is at: the disc with the keyboard, or the one under the pointer.
    let mut focused = keys
        .iter()
        .position(|k| ui.memory(|m| m.has_focus(disc_id(k))));
    let (pointer, moved, held) = ui.input(|i| {
        let p = &i.pointer;
        (p.hover_pos(), p.delta() != Vec2::ZERO, p.any_down())
    });
    let walked = walk(ui, &keys, &mut focused);
    let mut out = Shown::default();
    if walked == Walk::Close {
        state.close();
    }
    let pointer = pointer.filter(|p| {
        let sheet = state.sheet.is_some_and(|s| s.contains(*p));
        sheet || ui.ctx().layer_id_at(*p).is_none_or(|l| l == ui.layer_id())
    });
    let zone = square(rest[0].x, top, 1.0)
        .union(square(rest[n - 1].x, top, 1.0))
        .expand2(vec2(6.0, 4.0));
    let grown = DISC * (1.0 + GROW);
    let row = |places: &[Place]| {
        Rect::from_min_max(
            pos2(places[n - 1].base - grown / 2.0 - 6.0, top - 6.0),
            pos2(dock.right() + 6.0, top + grown),
        )
    };
    let at_rest = opened(&rest, state.anchor, least, f32::MAX);
    let inside = pointer.is_some_and(|p| {
        if !state.open {
            return zone.contains(p);
        }
        let sheet = state.sheet.is_some_and(|s| {
            // The gap between the row and the sheet is part of the way.
            let way = Rect::from_min_max(pos2(s.left(), top), s.max);
            // One that lies aside is reached along the row, and down its near edge.
            let aside = row(&at_rest).union(s);
            let aside = Rect::from_min_max(aside.min, pos2(aside.right(), s.top() + DISC));
            way.expand(4.0).contains(p) || aside.contains(p)
        });
        row(&at_rest).contains(p) || sheet
    });
    if !inside && pointer.is_none_or(|p| !zone.contains(p)) {
        state.shut = false;
    }
    if let Some(f) = focused {
        if !state.open {
            state.open = true;
            state.anchor = 0;
        }
        state.left = None;
        state.picked = Some(keys[f].to_owned());
    } else if inside && !state.shut {
        if let Some(p) = pointer.filter(|_| !state.open && !held) {
            state.open = true;
            state.anchor = nearest(&rest, p.x);
            state.picked = Some(keys[state.anchor].to_owned());
        }
        state.left = None;
    } else if state.open {
        let since = *state.left.get_or_insert(now);
        if now - since >= WAIT {
            state.open = false;
            state.picked = None;
            state.left = None;
            state.sheet = None;
        } else {
            ui.ctx()
                .request_repaint_after_secs((WAIT - (now - since)) as f32);
        }
    }
    let at_rest = opened(&rest, state.anchor, least, f32::MAX);
    if state.open
        && let Some(p) = pointer.filter(|p| row(&at_rest).contains(*p))
        && (moved || focused.is_none())
    {
        let on = nearest(&at_rest, p.x);
        state.picked = Some(keys[on].to_owned());
        // The hand on the mouse takes over from the keyboard.
        if let Some(f) = focused.take_if(|f| *f != on) {
            ui.memory_mut(|m| m.surrender_focus(disc_id(keys[f])));
        }
    }
    let picked = state
        .picked
        .as_deref()
        .and_then(|k| keys.iter().position(|x| *x == k));
    if state.open && picked.is_none() {
        // It left the stack while its sheet was out.
        state.picked = Some(keys[0].to_owned());
    }
    let picked = state.open.then(|| picked.unwrap_or(0));
    let places = match picked {
        Some(k) => {
            let x = pointer
                .filter(|p| focused.is_none() && row(&at_rest).contains(*p))
                .map_or(at_rest[k].base, |p| p.x);
            opened(&rest, state.anchor, least, x)
        }
        None => rest,
    };

    // The stack as one thing, for a screen reader.
    let whole = places
        .iter()
        .map(|p| square(p.x, top, p.scale))
        .reduce(Rect::union)
        .unwrap_or(dock)
        .expand(1.0)
        .intersect(screen);
    ui.interact(whole, disc_id("whole"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, &words.name));

    // The nearest to the one pointed at lies on top; closed, the first.
    let on = picked.unwrap_or(0);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|i| std::cmp::Reverse(i.abs_diff(on)));
    state.at.retain(|k, _| keys.contains(&k.as_str()));
    let k = if calm {
        1.0
    } else {
        1.0 - (1.0 - EASE).powf(dt * 60.0)
    };
    let mut moving = false;
    out.discs = vec![(String::new(), Rect::NOTHING); n];
    for i in order {
        let (key, place) = (keys[i], places[i]);
        let target = [place.x - dock.right(), 0.0, place.scale];
        let new = arrived.iter().any(|a| a == key) && !calm;
        let at = state.at.entry(key.to_owned()).or_insert(if new {
            [target[0], -46.0, 0.7]
        } else {
            target
        });
        for (v, t) in at.iter_mut().zip(target) {
            *v += (t - *v) * k;
            if (t - *v).abs() < 0.004 {
                *v = t;
            }
            moving |= *v != t;
        }
        let drawn = square(at[0] + dock.right(), top + at[1], at[2]);
        // The click takes the place it goes to, so a disc on its way is not missed.
        let rect = square(place.x, top, place.scale);
        out.discs[i] = (key.to_owned(), rect);
        let r = ui.interact(rect, disc_id(key), Sense::click());
        let focus_ring = r.has_focus();
        if focus_ring {
            // The arrows and Escape are the stack's while it has the keyboard.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    r.id,
                    EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
            });
        }
        let act = match discs.get(i) {
            Some(d) => {
                paint(ui, drawn, d, focus_ring);
                clicked(d, &r)
            }
            None => {
                paint_more(ui, drawn, hidden, focus_ring);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words.more));
                r.clicked().then_some(Act::More)
            }
        };
        if act.is_some() {
            out.act = act;
        }
        r.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    if moving {
        ui.ctx().request_repaint();
    }
    if walked == Walk::Remove
        && let Some(d) = picked.and_then(|k| discs.get(k)).filter(|d| d.news)
    {
        out.act = Some(Act::Dismiss(d.key.clone()));
    }

    if let Some(k) = picked {
        state.tag = None;
        let at = pos2(places[k].base, (top + SHEET_TOP).max(room.top()));
        let around = Around::clear(at, room, &state.bars, state.window);
        let (rect, act) = match discs.get(k) {
            Some(d) => {
                out.seen = Some(d.key.clone());
                sheet(ui, &around, d, words, false)
            }
            None => {
                let all = Disc {
                    key: MORE.to_owned(),
                    icon: Icon::More,
                    tone: Tone::Own,
                    count: 1,
                    left: None,
                    wait: None,
                    fresh: false,
                    stand: false,
                    title: words.more.clone(),
                    when: String::new(),
                    lines: Vec::new(),
                    action: Some(words.open_all.clone()),
                    news: false,
                };
                let (rect, act) = sheet(ui, &around, &all, words, false);
                (rect, act.map(|_| Act::More))
            }
        };
        state.sheet = Some(rect);
        out.sheet = Some(rect);
        out.act = out.act.take().or(act);
        if matches!(out.act, Some(Act::Open(_) | Act::More)) {
            // What it leads to must be seen.
            if let Some(f) = focused {
                ui.memory_mut(|m| m.surrender_focus(disc_id(keys[f])));
            }
            state.close();
        }
    } else if let Some((d, place)) = discs.iter().zip(&places).find(|(d, _)| d.stand) {
        // Shown is not looked at: `seen` waits for the pointer or for a button.
        state.tag = None;
        let at = pos2(place.base, (top + SHEET_TOP).max(room.top()));
        let around = Around::clear(at, room, &state.bars, state.window);
        let (rect, act) = sheet(ui, &around, d, words, true);
        state.sheet = Some(rect);
        out.sheet = Some(rect);
        out.act = out.act.take().or(act);
        if matches!(out.act, Some(Act::Open(_) | Act::More)) {
            state.close();
        }
    } else {
        state.sheet = None;
        if let Some(a) = arrived.last() {
            state.tag = Some((a.clone(), now + TAG));
        }
        tag(ui, dock, discs, state, now);
    }
    out
}

/// What the keyboard asked of the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Walk {
    No,
    Close,
    Remove,
}

/// Reads the keys while a disc has the keyboard, and moves the focus with the arrows.
fn walk(ui: &Ui, keys: &[&str], focused: &mut Option<usize>) -> Walk {
    let Some(f) = *focused else {
        return Walk::No;
    };
    let (left, right, close, remove) = ui.input_mut(|i| {
        let mut key = |k| i.consume_key(Modifiers::NONE, k);
        (
            key(Key::ArrowLeft),
            key(Key::ArrowRight),
            key(Key::Escape),
            key(Key::Delete),
        )
    });
    if close {
        ui.memory_mut(|m| m.surrender_focus(disc_id(keys[f])));
        *focused = None;
        return Walk::Close;
    }
    // The first is at the right end.
    let to = match (left, right) {
        (true, false) => (f + 1).min(keys.len() - 1),
        (false, true) => f.saturating_sub(1),
        _ => f,
    };
    if to != f {
        ui.memory_mut(|m| m.request_focus(disc_id(keys[to])));
        *focused = Some(to);
    }
    if remove { Walk::Remove } else { Walk::No }
}

fn clicked(d: &Disc, r: &Response) -> Option<Act> {
    // One that leads nowhere is read, not pressed.
    let role = if d.action.is_some() {
        egui::Role::Button
    } else {
        egui::Role::Image
    };
    r.widget_info(|| egui::WidgetInfo::labeled(role, true, &d.title));
    if r.secondary_clicked() && d.news {
        return Some(Act::Dismiss(d.key.clone()));
    }
    (r.clicked() && d.action.is_some()).then(|| Act::Open(d.key.clone()))
}

fn paper(ui: &Ui, rect: Rect, ring: Stroke, focus: bool) {
    let p = ui.painter();
    let (c, r) = (rect.center(), rect.width() / 2.0);
    let round = r.round().clamp(0.0, 255.0) as u8;
    p.add(shadow::SLIP.as_shape(rect, round));
    p.circle_filled(c, r, dossier::PAPER_RAISED);
    p.add(grain_shape(ui, rect, round, Grain::Paper));
    p.circle_stroke(c, r - ring.width / 2.0, ring);
    if focus {
        p.circle_stroke(c, r + 2.0, Stroke::new(2.0, night::ACCENT_HOVER));
    }
}

fn paint(ui: &Ui, rect: Rect, d: &Disc, focus: bool) {
    let tint = d.tone.color();
    let scale = rect.width() / DISC;
    let width = 2.5 * scale;
    let ring = match d.left {
        Some(_) => Stroke::new(width, dossier::PAPER_SUNKEN),
        None => Stroke::new(width, tint),
    };
    paper(ui, rect, ring, focus);
    let p = ui.painter();
    if let Some(share) = d.left {
        // The ring empties until the last day to answer.
        let arc = arc(rect.center(), rect.width() / 2.0 - width / 2.0, share);
        p.add(PathShape::line(arc, Stroke::new(width, tint)));
    }
    let figure = Rect::from_center_size(rect.center(), rect.size() * 0.5);
    paint_icon(ui, d.icon, figure, dossier::INK);
    if let Some(wait) = &d.wait {
        let text = p.layout_no_wrap(
            wait.clone(),
            sans_semibold(size::CAPTION),
            dossier::ON_STAMP,
        );
        let at = pos2(rect.center().x, rect.bottom() - 2.0);
        let slip = Rect::from_center_size(at, text.size() + vec2(space::SM, 0.0));
        p.rect(
            slip,
            radius::SM,
            tint,
            Stroke::new(1.0, dossier::PAPER_RAISED),
            egui::StrokeKind::Outside,
        );
        p.galley(at - text.size() / 2.0, text, dossier::ON_STAMP);
    }
    let seal = rect.center() + Vec2::splat(rect.width() * 0.34);
    let r = 8.5 * scale;
    if d.wait.is_none() {
        paint_seal(ui, seal, r, d);
    }
    if d.fresh {
        let at = rect.center() + vec2(rect.width() * 0.36, rect.width() * -0.36);
        p.circle(
            at,
            4.5 * scale,
            night::ACCENT_HOVER,
            Stroke::new(1.0, dossier::INK),
        );
    }
}

/// The seal of a disc: how many things it holds, or the mark of its nature.
fn paint_seal(ui: &Ui, seal: Pos2, r: f32, d: &Disc) {
    let (p, tint) = (ui.painter(), d.tone.color());
    p.circle(seal, r, tint, Stroke::new(1.0, dossier::PAPER_RAISED));
    if d.count > 1 {
        p.text(
            seal,
            Align2::CENTER_CENTER,
            d.count.to_string(),
            sans_semibold(size::SMALL),
            dossier::ON_STAMP,
        );
    } else {
        mark(ui, d.tone, seal, r * 0.55);
    }
}

/// The part `share` of a ring, from the top and with the clock.
fn arc(c: Pos2, r: f32, share: f32) -> Vec<Pos2> {
    let share = share.clamp(0.0, 1.0);
    let steps = (48.0 * share).ceil().max(1.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = std::f32::consts::TAU * share * i as f32 / steps as f32;
            c + vec2(a.sin(), -a.cos()) * r
        })
        .collect()
}

/// The mark of a nature, `r` from its middle to its edge.
fn mark(ui: &Ui, tone: Tone, c: Pos2, r: f32) {
    let p = ui.painter();
    let ink = dossier::ON_STAMP;
    let triangle = |down: f32| {
        let points = vec![
            c + vec2(-r, -r * 0.7 * down),
            c + vec2(r, -r * 0.7 * down),
            c + vec2(0.0, r * down),
        ];
        Shape::convex_polygon(points, ink, Stroke::NONE)
    };
    match tone {
        Tone::Asks => {
            let bar = Rect::from_center_size(c - vec2(0.0, r * 0.35), vec2(r * 0.45, r * 1.3));
            p.rect_filled(bar, radius::HAIR, ink);
            p.circle_filled(c + vec2(0.0, r * 0.8), r * 0.27, ink);
        }
        Tone::Bad => {
            p.add(triangle(1.0));
        }
        Tone::Good => {
            p.add(triangle(-1.0));
        }
        Tone::Own => {
            // Three quarters of a turn, and the head of its arrow.
            let turn = arc(c, r * 0.8, 0.75);
            let end = turn[turn.len() - 1];
            p.add(PathShape::line(turn, Stroke::new(r * 0.35, ink)));
            let head = vec![
                end + vec2(-r * 0.55, 0.0),
                end + vec2(r * 0.55, 0.0),
                end + vec2(0.0, -r * 0.7),
            ];
            p.add(Shape::convex_polygon(head, ink, Stroke::NONE));
        }
    }
}

fn paint_more(ui: &Ui, rect: Rect, hidden: usize, focus: bool) {
    let ring = Stroke::new(1.5, dossier::CONTROL_BORDER);
    if hidden == 0 {
        // Nothing waits behind it: smaller than a notice, and without a figure.
        let small = Rect::from_center_size(rect.center(), rect.size() * QUIET);
        paper(ui, small, ring, focus);
        let figure = Rect::from_center_size(small.center(), small.size() * 0.55);
        paint_icon(ui, Icon::More, figure, dossier::INK);
        return;
    }
    paper(ui, rect, ring, focus);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!("+{hidden}"),
        sans_semibold(size::LABEL),
        dossier::INK,
    );
}

struct Around {
    /// The middle of the disc it belongs to.
    middle: f32,
    top: f32,
    screen: Rect,
}

impl Around {
    /// For the disc and the top `at`: beside `window` where `room` leaves a sheet's width there,
    /// and under the `bars` the sheet would cross.
    fn clear(at: Pos2, room: Rect, bars: &[Rect], window: Option<Rect>) -> Self {
        let mut around = Around {
            middle: at.x,
            top: at.y,
            screen: room,
        };
        let across = |a: &Around, r: &Rect| {
            let (left, width) = a.span();
            left < r.right() && r.left() < left + width
        };
        if let Some(w) = window.filter(|w| across(&around, w)) {
            let least = SHEET_W + space::XL;
            if room.right() - w.right() >= least {
                around.screen.min.x = w.right();
            } else if w.left() - room.left() >= least {
                around.screen.max.x = w.left();
            }
        }
        for bar in bars {
            if across(&around, bar) && bar.top() <= around.top {
                around.top = around.top.max(bar.bottom() + space::SM);
            }
        }
        around
    }

    /// The left of the sheet and its width.
    fn span(&self) -> (f32, f32) {
        let width = SHEET_W.min(self.screen.width() - space::XL);
        let least = self.screen.left() + space::MD;
        let most = (self.screen.right() - space::MD - width).max(least);
        ((self.middle - width / 2.0).clamp(least, most), width)
    }
}

/// The sheet of a disc: what happened, since when, and what can be done. One that stands has a
/// button to fold it.
fn sheet(ui: &Ui, around: &Around, d: &Disc, words: &Words, stands: bool) -> (Rect, Option<Act>) {
    let (left, width) = around.span();
    let mut act = None;
    let shown = egui::Area::new(disc_id("sheet"))
        .order(Order::Foreground)
        .fixed_pos(pos2(left, around.top))
        .show(ui.ctx(), |ui| {
            let under = ui.painter().add(Shape::Noop);
            let frame = crate::components::overlay_frame().inner_margin(space::MD);
            let inner = frame.show(ui, |ui| {
                ui.set_width(width - space::XL - 2.0);
                ui.spacing_mut().item_spacing.y = space::XS;
                let font = sans_semibold(size::BODY_LG);
                if d.news || stands {
                    let away = if stands { &words.fold } else { &words.remove };
                    ui.horizontal_top(|ui| {
                        let title = ui.available_width() - 32.0 - space::SM;
                        ui.vertical(|ui| {
                            ui.set_width(title);
                            line(ui, &d.title, font, color::TEXT);
                        });
                        if close_button(ui, away, away).clicked() {
                            let key = d.key.clone();
                            act = Some(if stands {
                                Act::Fold(key)
                            } else {
                                Act::Dismiss(key)
                            });
                        }
                    });
                } else {
                    line(ui, &d.title, font, color::TEXT);
                }
                if !d.when.is_empty() {
                    line(ui, &d.when, sans_medium(size::SMALL), d.tone.color());
                }
                for text in &d.lines {
                    line(ui, text, sans(size::LABEL), color::TEXT);
                }
                if let Some(a) = &d.action {
                    crate::components::gap(ui, space::XS);
                    let open = Button::secondary(a).size(ButtonSize::Small).show(ui);
                    if open.clicked() {
                        act = Some(Act::Open(d.key.clone()));
                    }
                }
            });
            let rect = inner.response.rect;
            // The point that says whose sheet it is.
            let x = around
                .middle
                .clamp(rect.left() + space::LG, rect.right() - space::LG);
            let point = vec![
                pos2(x - 8.0, rect.top() + 1.0),
                pos2(x, rect.top() - 8.0),
                pos2(x + 8.0, rect.top() + 1.0),
            ];
            let edge = Stroke::new(1.0, dossier::FOLDER_EDGE);
            ui.painter().set(
                under,
                Shape::convex_polygon(point, color::SURFACE_OVERLAY, edge),
            );
            rect
        });
    let rect = shown.inner;
    shown
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, "notice"));
    (rect, act)
}

fn line(ui: &mut Ui, text: &str, font: egui::FontId, ink: Color32) {
    let text = egui::RichText::new(text).font(font).color(ink);
    ui.add(egui::Label::new(text).wrap().selectable(false));
}

/// The title under the closed stack for a moment, when something arrives.
fn tag(ui: &Ui, dock: Rect, discs: &[Disc], state: &mut Stack, now: f64) {
    let Some((key, until)) = &state.tag else {
        return;
    };
    let disc = discs.iter().find(|d| d.key == *key);
    let Some(d) = disc.filter(|_| now < *until) else {
        state.tag = None;
        return;
    };
    let text = one_line(
        ui,
        &d.title,
        sans_medium(size::LABEL),
        dossier::INK,
        SHEET_W - space::LG,
    );
    let room = text.size() + vec2(space::LG, space::SM);
    let min = pos2(dock.right() - room.x, dock.top() + DISC + space::SM);
    let rect = Rect::from_min_size(min, room);
    let p = ui.painter();
    p.add(shadow::SLIP.as_shape(rect, radius::SM));
    p.rect(
        rect,
        radius::SM,
        dossier::PAPER_RAISED,
        Stroke::new(1.0, d.tone.color()),
        egui::StrokeKind::Inside,
    );
    p.galley(rect.center() - text.size() / 2.0, text, dossier::INK);
    ui.ctx()
        .request_repaint_after_secs((*until - now).max(0.0) as f32);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet leaves the country's bar and the open window in sight, where the screen has room.
    #[test]
    fn the_sheet_keeps_off_the_bars_and_the_window() {
        let rect = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        let small = rect(0.0, 0.0, 1280.0, 720.0);
        let bars = [
            rect(12.0, 12.0, 794.0, 118.0),
            rect(934.0, 12.0, 334.0, 56.0),
        ];
        let a = Around::clear(pos2(901.0, 88.0), small, &bars, None);
        assert!(a.span().0 < bars[0].right() && a.top > bars[0].bottom());
        // Clear of the bar across, it stays near its disc.
        let far = Around::clear(pos2(1100.0, 88.0), small, &bars, None);
        assert_eq!(far.top, 88.0);

        let wide = rect(0.0, 0.0, 1600.0, 900.0);
        let folder = rect(78.0, 138.0, 1040.0, 746.0);
        let a = Around::clear(pos2(1111.0, 88.0), wide, &[], Some(folder));
        assert!(a.span().0 > folder.right());
        assert!(a.span().0 + a.span().1 < wide.right());
        // The folder moved to the right: on its left.
        let moved = rect(544.0, 138.0, 1040.0, 746.0);
        let a = Around::clear(pos2(1111.0, 88.0), wide, &[], Some(moved));
        assert!(a.span().0 + a.span().1 < moved.left());
        // No room on either side: over it, as near its disc as before.
        let full = Around::clear(pos2(901.0, 88.0), small, &[], Some(folder));
        assert_eq!(full.span().0, 736.0);
    }

    #[test]
    fn the_closed_stack_fits_its_room() {
        for n in 1..=9 {
            for width in [100.0, 106.0, 300.0] {
                let p = closed(n, 1000.0, width);
                let left = p[n - 1].x - DISC / 2.0;
                assert!(left >= 1000.0 - width - 0.01, "{n} in {width}: {left}");
                assert_eq!(p[0].x, 980.0);
                assert!(p.windows(2).all(|w| w[0].scale >= w[1].scale));
                assert!(p.iter().all(|p| p.scale >= 0.8));
            }
        }
    }

    /// The disc under the pointer when the row opens is the one the row opens on, and it does
    /// not move.
    #[test]
    fn the_target_does_not_run_away() {
        for n in 1..=9 {
            let rest = closed(n, 1000.0, 106.0);
            for (i, was) in rest.iter().enumerate() {
                let row = opened(&rest, i, 12.0, was.base);
                assert_eq!(nearest(&row, was.base), i, "{i} of {n}");
                assert_eq!(row[i].x, was.x);
                assert!((row[i].scale - 1.0 - GROW).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn the_open_row_keeps_its_order_and_the_screen() {
        let rest = closed(9, 600.0, 106.0);
        for least in [12.0, 200.0] {
            for x in 0..60 {
                let row = opened(&rest, 0, least, 10.0 * x as f32);
                assert!(row.windows(2).all(|w| w[0].x >= w[1].x), "at {x}");
                let last = row[8];
                assert!(last.x - DISC * last.scale / 2.0 >= least - 0.01, "at {x}");
            }
        }
    }

    /// Room enough: the discs do not cover one another where nobody points.
    #[test]
    fn the_open_row_spreads() {
        let rest = closed(5, 1000.0, 106.0);
        let row = opened(&rest, 0, 12.0, f32::MAX);
        assert!(row.windows(2).all(|w| w[0].x - w[1].x >= DISC));
        assert!(row.iter().all(|p| p.scale == 1.0));
    }

    #[test]
    fn the_ring_empties() {
        let c = Pos2::ZERO;
        assert_eq!(arc(c, 10.0, 0.0).len(), 2);
        let half = arc(c, 10.0, 0.5);
        assert!((half[half.len() - 1] - pos2(0.0, 10.0)).length() < 1e-3);
    }
}
