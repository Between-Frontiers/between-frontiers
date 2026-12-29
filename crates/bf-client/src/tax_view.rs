//! The income tax as the treasury folder tells it (`screens::tax_folder`): what the year's rule
//! (`econ::public::yearly_taxes`) would do to the fiscal correction next January with today's
//! accounts, and which of its cases that is. The rule itself is run on a copy of the market: no
//! limit of it is written here.

use bf_sim::econ::public::yearly_taxes;
use bf_sim::econ::state::Market;

/// The case of the rule that moves the correction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// Up: the treasury owes bills nobody would lend for.
    Empty,
    /// Up: the interest takes too much of the revenue.
    Dear,
    /// Up, back to 1 (`taxes_climb_back`).
    ClimbBack,
    /// Down: cash to spare.
    Surplus,
    /// Down, back to 1 (`taxes_come_down`).
    ComeDown,
    /// It would go up, and the order against the crisis holds it (`crisis_works`).
    Held,
    Still,
}

/// Next January's correction with today's accounts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaxOutlook {
    pub case: Case,
    pub adjust: f64,
    /// What the interest takes of the revenue.
    pub interest: f64,
}

/// The switches the rule reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct Switches {
    pub climb_back: bool,
    pub come_down: bool,
}

/// Runs the rule for `year` on a copy of `m`; `held` is the order that keeps January's rise.
pub fn outlook(m: &Market, year: i32, on: Switches, held: bool) -> TaxOutlook {
    let now = m.budget.adjust;
    let run = |on: Switches| {
        let mut m = m.clone();
        yearly_taxes(&mut m, year, on.climb_back, on.come_down);
        m.budget.adjust
    };
    let to = run(on);
    let case = if to > now && held {
        Case::Held
    } else if to > now {
        // Without the way back up, only the cost of the debt still raises it.
        let forced = run(Switches {
            climb_back: false,
            ..on
        });
        if forced <= now {
            Case::ClimbBack
        } else if m.treasury < laplace_schelling::Fixed::ZERO {
            Case::Empty
        } else {
            Case::Dear
        }
    } else if to < now {
        let cut = run(Switches {
            come_down: false,
            ..on
        });
        if cut < now {
            Case::Surplus
        } else {
            Case::ComeDown
        }
    } else {
        Case::Still
    };
    TaxOutlook {
        case,
        adjust: if case == Case::Held { now } else { to }.to_f64_lossy(),
        interest: bf_sim::econ::money::interest_share(m).to_f64_lossy(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laplace_schelling::Fixed;

    const ON: Switches = Switches {
        climb_back: true,
        come_down: true,
    };

    /// A market with a weekly revenue of 100, an interest bill, cash and a correction (per mille).
    fn market(interest: i64, cash: i64, adjust: i64) -> Market {
        let mut m = Market::default();
        m.budget.revenue_avg = Fixed::from_int(100);
        m.budget.interest = Fixed::from_int(interest);
        m.budget.adjust = Fixed::from_raw(adjust);
        m.treasury = Fixed::from_int(cash);
        m.gdp_last_year = Fixed::from_int(50_000);
        m
    }

    #[test]
    fn the_case_told_is_the_one_the_rule_takes() {
        for (interest, cash, adjust, held, case, to) in [
            (0, -10, 1000, false, Case::Empty, 1.10),
            (20, 500, 1000, false, Case::Dear, 1.05),
            (0, 500, 900, false, Case::ClimbBack, 0.95),
            (0, 3000, 1000, false, Case::Surplus, 0.95),
            (0, 1300, 1100, false, Case::ComeDown, 1.05),
            (20, 500, 1000, true, Case::Held, 1.0),
            (0, 500, 1000, false, Case::Still, 1.0),
        ] {
            let o = outlook(&market(interest, cash, adjust), 1930, ON, held);
            assert_eq!(o.case, case);
            assert!((o.adjust - to).abs() < 0.002, "{case:?}: {}", o.adjust);
        }
    }
}
