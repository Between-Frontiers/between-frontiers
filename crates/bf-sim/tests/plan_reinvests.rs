//! The state's firms pay for works (switch `plan_reinvests`): of the profit the ownership law
//! sends to the treasury, half of `state_investment_share` stays in the investment fund.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::milli;
use bf_sim::game::Session;
use bf_sim::politics::{Scope, effect_index};
use bf_sim::polity::PLAN_RETURN;
use laplace_schelling::{Date, Fixed};

/// Of every country: the law's share of the investment, and what of the state's take of the
/// profits goes to the treasury after the first month's politics.
fn to_treasury(rules: &str) -> Vec<(Fixed, Fixed)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    let p = d.rules().politics.unwrap();
    let share = effect_index("state_investment_share").unwrap();
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.sim.run_until(Date::new(1925, 1, 9));
    let w = s.world();
    (w.econ.markets.iter().zip(&w.politics.laws))
        .map(|(m, laws)| {
            (
                milli(p.effects(laws, Scope::Metropole)[share].into()),
                m.laws.effects[0].state_profit_to_treasury,
            )
        })
        .collect()
}

#[test]
fn what_the_state_invests_does_not_reach_the_treasury() {
    let (off, on) = (to_treasury(""), to_treasury("plan_reinvests"));
    let mut fell = 0;
    for ((share, before), (_, after)) in off.iter().zip(&on) {
        assert_eq!(*after, *before * (Fixed::ONE - *share * PLAN_RETURN));
        fell += usize::from(after < before);
    }
    assert!(fell > 0, "no country has state firms");
}
