//! The state sells levels of its own (`Switches::state_sales`, docs/economy.pt-BR.md, "Vender o que é
//! do Estado"), on the real scenario: the month's lot goes to the country's fund at the month's
//! price, what leaves the fund enters the treasury, the plant keeps its levels, and the lot waits
//! below the seller's floor, at a loss, without money and in a planned economy. With foreign
//! capital in the game what the country's fund leaves goes to the best price abroad, and the buyer
//! gets a stake in the plant.

use std::path::PathBuf;
use std::sync::Arc;

use bf_sim::data::GameData;
use bf_sim::econ::state_sales::{
    DEFAULT_FLOOR, Eyes, Hold, Reading, SaleRule, StateSalesMonth, YearSold, reaction,
};
use bf_sim::game::{GameCommand, GameWorld, Session};
use laplace_schelling::schedule::{System, TickCtx};
use laplace_schelling::{Date, Fixed};

/// Levels the state gets in the plant on sale.
const OWN: i64 = 24;

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.state_industry = true;
    d.switches.state_sales = on;
    d
}

fn rule(d: &GameData) -> SaleRule {
    SaleRule::new(
        Arc::clone(&d.catalogue),
        d.rules().tree.clone(),
        &d.switches,
    )
}

/// The world on 3 February 1925 with a French plant that would sell, twice [`OWN`] levels or
/// more and [`OWN`] of them the state's, and a fund with money: the session, region and kind.
fn case(d: &GameData) -> (Session, usize, u16) {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
    s.sim.run_until(Date::new(1925, 2, 3));
    let w = s.world();
    let fra = (w.countries.iter())
        .position(|(_, c)| c.tag == "FRA")
        .unwrap();
    let rule = rule(d);
    let eyes = Eyes::new(&rule, w, 1925);
    let (ri, kind) = (w.econ.regions.iter().enumerate())
        .filter(|(_, r)| usize::from(r.market) == fra)
        .find_map(|(ri, r)| {
            let pi = (0..r.plants.len()).find(|&pi| {
                let p = &r.plants[pi];
                let b = &d.catalogue.buildings[usize::from(p.kind)];
                let worth = || eyes.worth(ri, pi);
                p.levels >= 2 * OWN
                    && bf_sim::econ::industry::state_builds(b)
                    && r.plants.iter().filter(|q| q.kind == p.kind).count() == 1
                    && worth().price > worth().rebuild.mul_ratio(2, 10)
            })?;
            Some((ri, r.plants[pi].kind))
        })
        .expect("a French plant worth buying");
    let w = s.sim.world_mut();
    w.industry.add_state_level(ri, kind, OWN);
    w.econ.markets[fra].pool += Fixed::from_int(1_000_000_000);
    (s, ri, kind)
}

fn market(w: &GameWorld, ri: usize) -> usize {
    usize::from(w.econ.regions[ri].market)
}

fn read(d: &GameData, w: &GameWorld, ri: usize, kind: u16, floor: u16) -> Reading {
    let rule = rule(d);
    let eyes = Eyes::new(&rule, w, 1925);
    eyes.read(ri, kind, 2, floor, &eyes.purse())
}

fn month(d: &GameData, w: &mut GameWorld) {
    let ctx = TickCtx {
        date: Date::new(1925, 2, 9),
        tick: 1,
        seed: 7,
        stream: 0,
    };
    let sales = StateSalesMonth { rule: rule(d) };
    let sold = sales.compute(&ctx, w);
    sales.apply(&ctx, sold, w);
}

#[test]
fn a_twelfth_goes_each_month_and_the_money_only_changes_hands() {
    let d = data(true);
    let (mut s, ri, kind) = case(&d);
    let w = s.sim.world_mut();
    let mi = market(w, ri);
    w.state_sales
        .ask(mi as u16, ri as u32, kind, OWN, DEFAULT_FLOOR);
    let said = read(&d, w, ri, kind, DEFAULT_FLOOR);
    assert_eq!((said.goes, said.hold, said.own), (2, None, OWN));
    assert!(said.worth.price <= said.worth.rebuild && said.worth.price >= said.floor);
    let levels = w.econ.regions[ri].levels_of(kind);
    let (pool, treasury) = (w.econ.markets[mi].pool, w.econ.markets[mi].treasury);
    let line = w.econ.markets[mi].budget.state_sales;
    month(&d, w);
    let m = &w.econ.markets[mi];
    let paid = said.worth.price * 2;
    assert_eq!((pool - m.pool, m.treasury - treasury), (paid, paid));
    assert_eq!(m.budget.state_sales - line, paid);
    // The plant is whole: only the owner changed.
    assert_eq!(w.econ.regions[ri].levels_of(kind), levels);
    assert_eq!(w.industry.state_level(ri, kind), OWN - 2);
    let order = w.state_sales.of(ri as u32, kind).unwrap();
    assert_eq!((order.sold, order.received), (2, paid));
    // Eleven months more, at the same prices: done, and the order is gone.
    for _ in 0..11 {
        assert!(!w.state_sales.orders.is_empty());
        month(&d, w);
    }
    assert!(w.state_sales.orders.is_empty());
    assert_eq!(w.industry.state_level(ri, kind), 0);
    // The politics reads in January how much of its own the state sold.
    let sold = w.state_sales.sold_in(mi, 1925);
    assert!((1..=1000).contains(&sold));
    assert_eq!(w.state_sales.sold_in(mi, 1924), 0);
}

#[test]
fn the_lot_waits_and_the_reading_says_why() {
    let d = data(true);
    let (mut s, ri, kind) = case(&d);
    let w = s.sim.world_mut();
    let mi = market(w, ri);
    let hold = |w: &GameWorld, floor| read(&d, w, ri, kind, floor).hold;
    assert_eq!(hold(w, DEFAULT_FLOOR), None);
    // A floor above what it is worth.
    let worth = read(&d, w, ri, kind, 0).worth;
    if worth.price < worth.rebuild {
        assert_eq!(hold(w, 1000), Some(Hold::BelowFloor));
    }
    let pool = std::mem::replace(&mut w.econ.markets[mi].pool, Fixed::ZERO);
    assert_eq!(hold(w, DEFAULT_FLOOR), Some(Hold::NoMoney));
    // Nothing goes, and the order stays open.
    w.state_sales
        .ask(mi as u16, ri as u32, kind, OWN, DEFAULT_FLOOR);
    month(&d, w);
    assert_eq!(w.state_sales.of(ri as u32, kind).unwrap().sold, 0);
    w.econ.markets[mi].pool = pool;
    let idle = |w: &mut GameWorld, u| w.econ.regions[ri].plant_mut(kind).utilization = u;
    let used = w.econ.regions[ri].plant_mut(kind).utilization;
    idle(w, Fixed::ZERO);
    assert_eq!(hold(w, DEFAULT_FLOOR), Some(Hold::Loss));
    idle(w, used);
    let own = |w: &mut GameWorld, share| {
        for e in &mut w.econ.markets[mi].laws.effects {
            e.state_ownership = share;
        }
    };
    own(w, Fixed::from_ratio(1, 2));
    let half = read(&d, w, ri, kind, 0).worth;
    assert!(
        half.yearly < worth.yearly,
        "the law's part leaves the price"
    );
    own(w, Fixed::from_ratio(95, 100));
    assert_eq!(hold(w, DEFAULT_FLOOR), Some(Hold::Planned));
    own(w, Fixed::ZERO);
    w.industry.add_state_level(ri, kind, -OWN);
    assert_eq!(hold(w, DEFAULT_FLOOR), Some(Hold::NoLevel));
}

/// The order given by the player, and the state's levels after the months to 1 May.
fn played(on: bool, cancel: bool) -> (i64, bool) {
    let d = data(on);
    let (mut s, ri, kind) = case(&d);
    let sell = |levels| GameCommand::SellStateLevels {
        tag: "FRA".into(),
        region: ri as u32,
        kind,
        levels,
        floor: 0,
    };
    // More than there is: what there is.
    s.submit(sell(500));
    s.sim.run_until(Date::new(1925, 2, 11));
    eprintln!("sold by 11 February: {:?}", s.world().state_sales.orders);
    if cancel {
        s.submit(sell(0));
    }
    for month in 3..=4 {
        s.sim.run_until(Date::new(1925, month, 9));
        let w = s.world();
        let (mi, r) = (market(w, ri), read(&d, w, ri, kind, 0));
        let m = &w.econ.markets[mi];
        eprintln!(
            "{month}: {:?} goes {} at {} of {}, pool {}, promised {}",
            r.hold,
            r.goes,
            r.worth.price,
            r.worth.rebuild,
            m.pool,
            bf_sim::econ::monthly::committed(&d.catalogue, m, d.switches.construction_loop_fix),
        );
    }
    s.sim.run_until(Date::new(1925, 5, 1));
    let w = s.world();
    (
        w.industry.state_level(ri, kind),
        w.state_sales.of(ri as u32, kind).is_some(),
    )
}

#[test]
fn the_player_sells_and_takes_it_back() {
    // February, March and April sell two levels each.
    assert_eq!(played(true, false), (OWN - 6, true));
    assert_eq!(played(true, true), (OWN - 2, false));
    assert_eq!(played(false, false), (OWN, false));
}

#[test]
fn a_fund_from_abroad_buys_where_the_law_lets_it_and_the_sums_close() {
    let mut d = data(true);
    d.switches.foreign_flow = true;
    let (mut s, ri, kind) = case(&d);
    let w = s.sim.world_mut();
    let mi = market(w, ri);
    // Without money at home, only the others can buy.
    w.econ.markets[mi].pool = Fixed::ZERO;
    for (o, m) in w.econ.markets.iter_mut().enumerate() {
        if o != mi {
            m.pool += Fixed::from_int(1_000_000_000);
        }
    }
    let open = |w: &mut GameWorld, pull| {
        for e in &mut w.econ.markets[mi].laws.effects {
            e.foreign_investment = pull;
        }
    };
    open(w, Fixed::ZERO);
    let shut = read(&d, w, ri, kind, 0);
    assert_eq!((shut.goes, shut.hold), (0, Some(Hold::NoMoney)));
    assert!(shut.bids.iter().all(|b| usize::from(b.buyer) == mi));

    open(w, Fixed::ONE);
    let said = read(&d, w, ri, kind, 0);
    assert_eq!((said.goes, said.hold), (2, None));
    // The country's own fund is asked first, then the others by price.
    assert!(said.bids[1..].windows(2).all(|b| b[0].price >= b[1].price));
    assert!(said.bids[1..].iter().all(|b| usize::from(b.buyer) != mi));
    assert!(said.bids.iter().all(|b| b.price <= said.worth.rebuild));
    let paid: Fixed = said.bids.iter().map(|b| b.price * b.levels).sum();
    // The same buyer asks more, and pays less, where the law is harder on it.
    let first = said.bids.iter().find(|b| b.levels > 0).unwrap().buyer;
    let price = |r: &Reading| r.bids.iter().find(|b| b.buyer == first).map(|b| b.price);
    open(w, Fixed::from_ratio(1, 2));
    assert!(price(&read(&d, w, ri, kind, 0)) <= price(&said));
    open(w, Fixed::ONE);

    let pools = |w: &GameWorld| w.econ.markets.iter().map(|m| m.pool).sum::<Fixed>();
    let (funds, treasury) = (pools(w), w.econ.markets[mi].treasury);
    let held = w.foreign.foreign_levels(ri as u32, kind);
    let levels = w.econ.regions[ri].levels_of(kind);
    let came = |w: &GameWorld| (w.payments.markets.get(mi)).map_or(Fixed::ZERO, |p| p.year.fdi_in);
    let before = came(w);
    w.state_sales.ask(mi as u16, ri as u32, kind, OWN, 0);
    month(&d, w);
    assert_eq!(w.econ.markets[mi].treasury - treasury, paid);
    assert_eq!(funds - pools(w), paid);
    assert_eq!(came(w) - before, paid);
    assert_eq!(w.foreign.foreign_levels(ri as u32, kind) - held, 2);
    assert_eq!(w.industry.state_level(ri, kind), OWN - 2);
    assert_eq!(w.econ.regions[ri].levels_of(kind), levels);
}

#[test]
fn the_groups_weigh_the_sale_as_they_weigh_the_law() {
    let d = data(true);
    let politics = d.politics.clone().expect("the laws");
    let mut w = d.new_world();
    let c = (w.countries.iter())
        .position(|(_, c)| c.tag == "FRA")
        .unwrap();
    let group = |key: &str| {
        (politics.interest_groups.iter())
            .position(|g| g.key == key)
            .unwrap()
    };
    let n = politics.interest_groups.len();
    if w.politics.clout.len() <= c {
        w.politics.clout.resize(c + 1, Vec::new());
    }
    let mind = |w: &mut GameWorld, key: &str| {
        w.politics.clout[c] = vec![0; n];
        w.politics.clout[c][group(key)] = 1000;
        reaction(&politics, w, c, 1925)
    };
    assert_eq!(mind(&mut w, "business"), 0, "nothing sold");
    w.state_sales.years.push(YearSold {
        country: c as u16,
        year: 1925,
        share: Fixed::from_ratio(1, 2),
    });
    // Half of all it had, and one group that cares the most: half of the most there is.
    assert_eq!(mind(&mut w, "business"), 100);
    assert!(mind(&mut w, "officialdom") < 0);
}
