//! The exchange rate and foreign trade (`econ::exchange`, docs/trade.pt-BR.md, "O câmbio e o
//! comércio"; switches `exchange_moves_trade` and `balance_moves_exchange`): off, nothing is kept;
//! with every currency at parity the world is the same as without the rule; a cheap currency
//! exports more and improves its balance; the balance moves only the currencies that float; the money of
//! the world is conserved, and a save from before opens.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use bf_sim::data::GameData;
use bf_sim::econ::gold::{Regime, revalue};
use bf_sim::econ::payments::settle;
use bf_sim::game::{Session, Switches};
use bf_sim::save_format::{WORLD_MAGIC, WORLD_VERSION, decode_world, encode_world};
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

const BASE: &str = "trade_by_pair,payments_settle,gold_standard";

fn session(more: &str, hold: Option<(&str, i64)>) -> Session {
    let names = format!("{BASE}{more}");
    let mut rules = data().rules_with(Switches::shipped().with(&names).unwrap());
    if let Some((tag, at)) = hold {
        let x = rules.exchange.as_mut().expect("the rule is on");
        x.hold = Some((market(tag), Fixed::from_int(at)));
    }
    let start = Date::new(1925, 1, 1);
    Session::new(data().new_world(), 1925, start, 2, Some(rules))
}

fn market(tag: &str) -> usize {
    (data().countries.countries.iter())
        .position(|c| c.tag == tag)
        .unwrap()
}

#[test]
fn off_nothing_is_kept() {
    let mut s = session("", None);
    s.sim.run_until(Date::new(1925, 3, 2));
    assert!(s.world().exchange.is_empty());
    // Each switch needs the rules it reads.
    let alone = |name: &str| {
        let on = Switches::shipped().with(name).unwrap();
        data().rules_with(on).exchange
    };
    assert!(alone("balance_moves_exchange").is_none());
}

/// Every currency at parity (a rate that trade never follows): the world is the one without the
/// rule, to the unit, through three months of preferences.
#[test]
fn at_parity_nothing_changes() {
    let start = Date::new(1925, 1, 1);
    let world = |names: &str| {
        let mut rules = data().rules_with(Switches::shipped().with(names).unwrap());
        if let Some(x) = &mut rules.exchange {
            let mut def = (*x.def).clone();
            def.trade_weeks = 1_000_000_000;
            x.def = Arc::new(def);
        }
        let mut s = Session::new(data().new_world(), 1925, start, 2, Some(rules));
        s.sim.run_until(Date::new(1925, 4, 6));
        s.world().clone()
    };
    let (off, on) = (world(BASE), world(&format!("{BASE},exchange_moves_trade")));
    let hundred = Fixed::from_int(100);
    assert!(!on.exchange.real.is_empty() && on.exchange.real.iter().all(|r| *r == hundred));
    assert!(off.econ == on.econ);
}

#[test]
fn a_cheap_currency_exports_more_and_improves_its_balance() {
    let end = Date::new(1926, 1, 11);
    let year = |at: i64| {
        let mut s = session(",exchange_moves_trade", Some(("FRA", at)));
        s.sim.run_until(end);
        let l = s.world().payments.markets[market("FRA")].last_year;
        (l.exports, l.goods())
    };
    let (dear, cheap) = (year(80), year(125));
    assert!(cheap.0 > dear.0, "exports {cheap:?} against {dear:?}");
    assert!(cheap.1 > dear.1, "balance {cheap:?} against {dear:?}");
}

/// With both on: the pools keep their money, the net reserves of the world change only by new gold,
/// and the countries on gold keep their parity.
#[test]
fn money_is_conserved_and_gold_holds_its_parity() {
    let both = ",exchange_moves_trade,balance_moves_exchange";
    let mut s = session(both, None);
    let names = format!("{BASE}{both}");
    let rules = data().rules_with(Switches::shipped().with(&names).unwrap());
    let settles = rules.settle.clone().unwrap();
    let mut date = Date::new(1925, 1, 12);
    s.sim.run_until(date);
    let mut floated = 0;
    for _ in 0..30 {
        let next = Date::from_days(date.to_days() + 7);
        let w = s.world();
        let (mut reserves, mut gold_state) = (w.reserves.clone(), w.gold.clone());
        let before: Fixed = reserves.net().iter().copied().sum();
        let pools = settle(
            &settles,
            &w.econ.markets,
            &w.payments,
            &mut reserves,
            next.year,
        );
        assert_eq!(pools.iter().copied().sum::<Fixed>(), Fixed::ZERO, "{next}");
        assert_eq!(reserves.mismatch, Fixed::ZERO, "{next}");
        let gold: Fixed = reserves.record.iter().map(|r| r.week.gold).sum();
        let after: Fixed = reserves.net().iter().copied().sum();
        assert_eq!(after - before, gold, "{next}");
        for (gi, _) in (data().catalogue.goods.iter().enumerate()).filter(|(_, g)| g.tradable) {
            for m in &w.econ.markets {
                assert!(m.supply[gi] >= Fixed::ZERO, "{next}: good {gi}");
            }
        }
        s.sim.run_until(next);
        let w = s.world();
        // Then the foreign exchange in each currency that floated is worth its new rate.
        revalue(&mut gold_state, &mut reserves, &w.econ.markets);
        assert_eq!(w.reserves.markets, reserves.markets, "{next}");
        for (c, m) in w.gold.countries.iter().zip(&w.econ.markets) {
            match c.regime {
                Regime::Float => floated += 1,
                _ => assert_eq!(m.money.exchange_rate, c.parity, "{next}"),
            }
        }
        date = next;
    }
    assert!(floated > 0);
    // State: in the hash, and a reload goes on the same.
    let bytes = s.save("test", "exchange").unwrap();
    let mut back = Session::load(&bytes, 2, Some(rules)).unwrap();
    assert_eq!(back.state_hash(), s.state_hash());
    let later = Date::from_days(date.to_days() + 28);
    s.sim.run_until(later);
    back.sim.run_until(later);
    assert_eq!(back.state_hash(), s.state_hash());
}

/// A deficit weakens a currency that floats, against the same world with the rule and no push: the
/// slower return to the target is in both.
#[test]
fn the_balance_moves_the_currencies_that_float() {
    let end = Date::new(1926, 1, 4);
    let float = |push: bool| {
        let names = format!("{BASE},balance_moves_exchange");
        let mut rules = data().rules_with(Switches::shipped().with(&names).unwrap());
        let x = rules.exchange.as_mut().expect("the rule is on");
        if !push {
            let mut def = (*x.def).clone();
            def.push = 0;
            x.def = Arc::new(def);
        }
        let start = Date::new(1925, 1, 1);
        Session::new(data().new_world(), 1925, start, 2, Some(rules))
    };
    let (mut off, mut on) = (float(false), float(true));
    off.sim.run_until(end);
    on.sim.run_until(end);
    let (a, b) = (off.world(), on.world());
    assert!(b.exchange.real.is_empty() && !b.exchange.balance.is_empty());
    let mut seen = 0;
    for (mi, c) in b.gold.countries.iter().enumerate() {
        let float = |g: &bf_sim::econ::gold::GoldState| g.countries[mi].regime == Regime::Float;
        let m = &b.econ.markets[mi];
        let year = b.payments.markets[mi].year.reserve_flow();
        let share = year.to_f64_lossy() / m.gdp_last_year.to_f64_lossy().max(1.0);
        // Those that floated the whole year with a deficit above 3 % of GDP.
        if !(float(&a.gold) && float(&b.gold)) || share > -0.03 {
            continue;
        }
        seen += 1;
        let (was, is) = (
            a.econ.markets[mi].money.real_exchange(),
            m.money.real_exchange(),
        );
        assert!(is > was, "market {mi} ({c:?}): {is} against {was}");
    }
    assert!(seen > 0, "some floating country has a deficit");
}

/// A save of version 128 has no exchange state: the same bytes without the last field.
#[test]
fn a_save_from_before_opens() {
    let mut s = session("", None);
    s.sim.run_until(Date::new(1925, 2, 2));
    let w = s.world();
    let mut bytes = encode_world(w, None).unwrap();
    let v = WORLD_MAGIC.len();
    assert_eq!(bytes[v..v + 4], WORLD_VERSION.to_le_bytes());
    // Two empty lists.
    assert!(bytes.ends_with(&[0, 0]));
    bytes.truncate(bytes.len() - 2);
    bytes[v..v + 4].copy_from_slice(&128u32.to_le_bytes());
    let old = decode_world(&bytes).unwrap();
    assert!(old.exchange.is_empty());
    // Bytes and hash, not `==`: a played world also holds what is only shown and never saved.
    assert!(encode_world(&old, None).unwrap() == encode_world(w, None).unwrap());
    assert_eq!(
        laplace_schelling::hash_of(&old),
        laplace_schelling::hash_of(w)
    );
}
