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

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::{Date, Fixed};
use serde::{Deserialize, Serialize};

use super::catalogue::GoodIx;
use super::trade::split_exact_into;
use crate::treaty::SupplyPrice;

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

/// An intention in force: in free trade `buyer` leans toward `seller` for `good`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Lean {
    pub good: GoodIx,
    pub seller: u16,
    pub buyer: u16,
}

/// DESIGN VALUE: how many times more a buyer prefers a seller it intends to buy of.
pub(crate) fn lean_weight() -> Fixed {
    Fixed::from_ratio(11, 10)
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

/// A contract in force: a firm `Supply` clause and what came of it ([`crate::supply_deal`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyContract {
    pub agreement: u32,
    /// Its index in `Agreement::kept`.
    pub clause: u16,
    pub good: GoodIx,
    pub seller: u16,
    pub buyer: u16,
    /// A year.
    pub quantity: Fixed,
    pub price: SupplyPrice,
    /// The year in course: what it owes of its own, what the year before left it, what was sent.
    pub year: i32,
    pub owed: Fixed,
    pub late: Fixed,
    pub sent: Fixed,
    /// What the buyer paid the seller over the world price in the year in course; negative, what
    /// the seller paid.
    pub settled: Fixed,
    /// The same, for what was sent and is still to pay.
    pub owing: Fixed,
    /// The last payment could not be made: the harmed side does nothing until it is.
    pub unpaid: bool,
    /// The years before, oldest first.
    pub years: Vec<SupplyYear>,
    /// When it ended, in [`SupplyState::past`].
    pub ended: Option<Date>,
}

impl SupplyPrice {
    /// What the price asks of the buyer for each unit over the price `world`; negative, under it.
    pub fn over(&self, world: Fixed) -> Fixed {
        match *self {
            Self::Agreed { price } => price - world,
            Self::World { discount } => -(world * discount),
        }
    }
}

/// A year of a contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplyYear {
    pub year: i32,
    pub owed: Fixed,
    pub sent: Fixed,
    pub settled: Fixed,
}

impl SupplyContract {
    /// What the buyer owes for each unit sent while the world price is `world`.
    pub fn over(&self, world: Fixed) -> Fixed {
        self.price.over(world)
    }

    /// Closes the year in course and opens `year`, owing `owed`. What the year fell short of its own
    /// passes to the next one, once. Returns what is missing when the two years together sent less
    /// than `enough` of what they owed: the promise is broken, and the count starts again.
    pub fn next_year(&mut self, year: i32, owed: Fixed, enough: Fixed) -> Option<Fixed> {
        let short = (self.owed - (self.sent - self.late).max(Fixed::ZERO)).max(Fixed::ZERO);
        let before = (self.years.last().copied())
            .filter(|_| self.late > Fixed::ZERO)
            .unwrap_or_default();
        let (due, sent) = (before.owed + self.owed, before.sent + self.sent);
        let broken = self.late > Fixed::ZERO && sent < due * enough;
        self.years.push(SupplyYear {
            year: self.year,
            owed: self.owed,
            sent: self.sent,
            settled: self.settled,
        });
        self.year = year;
        self.owed = owed;
        self.late = if broken { Fixed::ZERO } else { short };
        (self.sent, self.settled) = (Fixed::ZERO, Fixed::ZERO);
        broken.then(|| due - sent)
    }
}

impl HashState for SupplyContract {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u32(self.agreement);
        for x in [self.clause, self.good, self.seller, self.buyer] {
            h.write_u16(x);
        }
        match self.price {
            SupplyPrice::Agreed { price } => {
                h.write_u8(0);
                price.hash_state(h);
            }
            SupplyPrice::World { discount } => {
                h.write_u8(1);
                discount.hash_state(h);
            }
        }
        h.write_i64(i64::from(self.year));
        for x in [
            self.quantity,
            self.owed,
            self.late,
            self.sent,
            self.settled,
            self.owing,
        ] {
            x.hash_state(h);
        }
        h.write_u8(u8::from(self.unpaid));
        h.write_len(self.years.len());
        for y in &self.years {
            h.write_i64(i64::from(y.year));
            for x in [y.owed, y.sent, y.settled] {
                x.hash_state(h);
            }
        }
        h.write_u8(u8::from(self.ended.is_some()));
        if let Some(d) = &self.ended {
            d.hash_state(h);
        }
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
    /// The contracts in force, in the order of `due` (`supply_deal` writes both).
    pub contracts: Vec<SupplyContract>,
    /// Those that ended, oldest first.
    pub past: Vec<SupplyContract>,
    /// The intentions in force, sorted, each once.
    pub leans: Vec<Lean>,
}

impl SupplyState {
    pub fn is_empty(&self) -> bool {
        self.due.is_empty()
            && self.sent.is_empty()
            && self.world_price.is_empty()
            && self.contracts.is_empty()
            && self.past.is_empty()
            && self.leans.is_empty()
    }

    /// The last known world price of `good`; its base price if it never had one.
    pub fn price_of(&self, good: GoodIx, base: Fixed) -> Fixed {
        (self.world_price.binary_search_by_key(&good, |x| x.0))
            .map_or(base, |i| self.world_price[i].1)
    }

    /// What breaking clause `clause` of `agreement` leaves undelivered: a year of it at the world
    /// price. Zero for a clause that is no contract in force.
    pub fn at_stake(&self, agreement: u32, clause: usize) -> Fixed {
        (self.contracts.iter())
            .find(|c| c.agreement == agreement && usize::from(c.clause) == clause)
            .map_or(Fixed::ZERO, |c| {
                c.quantity * self.price_of(c.good, Fixed::ZERO)
            })
    }

    /// Closes the week: what was sent, what the goods under contract are worth in the world and
    /// what each contract has to settle for it. A closed pair owes nothing for the week. A good
    /// that lost its last contract is forgotten.
    pub(crate) fn close_week(&mut self, sent: Option<&Sent>, markets: &[super::Market]) {
        self.sent = match sent {
            Some(s) => s.lots.iter().map(|l| l.quantity).collect(),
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
        let mut contracts = std::mem::take(&mut self.contracts);
        for (i, c) in contracts.iter_mut().enumerate() {
            let (Some(q), Some(due)) = (self.sent.get(i), self.due.get(i)) else {
                continue;
            };
            if sent.is_some_and(|s| !s.open[i]) {
                c.owed = (c.owed - due.quantity).max(Fixed::ZERO);
            }
            c.sent += *q;
            c.owing += *q * c.over(self.price_of(c.good, Fixed::ZERO));
        }
        self.contracts = contracts;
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
        self.contracts.hash_state(h);
        self.past.hash_state(h);
        h.write_len(self.leans.len());
        for l in &self.leans {
            for x in [l.good, l.seller, l.buyer] {
                h.write_u16(x);
            }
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
        worth += q * i128::from(m.clearing_price(good).raw());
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

    /// What the market's trade in `good` moved at its clearing price: what its buyers paid for what
    /// came, less what its sellers were paid for what left (`arrival::surplus` has the rest).
    pub fn trade_balance(&self, good: usize) -> Fixed {
        let (x, p) = (self.crossing(good), self.clearing_price(good));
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

/// What the contracts sent in a week, in the order of the lots due.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    /// Less than was due where the seller has not enough.
    pub lots: Vec<Lot>,
    /// Whether the pair of each was open.
    pub open: Vec<bool>,
}

/// The week's deliveries: each lot as it leaves, and what they take from and bring to each market.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deliveries {
    pub sent: Sent,
    /// By market, sorted by good.
    pub markets: Vec<Vec<Contracted>>,
}

impl Deliveries {
    /// What `due` sends out of `supply` (by market and good). The contracts of one seller for one
    /// good share what it has in proportion to what they are due. A closed pair sends nothing.
    pub fn of(due: &[Lot], supply: &[Vec<Fixed>], closed: impl Fn(usize, usize) -> bool) -> Self {
        let nm = supply.len();
        let mut sent = due.to_vec();
        let mut open = vec![true; due.len()];
        for (l, open) in sent.iter_mut().zip(&mut open) {
            let (s, b) = (usize::from(l.seller), usize::from(l.buyer));
            if s == b || s >= nm || b >= nm || closed(s, b) {
                *open = false;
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
        Self {
            sent: Sent { lots: sent, open },
            markets,
        }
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
        (self.sent.lots.iter())
            .filter(move |l| usize::from(l.good) == good && l.quantity > Fixed::ZERO)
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
        assert_eq!(
            (d.sent.lots[0].quantity, d.sent.lots[1].quantity),
            (n(6), n(3))
        );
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
        assert_eq!(d.sent.lots[2].quantity, n(0));
        assert_eq!(d.sent.lots[3].quantity, n(0));
        assert_eq!(d.sent.open, [true, true, false, false]);
    }

    fn contract() -> SupplyContract {
        SupplyContract {
            agreement: 0,
            clause: 0,
            good: 0,
            seller: 0,
            buyer: 1,
            quantity: n(100),
            price: SupplyPrice::Agreed { price: n(3) },
            year: 1925,
            owed: n(100),
            late: n(0),
            sent: n(0),
            settled: n(0),
            owing: n(0),
            unpaid: false,
            years: Vec::new(),
            ended: None,
        }
    }

    #[test]
    fn a_short_year_is_made_up_in_the_next_and_two_break_the_promise() {
        let enough = Fixed::from_ratio(9, 10);
        let mut c = contract();
        c.sent = n(60);
        assert_eq!(c.next_year(1926, n(100), enough), None);
        assert_eq!((c.late, c.sent), (n(40), n(0)));
        // Made up: nothing is left behind.
        let mut kept = c.clone();
        kept.sent = n(140);
        assert_eq!(kept.next_year(1927, n(100), enough), None);
        assert_eq!(kept.late, n(0));
        // The second year fell short too: of 200, 130 came.
        c.sent = n(70);
        assert_eq!(c.next_year(1927, n(100), enough), Some(n(70)));
        assert_eq!(c.late, n(0));
        assert_eq!(c.years.len(), 2);
        // What the first year lacked is forgiven after the second: only its own shortage passes on.
        let mut d = contract();
        d.sent = n(80);
        d.next_year(1926, n(100), enough);
        d.sent = n(105);
        assert_eq!(d.next_year(1927, n(100), enough), None);
        assert_eq!(d.late, n(15));
    }

    #[test]
    fn the_price_agreed_covers_who_buys_from_a_rise_and_who_sells_from_a_fall() {
        let mut c = contract();
        assert_eq!((c.over(n(2)), c.over(n(5))), (n(1), n(-2)));
        c.price = SupplyPrice::World {
            discount: Fixed::from_ratio(1, 10),
        };
        assert_eq!(c.over(n(5)), Fixed::from_ratio(-1, 2));
    }
}
