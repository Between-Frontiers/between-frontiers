//! What the currency was worth and what the reserves were, week by week, as this session saw
//! them: the save keeps neither. A game opened from a save starts its series that day.

use std::sync::Arc;

use bf_sim::game::Session;
use laplace_schelling::calendar::Date;

use crate::gold_view::GoldView;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoldWeek {
    pub day: Date,
    /// 1 in 1925 ([`GoldView::worth`]).
    pub worth: f64,
    /// Gold and foreign exchange, as [`GoldView`] counts them.
    pub reserves: f64,
}

#[derive(Clone, Debug, Default)]
pub struct GoldWeeks {
    player: Option<String>,
    /// Oldest first.
    pub weeks: Arc<Vec<GoldWeek>>,
}

impl GoldWeeks {
    /// Keeps today's figures once a week has gone by since the last kept; another player starts
    /// another series.
    pub fn look(&mut self, session: &Session) {
        let player = session.player();
        if self.player.as_deref() != player {
            self.player = player.map(str::to_owned);
            self.weeks = Arc::default();
        }
        let day = session.clock().date;
        let last = self.weeks.last().map(|w| w.day.to_days());
        if last.is_some_and(|d| day.to_days() < d + 7) {
            return;
        }
        let w = session.world();
        let Some(ci) = player.and_then(|t| w.countries.iter().position(|(_, c)| c.tag == t)) else {
            return;
        };
        let (Some(m), Some(r)) = (w.econ.markets.get(ci), w.reserves.markets.get(ci)) else {
            return;
        };
        let fx: f64 = r.fx.iter().map(|x| x.1.to_f64_lossy()).sum();
        Arc::make_mut(&mut self.weeks).push(GoldWeek {
            day,
            worth: GoldView::worth(m.money.exchange_rate.to_f64_lossy()),
            reserves: r.gold.to_f64_lossy() + fx,
        });
    }
}

/// At most `most` of the weeks, evenly apart, the first and the last among them.
pub fn thinned(weeks: &[GoldWeek], most: usize) -> Vec<GoldWeek> {
    if weeks.len() <= most || most < 2 {
        return weeks.to_vec();
    }
    (0..most)
        .map(|k| weeks[k * (weeks.len() - 1) / (most - 1)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_series_keeps_its_ends() {
        let weeks: Vec<GoldWeek> = (0..5200)
            .map(|k| GoldWeek {
                day: Date::from_days(Date::new(1925, 1, 1).to_days() + k * 7),
                worth: 1.0,
                reserves: 0.0,
            })
            .collect();
        let t = thinned(&weeks, 200);
        assert_eq!(t.len(), 200);
        assert_eq!((t[0], t[199]), (weeks[0], weeks[5199]));
        assert_eq!(thinned(&weeks[..3], 200).len(), 3);
    }
}
