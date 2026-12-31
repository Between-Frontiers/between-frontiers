//! `BF_DIAG_PORTS=1` of `--diag-1925`: sea trade against the ports of 1925
//! (`docs/trade.pt-BR.md`), as CSV, one line by country that trades: the year's exports and
//! imports by sea and by land at base prices, the net tonnes that crossed by sea (goods counted in
//! tonnes; the sea's share is the country's, by value), the net exports and imports by value of
//! all goods and ways (against the pairs' gross values: what the net hides), and the port levels
//! and what they make, in the home states and in the colonies.

use bf_sim::data::GameData;
use bf_sim::econ::public::level_output;
use bf_sim::game::Session;
use laplace_schelling::{Date, Fixed};

fn f(v: Fixed) -> f64 {
    v.to_f64_lossy()
}

pub fn run(data: &GameData, s: &mut Session) -> Result<(), String> {
    let cat = &data.catalogue;
    let port = cat.building("port").ok_or("no port")?;
    let geo = data.trade_geography();
    // Goods whose unit is a tonne (or close: the cubic metre of timber is 0.6).
    let units = std::fs::read_to_string("data/economy/goods.ron").map_err(|e| e.to_string())?;
    let tonnes: Vec<f64> = (cat.goods.iter())
        .map(|g| {
            let key = format!("key: \"{}\"", g.key);
            let line = units.lines().find(|l| l.contains(&key)).unwrap_or("");
            let unit = line.split("unit: \"").nth(1).unwrap_or("");
            match unit {
                _ if !g.tradable => 0.0,
                u if u.starts_with("1 t") || u.starts_with("1 kL") => 1.0,
                u if u.starts_with("1 m³") => 0.6,
                // Manufactures by value: a tonne for each 1,500 dollars of 2011 (my guess).
                u if u.starts_with("lot") => 0.67,
                _ => 0.0,
            }
        })
        .collect();
    let n = s.world().econ.markets.len();
    let levels = |s: &Session| {
        let mut out = vec![[0.0f64; 4]; n];
        for r in &s.world().econ.regions {
            for p in r.plants.iter().filter(|p| usize::from(p.kind) == port) {
                let o = &mut out[usize::from(r.market)];
                let at = usize::from(r.colony) * 2;
                o[at] += p.levels as f64;
                o[at + 1] += p.levels as f64 * f(level_output(cat, r, port, p.method.into()));
            }
        }
        out
    };
    let ports = levels(s);
    let mut net = vec![[0.0f64; 2]; n];
    let mut net_value = vec![[0.0f64; 2]; n];
    let mut d = Date::new(1925, 1, 5);
    while s.world().payments.year < 1926 && d.year < 1927 {
        d = Date::from_days(d.to_days() + 7);
        s.sim.run_until(d);
        let markets = &s.world().econ.markets;
        for ((o, v), m) in net.iter_mut().zip(&mut net_value).zip(markets) {
            for (g, t) in tonnes.iter().enumerate() {
                let q = f(m.net_import[g]);
                let way = usize::from(q > 0.0);
                o[way] += q.abs() * t;
                v[way] += q.abs() * f(cat.goods[g].base_price);
            }
        }
    }
    let w = s.world();
    println!(
        "ports,tag,gdp,sea_out,sea_in,land_out,land_in,net_t_out,net_t_in,net_out,net_in,levels_home,made_home,levels_colony,made_colony"
    );
    for (a, m) in w.econ.markets.iter().enumerate() {
        let v = |x: usize, y: usize| w.econ.trade.last_year.get(x * n + y).map_or(0.0, |v| f(*v));
        let mut t = [0.0f64; 4];
        for b in (0..n).filter(|b| *b != a) {
            let at = if geo.by_sea(a, b) { 0 } else { 2 };
            t[at] += v(a, b);
            t[at + 1] += v(b, a);
        }
        let share = |k: usize| t[k] / (t[k] + t[k + 2]).max(1.0);
        let p = ports[a];
        println!(
            "ports,{},{:.4e},{:.4e},{:.4e},{:.4e},{:.4e},{:.4e},{:.4e},{:.4e},{:.4e},{},{:.4e},{},{:.4e}",
            data.countries
                .countries
                .get(a)
                .map_or("?", |c| c.tag.as_str()),
            f(m.gdp_last_year),
            t[0],
            t[1],
            t[2],
            t[3],
            net[a][0] * share(0),
            net[a][1] * share(1),
            net_value[a][0],
            net_value[a][1],
            p[0],
            p[1],
            p[2],
            p[3]
        );
    }
    Ok(())
}
