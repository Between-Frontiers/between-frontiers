//! What a supply contract sends leaves the seller whole and reaches the buyer, ahead of free
//! trade, and neither goods nor money are made or lost (`econ::supply`, switch `supply_contracts`,
//! docs/trade.pt-BR.md, "Contratos de fornecimento").

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::econ::supply::{Lot, free_price};
use bf_sim::econ::week::{margin_transfers, trade_back};
use bf_sim::game::{GameWorld, Session, Switches};
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn at(w: &GameWorld, tag: &str) -> u16 {
    w.country_by_tag(tag).unwrap().index() as u16
}

fn good(key: &str) -> usize {
    usize::from(data().catalogue.good(key).unwrap())
}

/// The game after `weeks` weeks of 1925 with `due` sent in the last of them only: the weeks before
/// it are the same with and without contracts.
fn week_with(on: bool, weeks: i32, due: &[Lot]) -> Session {
    let switches = Switches {
        supply_contracts: on,
        ..Switches::shipped()
    };
    week_under(switches, weeks, due)
}

fn week_under(switches: Switches, weeks: i32, due: &[Lot]) -> Session {
    let d = data();
    let rules = d.rules_with(switches);
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    // `run_until` stops before the day it is given; the week closes on Mondays.
    let monday = Date::new(1925, 1, 5).to_days() + 7 * i64::from(weeks - 1);
    s.sim.run_until(Date::from_days(monday));
    s.sim.world_mut().supply.due = due.to_vec();
    s.sim.run_until(Date::from_days(monday + 1));
    s
}

/// The seller of `g` with the most to spare in free trade, and the buyer that seeks the most.
fn ends(w: &GameWorld, g: usize) -> (u16, u16) {
    let by = |sign: i64| {
        let m = w.econ.markets.iter().enumerate();
        m.max_by_key(|(_, m)| m.net_import[g] * sign).unwrap().0 as u16
    };
    (by(-1), by(1))
}

fn lot(g: usize, seller: u16, buyer: u16, quantity: Fixed) -> Lot {
    Lot {
        good: g as u16,
        seller,
        buyer,
        quantity,
    }
}

fn close(a: Fixed, b: Fixed) -> bool {
    (a - b).abs() <= Fixed::from_ratio(1, 10) + a.abs().max(b.abs()) / 1000
}

/// The goods of every market add up, and trade leaves its money where it was. A good that clears
/// state by state (`econ::local`) has no single share for the whole market: it is left out of the
/// home's side of the count.
fn conserves(w: &GameWorld) {
    let cat = &data().catalogue;
    for g in 0..cat.goods.len() {
        let net: Fixed = w.econ.markets.iter().map(|m| m.net_import[g]).sum();
        assert!(net.abs() <= Fixed::from_ratio(1, 10), "good {g}: {net}");
        if !cat.goods[g].tradable {
            continue;
        }
        for m in &w.econ.markets {
            let x = m.crossing(g);
            // What the home used and what left are what was sold of what there was.
            let used = (m.demand[g] - x.contract) * m.buy_ratio[g] + x.contract;
            let sold = m.supply[g] * m.sell_ratio[g];
            // A share is held to a thousandth.
            let slack = (m.demand[g] + m.supply[g]) / 500 + Fixed::ONE;
            assert!(
                (used - sold).abs() <= slack,
                "{}: {used} used, {sold} sold",
                cat.goods[g].key
            );
            assert!(x.contract <= m.supply[g], "it sends no more than it has");
        }
    }
    let t = margin_transfers(cat, &w.econ.markets);
    for (m, t) in w.econ.markets.iter().zip(t) {
        let own: Fixed = (0..cat.goods.len()).map(|g| trade_back(m, g)).sum();
        assert_eq!(own, t);
    }
}

#[test]
fn without_a_contract_the_week_is_the_same_bit_by_bit() {
    let (off, on) = (week_with(false, 3, &[]), week_with(true, 3, &[]));
    assert_eq!(off.state_hash(), on.state_hash());
    // And a contract with the switch off sends nothing.
    let w = off.world();
    let (g, (s, b)) = (good("coal"), ends(w, good("coal")));
    let idle = week_with(false, 3, &[lot(g, s, b, Fixed::ONE)]);
    assert_eq!(idle.world().econ.markets, w.econ.markets);
}

#[test]
fn a_contract_smaller_than_the_free_flow_hardly_moves_trade() {
    let free = week_with(true, 3, &[]);
    let g = good("coal");
    let (s, b) = ends(free.world(), g);
    let sells = |w: &GameWorld| -w.econ.markets[usize::from(s)].net_import[g];
    let q = sells(free.world()) / 100;
    assert!(q > Fixed::ZERO);
    let with = week_with(true, 3, &[lot(g, s, b, q)]);
    let w = with.world();
    conserves(w);
    assert_eq!(w.supply.sent, vec![q]);
    let (before, after) = (sells(free.world()), sells(w));
    assert!(
        (after - before).abs() <= before / 100,
        "sold {before}, {after} with it"
    );
}

#[test]
fn a_contract_larger_than_the_surplus_leaves_whole_and_the_shortage_stays_at_home() {
    let free = week_with(true, 3, &[]);
    let g = good("coal");
    let (s, b) = ends(free.world(), g);
    let (si, bi) = (usize::from(s), usize::from(b));
    let home = &free.world().econ.markets[si];
    // All it sold abroad and a tenth of what it had for its own.
    let q = -home.net_import[g] + home.supply[g] / 10;
    let with = week_with(true, 3, &[lot(g, s, b, q)]);
    let w = with.world();
    conserves(w);
    let (seller, buyer) = (&w.econ.markets[si], &w.econ.markets[bi]);
    assert_eq!(seller.crossing(g).contract, q, "it leaves whole");
    assert_eq!(buyer.contracted(g).came, q);
    assert!(seller.buy_ratio[g] < home.buy_ratio[g], "home goes short");
    assert!(seller.price[g] > home.price[g], "and pays more");
    let was = &free.world().econ.markets[bi];
    assert!(buyer.price[g] <= was.price[g], "the buyer's is no dearer");
    // The buyer sells abroad no more than it did.
    assert!(buyer.crossing(g).free <= was.crossing(g).free);
}

#[test]
fn a_seller_left_short_buys_of_others_and_both_are_seen() {
    let free = week_with(true, 3, &[]);
    let g = good("coal");
    let (s, b) = ends(free.world(), g);
    // A buyer of coal that promises coal: it delivers and imports in the same week.
    let q = free.world().econ.markets[usize::from(b)].supply[g] / 10;
    let other = (0..free.world().econ.markets.len() as u16)
        .filter(|&m| m != s && m != b)
        .max_by_key(|&m| free.world().econ.markets[usize::from(m)].net_import[g])
        .unwrap();
    let with = week_with(true, 3, &[lot(g, b, other, q)]);
    let w = with.world();
    conserves(w);
    let m = &w.econ.markets[usize::from(b)];
    let x = m.crossing(g);
    assert_eq!(x.contract, q);
    assert!(x.came > Fixed::ZERO, "it still buys abroad");
    assert!(close(m.net_import[g], x.came - x.contract));
    // The world price sees only who sold freely.
    let p = free_price(&w.econ.markets, g).unwrap();
    assert_eq!(w.supply.price_of(g as u16, Fixed::ZERO), p);
}

/// With the tariff and the exchange rate in the prices (`arrival_price`), what a delivery moves is
/// still paid once: in every market the buyers pay what the sellers get and the fund keeps.
#[test]
fn a_contract_under_the_price_of_arrival_makes_no_money() {
    let names = "supply_contracts,trade_by_pair,customs_duties,payments_settle,gold_standard,\
                 exchange_moves_trade,arrival_price";
    let switches = || Switches::shipped().with(names).unwrap();
    let g = good("coal");
    let free = week_under(switches(), 3, &[]);
    let (s, b) = ends(free.world(), g);
    let q = -free.world().econ.markets[usize::from(s)].net_import[g] / 2;
    let with = week_under(switches(), 3, &[lot(g, s, b, q)]);
    let w = with.world();
    conserves(w);
    let mut parted = 0;
    for i in [s, b] {
        let m = &w.econ.markets[usize::from(i)];
        let x = m.crossing(g);
        parted += usize::from(m.price[g] != m.clearing_price(g));
        let bought = (m.demand[g] - x.free - x.contract) * m.buy_ratio[g];
        let sold = (m.supply[g] - x.came) * m.sell_ratio[g];
        let kept = bought * m.price[g] - sold * m.seller_price(g);
        let back = trade_back(m, g);
        // The shares are held to a thousandth.
        let slack = (bought + sold) * m.price[g] / 250 + Fixed::ONE;
        assert!((kept - back).abs() <= slack, "{kept} kept, {back} back");
    }
    assert!(parted > 0, "the buyer pays a duty");
}

#[test]
fn two_contracts_of_a_good_share_what_the_seller_has() {
    let free = week_with(true, 3, &[]);
    let w = free.world();
    let g = good("coal");
    let (s, b) = ends(w, g);
    let c = (0..w.econ.markets.len() as u16)
        .find(|&m| m != s && m != b)
        .unwrap();
    // Its output is what it had less what came to it.
    let m = &w.econ.markets[usize::from(s)];
    let made = m.supply[g] - m.crossing(g).came;
    let with = week_with(true, 3, &[lot(g, s, b, made * 2), lot(g, s, c, made)]);
    let w = with.world();
    conserves(w);
    let sent = &w.supply.sent;
    assert!(close(sent[0], sent[1] * 2), "{} and {}", sent[0], sent[1]);
    assert!(sent[0] + sent[1] <= made + Fixed::ONE);
}

#[test]
fn goods_swapped_under_contract_go_both_ways() {
    let free = week_with(true, 3, &[]);
    let w = free.world();
    let (g, h) = (good("coal"), good("grain"));
    let (a, b) = (at(w, "USA"), at(w, "GBR"));
    let part = |m: u16, g: usize| w.econ.markets[usize::from(m)].supply[g] / 100;
    let due = [lot(g, a, b, part(a, g)), lot(h, b, a, part(b, h))];
    let with = week_with(true, 3, &due);
    let w = with.world();
    conserves(w);
    assert_eq!(w.supply.sent, vec![due[0].quantity, due[1].quantity]);
}
