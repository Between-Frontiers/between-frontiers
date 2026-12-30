//! The AI's alliances against a common enemy (switch `ai_alliance`, the owner's IA16;
//! `docs/ai.pt-BR.md`, "Aliança contra o mesmo inimigo"). Each January the relations are
//! measured; each country's **main enemy** is the one it is most hostile to, at least
//! `hostility_min`. Two countries without a player with the same main enemy, neither a subject
//! that gave its foreign policy away, neither at war with the other nor already bound to defend
//! the other, sign a mutual defence when both would honour it: the account that decides whether a call is honoured (IA4,
//! `third::would_honour`), with the enemy's combat power against the two of them together. Each
//! country signs at most one new alliance a year, the most hostile pair first.
//!
//! The agreement goes through the treaties' table and is closed as signed (`treaty_table::
//! sign_now`): the record and the duties are the table's. Nothing new is saved: the agreements
//! are the memory.
//!
//! FN15 (switch `ai_agreements`): two more agreements, and the player asked at the table.
//! - **Guarantee:** a pair with the same main enemy where only the stronger would honour a
//!   mutual defence: the stronger guarantees the weaker's borders (`BorderGuarantee`, one way;
//!   Britain and France to Poland, 1939).
//! - **Non-aggression:** two countries hostile to each other (at least `hostility_min`), each
//!   with its main enemy elsewhere, promise not to attack each other (the Soviet-Polish pact of
//!   1932; the German-Soviet pact of 1939): each keeps its hands free against its main enemy.
//! - **The player:** a pair with the player is proposed to the player at the table (an
//!   alliance the AI would honour, a guarantee the AI gives or asks for, a non-aggression), who
//!   answers there; the AI side's account alone decides it proposes. The same reasons are a line
//!   of the account ([`security`]), so that the pact the AI would propose is also one it accepts
//!   from the player, and it takes a cost to have it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use laplace_schelling::Fixed;
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use serde::{Deserialize, Serialize};

use crate::game::GameWorld;
use crate::pact_reach::{Reach, View};
use crate::shadow::ShadowSetup;
use crate::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side};

/// `data/diplomacy/shadow.ron`, `alliance`. DESIGN VALUES.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllianceRules {
    /// The hostility (relations.ron's scale, 0 to 1000) from which a country is a main enemy.
    pub hostility_min: i32,
    /// The agreement's term and notice, years.
    pub term_years: u16,
    pub notice_years: u16,
    /// Who can keep a promise ([`crate::pact_reach`]).
    #[serde(default)]
    pub reach: Option<crate::pact_reach::ReachRules>,
}

/// What the system reads: the shadow's setup (relations, crisis rules and forces), the honour
/// rules and the clause catalogue.
pub struct AllianceSetup {
    pub shadow: Arc<ShadowSetup>,
    /// FN15 (`Switches::ai_agreements`): guarantees, non-aggression and the player asked.
    pub more: bool,
    /// FN15: the player is asked only with the negotiation table (`Switches::negotiation`), where
    /// it answers; without it, a deal with the player is not proposed (the AI's choices stay the
    /// same).
    pub ask_player: bool,
    pub rules: AllianceRules,
    pub honour: crate::war::crisis::HonourRules,
    pub clauses: Arc<ClauseCatalogue>,
    /// H6 (`Switches::history_agendas`): the agendas, whose term adds to the hostility by which
    /// the main enemy is chosen; `None` with the switch off.
    pub agendas: Option<Arc<crate::agendas::AgendasSetup>>,
    /// Who can keep a promise and has a reason to (`Switches::pact_by_reach`); it is here with the
    /// switch off too, for the screens.
    pub reach: Option<Arc<Reach>>,
}

/// The rule of the reach over `world`; `None` with the switch off.
pub(crate) fn view<'a>(
    setup: &'a AllianceSetup,
    world: &'a GameWorld,
    rel: &'a crate::relations::Relations,
) -> Option<View<'a>> {
    let reach = setup.reach.as_deref().filter(|r| r.on)?;
    Some(View::new(reach, world, &setup.shadow.military, rel))
}

/// Whether `x` would honour a call to defend `y` against `e`: with the reach, by the forces that
/// arrive; without it, by all the forces of each.
fn honours(
    setup: &AllianceSetup,
    world: &GameWorld,
    view: Option<&View<'_>>,
    (x, y, e): (u16, u16, u16),
) -> bool {
    let mil = &setup.shadow.military;
    let power = |i: u16| crate::war::crisis::combat_power(mil, &world.war, usize::from(i));
    let (own, foe) = view.map_or_else(|| (power(x) + power(y), power(e)), |v| v.sides(x, y, e));
    crate::war::third::would_honour(&setup.honour, mil, world, x, own, foe)
}

/// An alliance to sign: (a, b, their main enemy).
pub type Pact = (u16, u16, u16);

/// Each country's main enemy: the most hostile pair at or above `min`, ties by the lower index.
/// `agenda` (H6): a term added to the hostility of (country, other), by the country's agendas.
pub fn main_enemies(
    rel: &crate::relations::Relations,
    n: usize,
    min: i32,
    agenda: &BTreeMap<(u16, u16), i32>,
) -> Vec<Option<u16>> {
    let mut best: Vec<Option<(i32, u16)>> = vec![None; n];
    for p in &rel.pairs {
        for (x, y) in [(p.a, p.b), (p.b, p.a)] {
            let hx = p.hostility + agenda.get(&(x, y)).copied().unwrap_or(0);
            if hx < min {
                continue;
            }
            let Some(slot) = best.get_mut(usize::from(x)) else {
                continue;
            };
            let better = match slot {
                None => true,
                Some((h, e)) => hx > *h || (hx == *h && y < *e),
            };
            if better {
                *slot = Some((hx, y));
            }
        }
    }
    best.into_iter().map(|b| b.map(|(_, e)| e)).collect()
}

/// H6: the agendas' terms toward each (country, other), empty with the switch off.
fn agenda_terms(setup: &AllianceSetup, world: &GameWorld) -> BTreeMap<(u16, u16), i32> {
    setup
        .agendas
        .as_deref()
        .map(|g| g.pairs(&g.active(world)))
        .unwrap_or_default()
}

/// Whether `a` and `b` already promise each other defence in an agreement in force.
fn bound(world: &GameWorld, a: &str, b: &str) -> bool {
    world.treaties.agreements.iter().any(|ag| {
        ag.kept.iter().any(|c| {
            matches!(c.kind, ClauseKind::Defence)
                && ((ag.side(&c.giver).contains(&a) && ag.side(&c.receiver).contains(&b))
                    || (ag.side(&c.giver).contains(&b) && ag.side(&c.receiver).contains(&a)))
        })
    })
}

/// Whether `t` has given its foreign policy to another (a subject: the Raj, a protectorate).
fn subject(world: &GameWorld, t: &str) -> bool {
    world.treaties.agreements.iter().any(|ag| {
        ag.kept
            .iter()
            .any(|c| matches!(c.kind, ClauseKind::ForeignPolicy) && ag.side(&c.giver).contains(&t))
    })
}

fn at_war_with(world: &GameWorld, a: u16, b: u16) -> bool {
    world.war.conflicts.wars.iter().any(|w| {
        (w.side_a.contains(&a) && w.side_b.contains(&b))
            || (w.side_a.contains(&b) && w.side_b.contains(&a))
    })
}

/// The alliances to sign this year, from the relations' measures.
pub fn pacts(
    setup: &AllianceSetup,
    world: &GameWorld,
    rel: &crate::relations::Relations,
) -> Vec<Pact> {
    let n = world.countries.len();
    let player = world
        .countries
        .iter()
        .position(|(id, _)| Some(id) == world.player)
        .map(|i| i as u16);
    let enemy = main_enemies(
        rel,
        n,
        setup.rules.hostility_min,
        &agenda_terms(setup, world),
    );
    let tag = |i: u16| {
        world
            .countries
            .iter()
            .nth(usize::from(i))
            .map(|(_, c)| c.tag.as_str())
    };
    let mil = &setup.shadow.military;
    let power = |i: u16| crate::war::crisis::combat_power(mil, &world.war, usize::from(i));
    let hostility = |a: u16, b: u16| rel.pair(a, b).map_or(0, |p| p.hostility);
    let view = view(setup, world, rel);
    // The candidate pairs, the most hostile to their enemy first.
    let mut cands: Vec<(i32, u16, u16, u16)> = Vec::new();
    for a in 0..n as u16 {
        let Some(e) = enemy[usize::from(a)] else {
            continue;
        };
        for b in a + 1..n as u16 {
            if enemy[usize::from(b)] != Some(e) || Some(a) == player || Some(b) == player {
                continue;
            }
            if b == e || a == e || at_war_with(world, a, b) {
                continue;
            }
            let (Some(ta), Some(tb)) = (tag(a), tag(b)) else {
                continue;
            };
            if bound(world, ta, tb) || subject(world, ta) || subject(world, tb) {
                continue;
            }
            cands.push((-(hostility(a, e) + hostility(b, e)), a, b, e));
        }
    }
    cands.sort();
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    for (_, a, b, e) in cands {
        if taken.contains(&a) || taken.contains(&b) {
            continue;
        }
        if power(e) <= Fixed::ZERO {
            continue;
        }
        let honours = |x: u16| {
            let y = if x == a { b } else { a };
            honours(setup, world, view.as_ref(), (x, y, e))
        };
        let can = |kind: DealKind, x: u16, y: u16| {
            (view.as_ref()).is_none_or(|v| v.judge(kind, x, y, Some(e)).is_ok())
        };
        if can(DealKind::Alliance, a, b) && honours(a) && honours(b) {
            taken.insert(a);
            taken.insert(b);
            out.push((a, b, e));
        }
    }
    out
}

/// FN15: an agreement the AI makes, by kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DealKind {
    /// Mutual defence (IA16).
    Alliance,
    /// `a` guarantees `b`'s borders.
    Guarantee,
    /// Mutual non-aggression.
    NonAggression,
}

/// FN15: an agreement to make: `a` proposes to `b`; `to_player`: `b` is the player and
/// answers at the table (else it is signed at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deal {
    pub a: u16,
    pub b: u16,
    pub kind: DealKind,
    pub to_player: bool,
}

/// Whether `a` and `b` already promise each other not to attack.
fn non_aggression(world: &GameWorld, a: &str, b: &str) -> bool {
    world.treaties.agreements.iter().any(|ag| {
        ag.kept.iter().any(|c| {
            matches!(c.kind, ClauseKind::NonAggression)
                && ag.side(&c.giver).contains(&a)
                && ag.side(&c.receiver).contains(&b)
        })
    })
}

/// Whether `a` already guarantees `b`'s borders, or defends it.
fn guarantees(world: &GameWorld, a: &str, b: &str) -> bool {
    world.treaties.agreements.iter().any(|ag| {
        ag.kept.iter().any(|c| {
            matches!(c.kind, ClauseKind::BorderGuarantee | ClauseKind::Defence)
                && ag.side(&c.giver).contains(&a)
                && ag.side(&c.receiver).contains(&b)
        })
    })
}

/// FN15: this year's agreements: IA16's alliances, the guarantees where only the stronger would
/// honour, the non-aggression pacts between hostile countries with other main enemies, and the
/// pairs with the player proposed to the player. Each country makes at most one a year.
pub fn deals(
    setup: &AllianceSetup,
    world: &GameWorld,
    rel: &crate::relations::Relations,
) -> Vec<Deal> {
    let n = world.countries.len();
    let player = world
        .countries
        .iter()
        .position(|(id, _)| Some(id) == world.player)
        .map(|i| i as u16);
    let min = setup.rules.hostility_min;
    let enemy = main_enemies(rel, n, min, &agenda_terms(setup, world));
    let tag = |i: u16| {
        world
            .countries
            .iter()
            .nth(usize::from(i))
            .map(|(_, c)| c.tag.as_str())
    };
    let mil = &setup.shadow.military;
    let power = |i: u16| crate::war::crisis::combat_power(mil, &world.war, usize::from(i));
    let hostility = |a: u16, b: u16| rel.pair(a, b).map_or(0, |p| p.hostility);
    let view = view(setup, world, rel);
    let free = |a: u16, b: u16| -> Option<(&str, &str)> {
        let (ta, tb) = (tag(a)?, tag(b)?);
        (!at_war_with(world, a, b) && !subject(world, ta) && !subject(world, tb))
            .then_some((ta, tb))
    };
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    // Against a common enemy: alliance, or guarantee by the stronger.
    let mut cands: Vec<(i32, u16, u16, u16)> = Vec::new();
    for a in 0..n as u16 {
        let Some(e) = enemy[usize::from(a)] else {
            continue;
        };
        for b in a + 1..n as u16 {
            if enemy[usize::from(b)] != Some(e) || b == e || a == e {
                continue;
            }
            if Some(a) == player && Some(b) == player {
                continue;
            }
            let Some((ta, tb)) = free(a, b) else {
                continue;
            };
            if bound(world, ta, tb) {
                continue;
            }
            cands.push((-(hostility(a, e) + hostility(b, e)), a, b, e));
        }
    }
    cands.sort();
    for (_, a, b, e) in cands {
        if taken.contains(&a) || taken.contains(&b) {
            continue;
        }
        if power(e) <= Fixed::ZERO {
            continue;
        }
        let honours = |x: u16| {
            let y = if x == a { b } else { a };
            honours(setup, world, view.as_ref(), (x, y, e))
        };
        let can = |kind: DealKind, x: u16, y: u16| {
            (view.as_ref()).is_none_or(|v| v.judge(kind, x, y, Some(e)).is_ok())
        };
        let (strong, weak) = if power(a) >= power(b) { (a, b) } else { (b, a) };
        let deal = match player {
            // With the player: the AI's side decides; the player answers.
            Some(p) if p == a || p == b => {
                let ai = if p == a { b } else { a };
                if can(DealKind::Alliance, ai, p) && honours(ai) {
                    Some(Deal {
                        a: ai,
                        b: p,
                        kind: DealKind::Alliance,
                        to_player: true,
                    })
                } else if ai == weak
                    && power(p) > power(ai)
                    && !guarantees(world, tag(p).unwrap_or(""), tag(ai).unwrap_or(""))
                    && can(DealKind::Guarantee, p, ai)
                {
                    // It asks the player's guarantee: the player gives it. Not of one as weak as
                    // itself (two countries without an army), nor one it already has.
                    Some(Deal {
                        a: p,
                        b: ai,
                        kind: DealKind::Guarantee,
                        to_player: true,
                    })
                } else {
                    None
                }
            }
            _ if can(DealKind::Alliance, a, b) && honours(a) && honours(b) => Some(Deal {
                a,
                b,
                kind: DealKind::Alliance,
                to_player: false,
            }),
            _ if can(DealKind::Guarantee, strong, weak) && honours(strong) => {
                let (ts, tw) = (tag(strong).unwrap_or(""), tag(weak).unwrap_or(""));
                (!guarantees(world, ts, tw)).then_some(Deal {
                    a: strong,
                    b: weak,
                    kind: DealKind::Guarantee,
                    to_player: false,
                })
            }
            _ => None,
        };
        if let Some(d) = deal {
            taken.insert(a);
            taken.insert(b);
            out.push(d);
        }
    }
    // Non-aggression: hostile, each with its main enemy elsewhere; the most hostile first.
    let mut pairs: Vec<(i32, u16, u16)> = rel
        .pairs
        .iter()
        .filter(|p| p.hostility >= min)
        .filter(|p| {
            let (ea, eb) = (enemy[usize::from(p.a)], enemy[usize::from(p.b)]);
            ea.is_some_and(|e| e != p.b) && eb.is_some_and(|e| e != p.a)
        })
        .map(|p| (-p.hostility, p.a.min(p.b), p.a.max(p.b)))
        .collect();
    pairs.sort();
    for (_, a, b) in pairs {
        if taken.contains(&a) || taken.contains(&b) {
            continue;
        }
        let Some((ta, tb)) = free(a, b) else {
            continue;
        };
        if non_aggression(world, ta, tb)
            || bound(world, ta, tb)
            || (view.as_ref())
                .is_some_and(|v| v.judge(DealKind::NonAggression, a, b, None).is_err())
        {
            continue;
        }
        let (a, b, to_player) = match player {
            Some(p) if p == a => (b, a, true),
            Some(p) if p == b => (a, b, true),
            _ => (a, b, false),
        };
        taken.insert(a);
        taken.insert(b);
        out.push(Deal {
            a,
            b,
            kind: DealKind::NonAggression,
            to_player,
        });
    }
    out
}

impl std::fmt::Debug for AllianceSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AllianceSetup")
            .field("rules", &self.rules)
            .finish_non_exhaustive()
    }
}

/// What the security of a pact between the player and another country is worth to the party of
/// account `v`, with the clause that gives it: the sovereignty the same clause costs it, and a
/// margin it would pay to have the pact. Only for a pact [`deals`] would propose between the two,
/// so what the AI proposes to the player it also accepts from it:
/// - the other's defence, with the same main enemy, when `party` would honour its own part;
/// - the other's guarantee of its borders, with the same main enemy, when the other is stronger;
/// - the other's non-aggression, when they are hostile and each has its main enemy elsewhere.
///
/// The margin is a point of sovereignty (`Weights::sovereignty_point` of its GDP) times its
/// hostility to its main enemy over 1000, less in proportion for a term shorter than the one the
/// AI proposes: DESIGN VALUE, between `hostility_min` (15 %) and the cap of one whole point.
///
/// Between two countries without a player there is no line: they sign by [`deals`] alone.
pub fn security(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    v: &crate::treaty::Valuation,
) -> Option<(usize, Fixed)> {
    let setup = cat.security.as_deref()?;
    let (Some(player), [a], [b]) = (player_ix(world), &p.side_a[..], &p.side_b[..]) else {
        return None;
    };
    let (own, other) = if *a == v.party { (a, b) } else { (b, a) };
    let index = |t: &str| {
        let i = world.countries.iter().position(|(_, c)| c.tag == t)?;
        u16::try_from(i).ok()
    };
    let (me, them) = (index(own)?, index(other)?);
    if *own != v.party || me == them || (me != player && them != player) {
        return None;
    }
    let members = crate::treaty::side_members;
    let promised = |kind: &ClauseKind| {
        p.clauses.iter().position(|c| {
            c.kind == *kind
                && members(&c.giver, p).contains(&other.as_str())
                && members(&c.receiver, p).contains(&own.as_str())
        })
    };
    let (ci, kind) = [
        ClauseKind::Defence,
        ClauseKind::BorderGuarantee,
        ClauseKind::NonAggression,
    ]
    .into_iter()
    .find_map(|k| Some((promised(&k)?, k)))?;
    let has = match kind {
        ClauseKind::Defence => bound(world, own, other),
        ClauseKind::BorderGuarantee => guarantees(world, other, own),
        _ => bound(world, own, other) || non_aggression(world, own, other),
    };
    if has || at_war_with(world, me, them) || subject(world, own) || subject(world, other) {
        return None;
    }
    let s = &*setup.shadow;
    let year = world.econ.history.last().map_or(1925, |h| h.year + 1);
    let rel = crate::relations::measure(&s.relations, &s.cat, world, s.table.as_deref(), year);
    let min = setup.rules.hostility_min;
    let hostility = |x: u16, y: u16| rel.pair(x, y).map_or(0, |q| q.hostility);
    let enemies = main_enemies(
        &rel,
        world.countries.len(),
        min,
        &agenda_terms(setup, world),
    );
    let (mine, theirs) = (enemies[usize::from(me)]?, enemies[usize::from(them)]?);
    let power = |i: u16| crate::war::crisis::combat_power(&s.military, &world.war, usize::from(i));
    let reach = view(setup, world, &rel);
    // What the other promises alone is a guarantee, whatever the clause.
    let mutual = members(&p.clauses[ci].giver, p).contains(&own.as_str());
    let pact = match kind {
        ClauseKind::NonAggression => DealKind::NonAggression,
        ClauseKind::Defence if mutual => DealKind::Alliance,
        _ => DealKind::Guarantee,
    };
    if (reach.as_ref()).is_some_and(|v| v.judge(pact, them, me, Some(mine)).is_err()) {
        return None;
    }
    let wanted = match kind {
        ClauseKind::NonAggression => hostility(me, them) >= min && mine != them && theirs != me,
        _ if mine != theirs || power(mine) <= Fixed::ZERO => false,
        ClauseKind::Defence => {
            !members(&p.clauses[ci].giver, p).contains(&own.as_str())
                || honours(setup, world, reach.as_ref(), (me, them, mine))
        }
        _ => power(them) > power(me),
    };
    if !wanted {
        return None;
    }
    let cost: Fixed = (v.lines.iter())
        .filter(|l| l.clause == ci && l.term == crate::treaty::ValueTerm::Sovereignty)
        .map(|l| l.value)
        .sum();
    let gdp = crate::treaty_table::Inputs::of(world).gdp;
    let point = gdp.get(own.as_str()).copied()? * cat.weights.sovereignty_point;
    let full = i64::from(setup.rules.term_years.max(1));
    let term = p.term_years.map_or(full, |t| i64::from(t).min(full));
    let threat = i64::from(hostility(me, mine).clamp(min, 1000));
    let margin = point.mul_ratio(threat * term, 1000 * full);
    Some((ci, margin - cost))
}

/// A pact on the player's table, in what the player asks of it: who promises whom, against whom,
/// and what the player could send today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub kind: DealKind,
    /// Whether `me` promises, and whether the other does.
    pub i_promise: bool,
    pub other_promises: bool,
    /// The main enemy of the player and of the other; the same one is why a defence is proposed.
    pub my_enemy: Option<crate::scenario::Tag>,
    pub its_enemy: Option<crate::scenario::Tag>,
    /// What `me` can send to the other, and the other to `me`.
    pub sends: crate::pact_reach::Arrival,
    pub receives: crate::pact_reach::Arrival,
}

/// Reads the pact in `p` for `me`, one of its two parties; `None` without one, or without the
/// AI's agreements.
pub fn offer(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal, me: &str) -> Option<Offer> {
    let setup = cat.security.as_deref()?;
    let reach = setup.reach.as_deref()?;
    let ([a], [b]) = (&p.side_a[..], &p.side_b[..]) else {
        return None;
    };
    let other = if a == me { b } else { a };
    let (kind, c) = [
        (DealKind::Alliance, ClauseKind::Defence),
        (DealKind::Guarantee, ClauseKind::BorderGuarantee),
        (DealKind::NonAggression, ClauseKind::NonAggression),
    ]
    .into_iter()
    .find_map(|(k, want)| Some((k, p.clauses.iter().find(|c| c.kind == want)?)))?;
    let index = |t: &str| {
        let i = world.countries.iter().position(|(_, c)| c.tag == t)?;
        u16::try_from(i).ok()
    };
    let (mi, oi) = (index(me)?, index(other)?);
    let s = &*setup.shadow;
    let year = world.econ.history.last().map_or(1925, |h| h.year + 1);
    let rel = crate::relations::measure(&s.relations, &s.cat, world, s.table.as_deref(), year);
    let enemies = main_enemies(
        &rel,
        world.countries.len(),
        setup.rules.hostility_min,
        &agenda_terms(setup, world),
    );
    let tag = |i: u16| {
        let e = enemies[usize::from(i)]?;
        let (_, c) = world.countries.iter().nth(usize::from(e))?;
        Some(c.tag.clone())
    };
    let gives = |t: &str| crate::treaty::side_members(&c.giver, p).contains(&t);
    let view = View::new(reach, world, &s.military, &rel);
    Some(Offer {
        kind,
        i_promise: gives(me),
        other_promises: gives(other),
        my_enemy: tag(mi),
        its_enemy: tag(oi),
        sends: view.arrival(mi, oi),
        receives: view.arrival(oi, mi),
    })
}

/// FN15: the agreement of a deal between `a` and `b`.
pub fn deal_proposal(rules: &AllianceRules, kind: DealKind, a: &str, b: &str) -> Proposal {
    let mut p = proposal(rules, a, b);
    match kind {
        DealKind::Alliance => {}
        DealKind::Guarantee => {
            p.clauses[0].kind = ClauseKind::BorderGuarantee;
            p.clauses[0].giver = Side::Senior;
            p.clauses[0].receiver = Side::Junior;
        }
        DealKind::NonAggression => p.clauses[0].kind = ClauseKind::NonAggression,
    }
    p
}

/// The mutual defence of `a` and `b`.
pub fn proposal(rules: &AllianceRules, a: &str, b: &str) -> Proposal {
    Proposal {
        side_a: vec![a.to_owned()],
        side_b: vec![b.to_owned()],
        clauses: vec![Clause {
            kind: ClauseKind::Defence,
            giver: Side::All,
            receiver: Side::All,
            until: None,
            note: None,
        }],
        term_years: Some(rules.term_years),
        notice_years: rules.notice_years,
    }
}

fn player_ix(world: &GameWorld) -> Option<u16> {
    world
        .countries
        .iter()
        .position(|(id, _)| Some(id) == world.player)
        .map(|i| i as u16)
}

/// The January step (`Switches::ai_alliance`).
pub struct AiAlliance {
    pub setup: Arc<AllianceSetup>,
}

impl System<GameWorld> for AiAlliance {
    type Changes = Vec<Deal>;

    fn name(&self) -> &'static str {
        "ai_alliance"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 6 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .read(crate::demography::DEMOGRAPHY)
            .read(crate::war::state::WAR)
            .read(crate::treaty_system::TREATIES)
            .write(crate::treaty_system::TREATIES)
            .write(crate::econ::week::ECON)
            .write(crate::borders::op::BORDERS)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        if ctx.date.month != 1 {
            return Vec::new();
        }
        let s = &*self.setup.shadow;
        let rel = crate::relations::measure(
            &s.relations,
            &s.cat,
            world,
            s.table.as_deref(),
            ctx.date.year,
        );
        if self.setup.more {
            deals(&self.setup, world, &rel)
        } else {
            pacts(&self.setup, world, &rel)
                .into_iter()
                .map(|(a, b, _)| Deal {
                    a,
                    b,
                    kind: DealKind::Alliance,
                    to_player: false,
                })
                .collect()
        }
    }

    fn apply(&self, ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        for Deal {
            a,
            b,
            kind,
            to_player,
        } in changes
        {
            let tag = |i: u16| {
                world
                    .countries
                    .iter()
                    .nth(usize::from(i))
                    .map(|(_, c)| c.tag.clone())
            };
            // Without the table the player could not answer: no proposal to it.
            if to_player && !self.setup.ask_player {
                continue;
            }
            let (Some(ta), Some(tb)) = (tag(a), tag(b)) else {
                continue;
            };
            let p = deal_proposal(&self.setup.rules, kind, &ta, &tb);
            // FN15: the player answers at the table; a proposal from the player's side (a
            // guarantee the AI asks of it) goes to the player too.
            let (from, to) =
                if to_player && kind == DealKind::Guarantee && Some(a) == player_ix(world) {
                    (tb.clone(), ta.clone())
                } else {
                    (ta.clone(), tb.clone())
                };
            let cat = &self.setup.clauses;
            if let Some(id) = crate::treaty_table::put(world, cat, &from, &to, p, ctx.date)
                && !to_player
            {
                crate::treaty_table::sign_now(world, &self.setup.clauses, id, ctx.date);
            }
        }
    }
}
