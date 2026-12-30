//! The player's drawn fronts (switch `fronts`, the owner's FR1 to FR11), in pieces for the troops'
//! screen (`super::troops`): the front being drawn in a list, its objective picked from the enemy
//! states next to it, deleting it, and the men on a front whose line is gone.
//!
//! Every act that leaves line uncovered (FR8) asks a second step, with the km in red, and a
//! restore point before when the settings ask. Every decision holds at the click, even paused
//! (#392).

use std::collections::BTreeSet;

use bf_i18n::{Arg, I18n};
use bf_sim::game::GameCommand;
use bf_sim::war::contingents::Stand;
use bf_sim::war::fronts::Place;
use bf_ui_kit::tokens::{control, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::list_tools::{self, ListTools};
use crate::fronts_view::{Arrival, DivisionRow, FrontRow, FrontsView, LineState};
use crate::keys;
use crate::screens::map_pick::{Purpose, Request};
use crate::text::{country_name, with_article};
use crate::war_view::WarView;
use crate::world::World;

/// The most the list of objectives takes before it scrolls.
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
}

#[derive(Clone, Debug, Default)]
pub struct FrontsUi {
    pub draft: Option<Draft>,
    /// The draft was just drawn on the map: the panel scrolls to its list once.
    pub show_draft: bool,
    /// An objective chosen on the map (the front's id and the state), waiting for its order.
    pub objective: Option<(u32, u16)>,
    /// A choice on the map asked for this frame.
    pub pick: Option<Request>,
    confirm: Option<Confirm>,
}

impl FrontsUi {
    /// Drops what waits for an answer; false when nothing does.
    pub fn settle(&mut self) -> bool {
        self.confirm.take().is_some() | self.objective.take().is_some()
    }

    /// The states of `f`, to be edited in the list.
    pub fn edit(&mut self, f: &FrontRow) {
        self.draft = Some(Draft {
            front: Some(f.id),
            enemy: f.enemy.clone(),
            states: f.states.iter().copied().collect(),
        });
        self.show_draft = true;
    }

    /// Deleting `f` leaves its line uncovered: it is asked first.
    pub fn ask_delete(&mut self, v: &FrontsView, f: &FrontRow) {
        self.confirm = Some(Confirm {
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

    /// The objective of `f`: the button, and the one chosen on the map waiting for its order.
    pub fn aim(
        &mut self,
        ui: &mut Ui,
        (i18n, world): (&I18n, Option<&World>),
        v: &FrontsView,
        f: &FrontRow,
        n: &str,
        out: &mut Out,
    ) {
        match objective(ui, i18n, world, f, n) {
            Some(Objective::Set(to)) => {
                out.commands.push(GameCommand::SetFrontObjective {
                    tag: v.tag.clone(),
                    front: f.id,
                    state: to,
                });
                self.objective = None;
            }
            Some(Objective::OnMap) => {
                self.pick = Some(Request::states(Purpose::FrontObjective(f.id), f.objective));
            }
            None => {}
        }
        objective_chosen(ui, i18n, world, v, f, self, out);
    }
}

/// The second step of deleting `front`, where it was asked.
pub(super) fn confirm_front(
    ui: &mut Ui,
    i18n: &I18n,
    v: &FrontsView,
    state: &mut FrontsUi,
    front: u32,
    out: &mut Out,
) {
    confirm_here(ui, i18n, v, state, At::Front(front), out);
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

pub(super) fn state_name(i18n: &I18n, world: Option<&World>, id: u16) -> String {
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

/// A front with no line left, its states gone to another one or all there was to take taken: the
/// men on it fight nowhere, and one click sends them to the front that has the line or home, or
/// opens the peace.
pub(super) fn no_line(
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
pub(super) fn more(ui: &mut Ui, i18n: &I18n, front: u32, n: &str) -> (bool, bool) {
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
pub(super) fn draft_list(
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
