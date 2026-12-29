//! The treasury week by week, as this session saw the weeks close: the save keeps only the last
//! one. A game opened from a save starts with that one and grows from there.

use std::sync::Arc;

use bf_sim::game::{GameWorld, Session};
use laplace_schelling::calendar::{Date, Weekday};
use serde::{Deserialize, Serialize};

use crate::government::{between_governments, primary};

/// Weeks the chart shows.
pub const SHOWN: usize = 26;
/// Weeks kept: those of the longest year and the chart's.
const KEPT: usize = 60;

/// The accounts of a week that closed, in dollars of the week (not of a year).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Week {
    /// The Monday it closed.
    pub day: Date,
    /// Revenue less spending, the interest left out ([`primary`]).
    pub primary: f64,
    /// Interest on the public debt.
    pub interest: f64,
    /// What the debts between governments brought less what they took.
    pub governments: f64,
}

impl Week {
    /// What is left after the interest and the debts between governments: the balance of the
    /// budget's screen, for one week.
    pub fn balance(&self) -> f64 {
        self.primary - self.interest + self.governments
    }

    /// The week pays its own spending and still falls short once the debts are paid.
    pub fn short_after_interest(&self) -> bool {
        self.primary > 0.0 && self.balance() < 0.0
    }

    /// The week of the player's country that closed on `day`, the day `session` has just run.
    pub(crate) fn closed_on(session: &Session, day: Date) -> Option<Self> {
        if day.weekday() != Weekday::Monday {
            return None;
        }
        Self::of(session.world(), place(session)?, day)
    }

    fn of(world: &GameWorld, ci: usize, day: Date) -> Option<Self> {
        let b = &world.econ.markets.get(ci)?.budget;
        let [received, paid] = between_governments(world, ci, b);
        Some(Self {
            day,
            primary: primary(b),
            interest: b.interest.to_f64_lossy() - paid,
            governments: received - paid,
        })
    }
}

/// The year so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YearSoFar {
    pub primary: f64,
    /// The first week counted, when the year's own first weeks were not seen.
    pub since: Option<Date>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BudgetWeeks {
    player: Option<String>,
    /// Oldest first.
    weeks: Vec<Week>,
    /// The weeks foreseen after those, oldest first (`crate::forecast`): each goes when its own
    /// closes.
    #[serde(skip)]
    ahead: Vec<Week>,
}

impl BudgetWeeks {
    /// The last week that closed; before any did, the first one foreseen.
    pub fn last(&self) -> Option<&Week> {
        self.known().last()
    }

    /// Whether [`Self::last`] is a forecast.
    pub fn foreseen(&self) -> bool {
        self.weeks.is_empty() && !self.ahead.is_empty()
    }

    fn known(&self) -> &[Week] {
        if self.weeks.is_empty() {
            &self.ahead[..self.ahead.len().min(1)]
        } else {
            &self.weeks
        }
    }

    /// The weeks foreseen, for the chart.
    pub fn ahead(&self) -> &[Week] {
        &self.ahead
    }

    pub(crate) fn foresee(&mut self, weeks: &[Week]) {
        let after = self.weeks.last().map(|w| w.day);
        self.ahead = weeks
            .iter()
            .filter(|w| Some(w.day) > after)
            .copied()
            .collect();
    }

    /// The chart's weeks, oldest first.
    pub fn shown(&self) -> &[Week] {
        &self.weeks[self.weeks.len().saturating_sub(SHOWN)..]
    }

    /// The primary result of the last week's year up to it.
    pub fn year(&self) -> Option<YearSoFar> {
        let known = self.known();
        let year = known.last()?.day.year;
        let mut of_year = known.iter().filter(|w| w.day.year == year).peekable();
        let first = of_year.peek()?.day;
        Some(YearSoFar {
            primary: of_year.map(|w| w.primary).sum(),
            since: (first.month > 1 || first.day > 7).then_some(first),
        })
    }

    /// `last` while the player leads the same country; else a new record, with the week the world
    /// itself still holds.
    pub fn kept(session: &Session, last: &Arc<Self>) -> Arc<Self> {
        if last.player.as_deref() == session.player() && last.player.is_some() {
            return Arc::clone(last);
        }
        let mut new = Self {
            player: session.player().map(str::to_owned),
            ..Self::default()
        };
        // The scenario opens with accounts of its own: only a week that was run has a demand.
        let world = session.world();
        if let Some(ci) = place(session)
            && (world.econ.markets.get(ci)).is_some_and(crate::forecast::week_closed_in)
        {
            new.push(Week::of(world, ci, last_monday(session.clock().date)));
        }
        Arc::new(new)
    }

    fn push(&mut self, week: Option<Week>) {
        if let Some(w) = &week {
            self.ahead.retain(|a| a.day > w.day);
        }
        self.weeks.extend(week);
        let over = self.weeks.len().saturating_sub(KEPT);
        self.weeks.drain(..over);
    }
}

/// Keeps the week that closed on `day`, the day the simulation has just run.
pub fn day_went_by(session: &Session, weeks: &mut Arc<BudgetWeeks>, day: Date) {
    if weeks.player.as_deref() != session.player() {
        return;
    }
    if let Some(week) = Week::closed_on(session, day) {
        Arc::make_mut(weeks).push(Some(week));
    }
}

fn place(session: &Session) -> Option<usize> {
    let tag = session.player()?;
    let countries = &session.world().countries;
    countries.iter().position(|(_, c)| c.tag == tag)
}

/// The last Monday before `today`, whose own day has not run yet.
fn last_monday(today: Date) -> Date {
    let mut day = Date::from_days(today.to_days() - 1);
    while day.weekday() != Weekday::Monday {
        day = Date::from_days(day.to_days() - 1);
    }
    day
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weeks(first: Date, primary: &[f64]) -> BudgetWeeks {
        let mut out = BudgetWeeks::default();
        for (k, p) in primary.iter().enumerate() {
            out.push(Some(Week {
                day: Date::from_days(first.to_days() + 7 * k as i64),
                primary: *p,
                interest: 2.0,
                governments: 0.0,
            }));
        }
        out
    }

    #[test]
    fn the_week_that_closed_is_the_monday_before_today() {
        // 5 January 1925 is a Monday.
        assert_eq!(last_monday(Date::new(1925, 1, 6)), Date::new(1925, 1, 5));
        assert_eq!(last_monday(Date::new(1925, 1, 12)), Date::new(1925, 1, 5));
        assert_eq!(last_monday(Date::new(1925, 1, 13)), Date::new(1925, 1, 12));
    }

    #[test]
    fn the_year_so_far_says_where_it_starts() {
        let whole = weeks(Date::new(1925, 1, 5), &[1.0, 2.0, 4.0]);
        let year = whole.year().unwrap();
        assert_eq!((year.primary, year.since), (7.0, None));
        let late = weeks(Date::new(1925, 3, 2), &[1.0, 2.0]);
        let year = late.year().unwrap();
        assert_eq!(
            (year.primary, year.since),
            (3.0, Some(Date::new(1925, 3, 2)))
        );
        // 27 December, then 3 January: only the new year's.
        let turned = weeks(Date::new(1926, 12, 27), &[5.0, 3.0]);
        let year = turned.year().unwrap();
        assert_eq!((year.primary, year.since), (3.0, None));
        assert_eq!(BudgetWeeks::default().year(), None);
    }

    #[test]
    fn a_whole_year_stays_and_the_chart_takes_its_half() {
        let long = weeks(Date::new(1925, 1, 5), &[1.0; 100]);
        assert_eq!((long.weeks.len(), long.shown().len()), (KEPT, SHOWN));
        let year = weeks(Date::new(1925, 1, 5), &[1.0; 52]).year().unwrap();
        assert_eq!((year.primary, year.since), (52.0, None));
    }

    #[test]
    fn a_surplus_the_interest_eats_is_marked() {
        let w = |primary: f64| *weeks(Date::new(1925, 1, 5), &[primary]).last().unwrap();
        assert!(w(1.0).short_after_interest());
        assert!(!w(3.0).short_after_interest());
        assert!(!w(-1.0).short_after_interest());
    }
}
