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
        "RULES,{},{},{}",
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
    let mut place: Vec<Option<bool>> = Vec::new();
    for y in 1926..=1951 {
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
        if y < 1950 {
            continue;
        }
        let g = s
            .world()
            .countries
            .iter()
            .position(|(_, c)| c.tag.as_str() == "GBR")
            .unwrap();
        s.sim.run_until(Date::new(y, 1, 1));
        if place.is_empty() {
            place = (s.world().econ.regions.iter())
                .map(|r| (usize::from(r.market) == g).then_some(!r.colony))
                .collect();
        }
        for (month, day) in [
            (1, 1),
            (1, 5),
            (1, 12),
            (1, 19),
            (2, 1),
            (3, 1),
            (7, 1),
            (12, 1),
        ] {
            if y == 1951 && month > 2 {
                break;
            }
            s.sim.run_until(Date::new(y, month, day));
            let w = s.world();
            let cat = &*d.catalogue;
            for home in [true, false] {
                let (mut full, mut run, mut tfp, mut pay) = (0i128, 0i128, 0i128, [0i64; 3]);
                let mut kinds: std::collections::BTreeMap<u16, [i128; 4]> = Default::default();
                for (r, _) in w
                    .econ
                    .regions
                    .iter()
                    .zip(&place)
                    .filter(|(_, p)| **p == Some(home))
                {
                    let m = &w.econ.markets[usize::from(r.market)];
                    for (k, p) in [10, 11, 12].into_iter().enumerate() {
                        pay[k] += r.pops[p].size;
                    }
                    for p in &r.plants {
                        let b = &cat.buildings[usize::from(p.kind)];
                        let t = bf_sim::econ::plant_tfp(r, m, b);
                        let one = bf_sim::econ::monthly::base_value_added(
                            cat,
                            usize::from(p.kind),
                            usize::from(p.method),
                        ) * p.levels
                            * p.staffing;
                        let a = one * t;
                        let c = a * p.utilization * p.input_ratio;
                        full += i128::from(a.raw());
                        run += i128::from(c.raw());
                        tfp += i128::from(one.raw());
                        let e = kinds.entry(p.kind).or_default();
                        e[0] += i128::from(a.raw());
                        e[1] += i128::from(c.raw());
                        e[2] += i128::from(one.raw());
                        e[3] += i128::from(p.levels);
                    }
                }
                println!(
                    "PART,{y},{month},{day},{home},plain={tfp},with_tfp={full},run={run},servants={},clergy={},soldiers={}",
                    pay[0], pay[1], pay[2]
                );
                for (k, e) in kinds {
                    println!(
                        "KIND,{y},{month},{day},{home},{},{},{},{},{}",
                        cat.buildings[usize::from(k)].key,
                        e[2],
                        e[0],
                        e[1],
                        e[3]
                    );
                }
            }
            // The markets of those lands: unsold share by good, and the state's pay.
            let held: std::collections::BTreeSet<usize> = (w.econ.regions.iter().zip(&place))
                .filter(|(_, p)| p.is_some())
                .map(|(r, _)| usize::from(r.market))
                .collect();
            for side in [true, false] {
                let (mut pay, mut servants) = (0i128, 0i64);
                let mut goods = vec![[0i128; 3]; cat.goods.len()];
                for &c in held.iter().filter(|c| (**c == g) == side) {
                    let m = &w.econ.markets[c];
                    pay += i128::from(m.budget.payroll.raw());
                    servants += m.gov_workers;
                    for (k, x) in goods.iter_mut().enumerate() {
                        let v = m.supply[k] * cat.goods[k].base_price;
                        x[0] += i128::from(v.raw());
                        x[1] += i128::from((v * m.sell_ratio[k]).raw());
                        x[2] += i128::from((m.demand[k] * cat.goods[k].base_price).raw());
                    }
                }
                println!("STATE,{y},{month},{day},old_owner={side},payroll={pay},gov={servants}");
                for (k, x) in goods.iter().enumerate() {
                    println!(
                        "GOOD,{y},{month},{day},{side},{},{},{},{}",
                        cat.goods[k].key, x[0], x[1], x[2]
                    );
                }
            }
        }
    }
}
