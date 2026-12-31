//! The civil war in any country (`Switches::civil_war_any`, with `civil_war`; docs/war.pt-BR.md,
//! "Guerra civil em qualquer país"). It widens [`super::civil`]:
//!
//! - any country may split, not the listed pairs alone; the rebels take a listed tag, else the
//!   catalogue's candidate for their states, else a generic one (`borders::op::tag_for`);
//! - two causes: the form of government, of the whole country, and the land, read state by state
//!   and faster where people go hungry;
//! - a government whose groups lose by a law of those causes refuses it, and the refusal feeds the
//!   movement;
//! - the rebels rise where the cause is strong and the troops are few;
//! - the men under arms and the week's losses have a ceiling in the country's people, the losses
//!   cut alike on both sides.
//!
//! [`CivilState`] keeps who fights whom and for what. Integer fixed point, no randomness.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use laplace_schelling::Date;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::catalogue::Military;
use super::civil::{CivilSetup, Goal};
use super::colonial::{Colonial, ColonialSetup};
use crate::econ::Catalogue;
use crate::econ::prof::P;
use crate::game::GameWorld;
use crate::politics::{GoalRef, Politics, Scope};
use crate::polity::measure::{self, Facts};

/// `colonial.civil.any` in `data/military/war.ron`. DESIGN VALUES, all of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnyRules {
    /// The movement's growth in the year after a refusal, per mille of its own.
    pub refusal_growth: u32,
    pub land: LandRules,
    /// Soldiers per thousand people with which the government holds a state: nobody rises there.
    pub held: u32,
    /// The rebels' irregulars at most, per thousand of the people of the whole country.
    pub arms_cap: u32,
    /// The losses of both sides together in a year at most, per million of those people.
    pub loss_cap: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandRules {
    /// The movement for the land, by key.
    pub movement: String,
    /// The pace of its support in a state, per mille of the national movement's.
    pub pace: u32,
    /// A state is strong with this support, per mille.
    pub strong: u16,
    /// The rebels proclaim when the people behind them in the strong states are this share of the
    /// country's, per mille.
    pub mark: u16,
    /// The country's legitimacy at most this, per mille.
    pub legitimacy_max: u16,
}

/// The rules with what they need, built at load.
#[derive(Clone, Debug)]
pub struct AnySetup {
    pub rules: AnyRules,
    /// The land movement, its law and the law's group.
    pub land: Goal,
    pub politics: Arc<Politics>,
    pub cat: Arc<Catalogue>,
    pub borders: Arc<crate::borders::BorderRules>,
}

impl AnySetup {
    pub fn new(
        rules: AnyRules,
        politics: Arc<Politics>,
        cat: Arc<Catalogue>,
        borders: Arc<crate::borders::BorderRules>,
    ) -> Option<Self> {
        let key = &rules.land.movement;
        let movement = politics.movements.iter().position(|m| &m.key == key)?;
        let GoalRef::Law(law) = politics.movements[movement].goal else {
            return None;
        };
        let land = Goal {
            movement,
            law,
            group: usize::from(politics.laws[usize::from(law)].group),
        };
        Some(Self {
            rules,
            land,
            politics,
            cat,
            borders,
        })
    }
}

/// One civil war: from the proclamation to its end.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CivilWar {
    /// The country that split, market index, and the rebels' tag.
    pub owner: u16,
    pub rebels: String,
    /// The movement that rose and the law it fights for.
    pub movement: u16,
    pub law: u16,
    /// The people behind it at the proclamation, per mille of the country's.
    pub behind: u16,
    /// The war is open; before it, the rebels are only proclaimed.
    pub opened: bool,
}

/// `GameWorld::civil`: empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CivilState {
    pub wars: Vec<CivilWar>,
    /// (country, movement) whose law the government refused last January, sorted.
    pub refused: Vec<(u16, u16)>,
    /// (country, state, support per mille) of the land movement, sorted, without the zeros.
    pub land: Vec<(u16, u16, u16)>,
}

impl CivilState {
    pub fn is_empty(&self) -> bool {
        self.wars.is_empty() && self.refused.is_empty() && self.land.is_empty()
    }

    /// The civil war of the rebels `tag`.
    pub fn of(&self, tag: &str) -> Option<&CivilWar> {
        self.wars.iter().find(|w| w.rebels == tag)
    }

    pub fn refuses(&self, country: usize, movement: usize) -> bool {
        self.refused
            .binary_search(&(country as u16, movement as u16))
            .is_ok()
    }

    /// The land movement's support in a state, per mille.
    pub fn land_in(&self, country: u16, state: u16) -> u16 {
        self.land
            .binary_search_by_key(&(country, state), |x| (x.0, x.1))
            .map_or(0, |i| self.land[i].2)
    }

    pub(crate) fn forget(&mut self, tag: &str) {
        self.wars.retain(|w| w.rebels != tag);
    }
}

impl HashState for CivilState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.wars.len());
        for w in &self.wars {
            h.write_u16(w.owner);
            h.write_len(w.rebels.len());
            for b in w.rebels.bytes() {
                h.write_u8(b);
            }
            h.write_u16(w.movement);
            h.write_u16(w.law);
            h.write_u16(w.behind);
            w.opened.hash_state(h);
        }
        h.write_len(self.refused.len());
        for &(c, k) in &self.refused {
            h.write_u16(c);
            h.write_u16(k);
        }
        h.write_len(self.land.len());
        for &(c, s, v) in &self.land {
            h.write_u16(c);
            h.write_u16(s);
            h.write_u16(v);
        }
    }
}

/// The metropolitan people of each (country, state).
fn facts_by_state(
    cat: &Catalogue,
    world: &GameWorld,
    only: Option<u16>,
) -> BTreeMap<(u16, u16), Facts> {
    let mut out: BTreeMap<(u16, u16), Facts> = BTreeMap::new();
    for r in &world.econ.regions {
        if !r.colony && only.is_none_or(|c| c == r.market) {
            out.entry((r.market, r.state))
                .or_default()
                .add_region(cat, (None, None), r);
        }
    }
    out
}

fn recruits(p: &Politics, movement: usize) -> [u16; P] {
    crate::borders::independence::recruits(&p.movements[movement])
}

/// A January of the land movement, state by state: up where its cause holds, by how far it holds
/// (the hungrier, the faster) and more after a refusal; down where it does not.
pub fn land_year(a: &AnySetup, world: &GameWorld, refused: &[(u16, u16)]) -> Vec<(u16, u16, u16)> {
    use crate::borders::independence::{cause, grow};
    let p = &*a.politics;
    let kind = &p.movements[a.land.movement];
    let row = recruits(p, a.land.movement);
    let mut out = Vec::new();
    let mut effects: Option<(u16, Vec<i32>, bool)> = None;
    for ((c, state), f) in facts_by_state(&a.cat, world, None) {
        let ci = usize::from(c);
        if effects.as_ref().is_none_or(|e| e.0 != c) {
            let laws = world.politics.laws_in_force(ci);
            effects = Some((
                c,
                p.effects(laws, Scope::Metropole),
                laws.contains(&Some(a.land.law)),
            ));
        }
        let Some((_, fx, done)) = &effects else {
            continue;
        };
        let legitimacy = i32::from(world.politics.legitimacy(ci));
        let pressure = if *done {
            0
        } else {
            cause(kind, &f, &row, fx, legitimacy, None).0
        };
        let mut scale = i64::from(a.rules.land.pace) * 1000;
        if refused.binary_search(&(c, a.land.movement as u16)).is_ok() {
            scale = scale * i64::from(a.rules.refusal_growth) / 1000;
        }
        let v = grow(kind, world.civil.land_in(c, state), pressure, scale);
        if v > 0 {
            out.push((c, state, v));
        }
    }
    out
}

/// A state as the rebels weigh it.
struct Ground {
    state: u16,
    people: i64,
    soldiers: i64,
    /// What the movement weighs there: its support (the land) or the needs unmet (the regime).
    cause: i64,
}

/// The states of `owner` where the rebels of `goal` may rise, the likeliest first: not the capital,
/// none the troops hold, by the cause over the soldiers for each thousand people.
fn grounds(
    s: &CivilSetup,
    a: &AnySetup,
    world: &GameWorld,
    owner: u16,
    goal: Goal,
    capital: Option<u16>,
) -> (i64, Vec<Ground>) {
    let row = recruits(&a.politics, goal.movement);
    let land = goal.movement != s.movement;
    let mut soldiers: BTreeMap<u16, i64> = BTreeMap::new();
    for (i, r) in world.econ.regions.iter().enumerate() {
        if r.market == owner && !r.colony {
            *soldiers.entry(r.state).or_default() +=
                world.war.soldiers.get(i).copied().unwrap_or(0).max(0);
        }
    }
    let mut all = 0;
    let mut out = Vec::new();
    for ((_, state), f) in facts_by_state(&a.cat, world, Some(owner)) {
        let people = f.population();
        all += people;
        if people <= 0 || Some(state) == capital {
            continue;
        }
        let soldiers = soldiers.get(&state).copied().unwrap_or(0);
        if soldiers * 1000 >= people * i64::from(a.rules.held) {
            continue;
        }
        let cause = if land {
            let v = world.civil.land_in(owner, state);
            if v < a.rules.land.strong {
                continue;
            }
            i64::from(v)
        } else {
            let met = f.indicator(measure::NEEDS_MET, &row).unwrap_or(1000);
            i64::from(1001 - met.clamp(0, 1000))
        };
        out.push(Ground {
            state,
            people,
            soldiers,
            cause,
        });
    }
    // The cause over one more than the soldiers for each thousand people.
    let weight = |g: &Ground| {
        (
            i128::from(g.cause) * i128::from(g.people),
            i128::from(g.people + 1000 * g.soldiers),
        )
    };
    out.sort_by(|x, y| {
        let ((n1, d1), (n2, d2)) = (weight(x), weight(y));
        (n2 * d1).cmp(&(n1 * d2)).then(x.state.cmp(&y.state))
    });
    (all, out)
}

/// The rebels of `goal` in `owner`, if they rise today: the people behind them, per mille of the
/// country's, and their states.
pub fn rising(
    s: &CivilSetup,
    a: &AnySetup,
    world: &GameWorld,
    owner: u16,
    goal: Goal,
) -> Option<(u16, Vec<u16>)> {
    let c = usize::from(owner);
    let land = goal.movement != s.movement;
    let legitimacy = world.politics.legitimacy(c);
    let most = if land {
        a.rules.land.legitimacy_max
    } else {
        s.rules.legitimacy_max
    };
    let support = super::civil::support_of(goal, world, owner);
    if legitimacy > most
        || world.politics.law_in_force(c, goal.group) == Some(goal.law)
        || (!land && support < s.rules.mark)
        || (land && !(world.civil.land.iter()).any(|x| x.0 == owner && x.2 >= a.rules.land.strong))
    {
        return None;
    }
    let capital = (world.countries.iter().nth(c)).and_then(|(_, x)| s.capitals.get(&x.tag));
    let (all, ground) = grounds(s, a, world, owner, goal, capital.copied());
    if land {
        let behind: i128 = (ground.iter())
            .map(|g| i128::from(g.people) * i128::from(g.cause) / 1000)
            .sum();
        let share = (behind * 1000 / i128::from(all.max(1))) as u16;
        let states: Vec<u16> = ground.iter().map(|g| g.state).collect();
        return (share >= a.rules.land.mark && !states.is_empty()).then_some((share, states));
    }
    let want = i128::from(all) * i128::from(support) / 1000;
    let mut people = 0i128;
    let mut states = Vec::new();
    for g in ground {
        if people >= want {
            break;
        }
        people += i128::from(g.people);
        states.push(g.state);
    }
    (!states.is_empty()).then_some((support, states))
}

/// A week of the civil wars of every country: the war of the rebels proclaimed, and the new
/// proclamations. Before `colonial::week`.
pub fn week(
    k: &ColonialSetup,
    s: &CivilSetup,
    a: &AnySetup,
    mil: &Military,
    world: &mut GameWorld,
    date: Date,
) {
    let holds: BTreeSet<u16> = world.econ.regions.iter().map(|r| r.market).collect();
    for w in world.civil.wars.clone() {
        let rebel = super::civil::index_of(world, &w.rebels).filter(|r| holds.contains(r));
        let fought = world.war.colonial.iter().any(|c| c.unit == w.rebels);
        let coming = pending(world, &w.rebels);
        match rebel {
            Some(r) if !w.opened && holds.contains(&w.owner) => {
                born(&a.politics, world, &w, r);
                super::civil::open(k, s, mil, world, w.owner, r, w.behind, date);
                if let Some(x) = world.civil.wars.iter_mut().find(|x| x.rebels == w.rebels) {
                    x.opened = true;
                }
            }
            // Ended with the rebels standing, or a proclamation the map refused.
            _ if !fought && !coming => world.civil.forget(&w.rebels),
            _ => {}
        }
    }
    for &owner in &holds {
        let c = usize::from(owner);
        if super::budget::at_war(world, c)
            || (world.civil.wars.iter()).any(|w| w.owner == owner)
            || (world.countries.iter().nth(c))
                .is_some_and(|(_, x)| world.civil.of(&x.tag).is_some())
        {
            continue;
        }
        let regime = Goal {
            movement: s.movement,
            law: s.regime,
            group: s.group,
        };
        for goal in [regime, a.land] {
            if let Some((behind, states)) = rising(s, a, world, owner, goal) {
                proclaim(k, s, a, world, owner, goal, behind, &states);
                break;
            }
        }
    }
}

fn pending(world: &GameWorld, rebels: &str) -> bool {
    use crate::borders::op::Operation;
    world.borders.pending.iter().any(|op| match op {
        Operation::Secede { tag, .. } => tag == rebels,
        Operation::Annex { from, .. } => from == rebels,
        _ => false,
    })
}

#[allow(clippy::too_many_arguments)]
fn proclaim(
    k: &ColonialSetup,
    s: &CivilSetup,
    a: &AnySetup,
    world: &mut GameWorld,
    owner: u16,
    goal: Goal,
    behind: u16,
    states: &[u16],
) {
    let Some(country) = super::civil::tag(world, owner) else {
        return;
    };
    let names: Vec<String> = (states.iter())
        .filter_map(|x| k.names.get(x))
        .cloned()
        .collect();
    if names.is_empty() {
        return;
    }
    let free = |t: &str| {
        super::civil::index_of(world, t)
            .is_none_or(|i| !world.econ.regions.iter().any(|r| r.market == i))
    };
    let regions: Vec<usize> = (world.econ.regions.iter().enumerate())
        .filter(|(_, r)| r.market == owner && !r.colony && states.contains(&r.state))
        .map(|(i, _)| i)
        .collect();
    let rebels = match s.rebels_of(&country).filter(|t| free(t)) {
        Some(t) => t.to_owned(),
        None => crate::borders::op::tag_for(world, &a.borders, &regions),
    };
    // Two countries that split on the same day would ask for the same free tag: one waits a week.
    if world.civil.of(&rebels).is_some() || pending(world, &rebels) {
        return;
    }
    world.civil.wars.push(CivilWar {
        owner,
        rebels: rebels.clone(),
        movement: goal.movement as u16,
        law: goal.law,
        behind,
        opened: false,
    });
    let op = crate::borders::op::Operation::Secede {
        from: country,
        states: names,
        tag: rebels,
        overlord: None,
        signatories: Vec::new(),
        terms: Default::default(),
    };
    world.borders.pending.push(op);
}

/// What sets the rebels apart from any new country: they govern by the law they fight for, know
/// what the country knows, and leave its debt to the government until the war is over.
fn born(p: &Politics, world: &mut GameWorld, w: &CivilWar, rebel: u16) {
    let (o, r) = (usize::from(w.owner), usize::from(rebel));
    let group = usize::from(p.laws[usize::from(w.law)].group);
    if let Some(slot) = (world.politics.laws.get_mut(r)).and_then(|l| l.get_mut(group)) {
        *slot = Some(w.law);
    }
    let x = &mut world.research;
    if let (Some(stage), Some(progress)) = (x.stage.get(o).cloned(), x.progress.get(o).cloned())
        && r < x.stage.len()
        && r < x.progress.len()
    {
        x.stage[r] = stage;
        x.progress[r] = progress;
    }
    let m = &mut world.econ.markets;
    if o != r && o.max(r) < m.len() {
        let theirs = {
            let y = &mut m[r].money;
            [
                std::mem::take(&mut y.debt_home),
                std::mem::take(&mut y.debt_bank),
                std::mem::take(&mut y.debt_abroad),
                std::mem::take(&mut y.debt_fx),
            ]
        };
        let y = &mut m[o].money;
        y.debt_home += theirs[0];
        y.debt_bank += theirs[1];
        y.debt_abroad += theirs[2];
        y.debt_fx += theirs[3];
    }
}

/// The people of the country a civil war divides, both sides.
fn people_of(world: &GameWorld, regions: &[u32]) -> u64 {
    (regions.iter())
        .filter_map(|&r| world.econ.regions.get(r as usize))
        .map(|r| r.population().max(0) as u64)
        .sum()
}

/// The irregulars the rebels of `c` may have at most; `None` outside these civil wars.
pub fn arms_cap(setup: &ColonialSetup, world: &GameWorld, c: &Colonial) -> Option<u64> {
    let a = setup.civil_of(world, c)?.any.as_ref()?;
    Some(people_of(world, &c.regions) * u64::from(a.rules.arms_cap) / 1000)
}

/// The losses both sides of `c` may take in a week; `None` outside these civil wars.
pub fn loss_cap(setup: &ColonialSetup, world: &GameWorld, c: &Colonial) -> Option<u64> {
    let a = setup.civil_of(world, c)?.any.as_ref()?;
    let year = u128::from(people_of(world, &c.regions)) * u128::from(a.rules.loss_cap) / 1_000_000;
    Some(((year / 52) as u64).max(1))
}

/// The ceilings of the week at the front: (the two countries, the losses together).
pub fn front_caps(setup: Option<&ColonialSetup>, world: &GameWorld) -> Vec<((u16, u16), u64)> {
    let Some(k) = setup.filter(|_| !world.civil.wars.is_empty()) else {
        return Vec::new();
    };
    (world.war.colonial.iter())
        .filter(|c| !c.peace)
        .filter_map(|c| {
            let pair = (c.owner.min(c.colony), c.owner.max(c.colony));
            Some((pair, loss_cap(k, world, c)?))
        })
        .collect()
}

/// What is left of the week's ceiling for the irregular war, after the front.
pub fn left_of_week(setup: &ColonialSetup, world: &GameWorld, c: &Colonial) -> Option<u64> {
    let cap = loss_cap(setup, world, c)?;
    let front: u64 = (world.war.fighting.last_week.iter())
        .filter(|g| (g.a, g.b) == (c.owner, c.colony) || (g.a, g.b) == (c.colony, c.owner))
        .map(|g| g.outcome.losses[0] + g.outcome.losses[1])
        .sum();
    Some(cap.saturating_sub(front))
}

/// The land movement of `owner` starts again from `share` per mille of what it had.
pub(super) fn calm(world: &mut GameWorld, owner: u16, share: u32) {
    for x in world.civil.land.iter_mut().filter(|x| x.0 == owner) {
        x.2 = (u32::from(x.2) * share / 1000).min(1000) as u16;
    }
    world.civil.land.retain(|x| x.2 > 0);
}
