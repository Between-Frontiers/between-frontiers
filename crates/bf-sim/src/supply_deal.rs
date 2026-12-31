//! Supply contracts as agreements (switch `supply_contracts`; docs/trade.pt-BR.md, "Contratos de
//! fornecimento"): what a firm [`ClauseKind::Supply`] in force is due each week, what the two
//! treasuries settle, and when the promise is broken. The goods themselves move in
//! [`crate::econ::supply`].
//!
//! On Mondays, before the week that sends the goods:
//!
//! - **The year.** A contract owes its quantity a year, spread over the weeks left. What a year
//!   lacked passes to the next, once; two years together below [`enough`] break the promise.
//! - **The end.** War between the two ends the contract with nothing owed; an embargo ends it and
//!   is a breach of who ordered it. The end of the agreement ends it with no breach.
//! - **The money.** In the first week of a month the two treasuries settle what was sent since the
//!   last: the quantity times the price agreed less the world's. The firms were already paid at
//!   home. A treasury that cannot pay breaks the promise, once a year, and until it pays the
//!   other side owes nothing.

use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Date, Fixed, Weekday};

use crate::econ::Catalogue;
use crate::econ::catalogue::GoodIx;
use crate::econ::supply::{Lean, Lot, SupplyContract, free_price};
use crate::game::GameWorld;
use crate::records::TransferKind;
use crate::treaty::{
    ArmsCategory, BreachCause, ClauseCatalogue, ClauseKind, Proposal, SupplyMode, side_members,
};

/// DESIGN VALUE (CF1): how much of what it makes a country may promise.
fn may_promise() -> Fixed {
    Fixed::from_ratio(1, 2)
}

/// DESIGN VALUE (CF2): the share of what two years owed that keeps the promise.
fn enough() -> Fixed {
    Fixed::from_ratio(9, 10)
}

/// The weeks left in the year of `monday`, its own included.
fn weeks_left(monday: Date) -> i64 {
    (Date::new(monday.year, 12, 31).to_days() - monday.to_days()) / 7 + 1
}

fn country(world: &GameWorld, tag: &str) -> Option<u16> {
    let i = world.country_by_tag(tag)?.index();
    (i < world.econ.markets.len()).then_some(i as u16)
}

fn tag_of(world: &GameWorld, i: u16) -> String {
    let mut all = world.countries.iter();
    all.nth(usize::from(i))
        .map_or_else(String::new, |(_, c)| c.tag.clone())
}

fn embargoed(world: &GameWorld, by: u16, on: u16) -> bool {
    world.tariffs.embargoes.binary_search(&(by, on)).is_ok()
}

/// Whether `buyer` has a limit in force, by treaty, on the arms made with `good`: nobody signs to
/// deliver it those (Germany's warships under Versailles, for one). The limit on men bars no good.
fn barred(world: &GameWorld, goods: &Catalogue, buyer: u16, good: GoodIx) -> bool {
    let of: &[ArmsCategory] = match goods.goods[usize::from(good)].key.as_str() {
        "warships" => &[
            ArmsCategory::CapitalShips,
            ArmsCategory::Carriers,
            ArmsCategory::Submarines,
        ],
        "armored_vehicles" => &[ArmsCategory::Armor],
        "military_aircraft" => &[ArmsCategory::Aircraft],
        "artillery" => &[ArmsCategory::Artillery],
        _ => return false,
    };
    let Some((_, c)) = world.countries.iter().nth(usize::from(buyer)) else {
        return false;
    };
    (crate::war::ai_orders::caps(world, &c.tag).iter()).any(|(k, _)| of.contains(k))
}

/// The most `seller` can promise `buyer` of `good` a year, besides the contracts in force: half of
/// what the seller makes, and no more than the buyer's market asks. Zero for a good that does not
/// cross borders, for arms a treaty limits the buyer's of ([`barred`]) and for two countries that do
/// not trade, by an embargo or a war.
pub fn most(world: &GameWorld, goods: &Catalogue, seller: u16, buyer: u16, good: GoodIx) -> Fixed {
    let g = usize::from(good);
    let markets = &world.econ.markets;
    let (Some(s), Some(b)) = (
        markets.get(usize::from(seller)),
        markets.get(usize::from(buyer)),
    ) else {
        return Fixed::ZERO;
    };
    if seller == buyer
        || !goods.goods[g].tradable
        || embargoed(world, seller, buyer)
        || embargoed(world, buyer, seller)
        || world.war.conflicts.at_war(seller, buyer)
        || barred(world, goods, buyer, good)
    {
        return Fixed::ZERO;
    }
    let promised = |side: fn(&SupplyContract) -> u16, who: u16| -> Fixed {
        (world.supply.contracts.iter())
            .filter(|c| c.good == good && side(c) == who)
            .map(|c| c.quantity)
            .sum()
    };
    let abroad = b.crossing(g);
    let makes = s.supply[g] * 52 * may_promise() - promised(|c| c.seller, seller);
    let uses = (b.demand[g] - abroad.free - abroad.contract) * 52 - promised(|c| c.buyer, buyer);
    makes.min(uses).max(Fixed::ZERO)
}

/// The supply clauses of `p` that cannot be signed: (clause, parameter), as
/// [`crate::treaty::limit_violations`]. Clauses of the same good and seller, or buyer, share the
/// limit. Empty with the switch off.
pub fn violations(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
) -> Vec<(usize, &'static str)> {
    let Some(goods) = cat.supply.as_ref().map(|r| &r.goods) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut taken: Vec<Lot> = Vec::new();
    for (ci, c) in p.clauses.iter().enumerate() {
        let ClauseKind::Supply {
            good,
            quantity,
            price,
            mode,
        } = &c.kind
        else {
            continue;
        };
        let one = |side| match side_members(side, p)[..] {
            [t] => country(world, t),
            _ => None,
        };
        let (Some(good), Some(seller), Some(buyer)) =
            (goods.good(good), one(&c.giver), one(&c.receiver))
        else {
            out.push((ci, "good"));
            continue;
        };
        if let crate::treaty::SupplyPrice::Agreed { price } = price
            && *price <= Fixed::ZERO
        {
            out.push((ci, "price"));
        }
        let before: Fixed = (taken.iter())
            .filter(|l| l.good == good && (l.seller == seller || l.buyer == buyer))
            .map(|l| l.quantity)
            .sum();
        let open = most(world, goods, seller, buyer, good) - before;
        // An intention may be larger than what is made today: it is a goal.
        let fits = match mode {
            SupplyMode::Firm => *quantity <= open,
            SupplyMode::Intention => {
                goods.goods[usize::from(good)].tradable && !barred(world, goods, buyer, good)
            }
        };
        if *quantity <= Fixed::ZERO || !fits {
            out.push((ci, "quantity"));
        }
        if *mode == SupplyMode::Firm {
            taken.push(Lot {
                good,
                seller,
                buyer,
                quantity: *quantity,
            });
        }
    }
    out
}

/// The clauses in force on `date`: the firm ones as contracts that start on it, the intentions as
/// what the buyers lean toward.
fn in_force(world: &GameWorld, goods: &Catalogue, date: Date) -> (Vec<SupplyContract>, Vec<Lean>) {
    let today = date.to_string();
    let (mut out, mut leans) = (Vec::new(), Vec::new());
    for a in &world.treaties.agreements {
        if (a.term_years).is_some_and(|t| date.year >= a.signed + i32::from(t)) {
            continue;
        }
        for (ci, c) in a.kept.iter().enumerate() {
            let ClauseKind::Supply {
                good,
                quantity,
                price,
                mode,
            } = &c.kind
            else {
                continue;
            };
            if c.until.as_deref().is_some_and(|u| u <= today.as_str()) {
                continue;
            }
            let one = |tags: Vec<&str>| match tags[..] {
                [t] => country(world, t),
                _ => None,
            };
            let (Some(good), Some(seller), Some(buyer)) = (
                goods.good(good),
                one(a.side(&c.giver)),
                one(a.side(&c.receiver)),
            ) else {
                continue;
            };
            if *mode == SupplyMode::Intention {
                leans.push(Lean {
                    good,
                    seller,
                    buyer,
                });
                continue;
            }
            out.push(SupplyContract {
                agreement: a.id,
                clause: ci as u16,
                good,
                seller,
                buyer,
                quantity: *quantity,
                price: *price,
                year: date.year,
                // The first year owes its part.
                owed: quantity.mul_ratio(weeks_left(date).min(52), 52),
                late: Fixed::ZERO,
                sent: Fixed::ZERO,
                settled: Fixed::ZERO,
                owing: Fixed::ZERO,
                unpaid: false,
                years: Vec::new(),
                ended: None,
            });
        }
    }
    leans.sort_unstable();
    leans.dedup();
    (out, leans)
}

/// A breach of contract `c` by country `by`, unless the other side broke the agreement first.
fn breach(
    world: &mut GameWorld,
    c: &SupplyContract,
    by: u16,
    value: Fixed,
    date: Date,
    cause: BreachCause,
) {
    let tag = tag_of(world, by);
    let clause = usize::from(c.clause);
    if !world.treaties.suspended(c.agreement, clause, &tag) {
        (world.treaties).record_breach(c.agreement, clause, &tag, value, date, cause);
    }
}

/// Clause `c` ends on `date`, and its agreement with it when nothing else binds the parties.
fn end_clause(world: &mut GameWorld, c: &SupplyContract, date: Date) {
    let today = date.to_string();
    if let Some(a) = (world.treaties.agreements.iter_mut()).find(|a| a.id == c.agreement)
        && let Some(k) = a.kept.get_mut(usize::from(c.clause))
    {
        k.until = Some(today.clone());
    }
    if world.treaties.lapsed(&today).contains(&c.agreement) {
        world.treaties.end(c.agreement, date.year);
    }
}

/// The payment of what was sent since the last: whole, or not at all.
fn settle(world: &mut GameWorld, c: &mut SupplyContract, date: Date) {
    let (payer, payee) = match c.owing > Fixed::ZERO {
        true => (c.buyer, c.seller),
        false => (c.seller, c.buyer),
    };
    let amount = c.owing.abs();
    if amount == Fixed::ZERO {
        c.unpaid = false;
        return;
    }
    if world.econ.markets[usize::from(payer)].treasury < amount {
        c.unpaid = true;
        let tag = tag_of(world, payer);
        let told = world.treaties.breaches.iter().any(|b| {
            (b.agreement, b.clause) == (c.agreement, c.clause)
                && b.by == tag
                && b.cause == BreachCause::ServiceUnpaid
                && b.date.year == date.year
        });
        if !told {
            breach(world, c, payer, amount, date, BreachCause::ServiceUnpaid);
        }
        return;
    }
    world.econ.markets[usize::from(payer)].treasury -= amount;
    world.econ.markets[usize::from(payee)].treasury += amount;
    let (from, to) = (usize::from(payer), usize::from(payee));
    world.payments.transfer(from, to, date.year, amount);
    (world.records).transfer(payer, payee, date.year, TransferKind::Supply, amount);
    c.settled += c.owing;
    c.owing = Fixed::ZERO;
    c.unpaid = false;
}

/// Whether the seller of `c` owes nothing for now: the buyer has not paid, or broke another
/// promise of the same agreement. A payment missed and made since holds nothing back.
fn held(world: &GameWorld, c: &SupplyContract) -> bool {
    let seller = tag_of(world, c.seller);
    c.unpaid && c.owing > Fixed::ZERO
        || world.treaties.breaches.iter().any(|b| {
            b.agreement == c.agreement
                && b.by != seller
                && b.harmed.contains(&seller)
                && b.cause != BreachCause::ServiceUnpaid
        })
}

/// One Monday of the contracts, before the goods move. Nothing in a world without any.
pub fn week(world: &mut GameWorld, goods: &Catalogue, date: Date) {
    let (mut now, leans) = in_force(world, goods, date);
    world.supply.leans = leans;
    if now.is_empty() && world.supply.contracts.is_empty() && world.supply.past.is_empty() {
        return;
    }
    let mut old = std::mem::take(&mut world.supply.contracts);
    for c in &mut now {
        let same = |x: &SupplyContract| (x.agreement, x.clause) == (c.agreement, c.clause);
        if let Some(i) = old.iter().position(same) {
            *c = old.remove(i);
        }
    }
    let mut past = std::mem::take(&mut world.supply.past);
    let retire = |past: &mut Vec<SupplyContract>, mut c: SupplyContract| {
        c.ended = Some(date);
        past.push(c);
    };
    // The agreement ended: by its term, by a denunciation, with a country.
    for c in old {
        retire(&mut past, c);
    }
    let mut contracts = Vec::with_capacity(now.len());
    for mut c in now {
        if world.war.conflicts.at_war(c.seller, c.buyer) {
            c.owing = Fixed::ZERO;
            end_clause(world, &c, date);
            retire(&mut past, c);
            continue;
        }
        let closed_by: Vec<u16> = [(c.seller, c.buyer), (c.buyer, c.seller)]
            .into_iter()
            .filter(|&(by, on)| embargoed(world, by, on))
            .map(|(by, _)| by)
            .collect();
        if !closed_by.is_empty() {
            let value = c.quantity * price_of(world, goods, c.good);
            for by in closed_by {
                breach(world, &c, by, value, date, BreachCause::Undelivered);
            }
            end_clause(world, &c, date);
            retire(&mut past, c);
            continue;
        }
        if c.year < date.year
            && let Some(missing) = c.next_year(date.year, c.quantity, enough())
        {
            let value = missing * price_of(world, goods, c.good);
            breach(world, &c, c.seller, value, date, BreachCause::Undelivered);
        }
        contracts.push(c);
    }
    if date.day <= 7 {
        for c in contracts.iter_mut().chain(&mut past) {
            settle(world, c, date);
        }
    }
    let left = weeks_left(date);
    let due = (contracts.iter_mut())
        .map(|c| {
            let quantity = (c.owed + c.late - c.sent)
                .max(Fixed::ZERO)
                .mul_ratio(1, left);
            let held = held(world, c);
            if held {
                c.owed = (c.owed - quantity).max(Fixed::ZERO);
            }
            Lot {
                good: c.good,
                seller: c.seller,
                buyer: c.buyer,
                quantity: if held { Fixed::ZERO } else { quantity },
            }
        })
        .collect();
    for c in &contracts {
        let price = price_of(world, goods, c.good);
        let known = &mut world.supply.world_price;
        if let Err(i) = known.binary_search_by_key(&c.good, |x| x.0) {
            known.insert(i, (c.good, price));
        }
    }
    world.supply.due = due;
    world.supply.contracts = contracts;
    world.supply.past = past;
}

/// The world price of `good`: the last known of a good under contract; for another, the last
/// week's, or the base price in a week without free trade of it.
pub fn price_of(world: &GameWorld, goods: &Catalogue, good: GoodIx) -> Fixed {
    let g = usize::from(good);
    let known = &world.supply.world_price;
    match known.binary_search_by_key(&good, |x| x.0) {
        Ok(i) => known[i].1,
        Err(_) => free_price(&world.econ.markets, g).unwrap_or(goods.goods[g].base_price),
    }
}

/// [`week`], on Mondays.
pub struct SupplyWeek {
    pub goods: Arc<Catalogue>,
}

impl System<GameWorld> for SupplyWeek {
    type Changes = ();

    fn name(&self) -> &'static str {
        "supply-contracts"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Weekly(Weekday::Monday)
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::war::state::WAR)
            .write(crate::treaty_system::TREATIES)
            .write(crate::econ::week::ECON)
    }

    fn compute(&self, _ctx: &TickCtx, _world: &GameWorld) {}

    fn apply(&self, ctx: &TickCtx, _changes: (), world: &mut GameWorld) {
        week(world, &self.goods, ctx.date);
    }
}
