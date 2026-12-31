//! The war window's "Frentes" tab (switch `fronts`, the owner's FR1 to FR11): the player's drawn
//! fronts and divisions.
//!
//! - A strip on top: the fronts, the km of line no front covers (in red), the reserve, the
//!   divisions on the way and those sent nowhere.
//! - The order for every front against each enemy (`SetPosture`), those still to open included.
//! - One block per front: its colour (the map's "Frentes" lens), enemy, states, km of line, men
//!   per km, divisions and those on the way; its posture (`SetFrontPosture`), its objective, picked
//!   from the enemy states next to it (`SetFrontObjective`); drawing it on the map or editing
//!   its states in a list (`DrawFront`); deleting it (`DeleteFront`); selecting its divisions.
//! - With the switch `contingents` the army is in contingents: the same lines and orders, called so,
//!   those standing in their theatre too.
//! - The divisions: one line each (number, kind, men, place, weeks in transit), selected by a
//!   click, a range with Shift or by dragging over the lines, by kind, or all of a front; the
//!   selection's divisions and men, and "send to…" each front, the reserve or nowhere with the
//!   weeks by rail it takes (`SendDivisions`).
//! - Every act that leaves line uncovered (FR8) asks a second step, with the km in red, and a
//!   restore point before when the settings ask.
//!
//! Every decision holds at the click, even paused (#392); the lens follows.

use std::collections::BTreeSet;

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::contingents::Stand;
use bf_sim::war::fronts::Place;
use bf_ui_kit::palette;
use bf_ui_kit::tokens::{color, control, radius, size, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::{RichText, Sense, Ui, vec2};

use super::list_tools::{self, ListTools};
use crate::fronts_view::{Arrival, DivisionRow, FrontRow, FrontsView, LineState};
use crate::keys;
use crate::screens::map_pick::{Purpose, Request};
use crate::text::{country_name, with_article};
use crate::war_view::WarView;
use crate::world::World;

/// Height of a division's line.
const ROW: f32 = 26.0;
/// Most lines of divisions shown before the list scrolls.
const LIST_HEIGHT: f32 = 320.0;

/// A front being drawn: its states come from the map (`super::map_pick`) or from the list's
/// boxes, and it is saved here, in the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The front redrawn, or `None` for a new one.
    pub front: Option<u32>,
    pub enemy: String,
    pub states: BTreeSet<u16>,
}

/// An act that leaves line uncovered or men without one, waiting for its second step.
#[derive(Clone, Debug, PartialEq)]
struct Confirm {
    command: GameCommand,
    /// The sentence's key and the km left open.
    what: &'static str,
    km: f64,
    /// Men it leaves on fronts with no state.
    stranded: u64,
    /// Where it was asked: the second step shows there.
    at: At,
}

/// Where an act was asked, for its second step to show beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    Front(u32),
    Draft,
    Send,
}

/// Which divisions the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Show {
    #[default]
    All,
    Reserve,
    Idle,
    Moving,
    /// Contingents standing in their theatre.
    Theatre,
}

#[derive(Clone, Debug, Default)]
pub struct FrontsUi {
    pub selected: BTreeSet<u32>,
    /// The line a range starts from (a click, the start of a drag).
    anchor: Option<u32>,
    dragging: bool,
    pub draft: Option<Draft>,
    /// An objective chosen on the map (the front's id and the state), waiting for its order.
    pub objective: Option<(u32, u16)>,
    /// A choice on the map asked for this frame.
    pub pick: Option<Request>,
    confirm: Option<Confirm>,
    pub show: Show,
    /// The front to scroll to, chosen on the map. Over once shown.
    pub focus: Option<u32>,
}

#[derive(Default)]
pub struct Out {
    pub commands: Vec<GameCommand>,
    /// A command that leaves line uncovered was confirmed: a restore point first.
    pub gap: bool,
    /// Frame these states on the map ("see on the map": a front and the enemy states next to it).
    pub frame: Option<Vec<u16>>,
    /// The peace with this enemy, at the negotiation table.
    pub peace: Option<String>,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn state_name(i18n: &I18n, world: Option<&World>, id: u16) -> String {
    world
        .and_then(|w| w.states.get(usize::from(id).checked_sub(1)?))
        .map_or_else(|| id.to_string(), |s| crate::text::state_name(i18n, &s.def))
}

pub(super) fn place_name(i18n: &I18n, v: &FrontsView, p: Place) -> String {
    match p {
        Place::Front(id) => v.front(id).map_or_else(
            || i18n.tr("fronts-place-gone"),
            |f| {
                i18n.tr_args(
                    "fronts-front-name",
                    &[("enemy", arg(with_article(i18n, &f.enemy)))],
                )
            },
        ),
        Place::Reserve => i18n.tr("fronts-place-reserve"),
        Place::Idle => i18n.tr("fronts-place-idle"),
    }
}

/// What the texts call the player's units, for their `$army`.
pub(super) fn army(v: &FrontsView) -> (&'static str, Arg<'static>) {
    let of = if v.in_contingents() {
        "contingents"
    } else {
        "divisions"
    };
    ("army", Arg::Str(of))
}

/// A text with no other value than what the units are called.
fn army_text(i18n: &I18n, v: &FrontsView, id: &str) -> String {
    i18n.tr_args(id, &[army(v)])
}

/// Where a unit stands or goes, with the theatre a contingent out of the fronts is in.
fn stand_name(i18n: &I18n, v: &FrontsView, d: &DivisionRow) -> String {
    let theatre = (d.theatre.as_ref()).map(|t| arg(i18n.tr(&format!("theatre-{t}"))));
    let place = match d.place {
        Stand::Front(id) => return place_name(i18n, v, Place::Front(id)),
        Stand::Theatre => {
            let t = theatre.unwrap_or_else(|| arg(String::new()));
            return i18n.tr_args("fronts-place-theatre", &[("theatre", t)]);
        }
        Stand::Reserve => place_name(i18n, v, Place::Reserve),
        Stand::Idle => place_name(i18n, v, Place::Idle),
    };
    match theatre {
        Some(t) => i18n.tr_args("fronts-place-in", &[("place", arg(place)), ("theatre", t)]),
        None => place,
    }
}

pub(super) fn division_name(i18n: &I18n, v: &FrontsView, d: &DivisionRow) -> String {
    let unit = i18n.tr(&format!("unit-{}", d.unit));
    let kind = i18n.tr_args(
        "fronts-division",
        &[
            ("id", arg((d.id + 1).to_string())),
            ("unit", arg(unit)),
            ("generation", Arg::Num(f64::from(d.generation) + 1.0)),
        ],
    );
    let kind = if d.mixed {
        i18n.tr_args("fronts-mixed", &[("kind", arg(kind)), army(v)])
    } else {
        kind
    };
    match &d.name {
        Some(name) => i18n.tr_args(
            "fronts-named",
            &[("name", arg(name.clone())), ("kind", arg(kind))],
        ),
        None => kind,
    }
}

/// The button that sends `chosen` to `to`: its label, and whether any of them can go. `None` where
/// none of them is to be sent there.
fn send_label(
    i18n: &I18n,
    v: &FrontsView,
    chosen: &[&DivisionRow],
    to: Place,
) -> Option<(String, bool)> {
    let place = place_name(i18n, v, to);
    let going: Vec<&&DivisionRow> = (chosen.iter())
        .filter(|d| !d.under_way && d.place != to.into())
        .collect();
    if going.is_empty() {
        return None;
    }
    if to == Place::Idle {
        return Some((place, true));
    }
    let journeys: Vec<Arrival> = going.iter().filter_map(|d| v.journey(d, to)).collect();
    let lost = (journeys.iter()).filter(|j| **j == Arrival::NoWay).count();
    if lost == going.len() {
        return Some((
            i18n.tr_args("fronts-send-none", &[("place", arg(place))]),
            false,
        ));
    }
    let last = journeys.iter().filter_map(|j| match j {
        Arrival::In { weeks, .. } => Some(*weeks),
        _ => None,
    });
    let sea = |j: &Arrival| matches!(j, Arrival::In { by_sea: true, .. });
    let label = match last.max() {
        // The last of them has no date.
        _ if journeys.contains(&Arrival::Undated) => {
            i18n.tr_args("fronts-send-undated", &[("place", arg(place))])
        }
        Some(w) => i18n.tr_args(
            if journeys.iter().any(sea) {
                "fronts-send-sea"
            } else {
                "fronts-send-to"
            },
            &[("place", arg(place)), ("weeks", Arg::Num(f64::from(w)))],
        ),
        None => place,
    };
    let label = if lost > 0 {
        let n = Arg::Num(lost as f64);
        i18n.tr_args("fronts-send-part", &[("order", arg(label)), ("n", n)])
    } else {
        label
    };
    Some((label, true))
}

fn swatch(ui: &mut Ui, c: palette::Rgb) {
    let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    ui.painter().rect_filled(r, radius::XS, palette::fill(c));
}

/// The second step of an act that leaves line uncovered, where it was asked.
fn confirm_here(
    ui: &mut Ui,
    i18n: &I18n,
    v: &FrontsView,
    state: &mut FrontsUi,
    at: At,
    out: &mut Out,
) {
    let Some(c) = state.confirm.clone().filter(|c| c.at == at) else {
        return;
    };
    if c.stranded > 0 {
        let men = arg(i18n.compact_short(c.stranded as f64));
        bf_ui_kit::warn(ui, &i18n.tr_args("fronts-confirm-strand", &[("men", men)]));
    }
    if c.km > 0.0 {
        let km = arg(i18n.int(c.km.round() as i64));
        bf_ui_kit::warn(ui, &i18n.tr_args(c.what, &[("km", km), army(v)]));
    }
    ui.horizontal(|ui| {
        let yes = Button::primary(&i18n.tr("fronts-confirm-yes"))
            .size(ButtonSize::Small)
            .show(ui);
        if yes.clicked() || keys::single(ui, "fronts.confirm.yes", 'Y', yes.rect) {
            out.commands.push(c.command.clone());
            out.gap = true;
            state.confirm = None;
            match at {
                At::Send => state.selected.clear(),
                At::Draft => state.draft = None,
                At::Front(_) => {}
            }
        }
        let no = Button::ghost(&i18n.tr("fronts-confirm-no"))
            .size(ButtonSize::Small)
            .show(ui);
        if no.clicked() || keys::single(ui, "fronts.confirm.no", 'N', no.rect) {
            state.confirm = None;
        }
    });
}

/// The draft becomes a `DrawFront`; one that leaves states of the line uncovered, or takes the last
/// states of a front with men on it, asks first.
fn save_draft(v: &FrontsView, state: &mut FrontsUi, out: &mut Out) {
    let Some(d) = state.draft.take() else {
        return;
    };
    if d.states.is_empty() {
        state.draft = Some(d);
        return;
    }
    let command = GameCommand::DrawFront {
        tag: v.tag.clone(),
        front: d.front,
        enemy: d.enemy.clone(),
        states: d.states.iter().copied().collect(),
    };
    // States the front held that no front will cover now.
    let before: BTreeSet<u16> = d
        .front
        .and_then(|id| v.front(id))
        .map(|f| f.states.iter().copied().collect())
        .unwrap_or_default();
    let others: BTreeSet<u16> = v
        .fronts
        .iter()
        .filter(|f| Some(f.id) != d.front)
        .flat_map(|f| f.states.iter().copied())
        .collect();
    let km: f64 = v
        .line
        .iter()
        .filter(|l| before.contains(&l.state) && !d.states.contains(&l.state))
        .filter(|l| !others.contains(&l.state))
        .map(|l| l.km)
        .sum();
    let stranded = v.stranded_men(d.front, &d.states);
    if km > 0.0 || stranded > 0 {
        // The second step shows under the list: keep the draft there until it is answered.
        state.confirm = Some(Confirm {
            command,
            what: "fronts-confirm-draw",
            km,
            stranded,
            at: At::Draft,
        });
        state.draft = Some(d);
    } else {
        out.commands.push(command);
    }
}

pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    v: &FrontsView,
    war: Option<&WarView>,
    state: &mut FrontsUi,
) -> Out {
    let mut out = Out::default();
    state
        .selected
        .retain(|id| v.divisions.iter().any(|d| d.id == *id));
    bf_ui_kit::small(ui, &army_text(i18n, v, "fronts-basis"));
    // The strip.
    let moving = v.divisions.iter().filter(|d| d.moving()).count();
    let at = |place: Stand| v.divisions.iter().filter(|d| d.place == place).count();
    let mut strip = i18n.tr_args(
        "fronts-strip",
        &[
            ("fronts", Arg::Num(v.fronts.len() as f64)),
            ("reserve", Arg::Num(at(Stand::Reserve) as f64)),
            (
                "reserve_men",
                arg(i18n.compact_short(v.men_at(Stand::Reserve) as f64)),
            ),
            ("moving", Arg::Num(moving as f64)),
            ("idle", Arg::Num(at(Stand::Idle) as f64)),
            army(v),
        ],
    );
    if v.in_contingents() {
        let men = arg(i18n.compact_short(v.men_at(Stand::Theatre) as f64));
        strip.push_str(" · ");
        strip.push_str(&i18n.tr_args(
            "fronts-strip-theatres",
            &[("n", Arg::Num(at(Stand::Theatre) as f64)), ("men", men)],
        ));
    }
    bf_ui_kit::small(ui, &strip);
    if v.contingents.as_ref().is_some_and(|c| c.estimated) {
        bf_ui_kit::small(ui, &i18n.tr("fronts-estimated"));
    }
    if v.uncovered_km() > 0 {
        bf_ui_kit::warn(
            ui,
            &i18n.tr_args(
                "fronts-uncovered",
                &[
                    ("km", arg(i18n.int(i64::from(v.uncovered_km())))),
                    (
                        "states",
                        arg(v
                            .uncovered
                            .iter()
                            .map(|(s, _)| state_name(i18n, world, *s))
                            .collect::<Vec<_>>()
                            .join(", ")),
                    ),
                ],
            ),
        );
    }
    if let Some(id) = v.reinforced {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "fronts-reinforced",
                &[("front", arg(place_name(i18n, v, Place::Front(id))))],
            ),
        );
    }
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::divider(ui);
    if let Some(w) = war {
        orders(ui, i18n, w, &mut out);
    }
    fronts(ui, i18n, world, (v, war), state, &mut out);
    // The front being drawn, in a list: back from the map to be saved, or drawn there by the
    // keyboard.
    if state.draft.is_some() {
        draft_list(ui, i18n, world, v, state, &mut out);
    }
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::divider(ui);
    divisions(ui, i18n, v, state, &mut out);
    out
}

/// The order for every front against each enemy (`SetPosture`): it holds for the fronts in place
/// and for those still to open, so an enemy no front faces yet has its order here too. A front
/// set apart after it, below, is an exception until the next order for all; with one, no button is
/// marked, so either order brings every front back in line.
fn orders(ui: &mut Ui, i18n: &I18n, w: &WarView, out: &mut Out) {
    let enemies: Vec<_> = w.wars.iter().flat_map(|w| &w.fronts).collect();
    if enemies.is_empty() {
        return;
    }
    bf_ui_kit::heading(ui, &i18n.tr("fronts-orders"));
    bf_ui_kit::small(ui, &i18n.tr("fronts-orders-note"));
    egui::Grid::new("fronts-orders")
        .spacing(vec2(space::XL, space::XS))
        .show(ui, |ui| {
            for (k, f) in enemies.iter().enumerate() {
                let apart = f.drawn.filter(|_| f.order() != Some(f.attack));
                ui.label(
                    RichText::new(country_name(i18n, &f.enemy))
                        .font(bf_ui_kit::theme::sans_medium(size::BODY)),
                );
                ui.horizontal(|ui| {
                    let asked = super::war::posture(
                        ui,
                        i18n,
                        ('A', format!("fronts.all.{}", f.enemy), &(k + 1).to_string()),
                        Some(f.attack),
                        apart.is_none(),
                    );
                    if let Some(attack) = asked {
                        out.commands.push(GameCommand::SetPosture {
                            tag: w.me.clone(),
                            enemy: f.enemy.clone(),
                            attack,
                        });
                    }
                });
                let note = match (apart, f.drawn) {
                    (Some((n, m)), _) => i18n.tr_args(
                        if f.attack {
                            "fronts-orders-apart-attack"
                        } else {
                            "fronts-orders-apart-hold"
                        },
                        &[
                            ("n", arg(i18n.int(n as i64))),
                            ("m", arg(i18n.int(m as i64))),
                            ("count", Arg::Num(m as f64)),
                        ],
                    ),
                    (None, None) => i18n.tr("fronts-orders-waiting"),
                    _ => String::new(),
                };
                // A grid gives the last column no width of its own: the note keeps its line.
                ui.add(
                    egui::Label::new(
                        RichText::new(note)
                            .font(bf_ui_kit::theme::sans(size::SMALL))
                            .color(color::TEXT_MUTED),
                    )
                    .wrap_mode(egui::TextWrapMode::Extend),
                );
                ui.end_row();
            }
        });
    bf_ui_kit::gap(ui, space::SM);
}

fn fronts(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    (v, war): (&FrontsView, Option<&WarView>),
    state: &mut FrontsUi,
    out: &mut Out,
) {
    bf_ui_kit::heading(ui, &i18n.tr("fronts-heading"));
    if v.fronts.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("fronts-none"));
    }
    for (i, f) in v.fronts.iter().enumerate() {
        let n = (i + 1).to_string();
        let row = ui.horizontal(|ui| {
            swatch(ui, palette::map::FRONTS[f.colour]);
            // The name frames the front on the map.
            let b = Button::ghost(&place_name(i18n, v, Place::Front(f.id)))
                .size(ButtonSize::Small)
                .show(ui)
                .on_hover_text(i18n.tr("fronts-see"));
            if b.clicked() || keys::item(ui, 'V', format!("fronts.see.{}", f.id), &n, b.rect) {
                out.frame = Some(f.states.iter().chain(&f.targets).copied().collect());
            }
            // The posture of this front alone.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let asked = super::war::posture(
                    ui,
                    i18n,
                    ('P', format!("fronts.posture.{}", f.id), &n),
                    Some(f.attack),
                    true,
                );
                if let Some(attack) = asked {
                    out.commands.push(GameCommand::SetFrontPosture {
                        tag: v.tag.clone(),
                        front: f.id,
                        attack,
                    });
                }
                if f.exception {
                    bf_ui_kit::small(ui, &i18n.tr("fronts-exception"))
                        .on_hover_text(i18n.tr("fronts-orders-note"));
                }
            });
        });
        if state.focus == Some(f.id) {
            state.focus = None;
            row.response.scroll_to_me(Some(egui::Align::TOP));
        }
        let density = f
            .men_per_km()
            .map_or_else(|| "—".to_owned(), |d| i18n.int(d.round() as i64));
        let mut line = i18n.tr_args(
            "fronts-front-figures",
            &[
                ("states", Arg::Num(f.states.len() as f64)),
                ("km", arg(i18n.int(f.km.round() as i64))),
                ("density", arg(density)),
                ("divisions", Arg::Num(f.divisions as f64)),
                army(v),
            ],
        );
        if !f.incoming.is_empty() {
            let n = ("n", Arg::Num(f.incoming.len() as f64));
            let weeks = f.incoming.iter().map(|x| match x.1 {
                Arrival::In { weeks, .. } => Some(weeks),
                _ => None,
            });
            // Without a date for one of them there is none for the last.
            let last = weeks.collect::<Option<Vec<u16>>>();
            line.push_str(" · ");
            line.push_str(&match last.and_then(|w| w.into_iter().max()) {
                Some(w) => i18n.tr_args(
                    "fronts-front-incoming",
                    &[n, ("weeks", Arg::Num(f64::from(w))), army(v)],
                ),
                None => i18n.tr_args("fronts-front-incoming-undated", &[n]),
            });
        }
        bf_ui_kit::small(ui, &line);
        if !f.states.is_empty() {
            let names = f.states.iter().map(|s| state_name(i18n, world, *s));
            bf_ui_kit::small(ui, &names.collect::<Vec<_>>().join(", "));
        }
        if f.states.is_empty() {
            no_line(ui, i18n, (v, war), f, &n, out);
        }
        ui.horizontal_wrapped(|ui| {
            match objective(ui, i18n, world, f, &n) {
                Some(Objective::Set(to)) => {
                    out.commands.push(GameCommand::SetFrontObjective {
                        tag: v.tag.clone(),
                        front: f.id,
                        state: to,
                    });
                    state.objective = None;
                }
                Some(Objective::OnMap) => {
                    state.pick = Some(Request::states(Purpose::FrontObjective(f.id), f.objective));
                }
                None => {}
            }
            let b = Button::secondary(&i18n.tr("fronts-draw-map"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::item(ui, 'D', format!("fronts.draw.{}", f.id), &n, b.rect) {
                state.pick = Some(Request::states(
                    Purpose::FrontStates {
                        front: Some(f.id),
                        enemy: f.enemy.clone(),
                    },
                    f.states.iter().copied(),
                ));
            }
            let b = Button::secondary(&army_text(i18n, v, "fronts-select-front"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::item(ui, 'F', format!("fronts.select.{}", f.id), &n, b.rect) {
                state.selected = v
                    .divisions
                    .iter()
                    .filter(|d| d.place == Stand::Front(f.id))
                    .map(|d| d.id)
                    .collect();
            }
            let (edit, delete) = more(ui, i18n, f.id, &n);
            if edit {
                state.draft = Some(Draft {
                    front: Some(f.id),
                    enemy: f.enemy.clone(),
                    states: f.states.iter().copied().collect(),
                });
            }
            if delete {
                state.confirm = Some(Confirm {
                    command: GameCommand::DeleteFront {
                        tag: v.tag.clone(),
                        front: f.id,
                    },
                    what: "fronts-confirm-delete",
                    km: f.km,
                    stranded: 0,
                    at: At::Front(f.id),
                });
            }
        });
        objective_chosen(ui, i18n, world, v, f, state, out);
        confirm_here(ui, i18n, v, state, At::Front(f.id), out);
        bf_ui_kit::gap(ui, space::SM);
    }
    // A new front against each enemy.
    ui.horizontal_wrapped(|ui| {
        for (k, e) in v.enemies.iter().enumerate() {
            let b = Button::ghost(
                &i18n.tr_args("fronts-new", &[("enemy", arg(country_name(i18n, e)))]),
            )
            .size(ButtonSize::Small)
            .show(ui);
            if b.clicked()
                || keys::item(
                    ui,
                    'W',
                    format!("fronts.new.{e}"),
                    &(k + 1).to_string(),
                    b.rect,
                )
            {
                state.pick = Some(Request::new(Purpose::FrontStates {
                    front: None,
                    enemy: e.clone(),
                }));
            }
        }
    });
}

/// A front with no line left, its states gone to another one or all there was to take taken: the
/// men on it fight nowhere, and one click sends them to the front that has the line or home, or
/// opens the peace.
fn no_line(
    ui: &mut Ui,
    i18n: &I18n,
    (v, war): (&FrontsView, Option<&WarView>),
    f: &FrontRow,
    n: &str,
    out: &mut Out,
) {
    let on = (v.divisions.iter()).filter(|d| d.place == Stand::Front(f.id));
    let on: Vec<&DivisionRow> = on.collect();
    if on.is_empty() {
        return;
    }
    let men = arg(i18n.compact_short(v.men_at(Stand::Front(f.id)) as f64));
    bf_ui_kit::warn(ui, &i18n.tr_args("fronts-no-line", &[("men", men)]));
    let heir = v
        .heir(f)
        .map(|h| (Place::Front(h.id), "fronts-no-line-send", 'G', "rejoin"));
    let home = (Place::Reserve, "fronts-no-line-home", 'H', "home");
    ui.horizontal_wrapped(|ui| {
        for (to, key, letter, id) in heir.into_iter().chain([home]) {
            let Some((order, open)) = send_label(i18n, v, &on, to) else {
                continue;
            };
            let b = Button::secondary(&i18n.tr_args(key, &[("order", arg(order))]))
                .size(ButtonSize::Small)
                .enabled(open)
                .show(ui);
            let id = format!("fronts.{id}.{}", f.id);
            if open && (b.clicked() || keys::item(ui, letter, id, n, b.rect)) {
                out.commands.push(GameCommand::SendDivisions {
                    tag: v.tag.clone(),
                    divisions: on.iter().map(|d| d.id).collect(),
                    to,
                });
            }
        }
        // Nothing left to take: what is left is the peace, between the leaders of the sides.
        let mut wars = war.iter().flat_map(|w| &w.wars);
        let Some(leader) = wars
            .find(|w| w.theirs.contains(&f.enemy) && w.ours.first() == Some(&v.tag))
            .and_then(|w| w.theirs.first())
        else {
            return;
        };
        let b = Button::secondary(&i18n.tr("occupation-peace"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() || keys::item(ui, 'Q', format!("fronts.peace.{}", f.id), n, b.rect) {
            out.peace = Some(leader.clone());
        }
    });
}

/// The "⋯" at the end of a front's row, with what is done to it now and then: whether its states
/// were asked to be edited in the list, and whether the front was asked to be deleted. Their keys
/// work with the menu closed.
fn more(ui: &mut Ui, i18n: &I18n, front: u32, n: &str) -> (bool, bool) {
    let b = bf_ui_kit::icon_button(
        ui,
        bf_ui_kit::Icon::More,
        control::HEIGHT_SM,
        &i18n.tr("fronts-more"),
        false,
    )
    .on_hover_text(i18n.tr("fronts-more"));
    let mut edit = keys::item_beside(
        ui,
        'E',
        format!("fronts.edit.{front}"),
        n,
        b.rect,
        keys::Side::Left,
    );
    let mut delete = keys::item_beside(
        ui,
        'R',
        format!("fronts.delete.{front}"),
        n,
        b.rect,
        keys::Side::Right,
    );
    egui::Popup::menu(&b).show(|ui| {
        let mut entry = |key: &str| {
            Button::ghost(&i18n.tr(key))
                .size(ButtonSize::Small)
                .show(ui)
                .clicked()
        };
        edit |= entry("fronts-draw-list");
        delete |= entry("fronts-delete");
    });
    (edit, delete)
}

/// What was asked of a front's objective.
enum Objective {
    /// Another one from the list, or none.
    Set(Option<u16>),
    /// To choose it on the map.
    OnMap,
}

/// An objective chosen on the map, under its front, waiting for the order.
fn objective_chosen(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    v: &FrontsView,
    f: &FrontRow,
    state: &mut FrontsUi,
    out: &mut Out,
) {
    let Some((_, to)) = state.objective.filter(|(id, _)| *id == f.id) else {
        return;
    };
    // One question at a time: a second step waiting for its answer comes first.
    if state.confirm.is_some() {
        return;
    }
    // The line moved, or it is the objective already: nothing left to order.
    if !f.targets.contains(&to) || f.objective == Some(to) {
        state.objective = None;
        return;
    }
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "fronts-objective-chosen",
            &[("state", arg(target_name(i18n, world, f, to)))],
        ),
    );
    ui.horizontal(|ui| {
        let set = Button::primary(&i18n.tr("fronts-objective-set"))
            .size(ButtonSize::Small)
            .show(ui);
        if set.clicked() || keys::single(ui, "fronts.objective.set", 'Y', set.rect) {
            out.commands.push(GameCommand::SetFrontObjective {
                tag: v.tag.clone(),
                front: f.id,
                state: Some(to),
            });
            state.objective = None;
        }
        let drop = Button::ghost(&i18n.tr("fronts-draw-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        if drop.clicked() || keys::single(ui, "fronts.objective.drop", 'N', drop.rect) {
            state.objective = None;
        }
    });
}

/// The name of a state the front may aim at, with its country when it is not of the front's own
/// enemy: "Bucovina (Romênia)".
pub(super) fn target_name(i18n: &I18n, world: Option<&World>, f: &FrontRow, id: u16) -> String {
    let state = state_name(i18n, world, id);
    match f.others.iter().find(|(s, _)| *s == id) {
        Some((_, tag)) => i18n.tr_args(
            "fronts-objective-other",
            &[
                ("state", arg(state)),
                ("country", arg(country_name(i18n, tag))),
            ],
        ),
        None => state,
    }
}

/// Width of the list of objectives, with its search.
const OBJECTIVES_W: f32 = 280.0;

/// The front's objective: the button opens the list of the enemy states next to it, with the
/// way to choose it on the map on top, and the key goes to the next one.
fn objective(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    f: &FrontRow,
    n: &str,
) -> Option<Objective> {
    let name = |s: Option<u16>| {
        s.map_or_else(
            || i18n.tr("fronts-objective-none"),
            |s| target_name(i18n, world, f, s),
        )
    };
    let b =
        Button::secondary(&i18n.tr_args("fronts-objective", &[("state", arg(name(f.objective)))]))
            .size(ButtonSize::Small)
            .enabled(!f.targets.is_empty())
            .show(ui);
    if f.targets.is_empty() {
        return None;
    }
    if keys::item(ui, 'O', format!("fronts.objective.{}", f.id), n, b.rect) {
        let at = f
            .objective
            .and_then(|o| f.targets.iter().position(|t| *t == o));
        return Some(Objective::Set(
            f.targets.get(at.map_or(0, |k| k + 1)).copied(),
        ));
    }
    let on_map = keys::item_beside(
        ui,
        'Q',
        format!("fronts.objective.map.{}", f.id),
        n,
        b.rect,
        keys::Side::Right,
    );
    if on_map {
        return Some(Objective::OnMap);
    }
    let mut chosen = None;
    // Each opening starts from the whole list, not from what was searched for another front.
    if b.clicked() {
        list_tools::clear(ui.ctx(), "front-objective");
    }
    // A click on the search keeps it open; a choice closes it, below.
    let menu = egui::Popup::menu(&b)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(OBJECTIVES_W);
    menu.show(|ui| {
        let label = i18n.tr("pick-on-map");
        let on_map = Button::ghost(&label).size(ButtonSize::Small);
        if on_map.show(ui).clicked() {
            chosen = Some(Objective::OnMap);
        }
        let shown = ListTools::new("front-objective", f.targets.clone())
            .in_popup()
            .show(ui, i18n, |s| target_name(i18n, world, f, *s));
        egui::ScrollArea::vertical()
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                for option in std::iter::once(None).chain(shown.into_iter().map(Some)) {
                    let label = name(option);
                    let entry = if option == f.objective {
                        Button::secondary(&label)
                    } else {
                        Button::ghost(&label)
                    };
                    if entry.size(ButtonSize::Small).show(ui).clicked() {
                        ui.close();
                        if option != f.objective {
                            chosen = Some(Objective::Set(option));
                        }
                    }
                }
            });
        if chosen.is_some() {
            ui.close();
        }
    });
    chosen
}

/// What the search looks in for a state of the line: its name and the enemies it touches.
pub(super) fn line_name(i18n: &I18n, world: Option<&World>, l: &LineState) -> String {
    let enemies: Vec<String> = l.enemies.iter().map(|e| country_name(i18n, e)).collect();
    format!("{} {}", state_name(i18n, world, l.state), enemies.join(" "))
}

/// The front being drawn, in a list of the line's states with a box each.
fn draft_list(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    v: &FrontsView,
    state: &mut FrontsUi,
    out: &mut Out,
) {
    let Some(mut d) = state.draft.clone() else {
        return;
    };
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(
        ui,
        &i18n.tr_args(
            "fronts-drawing",
            &[("enemy", arg(with_article(i18n, &d.enemy)))],
        ),
    );
    let shown = ListTools::new("front-states", v.line.iter().enumerate().collect())
        .own(i18n.tr("list-front-along"))
        .filter(i18n.tr("list-marked"), |(_, l)| d.states.contains(&l.state))
        .filter(i18n.tr("list-front-uncovered"), |(_, l)| l.front.is_none())
        .sort(i18n.tr("list-front-longest"), |(_, a), (_, b)| {
            b.km.total_cmp(&a.km)
        })
        .show(ui, i18n, |(_, l)| line_name(i18n, world, l));
    for (k, l) in shown {
        let mut on = d.states.contains(&l.state);
        let other = l
            .front
            .filter(|id| Some(*id) != d.front)
            .map(|id| place_name(i18n, v, Place::Front(id)));
        let mut text = i18n.tr_args(
            "fronts-line-state",
            &[
                ("state", arg(state_name(i18n, world, l.state))),
                ("km", arg(i18n.int(l.km.round() as i64))),
                (
                    "enemies",
                    arg(l
                        .enemies
                        .iter()
                        .map(|e| country_name(i18n, e))
                        .collect::<Vec<_>>()
                        .join(", ")),
                ),
            ],
        );
        if let Some(o) = other {
            text.push_str(" · ");
            text.push_str(&o);
        }
        let r = ui.checkbox(&mut on, text);
        if keys::item(
            ui,
            'C',
            format!("fronts.line.{}", l.state),
            &(k + 1).to_string(),
            r.rect,
        ) {
            on = !on;
        }
        if on {
            d.states.insert(l.state);
        } else {
            d.states.remove(&l.state);
        }
    }
    let (front, enemy, states) = (d.front, d.enemy.clone(), d.states.clone());
    state.draft = Some(d);
    ui.horizontal(|ui| {
        if super::map_pick::button(ui, i18n, "front.draft", "0") {
            state.pick = Some(Request::states(
                Purpose::FrontStates { front, enemy },
                states,
            ));
        }
        let save = Button::primary(&i18n.tr("fronts-draw-save"))
            .size(ButtonSize::Small)
            .show(ui);
        if save.clicked() || keys::single(ui, "fronts.list.save", 'S', save.rect) {
            save_draft(v, state, out);
        }
        let cancel = Button::ghost(&i18n.tr("fronts-draw-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        if cancel.clicked() || keys::single(ui, "fronts.list.cancel", 'X', cancel.rect) {
            state.draft = None;
        }
    });
    confirm_here(ui, i18n, v, state, At::Draft, out);
}

fn divisions(ui: &mut Ui, i18n: &I18n, v: &FrontsView, state: &mut FrontsUi, out: &mut Out) {
    bf_ui_kit::heading(ui, &army_text(i18n, v, "fronts-divisions"));
    let mut options = vec![
        (Show::All, army_text(i18n, v, "fronts-show-all")),
        (Show::Reserve, i18n.tr("fronts-place-reserve")),
        (Show::Idle, i18n.tr("fronts-place-idle")),
        (Show::Moving, i18n.tr("fronts-show-moving")),
    ];
    let mut tips = vec![
        keys::Tip::Item('L', "fronts.show.all".into(), "1"),
        keys::Tip::Item('L', "fronts.show.reserve".into(), "2"),
        keys::Tip::Item('L', "fronts.show.idle".into(), "3"),
        keys::Tip::Item('L', "fronts.show.moving".into(), "4"),
    ];
    if v.in_contingents() {
        options.push((Show::Theatre, i18n.tr("fronts-show-theatre")));
        tips.push(keys::Tip::Item('L', "fronts.show.theatre".into(), "5"));
    } else if state.show == Show::Theatre {
        state.show = Show::All;
    }
    keys::segmented(ui, &mut state.show, &options, &tips);
    // By kind.
    let mut kinds: Vec<(String, u8)> = v
        .divisions
        .iter()
        .map(|d| (d.unit.clone(), d.generation))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    kinds.sort();
    ui.horizontal_wrapped(|ui| {
        bf_ui_kit::small(ui, &i18n.tr("fronts-select-kind"));
        for (k, (unit, generation)) in kinds.iter().enumerate() {
            let label = i18n.tr_args(
                "fronts-kind",
                &[
                    ("unit", arg(i18n.tr(&format!("unit-{unit}")))),
                    ("generation", Arg::Num(f64::from(*generation) + 1.0)),
                ],
            );
            let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
            if b.clicked()
                || keys::item(
                    ui,
                    'K',
                    format!("fronts.kind.{unit}.{generation}"),
                    &(k + 1).to_string(),
                    b.rect,
                )
            {
                state.selected = v
                    .divisions
                    .iter()
                    .filter(|d| d.unit == *unit && d.generation == *generation)
                    .map(|d| d.id)
                    .collect();
            }
        }
        let b = Button::ghost(&i18n.tr("fronts-select-clear"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() || keys::single(ui, "fronts.select.clear", 'Z', b.rect) {
            state.selected.clear();
        }
    });
    // The selection and where to send it.
    let chosen: Vec<&DivisionRow> = v
        .divisions
        .iter()
        .filter(|d| state.selected.contains(&d.id))
        .collect();
    let men: u64 = chosen.iter().map(|d| d.men).sum();
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "fronts-selected",
            &[
                ("n", Arg::Num(chosen.len() as f64)),
                ("men", arg(i18n.compact_short(men as f64))),
                army(v),
            ],
        ),
    );
    let gone = chosen.iter().filter(|d| d.under_way).count();
    if gone > 0 {
        let n = Arg::Num(gone as f64);
        bf_ui_kit::small(ui, &i18n.tr_args("fronts-under-way", &[("n", n)]));
    }
    if gone < chosen.len() {
        ui.horizontal_wrapped(|ui| {
            bf_ui_kit::small(ui, &i18n.tr("fronts-send"));
            // A front with no state has nothing to defend: no one is sent there.
            let held = v.fronts.iter().filter(|f| !f.states.is_empty());
            let mut targets: Vec<Place> = held.map(|f| Place::Front(f.id)).collect();
            targets.push(Place::Reserve);
            targets.push(Place::Idle);
            for (k, to) in targets.iter().enumerate() {
                let Some((label, open)) = send_label(i18n, v, &chosen, *to) else {
                    continue;
                };
                let b = Button::secondary(&label)
                    .size(ButtonSize::Small)
                    .enabled(open)
                    .show(ui);
                if !open {
                    continue;
                }
                if b.clicked()
                    || keys::item(
                        ui,
                        'M',
                        format!("fronts.send.{k}"),
                        &(k + 1).to_string(),
                        b.rect,
                    )
                {
                    let command = GameCommand::SendDivisions {
                        tag: v.tag.clone(),
                        divisions: chosen.iter().map(|d| d.id).collect(),
                        to: *to,
                    };
                    let km = v.bared_km(&state.selected, *to);
                    if km > 0.0 {
                        state.confirm = Some(Confirm {
                            command,
                            what: "fronts-confirm-send",
                            km,
                            stranded: 0,
                            at: At::Send,
                        });
                    } else {
                        out.commands.push(command);
                        state.selected.clear();
                    }
                }
            }
        });
        confirm_here(ui, i18n, v, state, At::Send, out);
    }
    // The list.
    let rows: Vec<&DivisionRow> = v
        .divisions
        .iter()
        .filter(|d| match state.show {
            Show::All => true,
            Show::Reserve => d.place == Stand::Reserve,
            Show::Idle => d.place == Stand::Idle,
            Show::Moving => d.moving(),
            Show::Theatre => d.place == Stand::Theatre,
        })
        .collect();
    if rows.is_empty() {
        bf_ui_kit::muted(ui, &army_text(i18n, v, "fronts-divisions-none"));
        return;
    }
    let rows = ListTools::new("front-divisions", rows)
        .sort(i18n.tr("list-most-men"), |a, b| b.men.cmp(&a.men))
        .show(ui, i18n, |d| {
            format!("{} {}", division_name(i18n, v, d), stand_name(i18n, v, d))
        });
    // The order goes to the whole selection: what the list leaves out of it is said.
    let seen = rows.iter().filter(|d| state.selected.contains(&d.id));
    let hidden = chosen.len().saturating_sub(seen.count());
    if hidden > 0 {
        let n = [("n", Arg::Num(hidden as f64))];
        bf_ui_kit::small(ui, &i18n.tr_args("list-selected-hidden", &n));
    }
    let width = ui.available_width();
    let shift = ui.input(|i| i.modifiers.shift);
    let down = ui.input(|i| i.pointer.primary_down());
    if !down {
        state.dragging = false;
    }
    let font = bf_ui_kit::theme::sans(size::SMALL);
    egui::ScrollArea::vertical()
        .id_salt("fronts-divisions")
        .max_height(LIST_HEIGHT)
        .auto_shrink([false, true])
        .show_rows(ui, ROW, rows.len(), |ui, range| {
            for i in range {
                let d = rows[i];
                let on = state.selected.contains(&d.id);
                let name = division_name(i18n, v, d);
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(width - space::LG, ROW), Sense::click_and_drag());
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, &name)
                });
                let fill = if on {
                    color::ACCENT.gamma_multiply(0.22)
                } else if resp.hovered() {
                    color::SURFACE_HOVER
                } else {
                    egui::Color32::TRANSPARENT
                };
                let painter = ui.painter();
                painter.rect_filled(rect, radius::SM, fill);
                let y = rect.center().y;
                let tint = if on { color::ACCENT } else { color::TEXT };
                let men = i18n.tr_args("fronts-men", &[("men", arg(i18n.int(d.men as i64)))]);
                let place = arrival(i18n, stand_name(i18n, v, d), d.arrival);
                // The men end at a fixed place, so that they read as a column; the name and the
                // place are cut at them, and the whole is in the tip.
                let men = ui.painter().layout_no_wrap(men, font.clone(), color::TEXT);
                let edge = rect.left() + rect.width() * 0.55;
                let cut = |text: &str, room: f32| {
                    egui::WidgetText::from(text).into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        room.max(0.0),
                        font.clone(),
                    )
                };
                let left = cut(
                    &name,
                    edge - men.size().x - space::MD - rect.left() - space::SM,
                );
                let right = cut(&place, rect.right() - space::SM - edge - space::MD);
                if left.elided || right.elided {
                    resp.clone().on_hover_text(format!("{name}\n{place}"));
                }
                let top = |g: &egui::Galley| y - g.size().y / 2.0;
                let at = egui::pos2(rect.left() + space::SM, top(&left));
                painter.galley(at, left, tint);
                let at = egui::pos2(edge - men.size().x, top(&men));
                painter.galley(at, men, color::TEXT);
                let at = egui::pos2(rect.right() - space::SM - right.size().x, top(&right));
                painter.galley(at, right, color::TEXT_MUTED);
                // A click picks or drops it; with Shift, the range from the last one; a drag
                // over the lines takes them all.
                if resp.drag_started() {
                    state.dragging = true;
                    state.anchor = Some(d.id);
                    state.selected.insert(d.id);
                } else if state.dragging && down && resp.contains_pointer() {
                    range_to(rows.as_slice(), state, d.id);
                } else if resp.clicked() {
                    if shift && state.anchor.is_some() {
                        range_to(rows.as_slice(), state, d.id);
                    } else if !state.selected.remove(&d.id) {
                        state.selected.insert(d.id);
                    }
                    state.anchor = Some(d.id);
                }
            }
        });
}

/// `place`, with when a unit on its way gets there.
pub(super) fn arrival(i18n: &I18n, place: String, a: Arrival) -> String {
    let (id, weeks) = match a {
        Arrival::There => return place,
        Arrival::In { weeks, .. } => ("fronts-arrives", weeks),
        Arrival::Undated => ("fronts-arrives-undated", 0),
        Arrival::NoWay => ("fronts-arrives-never", 0),
    };
    i18n.tr_args(
        id,
        &[("place", arg(place)), ("weeks", Arg::Num(f64::from(weeks)))],
    )
}

/// Selects the lines from the anchor to `to`, in the order shown.
fn range_to(rows: &[&DivisionRow], state: &mut FrontsUi, to: u32) {
    let Some(a) = state.anchor else {
        return;
    };
    let (Some(i), Some(j)) = (
        rows.iter().position(|d| d.id == a),
        rows.iter().position(|d| d.id == to),
    ) else {
        return;
    };
    for d in &rows[i.min(j)..=i.max(j)] {
        state.selected.insert(d.id);
    }
}
