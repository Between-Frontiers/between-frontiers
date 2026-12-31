//! Study only: the crisis imposed on the market economies, with the planned one spared or not.
//! BF_MARKET, BF_PLANNED: share per mille of the savings and of the investment fund that vanishes
//! every month of 1930 to 1933 in the market and in the planned economies.
use bf_sim::data::GameData;
use bf_sim::game::Session;
use bf_sim::polity::contrast;
use laplace_schelling::Date;
use std::path::PathBuf;

fn env(k: &str) -> i64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

#[test]
#[ignore]
fn probe() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let names = GameData::profile(&root.join("data"), "play").unwrap()
        + ","
        + &std::env::var("BF_WITH").unwrap();
    let mut d = GameData::load_with(&root, &names).unwrap();
    for n in names.split(',').filter(|n| !n.is_empty()) {
        d.switches.switch_on(n).unwrap();
    }
    let rules = d.rules();
    let p = rules.politics.clone().unwrap();
    let k = p.movement("planned_economy").unwrap();
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    let nudge = env("BF_PERTURB_PERMILLE");
    for m in &mut s.sim.world_mut().econ.markets {
        m.pool = m.pool.mul_ratio(1000 + nudge, 1000);
    }
    let cut = [env("BF_MARKET"), env("BF_PLANNED")];
    for y in 1925..1941 {
        for mo in 1..=12u8 {
            s.sim.run_until(Date::new(y, mo, 3));
            if (1930..1934).contains(&y) {
                let w = s.sim.world_mut();
                let planned: Vec<bool> = contrast::sides(&d.catalogue, w)
                    .iter()
                    .map(|s| s.planned)
                    .collect();
                for (m, pl) in w.econ.markets.iter_mut().zip(&planned) {
                    m.pool = m.pool.mul_ratio(1000 - cut[usize::from(*pl)], 1000);
                }
                for r in &mut w.econ.regions {
                    let c = cut[usize::from(planned[usize::from(r.market)])];
                    for q in &mut r.pops {
                        q.savings = q.savings.mul_ratio(1000 - c, 1000);
                    }
                }
            }
            if mo != 1 {
                continue;
            }
            let w = s.world();
            let sides = contrast::sides(&d.catalogue, w);
            let adv = contrast::advantage(&sides);
            for (i, (_, c)) in w.countries.iter().enumerate() {
                let m = w.politics.movements[i][k];
                let l = ["SOV", "USA", "GER", "GBR", "FRA", "ITA"].contains(&c.tag.as_str());
                if l || m.support > 0 || (sides[i].planned) {
                    println!(
                        "CON,{y},{},{},{},{},{:?},{},{},{},{}",
                        c.tag,
                        sides[i].planned,
                        sides[i].gdp / 1_000_000,
                        sides[i].jobless,
                        sides[i].growth.unwrap_or(-9999),
                        sides[i].reach,
                        adv[i],
                        m.support,
                        m.pressure
                    );
                }
            }
        }
    }
}
