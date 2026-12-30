//! What the payroll's page works out from the simulation's reading (`bf_sim::econ::payroll`): the
//! months ahead of a payroll, what it saves and what it stops collecting, and the months in which
//! something turns. Nothing here is a rule: the people come month by month from the simulation's
//! own functions, and the taxes from what it said last week.

use bf_sim::econ::levers::Levers;
use bf_sim::econ::payroll::{Ahead, Payroll};
use laplace_schelling::Fixed;

/// The months looked ahead: past twenty years the page only says that it takes longer.
pub const HORIZON: u16 = 300;
/// The longest told in years.
pub const TOLD: u16 = 240;
/// Below this share of the taxes collected there are too few servants: births alone leave a few
/// posts to fill every month.
pub const ENOUGH: f64 = 0.995;

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

/// A payroll month by month, from today.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub levers: Levers,
    pub rows: Vec<Ahead>,
    /// The soldiers' pay in full: their number is not this page's.
    pub soldiers: f64,
    /// The share of the pay the treasury meets.
    pub paid: f64,
    /// A week's taxes the servants collect when there are enough; `None` without the rule.
    pub due: Option<f64>,
}

impl Plan {
    pub fn read(p: &Payroll, levers: Levers, due: Option<f64>) -> Self {
        let months: Vec<u16> = (0..=HORIZON).collect();
        Self {
            rows: p.ahead(&levers, &months),
            soldiers: f(p.soldiers_pay(&levers)),
            paid: f(p.paid),
            due,
            levers,
        }
    }

    pub fn at(&self, month: u16) -> &Ahead {
        &self.rows[usize::from(month.min(HORIZON))]
    }

    /// A week's pay in full, soldiers included.
    pub fn full(&self, month: u16) -> f64 {
        f(self.at(month).full) + self.soldiers
    }

    /// What leaves the treasury for it in a week.
    pub fn spent(&self, month: u16) -> f64 {
        self.full(month) * self.paid
    }

    pub fn collected(&self, month: u16) -> Option<f64> {
        Some(self.due? * f(self.at(month).collects))
    }

    /// What the week brings the treasury at `month` over what `from` brings today: the taxes
    /// collected less the pay.
    pub fn over(&self, from: &Self, month: u16) -> f64 {
        let taxes = |p: &Self, m| p.collected(m).unwrap_or(0.0);
        taxes(self, month) - taxes(from, 0) + from.spent(0) - self.spent(month)
    }

    /// Whether the servants of `month` are enough for the taxes.
    pub fn enough(&self, month: u16) -> bool {
        f(self.at(month).collects) >= ENOUGH
    }

    /// The first month with too few servants.
    pub fn lacks(&self) -> Option<u16> {
        (0..=HORIZON).find(|m| !self.enough(*m))
    }

    /// The first month in which fewer servants lose more taxes than they save, against today at
    /// the same pay.
    pub fn loses(&self) -> Option<u16> {
        self.due?;
        (self.lacks()?..=HORIZON).find(|m| self.over(self, *m) < 0.0)
    }

    /// The month in which nobody else enters or leaves; `None` past [`HORIZON`].
    pub fn settles(&self) -> Option<u16> {
        let of = |a: &Ahead| (a.servants, a.clergy);
        let last = of(self.at(HORIZON));
        let at = self.rows.iter().position(|a| of(a) == last)? as u16;
        (at < HORIZON).then_some(at)
    }

    /// The first month in which half of the servants on the way to `target` moved.
    pub fn half(&self, target: i64) -> Option<u16> {
        let gap = |m: u16| (self.at(m).servants - target).abs();
        (1..=HORIZON).find(|m| 2 * gap(*m) <= gap(0))
    }

    /// Whether nobody enters or leaves in the year ahead.
    pub fn still(&self) -> bool {
        let of = |m| (self.at(m).servants, self.at(m).clergy);
        of(0) == of(12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thousand servants needed, `servants` a month; each costs one, and brings ten.
    fn plan(servants: impl Fn(u16) -> i64) -> Plan {
        let row = |months| {
            let n = servants(months);
            Ahead {
                months,
                servants: n,
                clergy: 0,
                missing: (1000 - n).max(0),
                full: Fixed::from_int(n),
                paid: Fixed::from_int(n),
                collects: Fixed::from_ratio(n.min(1000), 1000),
            }
        };
        Plan {
            levers: Levers::default(),
            rows: (0..=HORIZON).map(row).collect(),
            soldiers: 0.0,
            paid: 1.0,
            due: Some(10_000.0),
        }
    }

    #[test]
    fn a_payroll_that_shrinks_below_the_need_saves_first_and_loses_later() {
        // Ten a month from 1200 to 900: too few after the twentieth, and what it stops collecting
        // passes the 200 saved a few months on.
        let p = plan(|m| (1200 - i64::from(m) * 10).max(900));
        assert_eq!(p.lacks(), Some(21));
        assert!(p.over(&p, 12) > 0.0);
        let loses = p.loses().unwrap();
        assert!(loses > 21 && p.over(&p, loses) < 0.0 && p.over(&p, loses - 1) >= 0.0);
        assert_eq!(p.settles(), Some(30));
        assert_eq!(p.half(900), Some(15));
        assert!(!p.still());
    }

    #[test]
    fn enough_servants_who_stay_turn_nothing() {
        let p = plan(|_| 1000);
        assert_eq!((p.lacks(), p.loses(), p.settles()), (None, None, Some(0)));
        assert!(p.still() && p.over(&p, 12) == 0.0);
    }

    #[test]
    fn a_payroll_still_moving_at_the_end_does_not_settle() {
        assert_eq!(plan(|m| 5000 - i64::from(m)).settles(), None);
    }
}
