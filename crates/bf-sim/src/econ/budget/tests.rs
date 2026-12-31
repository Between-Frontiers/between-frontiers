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
    let rich = plan(275, 0);
    assert_eq!(
        (rich.starts, rich.extra, rich.normal, rich.ongoing),
        (n(20), n(50), n(45), n(20))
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
fn pay_and_minima_fall_together_last_and_never_fund_purchases() {
    let a = plan(75, 0);
    assert_eq!(a.pay, milli(500));
    assert_eq!(a.civil_min, milli(7500));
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
    assert_eq!(war.pay, n(165) / n(175));
    assert_eq!(war.expansion, war.pay);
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
        let a = b.allocate(n(205), credit, n(0), 13, n(20));
        assert_eq!((a.starts, a.extra), (n(10), n(25)));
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
