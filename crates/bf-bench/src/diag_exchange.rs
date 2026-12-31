//! `BF_DIAG_EXCHANGE=TAG,TAG[:years]` of `--diag-1925`: the exchange rate and foreign trade
//! (`econ::exchange`, docs/trade.pt-BR.md, "O câmbio e o comércio"), as CSV. One `country` line by
//! year and country, one `world` line by year, then one `change` line for every change of regime.
//! Goods, output and the works delivered (`invested_pct`) are at base prices; the shares are of the year's GDP, in per cent.

use bf_sim::data::GameData;
use bf_sim::econ::Market;
use bf_sim::game::Session;
use laplace_schelling::{Date, Fixed};

#[derive(Clone, Copy, Default)]
struct Year {
    weeks: f64,
    real: f64,
    sought: f64,
    served: f64,
    made: f64,
    balance: f64,
    invested: f64,
}

fn f(v: Fixed) -> f64 {
    v.to_f64_lossy()
}

/// Tradable goods of the week at base prices: demand, demand served, and what the country made.
fn goods(data: &GameData, m: &Market) -> (f64, f64, f64) {
    let mut t = (0.0, 0.0, 0.0);
    for (gi, g) in data.catalogue.goods.iter().enumerate() {
        if !g.tradable {
            continue;
        }
        let base = f(g.base_price);
        let demand = f(m.demand[gi]).max(0.0) * base;
        t.0 += demand;
        t.1 += demand * f(m.buy_ratio[gi]).clamp(0.0, 1.0);
        t.2 += (f(m.supply[gi]) - f(m.net_import[gi]).max(0.0)).max(0.0) * base;
    }
    t
}

pub fn run(data: &GameData, s: &mut Session, spec: &str) -> Result<(), String> {
    let (tags, years) = spec.split_once(':').unwrap_or((spec, "9"));
    let years: i32 = years.parse().map_err(|_| "BF_DIAG_EXCHANGE: bad years")?;
    let mut idx = Vec::new();
    for t in tags.split(',').map(str::trim) {
        let i = (data.countries.countries.iter())
            .position(|c| c.tag == t)
            .ok_or_else(|| format!("BF_DIAG_EXCHANGE: no country {t}"))?;
        idx.push((t.to_string(), i));
    }
    println!(
        "country,year,tag,regime,real,trade_real,exports,imports,goods_pct,balance_pct,served_pct,made,gdp,inflation,net_reserves_pct,defaults,invested_pct"
    );
    println!(
        "world,year,gdp,net_reserves,mismatch,defaults,outside_50_200,longest_at_limit,at_limit_tag"
    );
    let mut sums: Vec<Year> = Vec::new();
    // Weeks in a row each market has spent at 25 or 400, and the longest of the run.
    let mut stuck: Vec<u32> = Vec::new();
    let mut longest = (0u32, 0usize);
    let mut year = 1925;
    let mut d = Date::new(1925, 1, 5);
    while year < 1925 + years {
        d = Date::from_days(d.to_days() + 7);
        s.sim.run_until(d);
        let w = s.world();
        let ms = &w.econ.markets;
        sums.resize(ms.len(), Year::default());
        stuck.resize(ms.len(), 0);
        if w.payments.year > year {
            for (tag, i) in &idx {
                let (m, y) = (&ms[*i], sums[*i]);
                println!(
                    "PLAN,{year},{tag},{:.5e},{:.5e},{:.5e},{:.5e}",
                    f(Fixed::from_raw(
                        bf_sim::econ::week::TAKEN[*i].load(std::sync::atomic::Ordering::Relaxed)
                    )),
                    f(m.pool),
                    f(m.treasury),
                    f(m.gdp_last_year),
                );
                print!("FUND,{year},{tag}");
                for (k, v) in
                    (bf_sim::econ::week::FUND_KINDS.iter()).zip(&bf_sim::econ::week::FUND[*i])
                {
                    print!(
                        ",{k}={:.4e}",
                        f(Fixed::from_raw(
                            v.load(std::sync::atomic::Ordering::Relaxed)
                        ))
                    );
                }
                println!(
                    ",pool={:.4e},committed={:.4e},credit={:.4e},home={:.4e},treasury={:.4e},hurdle={}",
                    f(m.pool),
                    f(bf_sim::econ::monthly::committed(&data.catalogue, m, true)),
                    f(m.money.credit),
                    f(m.money.debt_home),
                    f(m.treasury),
                    bf_sim::econ::monthly::hurdle(m),
                );
                let l = w.payments.markets.get(*i).map(|p| p.last_year);
                let l = l.unwrap_or_default();
                let gdp = f(m.gdp_last_year).max(1.0);
                let n = y.weeks.max(1.0);
                let regime = (w.gold.countries.get(*i))
                    .map_or_else(|| "-".into(), |c| format!("{:?}", c.regime));
                let net = w.reserves.net().get(*i).copied().unwrap_or(Fixed::ZERO);
                println!(
                    "country,{year},{tag},{regime},{:.3},{:.3},{:.6e},{:.6e},{:.3},{:.3},{:.3},{:.6e},{:.6e},{:.2},{:.3},{},{:.3}",
                    y.real / n,
                    w.exchange.real.get(*i).map_or(100.0, |r| f(*r)),
                    f(l.exports),
                    f(l.imports),
                    f(l.goods()) / gdp * 100.0,
                    y.balance / gdp * 100.0,
                    y.served / y.sought.max(1.0) * 100.0,
                    y.made,
                    gdp,
                    f(m.money.inflation_last_year),
                    f(net) / gdp * 100.0,
                    m.money.defaults,
                    y.invested / gdp * 100.0,
                );
            }
            let outside = (ms.iter().filter(|m| m.gdp_last_year > Fixed::ZERO))
                .filter(|m| !(50.0..=200.0).contains(&f(m.money.real_exchange())))
                .count();
            println!(
                "world,{year},{:.6e},{:.6e},{},{},{outside},{},{}",
                ms.iter().map(|m| f(m.gdp_last_year)).sum::<f64>(),
                f(w.reserves.net().iter().copied().sum::<Fixed>()),
                w.reserves.mismatch,
                ms.iter().map(|m| u32::from(m.money.defaults)).sum::<u32>(),
                longest.0,
                tag(data, longest.1),
            );
            sums.iter_mut().for_each(|y| *y = Year::default());
            year = w.payments.year;
        }
        for (i, m) in ms.iter().enumerate() {
            let real = f(m.money.real_exchange());
            let alive = m.gdp_last_year > Fixed::ZERO;
            stuck[i] = if alive && (real <= 25.0 || real >= 400.0) {
                stuck[i] + 1
            } else {
                0
            };
            longest = longest.max((stuck[i], i));
        }
        for (_, i) in &idx {
            let m = &ms[*i];
            let (sought, served, made) = goods(data, m);
            let y = &mut sums[*i];
            y.weeks += 1.0;
            y.real += f(m.money.real_exchange());
            y.sought += sought;
            y.served += served;
            y.made += made;
            y.invested += data.catalogue.construction.map_or(0.0, |g| {
                let g = usize::from(g);
                f(m.demand[g] * m.buy_ratio[g] * data.catalogue.goods[g].base_price)
            });
            y.balance += (w.reserves.record.get(*i)).map_or(0.0, |r| f(r.week.balance));
        }
    }
    println!("change,year,month,tag,change,regime,parity");
    for e in &s.world().gold.events {
        println!(
            "change,{},{},{},{:?},{:?},{:.2}",
            e.year,
            e.month,
            tag(data, usize::from(e.market)),
            e.change,
            e.regime,
            f(e.parity)
        );
    }
    Ok(())
}

fn tag(data: &GameData, mi: usize) -> String {
    (data.countries.countries.get(mi)).map_or_else(|| format!("#{mi}"), |c| c.tag.to_string())
}
