//! When each work of the queue will be ready, in the order the points really go to them: the
//! simulation's own delivery (`bf_sim::econ::construction::deliver`), week after week, on a copy
//! of the queue, with as many construction points a week as the country bought last week. A guess
//! of the screen's, not the simulation's: the building trade may grow, and the rule may queue
//! more works.

use bf_sim::econ::construction::{MIN_WEEKS, Waiting, deliver, queue_want};
use bf_sim::econ::state::{Market, Project};
use laplace_schelling::Fixed;

/// Weeks looked ahead; a work not ready by then has no date.
pub const HORIZON: i64 = 520;

/// The construction points of a week, from last week's market.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trade {
    /// The demand it was read from: a new week has another.
    demand: Fixed,
    /// Points the country can have in a week.
    points: Fixed,
    /// Points asked for by others than the queue.
    others: Fixed,
}

impl Trade {
    /// Last week's market of the construction good `good`. A work asked for since is in the queue
    /// but not in last week's demand, so `last`, read in the same week, stands.
    pub fn read(m: &Market, good: usize, w: Waiting<'_>, last: Option<Trade>) -> Self {
        let at = |v: &[Fixed]| v.get(good).copied().unwrap_or(Fixed::ZERO);
        let demand = at(&m.demand);
        if let Some(last) = last.filter(|l| l.demand == demand) {
            return last;
        }
        Self {
            demand,
            points: (demand * at(&m.buy_ratio)).max(at(&m.supply)),
            others: (demand - queue_want(m, w)).max(Fixed::ZERO),
        }
    }

    /// Share of what the queue asks (`want`) that it gets.
    fn share(self, want: Fixed) -> Fixed {
        let all = want + self.others;
        if all <= self.points || all <= Fixed::ZERO {
            Fixed::ONE
        } else {
            self.points / all
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forecast {
    /// By work of the queue, private ones too: the weeks until it is ready.
    pub weeks: Vec<Option<i64>>,
    /// Points the queue leaves each week, for a work at its end.
    spare: Vec<f64>,
}

impl Forecast {
    /// The queue as it is, already in the order the week gives the points in.
    pub fn of(queue: &[Project], trade: Trade, w: Waiting<'_>) -> Self {
        let mut m = Market {
            queue: queue.to_vec(),
            ..Market::empty(0)
        };
        let mut left: Vec<usize> = (0..queue.len()).collect();
        let mut out = Self {
            weeks: vec![None; queue.len()],
            spare: Vec::new(),
        };
        for week in 1..=HORIZON {
            let want = queue_want(&m, w);
            let share = trade.share(want);
            out.spare
                .push((trade.points - want - trade.others).to_f64_lossy().max(0.0));
            if want <= Fixed::ZERO {
                continue;
            }
            let done = deliver(&mut m, share, Fixed::ZERO, w).done;
            // Those done leave the queue in its order; the rest keep theirs.
            let mut done = done.iter().peekable();
            left.retain(|&i| {
                let p = &queue[i];
                let gone = done.next_if(|d| {
                    (d.region, d.kind, d.method, d.public, d.points)
                        == (p.region, p.kind, p.method, p.public, p.points)
                });
                if gone.is_some() {
                    out.weeks[i] = Some(week);
                }
                gone.is_none()
            });
        }
        out
    }

    /// The weeks a work of `points` asked for now, last in the queue, would take.
    pub fn new_work(&self, points: f64) -> Option<i64> {
        let most = points / MIN_WEEKS as f64;
        let mut left = points;
        for (i, spare) in self.spare.iter().enumerate() {
            left -= spare.min(most);
            if left <= points * 1e-6 {
                return Some(i as i64 + 1);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(region: u32, points: i64, public: bool) -> Project {
        Project {
            region,
            kind: 0,
            method: 0,
            public,
            points: Fixed::from_int(points),
            left: Fixed::from_int(points),
        }
    }

    fn trade(points: i64, others: i64) -> Trade {
        Trade {
            demand: Fixed::ZERO,
            points: Fixed::from_int(points),
            others: Fixed::from_int(others),
        }
    }

    /// With points for one work at a time, the second waits for the first: the queue's order is
    /// in the dates.
    #[test]
    fn a_later_work_is_ready_later() {
        let queue = [work(0, 2600, true), work(1, 2600, false)];
        let f = Forecast::of(&queue, trade(100, 0), Waiting::default());
        assert_eq!(f.weeks[0], Some(26));
        assert_eq!(f.weeks[1], Some(52));
        // With points for both, neither waits.
        let f = Forecast::of(&queue, trade(200, 0), Waiting::default());
        assert_eq!(f.weeks, [Some(26), Some(26)]);
    }

    /// Two works alike, one half done: each keeps its own date.
    #[test]
    fn works_alike_keep_their_dates() {
        let mut half = work(0, 2600, true);
        half.left = Fixed::from_int(1300);
        let queue = [half, work(0, 2600, true)];
        let f = Forecast::of(&queue, trade(1000, 0), Waiting::default());
        assert_eq!(f.weeks, [Some(13), Some(26)]);
    }

    #[test]
    fn a_work_on_occupied_land_has_no_date() {
        let queue = [work(1, 2600, true), work(0, 2600, true)];
        let stopped = [false, true];
        let f = Forecast::of(&queue, trade(100, 0), Waiting::new(Some(&stopped)));
        assert_eq!(f.weeks, [None, Some(26)]);
    }

    #[test]
    fn a_new_work_takes_what_the_queue_leaves() {
        let queue = [work(0, 2600, true)];
        let f = Forecast::of(&queue, trade(100, 0), Waiting::default());
        assert_eq!(f.new_work(2600.0), Some(52));
        let f = Forecast::of(&queue, trade(200, 0), Waiting::default());
        assert_eq!(f.new_work(2600.0), Some(26));
        assert_eq!(
            Forecast::of(&queue, trade(0, 0), Waiting::default()).new_work(1.0),
            None
        );
    }

    /// A work asked for in the week does not change what the others asked for in it.
    #[test]
    fn the_same_week_keeps_its_trade() {
        let mut m = Market::empty(1);
        m.queue = vec![work(0, 2600, true)];
        m.demand[0] = Fixed::from_int(150);
        m.buy_ratio[0] = Fixed::ONE;
        let first = Trade::read(&m, 0, Waiting::default(), None);
        assert_eq!(first.others, Fixed::from_int(50));
        m.queue.push(work(1, 2600, true));
        assert_eq!(Trade::read(&m, 0, Waiting::default(), Some(first)), first);
        m.demand[0] = Fixed::from_int(260);
        let next = Trade::read(&m, 0, Waiting::default(), Some(first));
        assert_eq!(next.others, Fixed::from_int(60));
    }
}
