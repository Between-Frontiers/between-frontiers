//! The orders of works and of lines the simulation did not take. The reason is the one its own check
//! gives (`bf_sim::econ::refusal`), told where the player clicked and among the notices; a line that
//! was taken and did not begin the day after is told too, without one.

use std::sync::Arc;

use bf_i18n::{Arg, I18n};
use bf_sim::econ::refusal::{LineRefusal, Refused, WorkRefusal};
use bf_sim::game::{GameCommand, Session};
use egui::{Context, Id, Ui};
use laplace_schelling::calendar::Date;

use crate::text::state_name;
use crate::world::World;

/// Regions of the two ends of a line, the lower first.
type Border = (u32, u32);

/// The most the screens keep.
const KEPT: usize = 20;

/// What was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dropped {
    Work {
        /// Id of the state.
        state: u16,
        /// Key of the building in the catalogue.
        building: String,
        why: WorkRefusal,
    },
    Line {
        border: Border,
        /// Ids of the states at its ends.
        states: [u16; 2],
        /// `None` for one taken that did not begin.
        why: Option<LineRefusal>,
    },
    /// A method the law leaves to the owners, where the state owns no level.
    Method {
        /// Id of the state; `None` for the whole country.
        state: Option<u16>,
        building: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// Its number in the session.
    pub n: u64,
    pub date: Date,
    pub what: Dropped,
}

/// What the simulation's thread watches.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    told: Arc<Vec<Refusal>>,
    next: u64,
    /// The lines taken that have not begun.
    lines: Vec<Border>,
}

fn border(a: u32, b: u32) -> Border {
    (a.min(b), a.max(b))
}

fn asked(session: &Session, line: Border) -> bool {
    let queued = session.world().power_lines.requests.iter();
    queued.into_iter().any(|q| border(q.a, q.b) == line)
        || (session.waiting().iter()).any(
            |d| matches!(d.command, GameCommand::BuildLine { a, b, .. } if border(a, b) == line),
        )
}

impl Watch {
    pub fn told(&self) -> Arc<Vec<Refusal>> {
        Arc::clone(&self.told)
    }

    fn tell(&mut self, date: Date, what: Dropped) {
        let told = Arc::make_mut(&mut self.told);
        // Several levels asked for in one click are refused together.
        if told
            .last()
            .is_some_and(|l| l.date == date && l.what == what)
        {
            return;
        }
        self.next += 1;
        let n = self.next;
        told.push(Refusal { n, date, what });
        if told.len() > KEPT {
            told.remove(0);
        }
    }

    /// The player's order `command` is about to be given, or taken back.
    pub fn before(&mut self, command: &GameCommand) {
        if let GameCommand::BuildLine { a, b, .. } | GameCommand::CancelLine { a, b, .. } = command
        {
            self.lines.retain(|l| *l != border(*a, *b));
        }
    }

    /// After an order: what of it was refused, and the line to be looked for. `buildings`: their
    /// keys, by index in the catalogue.
    pub fn after(&mut self, session: &mut Session, given: Option<Border>, buildings: &[String]) {
        let date = session.clock().date;
        for r in session.take_refused() {
            let regions = &session.world().econ.regions;
            let state = |r: u32| regions.get(r as usize).map_or(0, |r| r.state);
            let building = |kind: u16| {
                let key = buildings.get(usize::from(kind));
                key.cloned().unwrap_or_default()
            };
            let what = match r {
                Refused::Work { region, kind, why } => Dropped::Work {
                    state: state(region),
                    building: building(kind),
                    why,
                },
                Refused::Method { region, kind } => Dropped::Method {
                    state: region.map(state),
                    building: building(kind),
                },
                Refused::Line { a, b, why } => Dropped::Line {
                    border: (a, b),
                    states: [state(a), state(b)],
                    why: Some(why),
                },
            };
            self.tell(date, what);
        }
        if let Some(line) = given.filter(|l| asked(session, *l)) {
            self.lines.push(line);
        }
    }

    /// After the days went by: the lines whose day came and that are not going up. `true` when
    /// there is one.
    pub fn days(&mut self, session: &Session) -> bool {
        if self.lines.is_empty() {
            return false;
        }
        let lines = std::mem::take(&mut self.lines);
        let (wait, came): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| asked(session, *l));
        self.lines = wait;
        let world = session.world();
        let before = self.next;
        for line in came {
            if !world.power_lines.works.iter().any(|w| (w.a, w.b) == line) {
                let regions = &world.econ.regions;
                let state = |r: u32| regions.get(r as usize).map_or(0, |r| r.state);
                let what = Dropped::Line {
                    border: line,
                    states: [state(line.0), state(line.1)],
                    why: None,
                };
                self.tell(session.clock().date, what);
            }
        }
        self.next != before
    }
}

/// The border of the line `command` asks for.
pub fn line_of(command: &GameCommand) -> Option<Border> {
    match command {
        GameCommand::BuildLine { a, b, .. } => Some(border(*a, *b)),
        _ => None,
    }
}

pub fn work_text(i18n: &I18n, why: WorkRefusal) -> String {
    match why {
        WorkRefusal::Occupied => i18n.tr("build-refusal-occupied"),
        WorkRefusal::Foreign => i18n.tr("build-refusal-foreign"),
        WorkRefusal::Held => i18n.tr("build-refusal-held"),
        WorkRefusal::NoCoast => i18n.tr("build-refusal-coast"),
        WorkRefusal::Full(0) => i18n.tr("build-refusal-none"),
        WorkRefusal::Full(n) => {
            i18n.tr_args("build-refusal-full", &[("n", Arg::String(n.to_string()))])
        }
        WorkRefusal::Unknown => i18n.tr("build-refusal-unknown"),
        WorkRefusal::NotTheirs => i18n.tr("build-refusal-private"),
    }
}

fn line_text(i18n: &I18n, why: Option<LineRefusal>) -> String {
    i18n.tr(match why {
        Some(LineRefusal::Foreign) => "line-refusal-foreign",
        Some(LineRefusal::Occupied) => "line-refusal-occupied",
        Some(LineRefusal::Apart) => "line-refusal-apart",
        Some(LineRefusal::Unknown) => "line-refusal-unknown",
        Some(LineRefusal::Underway) => "line-refusal-underway",
        Some(LineRefusal::Stronger) => "line-refusal-stronger",
        Some(LineRefusal::NotYet) | None => "line-refusal-late",
    })
}

impl Dropped {
    /// What did not begin, and why.
    pub fn words(&self, i18n: &I18n, world: Option<&World>) -> (String, String) {
        let state = |id: u16| {
            let s = world.and_then(|w| w.states.get(usize::from(id).checked_sub(1)?));
            Arg::String(s.map_or_else(String::new, |s| state_name(i18n, &s.def)))
        };
        match self {
            Dropped::Work {
                state: at,
                building,
                why,
            } => {
                let building = Arg::String(i18n.tr(&format!("building-{building}")));
                let args = [("building", building), ("state", state(*at))];
                (i18n.tr_args("refusal-work", &args), work_text(i18n, *why))
            }
            Dropped::Line { states, why, .. } => {
                let args = [("from", state(states[0])), ("to", state(states[1]))];
                (i18n.tr_args("refusal-line", &args), line_text(i18n, *why))
            }
            Dropped::Method {
                state: at,
                building,
            } => {
                let building = Arg::String(i18n.tr(&format!("building-{building}")));
                let what = match at {
                    Some(at) => {
                        let args = [("building", building), ("state", state(*at))];
                        i18n.tr_args("refusal-method-state", &args)
                    }
                    None => i18n.tr_args("refusal-method", &[("building", building)]),
                };
                (what, i18n.tr("method-refusal-owners"))
            }
        }
    }
}

fn kept() -> Id {
    Id::unique("orders-refused")
}

/// The refusals of today, kept for the frame's screens.
pub fn keep(ctx: &Context, all: &[Refusal], today: Date) {
    let now: Vec<Dropped> = (all.iter().filter(|r| r.date == today))
        .map(|r| r.what.clone())
        .collect();
    ctx.data_mut(|d| d.insert_temp(kept(), Arc::new(now)));
}

/// Beside the button that asked, the last of today's refusals `mine` tells apart.
pub fn here(ui: &mut Ui, i18n: &I18n, world: Option<&World>, mine: impl Fn(&Dropped) -> bool) {
    let all: Option<Arc<Vec<Dropped>>> = ui.data(|d| d.get_temp(kept()));
    if let Some(r) = all.iter().flat_map(|a| a.iter()).rfind(|r| mine(r)) {
        let (what, why) = r.words(i18n, world);
        let args = [("what", Arg::String(what)), ("why", Arg::String(why))];
        bf_ui_kit::warn(ui, &i18n.tr_args("refusal-here", &args));
    }
}
