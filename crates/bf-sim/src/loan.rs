//! What a loan between governments is worth at the table (docs/treaties.pt-BR.md, "Empréstimo
//! entre governos"): a debt clause whose creditor pays the debtor in the same proposal.
//!
//! - Who lends brings what the ledger will pay ([`crate::debt_worth`]) to today at its own market
//!   rate plus the loss it expects: the yearly chance of a default ([`LoanRule`]) times what a
//!   default writes off.
//! - Who borrows counts what it will pay at the rate the market asks of it: the alternative.
//! - A government no player leads lends nothing to a debtor out of the market, or whose service
//!   is past what the game defaults on, unless the same proposal lowers that service.
//!
//! An indemnity, a reparation and any debt between countries at war keep the account of
//! [`crate::treaty::evaluate`].

use laplace_schelling::Fixed;
use serde::{Deserialize, Serialize};

use crate::debt_worth::{Line, Purse, worth};
use crate::econ::money::{DEFAULT_LIMIT, HAIRCUT, INTEREST_LIMIT};
use crate::game::GameWorld;
use crate::treaty::{
    ClauseCatalogue, ClauseKind, DebtTerms, Proposal, Side, ValueLine, ValueTerm, level_annuity,
    side_members,
};
use crate::treaty_table::Inputs;

/// The highest yearly rate [`rate_wanted`] looks for: past it no rate is worth the risk.
const HIGHEST: Fixed = Fixed::from_raw(500);

/// The loan rule of `clauses.ron`; without it a loan counts as any other debt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoanRule {
    /// The yearly chance of a new default for each past default a country is remembered for
    /// (`Money::default_history`).
    pub chance: Fixed,
    /// The most past defaults that count.
    pub history: Fixed,
}

/// One loan of a proposal: the debt clause, who owes and who lends (country indices).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loan {
    pub clause: usize,
    pub debtor: u16,
    pub creditor: u16,
}

/// Why a country does not lend, whatever the rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Barred {
    /// The debtor defaulted and foreign lenders come back only in this year.
    Excluded { until: i32 },
    /// The debtor's foreign-currency service is past the share of revenue the game defaults on:
    /// both in percent.
    Service { share: Fixed, limit: Fixed },
    /// Its interest is past the share of revenue that crushes it: both in percent.
    Interest { share: Fixed, limit: Fixed },
}

fn index_of(world: &GameWorld, t: &str) -> Option<u16> {
    world
        .countries
        .iter()
        .position(|(_, c)| c.tag == t)
        .map(|i| i as u16)
}

fn only<'a>(side: &'a Side, p: &'a Proposal) -> Option<&'a str> {
    match side_members(side, p)[..] {
        [t] => Some(t),
        _ => None,
    }
}

fn terms_of(p: &Proposal, clause: usize) -> Option<&DebtTerms> {
    match &p.clauses.get(clause)?.kind {
        ClauseKind::Debt { terms } => terms.as_ref(),
        _ => None,
    }
}

/// What `from` pays `to` at sight in `p`, in the clauses with one country on each side.
fn paid(p: &Proposal, from: &str, to: &str) -> Fixed {
    p.clauses
        .iter()
        .filter_map(|c| match &c.kind {
            ClauseKind::Payment { amount }
                if only(&c.giver, p) == Some(from) && only(&c.receiver, p) == Some(to) =>
            {
                Some(*amount)
            }
            _ => None,
        })
        .sum()
}

/// The loans of `p`: a debt between one debtor and one creditor, not at war with each other, with
/// the creditor paying the debtor more at sight than it gets back.
pub fn loans(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal) -> Vec<Loan> {
    if cat.loan.is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (clause, c) in p.clauses.iter().enumerate() {
        if terms_of(p, clause).is_none() {
            continue;
        }
        let (Some(owes), Some(lends)) = (only(&c.giver, p), only(&c.receiver, p)) else {
            continue;
        };
        if paid(p, lends, owes) <= paid(p, owes, lends) {
            continue;
        }
        if let (Some(debtor), Some(creditor)) = (index_of(world, owes), index_of(world, lends))
            && debtor != creditor
            && !world.war.conflicts.at_war(debtor, creditor)
        {
            out.push(Loan {
                clause,
                debtor,
                creditor,
            });
        }
    }
    out
}

fn new_line(t: &DebtTerms) -> Line {
    Line {
        principal: t.principal,
        rate: t.rate,
        annuity: t.annuity,
        cap: None,
        arrears: Fixed::ZERO,
        years: t.years,
        paused: t.grace_years,
        steps: Vec::new(),
    }
}

/// The rate, as a fraction, the market asks of country `i` in foreign currency.
fn market_rate(world: &GameWorld, i: u16) -> Fixed {
    let m = world.econ.markets.get(usize::from(i));
    m.map_or(Fixed::ZERO, |m| m.money.fx_rate / 100)
}

/// The yearly rate `creditor` discounts what `debtor` promises at.
fn asked_rate(world: &GameWorld, rule: &LoanRule, creditor: u16, debtor: u16) -> Fixed {
    let past = world
        .econ
        .markets
        .get(usize::from(debtor))
        .map_or(Fixed::ZERO, |m| m.money.default_history);
    market_rate(world, creditor) + past.min(rule.history) * rule.chance * HAIRCUT
}

/// What the loans of `p` are worth to `party`, by clause: what it counts and, for the creditor,
/// what the debtor's broken word takes from it.
fn prices(
    world: &GameWorld,
    rule: &LoanRule,
    inputs: &Inputs,
    loans: &[Loan],
    p: &Proposal,
    party: u16,
    debt_offer_terms: bool,
) -> Vec<(usize, Fixed, Fixed)> {
    let tag = |i: u16| {
        world
            .countries
            .iter()
            .nth(usize::from(i))
            .map(|(_, c)| &c.tag)
    };
    let mut out = Vec::new();
    for l in loans {
        let Some(terms) = terms_of(p, l.clause) else {
            continue;
        };
        let market = world.econ.markets.get(usize::from(l.debtor));
        let offered = |t: &DebtTerms| {
            let mut line = new_line(t);
            if debt_offer_terms {
                line.cap = t.transfer_cap.map(|share| {
                    market.map_or(Fixed::ZERO, |m| crate::treaty::annual_cap(m, share))
                });
            }
            line
        };
        if l.debtor == party {
            let own = worth(&[offered(terms)], None, market_rate(world, party));
            out.push((l.clause, -own[0], Fixed::ZERO));
        } else if l.creditor == party
            && let Some(debtor) = tag(l.debtor)
        {
            // Every line of the debtor, with all it would owe by `p`: the default limit looks at
            // them together.
            let mut lines: Vec<Line> = inputs
                .debts
                .iter()
                .filter(|d| d.debtor == *debtor)
                .map(|d| d.line.clone())
                .collect();
            let mut at = 0;
            for o in loans.iter().filter(|o| o.debtor == l.debtor) {
                if o.clause == l.clause {
                    at = lines.len();
                }
                lines.extend(terms_of(p, o.clause).map(offered));
            }
            let value = worth(
                &lines,
                market.map(Purse::of),
                asked_rate(world, rule, party, l.debtor),
            )[at];
            let breaches = match (
                world.treaties.reputation.get(debtor),
                inputs.gdp.get(debtor),
            ) {
                (Some(r), Some(y)) if *y > Fixed::ZERO => r.general / *y,
                _ => Fixed::ZERO,
            };
            let kept = (Fixed::ONE - breaches).clamp(Fixed::ZERO, Fixed::ONE);
            out.push((l.clause, value, value * kept - value));
        }
    }
    out
}

/// Puts the price of the loans of `p` in the account of `party`, in the place of what
/// [`crate::treaty::evaluate`] gives a debt.
pub(crate) fn reprice(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    inputs: &Inputs,
    p: &Proposal,
    party: &str,
    lines: &mut Vec<ValueLine>,
) {
    let Some(rule) = &cat.loan else {
        return;
    };
    let loans = loans(world, cat, p);
    let Some(me) = index_of(world, party).filter(|_| !loans.is_empty()) else {
        return;
    };
    for (clause, money, trust) in prices(world, rule, inputs, &loans, p, me, cat.debt_offer_terms) {
        lines.retain(|l| l.clause != clause || l.term != ValueTerm::Trust);
        for l in lines
            .iter_mut()
            .filter(|l| l.clause == clause && l.term == ValueTerm::Money && l.dormant.is_none())
        {
            l.value = money;
        }
        if trust < Fixed::ZERO {
            lines.push(ValueLine {
                clause,
                term: ValueTerm::Trust,
                value: trust,
                dormant: None,
            });
        }
    }
}

/// What `line` takes in a year, its pause aside.
fn yearly(line: &Line) -> Fixed {
    if line.years == 0 {
        return Fixed::ZERO;
    }
    let interest = line.principal * line.rate;
    line.annuity.max(interest).min(line.principal + interest) + line.arrears
}

/// Whether `p` leaves `debtor` paying less a year than today: the lines it revises against the
/// loans it makes. A pause does not count as less.
fn lowers_service(inputs: &Inputs, loans: &[Loan], p: &Proposal, debtor: u16, tag: &str) -> bool {
    let mut now = Fixed::ZERO;
    let mut then = Fixed::ZERO;
    for d in inputs.debts.iter().filter(|d| d.debtor == tag) {
        let mut line = d.line.clone();
        now += yearly(&line);
        for c in &p.clauses {
            if let ClauseKind::ReviseDebt { treaty, terms } = &c.kind
                && *treaty == d.treaty
                && side_members(&c.giver, p).contains(&d.creditor.as_str())
                && side_members(&c.receiver, p).contains(&tag)
            {
                line = line.revised(terms);
            }
        }
        then += yearly(&line);
    }
    for l in loans.iter().filter(|l| l.debtor == debtor) {
        then += terms_of(p, l.clause).map_or(Fixed::ZERO, |t| yearly(&new_line(t)));
    }
    then < now
}

/// The first loan of `p` that `party` would make to a debtor nobody lends to, and why.
pub fn barred(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
) -> Option<(usize, Barred)> {
    let loans = loans(world, cat, p);
    let me = index_of(world, party).filter(|_| !loans.is_empty())?;
    let inputs = Inputs::with(world, cat);
    let year = world.econ.ledger.year;
    let hundred = Fixed::from_int(100);
    loans.iter().filter(|l| l.creditor == me).find_map(|l| {
        let m = world.econ.markets.get(usize::from(l.debtor))?;
        let purse = Purse::of(m);
        let owed = world.econ.ledger.yearly_service(l.debtor, year);
        let service = if purse.revenue > Fixed::ZERO {
            (purse.market_service + owed).mul_div(hundred, purse.revenue)
        } else {
            Fixed::ZERO
        };
        let revenue = m.budget.revenue_avg;
        let interest = if revenue > Fixed::ZERO {
            let ex = m.money.real_exchange();
            let treaties = (owed / 52).mul_div(ex, crate::econ::money::INDEX_BASE);
            (m.budget.interest + treaties).mul_div(hundred, revenue)
        } else {
            Fixed::ZERO
        };
        let crushing = INTEREST_LIMIT * hundred;
        let why = if m.money.excluded_until > year {
            Barred::Excluded {
                until: m.money.excluded_until,
            }
        } else if service > DEFAULT_LIMIT {
            Barred::Service {
                share: service,
                limit: DEFAULT_LIMIT,
            }
        } else if interest > crushing {
            Barred::Interest {
                share: interest,
                limit: crushing,
            }
        } else {
            return None;
        };
        let (_, debtor) = world.countries.iter().nth(usize::from(l.debtor))?;
        (!lowers_service(&inputs, &loans, p, l.debtor, &debtor.tag)).then_some((l.clause, why))
    })
}

/// `p` with loan clause `clause` at `rate`, paid in equal yearly payments.
pub fn at_rate(p: &Proposal, clause: usize, rate: Fixed) -> Proposal {
    let mut q = p.clone();
    if let ClauseKind::Debt { terms: Some(t) } = &mut q.clauses[clause].kind {
        t.rate = rate;
        let yearly = level_annuity(t.principal.to_f64_lossy(), rate.to_f64_lossy(), t.years);
        t.annuity = Fixed::from_f64_lossy(yearly);
    }
    q
}

/// The rate of the catalogue's debt clause: its step and its highest.
fn rate_limit(cat: &ClauseCatalogue) -> Option<(Fixed, Fixed)> {
    let l = (cat.get("debt")?.limits.iter()).find(|l| l.param == "rate")?;
    (l.step > Fixed::ZERO).then_some((l.step, l.max))
}

/// Whether the table takes a debt at `rate`.
pub fn within_limit(cat: &ClauseCatalogue, rate: Fixed) -> bool {
    rate_limit(cat).is_none_or(|(_, max)| rate <= max)
}

/// The rate at which `party` would sign the first loan of `p` it is in, all the rest as it is: the
/// lowest above today's for who lends, the highest below it for who borrows. `None`: no loan, or
/// no rate does it. `total`: its balance for `p` as it stands, `bonus` and all. The rate may be
/// past the table's limit ([`within_limit`]).
pub fn rate_wanted(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
    total: Fixed,
) -> Option<(usize, Fixed)> {
    let rule = cat.loan.as_ref()?;
    let loans = loans(world, cat, p);
    let me = index_of(world, party).filter(|_| !loans.is_empty())?;
    let ours = loans.iter().find(|l| l.creditor == me || l.debtor == me)?;
    let inputs = Inputs::with(world, cat);
    let of_loans = |q: &Proposal| -> Fixed {
        prices(world, rule, &inputs, &loans, q, me, cat.debt_offer_terms)
            .iter()
            .map(|(_, money, trust)| *money + *trust)
            .sum()
    };
    let rest = total - of_loans(p);
    let (step, _) = rate_limit(cat)?;
    let now = terms_of(p, ours.clause)?.rate;
    let steps = now.raw() / step.raw();
    let rate = |k: i64| Fixed::from_raw(k * step.raw());
    let signs = |r: &Fixed| rest + of_loans(&at_rate(p, ours.clause, *r)) > Fixed::ZERO;
    let found = if ours.creditor == me {
        (steps + 1..=HIGHEST.raw() / step.raw())
            .map(rate)
            .find(signs)
    } else {
        (0..=steps).rev().map(rate).filter(|r| *r < now).find(signs)
    };
    found.map(|r| (ours.clause, r))
}

/// `q`, which is `p` with what `payer` gives brought down to its cash
/// (`treaty_table::within_cash`), with its loans brought down as much: it lends what it has.
pub(crate) fn scaled(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    mut q: Proposal,
    payer: &str,
) -> Proposal {
    let loans = loans(world, cat, p);
    let Some(me) = index_of(world, payer) else {
        return q;
    };
    for l in loans.iter().filter(|l| l.creditor == me) {
        let c = &p.clauses[l.clause];
        let Some(debtor) = only(&c.giver, p) else {
            continue;
        };
        let (asked, left) = (paid(p, payer, debtor), paid(&q, payer, debtor));
        // Payments left without money are gone from `q`: the loan is found by what it says.
        if left < asked
            && let Some(at) = q.clauses.iter().position(|x| x == c)
        {
            if left <= Fixed::ZERO {
                q.clauses.remove(at);
            } else if let ClauseKind::Debt { terms: Some(t) } = &mut q.clauses[at].kind {
                t.principal = t.principal.mul_div(left, asked);
                t.annuity = t.annuity.mul_div(left, asked);
            }
        }
    }
    q
}
