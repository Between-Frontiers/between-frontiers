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
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    let nudge = env("BF_PERTURB_PERMILLE");
    for m in &mut s.sim.world_mut().econ.markets {
        m.pool = m.pool.mul_ratio(1000 + nudge, 1000);
    }
    let case = std::env::var("BF_CASE").unwrap_or_default();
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
        if y < 1949 {
            continue;
        }
        if y == 1949 {
            s.sim.run_until(Date::new(1949, 11, 1));
            let w = s.world();
            let g = (w.countries.iter())
                .position(|(_, c)| c.tag.as_str() == "GBR")
                .unwrap();
            let land: Vec<usize> = (w.econ.regions.iter().enumerate())
                .filter(|(_, r)| usize::from(r.market) == g)
                .map(|(i, _)| i)
                .collect();
            for &i in &land {
                println!("HOME,{i},{}", !w.econ.regions[i].colony);
            }
            let mut dates: Vec<Date> = (13..=31)
                .step_by(7)
                .map(|d| Date::new(1949, 12, d))
                .collect();
            for m in 1..=12 {
                for d in [3, 10, 17, 24] {
                    dates.push(Date::new(1950, m, d));
                }
            }
            for day in dates {
                s.sim.run_until(day);
                let w = s.world();
                let now: std::collections::BTreeSet<usize> = land
                    .iter()
                    .map(|&i| usize::from(w.econ.regions[i].market))
                    .collect();
                for c in now {
                    let m = &w.econ.markets[c];
                    let b = &m.budget;
                    let servants: i64 = (w.econ.regions.iter())
                        .filter(|r| usize::from(r.market) == c)
                        .map(|r| {
                            r.pops[bf_sim::econ::prof::CIVIL_SERVANT].size
                                + r.pops[bf_sim::econ::prof::SOLDIER].size
                        })
                        .sum();
                    println!(
                        "PURSE,{}-{:02}-{:02},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                        day.year,
                        day.month,
                        day.day,
                        w.countries.iter().nth(c).unwrap().1.tag,
                        m.treasury.raw(),
                        b.revenue.raw(),
                        b.revenue_avg.raw(),
                        b.payroll.raw(),
                        b.goods.raw(),
                        b.services.raw(),
                        b.works.raw(),
                        b.interest.raw(),
                        b.issued.raw(),
                        bf_sim::econ::money::deficit_room(m).raw(),
                        bf_sim::econ::public::goods_budget(m).raw(),
                        m.gdp_last_year.raw(),
                        servants
                    );
                }
            }
            return;
        }
    }
}
