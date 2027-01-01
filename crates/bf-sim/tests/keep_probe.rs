//! Study only: every colonial unit's movement and the metropole's account, year by year.
//! BF_DEBT: public debt added to every holder of colonies in January 1946, per mille of its GDP.
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::war::memory::{Memory, PeaceMemory};
use laplace_schelling::{Date, Fixed};
use std::path::PathBuf;

fn env(k: &str) -> i64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// The metropoles with a unit, and a country that is none of them.
fn owners_and_other(w: &GameWorld) -> (Vec<u16>, u16) {
    let mut o: Vec<u16> = w.independence.units.iter().map(|u| u.owner).collect();
    o.sort_unstable();
    o.dedup();
    let alive = |c: &u16| w.econ.regions.iter().any(|r| r.market == *c && !r.colony);
    let other = (0..w.countries.len() as u16)
        .find(|c| !o.contains(c) && alive(c))
        .unwrap();
    (o, other)
}

#[test]
#[ignore]
fn probe() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let names = GameData::profile(&root.join("data"), "play").unwrap()
        + ","
        + &std::env::var("BF_WITH").unwrap_or_default();
    let mut d = GameData::load_with(&root, &names).unwrap();
    for n in names.split(',').filter(|n| !n.is_empty()) {
        d.switches.switch_on(n).unwrap();
    }
    // The support by community, off to compare.
    if env("BF_ONE_PEOPLE") > 0 {
        d.switches.community_support = false;
    }
    // The cost of holding, off to compare; and the years the tiredness lasts.
    if env("BF_NO_HOLD") > 0 {
        d.switches.holding_costs_troops = false;
    }
    if env("BF_TIRED") > 0 {
        d.independence.as_mut().unwrap().tired_years = env("BF_TIRED") as u16;
    }
    println!(
        "RULES,{},{},{},{}",
        d.switches.own_market_keeps_trade,
        d.switches.holding_costs_troops,
        d.switches.peace_memory,
        d.independence.as_ref().unwrap().tired_years
    );
    let rules = d.rules();
    let setup = rules.independence.clone().expect("on");
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    let nudge = env("BF_PERTURB_PERMILLE");
    for m in &mut s.sim.world_mut().econ.markets {
        m.pool = m.pool.mul_ratio(1000 + nudge, 1000);
    }
    let case = std::env::var("BF_CASE").unwrap_or_default();
    let mut place: Vec<Option<bool>> = Vec::new();
    for y in 1926..=1952 {
        // B: every metropole comes out of a war spent. S: the same, one metropole in five each
        // two years from 1942 to 1950.
        let turn =
            |i: usize| case == "B" && y == 1946 || case == "S" && y == 1942 + 2 * (i as i32 % 5);
        if (0..5).any(turn) {
            s.sim.run_until(Date::new(y, 1, 1));
            let w = s.sim.world_mut();
            let (owners, other) = owners_and_other(w);
            for (i, country) in owners.into_iter().enumerate() {
                if !turn(i) {
                    continue;
                }
                println!(
                    "SPENT,{y},{}",
                    w.countries.iter().nth(usize::from(country)).unwrap().1.tag
                );
                w.war_memory
                    .pairs
                    .retain(|m| (m.country, m.against) != (country, other));
                // The peace of the same day, as docs/borders.pt-BR.md ("Segurar custa") reads it.
                let peaces = w.war_memory.peaces.get_or_insert_default();
                peaces.retain(|p| (p.country, p.against) != (country, other));
                peaces.push(PeaceMemory {
                    country,
                    against: other,
                    until: Date::new(y, 1, 1),
                    support: 375,
                    weeks: 313,
                    killed_per_million: 12_000,
                });
                peaces.sort_by_key(|p| (p.country, p.against));
                w.war_memory.pairs.push(Memory {
                    country,
                    against: other,
                    losses: 400_000,
                    occupation: 1_000_000,
                });
            }
            w.war_memory.pairs.sort_by_key(|m| (m.country, m.against));
        }
        if y < 1948 {
            continue;
        }
        let pos = |w: &GameWorld, t: &str| {
            w.countries
                .iter()
                .position(|(_, c)| c.tag.as_str() == t)
                .unwrap()
        };
        // What the yearly step of 2 January reads.
        s.sim.run_until(Date::new(y, 1, 2));
        {
            let w = s.world();
            let (g, raj) = (pos(w, "GBR"), pos(w, "RAJ"));
            let stance = bf_sim::borders::independence::stances(&setup.rules, w);
            let m = bf_sim::borders::independence::material(&setup, w, g, &stance, y);
            let inf = setup.influence.as_ref().unwrap();
            let on = bf_sim::influence::influence_on(w, inf, g, y);
            let v = on
                .iter()
                .find(|(x, _)| usize::from(*x) == raj)
                .map_or(Fixed::ZERO, |(_, v)| v[0]);
            let gdp = w.econ.markets[g].gdp_last_year;
            println!(
                "MATERIAL,{y},{},{},{},{}",
                m.raw(),
                (m * gdp).raw(),
                v.raw(),
                gdp.raw()
            );
            if place.is_empty() {
                place = (w.econ.regions.iter())
                    .map(|r| (usize::from(r.market) == g).then_some(!r.colony))
                    .collect();
            }
        }
        s.sim.run_until(Date::new(y, 1, 5));
        {
            let w = s.world();
            let g = pos(w, "GBR");
            let gone = |how: bf_sim::borders::independence::How| {
                (w.independence.history.iter())
                    .filter(|r| usize::from(r.owner) == g && r.date.year == y && r.how == how)
                    .count()
            };
            use bf_sim::borders::independence::How;
            println!(
                "EXITS,{y},{},{},{}",
                gone(How::Agreement),
                gone(How::Dominion),
                gone(How::Revolt)
            );
            let p = bf_sim::econ::trade::secession_pairs(
                w,
                &Date::new(y, 1, 5),
                d.switches.own_market_keeps_trade,
            );
            println!(
                "PREFERRED,{y},{},{}",
                p.len(),
                p.iter().filter(|x| x.1 == pos(w, "RAJ")).count()
            );
        }
        if y == 1952 {
            break;
        }
        let cat = &*d.catalogue;
        let mut was = (Fixed::ZERO, Fixed::ZERO);
        let mut flows: std::collections::BTreeMap<(u16, String, String), i128> = Default::default();
        for month in 2..=13 {
            s.sim.run_until(if month == 13 {
                Date::new(y + 1, 1, 1)
            } else {
                Date::new(y, month, 1)
            });
            let w = s.world();
            let (g, raj) = (pos(w, "GBR"), pos(w, "RAJ"));
            let n = usize::from(w.econ.trade.n);
            let t = (
                w.econ.trade.year[g * n + raj],
                w.econ.trade.year[raj * n + g],
            );
            println!(
                "TRADE,{y},{},{},{}",
                month - 1,
                (t.0 - was.0).raw(),
                (t.1 - was.1).raw()
            );
            was = t;
            // Who sells what the colonies lost, a week of each month.
            let held: std::collections::BTreeSet<usize> = (w.econ.regions.iter().zip(&place))
                .filter(|(_, p)| **p == Some(false))
                .map(|(r, _)| usize::from(r.market))
                .collect();
            let name = |c: usize| {
                if c != g && held.contains(&c) {
                    "born".to_owned()
                } else {
                    w.countries.iter().nth(c).unwrap().1.tag.clone()
                }
            };
            for &(good, pair, v) in w.econ.trade.of_player.iter().flat_map(|p| &p.bought) {
                let key = (
                    good,
                    name(usize::from(pair) / 256),
                    name(usize::from(pair) % 256),
                );
                *flows.entry(key).or_default() += i128::from(v.raw());
            }
            for kind in ["rice_paddy", "cotton_plantation", "cocoa_plantation"] {
                let (mut full, mut run) = (Fixed::ZERO, Fixed::ZERO);
                for (r, _) in w
                    .econ
                    .regions
                    .iter()
                    .zip(&place)
                    .filter(|(_, p)| **p == Some(false))
                {
                    for p in r
                        .plants
                        .iter()
                        .filter(|p| cat.buildings[usize::from(p.kind)].key == kind)
                    {
                        let m = &w.econ.markets[usize::from(r.market)];
                        let b = &cat.buildings[usize::from(p.kind)];
                        let a = bf_sim::econ::monthly::base_value_added(
                            cat,
                            usize::from(p.kind),
                            usize::from(p.method),
                        ) * p.levels
                            * p.staffing
                            * bf_sim::econ::plant_tfp(r, m, b);
                        full += a;
                        run += a * p.utilization * p.input_ratio;
                    }
                }
                println!("CROP,{y},{},{kind},{},{}", month - 1, full.raw(), run.raw());
            }
        }
        for ((good, from, to), v) in flows {
            println!(
                "FLOW,{y},{},{from},{to},{v}",
                cat.goods[usize::from(good)].key
            );
        }
    }
}
