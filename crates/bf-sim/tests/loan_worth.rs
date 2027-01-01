//! What a loan between governments is worth at the table (docs/treaties.pt-BR.md, "Empréstimo
//! entre governos"): the lender's own rate plus the loss it expects, the borrower's market rate.
//! `cargo test -p bf-sim --test loan_worth`.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::econ::Market;
use bf_sim::game::GameWorld;
use bf_sim::loan::{Barred, at_rate, barred, loans, rate_wanted};
use bf_sim::treaty::{
    Clause, ClauseCatalogue, ClauseKind, DebtTerms, InterstateDebt, Proposal, Side, evaluate,
    level_annuity,
};
use bf_sim::treaty_table::{Inputs, ProposalAnswer, account, respond};
use laplace_schelling::{Date, Fixed};

const DAY: Date = Date::new(1925, 1, 5);
const YEAR: i32 = 1925;

fn data() -> &'static GameData {
    static D: OnceLock<GameData> = OnceLock::new();
    D.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        GameData::load_with(&root, "negotiation,payment_within_cash,debt_worth_by_flow")
            .unwrap_or_else(|e| panic!("{e}"))
    })
}

fn cat() -> ClauseCatalogue {
    (*data().rules().treaties.unwrap().clauses.clone().unwrap()).clone()
}

fn ix(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

fn market<'a>(w: &'a mut GameWorld, tag: &str) -> &'a mut Market {
    let i = ix(w, tag);
    &mut w.econ.markets[i]
}

fn per_mille(x: i64) -> Fixed {
    Fixed::from_ratio(x, 1000)
}

/// Brazil asks and the United States lend, nothing owed by either to a government, no memory of a
/// broken word, and the rates the market asks of each, in percent.
fn world(lender: i64, borrower: i64) -> GameWorld {
    let mut w = data().new_world();
    w.econ.ledger.year = YEAR;
    w.econ.ledger.debts.clear();
    w.treaties.reputation.clear();
    for (tag, rate) in [("USA", lender), ("BRA", borrower)] {
        let m = market(&mut w, tag);
        m.money.fx_rate = Fixed::from_int(rate);
        m.money.default_history = Fixed::ZERO;
        m.money.excluded_until = 0;
        m.money.debt_fx = Fixed::ZERO;
        m.budget.interest = Fixed::ZERO;
        m.budget.revenue_avg = m.gdp_last_year / 520;
    }
    w
}

/// A thousandth of Brazil's yearly product.
fn sum(w: &GameWorld) -> Fixed {
    Inputs::of(w).gdp["BRA"] / 1000
}

fn terms(principal: Fixed, rate: Fixed, years: u16) -> DebtTerms {
    let yearly = level_annuity(principal.to_f64_lossy(), rate.to_f64_lossy(), years);
    DebtTerms {
        principal,
        rate,
        annuity: Fixed::from_f64_lossy(yearly),
        years,
        currency: Default::default(),
        deferrable: Fixed::ZERO,
        transfer_cap: None,
        pledge: None,
        contingent: Fixed::ZERO,
        grace_years: 0,
    }
}

fn clause(kind: ClauseKind, giver: Side, receiver: Side) -> Clause {
    Clause {
        kind,
        giver,
        receiver,
        until: None,
        note: None,
    }
}

/// Brazil (side A) takes `amount` from the United States and owes `t`.
fn loan(amount: Fixed, t: DebtTerms) -> Proposal {
    Proposal {
        side_a: vec!["BRA".into()],
        side_b: vec!["USA".into()],
        clauses: vec![
            clause(ClauseKind::Payment { amount }, Side::Junior, Side::Senior),
            clause(
                ClauseKind::Debt { terms: Some(t) },
                Side::Senior,
                Side::Junior,
            ),
        ],
        term_years: None,
        notice_years: 0,
    }
}

fn at(w: &GameWorld, rate: i64) -> Proposal {
    let x = sum(w);
    loan(x, terms(x, per_mille(rate), 20))
}

fn total(w: &GameWorld, p: &Proposal, party: &str) -> Fixed {
    account(w, &cat(), p, party).total
}

fn rate_of(p: &Proposal) -> Fixed {
    p.clauses
        .iter()
        .find_map(|c| match &c.kind {
            ClauseKind::Debt { terms: Some(t) } => Some(t.rate),
            _ => None,
        })
        .unwrap()
}

/// The hole this closes: at a little over 5 % everybody lent to a country nobody lends to.
#[test]
fn a_country_out_of_the_market_borrows_at_no_rate() {
    let mut w = world(4, 29);
    let m = market(&mut w, "BRA");
    m.money.default_history = Fixed::from_int(2);
    m.money.excluded_until = YEAR + 3;
    for rate in [51, 150] {
        let p = at(&w, rate);
        assert_eq!(
            respond(&w, &cat(), &p, "USA", true).0,
            ProposalAnswer::Refuse
        );
        assert_eq!(
            barred(&w, &cat(), &p, "USA"),
            Some((1, Barred::Excluded { until: YEAR + 3 }))
        );
    }
    // Back in the market, its past is in the price: about ten points over the lender's own rate.
    market(&mut w, "BRA").money.excluded_until = YEAR;
    let p = at(&w, 51);
    let (ProposalAnswer::Counter(q), _) = respond(&w, &cat(), &p, "USA", true) else {
        panic!("it asks for its rate");
    };
    let asked = rate_of(&q);
    assert!(
        asked > per_mille(135) && asked <= per_mille(145),
        "{asked:?}"
    );
    assert_eq!(q.clauses.len(), 2, "only the rate changes");
    assert_eq!(
        respond(&w, &cat(), &q, "USA", true).0,
        ProposalAnswer::Accept
    );
}

/// Past the table's limit the rate is told, and it is a refusal.
#[test]
fn a_rate_the_table_does_not_take_is_a_refusal() {
    let mut w = world(9, 29);
    market(&mut w, "BRA").money.default_history = Fixed::from_int(2);
    let p = at(&w, 51);
    assert_eq!(
        respond(&w, &cat(), &p, "USA", true).0,
        ProposalAnswer::Refuse
    );
    let (ci, rate) = rate_wanted(&w, &cat(), &p, "USA", total(&w, &p, "USA")).unwrap();
    assert_eq!(ci, 1);
    assert!(rate > per_mille(150) && rate < per_mille(220), "{rate:?}");
}

/// The same flows brought to today are worth the same, whatever the year they start in.
#[test]
fn a_payment_counts_in_the_year_it_falls_due() {
    let w = world(5, 8);
    let x = sum(&w);
    // No interest and a principal the payments never reach, so that they alone decide.
    let flat = |annuity: f64, years: u16, grace_years: u16| {
        let t = DebtTerms {
            annuity: Fixed::from_f64_lossy(annuity),
            years,
            grace_years,
            ..terms(x * 100, Fixed::ZERO, 99)
        };
        loan(x, t)
    };
    let yearly = x.to_f64_lossy() / 5.0;
    let now = flat(yearly, 10, 0);
    for (party, own) in [("USA", 1.05_f64), ("BRA", 1.08)] {
        let late = flat(yearly * libm::pow(own, 5.0), 15, 5);
        let money = |p: &Proposal| (total(&w, p, party)).to_f64_lossy();
        let (a, b) = (money(&now), money(&late));
        assert!(
            (a - b).abs() < x.to_f64_lossy() / 100.0,
            "{party}: {a} against {b}"
        );
        // The same payment five years later is worth less.
        let same = money(&flat(yearly, 15, 5));
        assert!((same < a) == (party == "USA"), "{party}: {same} and {a}");
    }
}

/// A country that always paid borrows at the market's rate or near it.
#[test]
fn a_good_payer_still_borrows() {
    let w = world(5, 7);
    let p = at(&w, 60);
    for party in ["USA", "BRA"] {
        let v = total(&w, &p, party);
        assert!(v > Fixed::ZERO, "{party}: {v:?}");
        assert_eq!(
            respond(&w, &cat(), &p, party, true).0,
            ProposalAnswer::Accept
        );
    }
    // Under the lender's own rate it asks for more; over what the market asks the borrower, less.
    let counter = |rate: i64, party: &str| match respond(&w, &cat(), &at(&w, rate), party, true).0 {
        ProposalAnswer::Counter(q) => rate_of(&q),
        a => panic!("{party}: {a:?}"),
    };
    let up = counter(30, "USA");
    assert!(up >= per_mille(50) && up <= per_mille(60), "{up:?}");
    let down = counter(120, "BRA");
    assert!(down >= per_mille(60) && down <= per_mille(70), "{down:?}");
}

/// The market asks more than the risk is worth: there is a rate good for both.
#[test]
fn both_gain_where_the_market_asks_more_than_the_risk() {
    let mut w = world(5, 20);
    market(&mut w, "BRA").money.default_history = Fixed::ONE;
    let p = at(&w, 130);
    for party in ["USA", "BRA"] {
        assert!(total(&w, &p, party) > Fixed::ZERO, "{party}");
    }
    assert!(total(&w, &at(&w, 80), "USA") < Fixed::ZERO);
}

/// Out of the market, a loan that comes with lower payments on the old debt is made.
#[test]
fn a_loan_that_lowers_the_service_is_not_barred() {
    let mut w = world(5, 29);
    market(&mut w, "BRA").money.excluded_until = YEAR + 3;
    let x = sum(&w);
    let old = terms(x * 10, per_mille(50), 20);
    let (b, u) = (ix(&w, "BRA") as u16, ix(&w, "USA") as u16);
    (w.econ.ledger).create(InterstateDebt::new(b, u, "old".into(), &old));
    let mut p = at(&w, 150);
    assert!(barred(&w, &cat(), &p, "USA").is_some());
    let revise = |terms: DebtTerms| {
        let kind = ClauseKind::ReviseDebt {
            treaty: "old".into(),
            terms,
        };
        clause(kind, Side::Junior, Side::Senior)
    };
    p.clauses.push(revise(terms(x * 10, per_mille(50), 60)));
    assert_eq!(barred(&w, &cat(), &p, "USA"), None);
    // A pause alone does not lower it.
    p.clauses[2] = revise(DebtTerms {
        grace_years: 3,
        ..old
    });
    assert!(barred(&w, &cat(), &p, "USA").is_some());
}

/// The service past what the game defaults on closes the door too.
#[test]
fn a_debtor_past_the_limit_is_barred() {
    let mut w = world(5, 10);
    let revenue = market(&mut w, "BRA").budget.revenue_avg * 52;
    let (b, u) = (ix(&w, "BRA") as u16, ix(&w, "USA") as u16);
    let heavy = terms(revenue * 5, per_mille(50), 10);
    (w.econ.ledger).create(InterstateDebt::new(b, u, "old".into(), &heavy));
    let p = at(&w, 100);
    assert!(matches!(
        barred(&w, &cat(), &p, "USA"),
        Some((1, Barred::Service { share, limit })) if share > limit
    ));
    assert_eq!(
        respond(&w, &cat(), &p, "USA", true).0,
        ProposalAnswer::Refuse
    );
}

/// An indemnity is no loan: its account is the one it had.
#[test]
fn a_debt_without_money_keeps_its_account() {
    let mut w = world(5, 29);
    market(&mut w, "BRA").money.default_history = Fixed::from_int(2);
    let c = cat();
    let mut p = at(&w, 50);
    assert_eq!(loans(&w, &c, &p).len(), 1);
    p.clauses.remove(0);
    let mut both = at(&w, 50);
    // The debtor pays more at sight than it gets: a purchase on credit, or a peace's rest.
    let back = ClauseKind::Payment {
        amount: sum(&w) * 2,
    };
    both.clauses.push(clause(back, Side::Senior, Side::Junior));
    for p in [p, both] {
        assert!(loans(&w, &c, &p).is_empty());
        let i = Inputs::with(&w, &c);
        for party in ["BRA", "USA"] {
            let plain = evaluate(&c, &i.eval(&w), &p, party);
            assert_eq!(account(&w, &c, &p, party).total, plain.total);
        }
    }
}

/// Without all the money, the lender offers what it has, against as much less debt.
#[test]
fn the_debt_follows_the_money_lent() {
    let mut w = world(5, 20);
    let has = bf_sim::treaty_table::at_sight(&w, "USA").total();
    // Brazil large enough for the debt to be inside the table's limits and its service light.
    let big = has * 2;
    let m = market(&mut w, "BRA");
    m.gdp_last_year = big * 4;
    m.budget.revenue_avg = big / 52;
    let p = loan(big, terms(big, per_mille(100), 20));
    let (ProposalAnswer::Counter(q), _) = respond(&w, &cat(), &p, "USA", true) else {
        panic!("it lends what it has");
    };
    let ClauseKind::Payment { amount } = q.clauses[0].kind else {
        panic!("the money");
    };
    let ClauseKind::Debt { terms: Some(t) } = &q.clauses[1].kind else {
        panic!("the debt");
    };
    assert!(amount <= has && amount > has * per_mille(990));
    assert!((t.principal - amount).abs() <= amount * per_mille(1));
}

/// The ledger keeps the years without service of a new debt.
#[test]
fn a_new_debt_keeps_its_years_without_service() {
    let mut w = world(5, 20);
    let (b, u) = (ix(&w, "BRA") as u16, ix(&w, "USA") as u16);
    let c = cat();
    let mut p = at_rate(&at(&w, 100), 1, per_mille(120));
    if let ClauseKind::Debt { terms: Some(t) } = &mut p.clauses[1].kind {
        t.grace_years = 3;
    }
    let s = bf_sim::treaty_exec::settle(&c, &p, "loan").unwrap();
    bf_sim::treaty_exec::queue(&mut w, &c, &s, YEAR).unwrap();
    bf_sim::borders::op::run_pending(&mut w, &data().border_rules, DAY);
    let d = w.econ.ledger.debts.iter().find(|d| d.debtor == b).unwrap();
    assert_eq!((d.creditor, d.suspended_until), (u, YEAR + 2));
    let service = |year| w.econ.ledger.yearly_service(b, year);
    assert_eq!(service(YEAR + 2), Fixed::ZERO);
    assert!(service(YEAR + 3) > Fixed::ZERO);
}

fn offers() -> ClauseCatalogue {
    let switches = data().switches.with("debt_offer_terms").unwrap();
    let table = data().rules_with(switches).treaties.unwrap();
    table.clauses.as_deref().unwrap().clone()
}

fn indemnity(cap: Option<Fixed>, grace: u16) -> Proposal {
    let mut t = terms(Fixed::from_int(1040), Fixed::ZERO, 10);
    t.transfer_cap = cap;
    t.grace_years = grace;
    let mut p = loan(Fixed::ZERO, t);
    p.clauses.remove(0);
    p
}

fn payers() -> GameWorld {
    let mut w = world(5, 5);
    for (tag, weekly) in [("BRA", 10), ("ARG", 40)] {
        let m = market(&mut w, tag);
        m.budget.revenue_avg = Fixed::from_int(weekly);
        m.money.parity = Fixed::from_int(100);
        m.money.exchange_rate = m.money.parity;
    }
    w
}

#[test]
fn an_indemnity_is_worth_the_same_transfers_to_both_parties() {
    let mut w = payers();
    let on = offers();
    let full = indemnity(None, 0);
    let half = indemnity(Some(per_mille(100)), 0);
    let value = |w: &GameWorld, c: &ClauseCatalogue, p: &Proposal| {
        let received = account(w, c, p, "USA").total;
        assert_eq!(account(w, c, p, "BRA").total, -received);
        received
    };
    let original = value(&w, &cat(), &full);
    assert_eq!(value(&w, &cat(), &half), original);
    assert_eq!(value(&w, &on, &full), original);
    assert_eq!(value(&w, &on, &half) * 2, original);
    assert_eq!(value(&w, &on, &indemnity(Some(Fixed::ONE), 0)), original);
    market(&mut w, "BRA").money.exchange_rate = Fixed::from_int(200);
    assert_eq!(value(&w, &on, &half) * 4, original);
    market(&mut w, "BRA").budget.revenue_avg = Fixed::ZERO;
    assert_eq!(value(&w, &on, &half), Fixed::ZERO);
}

#[test]
fn five_years_of_grace_delay_the_first_payment_until_year_six() {
    let w = payers();
    let p = indemnity(None, 5);
    let pv = |years| {
        bf_sim::treaty::present_value(
            Fixed::from_int(104),
            bf_sim::treaty_table::discount(),
            years,
        )
    };
    let on = offers();
    let after = account(&w, &on, &p, "USA").total;
    assert_eq!(after, pv(10) - pv(5));
    assert_eq!(account(&w, &on, &p, "BRA").total, -after);
    assert!(after < account(&w, &on, &indemnity(None, 0), "USA").total);
    assert_eq!(account(&w, &cat(), &p, "USA").total, pv(5));
    assert_eq!(
        account(&w, &on, &indemnity(None, 10), "USA").total,
        Fixed::ZERO
    );
    assert_eq!(
        account(&w, &on, &indemnity(Some(per_mille(100)), 5), "USA").total * 2,
        after
    );
}

#[test]
fn coalition_caps_apply_to_each_ledger_pair_at_its_own_debtors_revenue() {
    let w = payers();
    let on = offers();
    let mut p = indemnity(Some(per_mille(100)), 0);
    p.side_a.push("ARG".into());
    p.side_b.push("GBR".into());
    if let ClauseKind::Debt { terms: Some(t) } = &mut p.clauses[0].kind {
        t.annuity = t.annuity * 4;
        t.principal = t.principal * 4;
    }
    let value = |t| account(&w, &on, &p, t).total;
    let line = account(&w, &on, &indemnity(None, 0), "USA").total;
    assert_eq!(value("BRA"), -line);
    assert_eq!(value("ARG"), -line * 2);
    assert_eq!(value("USA"), line * 3 / 2);
    assert_eq!(value("GBR"), value("USA"));
}

#[test]
fn both_loan_prices_observe_the_same_cap_even_when_interest_exceeds_it() {
    let w = payers();
    let (on, old) = (offers(), cat());
    let mut p = loan(
        Fixed::from_int(1040),
        terms(Fixed::from_int(1040), per_mille(60), 10),
    );
    let full = account(&w, &old, &p, "USA").total;
    if let ClauseKind::Debt { terms: Some(t) } = &mut p.clauses[1].kind {
        t.transfer_cap = Some(per_mille(100));
    }
    assert_eq!(account(&w, &old, &p, "USA").total, full);
    let limited = account(&w, &on, &p, "USA").total;
    assert!(limited < full);
    // A higher contractual rate cannot raise the transfer above the cap.
    assert_eq!(rate_wanted(&w, &on, &p, "USA", limited), None);
    assert_eq!(limited, -account(&w, &on, &p, "BRA").total);
    assert_eq!(
        limited,
        bf_sim::treaty::present_value(Fixed::from_int(52), per_mille(50), 10)
            - Fixed::from_int(1040)
    );
}

#[test]
fn a_received_offer_cannot_trade_a_capped_claim_for_more_than_it_pays() {
    use bf_sim::treaty_table::{Pending, ai_answer};
    let w = payers();
    let mut proposal = indemnity(Some(per_mille(100)), 0);
    proposal.term_years = Some(10);
    proposal.clauses.push(clause(
        ClauseKind::Tribute {
            yearly: Fixed::from_int(78),
        },
        Side::Junior,
        Side::Senior,
    ));
    let p = Pending {
        id: 1,
        from: "BRA".into(),
        to: "USA".into(),
        proposal,
        sent: DAY,
        deadline: DAY,
        round: 3,
    };
    // Isolate the transfer from the separate sovereignty cost of paying tribute.
    let mut old = cat();
    let mut on = offers();
    old.weights.sovereignty_point = Fixed::ZERO;
    on.weights.sovereignty_point = Fixed::ZERO;
    assert_eq!(ai_answer(&w, &old, &p, false, 0).0, ProposalAnswer::Accept);
    assert_eq!(ai_answer(&w, &on, &p, false, 0).0, ProposalAnswer::Refuse);
}

#[test]
fn the_offer_matches_the_signed_schedule_even_before_the_first_service() {
    let c = offers();
    for last_year in [0, YEAR - 1, YEAR] {
        let mut w = payers();
        w.econ.ledger.record = true;
        w.econ.ledger.year = last_year;
        let mut p = indemnity(Some(per_mille(100)), 5);
        if let ClauseKind::Debt { terms: Some(t) } = &mut p.clauses[0].kind {
            t.rate = per_mille(50);
            t.annuity = Fixed::from_int(78);
        }
        let value = account(&w, &c, &p, "USA").total;
        let s = bf_sim::treaty_exec::settle(&c, &p, "indemnity").unwrap();
        bf_sim::treaty_exec::queue(&mut w, &c, &s, YEAR).unwrap();
        bf_sim::borders::op::run_pending(&mut w, &data().border_rules, DAY);
        let (b, u) = (ix(&w, "BRA"), ix(&w, "USA"));
        let ledger = &mut w.econ.ledger;
        assert_eq!(ledger.debts[0].annuity, Fixed::from_int(78));
        assert_eq!(ledger.debts[0].suspended_until, YEAR + 4);
        let n = w.econ.markets.len();
        let mut cash = vec![Fixed::ZERO; n];
        let revenue: Vec<_> = w
            .econ
            .markets
            .iter()
            .map(|m| m.budget.revenue_avg)
            .collect();
        let exchange = vec![Fixed::ONE; n];
        let inflation = vec![Fixed::ZERO; n];
        let mut factor = Fixed::ONE;
        let mut received = Fixed::ZERO;
        for year in YEAR..YEAR + 10 {
            let before = cash[u];
            for _ in 0..52 {
                let service = ledger.service_week(
                    &mut cash,
                    &revenue,
                    &exchange,
                    &inflation,
                    Fixed::ZERO,
                    year,
                );
                if year < YEAR + 5 {
                    assert_eq!(service[0].paid, Fixed::ZERO);
                    assert_eq!(service[0].deferred, Fixed::ZERO);
                    assert_eq!(ledger.debts[0].principal, Fixed::from_int(1040));
                    assert_eq!(ledger.debts[0].arrears, Fixed::ZERO);
                }
            }
            assert_eq!(cash[b], -cash[u]);
            assert_eq!(
                cash[u] - before,
                if year < YEAR + 5 {
                    Fixed::ZERO
                } else {
                    Fixed::from_int(52)
                }
            );
            factor = factor.mul_div(Fixed::ONE, Fixed::ONE + bf_sim::treaty_table::discount());
            received += (cash[u] - before) * factor;
        }
        assert_eq!(received, value);
        assert_eq!(ledger.debts[0].years_left, 1);
        let end = YEAR + 10;
        let last =
            ledger.service_week(&mut cash, &revenue, &exchange, &inflation, Fixed::ZERO, end);
        assert_eq!(last[0].paid, Fixed::ZERO);
        ledger.settle(end);
        assert!(ledger.debts.is_empty());
        assert_eq!(
            ledger.closed[0].status,
            bf_sim::treaty::Obligation::Closed { year: end }
        );
    }
}

#[test]
fn off_keeps_the_original_ledger_clock_even_when_it_is_stale() {
    let mut w = payers();
    w.econ.ledger.year = YEAR - 1;
    let c = cat();
    let s = bf_sim::treaty_exec::settle(&c, &indemnity(None, 5), "indemnity").unwrap();
    bf_sim::treaty_exec::queue(&mut w, &c, &s, YEAR).unwrap();
    bf_sim::borders::op::run_pending(&mut w, &data().border_rules, DAY);
    assert_eq!(w.econ.ledger.year, YEAR - 1);
    assert_eq!(w.econ.ledger.debts[0].suspended_until, YEAR + 3);
}

#[test]
fn signing_before_the_first_monday_ages_only_existing_debts_once() {
    let mut w = payers();
    let c = offers();
    w.econ.ledger.year = YEAR - 1;
    w.econ.ledger.create(InterstateDebt::new(
        0,
        1,
        "old".into(),
        &terms(Fixed::from_int(100), Fixed::ZERO, 7),
    ));
    // An immediate first payment and a delayed one have the same maturity.
    let s = bf_sim::treaty_exec::settle(&c, &indemnity(None, 0), "new").unwrap();
    bf_sim::treaty_exec::queue(&mut w, &c, &s, YEAR).unwrap();
    bf_sim::borders::op::run_pending(&mut w, &data().border_rules, DAY);
    let n = w.econ.markets.len();
    let ledger = &mut w.econ.ledger;
    ledger.service_week(
        &mut vec![Fixed::ZERO; n],
        &vec![Fixed::ZERO; n],
        &vec![Fixed::ONE; n],
        &vec![Fixed::ZERO; n],
        Fixed::ZERO,
        YEAR,
    );
    assert_eq!(ledger.debts[0].years_left, 6);
    assert_eq!(ledger.debts[1].years_left, 10);
}
