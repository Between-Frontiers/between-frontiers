//! The seller gets what the buyer paid (`game::Switches::seller_gets_what_was_paid`,
//! docs/economy.pt-BR.md, "O vendedor recebe o que se pagou"). The goods that clear state by
//! state (`econ::local`) and part by part (`econ::split`) have several prices in one country: who
//! buys from a neighbour pays the price of its own state, and the buyers in no state (the works,
//! the upkeep, the government) pay the country's. Before, the seller was paid at the price of its
//! own state whatever the buyer had paid, and the difference left or entered the country's money.
//! Here each state's sellers get the average of what their buyers paid.
//!
//! The shares bought and sold keep three decimals, so a few hundredths of a percent still part
//! what is paid from what is received: that remainder, with the last digits lost where wages and
//! profits are shared out, goes to the treasury by its own line ([`SalesState::rounding`]).

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::catalogue::{Catalogue, GoodIx};
use super::state::{Economy, Market, Region};
use super::{local, split};

/// Of the week's sales, what the rules plan with and what the treasury took. Empty with the
/// switch off.
#[derive(Clone, Debug, Default, Eq, Serialize, Deserialize)]
pub struct SalesState {
    /// By region, the average price its sellers got last week for each good that clears apart:
    /// the local goods, then the split ones (`Catalogue::local`, `Catalogue::split`). Zero where
    /// nothing was sold apart: the seller got the price of its state.
    pub received: Vec<Vec<Fixed>>,
    /// By market, what the treasury took last week (negative: gave) for the week's sales to close.
    pub rounding: Vec<Fixed>,
    /// By market and good, what was paid last week, imports taken out, and what the sellers got.
    /// For who checks the week: not saved, not in the hash.
    #[serde(skip)]
    pub book: Vec<Vec<Sale>>,
    /// By market, the money of the week that no sale explains, read from the balances of the
    /// accounts and not from the book: the last digits lost where wages and profits are shared
    /// out. Anything larger is a hole in the week. Not saved, not in the hash.
    #[serde(skip)]
    pub crumbs: Vec<Fixed>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sale {
    pub paid: Fixed,
    pub got: Fixed,
}

impl PartialEq for SalesState {
    fn eq(&self, o: &Self) -> bool {
        self.received == o.received && self.rounding == o.rounding
    }
}

impl HashState for SalesState {
    fn hash_state(&self, h: &mut StateHasher) {
        self.received.hash_state(h);
        self.rounding.hash_state(h);
    }
}

impl SalesState {
    pub fn is_empty(&self) -> bool {
        self.received.is_empty() && self.rounding.is_empty()
    }

    /// The prices region `ri` got last week: empty with the switch off.
    pub fn of(&self, ri: usize) -> &[Fixed] {
        self.received.get(ri).map_or(&[], Vec::as_slice)
    }
}

/// The average price each region's sellers get this week. `markets` with the country's prices of
/// the week (after `local::finish` and `split::finish`).
pub fn received(
    cat: &Catalogue,
    econ: &Economy,
    markets: &[Market],
    local: &local::Cleared,
    split: Option<&split::Cleared>,
    national: &[Vec<bool>],
) -> Vec<Vec<Fixed>> {
    // The average of two lots, by their quantities.
    let mean = |money: Fixed, q: Fixed, wide: Fixed, price: Fixed| {
        let all = q + wide;
        if all.is_positive() {
            (money + wide * price) / all
        } else {
            Fixed::ZERO
        }
    };
    econ.regions
        .iter()
        .enumerate()
        .map(|(ri, r)| {
            let mi = r.market as usize;
            let m = &markets[mi];
            let mut out = Vec::with_capacity(cat.local.len() + cat.split.len());
            for (li, &g) in cat.local.iter().enumerate() {
                let g = g as usize;
                out.push(if national[mi][li] {
                    Fixed::ZERO
                } else {
                    let (q, money) = local.near[ri][li];
                    mean(
                        money,
                        q,
                        local.leftover[ri][li] * m.sell_ratio[g],
                        m.price[g],
                    )
                });
            }
            for (si, &g) in cat.split.iter().enumerate() {
                let g = g as usize;
                // Every state of a part sells the same shares, so one without a plant of the good
                // knows what one would get.
                let part = split.and_then(|s| {
                    let l = s.regions[ri].get(si).filter(|l| l.price.is_positive())?;
                    Some((l.price, s.sold_here[ri][si]))
                });
                out.push(part.map_or(Fixed::ZERO, |(price, here)| {
                    let wide = (Fixed::ONE - here) * m.sell_ratio[g];
                    mean(here * price, here, wide, m.price[g])
                }));
            }
            out
        })
        .collect()
}

/// Each market's money: its people's savings, its fund and its treasury.
pub fn balances(regions: &[Region], markets: &[Market]) -> Vec<Fixed> {
    let mut all: Vec<Fixed> = markets.iter().map(|m| m.pool + m.treasury).collect();
    for r in regions {
        all[r.market as usize] += r.pops.iter().map(|p| p.savings).sum::<Fixed>();
    }
    all
}

/// Writes in the book what the buyers in no state paid (the government, the army, the upkeep),
/// what came from abroad less what went, and what the stocks sold. The works write their own.
pub fn country_wide(
    cat: &Catalogue,
    markets: &[Market],
    state: &[Vec<(GoodIx, Fixed)>],
    army: &[Fixed],
    upkeep: &[Vec<(GoodIx, Fixed)>],
    stocks: &[Vec<(usize, Fixed)>],
    book: &mut [Vec<Sale>],
) {
    let freight = cat.local.iter().find(|g| Some(**g) == cat.freight);
    for (mi, (m, book)) in markets.iter().zip(book).enumerate() {
        for &(g, q) in state[mi].iter().chain(&upkeep[mi]) {
            let g = g as usize;
            book[g].paid += q * m.buy_ratio[g] * m.price[g];
        }
        for &g in &cat.public_goods {
            let g = g as usize;
            book[g].paid += m.supply[g] * m.sell_ratio[g] * m.price[g];
        }
        if let (Some(&g), Some(&v)) = (freight, army.get(mi)) {
            book[g as usize].paid += v;
        }
        for (g, sale) in book.iter_mut().enumerate() {
            // As `week::trade_balances`: what goes back to the pool for what crossed the border.
            if m.contracted.iter().any(|c| usize::from(c.good) == g) {
                sale.paid -= m.trade_balance(g);
                continue;
            }
            let n = m.net_import[g];
            let share = if n > Fixed::ZERO {
                m.sell_ratio[g]
            } else {
                m.buy_ratio[g]
            };
            sale.paid -= n * share * m.price[g];
        }
        for &(g, v) in stocks.get(mi).into_iter().flatten() {
            book[g].got += v;
        }
    }
}

/// Closes the week: the treasury takes what the buyers paid and no seller got, and the crumbs, so
/// that the week makes and destroys no money. `had` is each market's money before the week, with
/// what the rules of the week bring into the market or take out of it on purpose: today the
/// settlement of the week before and the profits that leave.
///
/// The treasury takes `had − now` whole, whatever the book says: `rounding` is `left − crumbs`,
/// and `crumbs` is `now − had + left`. So this undoes, without a word, any money the week makes or
/// destroys. A rule that moves money into or out of a market during the week (credit a bank
/// creates, money the state issues) must put it in `had`, or its money goes back out through the
/// treasury. A new hole goes there too: the book only measures it, in `crumbs`, and
/// `bf-bench --sales-out` writes the largest of each year.
pub fn close(
    regions: &[Region],
    markets: &mut [Market],
    received: Vec<Vec<Fixed>>,
    had: Vec<Fixed>,
    book: Vec<Vec<Sale>>,
) -> SalesState {
    let left = |b: &Vec<Sale>| b.iter().map(|s| s.paid - s.got).sum::<Fixed>();
    // The sales leave `left` out of the accounts; what else is gone is in no line.
    let crumbs: Vec<Fixed> = balances(regions, markets)
        .into_iter()
        .zip(&had)
        .zip(&book)
        .map(|((now, had), b)| now - *had + left(b))
        .collect();
    let rounding: Vec<Fixed> = book
        .iter()
        .zip(&crumbs)
        .map(|(b, c)| left(b) - *c)
        .collect();
    for (m, v) in markets.iter_mut().zip(&rounding) {
        m.treasury += *v;
    }
    SalesState {
        received,
        rounding,
        book,
        crumbs,
    }
}
