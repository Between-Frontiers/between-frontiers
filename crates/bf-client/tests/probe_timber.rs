//! Probe, not to be merged: what a country asks of timber and gets, in the save of the shots.
#[path = "common/build_case.rs"]
mod build_case;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/union_case.rs"]
mod union_case;

#[test]
#[ignore = "a probe"]
fn timber() {
    let _env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let s = union_case::played(&root);
    let data = bf_sim::data::GameData::load(&root).expect("game data");
    let w = s.world();
    let cat = &data.catalogue;
    let t = &w.econ.trade;
    let n = usize::from(t.n);
    println!(
        "PROBE tag good base price made asked net met gdp imports_all exports_all (mi a year)"
    );
    for (ci, (_, c)) in w.countries.iter().enumerate() {
        if ![
            "ITA", "GER", "GBR", "FRA", "USA", "SWE", "FIN", "BRA", "SOV", "JAP", "JPN",
        ]
        .contains(&c.tag.as_str())
        {
            continue;
        }
        let m = &w.econ.markets[ci];
        let all = |f: &dyn Fn(usize) -> usize| -> f64 {
            (0..n)
                .map(|o| t.last_year[f(o)].to_f64_lossy())
                .sum::<f64>()
                / 1e6
        };
        let (bought, sold) = (all(&|o| o * n + ci), all(&|o| ci * n + o));
        for (g, d) in cat.goods.iter().enumerate() {
            let worst = d.key == "timber";
            let base = d.base_price.to_f64_lossy();
            let at = |v: &[laplace_schelling::Fixed]| v[g].to_f64_lossy() * base * 52.0 / 1e6;
            let net = at(&m.net_import);
            let (made, asked) = (at(&m.supply) - net.max(0.0), at(&m.demand) + net.min(0.0));
            if worst || (asked - made).abs() > 500.0 {
                println!(
                    "PROBE {} {} {base} {:.0} {made:.0} {asked:.0} {net:.0} {:.3} {:.0} {bought:.0} {sold:.0}",
                    c.tag,
                    d.key,
                    m.price[g].to_f64_lossy(),
                    m.buy_ratio[g].to_f64_lossy(),
                    m.gdp_last_year.to_f64_lossy() / 1e6,
                );
            }
        }
    }
}
