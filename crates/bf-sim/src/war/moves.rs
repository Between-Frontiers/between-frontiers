//! The journeys of the player's contingents between theatres (switch `contingent_moves`, off; it
//! needs `contingents`; the owner's DF5 to DF8 of 2026-12-27). Design in `docs/war.pt-BR.md`,
//! "A viagem dos contingentes".
//!
//! - By land: the shortest way from state to neighbouring state, through states the country may
//!   cross ([`Net`]), at the fronts' `rail_km_per_week`.
//! - By sea: rail to a port, the queue to embark, the crossing, rail to the place. Each port lets
//!   [`MoveRules::men_per_port_week`] through a week, and the end with fewer ports sets the pace.
//!   The ports serve the orders by age, so two orders share them and never double them.
//! - A zone an enemy holds is not crossed: nobody embarks while no way is open, and who is at sea
//!   arrives.
//! - The weeks told are the journey itself run ahead ([`Rooms::run`]), and a week of it is the
//!   first week of that run: what is promised is what happens while nothing changes on the map.
//!
//! What limits the sea is ports and the way, never ships (DF6); what limits the rail is distance
//! alone (DF7).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::contingents::{Contingent, CountryContingents, Refusal, Stand};
use super::fronts::CountryFronts;
use super::theatres::Theatres;
use crate::game::GameWorld;
use crate::sea::{RouteOptions, SeaGraph};
use crate::treaty::{AgreementStatus, ClauseKind};

/// `data/military/war.ron`, `moves`. DESIGN VALUES.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveRules {
    /// Men a coastal state lets embark, or land, in a week.
    pub men_per_port_week: u32,
    /// Km a transport sails in a week.
    pub sea_km_per_week: u32,
}

/// What the journeys need, built at load with the switch.
#[derive(Clone, Debug)]
pub struct MoveSetup {
    pub rules: MoveRules,
    /// Km by rail in a week, the fronts'.
    pub rail_km_per_week: u32,
    /// Great-circle km from the centre of each state to its neighbours'.
    pub near: BTreeMap<u16, Vec<(u16, u32)>>,
    pub seas: Option<Arc<SeaGraph>>,
    /// The id of each state by its key, for the bases of the treaties.
    pub state_ids: BTreeMap<String, u16>,
    /// The goals of men by theatre (`Switches::theatre_goals`, [`super::goals`]).
    pub goals: bool,
    /// The expedition to a colony is made of contingents (`Switches::expedition_by_contingent`,
    /// [`super::expedition`]).
    pub expedition: bool,
}

/// The most weeks a journey is run ahead; one that takes longer is told as this.
pub const HORIZON: u16 = 520;

/// Where the player sends contingents with `MoveContingents`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Destination {
    /// To stand in this theatre.
    Theatre(u8),
    /// To the theatre of this contingent, which they join when they arrive.
    Join(u32),
}

/// A contingent's journey.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct March {
    /// The theatre it goes to.
    pub to: u8,
    /// The contingent it joins there.
    pub join: Option<u32>,
    /// The ports serve the lower first.
    pub order: u32,
    /// The weekly step has yet to find its way.
    pub asked: bool,
    pub by_sea: bool,
    /// Weeks left to the port, or to the place when it goes by land.
    pub rail: u16,
    /// Elements still to embark.
    pub ashore: Fixed,
    /// Weeks from the last man on board to the place.
    pub after: u16,
    /// Some of its men left already (by land, or on a ship): no new order until it arrives.
    pub under_way: bool,
    /// Weeks left to the date told when it was sent; zero past it.
    pub due: u16,
}

impl March {
    /// One by land to a front of its own theatre, its way already found (`war::opening`).
    pub(super) fn by_rail(to: u8, order: u32, weeks: u16) -> Self {
        Self {
            asked: false,
            rail: weeks,
            due: weeks,
            ..Self::ask(to, None, order)
        }
    }

    /// One just ordered.
    pub fn ask(to: u8, join: Option<u32>, order: u32) -> Self {
        Self {
            to,
            join,
            order,
            asked: true,
            by_sea: false,
            rail: 0,
            ashore: Fixed::ZERO,
            after: 0,
            under_way: false,
            due: 0,
        }
    }
}

impl HashState for March {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u8(self.to);
        h.write_u32(self.join.unwrap_or(u32::MAX));
        h.write_u32(self.order);
        self.asked.hash_state(h);
        self.by_sea.hash_state(h);
        h.write_u16(self.rail);
        self.ashore.hash_state(h);
        h.write_u16(self.after);
        self.under_way.hash_state(h);
        h.write_u16(self.due);
    }
}

/// What holds a journey back most, for the screens to name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bottleneck {
    Distance,
    /// The ports of this theatre, so many of them, where the men embark.
    Embark {
        theatre: u8,
        ports: u32,
    },
    /// The same where they land.
    Land {
        theatre: u8,
        ports: u32,
    },
    /// An enemy holds this zone, on the shortest way.
    Cut {
        zone: u16,
        by: u16,
    },
}

/// Ports the men of a journey may use: those of one theatre joined by land (the lowest state of
/// that land).
type Quay = (u8, u16);

/// A way between two places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub rail: u16,
    /// `None` by land.
    pub sea: Option<SeaWay>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeaWay {
    pub embark: Quay,
    pub land: Quay,
    pub after: u16,
    /// The zone an enemy holds on the only ways there are, and who holds it.
    pub cut: Option<(u16, u16)>,
}

/// What a country may cross this week: its land, that of its allies in a war they fight together,
/// and that of who gave it passage or a base by treaty (DF8).
pub struct Net<'a> {
    setup: &'a MoveSetup,
    theatres: &'a Theatres,
    country: u16,
    access: BTreeSet<u16>,
    /// The lowest state of the land each state of `access` is joined to.
    land: BTreeMap<u16, u16>,
    /// Coastal states of each quay.
    ports: BTreeMap<Quay, u32>,
    /// Where a journey to or from each theatre is counted at.
    bases: BTreeMap<u8, u16>,
    /// Zones an enemy holds, and who.
    blocked: BTreeMap<u16, u16>,
    date: String,
}

impl<'a> Net<'a> {
    pub fn of(
        setup: &'a MoveSetup,
        theatres: &'a Theatres,
        world: &GameWorld,
        country: u16,
        capital: Option<u16>,
        date: &str,
    ) -> Self {
        let wars = &world.war.conflicts;
        let mut friends: BTreeSet<u16> = BTreeSet::from([country]);
        for w in &wars.wars {
            for (ours, theirs) in [(&w.side_a, &w.side_b), (&w.side_b, &w.side_a)] {
                if ours.contains(&country) && !theirs.contains(&country) {
                    friends.extend(ours.iter().copied());
                }
            }
        }
        let mut bases_given: BTreeSet<u16> = BTreeSet::new();
        if let Some((_, me)) = world.countries.iter().nth(usize::from(country)) {
            let index = |tag: &str| {
                (world.countries.iter())
                    .position(|(_, c)| c.tag == tag)
                    .map(|i| i as u16)
            };
            for a in &world.treaties.agreements {
                if !matches!(a.status, AgreementStatus::InForce) {
                    continue;
                }
                for k in a.kept.iter() {
                    if !a.side(&k.receiver).contains(&me.tag.as_str()) {
                        continue;
                    }
                    match &k.kind {
                        ClauseKind::Passage => {
                            friends.extend(a.side(&k.giver).iter().filter_map(|t| index(t)));
                        }
                        ClauseKind::Base { at } => {
                            bases_given.extend(at.iter().filter_map(|s| setup.state_ids.get(s)));
                        }
                        _ => {}
                    }
                }
            }
        }
        // Whoever fights the country lets nobody through, treaty or not.
        friends.retain(|f| !wars.at_war(*f, country));
        let mut access = BTreeSet::new();
        let mut best: BTreeMap<u8, (bool, bool, i64, Reverse<u16>)> = BTreeMap::new();
        for (i, r) in world.econ.regions.iter().enumerate() {
            let held = world.war.fighting.controller(i as u32, r.market);
            let base = bases_given.contains(&r.state) && !wars.at_war(held, country);
            if !friends.contains(&held) && !base {
                continue;
            }
            access.insert(r.state);
            if let Some(t) = theatres.of(r.state) {
                // Its own land before a friend's.
                let x = (
                    held == country,
                    Some(r.state) == capital,
                    r.population(),
                    Reverse(r.state),
                );
                let b = best.entry(t).or_insert(x);
                *b = (*b).max(x);
            }
        }
        let blocked = (world.war.sea.control.iter())
            .filter(|&&(_, h)| wars.at_war(h, country))
            .copied()
            .collect();
        let bases = best.into_iter().map(|(t, b)| (t, b.3.0)).collect();
        Self::new(setup, theatres, country, access, bases, blocked, date)
    }

    fn new(
        setup: &'a MoveSetup,
        theatres: &'a Theatres,
        country: u16,
        access: BTreeSet<u16>,
        bases: BTreeMap<u8, u16>,
        blocked: BTreeMap<u16, u16>,
        date: &str,
    ) -> Self {
        let mut land: BTreeMap<u16, u16> = BTreeMap::new();
        for &s in &access {
            if land.contains_key(&s) {
                continue;
            }
            land.insert(s, s);
            let mut stack = vec![s];
            while let Some(x) = stack.pop() {
                for &(n, _) in setup.near.get(&x).into_iter().flatten() {
                    if access.contains(&n) && !land.contains_key(&n) {
                        land.insert(n, s);
                        stack.push(n);
                    }
                }
            }
        }
        let mut ports: BTreeMap<Quay, u32> = BTreeMap::new();
        if let Some(g) = &setup.seas {
            for (s, l) in &land {
                if g.is_coastal(*s)
                    && let Some(t) = theatres.of(*s)
                {
                    *ports.entry((t, *l)).or_default() += 1;
                }
            }
        }
        Self {
            setup,
            theatres,
            country,
            access,
            land,
            ports,
            bases,
            blocked,
            date: date.to_string(),
        }
    }

    /// Whether the country may stand in theatre `t`.
    pub fn open(&self, t: u8) -> bool {
        self.bases.contains_key(&t)
    }

    /// Weeks the first men take from theatre `a` to `b` by the quicker way open now, queues left
    /// out; `None` without one.
    pub fn between(&self, a: u8, b: u8) -> Option<u16> {
        let (land, sea) = self.ways(&[*self.bases.get(&a)?], &[*self.bases.get(&b)?]);
        let sea = sea.and_then(|w| {
            let s = w.sea.filter(|s| s.cut.is_none())?;
            Some(w.rail + 1 + s.after)
        });
        land.map(|w| w.rail).into_iter().chain(sea).min()
    }

    /// Ports of a quay; one where the country has none left and leaves a beach.
    fn ports(&self, q: Quay) -> u32 {
        self.ports.get(&q).copied().unwrap_or(1)
    }

    /// Km by land from `from` to every state joined to it, through what the country may cross.
    fn by_land(&self, from: &[u16]) -> BTreeMap<u16, u32> {
        let mut dist: BTreeMap<u16, u32> = BTreeMap::new();
        let mut heap = BinaryHeap::new();
        for &s in from {
            dist.insert(s, 0);
            heap.push(Reverse((0u32, s)));
        }
        while let Some(Reverse((d, s))) = heap.pop() {
            if dist[&s] < d {
                continue;
            }
            for &(n, km) in self.setup.near.get(&s).into_iter().flatten() {
                let nd = d + km;
                if self.access.contains(&n) && dist.get(&n).is_none_or(|&x| nd < x) {
                    dist.insert(n, nd);
                    heap.push(Reverse((nd, n)));
                }
            }
        }
        dist
    }

    /// The land and the sea way from any of `from` to the nearest of `to`; `None` for one that
    /// does not exist.
    pub fn ways(&self, from: &[u16], to: &[u16]) -> (Option<Way>, Option<Way>) {
        let rail = i64::from(self.setup.rail_km_per_week.max(1));
        let weeks = |km: i64, pace: i64| (km / pace).min(i64::from(HORIZON)) as u16;
        let left = self.by_land(from);
        let near = to.iter().filter_map(|s| left.get(s)).min();
        let land = near.map(|&km| Way {
            rail: weeks(i64::from(km), rail) + 1,
            sea: None,
        });
        (land, self.by_sea(&left, &self.by_land(to), rail))
    }

    fn by_sea(
        &self,
        left: &BTreeMap<u16, u32>,
        right: &BTreeMap<u16, u32>,
        rail: i64,
    ) -> Option<Way> {
        let g = self.setup.seas.as_deref()?;
        let sail = i64::from(self.setup.rules.sea_km_per_week.max(1));
        // A km of rail in km of sea, by the time each takes.
        let ratio = |km: u32| (i64::from(km) * sail / rail) as u32;
        let ends = |side: &BTreeMap<u16, u32>| -> BTreeMap<u16, (u32, u16)> {
            let mut out: BTreeMap<u16, (u32, u16)> = BTreeMap::new();
            for (&s, &km) in side {
                for &(z, port) in g.ports_of(s) {
                    let x = (ratio(km).saturating_add(port), s);
                    let e = out.entry(z).or_insert(x);
                    *e = (*e).min(x);
                }
            }
            out
        };
        let (from, to) = (ends(left), ends(right));
        let sources: Vec<(u16, u32)> = from.iter().map(|(z, e)| (*z, e.0)).collect();
        let o = RouteOptions::open(&self.date);
        let find = |blocked: &BTreeSet<u16>| {
            let (dist, prev) = g.reach_from(&sources, blocked, &o);
            let (end, all, port) = to
                .iter()
                .filter(|(z, _)| dist[**z as usize] != u32::MAX)
                .map(|(z, e)| (*z, dist[*z as usize].saturating_add(e.0), e.1))
                .min_by_key(|x| (x.1, x.0))?;
            let mut path = vec![end];
            while let Some(z) = prev[path[path.len() - 1] as usize] {
                path.push(z);
            }
            Some((path, all, port))
        };
        let shut: BTreeSet<u16> = self.blocked.keys().copied().collect();
        let (path, all, port, cut) = match find(&shut) {
            Some((path, all, port)) => (path, all, port, None),
            None => {
                let (path, all, port) = find(&BTreeSet::new())?;
                // The first zone it meets.
                let zone = path.iter().rev().find(|z| shut.contains(z)).copied()?;
                (path, all, port, Some((zone, self.blocked[&zone])))
            }
        };
        let start = from[path.last()?].1;
        let to_port = left[&start];
        let quay = |s: u16| {
            let land = self.land.get(&s).copied().unwrap_or(s);
            self.theatres.of(s).map(|t| (t, land))
        };
        Some(Way {
            rail: (i64::from(to_port) / rail).min(i64::from(HORIZON)) as u16,
            sea: Some(SeaWay {
                embark: quay(start)?,
                land: quay(port)?,
                after: (i64::from(all.saturating_sub(ratio(to_port))) / sail)
                    .min(i64::from(HORIZON)) as u16
                    + 1,
                cut,
            }),
        })
    }

    /// The states a contingent leaves from: those of the front it was on, or its theatre's base;
    /// where the country may no longer stand, the coast of that theatre.
    fn origin(&self, cf: Option<&CountryFronts>, theatre: u8, stand: Stand) -> Vec<u16> {
        if let Stand::Front(f) = stand
            && let Some(f) = cf.and_then(|cf| cf.front(f))
            && !f.states.is_empty()
        {
            return f.states.clone();
        }
        if let Some(b) = self.bases.get(&theatre) {
            return vec![*b];
        }
        let coast = self.setup.near.keys().copied().filter(|s| {
            self.theatres.of(*s) == Some(theatre)
                && self.setup.seas.as_ref().is_some_and(|g| g.is_coastal(*s))
        });
        coast.collect()
    }

    /// Where it goes: the front's states, or the theatre's base.
    fn goal(&self, cf: Option<&CountryFronts>, to: u8, stand: Stand) -> Vec<u16> {
        match stand {
            Stand::Front(f)
                if let Some(f) = cf.and_then(|cf| cf.front(f))
                    && !f.states.is_empty() =>
            {
                f.states.clone()
            }
            _ => self.bases.get(&to).copied().into_iter().collect(),
        }
    }
}

/// The room the ports still have in each week from this one: what earlier orders took is gone.
struct Rooms<'n, 'a> {
    net: &'n Net<'a>,
    /// (week, landing, quay) → elements left.
    left: BTreeMap<(u16, bool, Quay), Fixed>,
}

/// What one journey takes from the ports, by [`Rooms::left`]'s key.
type Takes = Vec<((u16, bool, Quay), Fixed)>;

/// A journey run ahead.
struct Run {
    /// Weeks until it ends, this one included; [`HORIZON`] at most.
    weeks: u16,
    /// As it is after this week.
    next: March,
    takes: Takes,
}

impl Rooms<'_, '_> {
    fn room(&self, key: (u16, bool, Quay)) -> Fixed {
        (self.left.get(&key).copied()).unwrap_or_else(|| {
            let r = &self.net.setup.rules;
            let men = i64::from(self.net.ports(key.2)) * i64::from(r.men_per_port_week);
            Fixed::from_ratio(men, 1000)
        })
    }

    /// Runs a journey week by week to its end, in the room the earlier ones left.
    fn run(&self, mut m: March, sea: Option<SeaWay>) -> Run {
        let mut out = Run {
            weeks: HORIZON,
            next: m,
            takes: Vec::new(),
        };
        for week in 1..=HORIZON {
            let mut there = false;
            if m.rail > 0 {
                m.rail -= 1;
                m.under_way |= !m.by_sea;
                there = !m.by_sea && m.rail == 0;
            } else if m.ashore.is_positive() {
                if let Some(s) = sea.filter(|s| s.cut.is_none()) {
                    let ends = [(week, false, s.embark), (week, true, s.land)];
                    let n = ends.iter().fold(m.ashore, |n, k| n.min(self.room(*k)));
                    if n.is_positive() {
                        m.ashore -= n;
                        m.under_way = true;
                        out.takes.extend(ends.map(|k| (k, n)));
                    }
                }
            } else {
                m.under_way = true;
                m.after = m.after.saturating_sub(1);
                there = m.after == 0;
            }
            if week == 1 {
                out.next = m;
            }
            if there {
                out.weeks = week;
                break;
            }
        }
        out
    }

    fn take(&mut self, takes: &Takes) {
        for (k, n) in takes {
            let room = self.room(*k);
            self.left.insert(*k, room - *n);
        }
    }
}

/// An open journey and how it goes on.
struct Going {
    id: u32,
    sea: Option<SeaWay>,
    /// As it is this week, its way found.
    now: March,
    run: Run,
}

/// What an order would do, or what an open one is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Forecast {
    pub id: u32,
    /// Weeks until all its men are there; [`HORIZON`] while the way is cut.
    pub weeks: u16,
    pub by_sea: bool,
    pub holds: Bottleneck,
}

impl Net<'_> {
    /// Every open journey of `cc`, by order, with the way each has this week. One just asked for
    /// takes, of land and sea, the way whose last man arrives first behind the orders before it.
    /// The second list has those without a way, which do not go.
    fn goings(
        &self,
        cf: Option<&CountryFronts>,
        cc: &CountryContingents,
    ) -> (Vec<Going>, Vec<u32>) {
        let mut at: Vec<(u32, usize)> = (cc.list.iter().enumerate())
            .filter_map(|(i, c)| c.march.map(|m| (m.order, i)))
            .collect();
        at.sort_unstable();
        type Key = (u8, Stand, u8, Stand);
        let mut ways: BTreeMap<Key, (Option<Way>, Option<Way>)> = BTreeMap::new();
        let mut rooms = Rooms {
            net: self,
            left: BTreeMap::new(),
        };
        let (mut out, mut lost) = (Vec::new(), Vec::new());
        for (_, i) in at {
            let c = &cc.list[i];
            let Some(mut now) = c.march else { continue };
            // Those lost on the way do not wait for a ship.
            now.ashore = now.ashore.min(c.elements());
            // By land, or with nobody ashore: it goes on whatever happens.
            let set = !now.asked && (!now.by_sea || (now.rail == 0 && !now.ashore.is_positive()));
            let from = c.from.unwrap_or(Stand::Theatre);
            let key = (c.theatre, from, now.to, c.stand);
            let (land, sea) = if set {
                (None, None)
            } else {
                *ways.entry(key).or_insert_with(|| {
                    self.ways(
                        &self.origin(cf, c.theatre, from),
                        &self.goal(cf, now.to, c.stand),
                    )
                })
            };
            let tries: Vec<(March, Option<SeaWay>)> = if now.asked {
                let found = [land, sea].into_iter().flatten();
                found
                    .map(|w| {
                        let all = w.sea.map_or(Fixed::ZERO, |_| c.elements());
                        let m = March {
                            asked: false,
                            by_sea: w.sea.is_some(),
                            rail: w.rail,
                            ashore: all,
                            after: w.sea.map_or(0, |s| s.after),
                            ..now
                        };
                        (m, w.sea)
                    })
                    .collect()
            } else if set {
                vec![(now, None)]
            } else {
                // Its way may have changed, or closed, while it waits.
                let sea = sea.and_then(|w| w.sea);
                let again = |s: SeaWay| {
                    let after = s.after;
                    (March { after, ..now }, Some(s))
                };
                sea.map(again).into_iter().collect()
            };
            let best = (tries.into_iter())
                .map(|(m, sea)| (rooms.run(m, sea), m, sea))
                // Even, by land.
                .min_by_key(|(run, m, _)| (run.weeks, m.by_sea));
            match best {
                Some((run, now, sea)) => {
                    rooms.take(&run.takes);
                    out.push(Going {
                        id: c.id,
                        sea,
                        now,
                        run,
                    });
                }
                None => lost.push(c.id),
            }
        }
        (out, lost)
    }

    fn holds(&self, g: &Going) -> Bottleneck {
        let Some(s) = g.sea.filter(|_| g.now.ashore.is_positive()) else {
            return Bottleneck::Distance;
        };
        if let Some((zone, by)) = s.cut {
            return Bottleneck::Cut { zone, by };
        }
        let travel = g.now.rail + g.now.after;
        if g.run.weeks.saturating_sub(travel) <= travel {
            return Bottleneck::Distance;
        }
        let (a, b) = (self.ports(s.embark), self.ports(s.land));
        if a <= b {
            Bottleneck::Embark {
                theatre: s.embark.0,
                ports: a,
            }
        } else {
            Bottleneck::Land {
                theatre: s.land.0,
                ports: b,
            }
        }
    }

    /// The journeys open now, as the screens tell them, those just ordered too.
    pub fn forecast(&self, cf: Option<&CountryFronts>, cc: &CountryContingents) -> Vec<Forecast> {
        let (list, _) = self.goings(cf, cc);
        list.iter()
            .map(|g| Forecast {
                id: g.id,
                weeks: g.run.weeks,
                by_sea: g.now.by_sea,
                holds: self.holds(g),
            })
            .collect()
    }

    /// What sending `ids` to `to` would do: a forecast for each that would go, behind the orders
    /// already open. One left out has no way there.
    pub fn plan(
        &self,
        cf: Option<&CountryFronts>,
        cc: &CountryContingents,
        ids: &[u32],
        to: Destination,
    ) -> Result<Vec<Forecast>, Refusal> {
        let mut after = cc.clone();
        after.send(ids, to)?;
        let asked = |id: u32| after.get(id).and_then(|c| c.march).is_some_and(|m| m.asked);
        let mut out = self.forecast(cf, &after);
        out.retain(|f| ids.contains(&f.id) && asked(f.id));
        Ok(out)
    }

    /// The end of a week of the journeys: those ordered find their way, each goes a week further,
    /// and those that end arrive. One without a way stays where it is; one standing where the
    /// country no longer may is sent to `home`.
    pub fn week(&self, cf: Option<&CountryFronts>, cc: &mut CountryContingents, home: u8) {
        debug_assert_eq!(cc.country, self.country);
        let front = |id: u32| cf.and_then(|cf| cf.front(id));
        let mut next = cc.next_order();
        for c in &mut cc.list {
            if let Some(m) = &c.march {
                // The front closed: it goes on to the theatre.
                if matches!(c.stand, Stand::Front(f) if front(f).is_none()) {
                    c.stand = Stand::Theatre;
                }
                debug_assert!(m.order < next);
                continue;
            }
            // Orders to a front or to the reserve come as the divisions', without a journey.
            let to = if c.transit == u16::MAX {
                match c.stand {
                    Stand::Front(f) => {
                        front(f).and_then(|f| f.states.iter().find_map(|s| self.theatres.of(*s)))
                    }
                    _ => Some(c.theatre),
                }
            } else if !matches!(c.stand, Stand::Front(_))
                && c.theatre != home
                && !self.open(c.theatre)
                && self.open(home)
            {
                c.from = Some(c.stand);
                Some(home)
            } else {
                None
            };
            if let Some(to) = to {
                c.march = Some(March::ask(to, None, next));
                next += 1;
            } else if c.transit == u16::MAX {
                c.stay();
            }
        }
        let (list, lost) = self.goings(cf, cc);
        let mut join = Vec::new();
        for c in &mut cc.list {
            if lost.contains(&c.id) {
                c.stay();
            }
            let Some(g) = list.iter().find(|g| g.id == c.id) else {
                continue;
            };
            let asked = c.march.is_some_and(|m| m.asked);
            if g.run.weeks == 1 {
                c.arrive(g.now.to);
                join.extend(g.now.join.map(|into| (c.id, into)));
                continue;
            }
            c.transit = if g.run.weeks == HORIZON {
                HORIZON
            } else {
                g.run.weeks - 1
            };
            c.march = Some(March {
                due: if asked {
                    c.transit
                } else {
                    g.now.due.saturating_sub(1)
                },
                ..g.run.next
            });
        }
        for (id, into) in join {
            // One that left, or is on a front by now, is not joined: the newcomer stays beside.
            let Some(at) = cc.get(into).filter(|c| c.transit == 0).map(|c| c.stand) else {
                continue;
            };
            if !matches!(at, Stand::Front(_)) {
                if let Some(c) = cc.list.iter_mut().find(|c| c.id == id) {
                    c.stand = at;
                }
                let _ = cc.merge(&[id], into);
            }
        }
    }
}

impl Contingent {
    /// The journey is over.
    pub(super) fn arrive(&mut self, theatre: u8) {
        self.theatre = theatre;
        self.march = None;
        self.transit = 0;
        self.from = None;
    }

    /// The journey is off: it stays where it was.
    pub(super) fn stay(&mut self) {
        self.march = None;
        self.transit = 0;
        self.stand = self.from.take().unwrap_or(self.stand);
    }
}

impl CountryContingents {
    /// The number the next order takes at the ports.
    pub(super) fn next_order(&self) -> u32 {
        let last = self.list.iter().filter_map(|c| c.march).map(|m| m.order);
        last.max().map_or(0, |n| n + 1)
    }

    /// Whether `ids` may be sent to `to`; the theatre they would go to.
    pub fn check_send(&self, ids: &[u32], to: Destination) -> Result<u8, Refusal> {
        let chosen: Vec<&Contingent> = self.list.iter().filter(|c| ids.contains(&c.id)).collect();
        if chosen.is_empty() || ids.iter().any(|id| self.get(*id).is_none()) {
            return Err(Refusal::Missing);
        }
        if chosen.iter().any(|c| c.march.is_some_and(|m| m.under_way)) {
            return Err(Refusal::Moving);
        }
        match to {
            Destination::Theatre(t) => Ok(t),
            Destination::Join(into) => {
                let c = self.get(into).filter(|_| !ids.contains(&into));
                let c = c.ok_or(Refusal::Missing)?;
                match c.stand {
                    Stand::Front(_) => Err(Refusal::OnFront),
                    _ if c.transit > 0 => Err(Refusal::Moving),
                    _ => Ok(c.theatre),
                }
            }
        }
    }

    /// Sends `ids` to `to`: the weekly step finds the way. One of the reserve stays of the
    /// reserve there. Sending one that has not left yet to where it stands takes its order back.
    pub fn send(&mut self, ids: &[u32], to: Destination) -> Result<(), Refusal> {
        let theatre = self.check_send(ids, to)?;
        let join = match to {
            Destination::Join(into) => Some(into),
            Destination::Theatre(_) => None,
        };
        let mut order = self.next_order();
        self.estimated = false;
        for c in self.list.iter_mut().filter(|c| ids.contains(&c.id)) {
            if c.transit > 0 {
                c.stay();
            }
            let front = matches!(c.stand, Stand::Front(_));
            if c.theatre == theatre && !front && join.is_none() {
                continue;
            }
            c.from = Some(c.stand);
            if front || c.stand == Stand::Idle {
                c.stand = Stand::Theatre;
            }
            c.transit = u16::MAX;
            c.march = Some(March::ask(theatre, join, order));
            order += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> MoveSetup {
        MoveSetup {
            rules: MoveRules {
                men_per_port_week: 1000,
                sea_km_per_week: 3600,
            },
            rail_km_per_week: 1000,
            near: BTreeMap::new(),
            seas: None,
            state_ids: BTreeMap::new(),
            goals: false,
            expedition: false,
        }
    }

    fn net<'a>(setup: &'a MoveSetup, theatres: &'a Theatres) -> Net<'a> {
        let none = BTreeSet::new();
        let mut n = Net::new(
            setup,
            theatres,
            0,
            none,
            BTreeMap::new(),
            BTreeMap::new(),
            "1925-01-01",
        );
        n.ports = BTreeMap::from([((0, 1), 5), ((1, 9), 8), ((2, 7), 2)]);
        n
    }

    fn sea(land: Quay, cut: Option<(u16, u16)>) -> SeaWay {
        SeaWay {
            embark: (0, 1),
            land,
            after: 3,
            cut,
        }
    }

    fn march(rail: u16, men: i64) -> March {
        March {
            asked: false,
            by_sea: true,
            rail,
            ashore: Fixed::from_int(men),
            after: 3,
            ..March::ask(1, None, 0)
        }
    }

    /// 15 thousand men through five ports of a thousand a week: three weeks to embark, three to
    /// sail. The next 15 thousand wait for them, and do not double what the ports let through.
    #[test]
    fn two_orders_share_the_ports() {
        let (s, t) = (setup(), Theatres::default());
        let n = net(&s, &t);
        let mut rooms = Rooms {
            net: &n,
            left: BTreeMap::new(),
        };
        let way = Some(sea((1, 9), None));
        let mut weeks = Vec::new();
        for _ in 0..3 {
            let r = rooms.run(march(0, 15), way);
            rooms.take(&r.takes);
            weeks.push(r.weeks);
        }
        assert_eq!(weeks, [6, 9, 12]);
        // The end with fewer ports sets the pace: two a week.
        let r = Rooms {
            net: &n,
            left: BTreeMap::new(),
        }
        .run(march(1, 15), Some(sea((2, 7), None)));
        assert_eq!(r.weeks, 1 + 8 + 3);
    }

    /// A week at a time ends when the whole run said it would.
    #[test]
    fn what_is_promised_is_kept() {
        let (s, t) = (setup(), Theatres::default());
        let n = net(&s, &t);
        let rooms = Rooms {
            net: &n,
            left: BTreeMap::new(),
        };
        let way = Some(sea((1, 9), None));
        let mut m = march(2, 33);
        let told = rooms.run(m, way).weeks;
        assert_eq!(told, 2 + 7 + 3);
        for left in (1..=told).rev() {
            let r = rooms.run(m, way);
            assert_eq!(r.weeks, left);
            m = r.next;
        }
    }

    /// With the way cut nobody embarks; who is at sea arrives.
    #[test]
    fn a_cut_way_holds_those_ashore() {
        let (s, t) = (setup(), Theatres::default());
        let n = net(&s, &t);
        let rooms = Rooms {
            net: &n,
            left: BTreeMap::new(),
        };
        let cut = Some(sea((1, 9), Some((40, 2))));
        let r = rooms.run(march(0, 15), cut);
        assert_eq!((r.weeks, r.next.ashore), (HORIZON, Fixed::from_int(15)));
        assert!(r.takes.is_empty() && !r.next.under_way);
        assert_eq!(rooms.run(march(0, 0), cut).weeks, 3);
    }
}
