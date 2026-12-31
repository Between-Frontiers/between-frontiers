//! Study only: in `play` with the sale on, how often a country's investment fund has money for a
//! level the state sells; and what `treasury_builds_own` does to the revenue and the defaults.
use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::state_sales::{Eyes, SaleRule};
use bf_sim::game::Session;
use laplace_schelling::Date;

#[derive(Default, Clone)]
struct Line {
    tag: String,
    months: u32,
    most: f64,
    revenue: f64,
    gdp: f64,
    debt: f64,
    defaults: u16,
}

fn run(own: bool) -> Vec<Line> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let profile = GameData::profile(&root.join("data"), "play").unwrap();
    let mut d = GameData::load_with(&root, &profile).unwrap();
    for n in profile.split(',').filter(|n| !n.is_empty()) {
        d.switches.switch_on(n).unwrap();
    }
    d.switches.state_sales = true;
    if own {
        d.switches.switch_on("treasury_builds_own").unwrap();
    }
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    let rule = SaleRule::new(d.catalogue.clone(), d.rules().tree.clone(), &d.switches);
    let mut out: Vec<Line> = (s.world().countries.iter())
        .take(s.world().econ.markets.len())
        .map(|(_, c)| Line { tag: c.tag.clone(), ..Line::default() })
        .collect();
    // Tuesdays: the Monday that closed is in the budget.
    let mut day = Date::new(1925, 1, 6).to_days();
    let end = Date::new(1936, 1, 1).to_days();
    let mut month = 0;
    while day < end {
        s.sim.run_until(Date::from_days(day));
        let w = s.world();
        let date = Date::from_days(day);
        for (l, m) in out.iter_mut().zip(&w.econ.markets) {
            l.revenue += m.budget.revenue.to_f64_lossy();
            l.gdp = m.gdp_last_year.to_f64_lossy();
            l.debt = m.money.total_debt().to_f64_lossy();
            l.defaults = m.money.defaults;
        }
        if date.month != month {
            month = date.month;
            let eyes = Eyes::new(&rule, w, date.year);
            for (mi, l) in out.iter_mut().enumerate() {
                let cash = eyes.cash(mi).to_f64_lossy();
                l.months += u32::from(cash > 0.0);
                l.most = l.most.max(cash);
            }
        }
        day += 7;
    }
    out
}

#[test]
fn probe() {
    let (a, b) = std::thread::scope(|t| {
        let b = t.spawn(|| run(true));
        (run(false), b.join().unwrap())
    });
    for (name, r) in [("sem", &a), ("com", &b)] {
        let mut m: Vec<u32> = r.iter().map(|l| l.months).collect();
        m.sort_unstable();
        let n = m.len();
        println!(
            "{name}: {n} countries, 132 months; never {}; under a tenth {}; quartiles {} {} {}",
            m.iter().filter(|x| **x == 0).count(),
            m.iter().filter(|x| **x < 13).count(),
            m[n / 4], m[n / 2], m[3 * n / 4]
        );
        for tag in ["USA", "GBR", "GER", "FRA", "ITA", "JAP", "SOV", "BRA", "ARG", "IND", "CHN", "TUR"] {
            if let Some(l) = r.iter().find(|l| l.tag == tag) {
                println!("  {tag} {} months, most {:.0}, {:.3} % of GDP", l.months, l.most, 100.0 * l.most / l.gdp.max(1.0));
            }
        }
    }
    let mut d: Vec<(f64, &Line, &Line)> = a.iter().zip(&b)
        .map(|(x, y)| (100.0 * (y.revenue / x.revenue.max(1.0) - 1.0), x, y))
        .collect();
    d.sort_by(|x, y| x.0.total_cmp(&y.0));
    let bad: Vec<_> = d.iter().filter(|(r, x, y)| *r < -1.0 || y.defaults > x.defaults).collect();
    println!("own works: {} countries, {} fail, median revenue {:+.2} %, defaults {} -> {}", d.len(), bad.len(), d[d.len() / 2].0,
        a.iter().map(|l| u32::from(l.defaults)).sum::<u32>(), b.iter().map(|l| u32::from(l.defaults)).sum::<u32>());
    for (r, x, y) in bad.iter().take(40) {
        println!("  {} revenue {r:+.2} %, debt/GDP {:.1} -> {:.1}, defaults {} -> {}", x.tag,
            100.0 * x.debt / x.gdp.max(1.0), 100.0 * y.debt / y.gdp.max(1.0), x.defaults, y.defaults);
    }
}
