//! AD1, the AI that asks its creditors for relief (`game::Switches::debtor_asks_relief`, with
//! `negotiation` and `relief_small_loss`; docs/treaties.pt-BR.md, "A IA que pede alívio").
//!
//! - In panic, in any month: a year without payments, the rest of the debt as it is.
//! - With a high service, in January: a lower yearly payment for longer. The cut is the smallest
//!   that brings the service back to `ReliefRule::service` of the revenue, or the largest one the
//!   creditor would take when that is too much for it.
//!
//! It asks only for what the creditor's own account at the table would accept. The brakes hold
//! with nothing kept in the world: one proposal at a time for a debt, none after a refusal while
//! the table remembers it (`treaty_table::COOLDOWN_MONTHS`), none for a debt already suspended;
//! the years between two reliefs are the creditor's ([`crate::debt_relief`]).

use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Date, Fixed};

use crate::debt_relief::{ReliefRule, Strain, rule, strain};
use crate::game::GameWorld;
use crate::scenario::Tag;
use crate::treaty::{
    Clause, ClauseCatalogue, ClauseKind, DebtTerms, InterstateDebt, Proposal, Side,
};
use crate::treaty_table::{Outcome, ProposalAnswer, respond};

/// The longest term the catalogue takes (`years` of `revise_debt` in `clauses.ron`).
const MAX_YEARS: u16 = 99;

/// A request to put on the table: debtor, creditor, what.
type Ask = (Tag, Tag, Proposal);

/// The years `annuity` takes to pay the principal of `d`, never fewer than it has left.
fn term(d: &InterstateDebt, annuity: Fixed) -> u16 {
    let mut left = d.principal;
    let mut years = 0;
    while left > Fixed::ZERO && years < MAX_YEARS {
        left -= annuity - left * d.rate;
        years += 1;
    }
    years.max(d.years_left).min(MAX_YEARS)
}

/// `d` with another payment and term, or `grace` years without service.
fn revision(
    debtor: &Tag,
    creditor: &Tag,
    d: &InterstateDebt,
    terms: (Fixed, u16, u16),
) -> Proposal {
    let (annuity, years, grace_years) = terms;
    Proposal {
        side_a: vec![debtor.clone()],
        side_b: vec![creditor.clone()],
        clauses: vec![Clause {
            kind: ClauseKind::ReviseDebt {
                treaty: d.treaty.clone(),
                terms: DebtTerms {
                    principal: d.principal,
                    rate: d.rate,
                    annuity,
                    years,
                    currency: d.currency,
                    deferrable: d.deferrable,
                    transfer_cap: d.transfer_cap,
                    pledge: d.pledge,
                    contingent: d.contingent,
                    grace_years,
                },
            },
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    }
}

/// Whether the table holds a request of `debtor` to `creditor` for the debt of `treaty`, or
/// remembers one that failed.
fn asked(world: &GameWorld, debtor: &str, creditor: &str, treaty: &str) -> bool {
    let this = |from: &str, to: &str, p: &Proposal| {
        // A counterproposal comes from the other side.
        ((from == debtor && to == creditor) || (from == creditor && to == debtor))
            && p.clauses
                .iter()
                .any(|c| matches!(&c.kind, ClauseKind::ReviseDebt { treaty: t, .. } if t == treaty))
    };
    let table = &world.treaties.table;
    table.open.iter().any(|p| this(&p.from, &p.to, &p.proposal))
        || table.closed.iter().any(|c| {
            matches!(
                c.outcome,
                Outcome::Refused(_) | Outcome::Lapsed | Outcome::Failed(_)
            ) && this(&c.from, &c.to, &c.proposal)
        })
}

/// The share of its payments between governments, in thousandths, that brings the service of
/// country `at` back to the rule's share of its revenue. Zero when its market debt alone is over.
fn needed(world: &GameWorld, rule: &ReliefRule, at: usize) -> Option<i64> {
    let purse = crate::debt_worth::Purse::of(world.econ.markets.get(at)?);
    let ledger = &world.econ.ledger;
    let states = ledger.yearly_service(at as u16, ledger.year);
    let room = (purse.revenue * rule.service - purse.market_service).max(Fixed::ZERO);
    (states > room).then(|| room.mul_div(Fixed::from_int(1000), states).to_int_floor())
}

/// What `debtor` asks of the creditor of `d`, or `None` when it would take nothing useful.
fn request(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    d: &InterstateDebt,
    (debtor, creditor): (&Tag, &Tag),
    why: Strain,
    needed: Option<i64>,
) -> Option<Proposal> {
    let takes = |p: &Proposal| respond(world, cat, p, creditor, false).0 == ProposalAnswer::Accept;
    if why == Strain::Panic {
        let p = revision(debtor, creditor, d, (d.annuity, d.years_left, 1));
        return takes(&p).then_some(p);
    }
    // The payment never goes below the interest: the ledger charges it anyway.
    let interest = d.principal * d.rate;
    let at = |share: i64| {
        let annuity = d.annuity.mul_ratio(share, 1000).max(interest);
        (annuity > Fixed::ZERO && annuity < d.annuity)
            .then(|| revision(debtor, creditor, d, (annuity, term(d, annuity), 0)))
    };
    let taken = |share: i64| at(share).filter(&takes);
    let (mut low, mut high) = (needed?, 1000);
    if let Some(p) = taken(low) {
        return Some(p);
    }
    let mut best = None;
    while high - low > 1 {
        let mid = low + (high - low) / 2;
        match taken(mid) {
            Some(p) => (high, best) = (mid, Some(p)),
            None => low = mid,
        }
    }
    best
}

/// The requests of the month, in the order of the ledger.
pub fn requests(world: &GameWorld, cat: &ClauseCatalogue, date: Date) -> Vec<Ask> {
    let Some(rule) = rule(cat) else {
        return Vec::new();
    };
    let ledger = &world.econ.ledger;
    let tags: Vec<&Tag> = world.countries.iter().map(|(_, c)| &c.tag).collect();
    let player = world
        .player
        .and_then(|id| world.countries.iter().position(|(c, _)| c == id));
    // The strain of each debtor, read once.
    let mut read = std::collections::BTreeMap::new();
    let mut out = Vec::new();
    for d in &ledger.debts {
        let at = usize::from(d.debtor);
        if !d.is_open()
            || d.years_left == 0
            || d.principal <= Fixed::ZERO
            || d.suspended_until >= ledger.year
            || player == Some(at)
            || world.war.conflicts.at_war(d.debtor, d.creditor)
        {
            continue;
        }
        let (why, needed) = *read.entry(at).or_insert_with(|| {
            let why = strain(world, rule, at).filter(|s| *s == Strain::Panic || date.month == 1);
            let needed = why.and_then(|_| needed(world, rule, at));
            (why, needed)
        });
        let (Some(why), Some(debtor), Some(creditor)) =
            (why, tags.get(at), tags.get(usize::from(d.creditor)))
        else {
            continue;
        };
        // A revision writes the same terms on every line of the treaty between the two.
        let lines = ledger
            .debts
            .iter()
            .filter(|o| o.debtor == d.debtor && o.creditor == d.creditor && o.treaty == d.treaty);
        if lines.count() > 1 || asked(world, debtor, creditor, &d.treaty) {
            continue;
        }
        if let Some(p) = request(world, cat, d, (debtor, creditor), why, needed) {
            out.push(((*debtor).clone(), (*creditor).clone(), p));
        }
    }
    out
}

/// The monthly step, before the week's answers.
pub struct ReliefAsks {
    pub clauses: Arc<ClauseCatalogue>,
}

impl System<GameWorld> for ReliefAsks {
    type Changes = Vec<Ask>;

    fn name(&self) -> &'static str {
        "relief_asks"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 7 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::war::state::WAR)
            .read(crate::treaty_system::TREATIES)
            .write(crate::treaty_system::TREATIES)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        requests(world, &self.clauses, ctx.date)
    }

    fn apply(&self, ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        for (from, to, p) in changes {
            let by_date = self.clauses.even_peace;
            let table = &mut world.treaties.table;
            table.propose_by(&from, &to, p, ctx.date, by_date);
        }
    }
}
