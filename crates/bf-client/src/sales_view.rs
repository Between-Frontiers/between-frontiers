//! The state's levels the player's country may sell (`econ::state_sales`, switch `state_sales`): what
//! a level is worth today, who would buy it and with how much money, the sales open, and what the
//! interest groups make of a sale. Read only, once a week and when the sales change; the section of
//! the state panel works out from it the lot the player drafts.

use bf_sim::econ::state_sales::{
    Bid, Eyes, Hold, Purse, Reading, Sale, SaleRule, minds, reaction_to, shared_out,
};
use bf_sim::game::{GameWorld, Rules};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

/// The state's levels of a building in one state of the country.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub region: u32,
    pub kind: u16,
    /// Every buyer that would pay something, whatever the floor.
    pub reading: Reading,
    /// The part of the state's capital that a level is.
    pub part: Fixed,
    pub order: Option<Sale>,
}

/// A sale as it would go at today's prices and with today's money.
#[derive(Clone, Debug, PartialEq)]
pub struct Quote {
    /// Levels still to sell, and those of them on sale each month.
    pub left: i64,
    pub lot: i64,
    pub floor: Fixed,
    /// Who buys this month's lot, and the levels that go.
    pub bids: Vec<Bid>,
    pub goes: i64,
    /// Months until the last level goes at this pace.
    pub months: Option<i64>,
    /// What the levels left bring in.
    pub total: Fixed,
    /// The money of a month that the country's own fund would no longer have for new works.
    pub from_fund: Fixed,
    /// What the treasury stops earning in a year, or stops losing below zero.
    pub yearly: Fixed,
    pub hold: Option<Hold>,
}

impl Row {
    /// The order there with `levels` still to sell at `floor`.
    pub fn draft(&self, levels: i64, floor: u16) -> Sale {
        let mut s = self.order.clone().unwrap_or(Sale {
            country: 0,
            region: self.region,
            kind: self.kind,
            asked: 0,
            sold: 0,
            received: Fixed::ZERO,
            floor,
        });
        (s.asked, s.floor) = (s.sold + levels, floor);
        s
    }

    pub fn quote(&self, seller: u16, sale: &Sale) -> Quote {
        let r = &self.reading;
        let floor = r.worth.rebuild.mul_ratio(i64::from(sale.floor), 1000);
        let (left, lot) = (sale.left(), sale.lot());
        let bids = shared_out(&r.bids, lot, floor);
        let goes: i64 = bids.iter().map(|b| b.levels).sum();
        let paid: Fixed = bids.iter().map(|b| b.price * b.levels).sum();
        let hold = match r.hold {
            // The reading has no floor and its lot is all the levels: the draft's own say.
            Some(Hold::NoMoney) | None if bids.is_empty() => Some(Hold::BelowFloor),
            Some(Hold::NoMoney) | None => (goes == 0).then_some(Hold::NoMoney),
            other => other,
        };
        Quote {
            left,
            lot,
            floor,
            goes,
            months: (goes > 0).then(|| (left + goes - 1) / goes),
            total: if goes > 0 {
                paid.mul_ratio(left, goes)
            } else {
                Fixed::ZERO
            },
            from_fund: (bids.iter())
                .filter(|b| b.buyer == seller)
                .map(|b| b.price * b.levels)
                .sum(),
            yearly: r.treasury_yearly * left,
            bids,
            hold,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SalesView {
    pub month: (i32, u8),
    pub tag: String,
    pub country: u16,
    /// The sales open in the whole world when this was read: they share the funds' money.
    pub orders: Vec<Sale>,
    pub rows: Vec<Row>,
    /// By country: its tag, for the names of the buyers.
    pub tags: Vec<String>,
    /// How much each interest group is for a sale, or against it, and its key.
    pub minds: Vec<(String, i64)>,
    /// Per mille of the state's capital sold this year.
    pub sold: i32,
    /// People back the movement for more of the state's property.
    pub movement: bool,
    /// The law on ownership in force.
    pub law: Option<u16>,
}

impl SalesView {
    pub fn row(&self, region: u32, kind: u16) -> Option<&Row> {
        self.rows
            .iter()
            .find(|r| (r.region, r.kind) == (region, kind))
    }

    /// Per mille of the state's capital that `levels` of `row` are.
    pub fn part(&self, row: &Row, levels: i64) -> i32 {
        ((row.part * levels * 1000).to_int_floor()).clamp(0, 1000) as i32
    }

    /// What selling `levels` more of `row` within the year adds to January's legitimacy, per mille.
    pub fn reaction(&self, row: &Row, levels: i64) -> i32 {
        let mind = self.minds.iter().map(|(_, m)| m).sum();
        let after = (self.sold + self.part(row, levels)).min(1000);
        reaction_to(mind, after) - reaction_to(mind, self.sold)
    }
}

pub fn read(world: &GameWorld, tag: &str, rules: &Rules, date: Date) -> Option<SalesView> {
    let on = &rules.switches;
    if !on.state_sales || !on.state_industry {
        return None;
    }
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)?;
    let rule = SaleRule::new(rules.catalogue.clone(), rules.tree.clone(), on);
    let eyes = Eyes::new(&rule, world, date.year);
    // The money goes to the open sales first, in their order, as in the month itself.
    let mut purse = eyes.purse();
    let regions = &world.econ.regions;
    let theirs =
        |ri: usize, c: usize| (regions.get(ri)).is_some_and(|r| usize::from(r.market) == c);
    let capital = eyes.state_capital(ci);
    let row = |ri: usize, kind: u16, order: Option<Sale>, purse: &Purse| {
        let reading = eyes.read(ri, kind, i64::MAX, 0, purse);
        let part = if capital > Fixed::ZERO {
            reading.worth.new / capital
        } else {
            Fixed::ZERO
        };
        Row {
            region: ri as u32,
            kind,
            reading,
            part,
            order,
        }
    };
    let mut rows = Vec::new();
    for s in &world.state_sales.orders {
        let ri = s.region as usize;
        if !theirs(ri, usize::from(s.country)) {
            continue;
        }
        if usize::from(s.country) == ci {
            rows.push(row(ri, s.kind, Some(s.clone()), &purse));
        }
        for b in eyes.read(ri, s.kind, s.lot(), s.floor, &purse).bids {
            purse.pay(b.buyer, s.country, b.price * b.levels);
        }
    }
    for (ri, levels) in world.industry.state_levels.iter().enumerate() {
        if !theirs(ri, ci) {
            continue;
        }
        for &(kind, n) in levels {
            let listed = (rows.iter()).any(|r: &Row| (r.region, r.kind) == (ri as u32, kind));
            if n > 0 && !listed {
                rows.push(row(ri, kind, None, &purse));
            }
        }
    }
    let politics = rules.politics.as_deref();
    let movement = politics
        .and_then(|p| (p.movements.iter()).position(|m| m.key == "nationalization"))
        .and_then(|k| world.politics.movements.get(ci)?.get(k))
        .is_some_and(|m| m.support > 0);
    let law = politics.and_then(|p| {
        let group = p.laws.iter().find(|l| l.key == "planned_economy")?.group;
        (world.politics.laws_in_force(ci).get(usize::from(group)))
            .copied()
            .flatten()
    });
    Some(SalesView {
        month: (date.year, date.month),
        tag: tag.to_owned(),
        country: ci as u16,
        orders: world.state_sales.orders.clone(),
        rows,
        tags: world.countries.iter().map(|(_, c)| c.tag.clone()).collect(),
        minds: politics.map_or(Vec::new(), |p| {
            (p.interest_groups.iter())
                .map(|g| g.key.clone())
                .zip(minds(p, world, ci))
                .collect()
        }),
        sold: world.state_sales.sold_in(ci, date.year),
        movement,
        law,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bf_sim::econ::state_sales::Worth;

    fn row() -> Row {
        let f = Fixed::from_int;
        let bid = |buyer, price, cash| Bid {
            buyer,
            price: f(price),
            cash: f(cash),
            levels: 0,
        };
        Row {
            region: 4,
            kind: 2,
            reading: Reading {
                own: 24,
                worth: Worth {
                    rebuild: f(1000),
                    new: f(1000),
                    price: f(200),
                    ..Worth::default()
                },
                bids: vec![bid(0, 200, 250), bid(5, 150, 1000)],
                treasury_yearly: f(10),
                ..Reading::default()
            },
            part: Fixed::from_ratio(1, 100),
            order: None,
        }
    }

    #[test]
    fn a_draft_is_quoted_by_its_own_floor_and_pace() {
        let r = row();
        // Two a month: one to the country's fund, that has money for one, and one abroad.
        let q = r.quote(0, &r.draft(24, 100));
        assert_eq!((q.lot, q.goes, q.months), (2, 2, Some(12)));
        assert_eq!(q.total, Fixed::from_int(350 * 12));
        assert_eq!(q.from_fund, Fixed::from_int(200));
        assert_eq!((q.yearly, q.hold), (Fixed::from_int(240), None));
        // The floor leaves only the fund, then nobody.
        let q = r.quote(0, &r.draft(24, 200));
        assert_eq!((q.goes, q.months, q.bids.len()), (1, Some(24), 1));
        let q = r.quote(0, &r.draft(24, 300));
        assert_eq!((q.hold, q.months), (Some(Hold::BelowFloor), None));
    }

    #[test]
    fn a_fund_without_the_money_for_a_level_holds_the_sale() {
        let mut r = row();
        r.reading.bids.truncate(1);
        r.reading.bids[0].cash = Fixed::from_int(100);
        let q = r.quote(0, &r.draft(6, 100));
        assert_eq!((q.goes, q.hold), (0, Some(Hold::NoMoney)));
        // At a loss nobody makes an offer, and the reading already says so.
        r.reading.bids.clear();
        r.reading.hold = Some(Hold::Loss);
        assert_eq!(r.quote(0, &r.draft(6, 0)).hold, Some(Hold::Loss));
    }

    #[test]
    fn a_changed_order_keeps_what_was_sold() {
        let mut r = row();
        r.order = Some(Sale {
            asked: 12,
            sold: 5,
            ..r.draft(12, 100)
        });
        let s = r.draft(10, 80);
        assert_eq!((s.asked, s.left(), s.floor), (15, 10, 80));
    }
}
