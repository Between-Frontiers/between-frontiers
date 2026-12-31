//! `BF_DIAG_EXCHANGE=TAG,TAG[:years]` of `--diag-1925`: the exchange rate and foreign trade
//! (`econ::exchange`, docs/trade.pt-BR.md, "O câmbio e o comércio"), as CSV. One `country` line by
//! year and country, one `world` line by year, then one `change` line for every change of regime.
//! `ALL` in place of the tags takes every country with output. `BF_DIAG_WEEKS=1931` or
//! `1929-1932` adds one `week` line by week of those years and country: the regime, the reserves,
//! the investment fund and the week's net private capital in per cent of GDP, and the real exchange
//! rate; and one `flow` line by week, the private capital of every country summed (zero: what
//! leaves one enters another).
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

/// DIAG: the goods without foreign trade, at the base price: made, or bought.
fn local(data: &GameData, m: &Market, bought: bool) -> f64 {
    let goods = data.catalogue.goods.iter().enumerate();
    goods
        .filter(|(_, g)| !g.tradable)
        .map(|(gi, g)| {
            let q = if bought {
                f(m.demand[gi]).max(0.0) * f(m.buy_ratio[gi]).clamp(0.0, 1.0)
            } else {
                f(m.supply[gi]).max(0.0)
            };
            q * f(g.base_price)
        })
        .sum()
}

pub fn run(data: &GameData, s: &mut Session, spec: &str) -> Result<(), String> {
    let (tags, years) = spec.split_once(':').unwrap_or((spec, "9"));
    let years: i32 = years.parse().map_err(|_| "BF_DIAG_EXCHANGE: bad years")?;
    for (name, only) in [("BF_DIAG_HOLD", false), ("BF_DIAG_ONLY", true)] {
        if let Ok(tag) = std::env::var(name) {
            let i = (data.countries.countries.iter())
                .position(|c| c.tag == tag)
                .ok_or_else(|| format!("{name}: no country {tag}"))?;
            let _ = bf_sim::econ::exchange::DIAG_HELD.set((only, i));
            println!("{name} {tag} {i}");
        }
    }
    let mut idx = Vec::new();
    if tags == "ALL" {
        let ms = &s.world().econ.markets;
        idx.extend(
            (data.countries.countries.iter().enumerate())
                .filter(|(i, _)| ms.get(*i).is_some_and(|m| m.gdp_last_year > Fixed::ZERO))
                .map(|(i, c)| (c.tag.to_string(), i)),
        );
    }
    for t in tags.split(',').map(str::trim).filter(|t| *t != "ALL") {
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
    let weekly: Option<(i32, i32)> = (std::env::var("BF_DIAG_WEEKS").ok())
        .map(|y| {
            let (a, b) = y.split_once('-').unwrap_or((&y, &y));
            Ok::<_, String>((
                a.parse().map_err(|_| "BF_DIAG_WEEKS: bad year")?,
                b.parse().map_err(|_| "BF_DIAG_WEEKS: bad year")?,
            ))
        })
        .transpose()?;
    if weekly.is_some() {
        println!("week,year,month,day,tag,regime,reserves_pct,real,fund_pct,capital_pct");
        println!("flow,year,month,day,sum,gross");
    }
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
        let weekly = weekly.is_some_and(|(a, b)| (a..=b).contains(&d.year));
        // Last recorded week's private capital, net inflow.
        let capital = |i: usize| {
            (w.payments.markets.get(i)).map_or(0.0, |p| {
                f(p.week.capital_long()) + f(p.week.capital_short())
            })
        };
        if weekly {
            println!(
                "flow,{},{},{},{:.6e},{:.6e}",
                d.year,
                d.month,
                d.day,
                (0..ms.len()).map(capital).sum::<f64>(),
                (0..ms.len()).map(|i| capital(i).abs()).sum::<f64>(),
            );
        }
        for (t, i) in idx.iter().filter(|_| weekly) {
            let m = &ms[*i];
            let regime = (w.gold.countries.get(*i))
                .map_or_else(|| "-".into(), |c| format!("{:?}", c.regime));
            println!(
                "week,{},{},{},{t},{regime},{:.2},{:.2},{:.2},{:.3},{:.4},{},{:.3},{:.4},{:.6e},{:.6e},{:.6e},{:.6e}",
                d.year,
                d.month,
                d.day,
                (w.reserves.markets.get(*i)).map_or(0.0, |r| f(r.total()))
                    / f(m.gdp_last_year).max(1.0)
                    * 100.0,
                f(m.money.real_exchange()),
                f(m.pool) / f(m.gdp_last_year).max(1.0) * 100.0,
                capital(*i) / f(m.gdp_last_year).max(1.0) * 100.0,
                // DIAG: cover, weeks short of the legal one, the bank's rate, the money it
                // issued (% of GDP); then, in money: GDP so far this year, the week's payroll,
                // and the goods without foreign trade made and bought, at the base price.
                (w.gold.countries.get(*i)).map_or(0.0, |c| f(c.cover)),
                (w.gold.countries.get(*i)).map_or(0, |c| c.weeks_short),
                f(m.money.policy_rate),
                f(m.money.credit + m.money.debt_bank) / f(m.gdp_last_year).max(1.0) * 100.0,
                f(m.gdp_running),
                f(m.budget.payroll),
                local(data, m, false),
                local(data, m, true),
            );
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
