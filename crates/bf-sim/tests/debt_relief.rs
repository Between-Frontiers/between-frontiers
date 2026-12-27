//! `Switches::relief_small_loss` (docs/treaties.pt-BR.md, "O alívio com perda pequena"): France
//! takes a small loss on the Dawes debt from a Germany in strain.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::confidence::MarketConfidence;
use bf_sim::game::GameWorld;
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, DebtTerms, Proposal, Side};
use bf_sim::treaty_exec::{queue, settle};
use bf_sim::treaty_table::{ProposalAnswer, respond};
use laplace_schelling::Fixed;

const ON: &str = "negotiation,debt_worth_by_flow,relief_small_loss";

fn at(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// 1925, with a German debt service of `percent` of the revenue.
fn start(rules: &str, percent: i64) -> (GameWorld, ClauseCatalogue) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    let mut w = d.new_world();
    w.econ.ledger.year = 1925;
    let ger = at(&w, "GER");
    let service = w.econ.ledger.yearly_service(ger as u16, 1925);
    let m = &mut w.econ.markets[ger];
    m.money.debt_fx = Fixed::ZERO;
    m.money.exchange_rate = m.money.parity;
    m.budget.revenue_avg = service.mul_ratio(100, percent) / 52;
    let cat = d.rules().treaties.unwrap().clauses.clone().unwrap();
    (w, (*cat).clone())
}

/// Germany asks France for `years` without payments.
fn pause(w: &GameWorld, years: u16) -> Proposal {
    let (ger, fra) = (at(w, "GER") as u16, at(w, "FRA") as u16);
    let d = w
        .econ
        .ledger
        .debts
        .iter()
        .find(|d| d.debtor == ger && d.creditor == fra && d.treaty == "dawes_plan")
        .unwrap();
    Proposal {
        side_a: vec!["GER".into()],
        side_b: vec!["FRA".into()],
        clauses: vec![Clause {
            kind: ClauseKind::ReviseDebt {
                treaty: d.treaty.clone(),
                terms: DebtTerms {
                    principal: d.principal,
                    rate: d.rate,
                    annuity: d.annuity,
                    years: d.years_left,
                    currency: d.currency,
                    deferrable: d.deferrable,
                    transfer_cap: d.transfer_cap,
                    pledge: d.pledge,
                    contingent: d.contingent,
                    grace_years: years,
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

fn accepts(w: &GameWorld, cat: &ClauseCatalogue, years: u16) -> bool {
    respond(w, cat, &pause(w, years), "FRA", false).0 == ProposalAnswer::Accept
}

#[test]
fn only_a_small_loss_from_a_debtor_in_strain() {
    let (w, cat) = start(ON, 15);
    assert!(accepts(&w, &cat, 1), "about a twentieth");
    assert!(!accepts(&w, &cat, 3), "over a tenth");
    let (w, cat) = start(ON, 5);
    assert!(!accepts(&w, &cat, 1), "it pays with ease");
    for rules in [
        "negotiation,debt_worth_by_flow",
        "negotiation,relief_small_loss",
    ] {
        let (w, cat) = start(rules, 15);
        assert!(!accepts(&w, &cat, 1), "{rules}");
    }
}

/// The revision kept as a memory does not hold an agreement whose other clauses have ended.
#[test]
fn the_memory_of_a_relief_does_not_hold_an_agreement() {
    let (mut w, cat) = start(ON, 15);
    let mut p = pause(&w, 1);
    p.clauses.push(Clause {
        kind: ClauseKind::NonAggression,
        giver: Side::Junior,
        receiver: Side::Senior,
        until: Some("1927-01-01".into()),
        note: None,
    });
    let s = settle(&cat, &p, "agreement-0").unwrap();
    queue(&mut w, &s, 1925).unwrap();
    let a = w.treaties.agreements.last().unwrap();
    let (id, kept) = (a.id, a.kept.len());
    assert_eq!(kept, 2);
    assert!(!w.treaties.lapsed("1926-12-31").contains(&id));
    assert!(w.treaties.lapsed("1927-01-01").contains(&id));
}

#[test]
fn once_every_five_years_but_for_a_panic() {
    let (mut w, cat) = start(ON, 15);
    let s = settle(&cat, &pause(&w, 1), "agreement-0").unwrap();
    queue(&mut w, &s, 1925).unwrap();
    assert_eq!(w.treaties.agreements.last().unwrap().term_years, Some(5));
    w.econ.ledger.year = 1929;
    assert!(!accepts(&w, &cat, 1));
    w.treaties.expire(1930);
    w.econ.ledger.year = 1930;
    assert!(accepts(&w, &cat, 1));
    // A panic does not wait, and needs no high service.
    let (mut w, cat) = start(ON, 5);
    queue(&mut w, &s, 1925).unwrap();
    w.econ.ledger.year = 1926;
    assert!(!accepts(&w, &cat, 1));
    let n = w.econ.markets.len();
    w.confidence.markets = vec![MarketConfidence::default(); n];
    let ger = at(&w, "GER");
    w.confidence.markets[ger].bank = -700;
    assert!(accepts(&w, &cat, 1));
}
