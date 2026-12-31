//! The seller chosen by the price of the good (`Switches::seller_by_good_price`,
//! docs/trade.pt-BR.md, "O vendedor pelo preço do bem").
//!
//! The month's preferences are by group of goods, on the seller's mean price in the group
//! (`trade::equilibrium`). Each good corrects that mean: the preference times
//! `(price of the good / mean of its group, both over base price, at that seller)^−σ`. The ratio
//! is kept by good and seller and moves at the pace of the preferences.

use super::{Catalogue, Market};
use laplace_schelling::Fixed;
use rayon::prelude::*;

/// By good, then by seller: the price of the good over the mean of its group, in thousandths;
/// zero for a good with no group or that does not travel.
pub type GoodPrices = Vec<Vec<u16>>;

/// The ratio stays between a quarter and four, as the cost in `trade::equilibrium` stays above a
/// quarter.
const RANGE: (i64, i64) = (250, 4000);

/// The ratios of today's prices.
fn today(cat: &Catalogue, markets: &[Market]) -> GoodPrices {
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); crate::economy::BUILDING_GROUPS.len()];
    for (g, good) in cat.goods.iter().enumerate() {
        if let Some(k) = cat.good_group[g].filter(|_| good.tradable) {
            members[usize::from(k)].push(g);
        }
    }
    let mut out = vec![Vec::new(); cat.goods.len()];
    for gs in members.iter().filter(|gs| !gs.is_empty()) {
        for &g in gs {
            out[g] = vec![0; markets.len()];
        }
        for (mi, m) in markets.iter().enumerate() {
            let over_base = |g: usize| m.clearing_price(g) / cat.goods[g].base_price;
            let mean = gs.iter().map(|&g| over_base(g)).sum::<Fixed>() / gs.len() as i64;
            for &g in gs {
                let ratio = match mean > Fixed::ZERO {
                    true => (over_base(g) / mean * 1000).to_int_floor(),
                    false => 1000,
                };
                out[g][mi] = ratio.clamp(RANGE.0, RANGE.1) as u16;
            }
        }
    }
    out
}

/// A month of habit: each ratio moves `step` of the way to today's, at once with none yet.
pub fn step(old: &[Vec<u16>], cat: &Catalogue, markets: &[Market], step: Fixed) -> GoodPrices {
    let mut new = today(cat, markets);
    for (g, row) in new.iter_mut().enumerate() {
        for (mi, now) in row.iter_mut().enumerate() {
            let was = old
                .get(g)
                .and_then(|r| r.get(mi))
                .map_or(0, |v| i64::from(*v));
            if was == 0 {
                continue;
            }
            let gap = i64::from(*now) - was;
            // A gap too small for a step closes.
            let moved = match (Fixed::from_int(gap) * step).to_int_floor() {
                0 => gap,
                v => v,
            };
            *now = (was + moved) as u16;
        }
    }
    new
}

/// How much more or less every buyer leans toward each seller for a good than for its group:
/// `ratio^−σ`, by good and seller.
#[derive(Default)]
pub struct ByGood(Vec<Vec<Fixed>>);

impl ByGood {
    pub fn of(cat: &Catalogue, prices: &[Vec<u16>]) -> Self {
        let sigma = cat.trade.sigma;
        Self(prices.par_iter().map(|r| leans(r, sigma)).collect())
    }

    /// The factors of good `g` by seller; `None` with the switch off or a good of no group.
    pub fn get(&self, g: usize) -> Option<&[Fixed]> {
        self.0.get(g).map(Vec::as_slice).filter(|r| !r.is_empty())
    }
}

/// The factors of one good by seller, from its ratios.
pub fn leans(ratios: &[u16], sigma: u8) -> Vec<Fixed> {
    ratios.iter().map(|v| lean(*v, sigma)).collect()
}

/// `(ratio / 1000)^−σ`; one for a good that is not made in the group.
fn lean(ratio: u16, sigma: u8) -> Fixed {
    if ratio == 0 {
        return Fixed::ONE;
    }
    let (r, one) = (i64::from(ratio), Fixed::ONE);
    // The power of the number above one, so that the rounding stays small.
    let (over, below) = (Fixed::from_ratio(r.max(1000), r.min(1000)), r < 1000);
    let p = (0..sigma).fold(one, |x, _| x * over);
    if below { p } else { one / p }
}

#[cfg(test)]
mod tests {
    use super::super::week::{GoodBuffers, GoodClearing};
    use super::*;

    #[test]
    fn a_good_at_the_mean_of_its_group_changes_nothing_and_a_cheap_one_draws_buyers() {
        assert_eq!(lean(1000, 5), Fixed::ONE);
        assert_eq!(lean(0, 5), Fixed::ONE);
        // A fifth cheaper: 1.25^5 = 3.05; a quarter dearer: its inverse.
        assert_eq!(lean(800, 5), Fixed::from_ratio(3052, 1000));
        assert_eq!(lean(1250, 5), Fixed::from_ratio(328, 1000));
        assert!(lean(4000, 5) > Fixed::ZERO, "never closes a pair");
    }

    /// Two sellers with the same mean in the group, each cheap in one good: the buyer takes more
    /// of each good from who sells it cheap. Without the correction it splits both in half.
    #[test]
    fn each_good_comes_from_who_sells_it_cheap() {
        let clearing = GoodClearing {
            markets: 3,
            groups: 1,
            reach: Fixed::ONE,
            prefs: (&[Fixed::ONE; 9], 3),
            import_factor: None,
            terms: None,
            closed: |_, _| false,
        };
        // Markets 0 and 1 sell a hundred over what they use; market 2 lacks fifty.
        let sides = |mi: usize| match mi {
            2 => (Fixed::ZERO, Fixed::from_int(50)),
            _ => (Fixed::from_int(100), Fixed::ZERO),
        };
        let from_first = |ratios: Option<[u16; 3]>| {
            let leans = ratios.map(|r| leans(&r, 5));
            let mut buf = GoodBuffers::default();
            clearing.sides(&mut buf, 0, sides, None);
            let habits: (&[_], &dyn Fn(usize) -> _, _) = (&[], &|_| None, leans.as_deref());
            clearing.clear(&mut buf, 0, Some(0), None, habits);
            buf.clear.exports[0]
        };
        let half = from_first(None);
        assert!((half - Fixed::from_int(25)).abs() < Fixed::from_ratio(1, 10));
        assert!(from_first(Some([800, 1200, 1000])) > half * 3 / 2);
        assert!(from_first(Some([1200, 800, 1000])) < half / 2);
    }
}
