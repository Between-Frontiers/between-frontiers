//! The state sells levels of its own (`Switches::state_sales`, docs/economy.pt-BR.md, "Vender o que é
//! do Estado"). The government asks to sell so many of its levels of a kind in a state; each month
//! a twelfth of what it asked goes to the country's investment fund at the month's price, while
//! the fund has the money, and the levels stay in the plant as the owners'. The price of a level
//! is what it is expected to earn its owners in a year over the least return the country's money
//! asks ([`super::monthly::hurdle`]), never above what it would cost to put up again. Below the
//! seller's own floor the month's lot waits. With `Switches::foreign_flow` the funds of the other
//! countries buy what the country's own leaves, where the law on foreign capital lets them, the best
//! price first; a level sold abroad becomes a stake of its buyer (`crate::foreign_stakes`).
//!
//! Money only changes hands: what leaves the fund enters the treasury, in a line of its own of
//! the budget (`Budget::state_sales`), outside the revenue the taxes and the reserve are set by.

use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Fixed, HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::catalogue::Catalogue;
use super::monthly::{committed, hurdle, market_wages, method_capital, taking_premiums, wires};
use super::plant_tfp;
use super::week::ECON;
use crate::foreign_capital::{Handover, Openness, Site, site_return_for};
use crate::foreign_stakes::{PLANNED_OWNERSHIP, Stake};
use crate::game::GameWorld;

/// The floor a sale starts with, in thousandths of what the level would cost to put up again: a
/// design value.
pub const DEFAULT_FLOOR: u16 = 100;
/// Months an order takes at least: a twelfth of it goes on sale each month.
const MONTHS: i64 = 12;
/// The part of its month's free money a fund spends on the state's levels at most: the other
/// half stays for new works.
const FUND_SHARE: Fixed = Fixed::from_ratio(1, 2);

/// What the groups' reaction to a year in which a state sold all it had takes from the legitimacy,
/// or adds to it, if they were of one mind and cared the most, per mille: a design value.
const REACTION: i64 = 200;
/// The strongest a group cares for an effect of the laws (`data/politics/interest_groups.ron`).
const MOST_CARE: i64 = 3;

/// An order to sell, open until its last level is sold or the government takes it back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sale {
    /// The country that sells; the order ends if the state leaves it.
    pub country: u16,
    pub region: u32,
    pub kind: u16,
    /// Levels asked for, those already sold among them.
    pub asked: i64,
    pub sold: i64,
    /// What the treasury got for them.
    pub received: Fixed,
    /// The least the government takes for a level, in thousandths of its cost.
    pub floor: u16,
}

impl Sale {
    /// Levels still to sell.
    pub fn left(&self) -> i64 {
        self.asked - self.sold
    }

    /// Levels that go on sale in a month.
    pub fn lot(&self) -> i64 {
        ((self.asked + MONTHS - 1) / MONTHS).min(self.left())
    }
}

/// How much of its own a state sold in a calendar year.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearSold {
    pub country: u16,
    pub year: i32,
    /// The sum of the months' parts of the capital the state had that month.
    pub share: Fixed,
}

/// The open orders, the first asked for first served, and what the states sold of late.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSales {
    pub orders: Vec<Sale>,
    /// This year's sales and last year's, which the politics reads in January.
    #[serde(default)]
    pub years: Vec<YearSold>,
}

impl StateSales {
    pub fn is_empty(&self) -> bool {
        self.orders.is_empty() && self.years.is_empty()
    }

    /// The part of its own capital the state of `country` sold in `year`, per mille.
    pub fn sold_in(&self, country: usize, year: i32) -> i32 {
        (self.years.iter())
            .find(|y| (usize::from(y.country), y.year) == (country, year))
            .map_or(0, |y| (y.share * 1000).to_int_floor().clamp(0, 1000) as i32)
    }

    fn count(&mut self, country: u16, year: i32, share: Fixed) {
        match (self.years.iter_mut()).find(|y| (y.country, y.year) == (country, year)) {
            Some(y) => y.share += share,
            None => self.years.push(YearSold {
                country,
                year,
                share,
            }),
        }
    }

    pub fn of(&self, region: u32, kind: u16) -> Option<&Sale> {
        (self.orders.iter()).find(|s| (s.region, s.kind) == (region, kind))
    }

    /// Asks to sell `levels` more of `kind` in `region`, or changes the order open there: what it
    /// sold stays counted. No level ends it.
    pub fn ask(&mut self, country: u16, region: u32, kind: u16, levels: i64, floor: u16) {
        if levels <= 0 {
            self.stop(region, kind);
            return;
        }
        let floor = floor.min(1000);
        let same = |s: &&mut Sale| (s.region, s.kind) == (region, kind);
        match self.orders.iter_mut().find(same) {
            Some(s) => (s.asked, s.floor) = (s.sold + levels, floor),
            None => self.orders.push(Sale {
                country,
                region,
                kind,
                asked: levels,
                sold: 0,
                received: Fixed::ZERO,
                floor,
            }),
        }
    }

    pub fn stop(&mut self, region: u32, kind: u16) {
        self.orders.retain(|s| (s.region, s.kind) != (region, kind));
    }
}

impl HashState for StateSales {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u64(self.orders.len() as u64);
        for s in &self.orders {
            h.write_u32(u32::from(s.country));
            h.write_u32(s.region);
            h.write_u32(u32::from(s.kind));
            h.write_u64(s.asked as u64);
            h.write_u64(s.sold as u64);
            s.received.hash_state(h);
            h.write_u32(u32::from(s.floor));
        }
        h.write_u64(self.years.len() as u64);
        for y in &self.years {
            h.write_u32(u32::from(y.country));
            h.write_i64(i64::from(y.year));
            y.share.hash_state(h);
        }
    }
}

/// What the interest groups make of the levels their state sold in `year`, in the legitimacy, per
/// mille: each weighs the sale as it weighs the state's ownership in a law, by its clout. Who
/// wants less of the state's hand backs the government, who wants more turns from it.
pub fn reaction(
    p: &crate::politics::Politics,
    world: &GameWorld,
    country: usize,
    year: i32,
) -> i32 {
    match world.state_sales.sold_in(country, year) {
        0 => 0,
        sold => reaction_to(minds(p, world, country).iter().sum(), sold),
    }
}

/// How much each interest group is for a sale (above zero) or against it, by its clout.
pub fn minds(p: &crate::politics::Politics, world: &GameWorld, country: usize) -> Vec<i64> {
    let effect = crate::politics::effect_index("state_ownership");
    let clout = world.politics.clout(country);
    (p.interest_groups.iter().enumerate())
        .map(|(g, group)| {
            let clout = i64::from(clout.get(g).copied().unwrap_or(0));
            (group.interests.iter())
                .filter(|(e, _)| Some(usize::from(*e)) == effect)
                .map(|&(_, w)| -i64::from(w) * clout)
                .sum()
        })
        .collect()
}

/// What groups of `mind` in all ([`minds`]) make of a year in which `sold` per mille of the state's
/// capital went, in the legitimacy, per mille.
pub fn reaction_to(mind: i64, sold: i32) -> i32 {
    (mind * i64::from(sold) * REACTION / (MOST_CARE * 1_000_000)) as i32
}

/// Why no level goes this month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// The economy is planned: nobody independent of the state buys.
    Planned,
    /// An enemy holds the state.
    Occupied,
    /// The state has no level of it left there.
    NoLevel,
    /// The levels lose money, or would.
    Loss,
    /// Worth less than the seller's floor.
    BelowFloor,
    /// No fund that would pay the floor has the money for one.
    NoMoney,
}

/// What a level is worth to a buyer today.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Worth {
    /// What it is expected to earn its owners in a year, after the state's part by law.
    pub yearly: Fixed,
    /// The least yearly return the country's money asks.
    pub least_return: Fixed,
    /// What it would cost to put up again, less its wear.
    pub rebuild: Fixed,
    /// The same without the wear.
    pub new: Fixed,
    /// The price: `yearly` over `least_return`, `rebuild` at most, zero at a loss.
    pub price: Fixed,
}

/// What a fund offers for a level, and how many it takes of the month's lot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bid {
    /// The buyer's country: the seller's own, or one whose fund invests abroad.
    pub buyer: u16,
    pub price: Fixed,
    /// Its money for the state's levels here this month.
    pub cash: Fixed,
    pub levels: i64,
}

/// The sale of a state's levels as the month would treat it, for the screen and for the month
/// itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// The state's levels there.
    pub own: i64,
    /// By the account of the country's own fund.
    pub worth: Worth,
    /// The least the seller takes for a level.
    pub floor: Fixed,
    /// The funds that would pay the floor, in the order they buy, and the levels that go in all.
    pub bids: Vec<Bid>,
    pub goes: i64,
    /// What the treasury loses in a year with each level, or is rid of below zero.
    pub treasury_yearly: Fixed,
    pub hold: Option<Hold>,
}

/// What the price reads besides the world.
#[derive(Clone)]
pub struct SaleRule {
    pub cat: Arc<Catalogue>,
    pub tree: Option<Arc<crate::research::TechTree>>,
    /// `Switches::small_market_wage_floor`, `wage_by_scarcity`, `construction_loop_fix`,
    /// `fear_keeps_money` and `occupied_works`, as the fund reads them for its new works.
    pub wage_floor: bool,
    pub scarcity: bool,
    pub loop_fix: bool,
    pub fear_keeps: bool,
    pub occupied_works: bool,
    /// `Switches::foreign_flow`: the funds of other countries buy too, under the terms of their
    /// new works abroad (`capital_brake`, `capital_local_payout`, `host_share_risk`).
    pub foreign: Option<ForeignRule>,
}

/// The terms of a fund that buys abroad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForeignRule {
    /// The part of a fund's free money that may leave its country, and the part of the host's
    /// GDP that may come in within a year.
    pub cap: Fixed,
    pub inflow: Fixed,
    /// The part of a plant's profit its owner takes.
    pub owner_share: Fixed,
    pub share_risk: bool,
}

impl SaleRule {
    pub fn new(
        cat: Arc<Catalogue>,
        tree: Option<Arc<crate::research::TechTree>>,
        switches: &crate::game::Switches,
    ) -> Self {
        Self {
            cat,
            tree,
            wage_floor: switches.small_market_wage_floor,
            scarcity: switches.wage_by_scarcity,
            loop_fix: switches.construction_loop_fix,
            fear_keeps: switches.fear_keeps_money,
            occupied_works: switches.occupied_works,
            foreign: switches.foreign_flow.then(|| {
                let (cap, inflow) = crate::foreign_capital::caps(switches.capital_brake);
                ForeignRule {
                    cap,
                    inflow,
                    owner_share: if switches.capital_local_payout {
                        crate::foreign_capital::LOCAL_PAYOUT_OWNER_SHARE
                    } else {
                        Fixed::ONE
                    },
                    share_risk: switches.host_share_risk,
                }
            }),
        }
    }
}

/// What the funds have left for the state's levels this month, as the orders are served.
pub struct Purse {
    /// By buyer: its money in all, and the part of it that may leave the country.
    funds: Vec<(Fixed, Fixed)>,
    /// By seller: the foreign money it may still take in.
    rooms: Vec<Fixed>,
}

impl Purse {
    fn has(&self, buyer: u16, seller: u16) -> Fixed {
        let (all, abroad) = self.funds[usize::from(buyer)];
        if buyer == seller {
            all
        } else {
            all.min(abroad).min(self.rooms[usize::from(seller)])
        }
    }

    pub fn pay(&mut self, buyer: u16, seller: u16, money: Fixed) {
        let fund = &mut self.funds[usize::from(buyer)];
        fund.0 -= money;
        if buyer != seller {
            fund.1 -= money;
            self.rooms[usize::from(seller)] -= money;
        }
    }
}

/// The world's prices as the fund sees them this month, worked out once for all the orders.
pub struct Eyes<'a> {
    rule: &'a SaleRule,
    world: &'a GameWorld,
    national: Vec<Vec<bool>>,
    wages: Vec<Fixed>,
    scarce: Option<Vec<Fixed>>,
    stopped: Option<Vec<bool>>,
    /// The premium of each host for the plants it may take (`monthly::taking_premiums`); empty
    /// where only the country's own fund buys.
    premiums: Vec<Fixed>,
}

impl<'a> Eyes<'a> {
    pub fn new(rule: &'a SaleRule, world: &'a GameWorld, year: i32) -> Self {
        let (cat, econ) = (&*rule.cat, &world.econ);
        let markets = econ.markets.len();
        Self {
            rule,
            world,
            national: super::local::national(cat, rule.tree.as_deref(), &world.research, markets),
            wages: market_wages(econ, rule.wage_floor),
            scarce: (rule.scarcity)
                .then(|| super::scarcity::relative(econ, &super::scarcity::factors(cat, econ))),
            stopped: (rule.occupied_works)
                .then(|| super::construction::stopped(world))
                .flatten(),
            premiums: (rule.foreign)
                .map_or(Vec::new(), |f| taking_premiums(world, year, f.share_risk)),
        }
    }

    /// The fund's money for the state's levels this month: half of what it has beyond the works
    /// it promised and what its fear holds back.
    pub fn cash(&self, mi: usize) -> Fixed {
        let (cat, econ) = (&*self.rule.cat, &self.world.econ);
        let m = &econ.markets[mi];
        let owed = self.world.power_lines.owed(cat, econ, mi);
        let mut free = m.pool - committed(cat, m, self.rule.loop_fix) - owed;
        if self.rule.fear_keeps {
            let fear = m.confidence.as_ref();
            free = super::confidence::open_to_works(fear, free, cat.works_in_fear);
        }
        (free * FUND_SHARE).max(Fixed::ZERO)
    }

    /// Every fund's money for the month. A country takes in foreign money for its levels up to
    /// half of the month's room for it: the other half is for new works.
    pub fn purse(&self) -> Purse {
        let markets = &self.world.econ.markets;
        let (cap, inflow) = (self.rule.foreign).map_or(Default::default(), |f| (f.cap, f.inflow));
        Purse {
            funds: (0..markets.len())
                .map(|mi| {
                    let cash = self.cash(mi);
                    (cash, cash * cap)
                })
                .collect(),
            rooms: (markets.iter())
                .map(|m| (m.gdp_last_year * inflow / 12 * FUND_SHARE).max(Fixed::ZERO))
                .collect(),
        }
    }

    /// What the levels the state of `mi` owns would cost to put up again, by their methods.
    pub fn state_capital(&self, mi: usize) -> Fixed {
        let econ = &self.world.econ;
        (self.world.industry.state_levels.iter().enumerate())
            .filter(|&(ri, l)| {
                !l.is_empty() && (econ.regions.get(ri)).is_some_and(|r| usize::from(r.market) == mi)
            })
            .flat_map(|(ri, l)| l.iter().map(move |&(kind, levels)| (ri, kind, levels)))
            .filter_map(|(ri, kind, levels)| {
                let r = &econ.regions[ri];
                let pi = (r.plants.iter()).position(|p| p.kind == kind && p.levels > 0)?;
                Some(self.new_level(ri, pi) * levels.min(r.levels_of(kind)))
            })
            .sum()
    }

    /// What a new level like those of plant `pi` in region `ri` costs.
    fn new_level(&self, ri: usize, pi: usize) -> Fixed {
        let (cat, econ) = (&*self.rule.cat, &self.world.econ);
        let r = &econ.regions[ri];
        let p = &r.plants[pi];
        let kind = usize::from(p.kind);
        let tfp = plant_tfp(
            r,
            &econ.markets[usize::from(r.market)],
            &cat.buildings[kind],
        );
        method_capital(cat, kind, usize::from(p.method), tfp) + wires(cat, kind, p.method, tfp)
    }

    /// The return a foreign owner asks in region `ri` beyond what it gets at home: the law on
    /// foreign capital, the money sent home and the risk of losing the plant, as for a new work
    /// there. `None` where the law lets no foreigner in.
    fn foreign_risk(&self, ri: usize) -> Option<Fixed> {
        let r = &self.world.econ.regions[ri];
        let laws = self.world.econ.markets[usize::from(r.market)].laws.of(r);
        let openness = Openness::from_pull(laws.foreign_investment);
        if openness.is_closed() {
            return None;
        }
        // Only the premiums count: they do not depend on what the plant makes.
        let site = Site {
            dest: r.market,
            value_added: Fixed::ONE,
            capital_years: None,
            workers: 0,
            wage: Fixed::ZERO,
            reach: Fixed::ONE,
            freight: Fixed::ZERO,
            expropriation: self.premiums[usize::from(r.market)],
            relation: Fixed::ZERO,
            diaspora: Fixed::ZERO,
            openness,
            room: Fixed::ZERO,
        };
        let ret = site_return_for(&site, Fixed::ONE);
        Some(ret.gross - ret.net)
    }

    /// What each fund would pay for a level of `kind` in region `ri` that is worth `worth` to the
    /// country's own: the country's own fund, then the others by price. A foreign fund buys only
    /// a kind its own country runs, from a country it is not at war with.
    fn prices(&self, ri: usize, kind: u16, worth: &Worth) -> Vec<(u16, Fixed)> {
        let econ = &self.world.econ;
        let seller = econ.regions[ri].market;
        let mut out = vec![(seller, worth.price)];
        if let Some(f) = self.rule.foreign
            && let Some(risk) = self.foreign_risk(ri)
        {
            let mut runs = vec![false; econ.markets.len()];
            for r in &econ.regions {
                runs[usize::from(r.market)] |= r.levels_of(kind) > 0;
            }
            for (o, m) in econ.markets.iter().enumerate() {
                let buyer = o as u16;
                if buyer == seller
                    || !runs[o]
                    || m.laws.effects[0].state_ownership >= PLANNED_OWNERSHIP
                    || self.world.war.conflicts.at_war(buyer, seller)
                {
                    continue;
                }
                let least = hurdle(m) * f.owner_share + risk;
                let price = priced(worth.yearly * f.owner_share, least, worth.rebuild);
                out.push((buyer, price));
            }
            out[1..].sort_by_key(|&(buyer, price)| (std::cmp::Reverse(price), buyer));
        }
        out
    }

    /// What a level of plant `pi` in region `ri` is worth, by the fund's own account of a new work:
    /// today's prices and wage, the method it runs, and the part of it that is in use.
    pub fn worth(&self, ri: usize, pi: usize) -> Worth {
        let (cat, econ) = (&*self.rule.cat, &self.world.econ);
        let r = &econ.regions[ri];
        let mi = usize::from(r.market);
        let (m, p) = (&econ.markets[mi], &r.plants[pi]);
        let (kind, method) = (usize::from(p.kind), usize::from(p.method));
        let b = &cat.buildings[kind];
        let view = super::local::View::last_week(cat, m, r, &self.national[mi])
            .with_split(cat, super::split::of(&self.world.split_goods, ri))
            .with_received(cat, self.world.sales.of(ri));
        let wage = self.world.farm_pay.wage_for(b, mi, self.wages[mi]);
        let wage = (self.scarce.as_ref()).map_or(wage, |rel| wage * rel[ri]);
        let tfp = plant_tfp(r, m, b);
        let full = b.methods[method].profit(&view.plan_price(b), tfp, wage);
        let to_owners = Fixed::ONE - m.laws.of(r).state_ownership;
        let yearly = full * p.utilization * 52 * to_owners;
        let least_return = hurdle(m);
        let worn = (p.wear / p.levels.max(1)).clamp(Fixed::ZERO, Fixed::ONE);
        let new = self.new_level(ri, pi);
        let rebuild = new * (Fixed::ONE - worn);
        let price = priced(yearly, least_return, rebuild);
        Worth {
            yearly,
            least_return,
            rebuild,
            new,
            price,
        }
    }

    /// The part of its own capital the state gives up with a level worth `worth`.
    fn part(&self, mi: usize, levels: i64, worth: &Worth) -> Fixed {
        let all = self.state_capital(mi);
        if all <= Fixed::ZERO {
            return Fixed::ONE;
        }
        (worth.new * levels / all).min(Fixed::ONE)
    }

    /// How a lot of `levels` at `floor` would go this month with what `purse` has left.
    pub fn read(&self, ri: usize, kind: u16, levels: i64, floor: u16, purse: &Purse) -> Reading {
        let world = self.world;
        let r = &world.econ.regions[ri];
        let mut out = Reading {
            own: world.industry.state_level(ri, kind).min(r.levels_of(kind)),
            ..Reading::default()
        };
        let held = self.stopped.as_ref().is_some_and(|s| s[ri]);
        let laws = world.econ.markets[usize::from(r.market)].laws.of(r);
        // Under an order the state's levels are first those that run it, as where it closes them.
        let order =
            super::industry::state_order_in(&world.industry, &world.state_methods, r, ri, kind);
        let first = r.plants.iter().find(|p| p.kind == kind && p.levels > 0);
        let to = order.or(first.map(|p| p.method));
        let lot = levels.min(out.own);
        let split = to.map_or(Vec::new(), |to| {
            super::industry::state_split(&r.plants, kind, lot.max(1), to, |p| p.levels)
        });
        // The first plant's levels say the price; a lot over two methods goes plant by plant.
        let Some(&(pi, here)) = split.first().filter(|_| out.own > 0) else {
            out.hold = Some(Hold::NoLevel);
            return out;
        };
        out.worth = self.worth(ri, pi);
        out.floor = out.worth.rebuild.mul_ratio(i64::from(floor), 1000);
        // The whole profit of the level is the treasury's today, and the law's part stays its.
        let p = &r.plants[pi];
        let all = p.profit * 52 / p.levels.max(1);
        out.treasury_yearly = all * (Fixed::ONE - laws.state_ownership);
        out.hold = if laws.state_ownership >= PLANNED_OWNERSHIP {
            Some(Hold::Planned)
        } else if held {
            Some(Hold::Occupied)
        } else if out.worth.price <= Fixed::ZERO {
            Some(Hold::Loss)
        } else {
            None
        };
        if out.hold.is_some() {
            return out;
        }
        let offers: Vec<Bid> = (self.prices(ri, kind, &out.worth).into_iter())
            .filter(|&(_, price)| price > Fixed::ZERO)
            .map(|(buyer, price)| Bid {
                buyer,
                price,
                cash: purse.has(buyer, r.market),
                levels: 0,
            })
            .collect();
        out.bids = shared_out(&offers, here.min(lot), out.floor);
        out.goes = out.bids.iter().map(|b| b.levels).sum();
        if out.bids.is_empty() {
            out.hold = Some(Hold::BelowFloor);
        } else if out.goes == 0 {
            out.hold = Some(Hold::NoMoney);
        }
        out
    }
}

/// A lot of `lot` levels among the buyers that pay the floor, in the order they buy.
pub fn shared_out(offers: &[Bid], lot: i64, floor: Fixed) -> Vec<Bid> {
    let mut left = lot;
    (offers.iter())
        .filter(|b| b.price >= floor)
        .map(|b| {
            let levels = left.min((b.cash / b.price).to_int_floor()).max(0);
            left -= levels;
            Bid { levels, ..*b }
        })
        .collect()
}

/// The price of a level that earns `yearly` for a buyer that asks `least` a year of its money:
/// never above `rebuild`, nothing at a loss.
fn priced(yearly: Fixed, least: Fixed, rebuild: Fixed) -> Fixed {
    if yearly <= Fixed::ZERO {
        Fixed::ZERO
    } else if least <= Fixed::ZERO {
        // Euphoria that asks for no return at all pays the cost.
        rebuild
    } else {
        (yearly / least).min(rebuild)
    }
}

/// Once a month, the day before the fund starts its new works, which take all the money they find:
/// each open order sells its lot.
pub struct StateSalesMonth {
    pub rule: SaleRule,
}

/// What an order sold to one buyer: its place in the list, levels and money.
#[derive(Debug, PartialEq, Eq)]
pub struct Sold {
    order: usize,
    buyer: u16,
    levels: i64,
    money: Fixed,
    /// The part of the state's capital they were.
    part: Fixed,
}

impl System<GameWorld> for StateSalesMonth {
    type Changes = Vec<Sold>;
    fn name(&self) -> &'static str {
        "economy-state-sales"
    }
    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 7 }
    }
    fn access(&self) -> Access {
        Access::new().read(ECON).write(ECON)
    }
    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Vec<Sold> {
        let orders = &world.state_sales.orders;
        if orders.is_empty() {
            return Vec::new();
        }
        let eyes = Eyes::new(&self.rule, world, ctx.date.year);
        let mut purse = eyes.purse();
        let mut out = Vec::new();
        for (order, s) in orders.iter().enumerate() {
            let ri = s.region as usize;
            if !(world.econ.regions.get(ri)).is_some_and(|r| r.market == s.country) {
                continue;
            }
            let reading = eyes.read(ri, s.kind, s.lot(), s.floor, &purse);
            for bid in reading.bids.iter().filter(|b| b.levels > 0) {
                let money = bid.price * bid.levels;
                purse.pay(bid.buyer, s.country, money);
                out.push(Sold {
                    order,
                    buyer: bid.buyer,
                    levels: bid.levels,
                    money,
                    part: eyes.part(usize::from(s.country), bid.levels, &reading.worth),
                });
            }
        }
        out
    }
    fn apply(&self, ctx: &TickCtx, changes: Vec<Sold>, world: &mut GameWorld) {
        (world.state_sales.years).retain(|y| y.year + 1 >= ctx.date.year);
        for c in changes {
            let s = &mut world.state_sales.orders[c.order];
            s.sold += c.levels;
            s.received += c.money;
            let country = s.country;
            (world.industry).add_state_level(s.region as usize, s.kind, -c.levels);
            let (owner, host) = (usize::from(c.buyer), usize::from(s.country));
            world.econ.markets[owner].pool -= c.money;
            if owner != host {
                let year = ctx.date.year;
                (world.payments).record_investment(year, owner, host, c.money);
                world.foreign.add(Stake {
                    region: s.region,
                    kind: s.kind,
                    owner: c.buyer,
                    levels: c.levels,
                    built: year,
                    partner: Fixed::ZERO,
                    term: 0,
                    handover: Handover::Never,
                });
            }
            let m = &mut world.econ.markets[host];
            m.treasury += c.money;
            m.budget.state_sales += c.money;
            (world.state_sales).count(country, ctx.date.year, c.part);
        }
        // An order ends when it is done, when the state has none left there, or when the land is
        // no longer the country's.
        let (regions, industry) = (&world.econ.regions, &world.industry);
        world.state_sales.orders.retain(|s| {
            let ri = s.region as usize;
            s.left() > 0
                && regions.get(ri).is_some_and(|r| r.market == s.country)
                && industry.state_level(ri, s.kind) > 0
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_sells_a_twelfth_a_month_and_changes_without_losing_count() {
        let mut s = StateSales::default();
        s.ask(3, 7, 2, 30, DEFAULT_FLOOR);
        assert_eq!(s.orders[0].lot(), 3);
        s.orders[0].sold = 28;
        assert_eq!(s.orders[0].lot(), 2);
        // Four more, at another floor: what was sold stays counted.
        s.ask(3, 7, 2, 4, 5000);
        assert_eq!((s.orders[0].asked, s.orders[0].left()), (32, 4));
        assert_eq!((s.orders.len(), s.orders[0].floor), (1, 1000));
        s.ask(3, 7, 9, 1, 0);
        assert_eq!(s.of(7, 9).map(Sale::lot), Some(1));
        s.ask(3, 7, 2, 0, 0);
        assert!(s.of(7, 2).is_none() && !s.is_empty());
    }
}
