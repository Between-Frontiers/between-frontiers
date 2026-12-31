//! Local probe: why no country seeks a contract.
use bf_sim::data::GameData;
use bf_sim::game::{Session, Switches};
use bf_sim::supply_deal::most;
use bf_sim::supply_offer::{Draft, View, offers};
use bf_sim::treaty::{SupplyMode, SupplyPrice};
use laplace_schelling::{Date, Fixed};
use std::path::PathBuf;

#[test]
fn probe() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for play in [false, true] {
        let profile = match play {
            true => GameData::profile(&root.join("data"), "play").unwrap(),
            false => String::new(),
        };
        let d = GameData::load_with(&root, &profile).unwrap();
        let mut sw = d.switches.clone();
        for n in profile.split(',').filter(|n| !n.is_empty()) {
            sw.switch_on(n).unwrap();
        }
        sw.supply_contracts = true;
        sw.negotiation = true;
        sw.market_orders_trade = true;
        let rules = d.rules_with(sw.clone());
        let cat = rules.supply_offers.clone().unwrap();
        let sr = d.supply_rules(&sw).unwrap();
        let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
        for day in [
            Date::new(1925, 1, 6),
            Date::new(1925, 6, 30),
            Date::new(1926, 1, 6),
        ] {
            s.sim.run_until(day);
            let w = s.world();
            let goods = &d.catalogue;
            println!(
                "== play {play} {day:?} offers {} contracts {}",
                offers(&cat, w).len(),
                w.supply.contracts.len()
            );
            let view = View::new(w, &sr);
            let ms = &w.econ.markets;
            let own = |i: usize, g: usize| {
                let (m, x) = (&ms[i], ms[i].crossing(g));
                (m.supply[g] - x.came, m.demand[g] - x.free - x.contract)
            };
            let mut line = String::new();
            for g in 0..goods.goods.len() {
                if !goods.goods[g].tradable {
                    continue;
                }
                let (mut o, mut a) = (Fixed::ZERO, Fixed::ZERO);
                for i in 0..ms.len() {
                    let (x, y) = own(i, g);
                    o += x;
                    a += y;
                }
                let short = |c: i64| {
                    (0..ms.len())
                        .filter(|&i| {
                            ms[i].buy_ratio[g] < Fixed::from_ratio(c, 100)
                                && own(i, g).1 > Fixed::ZERO
                        })
                        .count()
                };
                if short(99) > 0 || goods.goods[g].key == "coal" {
                    line += &format!(
                        "{} {o}/{a} <99:{} <90:{}; ",
                        goods.goods[g].key,
                        short(99),
                        short(90)
                    );
                }
            }
            println!("{line}");
            let mut n = 0;
            for b in 0..ms.len() {
                let lacks = |g: usize| own(b, g).1 * (Fixed::ONE - ms[b].buy_ratio[g]);
                let best = (0..goods.goods.len())
                    .filter(|&g| {
                        goods.goods[g].tradable && ms[b].buy_ratio[g] < Fixed::from_ratio(9, 10)
                    })
                    .max_by_key(|&g| lacks(g) * goods.goods[g].base_price);
                let Some(g) = best else { continue };
                let mut sellers: Vec<(Fixed, usize)> = (0..ms.len())
                    .filter(|&i| i != b)
                    .map(|i| (own(i, g).0 - own(i, g).1, i))
                    .filter(|x| x.0 > Fixed::ZERO)
                    .collect();
                sellers.sort_by_key(|x| std::cmp::Reverse(x.0));
                n += 1;
                if n > 6 {
                    break;
                }
                let tag = |i: usize| w.countries.iter().nth(i).unwrap().1.tag.clone();
                println!(
                    "{} lacks {} {} met {}; sellers {}",
                    tag(b),
                    lacks(g),
                    goods.goods[g].key,
                    ms[b].buy_ratio[g],
                    sellers.len()
                );
                for (spare, i) in sellers.into_iter().take(2) {
                    let open = most(w, goods, i as u16, b as u16, g as u16);
                    let q =
                        Fixed::from_int((lacks(g) * 52).min(spare * 52).min(open).to_int_floor());
                    let dr = Draft {
                        good: g as u16,
                        seller: i as u16,
                        buyer: b as u16,
                        quantity: q,
                        price: SupplyPrice::World {
                            discount: Fixed::ZERO,
                        },
                        mode: SupplyMode::Firm,
                    };
                    let p = view.preview(&dr).unwrap();
                    println!(
                        "   {} spare {spare} open {open} q {q} worth {:?} seller {:?} buyer {:?} between {:?}",
                        tag(i),
                        view.yearly(&dr),
                        p.seller,
                        p.buyer,
                        p.between
                    );
                }
            }
        }
    }
}
