//! The seller gets what the buyer paid (`econ::sales`, `Switches::seller_gets_what_was_paid`):
//! off, the world holds nothing of it; on, no country has money that no sale explains, read from
//! the balances, and the treasury's remainder stays the size of a rounding.

#[path = "common/old_war.rs"]
mod old_war;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{Session, Switches};
use bf_sim::save_format::{
    WORLD_MAGIC, WORLD_VERSION, decode_world, encode_world, encode_world_postcard,
};
use laplace_schelling::hash::hash_of;
use laplace_schelling::{Date, Fixed};
use old_war::before_126;

const SWITCH: &str = "seller_gets_what_was_paid";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| GameData::load(&root()).unwrap())
}

fn session(switches: Switches) -> Session {
    let d = data();
    Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules_with(switches)),
    )
}

/// Every week of the first months: nothing but last digits unexplained in the balances of any
/// country, and no good settled apart that weighs with more than 0.25 % of what was paid left to
/// the treasury. It weighs when more than a thousandth of the country's money was paid for it. The
/// other goods can pass that limit where little of the demand is met (`docs/economy.pt-BR.md`).
fn closes(switches: Switches) -> Session {
    let rules = data().rules_with(switches);
    // The goods settled apart from the country's market: the ones the rule pays by their buyers.
    let apart: Vec<usize> = [&rules.catalogue.local, &rules.catalogue.split]
        .into_iter()
        .flatten()
        .map(|g| usize::from(*g))
        .collect();
    assert!(!apart.is_empty());
    let mut s = session(switches);
    let mut weeks = 0;
    let mut last = Vec::new();
    for day in 0..150 {
        s.sim.step();
        let w = s.world();
        if w.sales.is_empty() || w.sales.rounding == last {
            continue;
        }
        last.clone_from(&w.sales.rounding);
        weeks += 1;
        // At most one last digit lost by each group and each plant paid.
        let mut payees = vec![0i64; w.econ.markets.len()];
        for r in &w.econ.regions {
            payees[r.market as usize] += (r.pops.len() + r.plants.len()) as i64;
        }
        for (mi, crumbs) in w.sales.crumbs.iter().enumerate() {
            assert!(
                crumbs.abs() <= Fixed::from_raw(payees[mi]),
                "day {day}, market {mi}: {crumbs} no line explains, {} paid",
                payees[mi]
            );
        }
        let money = bf_sim::econ::sales::balances(&w.econ.regions, &w.econ.markets);
        for (mi, book) in w.sales.book.iter().enumerate() {
            for (g, sale) in book.iter().enumerate() {
                if !apart.contains(&g) || sale.paid * 1000 <= money[mi] {
                    continue;
                }
                let left = (sale.paid - sale.got).abs();
                assert!(
                    left * 400 <= sale.paid,
                    "day {day}, market {mi}, good {g}: paid {}, got {}",
                    sale.paid,
                    sale.got
                );
            }
        }
    }
    assert!(weeks >= 20, "only {weeks} weeks seen");
    s
}

#[test]
fn off_nothing_is_kept() {
    let mut s = session(Switches::shipped());
    s.sim.run_until(Date::new(1925, 3, 1));
    assert!(s.world().sales.is_empty());
}

#[test]
fn on_the_week_makes_and_destroys_no_money() {
    let s = closes(Switches::shipped().with(SWITCH).unwrap());
    let w = s.world();
    let back = decode_world(&encode_world(w, None).unwrap()).unwrap();
    assert_eq!(back.sales, w.sales);
    assert_eq!(hash_of(&back), hash_of(w));
}

#[test]
fn with_the_profile_rd1_too() {
    let names = GameData::profile(&root().join("data"), "rd1").unwrap();
    let switches = Switches::shipped().with(&names).unwrap();
    closes(switches.with(SWITCH).unwrap());
}

/// A plant plans with one price by good: were a building to buy the good it sells, it would plan
/// its purchase at what sellers get.
#[test]
fn no_building_buys_the_good_it_sells_apart() {
    let rules = data().rules_with(Switches::shipped());
    let cat = &rules.catalogue;
    for b in &cat.buildings {
        for (g, _) in b.methods.iter().flat_map(|m| &m.outputs) {
            if cat.local.contains(g) || cat.split.contains(g) {
                let buys = b.methods.iter().flat_map(|m| &m.inputs);
                assert!(buys.into_iter().all(|(i, _)| i != g), "{}", b.key);
            }
        }
    }
}

/// A save of version 111 has every field but the last, whose two lists are empty.
#[test]
fn a_save_of_111_opens() {
    let w = data().new_world();
    let mut b = before_126(&w, encode_world_postcard(&w, None).unwrap());
    let at = WORLD_MAGIC.len();
    assert_eq!(b[at..at + 4], WORLD_VERSION.to_le_bytes());
    for _ in 0..2 {
        assert_eq!(b.pop(), Some(0));
    }
    b[at..at + 4].copy_from_slice(&111u32.to_le_bytes());
    assert_eq!(decode_world(&b).unwrap(), w);
}
