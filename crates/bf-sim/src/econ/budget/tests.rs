use super::*;
use crate::econ::{Project, levers::WorkKey};
use Fixed as F;
const fn n(x: i64) -> F {
    F::from_int(x)
}

fn bills() -> Bills {
    Bills {
        debt: n(10),
        payroll: n(100),
        civil: n(100),
        services: n(10),
        military: n(5),
        ..Bills::default()
    }
}

fn plan(revenue: i64, cash: i64) -> Allocation {
    bills().allocate(n(revenue), F::ZERO, n(cash), 13, n(20))
}

#[test]
fn cuts_extras_and_starts_then_normal_goods_then_ongoing_works() {
    // Due 140, then 20 for ongoing works and 45 to reach normal purchases.
    let rich = plan(290, 0);
    assert_eq!(
        (rich.starts, rich.extra, rich.normal, rich.ongoing),
        (n(10), n(75), n(45), n(20))
    );
    let tight = plan(175, 0);
    assert_eq!(
        (tight.starts, tight.extra, tight.normal, tight.ongoing),
        (n(0), n(0), n(15), n(20))
    );
    let lean = plan(150, 0);
    assert_eq!((lean.pay, lean.normal, lean.ongoing), (F::ONE, n(0), n(10)));
}

#[test]
fn pay_falls_last_and_unpaid_minima_never_fund_purchases() {
    let a = plan(75, 0);
    assert_eq!(a.pay, milli(500));
    assert_eq!(a.civil_min, F::ZERO);
    assert_eq!(a.ongoing + a.starts + a.extra + a.normal, n(0));
    assert_eq!(plan(0, -10).pay, public::PAY_FLOOR);
    assert_eq!(plan(75, 600).pay, milli(500));
    assert_eq!(plan(75, 601).pay, F::ONE);
    assert_eq!(plan(75, 2000).starts, F::ZERO);
}

#[test]
fn negative_cash_keeps_half_of_positive_room_before_works() {
    let a = plan(170, -10000);
    assert_eq!((a.pay, a.ongoing, a.normal), (F::ONE, n(15), F::ZERO));
    assert_eq!(plan(170, 0).normal, n(10));
}

#[test]
fn war_protects_expansion_and_transport_alongside_replacement() {
    let mut b = bills();
    b.transport = n(15);
    b.expansion = n(30);
    let peace = b.allocate(n(175), n(0), n(0), 13, n(20));
    assert_eq!((peace.ongoing, peace.expansion), (n(20), F::ZERO));
    b.war = true;
    let war = b.allocate(n(175), n(0), n(0), 13, n(20));
    assert_eq!(war.ongoing + war.extra + war.normal, F::ZERO);
    assert_eq!(war.pay, F::ONE);
    let war = b.allocate(n(115), n(0), n(0), 13, n(20));
    assert_eq!(war.pay, n(105) / n(175));
    assert_eq!(war.expansion, F::ZERO);
}

fn work(region: u32, left: i64) -> Project {
    Project {
        region,
        kind: 0,
        method: 0,
        public: true,
        points: n(260),
        left: n(left),
    }
}

#[test]
fn starts_are_whole_and_stay_in_order_after_a_twenty_percent_fall() {
    let mut m = Market::empty(0);
    m.queue = (0..10).map(|i| work(i, 260)).collect();
    let w = construction::Waiting::default();
    let mut p = Works::new(&m, w, None);
    p.fund(n(0), n(30), F::ONE);
    assert_eq!(p.total(), n(30));
    p.deliver(&mut m, F::ONE, F::ONE);
    assert_eq!(m.queue.iter().filter(|p| p.left < p.points).count(), 3);
    let mut p = Works::new(&m, w, None);
    p.fund(n(24), n(0), F::ONE);
    assert_eq!(p.total(), n(24));
    p.deliver(&mut m, F::ONE, F::ONE);
    assert_eq!(m.queue.iter().filter(|p| p.left < p.points).count(), 3);
    assert_eq!(m.queue[2].left, n(246));
}

#[test]
fn no_token_starts_or_skipping_the_first_expensive_work() {
    let mut m = Market::empty(0);
    m.queue = vec![
        work(0, 260),
        Project {
            points: n(26),
            ..work(1, 26)
        },
    ];
    let mut p = Works::new(&m, Default::default(), None);
    p.fund(n(0), n(19), n(2));
    assert_eq!(p.total(), F::ZERO);
}

#[test]
fn explicit_order_overrides_progress_and_private_and_stopped_works_keep_their_places() {
    let mut m = Market::empty(0);
    m.queue = vec![
        work(0, 230),
        Project {
            public: false,
            ..work(1, 260)
        },
        work(2, 110),
        work(3, 10),
    ];
    let stopped = [false, false, false, true];
    let w = construction::Waiting::new(Some(&stopped));
    let order = [WorkKey::of(&m.queue[0])];
    for (forced, first) in [(None, 2), (Some(order.as_slice()), 0)] {
        let mut p = Works::new(&m, w, forced);
        p.fund(n(5), n(0), F::ONE);
        assert_eq!(p.total(), n(15));
        let mut out = m.clone();
        let d = p.deliver(&mut out, F::ONE, F::ONE);
        assert_eq!((d.private_cost, d.public_cost), (n(10), n(5)));
        assert_eq!(out.queue[first].left, m.queue[first].left - n(5));
        assert_eq!(out.queue[3].left, n(10));
    }
}

#[test]
fn partial_capacity_is_independent_of_bond_sales_for_a_year() {
    let mut m = Market::empty(0);
    m.gdp_last_year = n(52000);
    m.money.bond_rate = n(0);
    let mut b = bills();
    b.expansion = n(0);
    for _ in 0..52 {
        let credit = allowed(&m, n(35), n(0), false);
        assert_eq!(credit, n(35));
        let a = b.allocate(n(185), credit, n(0), 13, n(5));
        assert_eq!((a.starts, a.ongoing, a.extra), (n(5), n(5), n(25)));
    }
    m.levers.deficit_cap = Some(30);
    assert_eq!(allowed(&m, n(35), F::ZERO, false), n(30));
    m.levers.issuance = Some([500, 0, 500]);
    assert_eq!(allowed(&m, n(35), n(2), false), n(17));
    assert_eq!(allowed(&m, n(0), n(0), true), n(15));
    m.levers.deficit_cap = Some(0);
    assert_eq!(allowed(&m, n(35), n(35), true), n(0));
}

#[test]
fn four_week_forecast_reacts_faster_but_does_not_anticipate_a_recovery() {
    let mut a = BudgetAccount {
        recent: n(100),
        ..Default::default()
    };
    a.observe(n(60));
    assert_eq!(a.forecast(n(97)), n(90));
    a.observe(n(130));
    assert_eq!(a.forecast(n(98)), n(98));
}

#[test]
fn the_unset_cap_and_pay_share_follow_the_active_rule() {
    let mut m = Market::empty(0);
    m.gdp_last_year = n(52000);
    m.money.bond_rate = n(0);
    m.budget.revenue_avg = n(100);
    assert_eq!(money::deficit_room(&m), n(50));
    assert_eq!(public::pay_share(&m), public::PAY_FLOOR);
    m.budget.class_pay = Some(F::ONE);
    assert_eq!(money::deficit_room(&m), n(70));
    assert_eq!(public::pay_share(&m), F::ONE);
    m.levers.deficit_cap = Some(30);
    assert_eq!(money::deficit_room(&m), n(30));
    m.money.debt_home = m.gdp_last_year * money::DEBT_LIMIT;
    assert_eq!(money::deficit_room(&m), n(0));
    m.money.debt_home = n(0);
    m.money.bond_rate = n(15);
    assert_eq!(money::deficit_room(&m), n(0));
}

#[test]
fn public_lines_compete_with_projects_but_private_lines_do_not() {
    use crate::econ::power_lines::{LineWork, PowerLinesState};
    let line = |public, left| LineWork {
        a: 0,
        b: 1,
        class: 0,
        circuits: 1,
        to: 1,
        load: n(1),
        public,
        points: n(260),
        left: n(left),
    };
    let mut lines = PowerLinesState {
        works: vec![line(true, 20), line(true, 260), line(false, 260)],
        ..Default::default()
    };
    let mut m = Market::empty(0);
    m.queue.push(work(0, 120));
    let mut w = Works::new(&m, Default::default(), None);
    for (i, l) in lines.works.iter().enumerate() {
        w.add_line(i, l);
    }
    w.fund(n(12), n(9), F::ONE);
    assert_eq!(w.total(), n(22));
    assert_eq!(w.deliver_lines(&mut lines, F::ONE), (n(10), n(10)));
    assert_eq!(w.deliver(&mut m, F::ONE, F::ONE).public_cost, n(2));
    assert_eq!(lines.works[1].left, n(260));
}

#[test]
fn crisis_permission_never_starts_a_project_during_arrears() {
    let mut m = Market::empty(0);
    m.queue = vec![work(0, 260), work(1, 250)];
    let mut w = Works::new(&m, Default::default(), None);
    for p in &mut w.public {
        p.crisis = true;
    }
    w.fund(n(0), n(0), F::ONE);
    assert_eq!(w.total(), F::ZERO);
}

#[test]
fn revenue_covering_debt_and_mandatory_costs_keeps_pay_whole_even_in_overdraft() {
    let a = plan(120, -1000);
    assert_eq!(a.room, n(-20));
    assert_eq!(a.pay, F::ONE);
    assert_eq!(a.ongoing + a.starts + a.normal + a.extra, F::ZERO);
}

#[test]
fn crisis_works_can_redirect_only_funded_extras_and_cannot_jump_the_queue() {
    let mut m = Market::empty(0);
    m.queue = vec![work(0, 260), work(1, 260)];
    let mut w = Works::new(&m, Default::default(), None);
    w.public[1].crisis = true;
    w.crisis_credit = n(10);
    w.fund(n(0), n(9), F::ONE);
    assert_eq!(w.total(), F::ZERO);
    let mut w = Works::new(&m, Default::default(), None);
    w.public[1].crisis = true;
    w.crisis_credit = n(6);
    w.fund(n(0), n(14), F::ONE);
    assert_eq!(w.total(), n(20));
    assert_eq!(w.crisis_credit, F::ZERO);
}

#[test]
fn a_new_formation_does_not_turn_its_first_order_into_maintenance() {
    let c = crate::war::CountryWar {
        orders: vec![(0, n(12)), (1, n(10))],
        maintenance: (vec![(0, n(5))], vec![(0, n(3))]),
        ..Default::default()
    };
    let mut p = Plan::default();
    p.forces_of(&c, &[n(2), n(1)]);
    assert_eq!(p.bills.military, n(10));
    assert_eq!(p.bills.expansion, n(24));
    assert_eq!(p.forces, vec![(0, n(5)), (1, n(0))]);
    assert_eq!(p.additions, vec![n(7), n(10)]);
}

#[test]
fn a_stalled_queue_leaves_a_year_of_unspent_works_in_cash_not_civilian_goods() {
    let mut cash = [F::ZERO; 2];
    let mut m = Market::empty(0);
    m.queue = vec![work(0, 260), work(1, 260), work(0, 260), work(1, 260)];
    let mut markets = [m.clone(), m];
    for week in 0..52 {
        // 140 protected, 45 normal, S=70. The queue uses at most the 20 earmarked for works.
        let mut civil = [F::ZERO; 2];
        for (i, stopped) in [true, false].into_iter().enumerate() {
            let m = &mut markets[i];
            let mut queue = Works::new(m, construction::Waiting::new(Some(&[stopped; 2])), None);
            let a = bills().allocate(n(255), n(0), cash[i], 13, queue.ongoing(F::ONE));
            queue.fund(a.ongoing, a.starts, F::ONE);
            civil[i] = a.civil_min + a.normal + a.extra;
            let cost = queue.deliver(m, F::ONE, F::ONE).public_cost;
            cash[i] += n(255) - n(125) - civil[i] - cost;
        }
        assert_eq!(civil, [n(110); 2]);
        assert_eq!(cash[0] - cash[1], n(20 * (week + 1)));
    }
}

#[test]
fn unused_start_money_never_increases_purchases_even_when_no_project_fits() {
    for ongoing in [0, 5, 20, 30, 70, 90] {
        let a = bills().allocate(n(255), n(0), n(0), 13, n(ongoing));
        assert_eq!(a.extra, n((70 - ongoing).clamp(0, 50)));
        assert_eq!(a.starts, n((20 - ongoing).max(0)));
    }
}

#[test]
fn a_computer_cut_reduces_demand_spending_and_the_efficiency_gain_together() {
    for (money, ordered) in [(20, 10), (10, 5), (0, 0)] {
        let mut p = Plan {
            civil: n(100),
            extras: n(money),
            ..Default::default()
        };
        let (q, share) = p.admin(n(10), n(2));
        assert_eq!(q, n(ordered));
        assert_eq!(n(100) - p.civil, n(money));
        assert_eq!(
            super::super::admin::efficiency(n(2), share),
            F::ONE + n(ordered) / 10
        );
    }
}

#[test]
fn half_the_programme_budget_halves_demand_and_delivered_research_credit() {
    use crate::war::programme::Programme;
    let mut b = bills();
    b.expansion = n(100);
    let share = b.allocate(n(255), n(0), n(0), 13, n(0)).expansion;
    assert_eq!(share, milli(500));
    let mut p = Programme {
        buying: vec![(0, n(50))],
        research: vec![(0, n(40))],
        ..Default::default()
    };
    let mut demand = p.buying.clone();
    Plan {
        expansion: share,
        ..Default::default()
    }
    .fund_orders(&mut demand, 1, 1);
    p.fund(share);
    assert_eq!(demand, vec![(0, n(25))]);
    assert_eq!(p.buying, demand);
    let mut market = Market::empty(1);
    market.price[0] = n(2);
    market.buy_ratio[0] = F::ONE;
    p.credit_delivery(&market);
    assert_eq!((p.spent, p.month), (n(50), n(40)));
    market.buy_ratio[0] = milli(500);
    p.credit_delivery(&market);
    assert_eq!((p.spent, p.month), (n(75), n(50)));
}

#[test]
fn started_conversions_are_works_in_peace_and_protected_in_war() {
    let mut b = bills();
    b.retool = n(20);
    let a = b.allocate(n(150), n(0), n(0), 13, n(0));
    assert_eq!((a.retool, a.normal, a.extra), (milli(500), n(0), n(0)));
    b.war = true;
    let a = b.allocate(n(150), n(0), n(0), 13, n(0));
    assert_eq!(a.pay, F::ONE);
    assert_eq!(a.retool, milli(750));
    assert_eq!(a.ongoing + a.starts, F::ZERO);
}

#[test]
fn conversion_credit_tracks_both_demand_and_payment_even_in_a_five_week_month() {
    let mut market = Market::empty(1);
    market.price[0] = n(2);
    let mut plan = Plan {
        bills: Bills {
            retool: n(100),
            ..Default::default()
        },
        retool: milli(500),
        ..Default::default()
    };
    for _ in 0..5 {
        let mut orders = [(0, n(50))];
        plan.fund_orders(&mut orders, 0, 0);
        assert_eq!(orders[0].1, n(25));
        market.buy_ratio[0] = F::ONE;
        plan.record_conversion(&orders, &market);
    }
    assert_eq!(
        plan.account.retool_paid / plan.account.retool_weeks,
        milli(500)
    );
    market.buy_ratio[0] = milli(500);
    plan.record_conversion(&[(0, n(25))], &market);
    assert_eq!(plan.account.retool_paid, milli(2750));
    plan.record_conversion(&[], &market);
    assert_eq!(plan.account.retool_weeks, n(7));
    assert_eq!(plan.account.retool_paid, milli(2750));
}

#[test]
fn wartime_orders_cannot_spend_more_than_credit_when_wages_are_covered() {
    let b = Bills {
        military: n(500),
        war: true,
        ..bills()
    };
    // Revenue and credit leave 100 after debt and the mandatory 110.
    for cash in [0, 1600, 1601] {
        let a = b.allocate(n(200), n(20), n(cash), 13, n(20));
        assert_eq!(a.pay, F::ONE);
        assert_eq!(a.ongoing + a.normal + a.extra + a.starts, n(0));
        assert_eq!(a.expansion, a.commitment);
        let spent =
            b.debt + (b.payroll + b.services) * a.pay + a.civil_min + b.military * a.commitment;
        if cash > 1600 {
            assert_eq!(spent, n(635));
        } else {
            assert!(spent <= n(220), "spent {spent:?} with only 220 available");
            assert!(spent > n(219));
        }
    }
}

#[test]
fn wartime_transport_conversion_and_expansion_share_the_last_credit() {
    let b = Bills {
        military: n(500),
        transport: n(30),
        retool: n(25),
        expansion: n(30),
        war: true,
        ..bills()
    };
    let a = b.allocate(n(200), n(20), n(0), 13, n(0));
    assert_eq!(a.pay, F::ONE);
    assert_eq!(a.retool, a.expansion);
    // Rounding 100/600 to the nearest thousandth would overdraw the treasury.
    let spent = a.civil_min
        + (b.military + b.transport) * a.commitment
        + b.expansion * a.expansion
        + b.retool * a.retool;
    assert!(spent <= n(100), "committed {spent:?} with only 100 left");
    assert!(spent > n(99));
}

#[test]
fn repair_depot_and_formation_orders_keep_their_funded_quantities_after_clearing() {
    for war in [false, true] {
        let mut c = crate::war::CountryWar {
            orders: vec![(0, n(140))],
            maintenance: (vec![(0, n(100))], vec![(0, n(50))]),
            repair: vec![(0, n(60))],
            upgrade: vec![(0, n(10))],
            queue: vec![crate::war::ForceOrder {
                id: 0,
                unit: "test".into(),
                generation: None,
                colonial: false,
                ordered: n(1),
                delivered: n(0),
                built: vec![],
                buying: vec![(0, n(20))],
                stalled: 0,
                replaces: false,
            }],
            ..Default::default()
        };
        let mut p = Plan {
            bills: Bills {
                war,
                payroll: n(100),
                ..Default::default()
            },
            ..Default::default()
        };
        p.forces_of(&c, &[F::ONE]);
        let a = p.bills.allocate(
            if war { n(170) } else { n(150) },
            F::ZERO,
            F::ZERO,
            13,
            F::ZERO,
        );
        assert_eq!(a.pay, F::ONE);
        assert_eq!(a.commitment, milli(500));
        p.fund_forces(&a);
        assert_eq!(p.transport(n(40)), n(20));
        p.close_forces(&mut c);
        assert_eq!(c.orders[0].1, if war { n(70) } else { n(50) });
        assert_eq!(c.repair[0].1, if war { n(30) } else { n(25) });
        assert_eq!(c.upgrade[0].1, if war { n(5) } else { n(0) });
        assert_eq!(c.queue[0].buying[0].1, if war { n(10) } else { n(0) });
    }
}

// At the rule's 7%, 98 a week plus 87 in taxes cover the protected 140
// and exactly 45 in normal civilian purchases. D5 allows up to 140.
fn purchase_case(mille: u16, capacity: F, war: bool) -> Plan {
    let mut m = Market::empty(0);
    m.gdp_last_year = n(72800);
    m.money.bond_rate = n(0);
    m.levers.deficit_cap = Some(100);
    m.levers.purchases = Some(mille);
    m.budget.revenue_avg = n(87);
    let mut p = Plan {
        bills: bills(),
        player_order: true,
        account: BudgetAccount {
            recent: n(87),
            ..Default::default()
        },
        ..Default::default()
    };
    if war {
        p.bills.war = true;
        p.bills.transport = n(2);
        p.bills.expansion = n(30);
        p.bills.retool = n(10);
    }
    p.set_credit(&m, capacity, n(0), false);
    p.allocate(&m, F::ONE);
    p
}

#[test]
fn d3_funds_one_and_a_half_times_the_rule_only_out_of_spare_credit() {
    let p = purchase_case(1500, n(140), false);
    assert_eq!(p.account.purchase_rule, n(45));
    assert_eq!(p.account.purchase_wanted, milli(67500));
    assert_eq!(p.account.purchase_funded, milli(67500));
    assert_eq!(p.civil, n(15) + milli(67500));
    assert_eq!(p.account.starts, n(12));
    assert_eq!(
        purchase_case(1000, n(140), false).account.starts,
        p.account.starts
    );
}

#[test]
fn d3_without_spare_credit_keeps_the_rule_and_both_works_envelopes() {
    let mut m = Market::empty(0);
    m.gdp_last_year = n(72800);
    m.money.bond_rate = n(0);
    m.budget.revenue_avg = n(157);
    m.queue = vec![work(0, 120), work(1, 260)];
    for level in [1000, 1500, 2000] {
        m.levers.purchases = Some(level);
        let mut p = Plan {
            bills: bills(),
            player_order: true,
            account: BudgetAccount {
                recent: n(157),
                ..Default::default()
            },
            works: Works::new(&m, Default::default(), None),
            ..Default::default()
        };
        p.set_credit(&m, n(140), n(0), false);
        p.allocate(&m, F::ONE);
        assert_eq!(p.account.purchase_rule, n(95));
        assert_eq!(p.account.purchase_funded, n(95));
        assert_eq!(
            p.account.purchase_wanted,
            n(95).mul_ratio(i64::from(level), 1000)
        );
        assert_eq!(p.account.starts, n(10));
        assert_eq!(p.want(), n(20));
    }
}

#[test]
fn d3_partial_credit_never_rounds_past_the_cap_or_uses_idle_works_money() {
    for capacity in [n(98), milli(112001), milli(112002), milli(112003), n(126)] {
        let p = purchase_case(1500, capacity, false);
        assert_eq!(p.account.purchase_wanted, milli(67500));
        assert_eq!(
            p.account.purchase_funded,
            n(45) + (capacity - n(98)).mul_ratio(5, 7)
        );
        assert_eq!(p.account.unused_starts, p.account.starts);
        assert_eq!(
            n(140) + p.account.purchase_funded + p.account.starts,
            n(87) + capacity
        );
    }
}

#[test]
fn d3_half_keeps_the_civilian_minimum_and_saves_half_the_rule() {
    let p = purchase_case(500, n(98), false);
    assert_eq!(p.civil, n(15) + milli(22500));
    assert_eq!(p.account.purchase_wanted, p.account.purchase_funded);
}

#[test]
fn d3_wartime_orders_and_conversion_use_credit_before_extra_civilian_goods() {
    let p = purchase_case(1500, n(140), true);
    assert_eq!(
        (p.expansion, p.retool, p.commitment),
        (F::ONE, F::ONE, F::ONE)
    );
    assert_eq!(p.account.purchase_funded, n(45));
    assert_eq!(p.account.purchase_wanted, milli(67500));
    assert_eq!(p.account.starts, n(0));
}

#[test]
fn laboratory_orders_are_neither_nuclear_nor_retooling_purchases() {
    let mut orders = [(1, n(10)), (2, n(10)), (3, n(10))];
    let plan = Plan {
        expansion: milli(500),
        retool: milli(200),
        ..Default::default()
    };
    plan.fund_orders(&mut orders, 1, 2);
    assert_eq!(orders, [(1, n(5)), (2, n(10)), (3, n(2))]);
}

fn basket_case(share: i64, dividend: F, credit: F) -> Plan {
    // 145 protected (10 military), 45 normal and 42 left including 10 ongoing.
    // 30 for extras, 2 for starts, 100 for the entire D3 basket.
    let mut m = Market::empty(0);
    m.queue = vec![work(0, 120)];
    m.budget.revenue_avg = n(232) - credit;
    let mut p = Plan {
        bills: Bills {
            military: n(10),
            ..bills()
        },
        works: Works::new(&m, Default::default(), None),
        account: BudgetAccount {
            recent: m.budget.revenue_avg,
            ..Default::default()
        },
        military_share: share,
        dividend,
        credit,
        rule_credit: credit,
        ..Default::default()
    };
    p.allocate(&m, F::ONE);
    p
}

#[test]
fn d3_reserves_only_the_unordered_military_share_and_keeps_the_dividend() {
    for (share, dividend, civil) in [
        (100, 0, 90),
        (400, 0, 60),
        (100, 12, 78),
        (800, 15, 60),
        (50, 0, 90),
    ] {
        let p = basket_case(share, n(dividend), n(0));
        assert_eq!(p.account.basket, Some(n(100)));
        assert_eq!(p.civil, n(civil));
        assert_eq!(p.bills.military * p.commitment, n(10));
        assert_eq!((p.want(), p.account.starts), (n(10), n(2)));
        assert_eq!(p.account.pay, F::ONE);
    }
}

#[test]
fn a_year_of_idle_works_cannot_raise_d3_demand() {
    let mut cash = [F::ZERO; 2];
    let mut m = Market::empty(0);
    m.budget.revenue_avg = n(255);
    m.queue = vec![work(0, 260), work(1, 260), work(0, 260), work(1, 260)];
    let mut markets = [m.clone(), m];
    for week in 1..=52 {
        for (i, stopped) in [true, false].into_iter().enumerate() {
            let m = &mut markets[i];
            m.treasury = cash[i];
            let mut p = Plan {
                bills: bills(),
                military_share: 200,
                works: Works::new(m, construction::Waiting::new(Some(&[stopped; 2])), None),
                account: BudgetAccount {
                    recent: n(255),
                    ..Default::default()
                },
                ..Default::default()
            };
            p.allocate(m, F::ONE);
            assert_eq!(p.civil, n(92));
            let cost = p.deliver(m, F::ONE, F::ONE).public_cost;
            cash[i] += n(255) - n(125) - p.civil - cost;
        }
        assert_eq!(cash[0] - cash[1], n(20 * week));
    }
}

#[test]
fn routine_extras_follow_receipts_without_cutting_funded_starts_or_normal_goods() {
    // The same 232 with different sources. With 211 in taxes, 5/7 of the
    // remaining 21 can buy extras. Works may use the credit for the balance.
    for (credit, extra) in [(0, 30), (21, 15), (42, 0), (70, 0)] {
        let p = basket_case(100, n(0), n(credit));
        assert_eq!(p.civil, n(60 + extra));
        assert_eq!((p.want(), p.account.starts), (n(10), n(2)));
        assert_eq!(p.account.pay, F::ONE);
    }
}

#[test]
fn a_cabinet_raise_cannot_spend_credit_as_an_explicit_player_order() {
    for (player_order, war, expected) in
        [(false, false, 60), (true, false, 110), (false, true, 110)]
    {
        let mut m = Market::empty(0);
        m.budget.revenue_avg = n(185);
        m.levers.purchases = Some(1500);
        let mut p = Plan {
            bills: Bills { war, ..bills() },
            credit: n(70),
            rule_credit: n(70),
            account: BudgetAccount {
                recent: n(185),
                ..Default::default()
            },
            player_order,
            ..Default::default()
        };
        p.allocate(&m, F::ONE);
        assert_eq!(p.civil, n(expected));
        assert_eq!(p.account.starts, n(20));
    }
}

#[test]
fn a_crisis_order_can_still_draw_on_credit_before_routine_goods() {
    let mut m = Market::empty(0);
    m.budget.revenue_avg = n(185);
    m.queue = vec![work(0, 260)];
    let mut p = Plan {
        bills: bills(),
        credit: n(21),
        rule_credit: n(21),
        works: Works::new(&m, Default::default(), None),
        account: BudgetAccount {
            recent: n(185),
            ..Default::default()
        },
        ..Default::default()
    };
    p.works.public[0].crisis = true;
    p.works.crisis_credit = n(4);
    p.allocate(&m, F::ONE);
    assert_eq!((p.account.starts, p.want(), p.civil), (n(6), n(10), n(60)));
}

#[test]
fn a_stalled_work_cannot_release_credit_to_the_receipts_only_basket() {
    let mut m = Market::empty(0);
    m.budget.revenue_avg = n(199);
    m.queue = vec![work(0, 120), work(1, 120)];
    for stopped in [true, false] {
        let mut p = Plan {
            bills: bills(),
            credit: n(56),
            rule_credit: n(56),
            account: BudgetAccount {
                recent: n(199),
                ..Default::default()
            },
            works: Works::new(&m, construction::Waiting::new(Some(&[stopped; 2])), None),
            ..Default::default()
        };
        p.allocate(&m, F::ONE);
        assert_eq!(p.civil, n(70));
        assert_eq!(p.want(), if stopped { n(0) } else { n(20) });
    }
}
