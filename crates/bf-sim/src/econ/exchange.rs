//! The exchange rate and foreign trade (docs/trade.pt-BR.md, "O câmbio e o comércio"). Two rules,
//! each behind its switch:
//!
//! - `Switches::exchange_moves_trade`: a cheap currency sells more abroad, a dear one less. The
//!   real exchange rate enters the price a buyer compares (`trade::equilibrium`) and what a
//!   country offers of its surplus (`Week::trade_by_pair`); what it seeks of its shortage has an
//!   elasticity too, zero in the data. Only quantities move: what a pair trades is still paid at
//!   base prices, the same sum leaving one market and entering the other.
//! - `Switches::balance_moves_exchange`: the external balance nobody holds back pushes a floating
//!   currency (`money::home_step`), and the currency returns to its parity more slowly. A country
//!   on gold or behind exchange control keeps its rate. Private capital is out of that balance
//!   and of its weekly limit: it moves the rate in the week it crosses the border
//!   (`FloatPush::moved`), and what is left to gain until the target shrinks with what comes in
//!   (`capital::standing`). Held back by the limit, the gain would stand while the money of the
//!   world came in after it.

use std::sync::Arc;

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::money::INDEX_BASE;
use super::state::Market;

/// The factors are in parts per billion: `Fixed` keeps three digits, too few for a week's push.
const PPB: i64 = 1_000_000_000;

/// `data/economy/exchange.ron`; the sources are there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExchangeDef {
    /// Elasticity of the exports offered to the real exchange rate, thousandths.
    pub exports: i64,
    /// Elasticity of the imports sought, thousandths.
    pub imports: i64,
    /// Weeks over which trade follows the real exchange rate.
    pub trade_weeks: i64,
    /// Per cent a floating currency moves for a balance of 1 % of a year's GDP, thousandths.
    pub push: i64,
    /// Weeks of the mean of the balance.
    pub balance_weeks: i64,
    /// The most the balance moves the rate in a week, thousandths.
    pub most_a_week: i64,
    /// Weeks of the return to the target while floating.
    pub return_weeks: i64,
}

/// The rules in force: the data and which of the two switches are on.
#[derive(Clone, Debug)]
pub struct ExchangeRules {
    pub def: Arc<ExchangeDef>,
    /// `Switches::exchange_moves_trade`.
    pub trade: bool,
    /// `Switches::balance_moves_exchange`, with `payments_settle` and `gold_standard`.
    pub balance: bool,
    /// A measurement's probe (`bf-bench`): this market trades as if its real exchange rate were
    /// held at this value. Never set by the game.
    pub hold: Option<(usize, Fixed)>,
}

/// What the external balance does to a floating currency this week (`gold::Peg::float`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloatPush {
    /// Added to the rate, parts per billion of it: above zero the currency gets cheaper.
    pub push: i64,
    /// Weeks of the return to the target.
    pub return_weeks: i64,
    /// `ExchangeDef::push`: what private capital moves the rate by, without the weekly limit.
    pub capital: i64,
}

impl FloatPush {
    /// The rate after private capital of `inflow`, net, came in (below zero: left) this week.
    pub fn moved(&self, rate: Fixed, inflow: Fixed, gdp: Fixed) -> Fixed {
        if gdp <= Fixed::ZERO {
            return rate;
        }
        let one = i128::from(PPB);
        let share = i128::from(inflow.raw()) * one / i128::from(gdp.raw());
        let push = (share * i128::from(self.capital) / 1000).clamp(-one, one / 2);
        rate - rate.mul_ratio(push as i64, PPB)
    }

    /// The inflow that would bring the rate down to `target`; zero at or below it.
    pub fn room(&self, rate: Fixed, target: Fixed, gdp: Fixed) -> Fixed {
        if rate <= target || gdp <= Fixed::ZERO || self.capital <= 0 {
            return Fixed::ZERO;
        }
        gdp.mul_div(rate - target, rate)
            .mul_ratio(1000, self.capital)
    }

    /// The rate after the push.
    pub fn pushed(&self, rate: Fixed) -> Fixed {
        rate + rate.mul_ratio(self.push, PPB)
    }

    /// Share of the gap to the target closed in a year.
    pub fn closed_in_a_year(&self) -> Fixed {
        let weeks = i128::from(self.return_weeks.max(1));
        let one = i128::from(PPB);
        let left = (0..52).fold(one, |left, _| left - left / weeks);
        Fixed::from_ratio((one - left) as i64, PPB)
    }
}

/// By market; each list is empty while its switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeState {
    /// The real exchange rate trade follows (100: parity; above, cheap), smoothed.
    pub real: Vec<Fixed>,
    /// The week's external balance, local real units, smoothed.
    pub balance: Vec<Fixed>,
    /// The private capital that came in last week, net: it moved the rate already, and is out of
    /// the balance that pushes it.
    #[serde(default)]
    pub capital: Vec<Fixed>,
    /// The price of arrival (`Switches::arrival_price`).
    pub arrival: super::arrival::ArrivalState,
}

impl ExchangeState {
    pub fn is_empty(&self) -> bool {
        self.real.is_empty() && self.balance.is_empty() && self.arrival.is_empty()
    }

    /// What the rate does to each market's trade this week. A market with no history yet trades
    /// at parity.
    pub fn terms(&self, def: &ExchangeDef, markets: usize) -> Vec<Terms> {
        (0..markets)
            .map(|mi| Terms::of(def, self.real.get(mi).copied().unwrap_or(INDEX_BASE)))
            .collect()
    }

    /// After the week's rates: trade follows each real exchange rate part of the way.
    pub fn follow(&mut self, rules: &ExchangeRules, markets: &[Market]) {
        self.real.resize(markets.len(), INDEX_BASE);
        for (mi, (real, m)) in self.real.iter_mut().zip(markets).enumerate() {
            let now = match rules.hold {
                Some((held, at)) if held == mi => at,
                _ => m.money.real_exchange(),
            };
            *real += (now - *real) / rules.def.trade_weeks.max(1);
        }
    }

    /// The week's settled balances (`settled`), without private capital, join the mean, and what it does to each currency if it floats.
    pub fn push(
        &mut self,
        def: &ExchangeDef,
        settled: &[Fixed],
        markets: &[Market],
    ) -> Vec<FloatPush> {
        self.balance.resize(markets.len(), Fixed::ZERO);
        let most = i128::from(def.most_a_week) * i128::from(PPB) / 1000;
        self.balance
            .iter_mut()
            .zip(markets)
            .enumerate()
            .map(|(mi, (mean, m))| {
                let of = |v: &[Fixed]| v.get(mi).copied().unwrap_or(Fixed::ZERO);
                let week = of(settled) - of(&self.capital);
                *mean += (week - *mean) / def.balance_weeks.max(1);
                let gdp = i128::from(m.gdp_last_year.raw());
                let push = if gdp > 0 {
                    let share = -i128::from(mean.raw()) * i128::from(PPB) / gdp;
                    (share * i128::from(def.push) / 1000).clamp(-most, most)
                } else {
                    0
                };
                FloatPush {
                    push: push as i64,
                    return_weeks: def.return_weeks,
                    capital: def.push,
                }
            })
            .collect()
    }
}

impl HashState for ExchangeState {
    fn hash_state(&self, h: &mut StateHasher) {
        self.real.hash_state(h);
        self.balance.hash_state(h);
        self.capital.hash_state(h);
        if !self.arrival.is_empty() {
            self.arrival.hash_state(h);
        }
    }
}

/// What a market's exchange rate does to its trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    /// The real exchange rate, 100 at parity.
    pub real: Fixed,
    /// Factor on the surplus offered abroad, parts per billion.
    offered: i64,
    /// Factor on the shortage sought abroad, parts per billion.
    sought: i64,
}

impl Terms {
    /// `real`: 100 at parity.
    pub fn of(def: &ExchangeDef, real: Fixed) -> Self {
        Self {
            real,
            offered: power(real, def.exports),
            sought: power(real, -def.imports),
        }
    }

    /// A price of the market as a buyer abroad sees it, on the footing of its own.
    pub fn seen(&self, price: Fixed) -> Fixed {
        if self.real <= Fixed::ZERO {
            return price;
        }
        price.mul_div(INDEX_BASE, self.real)
    }

    /// What the market offers abroad of a surplus, never more than it makes.
    pub fn offer(&self, surplus: Fixed, made: Fixed) -> Fixed {
        surplus.mul_ratio(self.offered, PPB).min(made.max(surplus))
    }

    /// What the market seeks abroad of a shortage.
    pub fn seek(&self, shortage: Fixed) -> Fixed {
        shortage.mul_ratio(self.sought, PPB)
    }
}

/// The real exchange rate over parity to the power `e` / 1000, in parts per billion and in
/// integers; exactly one at parity.
fn power(real: Fixed, e: i64) -> i64 {
    if real == INDEX_BASE || e == 0 || real <= Fixed::ZERO {
        return PPB;
    }
    let one = i128::from(PPB);
    let x = i128::from(real.raw()) * one / i128::from(INDEX_BASE.raw());
    let z = super::tractor::ln(x) * i128::from(e) / 1000;
    let down = crate::war::target::exp_neg(z.unsigned_abs()) as i128;
    let y = if z < 0 { down } else { one * one / down.max(1) };
    i64::try_from(y).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_fills_the_room_brings_the_rate_to_its_target() {
        let f = FloatPush {
            push: 0,
            return_weeks: 104,
            capital: 1500,
        };
        let (rate, target) = (Fixed::from_int(100), Fixed::from_int(82));
        let gdp = Fixed::from_int(16_100);
        let room = f.room(rate, target, gdp);
        // 18 % at 1.5 for each point of GDP: 12 points.
        assert_eq!(room, gdp.mul_ratio(12, 100));
        assert!((f.moved(rate, room, gdp) - target).abs() <= Fixed::EPSILON);
        assert!(f.moved(rate, -room, gdp) > rate);
        assert_eq!(f.room(target, rate, gdp), Fixed::ZERO);
    }

    fn def() -> ExchangeDef {
        ExchangeDef {
            exports: 900,
            imports: 400,
            trade_weeks: 52,
            push: 1500,
            balance_weeks: 13,
            most_a_week: 10,
            return_weeks: 104,
        }
    }

    fn near(a: f64, b: f64, within: f64) {
        assert!((a - b).abs() < within, "{a} against {b}");
    }

    fn share(ppb: i64) -> f64 {
        ppb as f64 / PPB as f64
    }

    #[test]
    fn at_parity_nothing_moves() {
        let t = Terms::of(&def(), INDEX_BASE);
        let q = Fixed::from_raw(123_457);
        assert_eq!((t.seen(q), t.offer(q, q), t.seek(q)), (q, q, q));
    }

    #[test]
    fn a_cheap_currency_offers_more_and_seeks_less() {
        for real in [25, 80, 110, 160, 400] {
            let t = Terms::of(&def(), Fixed::from_int(real));
            let r = real as f64 / 100.0;
            near(share(t.offered), libm::pow(r, 0.9), 1e-6);
            near(share(t.sought), libm::pow(r, -0.4), 1e-6);
        }
    }

    #[test]
    fn nobody_offers_more_than_it_makes() {
        let t = Terms::of(&def(), Fixed::from_int(400));
        let (surplus, made) = (Fixed::from_int(60), Fixed::from_int(100));
        assert_eq!(t.offer(surplus, made), made);
    }

    #[test]
    fn a_lasting_deficit_pushes_the_rate_and_a_surplus_pulls_it() {
        let mut m = Market::empty(0);
        m.gdp_last_year = Fixed::from_int(5_200_000);
        // 3 % of GDP a year: 3,000 a week.
        let week = Fixed::from_int(-3_000);
        let mut s = ExchangeState::default();
        let mut last = Vec::new();
        for _ in 0..200 {
            last = s.push(&def(), &[week, -week], &[m.clone(), m.clone()]);
        }
        // 3 % / 52 × 1.5.
        near(share(last[0].push), 0.03 / 52.0 * 1.5, 1e-7);
        near(share(last[1].push), -0.03 / 52.0 * 1.5, 1e-7);
        // A crash is capped at 1 % a week.
        let crash = s.push(&def(), &[Fixed::from_int(-9_000_000)], &[m]);
        assert_eq!(crash[0].push, PPB / 100);
    }

    #[test]
    fn the_return_closes_two_fifths_of_the_gap_in_a_year() {
        let p = FloatPush {
            push: 0,
            return_weeks: 104,
            capital: 1500,
        };
        let year = p.closed_in_a_year().to_f64_lossy();
        near(year, 1.0 - libm::pow(103.0 / 104.0, 52.0), 1e-3);
    }

    #[test]
    fn trade_follows_the_rate_over_a_year() {
        let mut m = Market::empty(0);
        m.money.parity = INDEX_BASE;
        m.money.exchange_rate = Fixed::from_int(110);
        let rules = ExchangeRules {
            def: Arc::new(def()),
            trade: true,
            balance: false,
            hold: Some((1, Fixed::from_int(120))),
        };
        let mut s = ExchangeState::default();
        for _ in 0..52 {
            s.follow(&rules, &[m.clone(), m.clone()]);
        }
        let share = 1.0 - libm::pow(51.0 / 52.0, 52.0);
        near(s.real[0].to_f64_lossy(), 100.0 + 10.0 * share, 0.05);
        near(s.real[1].to_f64_lossy(), 100.0 + 20.0 * share, 0.05);
        assert!(s.balance.is_empty());
    }
}
