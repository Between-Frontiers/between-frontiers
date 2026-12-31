//! Why the simulation takes no public work (`monthly::accept_one`), or no line
//! (`line_works::order`), where the player asks for it: the same check that would queue it gives the
//! reason, and the session keeps it for the screen (`game::Session::take_refused`). Nothing of it is
//! in the world.

use super::levers::WorkRequest;
use super::{Catalogue, Economy, Unlocks};

/// Why a region takes no work of a building.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkRefusal {
    /// An enemy holds it.
    Occupied,
    /// Another country's land.
    Foreign,
    /// Land the country holds and does not own takes only railways and roads
    /// (`Switches::occupier_works`).
    Held,
    /// A port without a coast.
    NoCoast,
    /// All the deposits or the land it has are taken, by levels built and in the queue; zero when
    /// it has none.
    Full(i64),
    /// No method of it is known.
    Unknown,
    /// Not the state's to build.
    NotTheirs,
}

/// Why no line goes up between two regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineRefusal {
    /// One of them is another country's.
    Foreign,
    /// An enemy holds one of them.
    Occupied,
    /// They do not touch.
    Apart,
    /// The country does not know the class.
    Unknown,
    /// Another line goes up there.
    Underway,
    /// One of a stronger class stands there.
    Stronger,
    /// The lines open with the first week.
    NotYet,
}

/// An order the simulation did not take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Work {
        region: u32,
        kind: u16,
        why: WorkRefusal,
    },
    Line {
        a: u32,
        b: u32,
        why: LineRefusal,
    },
    /// A method the government may not order: the law leaves it to the owners and the state owns
    /// no level of the kind there (`Switches::state_levels_obey`).
    Method {
        region: Option<u32>,
        kind: u16,
    },
}

/// Why the country gets no work `q` on its own land, beyond the `taken` ones like it that are not
/// in the queue yet; read once `monthly::accept_one` has found none.
pub fn of_work(
    cat: &Catalogue,
    econ: &Economy,
    unlocks: &Unlocks<'_>,
    year: i32,
    stopped: bool,
    q: &WorkRequest,
    taken: usize,
) -> WorkRefusal {
    let (kind, market) = (usize::from(q.kind), usize::from(q.market));
    let r = econ.regions.get(q.region as usize);
    let Some((r, b)) = r.zip(cat.buildings.get(kind)) else {
        return WorkRefusal::Unknown;
    };
    if usize::from(r.market) != market {
        return WorkRefusal::Foreign;
    }
    if stopped {
        return WorkRefusal::Occupied;
    }
    if cat.lacks_coast(kind, r.state) {
        return WorkRefusal::NoCoast;
    }
    let ceiling = super::public::level_ceiling(cat, kind, r, year);
    let queue = econ.markets.get(market).map_or(&[][..], |m| &m.queue);
    let queued = queue
        .iter()
        .filter(|p| p.region == q.region && p.kind == q.kind);
    if r.levels_of(q.kind) + (queued.count() + taken) as i64 >= ceiling {
        return WorkRefusal::Full(ceiling);
    }
    if !(0..b.methods.len()).any(|me| unlocks.method(cat, market, kind, me)) {
        return WorkRefusal::Unknown;
    }
    WorkRefusal::NotTheirs
}
