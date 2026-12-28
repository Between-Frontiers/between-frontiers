//! The accounts the budget screen shows before the first week closes
//! (`econ::public::opening_accounts`): they add up by the budget's rule, and they give way to the
//! week's own once it closes.

use std::path::Path;

use bf_sim::data::GameData;
use bf_sim::econ::public::{GOODS_PER_PAYROLL, opening_accounts};
use bf_sim::game::Session;
use laplace_schelling::{Date, Fixed};

#[test]
fn the_first_day_has_accounts_and_the_first_week_replaces_them() {
    let data = GameData::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    let mut seen = 0;
    for (mi, m) in s.world().econ.markets.iter().enumerate() {
        assert_eq!(m.budget.revenue, Fixed::ZERO, "{mi}");
        let Some(w) = opening_accounts(m) else {
            assert!(m.budget.revenue_avg <= Fixed::ZERO, "{mi}");
            continue;
        };
        seen += 1;
        assert_eq!(w.revenue, m.budget.revenue_avg, "{mi}");
        assert_eq!(w.debt, m.money.total_debt(), "{mi}");
        assert!(w.goods > Fixed::ZERO, "{mi}");
        assert_eq!(
            w.interest > Fixed::ZERO,
            m.money.debt_home > Fixed::ZERO,
            "{mi}"
        );
        // Beyond its revenue the state spends at most the deficit the debt rule allows, unless
        // its pay alone already takes more (the floor of the purchases).
        let spent = w.payroll + w.services + w.goods + w.works + w.interest;
        let room = bf_sim::econ::money::deficit_room(m);
        assert!(
            spent - w.revenue <= room || w.goods <= w.payroll * GOODS_PER_PAYROLL,
            "{mi}: spends {spent:?} of {:?} and {room:?}",
            w.revenue
        );
    }
    assert!(seen > 40, "{seen} countries with accounts");
    // The first Monday is 5 January.
    s.sim.run_until(Date::new(1925, 1, 7));
    for (mi, m) in s.world().econ.markets.iter().enumerate() {
        if m.budget.revenue > Fixed::ZERO {
            assert!(opening_accounts(m).is_none(), "{mi}");
        }
    }
}
