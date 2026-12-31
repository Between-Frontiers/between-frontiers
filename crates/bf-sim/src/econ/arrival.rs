//! The price of arrival (`Switches::arrival_price`, docs/trade.pt-BR.md, "O preço de chegada"):
//! the tariff and the exchange rate enter the price of the goods that cross the border. One good
//! has three prices in a market:
//!
//! - the **clearing** price, moved by supply and demand (`week::PRICES`), the one of the price
//!   index, of the exchange rate's parity and of the comparison between sellers;
//! - the price **paid** (`Market::price`), the clearing one plus the part that reaches the buyers
//!   of what the imports cost over it (the duty, and what the exchange rate adds): all of it
//!   where the country needs the imports, over some months, their share alone where it does not
//!   ([`Line::reach`]);
//! - the price **received** ([`Market::seller_price`]), the clearing one plus what the buyers paid
//!   over it for the goods made at home, and the premium of the exported share.
//!
//! Between countries nothing changes: a pair still settles at base prices. Inside a market, good
//! by good, what the buyers pay over the clearing price is the duty and what the home makers get
//! over it. What the exchange rate adds to one side of the border comes from the other or from
//! the fund, never beyond what the fund holds.

use std::borrow::Cow;

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::catalogue::Catalogue;
use super::customs::Charge;
use super::money::INDEX_BASE;
use super::state::Market;

/// Bounds of a surcharge or premium, thousandths: nobody is paid to buy, and a price at the floor
/// under a high duty does not run away.
const LEAST: i64 = -900;
const MOST: i64 = 9_000;
/// The gap, in thousandths, at which a tariff handed back to the rule is felt as the rule's.
const FELT: i64 = 5;
/// The whole of a country's purchases, in the measure of the imports it needs (`needed`).
const UNIT: i64 = 1_000_000;

/// What parts the prices of a market's goods this week, by good, in thousandths of the clearing
/// price. Empty where the three prices are the same.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wedge {
    /// Paid over clearing.
    pub paid: Vec<i32>,
    /// Received over clearing.
    pub got: Vec<i32>,
    /// What crossed the border, by good: what a screen tells the two prices by ([`quote`]). No
    /// rule reads it.
    #[serde(default)]
    pub crossed: Vec<Cross>,
}

/// One good of a market at its border in a week.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cross {
    /// Quantities, the exchange of varieties included.
    pub imported: Fixed,
    pub exported: Fixed,
    /// Money: the duty, what the exchange rate added to the imports and to the exports.
    pub duty: Fixed,
    pub dearer: Fixed,
    pub premium: Fixed,
    /// The imports the country needs, averaged, as the week's prices read them (`UNIT`).
    pub needed: i32,
}

impl Wedge {
    pub fn is_empty(&self) -> bool {
        self.paid.is_empty()
    }

    fn at(list: &[i32], g: usize) -> i64 {
        list.get(g).map_or(0, |v| i64::from(*v))
    }
}

/// `GameWorld::exchange.arrival`; empty with the switch off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrivalState {
    /// By market, last week's wedges (`Market::arrival` is the copy the rules read).
    pub wedges: Vec<Wedge>,
    /// By market, the tariff its buyers have got used to on each good its government fixed, or
    /// handed back a short while ago: `(good, thousandths)`, ordered by good. It follows the
    /// tariff at the pace of the preferences (`trade::step`).
    pub felt: Vec<Vec<(u16, u16)>>,
    /// By market and good, the imports the country needs over what it buys, averaged over
    /// `CustomsDef::needed_weeks` (`UNIT`; below zero, it sells more abroad).
    #[serde(default)]
    pub needed: Vec<Vec<i32>>,
}

impl ArrivalState {
    pub fn is_empty(&self) -> bool {
        self.wedges.iter().all(Wedge::is_empty) && self.felt.iter().all(Vec::is_empty)
    }

    /// Copies the saved wedges to the markets (after loading a world).
    pub fn sync(&self, markets: &mut [Market]) {
        for (mi, m) in markets.iter_mut().enumerate() {
            m.arrival = self.wedges.get(mi).cloned().unwrap_or_default();
        }
    }

    /// Keeps the markets' wedges of the week and the imports they need; nothing where every price
    /// is one.
    pub fn keep(&mut self, markets: &[Market], needed: Vec<Vec<i32>>) {
        self.wedges.clear();
        self.needed.clear();
        if markets.iter().any(|m| !m.arrival.is_empty()) {
            self.wedges
                .extend(markets.iter().map(|m| m.arrival.clone()));
            self.needed = needed;
        }
    }
}

impl HashState for ArrivalState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.wedges.len());
        for w in &self.wedges {
            for list in [&w.paid, &w.got] {
                h.write_len(list.len());
                list.iter().for_each(|v| h.write_i64(i64::from(*v)));
            }
            h.write_len(w.crossed.len());
            for c in &w.crossed {
                for v in [c.imported, c.exported, c.duty, c.dearer, c.premium] {
                    v.hash_state(h);
                }
                h.write_i64(i64::from(c.needed));
            }
        }
        h.write_len(self.needed.len());
        for list in &self.needed {
            h.write_len(list.len());
            list.iter().for_each(|v| h.write_i64(i64::from(*v)));
        }
        h.write_len(self.felt.len());
        for list in &self.felt {
            h.write_len(list.len());
            for &(g, t) in list {
                h.write_u16(g);
                h.write_u16(t);
            }
        }
    }
}

impl Market {
    /// The price of supply and demand, before the tariff and the exchange rate.
    pub fn clearing_price(&self, g: usize) -> Fixed {
        match Wedge::at(&self.arrival.paid, g) {
            0 => self.price[g],
            a => self.price[g].mul_ratio(1000, 1000 + a),
        }
    }

    /// What buyers pay for good `g` when it clears at `clearing`.
    pub fn paid_at(&self, g: usize, clearing: Fixed) -> Fixed {
        match Wedge::at(&self.arrival.paid, g) {
            0 => clearing,
            a => clearing.mul_ratio(1000 + a, 1000),
        }
    }

    /// What the sellers of the market get for good `g`.
    pub fn seller_price(&self, g: usize) -> Fixed {
        let p = self.clearing_price(g);
        match Wedge::at(&self.arrival.got, g) {
            0 => p,
            e => p.mul_ratio(1000 + e, 1000),
        }
    }

    /// What a plant of the market plans with, without the prices of its own state.
    pub fn plan_prices(&self) -> PlanPrices<'_> {
        PlanPrices::new(
            &self.price,
            (!self.arrival.is_empty()).then(|| {
                (0..self.price.len())
                    .map(|g| self.seller_price(g))
                    .collect()
            }),
        )
    }

    /// The price level a family lives with: the index of the clearing prices, times what the
    /// goods traded cost their buyers over it.
    pub fn living_level(&self) -> Fixed {
        let level = self.money.price_level;
        if self.arrival.is_empty() {
            return level;
        }
        let (mut paid, mut clearing) = (Fixed::ZERO, Fixed::ZERO);
        for g in 0..self.price.len() {
            let q = self.supply[g].min(self.demand[g]);
            paid += q * self.price[g];
            clearing += q * self.clearing_price(g);
        }
        if clearing.is_positive() {
            level.mul_div(paid, clearing)
        } else {
            level
        }
    }

    /// One price for each good again, the clearing one.
    pub fn drop_wedge(&mut self) {
        for g in 0..self.price.len() {
            self.price[g] = self.clearing_price(g);
        }
        self.arrival = Wedge::default();
    }
}

/// The prices a plant plans with: what it pays for its inputs and what it gets for what it makes.
/// A type of its own, so that no plan is made with the price the buyers pay on both sides.
#[derive(Clone, Debug)]
pub struct PlanPrices<'a> {
    paid: &'a [Fixed],
    /// `None` where the seller gets the price paid.
    got: Option<Cow<'a, [Fixed]>>,
}

impl<'a> PlanPrices<'a> {
    fn new(paid: &'a [Fixed], got: Option<Vec<Fixed>>) -> Self {
        Self {
            paid,
            got: got.map(Cow::Owned),
        }
    }

    /// From what a state sees (`local::View`): `got` empty where it is the price paid.
    pub(super) fn of_view(paid: &'a [Fixed], got: &'a [Fixed]) -> Self {
        Self {
            paid,
            got: (!got.is_empty()).then_some(Cow::Borrowed(got)),
        }
    }

    /// Prices of a table, the same for who buys and who sells: base prices, tests.
    pub fn of_table(price: &'a [Fixed]) -> Self {
        Self {
            paid: price,
            got: None,
        }
    }

    /// What good `g` costs as an input; zero for a good the table has not.
    pub fn paid(&self, g: usize) -> Fixed {
        self.paid.get(g).copied().unwrap_or(Fixed::ZERO)
    }

    /// What good `g` earns as an output.
    pub fn got(&self, g: usize) -> Fixed {
        match &self.got {
            Some(got) => got.get(g).copied().unwrap_or(Fixed::ZERO),
            None => self.paid(g),
        }
    }
}

/// What crossed the borders of one good this week, by market.
pub struct Crossed {
    pub good: usize,
    /// Quantities, gross trade's exchange of varieties included.
    pub imported: Vec<Fixed>,
    pub exported: Vec<Fixed>,
    /// The duty the good's buyers owe.
    pub duty: Vec<Fixed>,
}

impl Crossed {
    /// From the pairs' values of the good at base prices (`seller × markets + buyer`).
    pub fn of(good: usize, base: Fixed, value: &[(usize, Fixed)], duty: Vec<Fixed>) -> Self {
        let n = duty.len();
        let (mut imported, mut exported) = (vec![Fixed::ZERO; n], vec![Fixed::ZERO; n]);
        for &(pair, v) in value {
            exported[pair / n] += v;
            imported[pair % n] += v;
        }
        if base.is_positive() {
            for v in imported.iter_mut().chain(&mut exported) {
                *v /= base;
            }
        }
        Self {
            good,
            imported,
            exported,
            duty,
        }
    }
}

/// DIAG: the averages stand still.
pub static FROZEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `money` over `whole`, in thousandths, held within the bounds of a wedge.
fn thousandths(money: i128, whole: i128) -> i32 {
    if whole <= 0 {
        return 0;
    }
    let half = if money < 0 { -whole / 2 } else { whole / 2 };
    let v = (money * 1000 + half) / whole;
    v.clamp(i128::from(LEAST), i128::from(MOST)) as i32
}

/// One good of a market in a week, everything at the clearing price, raw units.
#[derive(Clone, Copy, Debug)]
struct Line {
    bought: i128,
    sold: i128,
    /// Of what was bought, what came from abroad; of what was sold, what went there.
    imported: i128,
    exported: i128,
}

impl Line {
    fn of(m: &Market, g: usize, p: Fixed, imported: Fixed, exported: Fixed) -> Self {
        let (bought, sold) = home_trade(m, g);
        let raw = |v: Fixed| i128::from((v * p).raw());
        Self {
            bought: raw(bought),
            sold: raw(sold),
            imported: raw(imported.min(bought)),
            exported: raw(exported.min(sold)),
        }
    }

    /// The imports the country needs this week (what comes in over what goes out), over what it
    /// buys (`UNIT`); `None` in a week without purchases.
    fn needs(&self) -> Option<i64> {
        let unit = i128::from(UNIT);
        (self.bought > 0).then(|| {
            let v = (self.imported - self.exported) * unit / self.bought;
            v.clamp(-unit, unit) as i64
        })
    }

    /// The purchases whose price carries what the imports cost over the clearing price. All of
    /// them once the imports the country needs (`needed`, the average) are `full` thousandths of
    /// what it buys; below that, in proportion; never less than the imports
    /// themselves, whose cost somebody pays. The makers at home sell the rest of them, so none
    /// gets more over the clearing price than an import costs over it.
    fn reach(&self, needed: i32, full: i64) -> i128 {
        let needed = i128::from(needed.max(0));
        let whole = self.bought * needed * 1000 / (i128::from(UNIT) * i128::from(full.max(1)));
        let whole = whole.min(self.bought);
        let home = (self.sold - self.exported).max(0);
        self.imported + (whole - self.imported).clamp(0, home)
    }

    /// What the buyers pay and what the makers at home get over the clearing price when the
    /// imports cost `added` over it: the difference is `added`.
    fn split(&self, added: i128, needed: i32, full: i64) -> (i128, i128) {
        if self.imported <= 0 {
            return (added, 0);
        }
        let home = added * (self.reach(needed, full) - self.imported) / self.imported;
        (added + home, home)
    }
}

/// `CustomsDef::full_pass` in thousandths.
fn full_pass(cat: &Catalogue) -> i64 {
    Fixed::from_f64_lossy(f64::from(cat.trade.customs.full_pass) * 1000.0).to_int_floor()
}

/// A week of the average of the imports a country needs: `1 / weeks` of the way to the week's, at
/// once with no history (`last` `None`). A week without purchases says nothing.
fn follow(last: Option<i32>, week: Option<i64>, weeks: i64) -> i32 {
    let Some(week) = week else {
        return last.unwrap_or(0);
    };
    let Some(last) = last.map(i64::from) else {
        return week as i32;
    };
    (last + (week - last) / weeks.max(1)) as i32
}

/// The prices of one good in a market, for a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub clearing: Fixed,
    pub paid: Fixed,
    pub got: Fixed,
    /// The duty over the value of the imports at base prices, thousandths, and its money.
    pub tariff: i64,
    pub duty: Fixed,
    /// Of what the country bought, what came from abroad, thousandths.
    pub imported: i64,
}

/// The prices of good `g` in market `m` with its tariff moved by `change` (a ratio; zero, the
/// week's own), on the quantities of the week: the effect at once, before anyone makes or buys
/// more or less. `None` where the week left no record (the switch off, a good that does not
/// cross borders, or a market with one price for everything).
pub fn quote(cat: &Catalogue, m: &Market, g: usize, change: Fixed) -> Option<Quote> {
    let c = m.arrival.crossed.get(g)?;
    let good = &cat.goods[g];
    if good.local || good.split || !good.tradable {
        return None;
    }
    let clearing = m.clearing_price(g);
    let line = Line::of(m, g, clearing, c.imported, c.exported);
    let value = c.imported * good.base_price;
    let duty = (c.duty + value * change).max(Fixed::ZERO);
    let added = i128::from((duty + c.dearer).raw());
    let (paid, home) = line.split(added, c.needed, full_pass(cat));
    let over = |money: i128, whole: i128| {
        let w = i64::from(thousandths(money, whole));
        clearing.mul_ratio(1000 + w, 1000)
    };
    Some(Quote {
        clearing,
        paid: over(paid, line.bought),
        got: over(home + i128::from(c.premium.raw()), line.sold),
        tariff: i64::from(thousandths(i128::from(duty.raw()), i128::from(value.raw()))),
        duty,
        imported: i64::from(thousandths(line.imported, line.bought)),
    })
}

/// Sets the week's wedges of market `m`, whose `price` is the clearing one, and what its buyers
/// pay. `real`: the real exchange rate trade follows, 100 at parity, above it a cheap currency.
///
/// What an import costs over the clearing price is its duty and what the exchange rate adds to it;
/// the buyers and the makers at home share it by [`Line::split`].
///
/// A cheap currency makes the buyers of the imported share pay more and the sellers of the
/// exported share get more, a dear one the other way. The side that gives covers the side that
/// gets; what lacks comes from the fund, and past the fund's balance the side that gets shrinks.
/// Wedges are whole thousandths, rounded to the nearest so that no side gains week after week: the
/// fund may give or keep up to half a thousandth of what the good's buyers and sellers traded.
///
/// `needed`: the market's averages of the imports it needs by good (empty with no history), moved
/// by the week. Prices of a week's own imports would chase them: a dearer import is bought less,
/// is needed less and gets cheaper, week after week.
pub fn part(
    cat: &Catalogue,
    m: &mut Market,
    mi: usize,
    crossed: &[Crossed],
    real: Fixed,
    needed: &mut Vec<i32>,
) {
    let mut lines = Vec::with_capacity(crossed.len());
    let (mut imports, mut exports) = (0i128, 0i128);
    for c in crossed {
        let g = c.good;
        let good = &cat.goods[g];
        if good.local || good.split {
            continue;
        }
        let line = Line::of(m, g, m.price[g], c.imported[mi], c.exported[mi]);
        imports += line.imported;
        exports += line.exported;
        lines.push((c, line));
    }
    let fresh = needed.is_empty();
    let mut week = vec![None; m.price.len()];
    for (g, week) in week.iter_mut().enumerate() {
        // A good that crossed no border is needed from nowhere.
        *week = home_trade(m, g).0.is_positive().then_some(0);
    }
    for (c, line) in &lines {
        week[c.good] = line.needs();
    }
    if FROZEN.load(std::sync::atomic::Ordering::Relaxed) {
        week.fill(None);
    }
    needed.resize(m.price.len(), 0);
    let weeks = i64::from(cat.trade.customs.needed_weeks);
    for (n, week) in needed.iter_mut().zip(week) {
        *n = follow((!fresh).then_some(*n), week, weeks);
    }
    // Money of each side at the gap to parity, raw units.
    let parity = i128::from(INDEX_BASE.raw());
    let gap = i128::from(real.raw()) - parity;
    let moved = |v: i128| v * gap / parity;
    let (gives, gets) = if gap > 0 {
        (imports, exports)
    } else {
        (exports, imports)
    };
    let (gives, gets) = (moved(gives).abs(), moved(gets).abs());
    let room = gives + i128::from(m.pool.raw().max(0));
    // The part of its due the side that gets is paid.
    let paid = |v: i128, side_gets: bool| {
        let due = moved(v);
        if side_gets && gets > room {
            due * room / gets
        } else {
            due
        }
    };
    let n = m.price.len();
    let mut w = Wedge {
        paid: vec![0; n],
        got: vec![0; n],
        crossed: vec![Cross::default(); n],
    };
    let full = full_pass(cat);
    for (c, l) in &lines {
        let duty = i128::from(c.duty[mi].raw());
        let (dearer, premium) = (paid(l.imported, gap < 0), paid(l.exported, gap > 0));
        let (buyers, home) = l.split(duty + dearer, needed[c.good], full);
        w.paid[c.good] = thousandths(buyers, l.bought);
        w.got[c.good] = thousandths(home + premium, l.sold);
        w.crossed[c.good] = Cross {
            imported: c.imported[mi],
            exported: c.exported[mi],
            duty: c.duty[mi],
            dearer: Fixed::from_raw(dearer as i64),
            premium: Fixed::from_raw(premium as i64),
            needed: needed[c.good],
        };
    }
    if w.paid.iter().chain(&w.got).all(|v| *v == 0) {
        return;
    }
    m.arrival = w;
    for (c, _) in &lines {
        m.price[c.good] = m.paid_at(c.good, m.price[c.good]);
    }
}

/// Of good `g`, what the buyers of the market bought and what its sellers sold, exports among the
/// sales and out of the purchases.
fn home_trade(m: &Market, g: usize) -> (Fixed, Fixed) {
    let n = m.net_import[g];
    (
        (m.demand[g] + n.min(Fixed::ZERO)).max(Fixed::ZERO) * m.buy_ratio[g],
        (m.supply[g] - n.max(Fixed::ZERO)).max(Fixed::ZERO) * m.sell_ratio[g],
    )
}

/// What the buyers of good `g` paid over its clearing price, less what its sellers got over it:
/// money that reached nobody yet and goes to the market's fund, which pays the duty out of it.
pub fn surplus(m: &Market, g: usize) -> Fixed {
    let paid = Wedge::at(&m.arrival.paid, g) != 0;
    let got = Wedge::at(&m.arrival.got, g) != 0;
    if !paid && !got {
        return Fixed::ZERO;
    }
    let p = m.clearing_price(g);
    let (bought, sold) = home_trade(m, g);
    bought * (m.price[g] - p) - sold * (m.seller_price(g) - p)
}

/// A month of habit: the tariff felt on each good moves `step` of the way to the one charged
/// (`rule[mi]`, or the government's), at once with no history (`fresh`).
pub fn feel(felt: &mut Vec<Vec<(u16, u16)>>, charge: &Charge<'_>, step: Fixed, fresh: bool) {
    felt.resize(charge.rule.len(), Vec::new());
    for (mi, (list, rule)) in felt.iter_mut().zip(&charge.rule).enumerate() {
        let fixed = charge.tables.table(mi).map_or(&[][..], |t| &t.goods);
        if list.is_empty() && fixed.is_empty() {
            continue;
        }
        let rule = (*rule * 1000).to_int_floor().clamp(0, i64::from(u16::MAX));
        for &(g, _) in fixed {
            if let Err(i) = list.binary_search_by_key(&g, |x| x.0) {
                list.insert(i, (g, rule as u16));
            }
        }
        list.retain_mut(|(g, t)| {
            let set = (fixed.binary_search_by_key(g, |x| x.0).ok()).map(|i| i64::from(fixed[i].1));
            let gap = set.unwrap_or(rule) - i64::from(*t);
            let moved = match (Fixed::from_int(gap) * step).to_int_floor() {
                _ if fresh => gap,
                // A gap too small for a step closes.
                0 => gap,
                v => v,
            };
            *t = (i64::from(*t) + moved).clamp(0, i64::from(u16::MAX)) as u16;
            set.is_some() || (rule - i64::from(*t)).abs() >= FELT
        });
    }
}

/// How much more or less a buyer leans toward each foreign seller for the goods whose tariff its
/// government fixed: `((1 + rule) / (1 + felt))^σ`, over the preference of the good's group, which
/// stays on the rule's tariff.
#[derive(Default)]
pub struct Leanings(Vec<((usize, usize), Vec<Fixed>)>);

impl Leanings {
    pub fn of(cat: &Catalogue, felt: &[Vec<(u16, u16)>], charge: &Charge<'_>) -> Self {
        let n = charge.rule.len();
        let mut all = Vec::new();
        for (b, list) in felt.iter().enumerate().take(n) {
            let points = charge.tables.table(b);
            let rule = charge.rule[b];
            for &(g, t) in list {
                let t = Fixed::from_ratio(i64::from(t), 1000);
                let by_seller = (0..n)
                    .map(|s| {
                        // No tariff at home.
                        if s == b {
                            return Fixed::ONE;
                        }
                        let more = points.map_or(Fixed::ZERO, |p| p.partner(s));
                        let charged =
                            |own: Fixed| charge.pairs.apply(s, b, (own + more).max(Fixed::ZERO));
                        let one = (Fixed::ONE + charged(rule)) / (Fixed::ONE + charged(t));
                        (0..cat.trade.sigma).fold(Fixed::ONE, |x, _| x * one)
                    })
                    .collect();
                all.push(((usize::from(g), b), by_seller));
            }
        }
        all.sort_by_key(|x| x.0);
        Self(all)
    }

    /// The factors of buyer `b` for good `g`, by seller; `None` on the rule.
    pub fn get(&self, g: usize, b: usize) -> Option<&[Fixed]> {
        let i = self.0.binary_search_by_key(&(g, b), |x| x.0).ok()?;
        Some(&self.0[i].1)
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalogue::Good;
    use super::super::customs::TariffState;
    use super::super::trade::PairRules;
    use super::*;

    fn cat() -> Catalogue {
        Catalogue {
            goods: vec![Good {
                key: "coal".into(),
                category: "mineral".into(),
                base_price: Fixed::from_int(100),
                available_from: 1925,
                tradable: true,
                local: false,
                split: false,
                national_with: None,
                stock: None,
            }],
            ..Catalogue::default()
        }
    }

    /// Buys `demand`, makes `made`, trades the difference; everything sells.
    fn market(made: i64, demand: i64, pool: i64) -> Market {
        let mut m = Market::empty(1);
        let net = demand - made;
        m.net_import[0] = Fixed::from_int(net);
        m.supply[0] = Fixed::from_int(made + net.max(0));
        m.demand[0] = Fixed::from_int(demand - net.min(0));
        m.buy_ratio[0] = Fixed::ONE;
        m.sell_ratio[0] = Fixed::ONE;
        m.price[0] = Fixed::from_int(100);
        m.pool = Fixed::from_int(pool);
        m
    }

    fn crossed(imported: i64, exported: i64, duty: i64) -> [Crossed; 1] {
        [Crossed {
            good: 0,
            imported: vec![Fixed::from_int(imported)],
            exported: vec![Fixed::from_int(exported)],
            duty: vec![Fixed::from_int(duty)],
        }]
    }

    /// The week's own imports, with no average.
    fn own(line: &Line) -> i32 {
        line.needs().unwrap_or(0) as i32
    }

    #[test]
    fn at_parity_without_a_tariff_there_is_one_price() {
        let mut m = market(600, 1000, 0);
        part(
            &cat(),
            &mut m,
            0,
            &crossed(400, 0, 0),
            INDEX_BASE,
            &mut vec![],
        );
        assert!(m.arrival.is_empty());
        assert_eq!(m.price[0], Fixed::from_int(100));
        assert_eq!(m.seller_price(0), m.price[0]);
        assert_eq!(surplus(&m, 0), Fixed::ZERO);
    }

    #[test]
    fn a_tariff_the_country_needs_the_imports_under_reaches_both_prices() {
        // 1000 bought, 400 of them abroad with a tariff of 25 %: 10,000 of duty on 100,000.
        let mut m = market(600, 1000, 0);
        part(
            &cat(),
            &mut m,
            0,
            &crossed(400, 0, 10_000),
            INDEX_BASE,
            &mut vec![],
        );
        assert_eq!(m.price[0], Fixed::from_int(125));
        assert_eq!(m.clearing_price(0), Fixed::from_int(100));
        assert_eq!(m.seller_price(0), Fixed::from_int(125));
        assert_eq!(surplus(&m, 0), Fixed::from_int(10_000));
        // The same prices for a screen, and those of twice the tariff.
        let now = quote(&cat(), &m, 0, Fixed::ZERO).unwrap();
        assert_eq!((now.paid, now.got), (m.price[0], m.seller_price(0)));
        assert_eq!((now.tariff, now.imported), (250, 400));
        let twice = quote(&cat(), &m, 0, Fixed::from_ratio(1, 4)).unwrap();
        assert_eq!(twice.paid, Fixed::from_int(150));
        assert_eq!(twice.duty, Fixed::from_int(20_000));
    }

    #[test]
    fn a_country_that_sells_more_abroad_than_it_buys_protects_nobody() {
        // 1000 made, 600 bought at home, 100 of them foreign varieties at 25 %.
        let mut m = market(1000, 600, 0);
        part(
            &cat(),
            &mut m,
            0,
            &crossed(100, 500, 2_500),
            INDEX_BASE,
            &mut vec![],
        );
        assert_eq!(m.seller_price(0), Fixed::from_int(100));
        assert!((m.price[0] - Fixed::from_ratio(10_420, 100)).abs() < Fixed::from_ratio(1, 10));
    }

    /// T1, T2 and T2b of the design: the account closes for every share, the prices move without
    /// a step, and the makers at home never get more than an import costs.
    #[test]
    fn the_two_prices_climb_without_a_step() {
        // In raw units: a million bought, an import that costs its price again (`a` = 1).
        let (b, full) = (1_000_000i128, 200);
        for s in (0..=100).chain([95, 99]) {
            let m = b * s / 100;
            let n = b - m;
            let mut last: Option<(f64, f64)> = None;
            for needed in 0..=s.min(40) {
                let x = m - b * needed / 100;
                let line = Line {
                    bought: b,
                    sold: n + x,
                    imported: m,
                    exported: x,
                };
                let (buyers, home) = line.split(m, own(&line), full);
                assert_eq!(buyers - home, m, "s {s}, needed {needed}");
                assert!((0..=n).contains(&home), "s {s}, needed {needed}: {home}");
                let paid = buyers as f64 / b as f64;
                let got = if n > 0 { home as f64 / n as f64 } else { 0.0 };
                let share = (s as f64 / 100.0).max((needed as f64 / 20.0).min(1.0));
                if s > 0 {
                    assert!(
                        (paid - share).abs() < 1e-5,
                        "s {s}, needed {needed}: {paid}"
                    );
                }
                if let Some((p, g)) = last {
                    let most = (0.05 / (1.0 - s as f64 / 100.0)).min(1.0);
                    assert!((paid - p).abs() <= 0.05 + 1e-5, "s {s}, needed {needed}");
                    assert!((got - g).abs() <= most + 1e-3, "s {s}, needed {needed}");
                }
                last = Some((paid, got));
                // A dear currency: the same the other way.
                let (buyers, home) = line.split(-m, own(&line), full);
                assert_eq!(buyers - home, -m);
                assert!((-n..=0).contains(&home));
            }
        }
    }

    /// T1 and T2b with an average far from the week: the account closes, and the makers at home
    /// get between nothing and what an import costs over the clearing price.
    #[test]
    fn an_average_far_from_the_week_closes_the_account() {
        let (b, full) = (1_000_000i128, 200);
        for s in [0, 1, 10, 50, 95, 100] {
            for exported in [0, b / 10, 2 * b] {
                let m = b * s / 100;
                let n = b - m;
                let line = Line {
                    bought: b,
                    sold: n + exported,
                    imported: m,
                    exported,
                };
                for needed in [-1_000_000, 0, 1, 50_000, 199_999, 200_000, 1_000_000] {
                    // What the imports cost over the clearing price: half of it, a dear currency.
                    for added in [m / 2, -m / 2] {
                        let (buyers, home) = line.split(added, needed, full);
                        assert_eq!(buyers - home, added);
                        assert!(home * added >= 0, "s {s}, needed {needed}: {home}");
                        assert!(home.abs() * m <= n * added.abs(), "s {s}, needed {needed}");
                    }
                }
            }
        }
        // Nothing bought: nothing reaches anyone.
        let none = Line {
            bought: 0,
            sold: b,
            imported: 0,
            exported: b,
        };
        assert_eq!(none.needs(), None);
        assert_eq!(none.split(0, 500_000, full), (0, 0));
    }

    /// The market's price follows the average; what the treasury collects is the week's.
    #[test]
    fn a_week_of_twice_the_imports_moves_the_price_little() {
        let mut cat = cat();
        cat.trade.customs.needed_weeks = 26;
        let mut needed = vec![];
        let mut week = |imported: i64| {
            // The duty is a quarter of the imports, 1000 bought.
            let mut m = market(1000 - imported, 1000, 0);
            let c = crossed(imported, 0, imported * 25);
            part(&cat, &mut m, 0, &c, INDEX_BASE, &mut needed);
            // Half a thousandth of what was bought and sold.
            let gap = surplus(&m, 0) - Fixed::from_int(imported * 25);
            assert!(gap.abs() <= Fixed::from_int(100), "{gap}");
            (m.price[0].to_f64_lossy(), needed[0])
        };
        // Half of the 20 % that carry it whole: half of the quarter.
        let (first, n) = week(100);
        assert_eq!(n, 100_000);
        assert!((first - 112.5).abs() < 0.11, "{first}");
        let (twice, n) = week(200);
        assert_eq!(n, 103_846);
        assert!((twice - 113.0).abs() < 0.11, "{twice}");
        // No imports: one price, and the average goes on down.
        let (none, n) = week(0);
        assert_eq!((none, n), (100.0, 99_852));
        for _ in 0..400 {
            week(200);
        }
        assert!((week(200).0 - 125.0).abs() < 0.11);
    }

    #[test]
    fn a_week_without_purchases_keeps_the_average() {
        assert_eq!(follow(Some(70_000), None, 26), 70_000);
        assert_eq!(follow(None, None, 26), 0);
        assert_eq!(follow(None, Some(90_000), 26), 90_000);
        assert_eq!(follow(Some(70_000), Some(90_000), 1), 90_000);
    }

    #[test]
    fn a_cheap_currency_makes_imports_dear_and_exports_pay() {
        let cheap = Fixed::from_int(120);
        let mut buyer = market(600, 1000, 0);
        part(
            &cat(),
            &mut buyer,
            0,
            &crossed(400, 0, 0),
            cheap,
            &mut vec![],
        );
        assert_eq!(buyer.price[0], Fixed::from_int(120));
        assert_eq!(buyer.seller_price(0), Fixed::from_int(120));
        assert_eq!(surplus(&buyer, 0), Fixed::from_int(8_000));
        // The premium of 400 exported × 20 % is the fund's to pay, spread over 1000 sold.
        let mut seller = market(1000, 600, 50_000);
        part(
            &cat(),
            &mut seller,
            0,
            &crossed(0, 400, 0),
            cheap,
            &mut vec![],
        );
        assert_eq!(seller.price[0], Fixed::from_int(100));
        assert_eq!(seller.seller_price(0), Fixed::from_int(108));
        assert_eq!(surplus(&seller, 0), Fixed::from_int(-8_000));
    }

    #[test]
    fn the_fund_never_pays_what_it_has_not() {
        let (cheap, dear) = (Fixed::from_int(120), Fixed::from_int(80));
        for pool in [-5_000, 0, 3_000] {
            // Exporters with a cheap currency, importers with a dear one: 8,000 due either way.
            let mut seller = market(1000, 600, pool);
            part(
                &cat(),
                &mut seller,
                0,
                &crossed(0, 400, 0),
                cheap,
                &mut vec![],
            );
            let mut buyer = market(600, 1000, pool);
            part(
                &cat(),
                &mut buyer,
                0,
                &crossed(400, 0, 0),
                dear,
                &mut vec![],
            );
            for m in [seller, buyer] {
                assert_eq!(surplus(&m, 0), -Fixed::from_int(pool.max(0)), "fund {pool}");
            }
        }
        // What the exporters give pays the importers' discount first.
        let mut both = market(600, 1000, 0);
        part(
            &cat(),
            &mut both,
            0,
            &crossed(500, 100, 0),
            dear,
            &mut vec![],
        );
        // 100,000 bought and 60,000 sold: half a thousandth of them is 80.
        assert!(surplus(&both, 0).abs() <= Fixed::from_int(80));
        assert!(both.price[0] < Fixed::from_int(100));
    }

    #[test]
    fn a_plan_pays_one_price_and_gets_another() {
        let mut m = market(600, 1000, 0);
        part(
            &cat(),
            &mut m,
            0,
            &crossed(400, 0, 10_000),
            INDEX_BASE,
            &mut vec![],
        );
        let p = m.plan_prices();
        assert_eq!((p.paid(0), p.got(0)), (m.price[0], m.seller_price(0)));
        m.money.price_level = Fixed::from_int(200);
        assert_eq!(m.living_level(), Fixed::from_int(250));
        m.drop_wedge();
        assert_eq!(m.price[0], Fixed::from_int(100));
        assert_eq!(m.living_level(), Fixed::from_int(200));
    }

    #[test]
    fn a_fixed_tariff_is_felt_over_months_and_forgotten_after() {
        let mut tables = TariffState::default();
        tables.table_mut(0).set_good(0, Some(0));
        fn charge(tables: &TariffState) -> Charge<'_> {
            Charge {
                rule: vec![Fixed::from_ratio(260, 1000), Fixed::ZERO],
                tables,
                pairs: PairRules::new(None, "1925-01-01", None, 2),
            }
        }
        let sixth = Fixed::from_ratio(1, 6);
        let mut cat = cat();
        cat.trade.sigma = 3;
        let mut felt = Vec::new();
        feel(&mut felt, &charge(&tables), sixth, false);
        let month = felt[0][0].1;
        assert!((210..225).contains(&month), "{month}");
        for _ in 0..60 {
            feel(&mut felt, &charge(&tables), sixth, false);
        }
        assert_eq!(felt[0], [(0, 0)]);
        let more = Leanings::of(&cat, &felt, &charge(&tables));
        let f = more.get(0, 0).unwrap()[1].to_f64_lossy();
        assert!((f - libm::pow(1.26, 3.0)).abs() < 0.01, "{f}");
        assert!(more.get(0, 1).is_none());
        // Handed back, it returns to the rule and leaves the list.
        tables.table_mut(0).set_good(0, None);
        for _ in 0..60 {
            feel(&mut felt, &charge(&tables), sixth, false);
        }
        assert!(felt.iter().all(Vec::is_empty));
    }
}
