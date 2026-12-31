//! The state sells levels of its own (`Switches::state_sales`, docs/economy.pt-BR.md, "Vender o que é
//! do Estado"). The government asks to sell so many of its levels of a kind in a state; each month
//! a twelfth of what it asked goes to the country's investment fund at the month's price, while
//! the fund has the money, and the levels stay in the plant as the owners'. The price of a level
//! is what it is expected to earn its owners in a year over the least return the country's money
//! asks ([`super::monthly::hurdle`]), never above what it would cost to put up again. Below the
//! seller's own floor the month's lot waits.
//!
//! Money only changes hands: what leaves the fund enters the treasury, in a line of its own of
//! the budget (`Budget::state_sales`), outside the revenue the taxes and the reserve are set by.

use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Fixed, HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::catalogue::Catalogue;
use super::monthly::{committed, hurdle, market_wages, method_capital, wires};
use super::plant_tfp;
use super::week::ECON;
use crate::game::GameWorld;

/// The floor a sale starts with, in thousandths of what the level would cost to put up again: a
/// design value.
pub const DEFAULT_FLOOR: u16 = 100;
/// Months an order takes at least: a twelfth of it goes on sale each month.
const MONTHS: i64 = 12;
/// The part of its month's free money a fund spends on the state's levels at most: the other
/// half stays for new works.
const FUND_SHARE: Fixed = Fixed::from_ratio(1, 2);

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

/// The open orders, the first asked for first served.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSales {
    pub orders: Vec<Sale>,
}

impl StateSales {
    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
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
    }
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
    /// The fund has not the money for one.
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
    /// The price: `yearly` over `least_return`, `rebuild` at most, zero at a loss.
    pub price: Fixed,
}

/// The sale of a state's levels as the month would treat it, for the screen and for the month
/// itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// The state's levels there.
    pub own: i64,
    pub worth: Worth,
    /// The least the seller takes for a level.
    pub floor: Fixed,
    /// The fund's money for it this month, and the levels that go.
    pub cash: Fixed,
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
}

impl<'a> Eyes<'a> {
    pub fn new(rule: &'a SaleRule, world: &'a GameWorld) -> Self {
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
        let new = method_capital(cat, kind, method, tfp) + wires(cat, kind, p.method, tfp);
        let worn = (p.wear / p.levels.max(1)).clamp(Fixed::ZERO, Fixed::ONE);
        let rebuild = new * (Fixed::ONE - worn);
        let price = if yearly <= Fixed::ZERO {
            Fixed::ZERO
        } else if least_return <= Fixed::ZERO {
            // Euphoria that asks for no return at all pays the cost.
            rebuild
        } else {
            (yearly / least_return).min(rebuild)
        };
        Worth {
            yearly,
            least_return,
            rebuild,
            price,
        }
    }

    /// How a lot of `levels` at `floor` would go this month with `cash` in the fund.
    pub fn read(&self, ri: usize, kind: u16, levels: i64, floor: u16, cash: Fixed) -> Reading {
        let world = self.world;
        let r = &world.econ.regions[ri];
        let mut out = Reading {
            own: world.industry.state_level(ri, kind).min(r.levels_of(kind)),
            cash,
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
        out.hold = if laws.state_ownership >= crate::foreign_stakes::PLANNED_OWNERSHIP {
            Some(Hold::Planned)
        } else if held {
            Some(Hold::Occupied)
        } else if out.worth.price <= Fixed::ZERO {
            Some(Hold::Loss)
        } else if out.worth.price < out.floor {
            Some(Hold::BelowFloor)
        } else if out.worth.price > cash {
            Some(Hold::NoMoney)
        } else {
            None
        };
        if out.hold.is_none() {
            out.goes = here.min(lot).min((cash / out.worth.price).to_int_floor());
        }
        out
    }
}

/// Once a month, the day after the fund starts its new works: each open order sells its lot.
pub struct StateSalesMonth {
    pub rule: SaleRule,
}

/// What an order sold: its place in the list, levels and money.
#[derive(Debug, PartialEq, Eq)]
pub struct Sold {
    order: usize,
    levels: i64,
    money: Fixed,
}

impl System<GameWorld> for StateSalesMonth {
    type Changes = Vec<Sold>;
    fn name(&self) -> &'static str {
        "economy-state-sales"
    }
    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 9 }
    }
    fn access(&self) -> Access {
        Access::new().read(ECON).write(ECON)
    }
    fn compute(&self, _ctx: &TickCtx, world: &GameWorld) -> Vec<Sold> {
        let orders = &world.state_sales.orders;
        if orders.is_empty() {
            return Vec::new();
        }
        let eyes = Eyes::new(&self.rule, world);
        let mut cash: std::collections::BTreeMap<u16, Fixed> = Default::default();
        let mut out = Vec::new();
        for (order, s) in orders.iter().enumerate() {
            let ri = s.region as usize;
            if !(world.econ.regions.get(ri)).is_some_and(|r| r.market == s.country) {
                continue;
            }
            let left = (cash.entry(s.country)).or_insert_with(|| eyes.cash(usize::from(s.country)));
            let reading = eyes.read(ri, s.kind, s.lot(), s.floor, *left);
            if reading.goes > 0 {
                let money = reading.worth.price * reading.goes;
                *left -= money;
                out.push(Sold {
                    order,
                    levels: reading.goes,
                    money,
                });
            }
        }
        out
    }
    fn apply(&self, _ctx: &TickCtx, changes: Vec<Sold>, world: &mut GameWorld) {
        for c in changes {
            let s = &mut world.state_sales.orders[c.order];
            s.sold += c.levels;
            s.received += c.money;
            (world.industry).add_state_level(s.region as usize, s.kind, -c.levels);
            let m = &mut world.econ.markets[usize::from(s.country)];
            m.pool -= c.money;
            m.treasury += c.money;
            m.budget.state_sales += c.money;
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
