//! When the contingents the player chose on the troops' screen would be at each place they may be
//! sent to, and what holds them back most. The weekly step answers it, on a copy of the army: the
//! order is given there and a week is run, so the date told is the one the campaign will keep.
//! Asked only for those chosen, and again when they or the army change.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bf_sim::game::GameWorld;
use bf_sim::war::contingents::{Contingent, CountryContingents, Stand};
use bf_sim::war::fight::FightSetup;
use bf_sim::war::fronts::Place;
use bf_sim::war::moves::{Bottleneck, Destination, Net};
use laplace_schelling::calendar::Date;

use crate::fronts_view::{Arrival, FrontsView, after_a_week};
use crate::troops_view::{Spot, units};

/// The contingents chosen, by number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    pub ids: BTreeSet<u32>,
}

/// What holds a journey back most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holds {
    Distance,
    /// So many ports in this theatre (`theatre-<key>`) where the men embark, or land.
    Embark {
        theatre: String,
        ports: u32,
    },
    Land {
        theatre: String,
        ports: u32,
    },
    /// An enemy (tag) holds this zone (`sea-zone-<key>`).
    Cut {
        zone: String,
        by: String,
    },
}

/// An order to one place.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// When the last of those that go is there.
    pub arrival: Arrival,
    /// How many go, and how many have no way there and stay.
    pub going: usize,
    pub lost: usize,
    pub holds: Option<Holds>,
}

#[derive(Clone, Debug)]
pub struct Plans {
    pub ask: Ask,
    /// The army it was read from.
    army: Arc<FrontsView>,
    pub to: BTreeMap<Spot, Plan>,
}

impl Plans {
    /// Whether it still answers `ask` for `army`.
    pub fn fresh(&self, ask: &Ask, army: &Arc<FrontsView>) -> bool {
        self.ask == *ask && Arc::ptr_eq(&self.army, army)
    }
}

impl PartialEq for Plans {
    fn eq(&self, other: &Self) -> bool {
        self.fresh(&other.ask, &other.army) && self.to == other.to
    }
}

/// The later of two arrivals; having no date is later than any.
fn later(a: Arrival, b: Arrival) -> Arrival {
    let rank = |x: &Arrival| match x {
        Arrival::NoWay | Arrival::There => (0, 0),
        Arrival::In { weeks, .. } => (1, *weeks),
        Arrival::Undated => (2, 0),
    };
    if rank(&b) > rank(&a) { b } else { a }
}

fn plan(all: impl Iterator<Item = (Arrival, Option<Holds>)>) -> Option<Plan> {
    let mut out = Plan {
        arrival: Arrival::There,
        going: 0,
        lost: 0,
        holds: None,
    };
    for (arrival, holds) in all {
        if arrival == Arrival::NoWay {
            out.lost += 1;
            continue;
        }
        out.going += 1;
        if later(out.arrival, arrival) != out.arrival {
            (out.arrival, out.holds) = (arrival, holds);
        }
    }
    (out.going + out.lost > 0).then_some(out)
}

pub fn read(
    world: &GameWorld,
    setup: &FightSetup,
    ask: &Ask,
    army: &Arc<FrontsView>,
    date: Date,
) -> Plans {
    let v = army.as_ref();
    let units = units(v);
    let chosen = || (units.iter()).filter(|u| ask.ids.contains(&u.row.id) && u.free());
    let mut to: BTreeMap<Spot, Plan> = BTreeMap::new();
    let mut put = |at: Spot, p: Option<Plan>| {
        if let Some(p) = p {
            to.insert(at, p);
        }
    };
    let away = |at: &Spot| -> Vec<u32> {
        let of = chosen().filter(|u| u.at != *at);
        of.map(|u| u.row.id).collect()
    };
    let idle = away(&Spot::Idle);
    put(
        Spot::Idle,
        plan(idle.iter().map(|_| (Arrival::There, None))),
    );
    let places = (v.fronts.iter()).filter(|f| !f.states.is_empty());
    let mut places: Vec<Place> = places.map(|f| Place::Front(f.id)).collect();
    if !v.fronts.is_empty() {
        places.push(Place::Reserve);
    }
    let tag_at = |i: u16| world.countries.iter().nth(usize::from(i)).map(|(_, c)| c);
    let ci = (world.countries.iter())
        .position(|(_, c)| c.tag == v.tag)
        .unwrap_or_default() as u16;
    let capital = setup.capitals.get(&v.tag).copied();
    let theatres = setup.theatres.as_deref();
    let net = (setup.moves.as_deref().zip(theatres))
        .map(|(m, t)| Net::of(m, t, world, ci, capital, &date.to_string()));
    let (Some(cc), Some(net), Some(theatres)) = (&v.contingents, &net, theatres) else {
        // Without journeys of their own, all that leave one place take as long.
        for place in places {
            let stand = Stand::from(place);
            let at = Spot::of(stand, 0);
            let all = chosen().filter(|u| u.at != at);
            let all = all.map(|u| (v.journey(u.row, place).unwrap_or(Arrival::Undated), None));
            let plan = plan(all);
            put(at, plan);
        }
        let ask = ask.clone();
        let army = Arc::clone(army);
        return Plans { ask, army, to };
    };
    let home = capital.and_then(|s| theatres.of(s)).unwrap_or(0);
    let theatre = |t: u8| {
        let of = theatres.list.get(usize::from(t));
        of.map_or_else(String::new, |t| t.0.clone())
    };
    let holds = |b: Bottleneck| match b {
        Bottleneck::Distance => Holds::Distance,
        Bottleneck::Embark { theatre: t, ports } => Holds::Embark {
            theatre: theatre(t),
            ports,
        },
        Bottleneck::Land { theatre: t, ports } => Holds::Land {
            theatre: theatre(t),
            ports,
        },
        Bottleneck::Cut { zone, by } => {
            let zones = setup.moves.as_ref().and_then(|m| m.seas.as_ref());
            let at = usize::from(zone).checked_sub(1);
            let key = zones.and_then(|g| g.file.zones.get(at?)).map(|z| &z.key);
            Holds::Cut {
                zone: key.cloned().unwrap_or_default(),
                by: tag_at(by).map_or_else(String::new, |c| c.tag.clone()),
            }
        }
    };
    // The week after the order, and what holds each of those still on their way.
    let after = |sent: &mut CountryContingents| -> BTreeMap<u32, Bottleneck> {
        net.week(Some(&v.source), sent, home);
        let open = net.forecast(Some(&v.source), sent);
        open.into_iter().map(|f| (f.id, f.holds)).collect()
    };
    for place in places {
        let stand = Stand::from(place);
        let at = Spot::of(stand, 0);
        let ids = away(&at);
        if ids.is_empty() {
            continue;
        }
        let mut sent = cc.clone();
        sent.order(&ids, place, &[]);
        // Their order taken back: they never left.
        let stay = |c: &&Contingent| c.stand == stand && c.transit == 0;
        let stay: BTreeSet<u32> = sent.list.iter().filter(stay).map(|c| c.id).collect();
        let held = after(&mut sent);
        let one = |id: &u32| {
            if stay.contains(id) {
                return (Arrival::There, None);
            }
            let why = held.get(id).copied().map(&holds);
            (after_a_week(&sent, *id, stand), why)
        };
        put(at, plan(ids.iter().map(one)));
    }
    for t in (0..theatres.list.len()).filter_map(|t| u8::try_from(t).ok()) {
        let at = Spot::Theatre(t);
        let ids = away(&at);
        if ids.is_empty() || !net.open(t) {
            continue;
        }
        let mut sent = cc.clone();
        if sent.send(&ids, Destination::Theatre(t)).is_err() {
            continue;
        }
        let held = after(&mut sent);
        let one = |id: &u32| {
            let there = match sent.get(*id) {
                // Its journey was off: no way there.
                Some(c) if c.march.is_none() && c.theatre != t => Arrival::NoWay,
                Some(c) => after_a_week(&sent, *id, c.stand),
                None => Arrival::NoWay,
            };
            (there, held.get(id).copied().map(&holds))
        };
        put(at, plan(ids.iter().map(one)));
    }
    Plans {
        ask: ask.clone(),
        army: Arc::clone(army),
        to,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_to_arrive_is_told() {
        let weeks = |weeks| Arrival::In {
            weeks,
            by_sea: false,
        };
        let all = [weeks(2), Arrival::NoWay, weeks(5), weeks(3)];
        let p = plan(all.into_iter().map(|a| (a, Some(Holds::Distance)))).unwrap();
        assert_eq!((p.arrival, p.going, p.lost), (weeks(5), 3, 1));
        let p = plan([weeks(2), Arrival::Undated].into_iter().map(|a| (a, None))).unwrap();
        assert_eq!(p.arrival, Arrival::Undated);
        assert!(plan(std::iter::empty()).is_none());
    }
}
