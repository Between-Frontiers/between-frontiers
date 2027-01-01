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
        if y < 1947 {
            continue;
        }
        let pos =
            |w: &GameWorld, t: &str| w.countries.iter().position(|(_, c)| c.tag.as_str() == t).unwrap();
        // Day by day over the secessions of 2 January.
        for day in 1..=5 {
            s.sim.run_until(Date::new(y, 1, day));
            let w = s.world();
            let g = pos(w, "GBR");
            let m = &w.econ.markets[g];
            let lands = w
                .econ
                .regions
                .iter()
                .filter(|r| usize::from(r.market) == g)
                .count();
            println!(
                "DAY,{y},{day},{},{},{lands}",
                m.gdp_last_year.raw(),
                m.gdp_running.raw()
            );
        }
        let g = pos(s.world(), "GBR");
        if place.is_empty() {
            place = (s.world().econ.regions.iter())
                .map(|r| (usize::from(r.market) == g).then_some(!r.colony))
                .collect();
        }
        for tag in ["GBR", "RAJ", "FRA", "USA"] {
            let w = s.world();
            let c = pos(w, tag);
            let m = &w.econ.markets[c];
            let p = &w.payments.markets[c].last_year;
            println!(
                "YEAR,{},{tag},gdp={},goods={},services={},interest={},capital_income={},remit={},transfers={},long={},short={},level={},fx={},real_fx={},pool={},assets={},works={},revenue={},tfp={},works_n={}",
                y - 1,
                m.gdp_last_year.raw(),
                p.goods().raw(),
                p.services().raw(),
                p.interest().raw(),
                p.capital_income().raw(),
                p.remittances().raw(),
                p.transfers().raw(),
                p.capital_long().raw(),
                p.capital_short().raw(),
                m.money.price_level,
                m.money.exchange_rate,
                m.money.real_exchange(),
                m.pool.raw(),
                m.money.foreign_assets.raw(),
                m.budget.works.raw(),
                m.budget.revenue_avg.raw(),
                m.tfp,
                m.queue.len()
            );
        }
        {
            let w = s.world();
            let raj = pos(w, "RAJ");
            let (mut ex, mut im) = ([Fixed::ZERO; 3], [Fixed::ZERO; 3]);
            let born: std::collections::BTreeSet<usize> = (w.econ.regions.iter().zip(&place))
                .filter(|(_, p)| **p == Some(false))
                .map(|(r, _)| usize::from(r.market))
                .collect();
            for c in (0..w.econ.markets.len()).filter(|c| *c != g) {
                let k = if c == raj {
                    0
                } else if born.contains(&c) {
                    1
                } else {
                    2
                };
                ex[k] += w.econ.trade.exports(g, c);
                im[k] += w.econ.trade.exports(c, g);
            }
            println!(
                "PAIRS,{},raj={}/{},born={}/{},others={}/{}",
                y - 1,
                ex[0].raw(),
                im[0].raw(),
                ex[1].raw(),
                im[1].raw(),
                ex[2].raw(),
                im[2].raw()
            );
        }
        if y == 1952 {
            break;
        }
        // Output month by month of the lands of 1947, home and colonies apart, whoever holds them:
        // each market's output shared by the income of its regions, as a secession shares it.
        let mut before: Vec<Fixed> = vec![Fixed::ZERO; s.world().econ.markets.len()];
        let mut made = [0i128; 2];
        for month in 2..=13 {
            let at = if month == 13 {
                Date::new(y, 12, 31)
            } else {
                Date::new(y, month, 1)
            };
            s.sim.run_until(at);
            let w = s.world();
            before.resize(w.econ.markets.len(), Fixed::ZERO);
            let n = w.econ.markets.len();
            let inc = |r: &bf_sim::econ::Region| -> i128 {
                r.pops
                    .iter()
                    .map(|p| i128::from(p.income.raw().max(0)))
                    .sum()
            };
            let mut all = vec![0i128; n];
            for r in &w.econ.regions {
                all[usize::from(r.market)] += inc(r);
            }
            let mut month_made = [0i128; 2];
            let (mut jobs, mut inputs) = ([0i128; 2], [0i128; 2]);
            let mut levels = [0i128; 2];
            for (r, p) in w.econ.regions.iter().zip(&place) {
                let Some(home) = *p else { continue };
                let (k, c) = (usize::from(!home), usize::from(r.market));
                let d = i128::from((w.econ.markets[c].gdp_running - before[c]).raw());
                month_made[k] += d * inc(r) / all[c].max(1);
                for x in &r.plants {
                    let l = i128::from(x.levels);
                    levels[k] += l;
                    jobs[k] += l * i128::from(x.staffing.raw());
                    inputs[k] += l * i128::from(x.input_ratio.raw());
                }
            }
            for k in 0..2 {
                made[k] += month_made[k];
            }
            println!(
                "MONTH,{y},{},home={},colonies={},levels={}/{},staff={}/{},inputs={}/{}",
                month - 1,
                month_made[0],
                month_made[1],
                levels[0],
                levels[1],
                jobs[0] / levels[0].max(1),
                jobs[1] / levels[1].max(1),
                inputs[0] / levels[0].max(1),
                inputs[1] / levels[1].max(1)
            );
            for (b, m) in before.iter_mut().zip(&w.econ.markets) {
                *b = m.gdp_running;
            }
        }
        println!("LANDS,{y},home={},colonies={}", made[0], made[1]);
    }
}
