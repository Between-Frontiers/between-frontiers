//! What a supply contract changes before anyone signs it, what it is worth to each side, and the
//! contracts the AI proposes (switch `supply_contracts`; docs/trade.pt-BR.md, "Contratos de
//! fornecimento").
//!
//! - **The preview** ([`View::preview`]): the good is cleared twice on last week's output and
//!   demand, without the contract and with it, by the same functions as the week
//!   ([`GoodClearing`], [`close_good`]). It assumes today's output: no new plant is foreseen.
//! - **The value** ([`lines`]), the account's `ValueTerm::Trade`: only what changes against free
//!   trade counts. A contract at the world price that moves nothing is worth nothing.
//! - **The proposals** ([`offers`]), each January: a country short of a good looks for the seller
//!   that gains the most by promising it. Firm, a little over the world price, for some years: at
//!   the world price a seller that already sells all it has over gains nothing by a promise.

use std::sync::Arc;

use laplace_schelling::Fixed;
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use rayon::prelude::*;

use crate::econ::Catalogue;
use crate::econ::catalogue::GoodIx;
use crate::econ::customs::Duties;
use crate::econ::good_choice;
use crate::econ::supply::{Contracted, Deliveries, Lean, Lot};
use crate::econ::trade::Geography;
use crate::econ::week::{GoodBuffers, GoodClearing, PRICES, close_good};
use crate::game::GameWorld;
use crate::preference::Offer;
use crate::scenario::Tag;
use crate::supply_deal::{most, price_of};
use crate::treaty::{
    Clause, ClauseCatalogue, ClauseKind, Proposal, Side, SupplyMode, SupplyPrice, ValueTerm,
    present_value, side_members,
};

/// What a supply clause is read and priced with (`ClauseCatalogue::supply`): the same as the week's
/// trade.
#[derive(Clone, Debug)]
pub struct SupplyRules {
    pub goods: Arc<Catalogue>,
    pub geo: Option<Arc<Geography>>,
    /// The 1925 gaps, when the duties are collected (`Switches::customs_duties`).
    pub duties: Option<Arc<Duties>>,
    /// The pairs at war and those a blockade cuts do not trade (`Switches::war`).
    pub war_closes: bool,
    /// What the exchange rate does to trade (`Switches::exchange_moves_trade`).
    pub exchange: Option<crate::econ::exchange::ExchangeRules>,
}

/// DESIGN VALUE: what a country keeps of one more unit sold abroad, or of one unit it no longer
/// lacks, as `export_worth` in `data/diplomacy/preference.ron`.
fn kept_of_a_unit() -> Fixed {
    Fixed::from_ratio(3, 10)
}

/// DESIGN VALUE: the worth of an intention, as a share of the same contract signed firm.
fn intention_worth() -> Fixed {
    Fixed::from_ratio(1, 10)
}

/// DESIGN VALUE: the AI seeks a contract for a good its market finds less than this share of.
fn seeks_below() -> Fixed {
    Fixed::from_ratio(9, 10)
}

/// DESIGN VALUE: what the AI pays over the world price for the promise, as a share of it. The
/// buyer's treasury settles it with the seller's.
fn premium() -> Fixed {
    Fixed::from_ratio(1, 10)
}

/// DESIGN VALUES: the term and notice of the AI's proposals, years; how many sellers it weighs;
/// how many proposals the player hears a year.
const TERM_YEARS: u16 = 5;
const NOTICE_YEARS: u16 = 1;
const SELLERS_WEIGHED: usize = 3;
const TO_PLAYER: usize = 2;

/// DESIGN VALUE: the least a contract moves a year, as a share of what the player sold abroad in the
/// last year, or bought, to be worth a letter.
fn worth_a_letter() -> Fixed {
    Fixed::from_ratio(1, 100)
}

/// A contract on paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draft {
    pub good: GoodIx,
    pub seller: u16,
    pub buyer: u16,
    /// A year.
    pub quantity: Fixed,
    pub price: SupplyPrice,
    pub mode: SupplyMode,
}

/// A good in the market of one of the two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Home {
    /// Where the price goes while nothing else changes.
    pub price: Fixed,
    /// The share of what the home asks that it finds.
    pub met: Fixed,
    /// The same, in goods a year.
    pub found: Fixed,
    /// What leaves less what comes, a year.
    pub sold_abroad: Fixed,
}

/// Without the contract and with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    pub seller: (Home, Home),
    pub buyer: (Home, Home),
    /// What goes from the seller to the buyer a year, by free trade and by contracts.
    pub between: (Fixed, Fixed),
    /// What the contract itself sends a year.
    pub sent: Fixed,
    /// What the buyer's treasury pays the seller's a year at today's world price; negative, what
    /// the seller's pays.
    pub settled: Fixed,
}

/// A good one country could promise the other today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub good: GoodIx,
    /// The most it can promise a year (`supply_deal::most`), in whole units.
    pub most: Fixed,
    /// A first quantity: what the seller has left over and the buyer lacks, inside `most`.
    pub start: Fixed,
    /// The world price today.
    pub price: Fixed,
}

/// One clearing of a good.
struct Run {
    homes: (Home, Home),
    between: Fixed,
    /// The last lot of the list.
    sent: Fixed,
}

/// What every preview of a day reads, built once.
pub struct View<'w> {
    world: &'w GameWorld,
    rules: &'w SupplyRules,
    closed: Option<Vec<bool>>,
    prefs: Vec<Fixed>,
    import_factor: Option<Vec<Fixed>>,
    terms: Option<Vec<crate::econ::exchange::Terms>>,
}

impl<'w> View<'w> {
    pub fn new(world: &'w GameWorld, rules: &'w SupplyRules) -> Self {
        let econ = &world.econ;
        let nm = econ.markets.len();
        let closed = rules.geo.as_deref().and_then(|g| {
            let mut extra = world.tariffs.embargoes.clone();
            if rules.war_closes {
                extra.extend(crate::war::fight::war_pairs(world));
                extra.extend(crate::war::fight::blockaded_pairs(world));
            }
            g.closed_with(&crate::preference::this_year(world), nm, &extra)
        });
        let elasticity = Fixed::from_f64_lossy(f64::from(rules.goods.trade.customs.elasticity));
        let import_factor = (rules.duties.as_ref())
            .filter(|_| elasticity > Fixed::ZERO)
            .map(|d| {
                (econ.markets.iter().enumerate())
                    .map(|(mi, m)| crate::econ::customs::import_factor(d.rate(mi, m), elasticity))
                    .collect()
            });
        Self {
            world,
            rules,
            closed,
            prefs: crate::econ::trade::dense_flat(&econ.trade.pref, nm),
            import_factor,
            terms: (rules.exchange.as_ref()).map(|x| world.exchange.terms(&x.def, nm)),
        }
    }

    fn is_closed(&self, a: usize, b: usize) -> bool {
        let nm = self.world.econ.markets.len();
        self.closed.as_ref().is_some_and(|c| c[a * nm + b])
    }

    /// What `market` makes of `good` in a week and what its home asks.
    fn own(&self, market: usize, good: GoodIx) -> (Fixed, Fixed) {
        let (m, g) = (&self.world.econ.markets[market], usize::from(good));
        let x = m.crossing(g);
        (
            (m.supply[g] - x.came).max(Fixed::ZERO),
            (m.demand[g] - x.free - x.contract).max(Fixed::ZERO),
        )
    }

    /// Clears the good of `d` with the contracts and intentions in force, and `d` too when `with`.
    /// Left out: the habit of buyers whose tariff changed a short while ago (`arrival::Leanings`).
    fn run(&self, d: &Draft, with: bool) -> Run {
        let cat = &*self.rules.goods;
        let supply = &self.world.supply;
        let nm = self.world.econ.markets.len();
        let g = usize::from(d.good);
        // One good only: it is good 0 of these tables.
        let (own, asked): (Vec<Vec<Fixed>>, Vec<Fixed>) = (0..nm)
            .map(|mi| self.own(mi, d.good))
            .map(|(own, asked)| (vec![own], asked))
            .unzip();
        let firm = d.mode == SupplyMode::Firm;
        let mut due: Vec<Lot> = (supply.due.iter())
            .filter(|l| l.good == d.good)
            .map(|l| Lot { good: 0, ..*l })
            .collect();
        if with && firm {
            due.push(Lot {
                good: 0,
                seller: d.seller,
                buyer: d.buyer,
                quantity: d.quantity.mul_ratio(1, 52),
            });
        }
        let mut leans: Vec<Lean> = (supply.leans.iter())
            .filter(|l| l.good == d.good)
            .copied()
            .collect();
        let lean = Lean {
            good: d.good,
            seller: d.seller,
            buyer: d.buyer,
        };
        if with && !firm && !leans.contains(&lean) {
            leans.push(lean);
        }
        let closed = |a: usize, b: usize| self.is_closed(a, b);
        let delivered = Deliveries::of(&due, &own, closed);
        let left = delivered.home(&own);
        let contracts = Some(&delivered).filter(|d| d.moves(0));
        let clearing = GoodClearing {
            markets: nm,
            groups: crate::economy::BUILDING_GROUPS.len(),
            reach: Fixed::from_f64_lossy(f64::from(cat.trade.reach)),
            prefs: (&self.prefs, self.world.econ.trade.pref.len()),
            import_factor: self.import_factor.as_deref(),
            terms: self.terms.as_deref(),
            closed,
        };
        let mut buf = GoodBuffers::default();
        clearing.sides(&mut buf, 0, |mi| (left[mi][0], asked[mi]), contracts);
        let mut net = vec![Fixed::ZERO; nm];
        let (seller, buyer) = (usize::from(d.seller), usize::from(d.buyer));
        let mut between: Fixed = (delivered.lots(0))
            .filter(|l| (l.seller, l.buyer) == (d.seller, d.buyer))
            .map(|l| l.quantity)
            .sum();
        if !buf.sellers.is_empty() && !buf.buyers.is_empty() {
            let group = cat.good_group[g].map(usize::from);
            let by_good = (self.world.econ.trade.good_prices.get(g))
                .filter(|r| !r.is_empty())
                .map(|r| good_choice::leans(r, cat.trade.sigma));
            clearing.clear(
                &mut buf,
                0,
                group,
                contracts,
                (&leans, &|_| None, by_good.as_deref()),
            );
            for (s, &mi) in buf.sellers.iter().enumerate() {
                net[mi] -= buf.clear.exports[s];
            }
            for (b, &mi) in buf.buyers.iter().enumerate() {
                net[mi] += buf.clear.imports[b];
            }
            if let (Ok(s), Ok(b)) = (
                buf.sellers.binary_search(&seller),
                buf.buyers.binary_search(&buyer),
            ) {
                between += buf.clear.flow[s * buf.buyers.len() + b];
            }
        }
        let home = |mi: usize| {
            let c = delivered.at(mi, 0);
            let x = close_good(
                own[mi][0],
                asked[mi],
                net[mi],
                (c != Contracted::default()).then_some(&c),
            );
            Home {
                price: PRICES.target(cat.goods[g].base_price, x.supply, x.demand, || x.tension()),
                met: x.buy_ratio,
                found: asked[mi] * x.buy_ratio * 52,
                sold_abroad: (c.left - c.came - net[mi]) * 52,
            }
        };
        Run {
            homes: (home(seller), home(buyer)),
            between: between * 52,
            sent: match with && firm {
                true => (delivered.sent.lots.last()).map_or(Fixed::ZERO, |l| l.quantity * 52),
                false => Fixed::ZERO,
            },
        }
    }

    /// What `d` changes. `None` for a country without a market.
    pub fn preview(&self, d: &Draft) -> Option<Preview> {
        let nm = self.world.econ.markets.len();
        if usize::from(d.seller) >= nm || usize::from(d.buyer) >= nm || d.seller == d.buyer {
            return None;
        }
        let (without, with) = (self.run(d, false), self.run(d, true));
        let world = price_of(self.world, &self.rules.goods, d.good);
        Some(Preview {
            seller: (without.homes.0, with.homes.0),
            buyer: (without.homes.1, with.homes.1),
            between: (without.between, with.between),
            sent: with.sent,
            settled: with.sent * d.price.over(world),
        })
    }

    /// What `seller` can promise `buyer`: first the goods left over in one and lacking in the other,
    /// then by the money of the first quantity.
    pub fn choices(&self, seller: u16, buyer: u16) -> Vec<Choice> {
        let mut all: Vec<(bool, Fixed, Choice)> = (0..self.rules.goods.goods.len() as GoodIx)
            .filter_map(|good| {
                let (fits, c) = self.choice(seller, buyer, good)?;
                Some((fits, c.start * c.price, c))
            })
            .collect();
        all.sort_by_key(|(fits, money, c)| (!*fits, std::cmp::Reverse(*money), c.good));
        all.into_iter().map(|x| x.2).collect()
    }

    /// What `seller` can promise `buyer` of `good`, and whether one has it over and the other lacks
    /// it. `None` when nothing may be signed.
    fn choice(&self, seller: u16, buyer: u16, good: GoodIx) -> Option<(bool, Choice)> {
        let goods = &*self.rules.goods;
        let most = whole(most(self.world, goods, seller, buyer, good));
        if most < Fixed::ONE {
            return None;
        }
        let (made, asked) = self.own(usize::from(seller), good);
        let left = (made - asked).max(Fixed::ZERO) * 52;
        let (_, wanted) = self.own(usize::from(buyer), good);
        let met = self.world.econ.markets[usize::from(buyer)].buy_ratio[usize::from(good)];
        let lacks = wanted * (Fixed::ONE - met).max(Fixed::ZERO) * 52;
        let fits = whole(left.min(lacks).min(most));
        let start = match fits >= Fixed::ONE {
            true => fits,
            false => whole(most.mul_ratio(1, 10)).max(Fixed::ONE),
        };
        let price = price_of(self.world, goods, good);
        let choice = Choice {
            good,
            most,
            start,
            price,
        };
        Some((fits >= Fixed::ONE, choice))
    }

    /// The `n` countries that lack the most of what `who` has over of `good`, or, when it buys, that
    /// have over the most of what it lacks: the first quantity decides.
    pub fn partners(&self, who: u16, good: GoodIx, sells: bool, n: usize) -> Vec<(u16, Choice)> {
        let mut all: Vec<(u16, Choice)> = (0..self.world.econ.markets.len() as u16)
            .filter_map(|other| {
                let (seller, buyer) = if sells { (who, other) } else { (other, who) };
                let (fits, c) = self.choice(seller, buyer, good)?;
                fits.then_some((other, c))
            })
            .collect();
        all.sort_by_key(|(other, c)| (std::cmp::Reverse(c.start), *other));
        all.truncate(n);
        all
    }

    /// What `d` is worth a year to the seller and to the buyer, at base prices.
    pub fn yearly(&self, d: &Draft) -> (Fixed, Fixed) {
        let firm = Draft {
            mode: SupplyMode::Firm,
            ..*d
        };
        let Some(p) = self.preview(&firm) else {
            return (Fixed::ZERO, Fixed::ZERO);
        };
        let unit = self.rules.goods.goods[usize::from(d.good)].base_price * kept_of_a_unit();
        let found = |(before, after): (Home, Home)| after.found - before.found;
        let more = p.seller.1.sold_abroad - p.seller.0.sold_abroad;
        // What the seller sells more, less what its home finds less.
        let seller = (more + found(p.seller).min(Fixed::ZERO)) * unit + p.settled;
        let buyer = found(p.buyer) * unit - p.settled;
        match d.mode {
            SupplyMode::Firm => (seller, buyer),
            SupplyMode::Intention => (seller * intention_worth(), buyer * intention_worth()),
        }
    }
}

/// `x` without its decimals.
fn whole(x: Fixed) -> Fixed {
    Fixed::from_int(x.raw() / Fixed::ONE.raw())
}

fn index_of(world: &GameWorld, tag: &str) -> Option<u16> {
    let i = world.country_by_tag(tag)?.index();
    (i < world.econ.markets.len()).then_some(i as u16)
}

/// The supply clause `c` of `p` as a draft; `None` for another kind, an unknown good or a side that
/// is not one country.
pub fn draft_of(world: &GameWorld, rules: &SupplyRules, p: &Proposal, c: &Clause) -> Option<Draft> {
    let ClauseKind::Supply {
        good,
        quantity,
        price,
        mode,
    } = &c.kind
    else {
        return None;
    };
    let one = |side| match side_members(side, p)[..] {
        [t] => index_of(world, t),
        _ => None,
    };
    Some(Draft {
        good: rules.goods.good(good)?,
        seller: one(&c.giver)?,
        buyer: one(&c.receiver)?,
        quantity: *quantity,
        price: *price,
        mode: *mode,
    })
}

/// The lines of the supply clauses in `party`'s account of `p`: (clause, term, present value over
/// the term). Each clause is priced alone. What a side gains by a promise falls with the promises
/// the other broke, as any payment (`treaty::evaluate`). Empty with the switch off.
pub fn lines(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
    discount: Fixed,
) -> Vec<(usize, ValueTerm, Fixed)> {
    let mut out = Vec::new();
    let is_supply = |c: &Clause| matches!(c.kind, ClauseKind::Supply { .. });
    let Some(rules) = cat.supply.as_deref() else {
        return out;
    };
    let Some(me) = index_of(world, party).filter(|_| p.clauses.iter().any(is_supply)) else {
        return out;
    };
    let view = View::new(world, rules);
    let horizon = cat.weights.horizon_years;
    let years = p.term_years.unwrap_or(horizon).min(horizon);
    for (ci, c) in p.clauses.iter().enumerate() {
        let Some(d) = draft_of(world, rules, p, c) else {
            continue;
        };
        let (seller, buyer) = view.yearly(&d);
        let (yearly, other) = match me {
            m if m == d.seller => (seller, d.buyer),
            m if m == d.buyer => (buyer, d.seller),
            _ => continue,
        };
        let value = present_value(yearly, discount, years);
        out.push((ci, ValueTerm::Trade, value));
        let lost = value.max(Fixed::ZERO) * distrust(world, other);
        if lost > Fixed::ZERO {
            out.push((ci, ValueTerm::Trust, -lost));
        }
    }
    out
}

/// What the broken promises of `country` take from the worth of a new one, from 0 to 1.
fn distrust(world: &GameWorld, country: u16) -> Fixed {
    let i = usize::from(country);
    let gdp = world.econ.markets[i].gdp_last_year;
    let held = (world.countries.iter().nth(i))
        .and_then(|(_, c)| world.treaties.reputation.get(&c.tag))
        .map_or(Fixed::ZERO, |r| r.general);
    if gdp <= Fixed::ZERO {
        return Fixed::ZERO;
    }
    (held / gdp).clamp(Fixed::ZERO, Fixed::ONE)
}

/// A contract the AI would sign.
struct Found {
    draft: Draft,
    /// What the shortage costs the buyer a week, at base prices.
    shortage: Fixed,
    /// What the draft is worth a year to the seller and to the buyer.
    worth: (Fixed, Fixed),
}

/// The good whose shortage costs `buyer` the most, promised by the seller that gains the most.
fn seek(view: &View<'_>, buyer: u16) -> Option<Found> {
    let goods = &view.rules.goods;
    let b = usize::from(buyer);
    let lacks = |g: GoodIx| {
        let (_, asked) = view.own(b, g);
        asked * (Fixed::ONE - view.world.econ.markets[b].buy_ratio[usize::from(g)])
    };
    let (good, shortage) = (0..goods.goods.len() as GoodIx)
        .filter(|&g| {
            goods.goods[usize::from(g)].tradable
                && view.world.econ.markets[b].buy_ratio[usize::from(g)] < seeks_below()
        })
        .map(|g| (g, lacks(g) * goods.goods[usize::from(g)].base_price))
        .filter(|x| x.1 > Fixed::ZERO)
        // The first of the dearest.
        .reduce(|a, x| if x.1 > a.1 { x } else { a })?;
    let mut sellers: Vec<(Fixed, u16)> = (0..view.world.econ.markets.len())
        .filter(|&s| s != b && !view.is_closed(s, b))
        .map(|s| {
            let (own, asked) = view.own(s, good);
            (own - asked, s as u16)
        })
        .filter(|x| x.0 > Fixed::ZERO)
        .collect();
    sellers.sort_unstable_by_key(|&(spare, s)| (std::cmp::Reverse(spare), s));
    let need = lacks(good) * 52;
    (sellers.into_iter())
        .take(SELLERS_WEIGHED)
        .filter_map(|(spare, seller)| {
            let open = most(view.world, goods, seller, buyer, good);
            let quantity = need.min(spare * 52).min(open).to_int_floor();
            let draft = Draft {
                good,
                seller,
                buyer,
                quantity: Fixed::from_int(quantity),
                price: SupplyPrice::World {
                    discount: -premium(),
                },
                mode: SupplyMode::Firm,
            };
            let worth = (quantity > 0).then(|| view.yearly(&draft))?;
            (worth.0 > Fixed::ZERO && worth.1 > Fixed::ZERO).then_some(Found {
                draft,
                shortage,
                worth,
            })
        })
        .reduce(|a, x| if x.worth.0 > a.worth.0 { x } else { a })
}

/// `from` proposes `d` to `to`: one of them sells, the other buys.
fn proposal(goods: &Catalogue, d: &Draft, from: &str, to: &str, from_sells: bool) -> Proposal {
    let (giver, receiver) = match from_sells {
        true => (Side::Senior, Side::Junior),
        false => (Side::Junior, Side::Senior),
    };
    Proposal {
        side_a: vec![from.to_owned()],
        side_b: vec![to.to_owned()],
        clauses: vec![Clause {
            kind: ClauseKind::Supply {
                good: goods.goods[usize::from(d.good)].key.clone(),
                quantity: d.quantity,
                price: d.price,
                mode: d.mode,
            },
            giver,
            receiver,
            until: None,
            note: None,
        }],
        term_years: Some(TERM_YEARS),
        notice_years: NOTICE_YEARS,
    }
}

/// The contracts of this January: at most one sought by country, and at most [`TO_PLAYER`] asked
/// of the player, those it gains the most by. Who is short asks, unless it is the player: then the
/// seller offers.
pub fn offers(cat: &ClauseCatalogue, world: &GameWorld) -> Vec<Offer> {
    let Some(rules) = cat.supply.as_deref() else {
        return Vec::new();
    };
    let view = View::new(world, rules);
    let goods = &rules.goods;
    let tags: Vec<Tag> = world.countries.iter().map(|(_, c)| c.tag.clone()).collect();
    let player = (world.countries.iter())
        .position(|(id, _)| Some(id) == world.player)
        .map(|i| i as u16);
    let mut found: Vec<Found> = (0..world.econ.markets.len() as u16)
        .into_par_iter()
        .filter_map(|b| seek(&view, b))
        .collect();
    // The worst shortage is served first: two buyers may want the same seller.
    found.sort_by_key(|f| (std::cmp::Reverse(f.shortage), f.draft.buyer));
    let mut taken: Vec<Lot> = Vec::new();
    let mut signed = Vec::new();
    let mut asked: Vec<(Fixed, Offer)> = Vec::new();
    for f in found {
        let d = f.draft;
        let before: Fixed = (taken.iter())
            .filter(|l| (l.good, l.seller) == (d.good, d.seller))
            .map(|l| l.quantity)
            .sum();
        if before + d.quantity > most(world, goods, d.seller, d.buyer, d.good) {
            continue;
        }
        let from_sells = player == Some(d.buyer);
        let (from, to) = match from_sells {
            true => (d.seller, d.buyer),
            false => (d.buyer, d.seller),
        };
        let to_player = player == Some(to);
        if to_player && !worth_writing(world, goods, &d, from_sells) {
            continue;
        }
        let (from, to) = (&tags[usize::from(from)], &tags[usize::from(to)]);
        let p = proposal(goods, &d, from, to, from_sells);
        let gains = |t: &str| crate::treaty_table::account(world, cat, &p, t).total > Fixed::ZERO;
        if !gains(from) || !gains(to) {
            continue;
        }
        taken.push(Lot {
            good: d.good,
            seller: d.seller,
            buyer: d.buyer,
            quantity: d.quantity,
        });
        let offer = Offer {
            from: from.clone(),
            to: to.clone(),
            proposal: p,
            to_player,
        };
        match to_player {
            true => asked.push((if from_sells { f.worth.1 } else { f.worth.0 }, offer)),
            false => signed.push(offer),
        }
    }
    asked.sort_by_key(|a| std::cmp::Reverse(a.0));
    asked.truncate(TO_PLAYER);
    signed.extend(asked.into_iter().map(|a| a.1));
    signed
}

/// Whether `d` is large enough to ask the player: against what it bought in the last year when it
/// `buys`, else what it sold.
fn worth_writing(world: &GameWorld, goods: &Catalogue, d: &Draft, buys: bool) -> bool {
    let trade = &world.econ.trade;
    let year: Fixed = (0..usize::from(trade.n))
        .map(|i| match buys {
            true => trade.exports(i, usize::from(d.buyer)),
            false => trade.exports(usize::from(d.seller), i),
        })
        .sum();
    d.quantity * goods.goods[usize::from(d.good)].base_price >= year * worth_a_letter()
}

/// The January step, after the agreements whose term ran out have ended.
pub struct SupplyOffers {
    pub clauses: Arc<ClauseCatalogue>,
}

impl System<GameWorld> for SupplyOffers {
    type Changes = Vec<Offer>;

    fn name(&self) -> &'static str {
        "supply-offers"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 7 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .read(crate::war::state::WAR)
            .read(crate::treaty_system::TREATIES)
            .read(crate::borders::op::BORDERS)
            .write(crate::treaty_system::TREATIES)
            .write(crate::econ::week::ECON)
            .write(crate::borders::op::BORDERS)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        match ctx.date.month {
            1 => offers(&self.clauses, world),
            _ => Vec::new(),
        }
    }

    fn apply(&self, ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        for o in changes {
            let cat = &self.clauses;
            if let Some(id) =
                crate::treaty_table::put(world, cat, &o.from, &o.to, o.proposal, ctx.date)
                && !o.to_player
            {
                crate::treaty_table::sign_now(world, cat, id, ctx.date);
            }
        }
    }
}
