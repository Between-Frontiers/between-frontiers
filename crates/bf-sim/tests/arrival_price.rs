//! The price of arrival (`econ::arrival`, docs/trade.pt-BR.md, section 18; switch
//! `arrival_price`): off, nothing is kept; without a tariff and at parity the world is the one
//! without the rule; no week makes or destroys money, under high tariffs and with currencies off
//! parity; a tariff taken off a good makes that good cheaper and a lasting currency shock fades.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use bf_sim::data::GameData;
use bf_sim::econ::arrival::surplus;
use bf_sim::econ::customs::Duties;
use bf_sim::econ::gold::Regime;
use bf_sim::game::{GameCommand, Rules, Session, Switches};
use bf_sim::save_format::{decode_world, encode_world};
use laplace_schelling::hash::hash_of;
use laplace_schelling::{Date, Fixed};

const BASE: &str = "trade_by_pair,customs_duties,payments_settle,gold_standard";
const FX: &str = ",exchange_moves_trade";
const D: &str = ",arrival_price";
const PAID: &str = ",seller_gets_what_was_paid";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| GameData::load(&root()).unwrap())
}

fn rules(names: &str) -> Rules {
    data().rules_with(Switches::shipped().with(names).unwrap())
}

fn open(rules: Rules) -> Session {
    let start = Date::new(1925, 1, 1);
    Session::new(data().new_world(), 1925, start, 2, Some(rules))
}

fn session(more: &str) -> Session {
    open(rules(&format!("{BASE}{more}")))
}

fn market(tag: &str) -> usize {
    (data().countries.countries.iter())
        .position(|c| c.tag == tag)
        .unwrap()
}

fn good(key: &str) -> usize {
    (data().catalogue.goods.iter())
        .position(|g| g.key == key)
        .unwrap()
}

fn fix(s: &mut Session, tag: &str, goods: Vec<u16>, per_mille: u16) {
    s.submit(GameCommand::SetGoodsTariff {
        tag: tag.into(),
        goods,
        per_mille: Some(per_mille),
    });
}

#[test]
fn off_nothing_is_kept() {
    let mut s = session("");
    fix(&mut s, "ARG", vec![good("coal") as u16], 0);
    s.sim.run_until(Date::new(1925, 3, 2));
    let w = s.world();
    assert!(w.exchange.is_empty());
    assert!(w.econ.markets.iter().all(|m| m.arrival.is_empty()));
}

/// D2: no tariff anywhere and every currency at parity.
#[test]
fn with_no_tariff_at_parity_nothing_changes() {
    let world = |more: &str| {
        let mut r = rules(&format!("{BASE}{more}"));
        let free = Duties {
            offset: vec![Fixed::from_int(-10); data().countries.countries.len()],
        };
        r.duties = Some(Arc::new(free));
        let mut s = open(r);
        s.sim.run_until(Date::new(1925, 4, 6));
        s.world().clone()
    };
    let (off, on) = (world(""), world(D));
    assert!(on.exchange.arrival.is_empty());
    assert!(off.econ == on.econ);
}

/// D3: every tariff at 100 % and the currencies off parity on both sides. In every week no money
/// goes unexplained, and what the treasury takes for the sales to close stays a rounding: at most
/// twice the one without the rule and below a thousandth of the sales.
#[test]
fn no_week_makes_or_destroys_money() {
    let all: Vec<u16> = (0..data().catalogue.goods.len() as u16)
        .filter(|g| data().catalogue.goods[usize::from(*g)].tradable)
        .collect();
    let start = |more: &str| {
        let mut s = session(&format!("{FX}{PAID}{more}"));
        for c in &data().countries.countries {
            fix(&mut s, &c.tag, all.clone(), 1000);
        }
        let n = data().countries.countries.len();
        s.sim.world_mut().exchange.real = (0..n)
            .map(|mi| Fixed::from_int([70, 100, 150][mi % 3]))
            .collect();
        s
    };
    // By week: the remainder and the sales of the world.
    let weeks = |mut s: Session| {
        let mut out: Vec<(f64, f64)> = Vec::new();
        let mut last = Vec::new();
        for day in 0..150 {
            s.sim.step();
            let w = s.world();
            if w.sales.is_empty() || w.sales.rounding == last {
                continue;
            }
            last.clone_from(&w.sales.rounding);
            let mut payees = vec![0i64; w.econ.markets.len()];
            for r in &w.econ.regions {
                payees[usize::from(r.market)] += (r.pops.len() + r.plants.len()) as i64;
            }
            for (mi, crumbs) in w.sales.crumbs.iter().enumerate() {
                assert!(
                    crumbs.abs() <= Fixed::from_raw(payees[mi]),
                    "day {day}, market {mi}: {crumbs} no line explains"
                );
            }
            let left = last.iter().map(|r| r.abs().to_f64_lossy()).sum();
            let paid = w.sales.book.iter().flatten();
            out.push((left, paid.map(|x| x.paid.to_f64_lossy()).sum()));
        }
        (out, s)
    };
    let ((off, _), (on, s)) = (weeks(start("")), weeks(start(D)));
    assert!(on.len() >= 20 && on.len() == off.len());
    for (i, (a, b)) in off.iter().zip(&on).enumerate() {
        println!(
            "week {i}: remainder {:.6} against {:.6} of the sales",
            b.0 / b.1,
            a.0 / a.1
        );
    }
    for (i, (a, b)) in off.iter().zip(&on).enumerate() {
        assert!(b.0 < 0.001 * b.1, "week {i}: {b:?}");
        assert!(b.0 <= 2.0 * a.0, "week {i}: {b:?} against {a:?}");
    }
    // The three prices did part, both ways.
    let markets = &s.world().econ.markets;
    let parted = |f: fn(&i32) -> bool| markets.iter().any(|m| m.arrival.got.iter().any(f));
    assert!(parted(|v| *v > 0) && parted(|v| *v < 0));
    assert!(
        (markets.iter()).any(|m| m.arrival.paid.iter().any(|v| *v > 200)),
        "a tariff of 100 % reaches some price"
    );
    // State: saved and in the hash, and a reload goes on the same.
    let w = s.world();
    let back = decode_world(&encode_world(w, None).unwrap()).unwrap();
    assert!(!back.exchange.arrival.is_empty());
    assert!(back.econ == w.econ);
    assert_eq!(hash_of(&back), hash_of(w));
}

#[test]
fn a_reload_goes_on_the_same() {
    let names = format!("{BASE}{FX}{D}");
    let mut s = session(&format!("{FX}{D}"));
    fix(&mut s, "ARG", vec![good("coal") as u16], 0);
    s.sim.run_until(Date::new(1925, 3, 11));
    let bytes = s.save("test", "arrival").unwrap();
    let mut back = Session::load(&bytes, 2, Some(rules(&names))).unwrap();
    assert_eq!(back.state_hash(), s.state_hash());
    let later = Date::new(1925, 5, 4);
    s.sim.run_until(later);
    back.sim.run_until(later);
    assert_eq!(back.state_hash(), s.state_hash());
}

/// The account of every good of every market, week by week for a year, with tariffs doubled and
/// currencies off parity: what the buyers paid over the clearing price is the duty, what the
/// exchange rate added, and what the makers at home got.
#[test]
fn the_account_closes_good_by_good() {
    let mut s = session(&format!("{FX}{D}"));
    fix(&mut s, "BRA", vec![good("coal") as u16], 600);
    let n = data().countries.countries.len();
    s.sim.world_mut().exchange.real = (0..n)
        .map(|mi| Fixed::from_int([80, 100, 125][mi % 3]))
        .collect();
    let (mut lines, mut protected) = (0, 0);
    for week in 0..52 {
        s.sim.run_until(Date::from_days(
            Date::new(1925, 1, 5).to_days() + 7 * (week + 1),
        ));
        for (mi, m) in s.world().econ.markets.iter().enumerate() {
            for (g, c) in m.arrival.crossed.iter().enumerate() {
                let p = m.clearing_price(g).to_f64_lossy();
                let left = surplus(m, g).to_f64_lossy();
                let due = (c.duty + c.dearer - c.premium).to_f64_lossy();
                let traded = (m.demand[g] + m.supply[g]).to_f64_lossy();
                // Half a thousandth of each side, and the last digit of three prices.
                let room = traded * (p * 0.0005 + 0.003) + 0.01;
                assert!(
                    (left - due).abs() <= room,
                    "week {week}, market {mi}, good {g}: {left} against {due}"
                );
                lines += usize::from(c.duty != Fixed::ZERO);
                protected += usize::from(m.arrival.got[g] > 0 && c.duty.is_positive());
            }
        }
    }
    println!("{lines} lines with a duty, {protected} with makers protected");
    assert!(lines > 10_000 && protected > 1_000);
}

/// Coal without duty is cheaper for Argentina's buyers than on the rule's tariff, and the
/// treasury collects less.
#[test]
fn a_tariff_taken_off_makes_the_good_cheaper() {
    let coal = good("coal");
    let arg = market("ARG");
    let year = |free: bool| {
        let mut s = session(D);
        if free {
            fix(&mut s, "ARG", vec![coal as u16], 0);
        }
        s.sim.run_until(Date::new(1925, 7, 6));
        let w = s.world();
        (w.econ.markets[arg].price[coal], w.tariffs.revenue[arg])
    };
    let (rule, free) = (year(false), year(true));
    assert!(free.0 < rule.0, "price {free:?} against {rule:?}");
    assert!(free.1 < rule.1, "revenue {free:?} against {rule:?}");
}

/// D9: a currency 10 % cheaper out of nowhere comes back; the prices do not chase it.
#[test]
#[ignore = "three simulated years, twice: a measure (D9)"]
fn a_shock_to_the_currency_fades() {
    let names = format!("{FX}{D},balance_moves_exchange");
    let mut plain = session(&names);
    let from = Date::new(1926, 1, 4);
    plain.sim.run_until(from);
    let mut hit = session(&names);
    hit.sim.run_until(from);
    let floats = |s: &Session, mi: usize| s.world().gold.countries[mi].regime == Regime::Float;
    let mi = ["FRA", "BRA", "ITA", "JAP"]
        .into_iter()
        .map(market)
        .find(|&mi| floats(&plain, mi))
        .expect("one of them floats in 1926");
    let rate = &mut hit.sim.world_mut().econ.markets[mi].money.exchange_rate;
    *rate = rate.mul_ratio(110, 100);
    let real = |s: &Session| {
        let m = &s.world().econ.markets[mi];
        m.money.real_exchange().to_f64_lossy()
    };
    let (mut most, mut last) = (0.0f64, 0.0);
    let mut date = from;
    for week in 0..104 {
        if !floats(&plain, mi) || !floats(&hit, mi) {
            println!("market {mi} left the float in week {week}");
            break;
        }
        last = (real(&hit) / real(&plain) - 1.0).abs();
        most = most.max(last);
        if week % 13 == 0 {
            println!("market {mi} week {week}: {:.4}", last);
        }
        date = Date::from_days(date.to_days() + 7);
        plain.sim.run_until(date);
        hit.sim.run_until(date);
    }
    println!("market {mi}: at most {most:.4}, at the end {last:.4}");
    assert!(most <= 0.11, "at most {most}");
    assert!(last < 0.05, "at the end {last}");
}

/// D4 and D5: the coal of Argentina and of Brazil without duty from January 1925, under `rd1`
/// with the rule on, read over 1926. Prints; the limits are judged outside.
#[test]
#[ignore = "two simulated years, three times: a measure (D4, D5)"]
fn coal_without_duty_in_argentina_and_brazil() {
    let rd1 = GameData::profile(&root().join("data"), "rd1").unwrap();
    let (coal, steel) = (good("coal"), good("steel"));
    let cat = &data().catalogue;
    let peers: Vec<usize> = (0..cat.goods.len())
        .filter(|&g| {
            g != coal && cat.goods[g].tradable && cat.good_group[g] == cat.good_group[coal]
        })
        .collect();
    // Mean of 1926: price of coal, what its duty adds, of the other goods of the group, coal met,
    // steel made, the coal duty, all duties, the pay of the state and GDP.
    let run = |tag: &str, free: bool| {
        let mi = market(tag);
        let mut s = open(rules(&format!("{rd1}{D}")));
        if free {
            fix(&mut s, tag, vec![coal as u16], 0);
        }
        let mut date = Date::new(1926, 1, 4);
        let mut sum = [0.0; 8];
        for _ in 0..52 {
            s.sim.run_until(date);
            let w = s.world();
            let m = &w.econ.markets[mi];
            let f = |v: Fixed| v.to_f64_lossy();
            let bought =
                f(m.demand[coal] + m.net_import[coal].min(Fixed::ZERO)) * f(m.buy_ratio[coal]);
            let others: f64 = (peers.iter())
                .map(|&g| f(m.price[g]) / f(cat.goods[g].base_price))
                .sum();
            let week = [
                f(m.price[coal]),
                f(m.price[coal]) / f(m.clearing_price(coal)) - 1.0,
                others / peers.len().max(1) as f64,
                f(m.buy_ratio[coal]),
                f(m.supply[steel] - m.net_import[steel].max(Fixed::ZERO)),
                bought * f(m.price[coal] - m.clearing_price(coal)),
                f(w.tariffs.revenue[mi]),
                f(m.budget.revenue),
            ];
            sum.iter_mut().zip(week).for_each(|(a, b)| *a += b / 52.0);
            date = Date::from_days(date.to_days() + 7);
        }
        sum
    };
    for tag in ["ARG", "BRA"] {
        let (rule, free) = (run(tag, false), run(tag, true));
        let mi = market(tag);
        let w = data().new_world();
        println!(
            "{tag}: tariff of the rule in 1925 {}",
            data().duties().rate(mi, &w.econ.markets[mi])
        );
        let names = [
            "price of coal",
            "added by the duty",
            "other goods of the group",
            "coal demand met",
            "steel made",
            "duty on coal a week",
            "all duties a week",
            "revenue a week",
        ];
        for (i, name) in names.iter().enumerate() {
            println!(
                "{tag} {name}: {:.5} -> {:.5} ({:+.2} %)",
                rule[i],
                free[i],
                100.0 * (free[i] / rule[i] - 1.0)
            );
        }
    }
}

/// Every plan of a plant reads two prices (`arrival::PlanPrices`): one table for both sides is
/// for tests only.
#[test]
fn no_rule_plans_with_one_price() {
    fn walk(dir: &Path, found: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, found);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("econ/arrival.rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                if text.contains("PlanPrices::of_table") {
                    found.push(p.display().to_string());
                }
            }
        }
    }
    let mut found = Vec::new();
    for dir in ["bf-sim", "bf-client", "bf-bench"] {
        walk(&root().join("crates").join(dir).join("src"), &mut found);
    }
    assert!(found.is_empty(), "{found:?}");
}
