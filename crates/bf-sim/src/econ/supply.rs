//! Supply contracts between two countries (switch `supply_contracts`; docs/trade.pt-BR.md,
//! "Contratos de fornecimento"): a quantity of a good a year goes from one market to the other,
//! ahead of the seller's own buyers.
//!
//! The week, by good (`econ::week`):
//!
//! 1. What is due leaves the seller's supply and enters the buyer's before surplus and shortage are
//!    counted. Free trade shares out only the rest.
//! 2. The buyer offers abroad no more than it would without the contract; what it does not use
//!    stays and lowers its price. The seller, if left short, may buy of anyone but that buyer.
//! 3. The delivery is sold whole. The shortage it leaves falls on who buys at the seller's home,
//!    whose price sees all the demand ([`Contracted`], `week::clear_market`,
//!    `week::trade_balances`).

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::catalogue::GoodIx;
use super::trade::split_exact_into;

/// What a contract sends this week, or should.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub good: GoodIx,
    pub seller: u16,
    pub buyer: u16,
    pub quantity: Fixed,
}

impl HashState for Lot {
    fn hash_state(&self, h: &mut StateHasher) {
        for x in [self.good, self.seller, self.buyer] {
            h.write_u16(x);
        }
        self.quantity.hash_state(h);
    }
}

/// Of a good, what left a market under contract in the last week and what came to it. Both are in
/// `Market::net_import`, and what left is in the supply and in the demand of the market, as any
/// export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contracted {
    pub good: GoodIx,
    pub left: Fixed,
    pub came: Fixed,
}

impl HashState for Contracted {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u16(self.good);
        self.left.hash_state(h);
        self.came.hash_state(h);
    }
}

/// The contracts' side of the week, kept with the world (`GameWorld::supply`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyState {
    /// What each contract in force is due to send a week.
    pub due: Vec<Lot>,
    /// What each of them sent in the last week, in the same order.
    pub sent: Vec<Fixed>,
    /// Of the goods under contract, the world price ([`free_price`]) of the last week that had
    /// one, sorted by good.
    pub world_price: Vec<(GoodIx, Fixed)>,
}

impl SupplyState {
    pub fn is_empty(&self) -> bool {
        self.due.is_empty() && self.sent.is_empty() && self.world_price.is_empty()
    }

    /// The last known world price of `good`; its base price if it never had one.
    pub fn price_of(&self, good: GoodIx, base: Fixed) -> Fixed {
        (self.world_price.binary_search_by_key(&good, |x| x.0))
            .map_or(base, |i| self.world_price[i].1)
    }

    /// Closes the week: what was sent and what the goods under contract are worth in the world.
    /// A good that lost its last contract is forgotten.
    pub(crate) fn close_week(&mut self, sent: Option<&[Lot]>, markets: &[super::Market]) {
        self.sent = match sent {
            Some(lots) => lots.iter().map(|l| l.quantity).collect(),
            None => vec![Fixed::ZERO; self.due.len()],
        };
        let mut goods: Vec<GoodIx> = self.due.iter().map(|l| l.good).collect();
        goods.sort_unstable();
        goods.dedup();
        let last = std::mem::take(&mut self.world_price);
        self.world_price = (goods.into_iter())
            .filter_map(|g| {
                let known = || last.iter().find(|x| x.0 == g).map(|x| x.1);
                let p = free_price(markets, usize::from(g)).or_else(known)?;
                Some((g, p))
            })
            .collect();
    }
}

impl HashState for SupplyState {
    fn hash_state(&self, h: &mut StateHasher) {
        self.due.hash_state(h);
        self.sent.hash_state(h);
        h.write_u64(self.world_price.len() as u64);
        for (g, p) in &self.world_price {
            h.write_u16(*g);
            p.hash_state(h);
        }
    }
}

/// The world price of `good`: the home prices of the countries that sold it abroad in the last
/// week, weighed by how much each sold. Only free trade counts: the shortage a contract opens at
/// the seller's home does not move what the contract itself is settled at. `None` in a week
/// without free trade of it.
pub fn free_price(markets: &[super::Market], good: usize) -> Option<Fixed> {
    let (mut worth, mut sold) = (0i128, 0i128);
    for m in markets {
        let q = i128::from(m.crossing(good).free.raw());
        worth += q * i128::from(m.price[good].raw());
        sold += q;
    }
    (sold > 0).then(|| Fixed::from_raw((worth / sold) as i64))
}

/// What crossed a market's border of one good in the last week.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crossing {
    /// Free imports and what came under contract: sold in the market with its own output.
    pub came: Fixed,
    /// Free exports: bought in the market with its own demand, at the same share.
    pub free: Fixed,
    /// Left under contract, whole.
    pub contract: Fixed,
}

impl super::state::Market {
    pub fn contracted(&self, good: usize) -> Contracted {
        (self.contracted.iter())
            .find(|c| usize::from(c.good) == good)
            .copied()
            .unwrap_or_default()
    }

    /// [`Market::net_import`](super::state::Market::net_import) in its parts.
    pub fn crossing(&self, good: usize) -> Crossing {
        let c = self.contracted(good);
        let free = self.net_import[good] + c.left - c.came;
        Crossing {
            came: free.max(Fixed::ZERO) + c.came,
            free: (-free).max(Fixed::ZERO),
            contract: c.left,
        }
    }

    /// What the market's trade in `good` moved at its prices: what its buyers paid for what came,
    /// less what its sellers were paid for what left.
    pub fn trade_balance(&self, good: usize) -> Fixed {
        let (x, p) = (self.crossing(good), self.price[good]);
        let mut paid = Fixed::ZERO;
        if x.came > Fixed::ZERO {
            paid += x.came * self.sell_ratio[good] * p;
        }
        if x.free > Fixed::ZERO {
            paid -= x.free * self.buy_ratio[good] * p;
        }
        paid - x.contract * p
    }
}

/// The week's deliveries: each lot as it leaves, and what they take from and bring to each market.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deliveries {
    /// In the order of the lots given: less than was due where the seller has not enough.
    pub sent: Vec<Lot>,
    /// By market, sorted by good.
    pub markets: Vec<Vec<Contracted>>,
}

impl Deliveries {
    /// What `due` sends out of `supply` (by market and good). The contracts of one seller for one
    /// good share what it has in proportion to what they are due. A closed pair sends nothing.
    pub fn of(due: &[Lot], supply: &[Vec<Fixed>], closed: impl Fn(usize, usize) -> bool) -> Self {
        let nm = supply.len();
        let mut sent = due.to_vec();
        for l in &mut sent {
            let (s, b) = (usize::from(l.seller), usize::from(l.buyer));
            if s == b || s >= nm || b >= nm || closed(s, b) {
                l.quantity = Fixed::ZERO;
            }
            l.quantity = l.quantity.max(Fixed::ZERO);
        }
        let mut order: Vec<usize> = (0..sent.len()).collect();
        order.sort_by_key(|&i| (sent[i].seller, sent[i].good, i));
        let (mut parts, mut rest) = (Vec::new(), Vec::new());
        // The seller and the good of a lot do not change here: only what it sends does.
        for same in
            order.chunk_by(|&a, &b| (due[a].seller, due[a].good) == (due[b].seller, due[b].good))
        {
            let first = sent[same[0]];
            let Some(row) = supply.get(usize::from(first.seller)) else {
                continue;
            };
            let has = row[usize::from(first.good)].max(Fixed::ZERO);
            let asked: Vec<Fixed> = same.iter().map(|&i| sent[i].quantity).collect();
            if asked.iter().copied().sum::<Fixed>() <= has {
                continue;
            }
            parts.clear();
            parts.resize(asked.len(), Fixed::ZERO);
            split_exact_into(has, &asked, &mut parts, &mut rest);
            for (&i, &q) in same.iter().zip(&parts) {
                sent[i].quantity = q;
            }
        }
        let mut markets = vec![Vec::new(); nm];
        for l in sent.iter().filter(|l| l.quantity > Fixed::ZERO) {
            entry(&mut markets[usize::from(l.seller)], l.good).left += l.quantity;
            entry(&mut markets[usize::from(l.buyer)], l.good).came += l.quantity;
        }
        Self { sent, markets }
    }

    /// Of `good`, what left `market` and what came to it.
    pub fn at(&self, market: usize, good: usize) -> Contracted {
        (self.markets[market].iter())
            .find(|c| usize::from(c.good) == good)
            .copied()
            .unwrap_or_default()
    }

    /// Whether anything of `good` is delivered.
    pub fn moves(&self, good: usize) -> bool {
        self.lots(good).next().is_some()
    }

    /// The deliveries of `good`.
    pub fn lots(&self, good: usize) -> impl Iterator<Item = &Lot> {
        (self.sent.iter()).filter(move |l| usize::from(l.good) == good && l.quantity > Fixed::ZERO)
    }

    /// `supply` less what left.
    pub fn home(&self, supply: &[Vec<Fixed>]) -> Vec<Vec<Fixed>> {
        let mut home = supply.to_vec();
        for (row, contracted) in home.iter_mut().zip(&self.markets) {
            for c in contracted {
                row[usize::from(c.good)] -= c.left;
            }
        }
        home
    }
}

fn entry(row: &mut Vec<Contracted>, good: GoodIx) -> &mut Contracted {
    let i = row.partition_point(|c| c.good < good);
    if row.get(i).is_none_or(|c| c.good != good) {
        row.insert(
            i,
            Contracted {
                good,
                ..Default::default()
            },
        );
    }
    &mut row[i]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(x: i64) -> Fixed {
        Fixed::from_int(x)
    }

    fn lot(seller: u16, buyer: u16, q: i64) -> Lot {
        Lot {
            good: 0,
            seller,
            buyer,
            quantity: n(q),
        }
    }

    #[test]
    fn a_short_seller_shares_what_it_has_in_proportion_to_what_is_due() {
        let supply = vec![vec![n(9)], vec![n(0)], vec![n(0)]];
        let d = Deliveries::of(&[lot(0, 1, 12), lot(0, 2, 6)], &supply, |_, _| false);
        assert_eq!((d.sent[0].quantity, d.sent[1].quantity), (n(6), n(3)));
        assert_eq!(d.at(0, 0).left, n(9));
        assert_eq!((d.at(1, 0).came, d.at(2, 0).came), (n(6), n(3)));
        assert_eq!(d.home(&supply)[0][0], n(0));
    }

    #[test]
    fn what_leaves_is_what_comes_and_a_closed_pair_sends_nothing() {
        let supply = vec![vec![n(100)], vec![n(7)], vec![n(50)]];
        let due = [lot(0, 1, 30), lot(1, 0, 20), lot(2, 0, 10), lot(0, 0, 5)];
        let d = Deliveries::of(&due, &supply, |s, b| (s, b) == (2, 0));
        let sum =
            |f: fn(&Contracted) -> Fixed| -> Fixed { d.markets.iter().flatten().map(f).sum() };
        assert_eq!(sum(|c| c.left), sum(|c| c.came));
        assert_eq!(sum(|c| c.left), n(37));
        assert_eq!(d.sent[2].quantity, n(0));
        assert_eq!(d.sent[3].quantity, n(0));
    }
}
