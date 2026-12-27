//! AD4, the small loss a creditor takes to ease a debtor (`game::Switches::relief_small_loss`,
//! docs/treaties.pt-BR.md, "O alívio com perda pequena"): on top of the account of
//! `treaty_table`, a revision that costs up to [`ReliefRule::loss`] of what the debt is worth
//! does not weigh against the proposal, when the debtor's service is high or it is in panic, once
//! every [`ReliefRule::years`] years; a panic does not wait.
//!
//! The memory of the last relief is the agreement itself: while the switch is on,
//! `treaty_exec::settle` keeps the clause of the revision in it. The save format is the same.

use std::collections::BTreeSet;

use laplace_schelling::Fixed;
use serde::{Deserialize, Serialize};

use crate::game::GameWorld;
use crate::treaty::{ClauseCatalogue, ClauseKind, Proposal, revision_value, side_members};
use crate::treaty_table::Inputs;

/// The rule's numbers (`relief` in `data/diplomacy/clauses.ron`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReliefRule {
    /// Loss the creditor takes, as a share of what the debt is worth today.
    pub loss: Fixed,
    /// The service is high above this share of the debtor's yearly revenue.
    pub service: Fixed,
    /// Years between two reliefs of the same debt.
    pub years: u16,
    /// The debtor is in panic when its investors' or its banks' confidence is at this level or
    /// below, −1000 to 1000.
    pub panic: i32,
}

/// The rule in force: `None` without the switch or without `debt_worth_by_flow`.
pub fn rule(cat: &ClauseCatalogue) -> Option<&ReliefRule> {
    cat.relief.as_ref().filter(|_| cat.debt_flow.is_some())
}

/// Why a debtor may ask its creditor for a loss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strain {
    HighService,
    Panic,
}

/// The strain of country `at` (`None`: it pays with ease).
pub fn strain(world: &GameWorld, rule: &ReliefRule, at: usize) -> Option<Strain> {
    let shaken = |c: &crate::econ::confidence::MarketConfidence| c.investor.min(c.bank);
    if world
        .confidence
        .markets
        .get(at)
        .is_some_and(|c| shaken(c) <= rule.panic)
    {
        return Some(Strain::Panic);
    }
    let purse = crate::debt_worth::Purse::of(world.econ.markets.get(at)?);
    let ledger = &world.econ.ledger;
    let service = purse.market_service + ledger.yearly_service(at as u16, ledger.year);
    (purse.revenue > Fixed::ZERO && service > purse.revenue * rule.service)
        .then_some(Strain::HighService)
}

/// Whether `creditor` signed a revision of its debt of `treaty` with `debtor` in the last
/// `years`.
fn eased(world: &GameWorld, creditor: &str, debtor: &str, treaty: &str, years: u16) -> bool {
    let t = &world.treaties;
    t.agreements
        .iter()
        .chain(&t.ended)
        .filter(|a| a.signed + i32::from(years) > world.econ.ledger.year)
        .any(|a| {
            a.kept.iter().any(|c| {
                matches!(&c.kind, ClauseKind::ReviseDebt { treaty: key, .. } if key == treaty)
                    && a.side(&c.giver).contains(&creditor)
                    && a.side(&c.receiver).contains(&debtor)
            })
        })
}

/// What the account of `party`, creditor of a debt `p` revises, does not count against it: the
/// loss of the revision, up to the rule's share, and one thousandth, so that a proposal whose
/// only cost is that loss is accepted. Zero without the switch or `debt_worth_by_flow`.
pub fn tolerated(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal, party: &str) -> Fixed {
    let Some(rule) = rule(cat) else {
        return Fixed::ZERO;
    };
    let mut total = Fixed::ZERO;
    let mut seen = BTreeSet::new();
    let mut read = None;
    for c in &p.clauses {
        let ClauseKind::ReviseDebt { treaty, terms } = &c.kind else {
            continue;
        };
        if !side_members(&c.giver, p).contains(&party) {
            continue;
        }
        let i = read.get_or_insert_with(|| Inputs::with(world, cat));
        let inputs = i.eval(world);
        for debtor in side_members(&c.receiver, p) {
            // The same debt revised twice in one treaty is eased once.
            if debtor == party || !seen.insert((treaty.as_str(), debtor)) {
                continue;
            }
            let Some(at) = world.countries.iter().position(|(_, c)| c.tag == debtor) else {
                continue;
            };
            let allowed = match strain(world, rule, at) {
                None => false,
                Some(Strain::Panic) => true,
                Some(Strain::HighService) => !eased(world, party, debtor, treaty, rule.years),
            };
            let loss = -revision_value(&inputs, party, debtor, treaty, terms);
            if allowed && loss > Fixed::ZERO {
                let worth = crate::treaty::debt_value(&inputs, party, debtor, treaty);
                total += loss.min(worth * rule.loss);
            }
        }
    }
    if total > Fixed::ZERO {
        total + Fixed::EPSILON
    } else {
        total
    }
}
