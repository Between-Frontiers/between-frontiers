//! Who can keep a promise of defence, and who has a reason to give one (`Switches::pact_by_reach`,
//! docs/ai.pt-BR.md, "Alcance nos pactos"). Read by the AI's agreements ([`crate::alliance`]):
//!
//! - **Reach:** the force that counts is the one that arrives. By land all of it, from the
//!   metropole over land of the country, of a friend or of whoever it goes to; by sea what its
//!   navy carries, from its ports to a port on that land; otherwise none.
//! - **Threat:** the common enemy must arrive too.
//! - **Interest:** a neighbour, the same theatre, trade, a pact in force, or a great power.
//! - **Neutral by tradition:** neither gives nor takes an alliance or a guarantee.
//!
//! COARSE: the enemy's fleet, the straits a war would close, the time of the voyage and the
//! merchant ships are not read, and an occupied region still counts as its owner's.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use laplace_schelling::Fixed;
use serde::{Deserialize, Serialize};

use crate::alliance::DealKind;
use crate::game::GameWorld;
use crate::relations::Relations;
use crate::scenario::Tag;
use crate::sea::{RouteOptions, SeaGraph};
use crate::treaty::{ClauseKind, Proposal, side_members};
use crate::war::catalogue::{Domain, Military};
use crate::war::theatres::Theatres;

/// `data/diplomacy/shadow.ron`, `alliance.reach`. DESIGN VALUES.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReachRules {
    /// Tonnes of warships that carry and escort a thousand men.
    pub tonnes_per_thousand: i64,
    /// The least that counts, per mille: of what the enemy brings, for a promise; of the
    /// target's own force, for a threat.
    pub counts: i64,
    /// The share of a country's trade with another from which it has an interest there, per mille.
    pub trade_min: u32,
}

/// `data/diplomacy/neutrals.ron`: the countries neutral by tradition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeutralsFile {
    pub neutrals: Vec<Neutral>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Neutral {
    pub country: Tag,
    /// ISO dates; without `until` it has not ended.
    pub from: String,
    #[serde(default)]
    pub until: Option<String>,
    pub source: String,
}

impl NeutralsFile {
    /// Each entry has a source, and dates in order.
    pub fn check(&self) -> Result<(), String> {
        for n in &self.neutrals {
            if n.source.trim().is_empty() {
                return Err(format!("neutral {}: no source", n.country));
            }
            if n.until.as_ref().is_some_and(|u| *u <= n.from) {
                return Err(format!("neutral {}: ends before it starts", n.country));
            }
        }
        Ok(())
    }
}

/// What the reach is read with.
#[derive(Clone, Debug)]
pub struct Reach {
    /// `Switches::pact_by_reach`; off, only the screens read it.
    pub on: bool,
    /// `Switches::first_year_trade`: in 1925 the interest by trade reads the year so far.
    pub first_year: bool,
    pub rules: ReachRules,
    /// Pairs of neighbouring states.
    pub borders: Vec<(u16, u16)>,
    pub seas: Option<Arc<SeaGraph>>,
    pub theatres: Option<Arc<Theatres>>,
    pub neutrals: Vec<Neutral>,
    /// The share of the world's capability from which a country is a great power, per mille.
    pub great_power: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Land,
    Sea,
    None,
}

/// What a country can send to another today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub way: Way,
    /// Thousands of men, and their combat power.
    pub thousands: Fixed,
    pub power: Fixed,
}

/// Why a pact is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    Neutral(u16),
    /// Too little of the first's force arrives at the second.
    Far(u16, u16),
    /// The enemy does not arrive.
    Safe(u16),
    /// The first has no interest in the second.
    Stranger(u16, u16),
}

/// The year in course: the yearly record closes with the year.
fn year(world: &GameWorld) -> i32 {
    world.econ.history.last().map_or(1925, |h| h.year + 1)
}

fn index(world: &GameWorld, t: &str) -> Option<u16> {
    let i = world.countries.iter().position(|(_, c)| c.tag == t)?;
    u16::try_from(i).ok()
}

impl Reach {
    /// Whether `t` is neutral by tradition in the year in course. At war it is not.
    pub fn neutral(&self, world: &GameWorld, t: &str) -> bool {
        if self.neutrals.is_empty() {
            return false;
        }
        let today = format!("{:04}-01-06", year(world));
        let by_date = self.neutrals.iter().any(|n| {
            n.country == t && n.from <= today && n.until.as_ref().is_none_or(|u| today < *u)
        });
        by_date
            && !index(world, t).is_some_and(|i| {
                let wars = &world.war.conflicts.wars;
                (wars.iter()).any(|w| w.side_a.contains(&i) || w.side_b.contains(&i))
            })
    }

    /// Whether `party`, neutral, would give or take a defence in `p`: it signs none.
    pub fn refuses(&self, world: &GameWorld, p: &Proposal, party: &str) -> bool {
        self.on
            && p.clauses.iter().any(|c| {
                matches!(
                    c.kind,
                    ClauseKind::Defence | ClauseKind::BorderGuarantee | ClauseKind::Offence { .. }
                ) && (side_members(&c.giver, p).contains(&party)
                    || side_members(&c.receiver, p).contains(&party))
            })
            && self.neutral(world, party)
    }
}

/// The reach over the world as it is, each country's part worked out once.
pub struct View<'a> {
    reach: &'a Reach,
    world: &'a GameWorld,
    mil: &'a Military,
    rel: &'a Relations,
    near: BTreeMap<u16, Vec<u16>>,
    /// Who holds land in each state.
    holders: BTreeMap<u16, BTreeSet<u16>>,
    /// Each country's metropolitan states; all of its states when it has none.
    home: BTreeMap<u16, BTreeSet<u16>>,
    friends: RefCell<BTreeMap<u16, BTreeSet<u16>>>,
    /// The distance from each country's ports to every sea zone.
    sailed: RefCell<BTreeMap<u16, Vec<u32>>>,
    arrivals: RefCell<BTreeMap<(u16, u16), Arrival>>,
}

impl<'a> View<'a> {
    pub fn new(
        reach: &'a Reach,
        world: &'a GameWorld,
        mil: &'a Military,
        rel: &'a Relations,
    ) -> Self {
        let mut near: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        for &(a, b) in &reach.borders {
            near.entry(a).or_default().push(b);
            near.entry(b).or_default().push(a);
        }
        let mut holders: BTreeMap<u16, BTreeSet<u16>> = BTreeMap::new();
        let (mut metro, mut all) = (BTreeMap::new(), BTreeMap::new());
        for r in &world.econ.regions {
            holders.entry(r.state).or_default().insert(r.market);
            let add = |m: &mut BTreeMap<u16, BTreeSet<u16>>| {
                m.entry(r.market).or_default().insert(r.state);
            };
            add(&mut all);
            if !r.colony {
                add(&mut metro);
            }
        }
        for (c, states) in all {
            metro.entry(c).or_insert(states);
        }
        Self {
            reach,
            world,
            mil,
            rel,
            near,
            holders,
            home: metro,
            friends: RefCell::default(),
            sailed: RefCell::default(),
            arrivals: RefCell::default(),
        }
    }

    /// Who lets `c` through: itself, whoever promised it passage or defence, its subjects and
    /// those on its side of a war.
    fn friends(&self, c: u16) -> BTreeSet<u16> {
        if let Some(f) = self.friends.borrow().get(&c) {
            return f.clone();
        }
        let wars = &self.world.war.conflicts;
        let mut out = BTreeSet::from([c]);
        for w in &wars.wars {
            for side in [&w.side_a, &w.side_b] {
                if side.contains(&c) {
                    out.extend(side.iter().copied());
                }
            }
        }
        if let Some((_, me)) = self.world.countries.iter().nth(usize::from(c)) {
            for a in &self.world.treaties.agreements {
                for k in &a.kept {
                    let lets = matches!(
                        k.kind,
                        ClauseKind::Passage | ClauseKind::Defence | ClauseKind::ForeignPolicy
                    );
                    if lets && a.side(&k.receiver).contains(&me.tag.as_str()) {
                        let givers = a.side(&k.giver).into_iter();
                        out.extend(givers.filter_map(|t| index(self.world, t)));
                    }
                }
            }
        }
        out.retain(|f| *f == c || !wars.at_war(*f, c));
        self.friends.borrow_mut().insert(c, out.clone());
        out
    }

    /// What `from` can send to the metropole of `to`.
    pub fn arrival(&self, from: u16, to: u16) -> Arrival {
        if let Some(a) = self.arrivals.borrow().get(&(from, to)) {
            return *a;
        }
        let a = self.sent(from, to);
        self.arrivals.borrow_mut().insert((from, to), a);
        a
    }

    fn sent(&self, from: u16, to: u16) -> Arrival {
        let nothing = Arrival {
            way: Way::None,
            thousands: Fixed::ZERO,
            power: Fixed::ZERO,
        };
        let (Some(origin), Some(goal)) = (self.home.get(&from), self.home.get(&to)) else {
            return nothing;
        };
        let men = self.thousands(from);
        let power = crate::war::crisis::combat_power(self.mil, &self.world.war, usize::from(from));
        if !men.is_positive() {
            return nothing;
        }
        // Every state from which the goal is reached over land that lets `from` through.
        let mut through = self.friends(from);
        through.insert(to);
        let mut land = goal.clone();
        let mut next: Vec<u16> = goal.iter().copied().collect();
        while let Some(s) = next.pop() {
            for n in self.near.get(&s).into_iter().flatten() {
                let open = |h: &BTreeSet<u16>| !h.is_disjoint(&through);
                if self.holders.get(n).is_some_and(open) && land.insert(*n) {
                    next.push(*n);
                }
            }
        }
        if !land.is_disjoint(origin) {
            return Arrival {
                way: Way::Land,
                thousands: men,
                power,
            };
        }
        let Some(seas) = self.reach.seas.as_deref() else {
            return nothing;
        };
        let sails = land
            .iter()
            .flat_map(|s| seas.ports_of(*s))
            .any(|(z, _)| self.sails_to(seas, from, *z));
        let tonnes = crate::war::crisis::sea_tonnage(self.mil, &self.world.war, usize::from(from));
        let room = Fixed::from_ratio(tonnes, self.reach.rules.tonnes_per_thousand.max(1));
        if !sails || !room.is_positive() {
            return nothing;
        }
        let thousands = room.min(men);
        Arrival {
            way: Way::Sea,
            thousands,
            power: power.mul_div(thousands, men),
        }
    }

    fn sails_to(&self, seas: &SeaGraph, from: u16, zone: u16) -> bool {
        let mut sailed = self.sailed.borrow_mut();
        let dist = sailed.entry(from).or_insert_with(|| {
            let ports = crate::war::sea::port_zones(seas, self.world, from);
            let open = RouteOptions::open(&format!("{:04}-01-06", year(self.world)));
            seas.reach(&ports, &BTreeSet::new(), &open).0
        });
        dist.get(usize::from(zone)).is_some_and(|d| *d != u32::MAX)
    }

    /// A country's land forces, in thousands of men.
    fn thousands(&self, c: u16) -> Fixed {
        let own = self.world.war.countries.get(usize::from(c));
        own.map_or(Fixed::ZERO, |c| {
            c.formations
                .iter()
                .filter(|f| self.mil.types[f.unit as usize].domain == Domain::Land)
                .map(|f| f.elements)
                .sum()
        })
    }

    fn power(&self, c: u16) -> Fixed {
        crate::war::crisis::combat_power(self.mil, &self.world.war, usize::from(c))
    }

    /// Whether `x` counts against `y`, by the least that counts.
    fn counts(&self, x: Fixed, y: Fixed) -> bool {
        x.is_positive() && x >= y.mul_ratio(self.reach.rules.counts, 1000)
    }

    /// Whether `by` can attack `c` with a force that counts against its own.
    pub fn threatens(&self, by: u16, c: u16) -> bool {
        self.counts(self.arrival(by, c).power, self.power(c))
    }

    /// Whether `of` has an interest in `c`.
    pub fn interest(&self, of: u16, c: u16) -> bool {
        let great = |x: u16| {
            let m = self.rel.countries.iter().find(|m| m.country == x);
            m.is_some_and(|m| m.cinc >= self.reach.great_power)
        };
        self.rel.near.contains(&(of.min(c), of.max(c)))
            || great(of)
            || self.same_theatre(of, c)
            || self.tied(of, c)
            || self.trade_share(of, c) >= self.reach.rules.trade_min.max(1)
    }

    fn trade_share(&self, of: u16, c: u16) -> u32 {
        let t = &self.world.econ.trade;
        crate::war::grievance::trade_share(
            t.flows(self.reach.first_year),
            usize::from(t.n),
            usize::from(of),
            usize::from(c),
        )
    }

    fn same_theatre(&self, a: u16, b: u16) -> bool {
        let Some(t) = self.reach.theatres.as_deref() else {
            return false;
        };
        let of = |c: u16| -> BTreeSet<u8> {
            let states = self.home.get(&c).into_iter().flatten();
            states.filter_map(|s| t.of(*s)).collect()
        };
        !of(a).is_disjoint(&of(b))
    }

    /// Whether a customs, monetary, military or foreign policy agreement holds the two together.
    fn tied(&self, a: u16, b: u16) -> bool {
        let tag = |c: u16| {
            let c = self.world.countries.iter().nth(usize::from(c));
            c.map_or("", |(_, c)| c.tag.as_str())
        };
        let (ta, tb) = (tag(a), tag(b));
        self.world.treaties.agreements.iter().any(|ag| {
            ag.kept.iter().any(|c| {
                let (g, r) = (ag.side(&c.giver), ag.side(&c.receiver));
                matches!(
                    c.kind,
                    ClauseKind::CustomsUnion
                        | ClauseKind::MonetaryUnion
                        | ClauseKind::CurrencyPeg
                        | ClauseKind::Defence
                        | ClauseKind::ForeignPolicy
                ) && ((g.contains(&ta) && r.contains(&tb)) || (g.contains(&tb) && r.contains(&ta)))
            })
        })
    }

    /// The two powers [`crate::war::third::would_honour`] weighs when `who` is called to defend
    /// `whom` against `enemy`: what arrives of it with the force of the country defended, and what
    /// arrives of the enemy.
    pub fn sides(&self, who: u16, whom: u16, enemy: u16) -> (Fixed, Fixed) {
        (
            self.arrival(who, whom).power + self.power(whom),
            self.arrival(enemy, whom).power,
        )
    }

    /// Whether the pact can be made: `a` guarantees `b`, or both promise the same. `enemy`: the
    /// common one, not read for a non-aggression, which is worth something only between two
    /// countries that can attack each other.
    pub fn judge(&self, kind: DealKind, a: u16, b: u16, enemy: Option<u16>) -> Result<(), No> {
        if kind == DealKind::NonAggression {
            for (x, y) in [(a, b), (b, a)] {
                if !self.threatens(x, y) {
                    return Err(No::Far(x, y));
                }
            }
            return Ok(());
        }
        let mutual = kind == DealKind::Alliance;
        for c in [a, b] {
            let t = self.world.countries.iter().nth(usize::from(c));
            if t.is_some_and(|(_, t)| self.reach.neutral(self.world, &t.tag)) {
                return Err(No::Neutral(c));
            }
        }
        let foe = |c: u16| enemy.is_some_and(|e| self.threatens(e, c));
        if !foe(b) && !(mutual && foe(a)) {
            return Err(No::Safe(b));
        }
        let ways: &[(u16, u16)] = if mutual { &[(a, b), (b, a)] } else { &[(a, b)] };
        for &(x, y) in ways {
            let brings = enemy.map_or(Fixed::ZERO, |e| self.arrival(e, y).power);
            if !self.counts(self.arrival(x, y).power, brings) {
                return Err(No::Far(x, y));
            }
            if !self.interest(x, y) {
                return Err(No::Stranger(x, y));
            }
        }
        Ok(())
    }
}
