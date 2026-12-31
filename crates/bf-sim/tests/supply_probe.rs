//! Study only: `play` from 1925 to 1935 with and without the supply contracts.
use std::path::PathBuf;
use std::time::Instant;

use bf_sim::data::GameData;
use bf_sim::game::Session;
use bf_sim::supply_offer::offers;
use bf_sim::treaty::BreachCause;
use laplace_schelling::{Date, Fixed};

fn run(on: bool, nudge: i64) -> Vec<String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let profile = GameData::profile(&root.join("data"), "play").unwrap();
    let mut d = GameData::load_with(&root, &profile).unwrap();
    for n in profile.split(',').filter(|n| !n.is_empty()) {
        d.switches.switch_on(n).unwrap();
    }
    d.switches.supply_contracts = on;
    let rules = d.rules();
    let cat = rules.supply_offers.clone();
    assert_eq!(cat.is_some(), on);
    let goods = d.catalogue.clone();
    let mut world = d.new_world();
    for m in &mut world.econ.markets {
        m.pool = m.pool.mul_ratio(1000 + nudge, 1000);
    }
    let mut s = Session::new(world, 1925, Date::new(1925, 1, 1), 2, Some(rules));
    let mut out = Vec::new();
    for year in 1925..=1935 {
        s.sim.run_until(Date::new(year, 1, 6));
        let mut letters = String::new();
        if let Some(cat) = &cat {
            for t in ["BRA", "USA"] {
                let mut w = s.world().clone();
                w.player = w.country_by_tag(t);
                for o in offers(cat, &w).iter().filter(|o| o.to_player) {
                    letters += &format!(" {t}<{} {:?}", o.from, o.proposal.clauses[0].kind);
                }
            }
        }
        let t = Instant::now();
        s.sim.run_until(Date::new(year, 12, 31));
        let secs = t.elapsed().as_secs_f64();
        let w = s.world();
        let held = &w.supply.contracts;
        let new = held.iter().filter(|c| c.years.is_empty()).count();
        let worth: f64 = (held.iter())
            .map(|c| {
                c.quantity.to_f64_lossy()
                    * goods.goods[usize::from(c.good)].base_price.to_f64_lossy()
            })
            .sum();
        let sent: f64 = held
            .iter()
            .map(|c| {
                c.sent.to_f64_lossy() * goods.goods[usize::from(c.good)].base_price.to_f64_lossy()
            })
            .sum();
        let of = |c: BreachCause| {
            w.treaties
                .breaches
                .iter()
                .filter(|b| b.date.year == year && b.cause == c)
                .count()
        };
        let trade: Fixed = w.econ.trade.last_year.iter().copied().sum();
        let gdp: Fixed = w.econ.markets.iter().map(|m| m.gdp_last_year).sum();
        let defaults: u32 = w
            .econ
            .markets
            .iter()
            .map(|m| u32::from(m.money.defaults))
            .sum();
        let unpaid = held.iter().filter(|c| c.unpaid).count();
        out.push(format!(
            "{nudge:+} {year} {}: held {} (first year {new}, unpaid {unpaid}), worth {worth:.0}, sent {sent:.0}, ended {}; breaches undelivered {} service {}; trade {:.0} gdp {:.0} defaults {defaults}; {secs:.1}s;{letters}",
            if on { "com" } else { "sem" }, held.len(), w.supply.past.len(),
            of(BreachCause::Undelivered), of(BreachCause::ServiceUnpaid),
            trade.to_f64_lossy(), gdp.to_f64_lossy()
        ));
    }
    {
        let w = s.world();
        let who: Vec<String> = (w.countries.iter())
            .zip(&w.econ.markets)
            .filter(|(_, m)| m.money.defaults > 0)
            .map(|((_, c), m)| format!("{}{}", c.tag, m.money.defaults))
            .collect();
        out.push(format!(
            "{nudge:+} {} defaults: {}",
            if on { "com" } else { "sem" },
            who.join(" ")
        ));
    }
    if on {
        let w = s.world();
        for c in w.supply.contracts.iter() {
            let tag = |i: u16| {
                w.countries
                    .iter()
                    .nth(usize::from(i))
                    .unwrap()
                    .1
                    .tag
                    .clone()
            };
            if goods.goods[usize::from(c.good)].category == "military" {
                out.push(format!(
                    "  {} {}->{} {:.0}, sent {:.0}",
                    goods.goods[usize::from(c.good)].key,
                    tag(c.seller),
                    tag(c.buyer),
                    c.quantity.to_f64_lossy(),
                    c.sent.to_f64_lossy()
                ));
            }
        }
    }
    out
}

#[test]
fn probe() {
    let runs = [
        (false, 0),
        (true, 0),
        (false, 4),
        (true, 4),
        (false, -4),
        (true, -4),
    ];
    let all: Vec<Vec<String>> = std::thread::scope(|t| {
        let h: Vec<_> = runs
            .iter()
            .map(|&(on, n)| t.spawn(move || run(on, n)))
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for l in all.iter().flatten() {
        println!("{l}");
    }
}
