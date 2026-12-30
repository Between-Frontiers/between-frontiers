//! From which day an order counts. In the first weeks of a campaign the world has nowhere to write
//! some orders: the state they change is born when its system first runs. [`counts_from`] says the
//! day, for each command, and `Session::submit_as` queues the order for it; the screens read the
//! same day and keep none of their own.

use laplace_schelling::calendar::Date;

use crate::demography::Demography;
use crate::econ::week::Week;
use crate::game::{GameCommand, GameWorld, Rules};

/// The rules on whose state an order may wait. With a rule off the state is never born, and the
/// order is dropped as it is given.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Waits {
    gold: bool,
    capital: bool,
    lines: bool,
    laws: bool,
    schools: bool,
}

impl Waits {
    pub(crate) fn of(r: &Rules) -> Self {
        Self {
            gold: r.gold.is_some(),
            capital: r.capital.is_some(),
            lines: r.catalogue.power_lines.is_some(),
            laws: r.politics.is_some(),
            schools: r.education.as_ref().is_some_and(|e| e.enabled),
        }
    }
}

/// An order given and not yet in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dated {
    /// What `Session::undo` takes.
    pub seq: u64,
    /// The day it counts from.
    pub from: Date,
    pub command: GameCommand,
}

/// The day `command`, given on `today`, counts from; `None` when it counts at once.
pub(crate) fn counts_from(
    world: &GameWorld,
    today: Date,
    on: Waits,
    command: &GameCommand,
) -> Option<Date> {
    let country = |tag: &str| world.countries.iter().position(|(_, c)| c.tag == *tag);
    // A system runs during its day: what it leaves is there from the next.
    let after_week = || Week::CADENCE.next_due(today).next_day();
    match command {
        GameCommand::SetGoldStandard { tag, .. } | GameCommand::SetGoldPosture { tag, .. } => {
            (on.gold && country(tag)? >= world.gold.countries.len()).then(after_week)
        }
        GameCommand::SetCapitalControls { tag, .. } => {
            (on.capital && country(tag)? >= world.capital.chosen.len()).then(after_week)
        }
        GameCommand::BuildLine { .. } => (on.lines && !world.power_lines.opened).then(after_week),
        // The politics run every day, and the economy has read no law before the first. Handing the
        // method back waits as well, to take the place of the choice before it. A public building
        // is the government's under any law, and its order counts at once.
        GameCommand::SetMethod { .. } | GameCommand::FixMethod { public: false, .. } => {
            let read =
                (world.econ.markets.iter()).any(|m| m.laws.effects.iter().any(|e| !e.is_neutral()));
            (on.laws && !read).then(|| today.next_day())
        }
        // The schools are born at the first count that finds the ages of the one before.
        GameCommand::LiteracyCampaign { .. } => (on.schools && world.education.regions.is_empty())
            .then(|| {
                let count = Demography::CADENCE.next_due(today);
                if world.demography.ages.len() == world.econ.regions.len() {
                    count.next_day()
                } else {
                    Demography::CADENCE.next_due(count.next_day()).next_day()
                }
            }),
        _ => None,
    }
}

/// Whether `new` takes the place of `old`, both waiting for their day: the same choice made again,
/// the other way or not.
pub(crate) fn replaces(new: &GameCommand, old: &GameCommand) -> bool {
    use GameCommand as C;
    // The country's order for a kind, whichever of the two commands gives it, or a state's.
    let method = |c: &GameCommand| match c {
        C::SetMethod { tag, kind, .. } => Some((tag.clone(), None, *kind)),
        C::FixMethod {
            tag, region, kind, ..
        } => Some((tag.clone(), *region, *kind)),
        _ => None,
    };
    if let Some(slot) = method(new) {
        return method(old) == Some(slot);
    }
    match (new, old) {
        (C::SetGoldStandard { tag: a, .. }, C::SetGoldStandard { tag: b, .. })
        | (C::SetGoldPosture { tag: a, .. }, C::SetGoldPosture { tag: b, .. })
        | (C::SetCapitalControls { tag: a, .. }, C::SetCapitalControls { tag: b, .. })
        | (C::LiteracyCampaign { tag: a, .. }, C::LiteracyCampaign { tag: b, .. }) => a == b,
        (
            C::BuildLine { tag: t, a, b, .. },
            C::BuildLine {
                tag: u, a: c, b: d, ..
            },
        ) => t == u && (a.min(b), a.max(b)) == (c.min(d), c.max(d)),
        _ => false,
    }
}
