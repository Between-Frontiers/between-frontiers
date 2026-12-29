//! `Switches::relief_small_loss` (docs/treaties.pt-BR.md, "O alívio com perda pequena"): France
//! takes a small loss on the Dawes debt from a Germany in strain.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::confidence::MarketConfidence;
use bf_sim::game::{GameWorld, Session};
use bf_sim::relief_ask::requests;
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, DebtTerms, Proposal, Side};
use bf_sim::treaty_exec::{queue, settle};
use bf_sim::treaty_table::{ProposalAnswer, respond, week_with};
use laplace_schelling::{Date, Fixed};

const ON: &str = "negotiation,debt_worth_by_flow,relief_small_loss";
const ASKS: &str = "negotiation,debt_worth_by_flow,relief_small_loss,debtor_asks_relief";

fn at(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// 1925, with a German debt service of `percent` of the revenue.
fn start(rules: &str, percent: i64) -> (GameWorld, ClauseCatalogue) {
    start_of(&load(rules), percent)
}

fn load(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

fn start_of(d: &GameData, percent: i64) -> (GameWorld, ClauseCatalogue) {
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
    queue(&mut w, &cat, &s, 1925).unwrap();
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
    queue(&mut w, &cat, &s, 1925).unwrap();
    assert_eq!(w.treaties.agreements.last().unwrap().term_years, Some(5));
    w.econ.ledger.year = 1929;
    assert!(!accepts(&w, &cat, 1));
    w.treaties.expire(1930);
    w.econ.ledger.year = 1930;
    assert!(accepts(&w, &cat, 1));
    // A panic does not wait, and needs no high service.
    let (mut w, cat) = start(ON, 5);
    queue(&mut w, &cat, &s, 1925).unwrap();
    w.econ.ledger.year = 1926;
    assert!(!accepts(&w, &cat, 1));
    panic_in_germany(&mut w);
    assert!(accepts(&w, &cat, 1));
}

fn panic_in_germany(w: &mut GameWorld) {
    let n = w.econ.markets.len();
    w.confidence.markets = vec![MarketConfidence::default(); n];
    let ger = at(w, "GER");
    w.confidence.markets[ger].bank = -700;
}

/// What Germany asks on `date`: each creditor and the terms.
fn german(w: &GameWorld, cat: &ClauseCatalogue, date: Date) -> Vec<(String, DebtTerms)> {
    requests(w, cat, date)
        .into_iter()
        .filter(|(from, _, _)| from == "GER")
        .map(|(_, to, p)| match &p.clauses[0].kind {
            ClauseKind::ReviseDebt { terms, .. } => (to, terms.clone()),
            other => panic!("{other:?}"),
        })
        .collect()
}

const JANUARY: Date = Date::new(1925, 1, 7);
const JUNE: Date = Date::new(1925, 6, 7);

/// The game's own steps: in a panic Germany asks, its creditors sign, and nothing is due for the
/// rest of the year. With the switch off nobody asks.
#[test]
fn a_debtor_in_panic_asks_and_is_eased() {
    for (rules, eased) in [(ASKS, true), (ON, false)] {
        let d = load(rules);
        let (mut w, _) = start_of(&d, 5);
        panic_in_germany(&mut w);
        let mut s = Session::new(w, 1925, Date::new(1925, 6, 1), 2, Some(d.rules()));
        s.sim.run_until(Date::new(1925, 7, 14));
        let w = s.world();
        let ger = at(w, "GER") as u16;
        let owed: Vec<_> = (w.econ.ledger.debts.iter())
            .filter(|d| d.debtor == ger && d.treaty == "dawes_plan")
            .collect();
        assert!(!owed.is_empty());
        for d in &owed {
            assert_eq!(d.suspended_until == 1925, eased, "{rules} {}", d.creditor);
        }
        // Once: the debt already suspended is not asked for again in July.
        let signed = (w.treaties.agreements.iter())
            .filter(|a| a.key.starts_with("agreement-") && a.side_a == ["GER"])
            .count();
        assert_eq!(signed, if eased { owed.len() } else { 0 });
    }
}

/// A service a little over the limit comes back to it, with the same principal over more years;
/// a very high one falls as far as the creditors take. Only in January, and not with ease.
#[test]
fn a_high_service_asks_for_a_lower_payment_for_longer() {
    for percent in [11, 15] {
        let (mut w, cat) = start(ASKS, percent);
        let ger = at(&w, "GER") as u16;
        let before = w.econ.ledger.yearly_service(ger, 1925);
        assert!(german(&w, &cat, JUNE).is_empty());
        let asked = german(&w, &cat, JANUARY);
        assert!(!asked.is_empty());
        for (to, t) in &asked {
            let c = at(&w, to) as u16;
            let d = (w.econ.ledger.debts.iter())
                .find(|d| d.debtor == ger && d.creditor == c && d.annuity > t.annuity)
                .unwrap();
            assert_eq!((t.principal, t.grace_years), (d.principal, 0), "{to}");
            assert!(t.years >= d.years_left, "{to}");
        }
        for (from, to, p) in requests(&w, &cat, JANUARY) {
            w.treaties.table.propose(&from, &to, p, JANUARY);
        }
        week_with(&mut w, &cat, Date::new(1925, 1, 12), false);
        let after = w.econ.ledger.yearly_service(ger, 1925);
        let limit = before.mul_ratio(10, percent);
        println!("{percent}: {before} -> {after}, limit {limit}");
        assert!(after < before);
        // The revenue of the test is rounded: a thousandth.
        assert_eq!(after <= limit.mul_ratio(1001, 1000), percent == 11);
        // The next year the same debts wait for the five years.
        w.econ.ledger.year = 1926;
        assert!(german(&w, &cat, Date::new(1926, 1, 7)).is_empty());
    }
    let (w, cat) = start(ASKS, 5);
    assert!(german(&w, &cat, JANUARY).is_empty());
}

/// A player that owes is not asked for by the rule; a player that is owed answers by itself, and
/// a refusal is not followed by another request while the table remembers it.
#[test]
fn the_player_answers_and_asks_by_itself() {
    let (mut w, cat) = start(ASKS, 5);
    panic_in_germany(&mut w);
    let id = |w: &GameWorld, tag: &str| w.countries.iter().nth(at(w, tag)).map(|(id, _)| id);
    w.player = id(&w, "GER");
    assert!(german(&w, &cat, JUNE).is_empty());
    w.player = id(&w, "FRA");
    let all = german(&w, &cat, JUNE);
    assert!(all.iter().any(|(to, _)| to == "FRA"));
    for (from, to, p) in requests(&w, &cat, JUNE) {
        w.treaties.table.propose(&from, &to, p, JUNE);
    }
    week_with(&mut w, &cat, Date::new(1925, 6, 8), false);
    let open = &w.treaties.table.open;
    assert_eq!(open.iter().filter(|p| p.to == "FRA").count(), 1);
    let ask = open.iter().find(|p| p.to == "FRA").unwrap().id;
    // On the table: not asked twice.
    assert!(german(&w, &cat, Date::new(1925, 7, 7)).is_empty());
    let answer = (ask, "FRA".into(), ProposalAnswer::Refuse);
    w.treaties.table.answers.push(answer);
    week_with(&mut w, &cat, Date::new(1925, 6, 15), false);
    assert!(german(&w, &cat, Date::new(1925, 7, 7)).is_empty());
    // Six months later the table has forgotten it, and Germany is still in panic.
    week_with(&mut w, &cat, Date::new(1925, 12, 28), false);
    let again = german(&w, &cat, Date::new(1925, 12, 29));
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].0, "FRA");
}
