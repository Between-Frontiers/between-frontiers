//! Part C: independence by movement (`docs/borders.pt-BR.md`, section 11; decisions I1–I5).
//!
//! The independence movement of the politics is measured in every colonial unit (a candidate of
//! the catalogue whose states are, by most of their people, colonies of one owner). When the
//! unit's mobilization passes the mark of the demand, the metropole answers: self-rule (the law
//! `trusteeship`), a dominion, independence by agreement, or a refusal. After a refusal, past the
//! mark of the revolt, the unit breaks away without an agreement. The metropole without a player
//! answers by a measured account: the value of the colony against the cost of holding it
//! (legitimacy, the international cost, the pressure of the anticolonial countries' influence).
//! A player metropole answers by [`crate::game::GameCommand::AnswerDemand`].
//!
//! With `Switches::subjects_break_away` the countries under an overlord are units too, on the same
//! movement, account and answer; what ends is the bond, and no country is made
//! (docs/borders.pt-BR.md, "O súdito também pede").
//!
//! Everything is integer fixed point and free of randomness. Runs every January 2nd, after the
//! politics has moved the movements of the country on the 1st.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, ResourceId, System, TickCtx};
use laplace_schelling::{Date, Fixed, Weekday};
use serde::{Deserialize, Serialize};

use crate::borders::op::{BorderRules, Operation, Terms};
use crate::econ::catalogue::Catalogue;
use crate::econ::prof::P;
use crate::game::GameWorld;
use crate::politics::{Measure, Politics, Scope, margin};
use crate::polity::MovementState;
use crate::polity::measure::{self, Facts};
use crate::scenario::SubjectKind;
use crate::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side};

/// The state of the independence movements by unit.
pub const INDEPENDENCE: ResourceId = ResourceId(18);

/// Rules and design values (`data/borders/independence.ron`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndependenceRules {
    /// On only with `game::Switches::independence` (written by `GameData::rules_with`, never
    /// read from the data): a new rule ships off.
    #[serde(default)]
    pub enabled: bool,
    /// Mobilization (per mille) at which a unit demands an answer.
    pub demand: u16,
    /// How much a unit's literacy raises the bound of the self-rule condition of the cause, per
    /// mille of literacy (decision I1, switch `self_rule_literacy`): the educated few ask for
    /// more the more they are, so self-rule slows the movement and does not end it.
    #[serde(default)]
    pub self_rule_per_literacy: u32,
    /// The pace of a movement under self-rule, per mille of the one its other conditions give
    /// (switch `colony_pace`).
    #[serde(default)]
    pub self_rule_pace: u32,
    /// Mobilization (per mille) at which a refused unit breaks away.
    pub revolt: u16,
    /// Months a player metropole has to answer.
    pub answer_months: u8,
    /// Per mille of the metropole's GDP a year that one per mille of its legitimacy is worth.
    pub legitimacy_price: u32,
    pub born_independent: u16,
    pub no_colonies: u16,
    /// Goodwill withdrawn a year, per mille of the anticolonial country's GDP, at full stance
    /// and full mobilization.
    pub reputation_rate: u32,
    /// Cap of that withdrawal a year, per mille of its GDP.
    pub reputation_cap: u32,
    /// Weight of the anticolonial countries' influence over the metropole, per mille.
    pub material_weight: u32,
    /// The support by community (switch `community_support`, section 12).
    #[serde(default)]
    pub community: CommunityRules,
    /// What a war adds to the movements (switch `war_wakes_colonies`).
    #[serde(default)]
    pub wake: WakeRules,
    /// How many years after a peace a metropole is still tired of war (switch
    /// `holding_costs_troops`): the tiredness falls in a line to nothing.
    #[serde(default)]
    pub tired_years: u16,
}

/// What a war adds to the support of a movement that has its cause
/// (`Switches::war_wakes_colonies`; docs/borders.pt-BR.md, "A guerra acorda a colônia").
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WakeRules {
    /// Support a year at a whole push, per mille.
    pub rate: u16,
    /// The push of a metropole at war with all its reserve called up, per mille.
    pub promise: u16,
    /// The push of a theatre whose dependent people have all left in the last years, per mille.
    pub example: u16,
    /// How many years an exit is an example.
    pub example_years: u16,
}

/// What the metropole answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Answer {
    /// A player metropole has not answered yet.
    Pending,
    /// Self-rule: the law `trusteeship` in the colonies.
    SelfRule,
    /// The unit becomes a subject (bundle `dominion`) by agreement.
    Dominion,
    /// The unit becomes independent by agreement.
    Independence,
    Refused,
}

/// The account behind an answer, each term a share of the metropole's GDP a year.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// What the colony sends home (its value added times the colonial tribute).
    pub value: Fixed,
    /// Legitimacy lost to the unit's movement, at its price.
    pub legitimacy: Fixed,
    /// Goodwill the anticolonial countries withdraw, at their size.
    pub international: Fixed,
    /// Influence the anticolonial countries hold over the metropole (issue Money).
    pub material: Fixed,
    /// The men it takes to hold a people in the street, to a metropole tired of war
    /// ([`troops`]); 0 while `Switches::holding_costs_troops` is off.
    #[serde(default)]
    pub troops: Fixed,
    /// The countries paying most of the international cost (country, share of the metropole's
    /// GDP), largest first, at most five.
    pub top: Vec<(u16, Fixed)>,
}

impl Account {
    pub fn cost(&self) -> Fixed {
        self.legitimacy + self.international + self.material + self.troops
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demand {
    pub since: Date,
    pub answer: Answer,
    pub account: Account,
}

/// One colonial unit and its movement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    /// Tag of the catalogue's candidate.
    pub key: String,
    pub owner: u16,
    /// Region indices of the unit held as colonies by the owner; of a subject country
    /// (`Switches::subjects_break_away`), its own home regions.
    pub regions: Vec<u32>,
    pub movement: MovementState,
    /// Per mille of the unit's people mobilized.
    pub mobilized: u16,
    pub demand: Option<Demand>,
    /// What the unit remembers of its own people under an enemy, per mille
    /// (`Switches::war_wakes_colonies`); 0 while the switch is off.
    #[serde(default)]
    pub seized: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum How {
    Agreement,
    Dominion,
    Revolt,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub date: Date,
    pub unit: String,
    pub owner: u16,
    pub how: How,
}

/// The bond of each colonial unit to its owner on 1925-01-01 (`data/borders/colonial_bonds.ron`):
/// the same kinds as the subjects', and `Integrated`. Self-rule granted holds for the owner's
/// units of one kind (decision I2 of 2026-11-18, switch `self_rule_by_bond`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColonialBondsFile {
    pub bonds: Vec<ColonialBond>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColonialBond {
    pub unit: String,
    pub kind: crate::scenario::SubjectKind,
    pub source: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// `GameWorld::independence`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndependenceState {
    pub units: Vec<Unit>,
    pub history: Vec<Record>,
    /// Answers given by command and not yet acted on: (unit, answer).
    #[serde(default)]
    pub answers: Vec<(String, Answer)>,
}

impl IndependenceState {
    pub fn is_empty(&self) -> bool {
        self.units.is_empty() && self.history.is_empty() && self.answers.is_empty()
    }
}

fn hash_fixed(h: &mut laplace_schelling::hash::StateHasher, x: Fixed) {
    use laplace_schelling::hash::HashState;
    x.hash_state(h);
}

impl laplace_schelling::hash::HashState for IndependenceState {
    fn hash_state(&self, h: &mut laplace_schelling::hash::StateHasher) {
        h.write_len(self.units.len());
        for u in &self.units {
            h.write_str(&u.key);
            h.write_u16(u.owner);
            h.write_len(u.regions.len());
            for r in &u.regions {
                h.write_u32(*r);
            }
            u.movement.hash_state(h);
            h.write_u16(u.mobilized);
            match &u.demand {
                None => h.write_u8(0),
                Some(d) => {
                    h.write_u8(1);
                    d.since.hash_state(h);
                    h.write_u8(d.answer as u8);
                    for x in [
                        d.account.value,
                        d.account.legitimacy,
                        d.account.international,
                        d.account.material,
                    ] {
                        hash_fixed(h, x);
                    }
                    if d.account.troops > Fixed::ZERO {
                        h.write_str("troops");
                        hash_fixed(h, d.account.troops);
                    }
                }
            }
            if u.seized > 0 {
                h.write_str("seized");
                h.write_u16(u.seized);
            }
        }
        h.write_len(self.history.len());
        for r in &self.history {
            r.date.hash_state(h);
            h.write_str(&r.unit);
            h.write_u16(r.owner);
            h.write_u8(r.how as u8);
        }
        h.write_len(self.answers.len());
        for (u, a) in &self.answers {
            h.write_str(u);
            h.write_u8(*a as u8);
        }
    }
}

/// How self-rule bears on the cause (decision I1, `Switches::self_rule_literacy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfRule {
    /// The effect `colonial_self_rule`.
    pub effect: u8,
    /// Lift of its bound per mille of literacy.
    pub per_literacy: u32,
    /// `Switches::colony_pace`: the effect `discrimination` and the pace under self-rule, per
    /// mille. The law of self-rule leaves the discrimination at the bound of its condition, which
    /// would freeze the movement at one per mille a year; it then only has to hold, and the pace
    /// is this share of what the other conditions give. `None` while it is off.
    pub pace: Option<(u8, u32)>,
}

/// What the system reads besides the world.
#[derive(Clone)]
pub struct IndependenceSetup {
    pub rules: IndependenceRules,
    pub borders: Arc<BorderRules>,
    pub politics: Arc<Politics>,
    pub cat: Arc<Catalogue>,
    pub clauses: Option<Arc<ClauseCatalogue>>,
    pub influence: Option<Arc<crate::influence::InfluenceSetup>>,
    /// The law `trusteeship` (self-rule), resolved at load.
    pub trusteeship: Option<u16>,
    /// The buildings `school` and `hospital`, resolved at load.
    pub services: (Option<usize>, Option<usize>),
    /// The colonial war (G6), with `Switches::war`: men per thousand people that hold a state at
    /// the revolt, the states with a port, and `Switches::colony_port_held`. The metropole keeps
    /// what its garrison holds.
    pub partition: Option<(u32, Arc<BTreeSet<u16>>, bool)>,
    /// The support by community (`Switches::community_support`); `None` while it is off.
    pub community: Option<Arc<CommunitySetup>>,
    /// I1 (`Switches::self_rule_literacy`): the effect `colonial_self_rule` and the lift of its
    /// bound per mille of literacy; `None` while it is off.
    pub self_rule: Option<SelfRule>,
    /// `Switches::colony_pace`: the refused units past the mark of the revolt break away one a
    /// week for each metropole, and not all on the day of the yearly measure.
    pub one_a_week: bool,
    /// I2 (`Switches::self_rule_by_bond`): the bond of each unit (`colonial_bonds.ron`; a unit
    /// missing is a crown colony). Self-rule is then granted to the owner's units of one bond
    /// (`GameWorld::self_rule_grants`), not by the law to all its colonies; `None` while it is
    /// off.
    pub bonds: Option<Arc<BTreeMap<String, crate::scenario::SubjectKind>>>,
    /// `Switches::account_by_people`: the international cost times the unit's share of the
    /// world's colonial people.
    pub by_people: bool,
    /// `Switches::account_full_value` with `colonial_value` and `war`: the account's value is
    /// [`colony_terms`] with this captive-market share (per mille, the colonial war's) and the
    /// communities; `None` while it is off (the tribute alone).
    pub full_value: Option<(
        u32,
        Option<Arc<crate::demography::communities::CommunityTable>>,
    )>,
    /// `Switches::subjects_break_away`: the subject countries are units too ([`subject_units`]).
    pub subjects: bool,
    /// `Switches::war_wakes_colonies`; `None` while it is off.
    pub wake: Option<Arc<WakeSetup>>,
    /// `Switches::holding_costs_troops`; `None` while it is off.
    pub hold: Option<Arc<HoldSetup>>,
}

/// What [`troops`] reads besides the world.
#[derive(Clone, Debug)]
pub struct HoldSetup {
    pub military: crate::war::Military,
    /// Men per thousand people that hold a hostile population (O3, `garrison_hostile`).
    pub hostile: i32,
}

/// What [`Push`] reads besides the world.
#[derive(Clone, Debug)]
pub struct WakeSetup {
    pub military: crate::war::Military,
    pub theatres: Arc<crate::war::theatres::Theatres>,
}

/// What pushes a unit in a year, each per mille of a whole push. They do not add up: the largest
/// is the push.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Push {
    /// The larger memory of war: the metropole's (its dead, its people under the enemy), the
    /// unit's own people under an enemy, or a subject country's own.
    pub spent: u16,
    /// The metropole is at war with another state and calls up its reserve.
    pub promise: u16,
    /// The share of the theatre's dependent people who left in the last years.
    pub example: u16,
}

impl Push {
    pub fn whole(&self) -> u16 {
        self.spent.max(self.promise).max(self.example).min(1000)
    }

    /// The support it adds in a year, per mille.
    pub fn support(&self, rules: &WakeRules) -> u16 {
        (u32::from(rules.rate) * u32::from(self.whole()) / 1000) as u16
    }
}

/// Whether war `id` is between states: neither a colonial war nor a civil one, both kept in
/// `war.colonial`.
fn between_states(world: &GameWorld, id: u32) -> bool {
    !world.war.colonial.iter().any(|k| k.war == id)
}

/// Whether `against` broke away from `country`, as a colony, a subject or the rebels of a civil
/// war: what `country` remembers of that war is not a war between states.
fn broke_away(world: &GameWorld, country: u16, against: u16) -> bool {
    let Some((_, x)) = world.countries.iter().nth(usize::from(against)) else {
        return false;
    };
    let left = &world.independence.history;
    left.iter().any(|r| r.owner == country && r.unit == x.tag)
        || world.civil.of(&x.tag).is_some()
        || (world.war.colonial.iter()).any(|k| k.owner == country && k.colony == against)
}

/// The share of the unit's people under a state at war with its owner, or with the unit itself
/// when it is a country, per mille. Land that rebels hold does not count, nor land the owner
/// holds in its own subject: neither is an occupation.
fn under_enemy(world: &GameWorld, u: &Unit) -> u16 {
    let home = country_of(world, u).map_or(u.owner, |c| c as u16);
    let enemy = |x: u16| {
        world.war.conflicts.wars.iter().any(|w| {
            let ours = |side: &[u16]| side.contains(&home) || side.contains(&u.owner);
            (w.side_a.contains(&x) && ours(&w.side_b) || w.side_b.contains(&x) && ours(&w.side_a))
                && between_states(world, w.id)
        })
    };
    let (mut all, mut taken) = (0i64, 0i64);
    for &ri in &u.regions {
        let p = world.econ.regions[ri as usize].population();
        all += p;
        let by = world.war.fighting.controller(ri, home);
        if by != home && enemy(by) {
            taken += p;
        }
    }
    if all > 0 {
        (taken * 1000 / all).clamp(0, 1000) as u16
    } else {
        0
    }
}

/// The people of each theatre who left an owner in the last `years` years, and those who still
/// depend on one (a dominion does neither).
fn exits_by_theatre(
    setup: &IndependenceSetup,
    theatres: &crate::war::theatres::Theatres,
    world: &GameWorld,
    units: &[Unit],
    year: i32,
    years: u16,
) -> BTreeMap<u8, (i64, i64)> {
    let mut out: BTreeMap<u8, (i64, i64)> = BTreeMap::new();
    let mut dependent = BTreeSet::new();
    let regions = &world.econ.regions;
    for u in units {
        if setup.bond_in(world, &u.key) == Some(SubjectKind::Dominion) {
            continue;
        }
        for &ri in &u.regions {
            let r = &regions[ri as usize];
            if let Some(t) = theatres.of(r.state)
                && dependent.insert(r.state)
            {
                out.entry(t).or_default().1 += r.population();
            }
        }
    }
    let mut left = BTreeSet::new();
    for x in &world.independence.history {
        if x.how == How::Dominion || year - x.date.year > i32::from(years) {
            continue;
        }
        let candidate = setup
            .borders
            .candidates
            .countries
            .iter()
            .find(|c| c.tag == x.unit);
        if let Some(c) = candidate {
            left.extend(
                c.states
                    .iter()
                    .filter_map(|s| setup.borders.state_ids.get(s)),
            );
        }
        if let Some(m) = world.countries.iter().position(|(_, c)| c.tag == x.unit) {
            left.extend(
                regions
                    .iter()
                    .filter(|r| usize::from(r.market) == m && !r.colony)
                    .map(|r| r.state),
            );
        }
    }
    for r in regions {
        if left.contains(&r.state)
            && !dependent.contains(&r.state)
            && let Some(t) = theatres.of(r.state)
        {
            out.entry(t).or_default().0 += r.population();
        }
    }
    out
}

/// The push of `u` this year; `exits` is [`exits_by_theatre`].
fn push_of(
    rules: &WakeRules,
    wake: &WakeSetup,
    world: &GameWorld,
    u: &Unit,
    exits: &BTreeMap<u8, (i64, i64)>,
) -> Push {
    let memory = |c: u16| {
        let pairs = world.war_memory.pairs.iter();
        let term = pairs
            .filter(|m| m.country == c && !broke_away(world, c, m.against))
            .map(|m| m.term())
            .max();
        term.unwrap_or(0).clamp(0, 1000) as u16
    };
    let own = country_of(world, u).map_or(0, |c| memory(c as u16));
    // A war against another state: a colonial war is not a promise to the colonies.
    let at_war = world.war.conflicts.wars.iter().any(|w| {
        (w.side_a.contains(&u.owner) || w.side_b.contains(&u.owner)) && between_states(world, w.id)
    });
    let called = world
        .war
        .countries
        .get(usize::from(u.owner))
        .filter(|_| at_war)
        .map_or(0, |c| crate::war::levels::called_share(&wake.military, c));
    let mut here: BTreeMap<u8, i64> = BTreeMap::new();
    for &ri in &u.regions {
        let r = &world.econ.regions[ri as usize];
        if let Some(t) = wake.theatres.of(r.state) {
            *here.entry(t).or_default() += r.population();
        }
    }
    let theatre = here
        .iter()
        .max_by_key(|&(t, p)| (*p, std::cmp::Reverse(*t)));
    let gone = theatre
        .and_then(|(t, _)| exits.get(t))
        .filter(|(left, _)| *left > 0)
        .map_or(0, |&(left, stay)| left * 1000 / (left + stay));
    Push {
        spent: memory(u.owner).max(own).max(u.seized),
        promise: (called.min(1000) * u32::from(rules.promise) / 1000) as u16,
        example: (gone * i64::from(rules.example) / 1000) as u16,
    }
}

/// The push of `u` as the world stands, for the screens and the measures; zero with the switch
/// off.
pub fn push(setup: &IndependenceSetup, world: &GameWorld, u: &Unit, year: i32) -> Push {
    let Some(w) = &setup.wake else {
        return Push::default();
    };
    let rules = &setup.rules.wake;
    let units = &world.independence.units;
    let exits = exits_by_theatre(setup, &w.theatres, world, units, year, rules.example_years);
    push_of(rules, w, world, u, &exits)
}

impl IndependenceSetup {
    /// [`Self::bond_of`] in the world as it stands: of a subject country, the bond it has today.
    pub fn bond_in(&self, world: &GameWorld, key: &str) -> Option<SubjectKind> {
        let of_country = || {
            let c = world.countries.iter().position(|(_, x)| x.tag == key)?;
            self.borders.subject_of(world, c).map(|s| s.kind.clone())
        };
        let bond = self.bond_of(key)?;
        Some(self.subjects.then(of_country).flatten().unwrap_or(bond))
    }

    /// The people of the countries under `overlord` (of every overlord with `None`) that are not
    /// dominions: what a subject weighs against, with the colonies.
    fn subject_people(&self, world: &GameWorld, overlord: Option<usize>) -> i64 {
        let counts: Vec<bool> = (0..world.econ.markets.len())
            .map(|c| {
                self.borders.subject_of(world, c).is_some_and(|s| {
                    s.kind != SubjectKind::Dominion
                        && overlord.is_none_or(|o| usize::from(s.overlord) == o)
                })
            })
            .collect();
        world
            .econ
            .regions
            .iter()
            .filter(|r| !r.colony && counts.get(usize::from(r.market)) == Some(&true))
            .map(|r| r.population())
            .sum()
    }

    /// I2: the bond of unit `key` to its owner; `None` while `self_rule_by_bond` is off.
    pub fn bond_of(&self, key: &str) -> Option<crate::scenario::SubjectKind> {
        self.bonds.as_ref().map(|b| {
            b.get(key)
                .cloned()
                .unwrap_or(crate::scenario::SubjectKind::CrownColony)
        })
    }

    /// I2: whether `owner` granted self-rule to the bond of unit `key`.
    pub fn granted(&self, world: &GameWorld, owner: u16, key: &str) -> bool {
        self.bond_in(world, key)
            .is_some_and(|k| world.self_rule_grants.contains(&(owner, k)))
    }
}

/// The colonial units of the world as it stands: every candidate without an end, with states,
/// whose present states are, by most of their people, colonies of one owner; a state in one unit
/// only (file order). Units keep their movement from `previous` while the owner is the same.
pub fn units_of(setup: &IndependenceSetup, world: &GameWorld, previous: &[Unit]) -> Vec<Unit> {
    let b = &setup.borders;
    let by_state: BTreeMap<u16, usize> = world
        .econ
        .regions
        .iter()
        .enumerate()
        .map(|(i, r)| (r.state, i))
        .collect();
    let alive: BTreeSet<&str> = world
        .countries
        .iter()
        .enumerate()
        .filter(|(i, _)| {
            world
                .econ
                .regions
                .iter()
                .any(|r| usize::from(r.market) == *i)
        })
        .map(|(_, (_, c))| c.tag.as_str())
        .collect();
    let mut used = BTreeSet::new();
    let mut out = Vec::new();
    for cand in &b.candidates.countries {
        if cand.ended.is_some() || cand.rename_of.is_some() || cand.states.is_empty() {
            continue;
        }
        if alive.contains(cand.tag.as_str()) {
            continue;
        }
        let regions: Vec<usize> = cand
            .states
            .iter()
            .filter_map(|s| b.state_ids.get(s).and_then(|id| by_state.get(id)).copied())
            .filter(|ri| !used.contains(ri))
            .collect();
        let total: i64 = regions
            .iter()
            .map(|&ri| world.econ.regions[ri].population())
            .sum();
        if total <= 0 {
            continue;
        }
        let mut by_owner: BTreeMap<u16, i64> = BTreeMap::new();
        for &ri in &regions {
            let r = &world.econ.regions[ri];
            if r.colony {
                *by_owner.entry(r.market).or_default() += r.population();
            }
        }
        let Some((&owner, &people)) = by_owner
            .iter()
            .max_by(|x, y| x.1.cmp(y.1).then(y.0.cmp(x.0)))
        else {
            continue;
        };
        if people * 2 <= total {
            continue;
        }
        let mine: Vec<u32> = regions
            .iter()
            .copied()
            .filter(|&ri| {
                let r = &world.econ.regions[ri];
                r.colony && r.market == owner
            })
            .map(|ri| ri as u32)
            .collect();
        for &ri in &mine {
            used.insert(ri as usize);
        }
        let old = previous
            .iter()
            .find(|u| u.key == cand.tag && u.owner == owner);
        out.push(Unit {
            key: cand.tag.clone(),
            owner,
            regions: mine,
            movement: old.map(|u| u.movement).unwrap_or_default(),
            mobilized: old.map_or(0, |u| u.mobilized),
            demand: old.and_then(|u| u.demand.clone()),
            seized: old.map_or(0, |u| u.seized),
        });
    }
    if setup.subjects {
        subject_units(setup, world, previous, &mut out);
    }
    out
}

/// The countries under an overlord as units (`Switches::subjects_break_away`): each on its home
/// regions, its own colonies apart. An overlord without a colonial law gives no cause, so its
/// subjects (the satellites of 1925) are left out.
fn subject_units(
    setup: &IndependenceSetup,
    world: &GameWorld,
    previous: &[Unit],
    out: &mut Vec<Unit>,
) {
    let laws = &setup.politics.laws;
    let Some(group) = setup
        .trusteeship
        .and_then(|l| laws.get(usize::from(l)))
        .map(|l| usize::from(l.group))
    else {
        return;
    };
    for (c, (_, country)) in world.countries.iter().enumerate() {
        let Some(bond) = setup.borders.subject_of(world, c) else {
            continue;
        };
        let owner = bond.overlord;
        let ruled = (world.politics.laws.get(usize::from(owner)))
            .is_some_and(|l| l.get(group).is_some_and(Option::is_some));
        if !ruled {
            continue;
        }
        let regions: Vec<u32> = world
            .econ
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| usize::from(r.market) == c && !r.colony)
            .map(|(i, _)| i as u32)
            .collect();
        if regions.is_empty() {
            continue;
        }
        let old = previous
            .iter()
            .find(|u| u.key == country.tag && u.owner == owner);
        out.push(Unit {
            key: country.tag.clone(),
            owner,
            regions,
            movement: old.map(|u| u.movement).unwrap_or_default(),
            mobilized: old.map_or(0, |u| u.mobilized),
            demand: old.and_then(|u| u.demand.clone()),
            seized: old.map_or(0, |u| u.seized),
        });
    }
}

/// The country `unit` already is, when it is a subject country and not a colony: the one that
/// holds its regions under its own tag.
pub fn country_of(world: &GameWorld, unit: &Unit) -> Option<usize> {
    let r = world.econ.regions.get(*unit.regions.first()? as usize)?;
    let c = usize::from(r.market);
    let (_, country) = world.countries.iter().nth(c)?;
    (country.tag == unit.key).then_some(c)
}

/// Recruits of a movement kind, per mille of each profession.
pub(crate) fn recruits(kind: &crate::politics::MovementKind) -> [u16; P] {
    let mut r = [if kind.professions.is_empty() { 1000 } else { 0 }; P];
    for &(p, s) in &kind.professions {
        r[usize::from(p)] = s;
    }
    r
}

/// One year of the unit's movement: the same rule as the politics' (`polity::system`), measured
/// on the unit's people under the owner's colonial laws. Returns the mobilization, per mille.
/// The cause of a movement among the people `f` measures: (pressure per mille, the weakest
/// condition), 0 when any condition fails or nobody can join.
pub(crate) fn cause(
    kind: &crate::politics::MovementKind,
    f: &Facts,
    row: &[u16; P],
    effects: &[i32],
    legitimacy: i32,
    self_rule: Option<SelfRule>,
) -> (i32, u8) {
    let people = f.population();
    let recruits: i64 = (0..P)
        .map(|q| (i128::from(f.size[q]) * i128::from(row[q]) / 1000) as i64)
        .sum();
    let mut weakest = 0u8;
    let mut pressure = i32::MAX;
    // `colony_pace`: under self-rule (past the plain bound of its condition), the discrimination
    // that only has to hold and the pace.
    let slowed = self_rule.and_then(|s| {
        let value = effects.get(usize::from(s.effect)).copied()?;
        let under = kind.cause.iter().any(|&(m, b)| {
            matches!((m, b), (Measure::Effect(e), crate::politics::Bound::AtMost(t))
                if e == s.effect && value > t)
        });
        s.pace.filter(|_| under)
    });
    for (i, &(m, b)) in kind.cause.iter().enumerate() {
        let value = match m {
            Measure::Indicator(x) if usize::from(x) == measure::LEGITIMACY => Some(legitimacy),
            Measure::Indicator(x) => f.indicator(usize::from(x), row),
            Measure::Effect(e) => effects.get(usize::from(e)).copied(),
        };
        // I1: self-rule slows the movement, it does not end it: the bound rises with literacy.
        let b = match (m, b, self_rule) {
            (Measure::Effect(e), crate::politics::Bound::AtMost(t), Some(s)) if e == s.effect => {
                let lit = f.indicator(measure::LITERACY, row).unwrap_or(0);
                crate::politics::Bound::AtMost(lifted(t, lit, s.per_literacy))
            }
            _ => b,
        };
        let mg = value.map_or(0, |v| margin(b, v, m.range()));
        if mg > 0 && slowed.is_some_and(|(d, _)| matches!(m, Measure::Effect(e) if e == d)) {
            continue;
        }
        if mg < pressure {
            pressure = mg;
            weakest = i as u8;
        }
    }
    if let Some((_, pace)) = slowed.filter(|_| pressure > 0) {
        pressure = ((i64::from(pressure.min(1000)) * i64::from(pace) / 1000) as i32).max(1);
    }
    if people == 0 || recruits == 0 {
        pressure = 0;
    }
    (pressure.clamp(0, 1000), weakest)
}

/// A year of support under `pressure`, its growth scaled by `scale` (per million; 1 000 000
/// is the movement's own pace): up by `growth × pressure × scale` (at least 1) while the cause
/// holds, down by the half-life `persistence` when it does not.
pub(crate) fn grow(
    kind: &crate::politics::MovementKind,
    support: u16,
    pressure: i32,
    scale: i64,
) -> u16 {
    let mut s = i64::from(support);
    if pressure > 0 {
        s += (i64::from(kind.growth) * i64::from(pressure) * scale / 1_000_000_000).max(1);
    } else if s > 0 {
        s -= (s * 693 / (1000 * i64::from(kind.persistence))).max(1);
    }
    s.clamp(0, 1000) as u16
}

/// Per mille of the people `f` measures mobilized at `support`.
fn mobilized(f: &Facts, row: &[u16; P], support: u16) -> u16 {
    let people = f.population();
    let recruits: i64 = (0..P)
        .map(|q| (i128::from(f.size[q]) * i128::from(row[q]) / 1000) as i64)
        .sum();
    if people > 0 {
        (i64::from(support) * recruits / people).clamp(0, 1000) as u16
    } else {
        0
    }
}

/// One year of the unit's movement: the same rule as the politics' (`polity::system`), measured
/// on the unit's people under the owner's colonial laws, and what a war adds (`woken`). Returns
/// the mobilization, per mille.
#[allow(clippy::too_many_arguments)]
fn advance(
    kind: &crate::politics::MovementKind,
    st: &mut MovementState,
    f: &Facts,
    row: &[u16; P],
    effects: &[i32],
    legitimacy: i32,
    self_rule: Option<SelfRule>,
    woken: u16,
) -> u16 {
    let (pressure, weakest) = cause(kind, f, row, effects, legitimacy, self_rule);
    st.support = grow(kind, st.support, pressure, 1_000_000);
    if pressure > 0 {
        st.support = (st.support + woken).min(1000);
    }
    st.pressure = pressure as u16;
    st.weakest = weakest;
    mobilized(f, row, st.support)
}

fn milli(n: u32) -> Fixed {
    Fixed::from_raw(i64::from(n))
}

fn gdp(world: &GameWorld, c: usize) -> Fixed {
    world.econ.markets.get(c).map_or(Fixed::ZERO, |m| {
        if m.gdp_last_year > Fixed::ZERO {
            m.gdp_last_year
        } else {
            m.gdp_running
        }
    })
}

/// Anticolonial stance of every country, per mille: born of an independence in the game, or
/// holding no colonies; a holder of colonies has none.
pub fn stances(rules: &IndependenceRules, world: &GameWorld) -> Vec<u16> {
    let n = world.econ.markets.len();
    let mut colonies = vec![false; n];
    let mut alive = vec![false; n];
    for r in &world.econ.regions {
        let m = usize::from(r.market);
        if m < n {
            alive[m] = true;
            colonies[m] |= r.colony;
        }
    }
    let born: BTreeSet<&str> = world
        .independence
        .history
        .iter()
        .map(|r| r.unit.as_str())
        .collect();
    (0..n)
        .map(|c| {
            if !alive[c] || colonies[c] {
                return 0;
            }
            let tag = world
                .countries
                .iter()
                .nth(c)
                .map_or("", |(_, x)| x.tag.as_str());
            if born.contains(tag) {
                rules.born_independent
            } else {
                rules.no_colonies
            }
        })
        .collect()
}

/// The pressure of the anticolonial countries' influence over `owner` (issue Money, weighted by
/// stance), share of its GDP: the material cost, the same for all its units.
pub fn material(
    setup: &IndependenceSetup,
    world: &GameWorld,
    owner: usize,
    stance: &[u16],
    year: i32,
) -> Fixed {
    let mut out = Fixed::ZERO;
    if let Some(inf) = &setup.influence {
        for (x, v) in crate::influence::influence_on(world, inf, owner, year) {
            let s = stance.get(usize::from(x)).copied().unwrap_or(0);
            if s > 0 {
                out += v[0].max(Fixed::ZERO)
                    * Fixed::from_ratio(i64::from(s), 1000)
                    * milli(setup.rules.material_weight);
            }
        }
    }
    out
}

/// What `regions` send their owner `o` in a year, share of its GDP ([`colony_income`] over it):
/// the value of the account.
pub fn colony_value(cat: &Catalogue, world: &GameWorld, o: usize, regions: &[u32]) -> Fixed {
    let gdp_o = gdp(world, o);
    if gdp_o <= Fixed::ZERO {
        return Fixed::ZERO;
    }
    colony_income(cat, world, o, regions) / gdp_o
}

/// What `regions` send their owner `o` in a year, in money: their value added times the colonial
/// tribute of its laws (the account's value, and FN20's in a colonial war).
pub fn colony_income(cat: &Catalogue, world: &GameWorld, o: usize, regions: &[u32]) -> Fixed {
    let Some(m) = world.econ.markets.get(o) else {
        return Fixed::ZERO;
    };
    value_added_year(cat, world, regions) * m.laws.effects[1].colonial_tribute
}

/// What the plants of `regions` add in a year, at base prices.
pub fn value_added_year(cat: &Catalogue, world: &GameWorld, regions: &[u32]) -> Fixed {
    let mut va = Fixed::ZERO;
    for &ri in regions {
        let Some(r) = world.econ.regions.get(ri as usize) else {
            continue;
        };
        for p in &r.plants {
            if p.levels <= 0 {
                continue;
            }
            va += crate::econ::monthly::base_value_added(cat, p.kind as usize, p.method as usize)
                * p.levels
                * p.staffing
                * 52;
        }
    }
    va
}

/// FN20b (`Switches::colonial_value`): what a colony is worth to its owner a year, term by term,
/// in money.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColonyTerms {
    /// [`colony_income`]: the value added times the colonial tribute.
    pub tribute: Fixed,
    /// The captive market: what the colony's people spend × `trade_share` (bought from the
    /// metropole) × the profit margin of the metropole's plants (profit over value added).
    pub trade: Fixed,
    /// The income of the colony's capitalists and landowners: where the profit of its plants
    /// and land goes, the companies and the settlers who own them.
    pub capital: Fixed,
    /// The income of the colony's other people of the metropole's main culture: the settlers.
    pub settlers: Fixed,
}

impl ColonyTerms {
    pub fn total(&self) -> Fixed {
        self.tribute + self.trade + self.capital + self.settlers
    }
}

/// [`ColonyTerms`] of `regions` for their owner `o`. `trade_share` per mille; `table` the
/// communities (no settlers without them).
pub fn colony_terms(
    cat: &Catalogue,
    world: &GameWorld,
    o: usize,
    regions: &[u32],
    trade_share: u32,
    table: Option<&crate::demography::communities::CommunityTable>,
) -> ColonyTerms {
    use crate::econ::prof;
    let set: BTreeSet<u32> = regions.iter().copied().collect();
    let week = Fixed::from_int(52);
    // The metropole's margin: its plants' profit over their value added, out of the colony.
    let (mut profit, mut va) = (Fixed::ZERO, Fixed::ZERO);
    for (ri, r) in world.econ.regions.iter().enumerate() {
        if usize::from(r.market) != o || r.colony || set.contains(&(ri as u32)) {
            continue;
        }
        for p in r.plants.iter().filter(|p| p.levels > 0) {
            profit += p.profit;
            va += crate::econ::monthly::base_value_added(cat, p.kind as usize, p.method as usize)
                * p.levels
                * p.staffing;
        }
    }
    let margin = if va.is_positive() {
        (profit / va).clamp(Fixed::ZERO, Fixed::ONE)
    } else {
        Fixed::ZERO
    };
    let main = table.and_then(|t| {
        crate::influence::main_cultures(world, t)
            .get(o)
            .copied()
            .flatten()
            .map(|c| (t, c))
    });
    let (mut spend, mut capital, mut settlers) = (Fixed::ZERO, Fixed::ZERO, Fixed::ZERO);
    for &ri in regions {
        let Some(r) = world.econ.regions.get(ri as usize) else {
            continue;
        };
        for (k, p) in r.pops.iter().enumerate() {
            // `Pop::income` is the whole pop's.
            let income = p.income;
            spend += income;
            if k == prof::CAPITALIST || k == prof::LANDOWNER {
                capital += income;
            }
        }
        let Some((t, culture)) = main else {
            continue;
        };
        let Some(rows) = world.demography.communities.get(ri as usize) else {
            continue;
        };
        for (i, id) in rows.ids.iter().enumerate() {
            // The "other minorities" row is no culture of its own: left out.
            if *id == crate::demography::communities::OTHERS || t.culture(*id) != culture {
                continue;
            }
            for (k, &n) in rows.people[i].iter().enumerate() {
                if k == prof::CAPITALIST || k == prof::LANDOWNER || n <= 0 {
                    continue;
                }
                let pop = &r.pops[k];
                if pop.size > 0 {
                    settlers += pop.income.mul_ratio(n.min(pop.size), pop.size);
                }
            }
        }
    }
    ColonyTerms {
        tribute: colony_income(cat, world, o, regions),
        trade: spend * week * Fixed::from_ratio(i64::from(trade_share), 1000) * margin,
        capital: capital * week,
        settlers: settlers * week,
    }
}

/// With `account_full_value` (`IndependenceSetup::full_value`), the terms of `unit`'s value to
/// its owner, in money a year ([`colony_terms`]); the account divides their total by the owner's
/// GDP. `None` with the switch off: the value is the tribute alone ([`colony_value`]).
pub fn value_terms(
    setup: &IndependenceSetup,
    world: &GameWorld,
    unit: &Unit,
) -> Option<ColonyTerms> {
    let (share, table) = setup.full_value.as_ref()?;
    let terms = colony_terms(
        &setup.cat,
        world,
        usize::from(unit.owner),
        &unit.regions,
        *share,
        table.as_deref(),
    );
    // A subject country pays no colonial tribute, and its owners of land and plants are its own.
    Some(match country_of(world, unit) {
        Some(_) => ColonyTerms {
            tribute: Fixed::ZERO,
            capital: Fixed::ZERO,
            ..terms
        },
        None => terms,
    })
}

/// With `account_by_people` (`IndependenceSetup::by_people`), `unit`'s share of the world's
/// colonial people, which weighs the international cost of holding it. `None` with the switch
/// off: the cost is not weighed.
pub fn world_colonial_part(
    setup: &IndependenceSetup,
    world: &GameWorld,
    unit: &Unit,
) -> Option<Fixed> {
    if !setup.by_people {
        return None;
    }
    let unit_people: i64 = unit
        .regions
        .iter()
        .map(|&ri| world.econ.regions[ri as usize].population())
        .sum();
    let all: i64 = world
        .econ
        .regions
        .iter()
        .filter(|x| x.colony)
        .map(|x| x.population())
        .sum::<i64>()
        // What a colony weighs does not change with the subjects: only a subject counts them.
        + country_of(world, unit).map_or(0, |_| setup.subject_people(world, None));
    Some(if all > 0 {
        Fixed::from_ratio(unit_people.min(all), all)
    } else {
        Fixed::ZERO
    })
}

/// How tired of war country `c` is in `year`, per mille: what its war support lacked on the day of
/// the peace, falling in a line to nothing over `tired_years`; the largest of its wars, those
/// against who broke away from it apart. The support already counts the dead and the years.
pub fn tiredness(rules: &IndependenceRules, world: &GameWorld, c: u16, year: i32) -> i64 {
    let years = i64::from(rules.tired_years);
    let wars = world.war_memory.peaces_of(c);
    wars.filter(|p| !broke_away(world, c, p.against))
        .map(|p| {
            let left = (years - i64::from(year - p.until.year)).clamp(0, years);
            i64::from((1000 - p.support).clamp(0, 1000)) * left / years.max(1)
        })
        .max()
        .unwrap_or(0)
}

/// `Switches::holding_costs_troops`: what the men to hold `unit` cost its owner a year, share of
/// its GDP, weighed by how tired of war it is ([`tiredness`]). The men are those a hostile people
/// asks (O3), in proportion to how near the revolt it is; each costs what the owner's soldier
/// does (its military ceiling over its land men, as `war::colonial::cost_account`), and never less
/// than what one of its people produces: a metropole without an army does not hold for nothing.
/// Zero with no one in the street, with no war left behind, or with the switch off.
pub fn troops(setup: &IndependenceSetup, world: &GameWorld, unit: &Unit, year: i32) -> Fixed {
    let Some(hold) = &setup.hold else {
        return Fixed::ZERO;
    };
    let o = usize::from(unit.owner);
    let tired = tiredness(&setup.rules, world, unit.owner, year);
    let gdp_o = gdp(world, o);
    if tired <= 0 || unit.mobilized == 0 || gdp_o <= Fixed::ZERO {
        return Fixed::ZERO;
    }
    let Some(m) = world.econ.markets.get(o) else {
        return Fixed::ZERO;
    };
    let regions = &world.econ.regions;
    let people: i64 = (unit.regions.iter())
        .map(|&ri| regions[ri as usize].population())
        .sum();
    let home: i64 = (regions.iter())
        .filter(|r| usize::from(r.market) == o && !r.colony)
        .map(|r| r.population())
        .sum();
    let mark = i64::from(setup.rules.revolt.max(1));
    let street = i64::from(unit.mobilized).min(mark);
    let men = (i128::from(people) * i128::from(hold.hostile) * i128::from(street)
        / i128::from(1000 * mark)) as i64;
    let army = crate::war::crisis::land_men(&hold.military, &world.war, o);
    let spent = crate::econ::public::military_room(m, &setup.cat) * 52;
    let paid = if army > 0 {
        spent.mul_ratio(men, army)
    } else {
        Fixed::ZERO
    };
    let made = gdp_o.mul_ratio(men, home.max(1));
    paid.max(made).mul_ratio(tired, 1000) / gdp_o
}

/// The account of holding `unit`: value against legitimacy, international and material cost
/// (`material`, from [`material`]), with the goodwill each anticolonial country withdraws this
/// year (country, share of its GDP). [`troops`] is apart: the yearly step adds it.
pub fn account(
    setup: &IndependenceSetup,
    world: &GameWorld,
    unit: &Unit,
    stance: &[u16],
    material: Fixed,
) -> (Account, Vec<(u16, Fixed)>) {
    let r = &setup.rules;
    let o = usize::from(unit.owner);
    let gdp_o = gdp(world, o);
    if gdp_o <= Fixed::ZERO {
        return (Account::default(), Vec::new());
    }
    let value = match value_terms(setup, world, unit) {
        Some(terms) => terms.total() / gdp_o,
        None if country_of(world, unit).is_some() => Fixed::ZERO,
        None => colony_value(&setup.cat, world, o, &unit.regions),
    };
    // The unit's part of the country's colonial mobilization, at the politics' loss of 3 per
    // mille of legitimacy per mille mobilized.
    let colonial: i64 = world
        .econ
        .regions
        .iter()
        .filter(|x| x.colony && usize::from(x.market) == o)
        .map(|x| x.population())
        .sum::<i64>()
        + country_of(world, unit).map_or(0, |_| setup.subject_people(world, Some(o)));
    let unit_people: i64 = unit
        .regions
        .iter()
        .map(|&ri| world.econ.regions[ri as usize].population())
        .sum();
    let mob = Fixed::from_ratio(i64::from(unit.mobilized), 1000);
    let share = if colonial > 0 {
        Fixed::from_ratio(unit_people, colonial)
    } else {
        Fixed::ZERO
    };
    let legitimacy = mob * share * 3 * milli(r.legitimacy_price);
    let world_part = world_colonial_part(setup, world, unit);
    let mut withdrawn = Vec::new();
    let mut international = Fixed::ZERO;
    if unit.movement.support > 0 {
        for (x, &s) in stance.iter().enumerate() {
            if s == 0 || x == o {
                continue;
            }
            let loss = (milli(r.reputation_rate) * Fixed::from_ratio(i64::from(s), 1000) * mob)
                .min(milli(r.reputation_cap));
            if loss <= Fixed::ZERO {
                continue;
            }
            let mut cost = loss * gdp(world, x) / gdp_o;
            if let Some(part) = world_part {
                cost *= part;
            }
            international += cost;
            withdrawn.push((x as u16, loss, cost));
        }
    }
    let mut top: Vec<(u16, Fixed)> = withdrawn.iter().map(|(x, _, c)| (*x, *c)).collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    top.truncate(5);
    (
        Account {
            value,
            legitimacy,
            international,
            material,
            troops: Fixed::ZERO,
            top,
        },
        withdrawn.into_iter().map(|(x, l, _)| (x, l)).collect(),
    )
}

/// The answer of a metropole without a player: refuse while the colony is worth more than it
/// costs; else the cheapest step that removes the cause (self-rule while it is not in force),
/// then a dominion, and independence when the cost is more than twice the value.
pub fn answer(acc: &Account, self_rule_in_force: bool) -> Answer {
    let cost = acc.cost();
    if cost <= acc.value {
        Answer::Refused
    } else if !self_rule_in_force {
        Answer::SelfRule
    } else if cost <= acc.value * 2 {
        Answer::Dominion
    } else {
        Answer::Independence
    }
}

pub struct IndependenceSystem {
    pub setup: Arc<IndependenceSetup>,
}

#[derive(Default)]
pub struct Changes {
    state: Option<IndependenceState>,
    /// Laws to ask for: (country, law).
    laws: Vec<(u16, u16)>,
    /// I2: self-rule granted this day, (owner, bond).
    grants: Vec<(u16, crate::scenario::SubjectKind)>,
    ops: Vec<Operation>,
    settlements: Vec<crate::treaty_exec::Settlement>,
    /// Goodwill acts: ((holder, country), value).
    goodwill: Vec<((u16, u16), Fixed)>,
    /// The lines by community of the year (switch `community_support`).
    community: Option<CommunityState>,
    /// Subject countries let go: (overlord, country, whether by agreement). By agreement the old
    /// overlord recognises it as sovereign; without one it does not.
    freed: Vec<(u16, u16, bool)>,
    /// Colonies let go as dominions, by tag (`Switches::subjects_break_away`): the secession makes
    /// every new subject a protectorate, which would ask to leave again.
    dominions: Vec<String>,
}

impl IndependenceSystem {
    fn tag(world: &GameWorld, c: usize) -> String {
        world
            .countries
            .iter()
            .nth(c)
            .map_or_else(String::new, |(_, x)| x.tag.clone())
    }

    fn states_of(&self, world: &GameWorld, u: &Unit) -> Vec<String> {
        let ids: BTreeMap<u16, &String> = self
            .setup
            .borders
            .state_ids
            .iter()
            .map(|(k, v)| (*v, k))
            .collect();
        u.regions
            .iter()
            .filter_map(|&ri| {
                ids.get(&world.econ.regions[ri as usize].state)
                    .map(|s| (*s).clone())
            })
            .collect()
    }

    /// Carry out an answer.
    #[allow(clippy::too_many_arguments)]
    fn act(
        &self,
        world: &GameWorld,
        date: Date,
        trusteeship: Option<u16>,
        u: &mut Unit,
        a: Answer,
        out: &mut Changes,
        history: &mut Vec<Record>,
        gone: &mut BTreeSet<String>,
    ) {
        match a {
            // I2: self-rule for the owner's units of this unit's bond, not the law of every
            // colony; the movement reads the grant.
            Answer::SelfRule => match self.setup.bond_in(world, &u.key) {
                Some(k) => out.grants.push((u.owner, k)),
                None => {
                    if let Some(l) = trusteeship {
                        out.laws.push((u.owner, l));
                    }
                }
            },
            Answer::Dominion | Answer::Independence => {
                let how = if a == Answer::Dominion {
                    How::Dominion
                } else {
                    How::Agreement
                };
                self.release(world, u, how, out);
                history.push(Record {
                    date,
                    unit: u.key.clone(),
                    owner: u.owner,
                    how,
                });
                gone.insert(u.key.clone());
            }
            Answer::Refused | Answer::Pending => {}
        }
        if let Some(d) = &mut u.demand {
            d.answer = a;
        }
    }

    /// Carry out an answer that lets the unit go.
    fn release(&self, world: &GameWorld, u: &Unit, how: How, out: &mut Changes) {
        if let Some(c) = country_of(world, u) {
            // A subject is a country already: the bond ends, or changes its grade. Its debts, its
            // army, its currency and its other treaties are its own and stay.
            out.ops.push(match how {
                How::Dominion => Operation::Grade {
                    tag: u.key.clone(),
                    kind: SubjectKind::Dominion,
                },
                How::Agreement | How::Revolt => Operation::Status {
                    tag: u.key.clone(),
                    overlord: None,
                },
            });
            if how != How::Dominion {
                out.freed.push((u.owner, c as u16, how == How::Agreement));
            }
            return;
        }
        let owner = Self::tag(world, usize::from(u.owner));
        // A revolt in a colonial war (G6): the movement proclaims only where the garrison does
        // not hold (`war::colonial::partition`).
        let split;
        let u = match (&self.setup.partition, how) {
            (Some((garrison, coastal, port_held)), How::Revolt) => {
                let (_, released) = crate::war::colonial::partition(
                    world, &u.regions, coastal, *garrison, *port_held,
                );
                split = Unit {
                    regions: released,
                    ..u.clone()
                };
                &split
            }
            _ => u,
        };
        let states = self.states_of(world, u);
        if states.is_empty() {
            return;
        }
        match how {
            How::Revolt => out.ops.push(Operation::Secede {
                from: owner,
                states,
                tag: u.key.clone(),
                overlord: None,
                // Without an agreement nobody signs: the metropole does not recognise it.
                signatories: Vec::new(),
                terms: Terms::default(),
            }),
            How::Agreement | How::Dominion => {
                let dominion = how == How::Dominion;
                if dominion && self.setup.subjects {
                    out.dominions.push(u.key.clone());
                }
                // The metropole gives and, for a dominion, receives the bond; the new country is
                // side B (the settlement does not list it as a signatory of its own creation).
                let proposal = Proposal {
                    side_a: vec![owner.clone()],
                    side_b: vec![u.key.clone()],
                    clauses: vec![Clause {
                        kind: ClauseKind::ReleaseCountry {
                            states: states.clone(),
                            tag: u.key.clone(),
                            bundle: dominion.then(|| "dominion".to_owned()),
                        },
                        giver: Side::Senior,
                        receiver: Side::Senior,
                        until: None,
                        note: None,
                    }],
                    term_years: None,
                    notice_years: 0,
                };
                let settled = self.setup.clauses.as_deref().and_then(|cat| {
                    crate::treaty_exec::settle(cat, &proposal, &format!("independence_{}", u.key))
                        .ok()
                });
                match settled {
                    Some(s) => out.settlements.push(s),
                    None => out.ops.push(Operation::Secede {
                        from: owner.clone(),
                        states,
                        tag: u.key.clone(),
                        overlord: dominion.then(|| owner.clone()),
                        signatories: vec![owner, u.key.clone()],
                        terms: Terms::default(),
                    }),
                }
            }
        }
    }
}

impl System<GameWorld> for IndependenceSystem {
    type Changes = Changes;

    fn name(&self) -> &'static str {
        "independence"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Daily
    }

    fn access(&self) -> Access {
        let access = if self.setup.subjects {
            Access::new().write(crate::treaty_system::TREATIES)
        } else {
            Access::new()
        };
        let access = access
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .write(crate::polity::POLITY)
            .read(crate::influence::INFLUENCE)
            .write(crate::influence::INFLUENCE)
            .read(crate::borders::op::BORDERS)
            .write(crate::borders::op::BORDERS)
            .read(INDEPENDENCE)
            .write(INDEPENDENCE);
        if self.setup.wake.is_some() {
            access.read(crate::war::state::WAR)
        } else {
            access
        }
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Changes {
        let s = &self.setup;
        let mut out = Changes::default();
        if !s.rules.enabled || world.econ.regions.is_empty() || world.politics.laws.is_empty() {
            return out;
        }
        let date = ctx.date;
        let state = &world.independence;
        // Answers by command, any day; the rest on January 2nd. Every other day ends here.
        let yearly = date.month == 1 && date.day == 2;
        // `colony_pace`: once a week, a refused unit past the mark of the revolt breaks away.
        let due = |u: &Unit| {
            u.mobilized >= s.rules.revolt
                && (u.demand.as_ref()).is_some_and(|d| d.answer == Answer::Refused)
        };
        let weekly = s.one_a_week && date.weekday() == Weekday::Wednesday;
        if state.answers.is_empty() && !yearly && !(weekly && state.units.iter().any(due)) {
            return out;
        }
        let player = world
            .player
            .and_then(|id| world.countries.iter().position(|(i, _)| i == id));
        let p = &*s.politics;
        let trusteeship = s.trusteeship;
        // Self-rule holds for a unit when its owner's law says so (every colony) or, with I2,
        // the owner granted it to the unit's bond.
        let self_rule = |c: usize, key: &str| {
            trusteeship.is_some_and(|l| world.politics.laws[c].contains(&Some(l)))
                || s.granted(world, c as u16, key)
        };
        // I2: the colonial laws a unit lives under, the owner's with self-rule in place of its
        // law of the same group where granted to the unit's bond.
        let laws_of = |o: usize, key: &str| -> Vec<Option<u16>> {
            let mut laws = world.politics.laws[o].clone();
            if let Some(l) = trusteeship
                && s.granted(world, o as u16, key)
                && let Some(g) = p.laws.get(usize::from(l)).map(|x| usize::from(x.group))
                && g < laws.len()
            {
                laws[g] = Some(l);
            }
            laws
        };
        let mut units = if yearly {
            units_of(s, world, &state.units)
        } else {
            // A subject may have left its overlord another way since January.
            let bound = |u: &&Unit| {
                country_of(world, u)
                    .is_none_or(|c| s.borders.overlord_of(world, c) == Some(usize::from(u.owner)))
            };
            state.units.iter().filter(bound).cloned().collect()
        };
        let mut history = state.history.clone();
        let stance = stances(&s.rules, world);
        let mut gone = BTreeSet::new();
        for (key, a) in &state.answers {
            if let Some(u) = units.iter_mut().find(|u| u.key == *key)
                && u.demand
                    .as_ref()
                    .is_some_and(|d| d.answer == Answer::Pending)
                && *a != Answer::Pending
            {
                self.act(
                    world,
                    date,
                    trusteeship,
                    u,
                    *a,
                    &mut out,
                    &mut history,
                    &mut gone,
                );
            }
        }
        let mut community_out = CommunityState::default();
        if yearly {
            let kind_ix = s.borders.independence;
            let services = s.services;
            let facts = measure::facts(&s.cat, services, &[], false, world);
            let mut materials: BTreeMap<u16, Fixed> = BTreeMap::new();
            // The support by community: the main culture of every metropole, once a year.
            let cultures = s
                .community
                .as_ref()
                .map(|cs| crate::influence::main_cultures(world, &cs.table))
                .unwrap_or_default();
            // Before the demography's first month the rows by community are not built yet: the
            // 1925 rows, as the demography builds them (`CommunityTable::initial_rows`).
            let initial: Option<Vec<crate::demography::communities::RegionRows>> = s
                .community
                .as_ref()
                .filter(|_| world.demography.communities.len() != world.econ.regions.len())
                .map(|cs| {
                    cs.table.initial_rows(&world.econ.regions, |id| {
                        cs.table
                            .catalogue
                            .states
                            .get(usize::from(id).wrapping_sub(1))
                            .map(|m| m.state.clone())
                    })
                });
            let wake = &s.rules.wake;
            let exits = s.wake.as_ref().map(|w| {
                let year = date.year;
                exits_by_theatre(s, &w.theatres, world, &units, year, wake.example_years)
            });
            for u in units.iter_mut() {
                if gone.contains(&u.key) {
                    continue;
                }
                let woken = match (&s.wake, &exits, kind_ix) {
                    (Some(w), Some(exits), Some(k)) => {
                        // The unit's own memory falls by the movement's half-life.
                        let half = 1000 * u32::from(p.movements[k].persistence.max(1));
                        let fall = (u32::from(u.seized) * 693).div_ceil(half) as u16;
                        u.seized = (u.seized - fall.min(u.seized)).max(under_enemy(world, u));
                        push_of(wake, w, world, u, exits).support(wake)
                    }
                    _ => 0,
                };
                let o = usize::from(u.owner);
                let Some(k) = kind_ix else { break };
                let kind = &p.movements[k];
                let mut f = Facts::default();
                for &ri in &u.regions {
                    f.add_region(&s.cat, services, &world.econ.regions[ri as usize]);
                }
                if let Some(of) = facts.get(o) {
                    f.tax_burden = of[1].tax_burden;
                    f.import_share = of[1].import_share;
                    f.fiscal_stress = of[1].fiscal_stress;
                    f.gdp_growth = of[1].gdp_growth;
                    f.immigrant_share = of[1].immigrant_share;
                }
                let mut effects = p.effects(&laws_of(o, &u.key), Scope::Colonies);
                // A dominion governs itself in full: past any bound of the cause, which literacy
                // lifts to 900 at most.
                let dominion = country_of(world, u)
                    .and_then(|c| s.borders.subject_of(world, c))
                    .is_some_and(|b| b.kind == SubjectKind::Dominion);
                if dominion
                    && let Some(e) = crate::politics::effect_index("colonial_self_rule")
                        .and_then(|e| effects.get_mut(e))
                {
                    *e = 1000;
                }
                let legitimacy =
                    i32::from(world.politics.legitimacy.get(o).copied().unwrap_or(1000));
                u.mobilized = match &s.community {
                    Some(cs) => {
                        let (m, lines) = self.by_community(
                            cs,
                            world,
                            u,
                            facts.get(o),
                            &effects,
                            legitimacy,
                            cultures.get(o).copied().flatten(),
                            world.community_support.units.get(&u.key),
                            &world
                                .community_support
                                .grants
                                .iter()
                                .filter(|(k, _)| *k == u.key)
                                .map(|(_, id)| *id)
                                .collect(),
                            initial.as_deref(),
                            woken,
                        );
                        community_out.units.insert(u.key.clone(), lines);
                        m
                    }
                    None => advance(
                        kind,
                        &mut u.movement,
                        &f,
                        &recruits(kind),
                        &effects,
                        legitimacy,
                        s.self_rule,
                        woken,
                    ),
                };
                let m = *materials
                    .entry(u.owner)
                    .or_insert_with(|| material(s, world, o, &stance, date.year));
                let (mut acc, withdrawn) = account(s, world, u, &stance, m);
                acc.troops = troops(s, world, u, date.year);
                for (x, loss) in withdrawn {
                    out.goodwill.push(((u.owner, x), -loss));
                }
                if due(u) {
                    if s.one_a_week {
                        continue;
                    }
                    self.release(world, u, How::Revolt, &mut out);
                    history.push(Record {
                        date,
                        unit: u.key.clone(),
                        owner: u.owner,
                        how: How::Revolt,
                    });
                    gone.insert(u.key.clone());
                    continue;
                }
                let pending_late = u.demand.as_ref().is_some_and(|d| {
                    d.answer == Answer::Pending
                        && (date.year - d.since.year) * 12 + i32::from(date.month)
                            - i32::from(d.since.month)
                            >= i32::from(s.rules.answer_months)
                });
                if pending_late {
                    if let Some(d) = &mut u.demand {
                        d.answer = Answer::Refused;
                    }
                    continue;
                }
                if u.mobilized < s.rules.demand {
                    continue;
                }
                if player == Some(o) {
                    if !u
                        .demand
                        .as_ref()
                        .is_some_and(|d| d.answer == Answer::Pending)
                    {
                        u.demand = Some(Demand {
                            since: date,
                            answer: Answer::Pending,
                            account: acc,
                        });
                    }
                    continue;
                }
                let a = answer(&acc, self_rule(o, &u.key));
                // CM3: refusing, the metropole grants the status to the community with the most
                // supporters when it is a minority of the unit (Malaya, 1952).
                if a == Answer::Refused
                    && let Some(cs) = &s.community
                {
                    let rows = unit_rows(world, u);
                    let people = |id: CommunityId| -> i64 {
                        rows.get(&id)
                            .map_or(0, |v| v.iter().map(|(_, p)| p.iter().sum::<i64>()).sum())
                    };
                    let all: i64 = rows.keys().map(|id| people(*id)).sum();
                    let pick = community_out.units.get(&u.key).and_then(|lines| {
                        lines
                            .iter()
                            .filter(|l| {
                                !l.citizen
                                    && usize::from(l.id) < cs.table.catalogue.communities.len()
                            })
                            .max_by_key(|l| {
                                (i128::from(people(l.id)) * i128::from(l.support), l.id)
                            })
                            .filter(|l| {
                                l.support > 0
                                    && people(l.id) * 1000
                                        < all * i64::from(s.rules.community.grant_max_share)
                            })
                            .map(|l| l.id)
                    });
                    if let Some(id) = pick {
                        community_out.grant(&u.key, id, s.rules.community.rival_on_status);
                    }
                }
                u.demand = Some(Demand {
                    since: date,
                    answer: a,
                    account: acc,
                });
                self.act(
                    world,
                    date,
                    trusteeship,
                    u,
                    a,
                    &mut out,
                    &mut history,
                    &mut gone,
                );
            }
        }
        if weekly {
            // The most mobilized of each metropole; the others follow, one a week.
            let mut next: BTreeMap<u16, usize> = BTreeMap::new();
            for (i, u) in units.iter().enumerate() {
                if gone.contains(&u.key) || !due(u) {
                    continue;
                }
                let best = next.entry(u.owner).or_insert(i);
                if u.mobilized > units[*best].mobilized {
                    *best = i;
                }
            }
            for i in next.into_values() {
                let u = &units[i];
                self.release(world, u, How::Revolt, &mut out);
                history.push(Record {
                    date,
                    unit: u.key.clone(),
                    owner: u.owner,
                    how: How::Revolt,
                });
                gone.insert(u.key.clone());
            }
        }
        units.retain(|u| !gone.contains(&u.key));
        if yearly && s.community.is_some() {
            community_out
                .units
                .retain(|k, _| units.iter().any(|u| u.key == *k));
            out.community = Some(community_out);
        }
        out.state = Some(IndependenceState {
            units,
            history,
            answers: Vec::new(),
        });
        out
    }

    fn apply(&self, ctx: &TickCtx, changes: Changes, world: &mut GameWorld) {
        if let Some(st) = changes.state {
            world.independence = st;
        }
        if let Some(c) = changes.community {
            world.community_support = c;
        }
        for (c, l) in changes.laws {
            world.politics.request(c, l);
        }
        for g in changes.grants {
            if !world.self_rule_grants.contains(&g) {
                world.self_rule_grants.push(g);
            }
        }
        world.borders.pending.extend(changes.ops);
        for (overlord, country, agreed) in changes.freed {
            if agreed {
                world.treaties.recognition.grant(overlord, country);
            } else {
                world.treaties.recognition.withhold(overlord, country);
            }
        }
        for s in &changes.settlements {
            let Some(cat) = self.setup.clauses.as_deref() else {
                break;
            };
            crate::treaty_exec::queue_or_refuse(world, cat, s, ctx.date);
        }
        // After the secessions they name.
        for tag in changes.dominions {
            world.borders.pending.push(Operation::Grade {
                tag,
                kind: SubjectKind::Dominion,
            });
        }
        for (key, v) in changes.goodwill {
            world.influence.goodwill.entry(key).or_default().add(v);
        }
    }
}

/// I1: the bound `t` of the self-rule condition lifted by `literacy` (per mille) at `per_literacy`
/// per mille of literacy.
fn lifted(t: i32, literacy: i32, per_literacy: u32) -> i32 {
    t + (i64::from(literacy) * i64::from(per_literacy) / 1000) as i32
}

/// I1 (`Switches::self_rule_literacy`): the self-rule condition of a unit's cause, as the yearly
/// system measures it on the unit's people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelfRuleBound {
    /// The cause's bound (per mille of the effect), the unit's literacy among the movement's
    /// professions (per mille), and the bound it lifts to.
    pub base: i32,
    pub literacy: i32,
    pub bound: i32,
    /// Per mille of literacy that lifts the bound by a per mille.
    pub per_literacy: u32,
}

/// [`SelfRuleBound`] of unit `key`; `None` with the switch off, without the unit or without a
/// self-rule condition in the cause.
pub fn self_rule_bound(
    s: &IndependenceSetup,
    world: &GameWorld,
    key: &str,
) -> Option<SelfRuleBound> {
    let SelfRule {
        effect,
        per_literacy: per,
        ..
    } = s.self_rule?;
    let u = world.independence.units.iter().find(|u| u.key == key)?;
    let kind = s.politics.movements.get(s.borders.independence?)?;
    let base = kind.cause.iter().find_map(|&(m, b)| match (m, b) {
        (Measure::Effect(e), crate::politics::Bound::AtMost(t)) if e == effect => Some(t),
        _ => None,
    })?;
    let mut f = Facts::default();
    for &ri in &u.regions {
        f.add_region(&s.cat, s.services, world.econ.regions.get(ri as usize)?);
    }
    let literacy = f.indicator(measure::LITERACY, &recruits(kind)).unwrap_or(0);
    Some(SelfRuleBound {
        base,
        literacy,
        bound: lifted(base, literacy, per),
        per_literacy: per,
    })
}

/// The Fluent key of the condition holding a movement back (`MovementState::weakest`):
/// `indicator-<key>` or `law-effect-<key>`.
pub fn weakest_key(kind: &crate::politics::MovementKind, weakest: u8) -> Option<String> {
    let (m, _) = kind.cause.get(usize::from(weakest))?;
    Some(match m {
        Measure::Indicator(i) => format!(
            "indicator-{}",
            crate::politics::INDICATORS.get(usize::from(*i))?.key
        ),
        Measure::Effect(e) => format!(
            "law-effect-{}",
            crate::politics::EFFECTS.get(usize::from(*e))?.key
        ),
    })
}

/// A demand as the player's screen shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandView {
    /// The candidate's tag (`country-<tag>`).
    pub unit: String,
    /// The unit's states (`state-<key>`).
    pub states: Vec<String>,
    /// Mobilization and the two marks, per mille.
    pub mobilized: u16,
    pub demand_mark: u16,
    pub revolt_mark: u16,
    pub since: Date,
    /// Last day to answer; after it, silence counts as a refusal.
    pub deadline: Date,
    pub answer: Answer,
    /// The account when the demand was made.
    pub account: Account,
    /// `indicator-<key>` or `law-effect-<key>`: what holds the movement back.
    pub weakest: Option<String>,
    /// With the colonial war (G6): a revolt now would split the unit into the states the
    /// current garrison holds and those the movement proclaims (`state-<key>`).
    pub held: Option<(Vec<String>, Vec<String>)>,
    /// The port the metropole keeps whatever its garrison (`war::colonial::first_port`).
    pub port: Option<String>,
}

fn add_months(d: Date, months: u8) -> Date {
    let m0 = i32::from(d.month) - 1 + i32::from(months);
    Date::new(
        d.year + m0.div_euclid(12),
        (m0.rem_euclid(12) + 1) as u8,
        d.day.min(28),
    )
}

/// The pending demands to `owner`, for the screen.
pub fn demands_of(setup: &IndependenceSetup, world: &GameWorld, owner: u16) -> Vec<DemandView> {
    let ids: BTreeMap<u16, &String> = setup
        .borders
        .state_ids
        .iter()
        .map(|(k, v)| (*v, k))
        .collect();
    let kind = setup
        .borders
        .independence
        .and_then(|k| setup.politics.movements.get(k));
    world
        .independence
        .units
        .iter()
        .filter(|u| u.owner == owner)
        .filter_map(|u| {
            let d = u.demand.as_ref().filter(|d| d.answer == Answer::Pending)?;
            Some(DemandView {
                unit: u.key.clone(),
                states: u
                    .regions
                    .iter()
                    .filter_map(|&ri| {
                        ids.get(&world.econ.regions[ri as usize].state)
                            .map(|s| (*s).clone())
                    })
                    .collect(),
                mobilized: u.mobilized,
                demand_mark: setup.rules.demand,
                revolt_mark: setup.rules.revolt,
                since: d.since,
                deadline: add_months(d.since, setup.rules.answer_months),
                answer: d.answer,
                account: d.account.clone(),
                weakest: kind.and_then(|k| weakest_key(k, u.movement.weakest)),
                held: setup
                    .partition
                    .as_ref()
                    .filter(|_| country_of(world, u).is_none())
                    .map(|(garrison, coastal, port_held)| {
                        let (kept, released) = crate::war::colonial::partition(
                            world, &u.regions, coastal, *garrison, *port_held,
                        );
                        let names = |rs: Vec<u32>| -> Vec<String> {
                            rs.iter()
                                .filter_map(|&ri| {
                                    ids.get(&world.econ.regions[ri as usize].state)
                                        .map(|s| (*s).clone())
                                })
                                .collect()
                        };
                        (names(kept), names(released))
                    }),
                port: setup
                    .partition
                    .as_ref()
                    .filter(|_| country_of(world, u).is_none())
                    .and_then(|(_, coastal, _)| {
                        crate::war::colonial::first_port(world, &u.regions, coastal).and_then(
                            |ri| {
                                ids.get(&world.econ.regions[ri as usize].state)
                                    .map(|s| (*s).clone())
                            },
                        )
                    }),
            })
        })
        .collect()
}

/// What an answer changes, a year after it, each a share of the metropole's GDP a year: the
/// account as it would stand, and for a refusal how near the revolt is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effects {
    pub after: Account,
    /// For a refusal: (mobilization, mark of the revolt), per mille.
    pub revolt: Option<(u16, u16)>,
}

/// The price of each answer to `unit`'s demand, computed by the simulation for the screen:
/// - self-rule: the cause stops holding (the law raises self-rule past the cause's bound), the
///   colony stays, and the costs stay this year (the movement only decays);
/// - dominion and independence: the colony leaves, with its value and every cost of holding it;
/// - refusal: the account as it is, and the revolt's distance.
pub fn answer_effects(
    setup: &IndependenceSetup,
    world: &GameWorld,
    unit: &str,
    answer: Answer,
) -> Option<Effects> {
    let u = world.independence.units.iter().find(|u| u.key == unit)?;
    let acc = u
        .demand
        .as_ref()
        .map(|d| d.account.clone())
        .unwrap_or_default();
    Some(match answer {
        Answer::Dominion | Answer::Independence => Effects {
            after: Account {
                material: acc.material,
                ..Default::default()
            },
            revolt: None,
        },
        Answer::SelfRule => Effects {
            after: acc,
            revolt: None,
        },
        Answer::Refused | Answer::Pending => Effects {
            after: acc,
            revolt: Some((u.mobilized, setup.rules.revolt)),
        },
    })
}

// ---------------------------------------------------------------------------------------------
// Support for the movement by community (switch `community_support`; docs/borders.pt-BR.md,
// section 12, CM1 to CM5)
// ---------------------------------------------------------------------------------------------

use crate::communities::CommunityId;

/// Design values of the support by community (`independence.ron`, `community`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunityRules {
    /// How near two communities are for the movement's organization to reach from one to the
    /// other, per mille: same culture family or same religion (`near`), the rest (`far`); the
    /// same community is 1000.
    pub near: u16,
    pub far: u16,
    /// The reach where the movement has no organization near, per mille of its own pace.
    pub reach_floor: u16,
    /// Per mille of the gap between support and organization the organization closes in a year.
    pub org_follow: u16,
    /// The movement's organization in 1925 where the scenario marks `Organization` for the
    /// community in the owner's colonies (CM2, revised by the measure), per mille.
    pub org_seed: u16,
    /// The loyal organization a grant of the citizen's status builds in the community (CM4), per
    /// mille.
    pub rival_on_status: u16,
    /// A metropole without a player that refuses a demand grants the status to the community
    /// with the most supporters when it is a minority of the unit, below this share (per mille).
    pub grant_max_share: u16,
    /// Communities with a citizen's or a privileged status in the colonies of an owner (CM3):
    /// (owner's tag, community key `culture-religion`). The owner's own main culture always is.
    #[serde(default)]
    pub citizens: Vec<(String, String)>,
}

impl Default for CommunityRules {
    fn default() -> Self {
        Self {
            near: 500,
            far: 100,
            reach_floor: 200,
            org_follow: 200,
            org_seed: 500,
            rival_on_status: 300,
            grant_max_share: 500,
            citizens: Vec::new(),
        }
    }
}

/// What the support by community reads besides the world, resolved at load.
#[derive(Debug)]
pub struct CommunitySetup {
    pub table: Arc<crate::demography::communities::CommunityTable>,
    /// (owner's tag, community) with a citizen's status in its colonies.
    pub citizens: BTreeSet<(String, CommunityId)>,
}

impl CommunitySetup {
    pub fn new(
        rules: &CommunityRules,
        table: Arc<crate::demography::communities::CommunityTable>,
    ) -> Self {
        let citizens = rules
            .citizens
            .iter()
            .filter_map(|(owner, key)| {
                let id = table.keys.iter().position(|k| k == key)?;
                Some((owner.clone(), id as CommunityId))
            })
            .collect();
        Self { table, citizens }
    }

    /// How near communities `a` and `b` are, per mille (CM1).
    fn proximity(&self, rules: &CommunityRules, a: CommunityId, b: CommunityId) -> u16 {
        let t = &self.table;
        if a == b {
            return 1000;
        }
        let fam = |v: &[u8], id: CommunityId| v.get(usize::from(id)).copied().unwrap_or(u8::MAX);
        let same_family = fam(&t.family, a) != u8::MAX && fam(&t.family, a) == fam(&t.family, b);
        // The traditional local religions (`folk`) are not one church: sharing the label ties
        // nobody together.
        let folk = crate::communities::RELIGION_FAMILIES
            .iter()
            .position(|f| *f == "folk")
            .map(|i| i as u8);
        let same_religion = usize::from(a) < t.catalogue.communities.len()
            && usize::from(b) < t.catalogue.communities.len()
            && t.religion(a) == t.religion(b)
            && Some(fam(&t.religion_family, a)) != folk;
        if same_family || same_religion {
            rules.near
        } else {
            rules.far
        }
    }
}

/// One community of a colonial unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunitySupport {
    pub id: CommunityId,
    /// A citizen's or a privileged status in the colony (CM3): no cause.
    pub citizen: bool,
    /// Per mille of the community's people in the unit behind the movement.
    pub support: u16,
    /// Per mille: the movement's organization in it (CM2).
    pub organization: u16,
    /// Per mille: the organization loyal to the metropole in it (CM4).
    pub rival: u16,
    /// Per million: the growth below one per mille carried to the next year, when the reach or
    /// the rival slows the movement's pace (the pace in full keeps today's floor of one per
    /// mille, and this stays zero).
    pub carry: u16,
}

/// `GameWorld::community_support`: the lines of every colonial unit, by unit key.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunityState {
    pub units: BTreeMap<String, Vec<CommunitySupport>>,
    /// The citizen's status granted by command and not yet acted on: (unit, community). Acted on
    /// the next January 2nd.
    pub grants: Vec<(String, CommunityId)>,
}

impl CommunityState {
    pub fn is_empty(&self) -> bool {
        self.units.is_empty() && self.grants.is_empty()
    }

    /// Grants the citizen's status to community `id` of `unit` (CM3), with the loyal
    /// organization it builds (CM4).
    pub fn grant(&mut self, unit: &str, id: CommunityId, rival: u16) {
        if let Some(l) = self
            .units
            .get_mut(unit)
            .and_then(|v| v.iter_mut().find(|l| l.id == id))
            && !l.citizen
        {
            l.citizen = true;
            l.rival = l.rival.saturating_add(rival).min(1000);
        }
    }

    /// The war builds the loyal organization where it recruits local forces (GC6): `amount` per
    /// mille more rival organization in community `id` of `unit`, at most 1000.
    pub fn raise_rival(&mut self, unit: &str, id: CommunityId, amount: u16) {
        if let Some(l) = self
            .units
            .get_mut(unit)
            .and_then(|v| v.iter_mut().find(|l| l.id == id))
        {
            l.rival = l.rival.saturating_add(amount).min(1000);
        }
    }
}

impl laplace_schelling::hash::HashState for CommunityState {
    fn hash_state(&self, h: &mut laplace_schelling::hash::StateHasher) {
        h.write_len(self.units.len());
        for (k, lines) in &self.units {
            h.write_str(k);
            h.write_len(lines.len());
            for l in lines {
                h.write_u16(l.id);
                h.write_u8(u8::from(l.citizen));
                h.write_u16(l.support);
                h.write_u16(l.organization);
                h.write_u16(l.rival);
                h.write_u16(l.carry);
            }
        }
        h.write_len(self.grants.len());
        for (u, id) in &self.grants {
            h.write_str(u);
            h.write_u16(*id);
        }
    }
}

/// The people of `unit` by community and profession, from the regions' rows.
fn unit_rows(world: &GameWorld, unit: &Unit) -> BTreeMap<CommunityId, Vec<(usize, [i64; P])>> {
    unit_rows_in(&world.demography.communities, unit)
}

/// The people of `unit` by community and profession, from the given rows of every region.
fn unit_rows_in(
    regions: &[crate::demography::communities::RegionRows],
    unit: &Unit,
) -> BTreeMap<CommunityId, Vec<(usize, [i64; P])>> {
    let mut out: BTreeMap<CommunityId, Vec<(usize, [i64; P])>> = BTreeMap::new();
    for &ri in &unit.regions {
        let Some(rows) = regions.get(ri as usize) else {
            continue;
        };
        for (k, id) in rows.ids.iter().enumerate() {
            if let Some(p) = rows.people.get(k)
                && p.iter().any(|&n| n > 0)
            {
                out.entry(*id).or_default().push((ri as usize, *p));
            }
        }
    }
    out
}

/// One year of the support by community, on facts already measured: `lines` (in the order of
/// `facts` and `effects`), the movement's kind and the owner's legitimacy. Returns the unit's
/// (support, pressure, weakest): the sums weighted by people. With one community, or with
/// communities alike, reach 1000 and no rival, it is the rule of [`advance`] (tests).
#[allow(clippy::too_many_arguments)]
pub(crate) fn community_year(
    kind: &crate::politics::MovementKind,
    rules: &CommunityRules,
    lines: &mut [CommunitySupport],
    facts: &[Facts],
    effects: &[Vec<i32>],
    row: &[u16; P],
    legitimacy: i32,
    self_rule: Option<SelfRule>,
    woken: u16,
    proximity: impl Fn(CommunityId, CommunityId) -> u16,
) -> (u16, u16, u8) {
    let orgs: Vec<(CommunityId, u16)> = lines.iter().map(|l| (l.id, l.organization)).collect();
    let mut people_all = 0i128;
    let (mut sup, mut pre) = (0i128, 0i128);
    let mut top: Option<(i128, u8)> = None;
    for (i, l) in lines.iter_mut().enumerate() {
        let (pressure, weakest) = cause(kind, &facts[i], row, &effects[i], legitimacy, self_rule);
        let reach = orgs
            .iter()
            .map(|&(j, o)| i64::from(proximity(l.id, j)) * i64::from(o) / 1000)
            .max()
            .unwrap_or(0);
        let floor = i64::from(rules.reach_floor);
        let a = floor + (1000 - floor) * reach.clamp(0, 1000) / 1000;
        let scale = a * (1000 - i64::from(l.rival.min(1000)));
        if scale >= 1_000_000 || pressure <= 0 {
            // The movement's own pace, or no cause: today's rule.
            l.support = grow(kind, l.support, pressure, scale.min(1_000_000));
            l.carry = 0;
        } else {
            // A slowed pace grows by fractions of a per mille, carried year to year: the floor of
            // one per mille would give every community the same pace and erase the core.
            let ppm = i64::from(kind.growth) * i64::from(pressure) * scale / 1_000_000
                + i64::from(l.carry);
            l.support = (i64::from(l.support) + ppm / 1000).clamp(0, 1000) as u16;
            l.carry = (ppm % 1000) as u16;
        }
        // What the war adds is not the movement's own pace: the reach does not slow it, the loyal
        // organization does. The parties and militias born of it stay as organization.
        if woken > 0 && pressure > 0 {
            let more = (u32::from(woken) * (1000 - u32::from(l.rival.min(1000))) / 1000) as u16;
            l.support = (l.support + more).min(1000);
            l.organization = l.organization.max((l.organization + more).min(l.support));
        }
        // The organization follows the support at the pace of the reach: a community far from
        // the core organizes slowly, and stays slow (CM1, CM2).
        let gap = i64::from(l.support) - i64::from(l.organization);
        l.organization = (i64::from(l.organization)
            + gap * i64::from(rules.org_follow) / 1000 * a / 1000)
            .clamp(0, 1000) as u16;
        if l.rival > 0 {
            let r = i64::from(l.rival);
            l.rival = (r - (r * 693 / (1000 * i64::from(kind.persistence))).max(1)).max(0) as u16;
        }
        let n = i128::from(facts[i].population());
        people_all += n;
        sup += n * i128::from(l.support);
        pre += n * i128::from(pressure);
        let backers = n * i128::from(l.support.max(1));
        if top.is_none_or(|(b, _)| backers > b) {
            top = Some((backers, weakest));
        }
    }
    if people_all <= 0 {
        return (0, 0, 0);
    }
    (
        (sup / people_all) as u16,
        (pre / people_all) as u16,
        top.map_or(0, |(_, w)| w),
    )
}

/// The lines of `unit` as the war reads them (CM5): (community, people, support, rival).
pub fn community_support(world: &GameWorld, unit: &str) -> Vec<(CommunityId, i64, u16, u16)> {
    let Some(u) = world.independence.units.iter().find(|u| u.key == unit) else {
        return Vec::new();
    };
    let rows = unit_rows(world, u);
    world
        .community_support
        .units
        .get(unit)
        .map(|lines| {
            lines
                .iter()
                .map(|l| {
                    let people = rows
                        .get(&l.id)
                        .map_or(0, |v| v.iter().map(|(_, p)| p.iter().sum::<i64>()).sum());
                    (l.id, people, l.support, l.rival)
                })
                .collect()
        })
        .unwrap_or_default()
}

impl IndependenceSystem {
    /// The unit's year by community: measures every community, moves the lines and sets the
    /// unit's movement to their sums. Returns the unit's mobilization and its new lines.
    #[allow(clippy::too_many_arguments)]
    fn by_community(
        &self,
        cs: &CommunitySetup,
        world: &GameWorld,
        u: &mut Unit,
        owner_facts: Option<&[Facts; 2]>,
        effects: &[i32],
        legitimacy: i32,
        main_culture: Option<u16>,
        previous: Option<&Vec<CommunitySupport>>,
        granted: &BTreeSet<CommunityId>,
        initial: Option<&[crate::demography::communities::RegionRows]>,
        woken: u16,
    ) -> (u16, Vec<CommunitySupport>) {
        let s = &self.setup;
        let p = &*s.politics;
        let Some(kind) = s.borders.independence.and_then(|k| p.movements.get(k)) else {
            return (u.mobilized, Vec::new());
        };
        let row = recruits(kind);
        let owner_tag = Self::tag(world, usize::from(u.owner));
        let discrimination = crate::politics::effect_index("discrimination");
        // The first pass of 1925 comes before the demography's first month, which builds the
        // rows by community (day 15): the lines are written from the 1925 rows, and the year
        // is not moved, as when there were no rows (the unit at zero). From 1926 on, nothing
        // changes.
        if let Some(initial) = initial {
            let rows = unit_rows_in(initial, u);
            let lines = rows
                .keys()
                .map(|id| {
                    let known = usize::from(*id) < cs.table.catalogue.communities.len();
                    let grant = granted.contains(id);
                    let citizen = grant
                        || known && main_culture.is_some_and(|c| cs.table.culture(*id) == c)
                        || cs.citizens.contains(&(owner_tag.clone(), *id));
                    let seed = known
                        && cs
                            .table
                            .catalogue
                            .factors(&owner_tag, true, *id)
                            .contains(&crate::communities::Factor::Organization);
                    CommunitySupport {
                        id: *id,
                        citizen,
                        support: 0,
                        organization: if seed { s.rules.community.org_seed } else { 0 },
                        rival: if grant {
                            s.rules.community.rival_on_status
                        } else {
                            0
                        },
                        carry: 0,
                    }
                })
                .collect();
            u.movement.support = 0;
            u.movement.pressure = 0;
            u.movement.weakest = 0;
            return (0, lines);
        }
        let rows = unit_rows(world, u);
        let mut lines = Vec::new();
        let mut facts = Vec::new();
        let mut fx = Vec::new();
        let mut unit_f = Facts::default();
        for (id, parts) in &rows {
            let mut f = Facts::default();
            for (ri, part) in parts {
                f.add_region_part(&s.cat, s.services, &world.econ.regions[*ri], part);
                unit_f.add_region_part(&s.cat, s.services, &world.econ.regions[*ri], part);
            }
            if let Some(of) = owner_facts {
                f.tax_burden = of[1].tax_burden;
                f.import_share = of[1].import_share;
                f.fiscal_stress = of[1].fiscal_stress;
                f.gdp_growth = of[1].gdp_growth;
                f.immigrant_share = of[1].immigrant_share;
            }
            // The "other minorities" row (`OTHERS`) has no culture of its own: never a citizen.
            let known = usize::from(*id) < cs.table.catalogue.communities.len();
            let old = previous
                .and_then(|v| v.iter().find(|l| l.id == *id))
                .copied();
            // CM3: a status granted by command this year, with the loyal organization (CM4).
            let grant = granted.contains(id) && !old.is_some_and(|l| l.citizen);
            let citizen = grant
                || old.is_some_and(|l| l.citizen)
                || known && main_culture.is_some_and(|c| cs.table.culture(*id) == c)
                || cs.citizens.contains(&(owner_tag.clone(), *id));
            // CM2: the 1925 organization where the scenario marks it in the owner's colonies.
            let seed = if known
                && cs
                    .table
                    .catalogue
                    .factors(&owner_tag, true, *id)
                    .contains(&crate::communities::Factor::Organization)
            {
                s.rules.community.org_seed
            } else {
                0
            };
            let mut e = effects.to_vec();
            if citizen && let Some(d) = discrimination.and_then(|d| e.get_mut(d)) {
                *d = 0;
            }
            lines.push(CommunitySupport {
                id: *id,
                citizen,
                // A unit measured for the first time starts every community at its own support.
                support: old.map_or(u.movement.support, |l| l.support),
                organization: old.map_or(seed, |l| l.organization),
                rival: old.map_or(0, |l| l.rival).saturating_add(if grant {
                    s.rules.community.rival_on_status
                } else {
                    0
                }),
                carry: old.map_or(0, |l| l.carry),
            });
            facts.push(f);
            fx.push(e);
        }
        let rules = &s.rules.community;
        let (support, pressure, weakest) = community_year(
            kind,
            rules,
            &mut lines,
            &facts,
            &fx,
            &row,
            legitimacy,
            s.self_rule,
            woken,
            |a, b| cs.proximity(rules, a, b),
        );
        u.movement.support = support;
        u.movement.pressure = pressure;
        u.movement.weakest = weakest;
        (mobilized(&unit_f, &row, support), lines)
    }
}

#[cfg(test)]
mod community_tests {
    use super::*;
    use crate::politics::{Among, Bound, GoalRef, MovementKind, indicator_index};

    fn kind() -> MovementKind {
        MovementKind {
            key: "independence".into(),
            goal: GoalRef::Independence,
            among: Among::Colonies,
            professions: Vec::new(),
            cause: vec![(
                Measure::Indicator(indicator_index("literacy").unwrap() as u8),
                Bound::AtLeast(100),
            )],
            growth: 40,
            persistence: 60,
        }
    }

    fn facts(people: i64, literacy_per_mille: i128) -> Facts {
        let mut f = Facts::default();
        f.size[0] = people;
        f.literacy[0] =
            i128::from(Fixed::ONE.raw()) * literacy_per_mille / 1000 * i128::from(people);
        f
    }

    fn neutral() -> CommunityRules {
        CommunityRules {
            reach_floor: 1000,
            ..Default::default()
        }
    }

    /// I1: under self-rule (500, above the bound of 400) the cause is gone without the switch;
    /// with it the bound rises with literacy, so the Gold Coast of 1951 with self-rule and a
    /// fifth reading keeps a cause, and a unit where none reads does not.
    #[test]
    fn self_rule_slows_and_does_not_end() {
        let e = crate::politics::effect_index("colonial_self_rule").unwrap();
        let k = MovementKind {
            cause: vec![(Measure::Effect(e as u8), Bound::AtMost(400))],
            ..kind()
        };
        let row = recruits(&k);
        let mut effects = vec![0; e + 1];
        effects[e] = 500;
        let lift = Some(SelfRule {
            effect: e as u8,
            per_literacy: 500,
            pace: None,
        });
        let read = facts(1_000_000, 300);
        assert_eq!(cause(&k, &read, &row, &effects, 1000, None).0, 0);
        assert!(cause(&k, &read, &row, &effects, 1000, lift).0 > 0);
        let none_read = facts(1_000_000, 0);
        assert_eq!(cause(&k, &none_read, &row, &effects, 1000, lift).0, 0);
        // Without self-rule (100) the cause holds either way, and more with the lift.
        effects[e] = 100;
        let plain = cause(&k, &read, &row, &effects, 1000, None).0;
        assert!(plain > 0 && cause(&k, &read, &row, &effects, 1000, lift).0 >= plain);
    }

    /// `colony_pace`: the law of self-rule leaves the discrimination at the bound of its condition
    /// and the movement at one per mille a year; with the pace it goes on, slower than without
    /// self-rule, and a citizen, whom nobody discriminates against, still has no cause.
    #[test]
    fn under_self_rule_the_movement_slows_and_does_not_freeze() {
        let e = crate::politics::effect_index("colonial_self_rule").unwrap();
        let d = crate::politics::effect_index("discrimination").unwrap();
        let mut k = kind();
        k.cause.push((Measure::Effect(e as u8), Bound::AtMost(400)));
        k.cause
            .push((Measure::Effect(d as u8), Bound::AtLeast(150)));
        let row = recruits(&k);
        let rule = |pace| {
            Some(SelfRule {
                effect: e as u8,
                per_literacy: 500,
                pace,
            })
        };
        let pace = Some((d as u8, 1000));
        let f = facts(1_000_000, 500);
        let law = |own: i32, bias: i32| {
            let mut fx = vec![0; e.max(d) + 1];
            (fx[e], fx[d]) = (own, bias);
            fx
        };
        let at = |fx: &[i32], pace| cause(&k, &f, &row, fx, 1000, rule(pace)).0;
        assert_eq!(at(&law(500, 150), None), 1);
        // Half read: the bound of self-rule is 650, the law gives 500, on a scale from -1000: 90
        // per mille of the way. The pace is a share of that margin.
        assert_eq!(at(&law(500, 150), pace), 90);
        assert_eq!(at(&law(500, 150), Some((d as u8, 500))), 45);
        // Ten years of support: the yearly step is a whole per mille, so a pace that rounds down
        // to one is as frozen as no pace at all.
        let ten = |fx: &[i32], pace| {
            let mut st = MovementState::default();
            for _ in 0..10 {
                advance(&k, &mut st, &f, &row, fx, 1000, rule(pace), 0);
            }
            st.support
        };
        let (frozen, slow, free) = (
            ten(&law(500, 150), None),
            ten(&law(500, 150), pace),
            ten(&law(50, 400), pace),
        );
        assert_eq!(frozen, 10);
        assert!(
            slow >= 2 * frozen && 2 * slow <= free,
            "{frozen} {slow} {free}"
        );
        // Without self-rule the pace changes nothing; without discrimination there is no cause.
        assert_eq!(at(&law(50, 400), pace), at(&law(50, 400), None));
        assert_eq!(at(&law(500, 0), pace), 0);
    }

    /// One community, reach 1000 and no rival: the rule of today, year after year.
    #[test]
    fn one_community_is_todays_rule() {
        let k = kind();
        let f = facts(1_000_000, 400);
        let row = recruits(&k);
        let mut today = MovementState::default();
        let mut lines = vec![CommunitySupport::default()];
        for _ in 0..40 {
            advance(&k, &mut today, &f, &row, &[], 1000, None, 0);
            let (s, p, w) = community_year(
                &k,
                &neutral(),
                &mut lines,
                std::slice::from_ref(&f),
                &[Vec::new()],
                &row,
                1000,
                None,
                0,
                |_, _| 1000,
            );
            assert_eq!((s, p, w), (today.support, today.pressure, today.weakest));
        }
        assert!(today.support > 0);
    }

    /// Communities alike, reach 1000 and no rival: the sum is today's support, within 1 per
    /// mille.
    #[test]
    fn communities_alike_sum_to_todays_support() {
        let k = kind();
        let row = recruits(&k);
        let parts = [
            facts(500_000, 400),
            facts(300_000, 400),
            facts(200_001, 400),
        ];
        let whole = facts(1_000_001, 400);
        let mut today = MovementState::default();
        let mut lines: Vec<CommunitySupport> = (0..3)
            .map(|i| CommunitySupport {
                id: i,
                ..Default::default()
            })
            .collect();
        for _ in 0..40 {
            advance(&k, &mut today, &whole, &row, &[], 1000, None, 0);
            let (s, _, _) = community_year(
                &k,
                &neutral(),
                &mut lines,
                &parts,
                &[Vec::new(), Vec::new(), Vec::new()],
                &row,
                1000,
                None,
                0,
                |_, _| 300,
            );
            assert!(s.abs_diff(today.support) <= 1, "{s} {}", today.support);
        }
    }

    /// A citizen community has no cause (CM3); the organization reaches a far community less
    /// (CM1, CM2); the rival holds support back (CM4).
    #[test]
    fn citizen_far_and_rival_hold_support_back() {
        let k = kind();
        let row = recruits(&k);
        let rules = CommunityRules::default();
        let f = [
            facts(100_000, 400),
            facts(100_000, 400),
            facts(100_000, 400),
        ];
        let mut lines = vec![
            CommunitySupport {
                id: 0,
                organization: 800,
                ..Default::default()
            },
            CommunitySupport {
                id: 1,
                ..Default::default()
            },
            CommunitySupport {
                id: 2,
                rival: 800,
                ..Default::default()
            },
        ];
        // Community 0 is the core; 1 is far from it; 2 near but under a rival.
        let prox = |a: CommunityId, b: CommunityId| {
            if a == b {
                1000
            } else if a == 1 || b == 1 {
                rules.far
            } else {
                rules.near
            }
        };
        community_year(
            &k,
            &rules,
            &mut lines,
            &f,
            &[vec![], vec![], vec![]],
            &row,
            1000,
            None,
            0,
            prox,
        );
        assert!(lines[0].support > lines[1].support, "{lines:?}");
        assert!(lines[0].support > lines[2].support, "{lines:?}");
        // A citizen: the literacy cause stands for discrimination here; without cause it decays.
        let mut c = vec![CommunitySupport {
            id: 0,
            citizen: true,
            support: 500,
            ..Default::default()
        }];
        community_year(
            &k,
            &rules,
            &mut c,
            &[facts(100_000, 50)],
            &[vec![]],
            &row,
            1000,
            None,
            0,
            |_, _| 1000,
        );
        assert!(c[0].support < 500);
    }

    /// What a war adds comes on top of the pace, the reach does not slow it and the loyal
    /// organization does; without a cause there is nothing to wake.
    #[test]
    fn the_war_adds_where_there_is_a_cause() {
        let k = kind();
        let row = recruits(&k);
        let year = |literacy: i128, rival: u16, woken: u16| {
            let mut lines = vec![CommunitySupport {
                support: 100,
                rival,
                ..Default::default()
            }];
            let f = facts(1_000_000, literacy);
            community_year(
                &k,
                &CommunityRules::default(),
                &mut lines,
                std::slice::from_ref(&f),
                &[Vec::new()],
                &row,
                1000,
                None,
                woken,
                |_, _| 1000,
            );
            (lines[0].support, lines[0].organization)
        };
        assert_eq!(year(400, 0, 25).0, year(400, 0, 0).0 + 25);
        assert_eq!(year(400, 500, 24).0, year(400, 500, 0).0 + 12);
        assert!(year(400, 0, 25).1 >= year(400, 0, 0).1 + 20);
        assert_eq!(year(0, 0, 25), year(0, 0, 0));
        let alone = |literacy, woken| {
            let mut st = MovementState {
                support: 100,
                ..Default::default()
            };
            let f = facts(1_000_000, literacy);
            advance(&k, &mut st, &f, &row, &[], 1000, None, woken);
            st.support
        };
        assert_eq!(alone(400, 25), alone(400, 0) + 25);
        assert_eq!(alone(0, 25), alone(0, 0));
    }

    /// The largest of the three is the push, not their sum; the dose of 25 a year.
    #[test]
    fn the_largest_push_counts() {
        let rules = WakeRules {
            rate: 25,
            promise: 500,
            example: 300,
            example_years: 10,
        };
        let of = |spent, promise, example| {
            Push {
                spent,
                promise,
                example,
            }
            .support(&rules)
        };
        assert_eq!(of(1000, 500, 300), 25);
        assert_eq!(of(1000, 0, 0), 25);
        assert_eq!(of(0, 500, 300), of(0, 500, 0));
        assert_eq!(of(0, 0, 300), 7);
        assert_eq!(of(0, 0, 0), 0);
        // Neither the promise of six years nor a whole theatre's example of ten takes a unit from
        // nothing to the demand (80).
        assert!(6 * of(0, 500, 0) < 80 && 10 * of(0, 0, 300) < 80);
    }
}
