//! When each work of the queue will be ready, in the order the points really go to them: the
//! simulation's own delivery (`bf_sim::econ::construction::deliver`), week after week, on a copy
//! of the queue, with as many construction points a week as the country bought last week. A guess
//! of the screen's, not the simulation's: the building trade may grow, and the rule may queue
//! more works. A work paid by the month gets its parts on time: the fund is taken to have them.

use bf_sim::econ::Catalogue;
use bf_sim::econ::construction::{MIN_WEEKS, Slow, Waiting, deliver, queue_want};
use bf_sim::econ::parts;
use bf_sim::econ::state::{Market, Project};
use bf_sim::game::{GameWorld, Switches};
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

/// A country's queue in the order the week gives the points in, with its dates: the one reading
/// behind the works' screen, the journal and the outliner.
pub struct Queue {
    /// The country's market, its queue in the order the government fixed.
    pub market: Market,
    pub trade: Trade,
    pub forecast: Forecast,
}

impl Queue {
    /// `last`: what the same week's points were read as before ([`Trade::read`]).
    pub fn read(
        world: &GameWorld,
        country: usize,
        cat: &Catalogue,
        switches: &Switches,
        slow: Slow<'_>,
        last: Option<Trade>,
    ) -> Option<Self> {
        use bf_sim::econ::construction::{holders, stopped};
        let mut market = world.econ.markets.get(country)?.clone();
        if let Some(order) = world.levers.order(country) {
            bf_sim::econ::levers::order_queue(&mut market, order);
        }
        let held = (switches.occupied_works && !switches.occupier_works)
            .then(|| stopped(world))
            .flatten();
        let by = (switches.occupied_works && switches.occupier_works)
            .then(|| holders(world))
            .flatten();
        let waiting = Waiting {
            stopped: held.as_deref(),
            holders: by.as_deref().map(|h| (h, country as u16)),
            slow,
        };
        let trade = cat.construction.map_or_else(Trade::default, |g| {
            Trade::read(&market, usize::from(g), waiting, last)
        });
        let forecast = Forecast::of(&market.queue, trade, waiting);
        Some(Self {
            market,
            trade,
            forecast,
        })
    }
}

/// Why a work gets no points in the coming week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    /// The works before it take them all.
    Behind,
    /// Its land is held by another.
    Occupied,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forecast {
    /// By work of the queue, private ones too: the weeks until it is ready.
    pub weeks: Vec<Option<i64>>,
    /// By work of the queue: why it gets nothing in the coming week; `None` when it gets some.
    pub idle: Vec<Option<Idle>>,
    /// Points the queue gets in the coming week.
    pub delivered: f64,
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
        let goods = (queue.iter().filter_map(|p| p.unpaid.as_ref()))
            .flat_map(|u| u.goods.iter().map(|&(g, _)| usize::from(g) + 1))
            .max();
        let mut orders = vec![Fixed::ZERO; goods.unwrap_or(0)];
        let mut left: Vec<usize> = (0..queue.len()).collect();
        let mut out = Self {
            weeks: vec![None; queue.len()],
            ..Self::default()
        };
        for week in 1..=HORIZON {
            // The month turned: the next part of each work paid by the month.
            if week * 12 / 52 > (week - 1) * 12 / 52 {
                for p in &mut m.queue {
                    if let Some(share) = p.unpaid.as_ref().map(|u| u.month.min(u.share)) {
                        parts::release(p, share, &mut orders);
                    }
                }
            }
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
            if week == 1 {
                out.first_week(queue, &m.queue, &left, w);
            }
        }
        if out.idle.len() < queue.len() {
            // Nothing asked for in the first week: no work can take a point.
            out.first_week(queue, queue, &(0..queue.len()).collect::<Vec<_>>(), w);
        }
        out
    }

    /// What the first week gave: `after` is the queue left by it, its works the ones of `queue`
    /// at the places `left`.
    fn first_week(&mut self, queue: &[Project], after: &[Project], left: &[usize], w: Waiting<'_>) {
        self.idle = vec![None; queue.len()];
        self.delivered = queue.iter().map(|p| p.left.to_f64_lossy()).sum();
        for (&i, now) in left.iter().zip(after) {
            self.delivered -= now.left.to_f64_lossy();
            // One with nothing to take until its next part is not waiting for its turn.
            let between = queue[i].unpaid.is_some() && queue[i].left <= Fixed::ZERO;
            if now.left < queue[i].left || between {
                continue;
            }
            let alone = Market {
                queue: vec![queue[i].clone()],
                ..Market::empty(0)
            };
            self.idle[i] = Some(if queue_want(&alone, w) <= Fixed::ZERO {
                Idle::Occupied
            } else {
                Idle::Behind
            });
        }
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
            unpaid: None,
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

    /// A work paid over twelve months is ready with its last part, not with the first, and is not
    /// told to wait for its turn between two parts.
    #[test]
    fn a_work_paid_by_the_month_waits_for_its_parts() {
        let mut p = work(0, 2600, false);
        p.left = Fixed::from_int(200);
        p.unpaid = Some(bf_sim::econ::state::Unpaid {
            points: Fixed::from_int(2400),
            goods: vec![(3, Fixed::from_int(11))],
            share: Fixed::from_int(parts::WHOLE).mul_ratio(12, 13),
            month: Fixed::from_int(parts::WHOLE).mul_ratio(1, 13),
            waited: 0,
        });
        assert_eq!(p.lacking(), Fixed::from_int(2600));
        let f = Forecast::of(&[p.clone()], trade(1000, 0), Waiting::default());
        let weeks = f.weeks[0].expect("it is ready");
        assert!((52..=56).contains(&weeks), "{weeks}");
        p.left = Fixed::ZERO;
        let f = Forecast::of(&[p], trade(1000, 0), Waiting::default());
        assert_eq!(f.idle, [None]);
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
        assert_eq!(f.idle, [Some(Idle::Occupied), None]);
        let f = Forecast::of(&queue[..1], trade(100, 0), Waiting::new(Some(&stopped)));
        assert_eq!(f.idle, [Some(Idle::Occupied)]);
        assert_eq!(f.delivered, 0.0);
    }

    /// The first week: what the queue gets, and who gets nothing of it.
    #[test]
    fn the_first_week_tells_who_waits() {
        let queue = [work(0, 2600, true), work(1, 2600, false)];
        let of = |points| Forecast::of(&queue, trade(points, 0), Waiting::default());
        let f = of(150);
        assert_eq!(f.idle, [None, None]);
        assert!((f.delivered - 150.0).abs() < 0.01, "{}", f.delivered);
        assert_eq!(of(100).idle, [None, Some(Idle::Behind)]);
        let f = of(0);
        assert_eq!(f.idle, [Some(Idle::Behind); 2]);
        assert_eq!(f.weeks, [None, None]);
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
