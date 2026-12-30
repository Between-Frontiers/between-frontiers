//! The state's payroll ahead (docs/state.pt-BR.md, "D1. Folha do Estado"): how many servants and
//! clergy a country will have and what they will cost, for the budget screen. A reading: nothing
//! here changes the world. The month's hiring and lay-offs ([`month_step`], [`hired_from`]) and
//! the week's pay ([`week_pay`]) are the functions the simulation itself runs, so the reading
//! cannot drift from the rule.

use laplace_schelling::Fixed;

use super::levers::{Levers, PAYROLL_CUT_PER_MONTH, collection_of};
use super::monthly::STATE_SHARE;
use super::{Economy, WAGE_WEIGHT, prof, public, workers};

/// Servants or clergy who enter (positive) or leave (negative) in a month, `gap` short of the
/// target: a tenth of what is missing is hired; the excess leaves only over a payroll the
/// government `fixed`, a [`PAYROLL_CUT_PER_MONTH`]th of it.
pub(crate) fn month_step(gap: i64, fixed: bool) -> i64 {
    match gap {
        1.. => (gap / 10).max(1),
        ..0 if fixed => -(-gap / PAYROLL_CUT_PER_MONTH).max(1),
        _ => 0,
    }
}

/// The trade the state hires from: the peasants while there are more of them than missing posts,
/// then the labourers.
pub(crate) fn hired_from(peasants: i64, gap: i64) -> usize {
    if peasants > gap {
        prof::PEASANT
    } else {
        prof::LABORER
    }
}

/// A week's pay of `size` people of profession `pi` on the state's payroll: the country's going
/// `wage` by the profession's weight, at `public_pay` over the private wage, of which the treasury
/// meets the share `paid` (`public::pay_share`).
pub(crate) fn week_pay(wage: Fixed, pi: usize, public_pay: Fixed, size: i64, paid: Fixed) -> Fixed {
    wage * WAGE_WEIGHT[pi] * public_pay * workers(size) * paid
}

/// The payroll of a country some months ahead. The soldiers are not in it: their number follows
/// the forces, not this lever.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ahead {
    pub months: u16,
    /// Civil servants and clergy, in people (posts are the workers among them).
    pub servants: i64,
    pub clergy: i64,
    /// What the servants and the clergy cost in a week paid in full, in real units.
    pub full: Fixed,
    /// What the treasury pays of it with the cash it has today.
    pub paid: Fixed,
    /// Share of the taxes due that the servants can collect, 0–1, over the population. The rule
    /// reads it only with `Switches::fiscal_capacity`.
    pub collects: Fixed,
}

/// Country `ci`'s payroll at each of `months` (ascending; 0 is today) were its levers `levers`.
/// `wage` is its entry of `monthly::market_wages`; `worth`, what a servant is worth with the
/// offices' computers (`admin::efficiency`, 1 without them).
///
/// It holds the population, the wage and the treasury's cash as they are today: births,
/// migration, and what the payroll itself does to the cash are not forecast, and the screen says
/// so. Men called up from the state's posts (`econ::called`) are counted as gone for good.
pub fn ahead(
    econ: &Economy,
    ci: usize,
    levers: &Levers,
    wage: Fixed,
    worth: Fixed,
    months: &[u16],
) -> Vec<Ahead> {
    let Some(m) = econ.markets.get(ci) else {
        return Vec::new();
    };
    let paid = public::pay_share(m);
    let public_pay = levers.public_pay();
    let fixed = levers.payroll();
    let share = |pi: usize| STATE_SHARE.iter().find(|s| s.0 == pi).map_or(0, |s| s.1);
    let posts = [prof::CIVIL_SERVANT, prof::CLERGY];
    // By region: its people, the servants and clergy, and the peasants and labourers to hire.
    let mut regions: Vec<(i64, [i64; 2], [i64; 2])> = econ
        .regions
        .iter()
        .filter(|r| usize::from(r.market) == ci)
        .map(|r| {
            let size = |p: usize| r.pops[p].size;
            (
                r.population(),
                posts.map(size),
                [size(prof::PEASANT), size(prof::LABORER)],
            )
        })
        .collect();
    let reading = |months: u16, regions: &[(i64, [i64; 2], [i64; 2])]| {
        let mut a = Ahead {
            months,
            servants: 0,
            clergy: 0,
            full: Fixed::ZERO,
            paid: Fixed::ZERO,
            collects: Fixed::ONE,
        };
        let (mut met, mut all) = (0i128, 0i128);
        for (total, have, _) in regions {
            a.servants += have[0];
            a.clergy += have[1];
            for (pi, n) in posts.into_iter().zip(have) {
                a.full += week_pay(wage, pi, public_pay, *n, Fixed::ONE);
                a.paid += week_pay(wage, pi, public_pay, *n, paid);
            }
            let needed = total * share(prof::CIVIL_SERVANT) / 1000;
            met += i128::from(collection_of(needed, have[0], worth).raw()) * i128::from(*total);
            all += i128::from(*total);
        }
        if all > 0 {
            a.collects = Fixed::from_raw((met / all) as i64);
        }
        a
    };
    let mut out = Vec::with_capacity(months.len());
    let mut now = 0;
    for &at in months {
        while now < at {
            for (total, have, hands) in &mut regions {
                for (i, pi) in posts.into_iter().enumerate() {
                    let target = *total * fixed.map_or(share(pi), |f| f[i]) / 1000;
                    let gap = target - have[i];
                    let step = month_step(gap, fixed.is_some());
                    if step < 0 {
                        let n = (-step).min(have[i]);
                        have[i] -= n;
                        hands[1] += n;
                    } else if step > 0 {
                        let from = usize::from(hired_from(hands[0], gap) != prof::PEASANT);
                        let n = step.min(hands[from]);
                        hands[from] -= n;
                        have[i] += n;
                    }
                }
            }
            now += 1;
        }
        out.push(reading(at, &regions));
    }
    out
}
