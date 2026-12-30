//! `--pair-probe SAVE A B`: what binds two countries in a saved campaign and what crosses
//! between them: agreements, tariffs, trade, the buyers' preferences and where they are going,
//! services, customs revenue. Reads the file and writes nothing. `BF_PROBE_MONTHS=N` goes on N
//! months in memory twice, as saved and without the customs union of the two, with nobody
//! giving orders, and prints the two side by side.

use bf_sim::data::GameData;
use bf_sim::econ::money::percent_of;
use bf_sim::econ::trade;
use bf_sim::economy::BUILDING_GROUPS;
use bf_sim::game::{GameWorld, Session};
use bf_sim::treaty::ClauseKind;
use laplace_schelling::{Date, Fixed};

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

fn tags(w: &GameWorld) -> Vec<String> {
    w.countries.iter().map(|(_, c)| c.tag.clone()).collect()
}

fn united(w: &GameWorld, date: &str, a: usize, b: usize) -> bool {
    (w.treaties.customs_unions(&tags(w), date))
        .iter()
        .any(|&(x, y)| usize::from(x) == a && usize::from(y) == b)
}

/// Drops the customs union clause of every agreement in force that binds the two; gives how many
/// agreements changed and the other parties of them, who lose that union as well.
fn part(w: &mut GameWorld, a: &str, b: &str) -> (usize, Vec<String>) {
    let (mut n, mut others) = (0, Vec::new());
    for g in &mut w.treaties.agreements {
        let binds = |c: &bf_sim::treaty::Clause| {
            if !matches!(c.kind, ClauseKind::CustomsUnion) {
                return false;
            }
            let (x, y) = (g.side(&c.giver), g.side(&c.receiver));
            (x.contains(&a) && y.contains(&b)) || (x.contains(&b) && y.contains(&a))
        };
        let keep: Vec<bool> = g.kept.iter().map(|c| !binds(c)).collect();
        if keep.iter().all(|k| *k) {
            continue;
        }
        n += 1;
        others.extend(
            (g.side_a.iter().chain(&g.side_b))
                .filter(|t| *t != a && *t != b)
                .cloned(),
        );
        let mut keep = keep.into_iter();
        g.kept.retain(|_| keep.next().unwrap_or(true));
    }
    (n, others)
}

/// The preferences the month tends to, as `econ::week` works them out.
fn tends_to(data: &GameData, w: &GameWorld, date: Date) -> Vec<Vec<Fixed>> {
    let s = &data.switches;
    let cat = &data.catalogue;
    let geo = data.trade_geography();
    let duties = s.customs_duties.then(|| data.duties());
    let n = w.econ.markets.len();
    let iso = date.to_string();
    let mut shut = w.tariffs.embargoes.clone();
    if s.war {
        shut.extend(bf_sim::war::fight::war_pairs(w));
        shut.extend(bf_sim::war::fight::blockaded_pairs(w));
    }
    let closed = geo.closed_with(&iso, n, &shut);
    let k = (bf_sim::research::EFFECTS.iter())
        .position(|e| *e == "trade")
        .unwrap_or(0);
    let effect: Vec<Fixed> = (0..n)
        .map(|c| w.research.effects.get(c).map_or(Fixed::ZERO, |e| e[k]))
        .collect();
    let gdp: Vec<Fixed> = w.econ.markets.iter().map(|m| m.gdp_last_year).collect();
    let transport: Vec<Fixed> = (w.econ.markets.iter())
        .map(|m| {
            cat.freight.map_or(Fixed::ONE, |g| {
                m.price[usize::from(g)] / cat.goods[usize::from(g)].base_price
            })
        })
        .collect();
    let factors = trade::FreightFactors::of(&effect, &gdp, &transport);
    let links = (s.treaties_in_force).then(|| w.treaties.tariff_relations(&tags(w), &iso));
    let home = (s.trade_gross).then(|| Fixed::from_f64_lossy(f64::from(cat.trade.home_bias)));
    let mut eq = trade::equilibrium(
        cat,
        Some(&geo),
        &w.econ.markets,
        &factors,
        &iso,
        links.as_deref(),
        (home, duties.as_ref(), Some(&w.tariffs), closed.as_deref()),
    );
    if let Some(h) = home.filter(|_| s.secession_trade) {
        let pairs = trade::secession_pairs(w, &date);
        trade::secession_preferences(cat, &w.econ.markets, &pairs, h, &mut eq);
    }
    eq
}

/// Seller `s` in a buyer's row, over all the sellers and its own product, in %.
fn share(row: &[Fixed], s: usize) -> f64 {
    let all: f64 = row.iter().map(|v| f(*v)).sum();
    if all > 0.0 {
        100.0 * row.get(s).map_or(0.0, |v| f(*v)) / all
    } else {
        0.0
    }
}

/// A sum that starts again every January, added up across it.
#[derive(Default)]
struct Running {
    was: f64,
    total: f64,
}

impl Running {
    fn new(was: f64) -> Self {
        Self { was, total: 0.0 }
    }

    /// `year` so far and the `last` full year.
    fn see(&mut self, year: f64, last: f64) {
        self.total += if year < self.was {
            last - self.was + year
        } else {
            year - self.was
        };
        self.was = year;
    }
}

/// What one country made and traded over the months.
struct Tally {
    gdp: Running,
    exports: Running,
    imports: Running,
    services_out: Running,
    services_in: Running,
    duties: f64,
    idle: f64,
}

struct Outcome {
    sold: Running,
    bought: Running,
    of: [Tally; 2],
    united: bool,
}

fn idle(w: &GameWorld, mi: usize) -> f64 {
    100.0 * f(bf_sim::econ::gold::unemployment(&w.econ.regions, w.econ.markets.len())[mi])
}

fn flow(v: &[Fixed], n: usize, s: usize, b: usize) -> f64 {
    v.get(s * n + b).map_or(0.0, |x| f(*x))
}

/// Everything `mi` sold (`out`) or bought, by pair.
fn all_of(v: &[Fixed], n: usize, mi: usize, out: bool) -> f64 {
    (0..n)
        .filter(|k| *k != mi)
        .map(|k| {
            if out {
                flow(v, n, mi, k)
            } else {
                flow(v, n, k, mi)
            }
        })
        .sum()
}

fn go_on(mut s: Session, a: usize, b: usize, months: u32) -> Outcome {
    let tally = |w: &GameWorld, mi: usize| {
        let (t, n) = (&w.econ.trade, usize::from(w.econ.trade.n));
        let line = w.payments.markets.get(mi).map(|p| p.year);
        Tally {
            gdp: Running::new(f(w.econ.markets[mi].gdp_running)),
            exports: Running::new(all_of(&t.year, n, mi, true)),
            imports: Running::new(all_of(&t.year, n, mi, false)),
            services_out: Running::new(line.map_or(0.0, |l| f(l.services_exports))),
            services_in: Running::new(line.map_or(0.0, |l| f(l.services_imports))),
            duties: 0.0,
            idle: 0.0,
        }
    };
    let w = s.world();
    let n = usize::from(w.econ.trade.n);
    let mut o = Outcome {
        sold: Running::new(flow(&w.econ.trade.year, n, a, b)),
        bought: Running::new(flow(&w.econ.trade.year, n, b, a)),
        of: [tally(w, a), tally(w, b)],
        united: false,
    };
    let start = s.clock().date;
    let month = |d: Date| d.year * 12 + i32::from(d.month);
    let end = month(start) + i32::try_from(months).unwrap_or(0);
    let mut before = s.world().econ.trade.year.clone();
    // To the same day of the last month.
    while month(s.clock().date) < end
        || (month(s.clock().date) == end && s.clock().date.day < start.day)
    {
        s.sim.step();
        let w = s.world();
        let t = &w.econ.trade;
        // The economy's week ran: the year's trade is another.
        if t.year == before {
            continue;
        }
        before.clone_from(&t.year);
        // The year turned and no week ran yet: nothing new, and last week's duties are counted.
        if t.year.iter().all(|v| *v == Fixed::ZERO) {
            continue;
        }
        let n = usize::from(t.n);
        let see = |r: &mut Running, x: usize, y: usize| {
            r.see(flow(&t.year, n, x, y), flow(&t.last_year, n, x, y));
        };
        see(&mut o.sold, a, b);
        see(&mut o.bought, b, a);
        for (tally, mi) in o.of.iter_mut().zip([a, b]) {
            for (r, out) in [(&mut tally.exports, true), (&mut tally.imports, false)] {
                r.see(
                    all_of(&t.year, n, mi, out),
                    all_of(&t.last_year, n, mi, out),
                );
            }
            if let Some(p) = w.payments.markets.get(mi) {
                let (y, l) = (&p.year, &p.last_year);
                tally
                    .services_out
                    .see(f(y.services_exports), f(l.services_exports));
                tally
                    .services_in
                    .see(f(y.services_imports), f(l.services_imports));
            }
            let m = &w.econ.markets[mi];
            tally.gdp.see(f(m.gdp_running), f(m.gdp_last_year));
            tally.duties += w.tariffs.revenue.get(mi).map_or(0.0, |v| f(*v));
        }
    }
    let w = s.world();
    o.united = united(w, &s.clock().date.to_string(), a, b);
    for (tally, mi) in o.of.iter_mut().zip([a, b]) {
        tally.idle = idle(w, mi);
    }
    o
}

fn day_of_year(d: Date) -> f64 {
    let before = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let m = usize::from(d.month).saturating_sub(1).min(11);
    f64::from(before[m] + i32::from(d.day))
}

pub fn main(path: &str, a: &str, b: &str) -> Result<(), String> {
    let months: u32 = std::env::var("BF_PROBE_MONTHS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    probe(path, a, b, months)
}

fn probe(path: &str, a: &str, b: &str, months: u32) -> Result<(), String> {
    let data = GameData::load(&crate::data_root::root())?;
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let load = || Session::load(&bytes, 0, Some(data.rules())).map_err(|e| e.to_string());
    let s = load()?;
    let w = s.world();
    let at = |t: &str| {
        (w.countries.iter())
            .position(|c| c.1.tag == t)
            .ok_or_else(|| format!("no country {t}"))
    };
    let (ai, bi) = (at(a)?, at(b)?);
    if ai == bi {
        return Err("the same country twice".into());
    }
    let date = s.clock().date;
    let iso = date.to_string();
    let bound = united(w, &iso, ai, bi);

    println!(
        "UNION {a} {b} {iso}: {}",
        if bound { "in force" } else { "none" }
    );
    println!("\n== 1. Agreements in force between the two (the save keeps only the year signed)");
    let mut tariffs = 0;
    for g in &w.treaties.agreements {
        let party = |t: &str| g.side_a.iter().chain(&g.side_b).any(|x| x == t);
        if !(party(a) && party(b)) {
            continue;
        }
        println!(
            "agreement {} ({}), signed in {}, term {}, notice {} years, {} parties",
            g.id,
            g.key,
            g.signed,
            g.term_years
                .map_or("without end".into(), |y| format!("{y} years")),
            g.notice_years,
            g.side_a.len() + g.side_b.len()
        );
        for c in &g.kept {
            let (x, y) = (g.side(&c.giver), g.side(&c.receiver));
            let gives = x.contains(&a) && y.contains(&b);
            let takes = x.contains(&b) && y.contains(&a);
            if !(gives || takes) {
                continue;
            }
            let tariff = matches!(
                c.kind,
                ClauseKind::CustomsUnion
                    | ClauseKind::TariffPreference { .. }
                    | ClauseKind::TariffCap { .. }
            );
            tariffs += usize::from(tariff);
            println!(
                "    {}{:?}: {}, until {}",
                if tariff { "TARIFF " } else { "" },
                c.kind,
                match (gives, takes) {
                    (true, true) => "both ways".to_string(),
                    (true, false) => format!("{a} to {b}"),
                    _ => format!("{b} to {a}"),
                },
                c.until.as_deref().unwrap_or("the end of the agreement")
            );
        }
    }
    println!("clauses on the tariff between the two: {tariffs}");

    println!("\n== 2. Tariff, %");
    let duties = data.duties();
    let geo = data.trade_geography();
    let links =
        (data.switches.treaties_in_force).then(|| w.treaties.tariff_relations(&tags(w), &iso));
    let nm = w.econ.markets.len();
    let charge = bf_sim::econ::customs::Charge {
        rule: (w.econ.markets.iter().enumerate())
            .map(|(mi, m)| duties.rate(mi, m))
            .collect(),
        tables: &w.tariffs,
        pairs: trade::PairRules::new(Some(&geo), &iso, links.as_deref(), nm),
    };
    println!("duties collected: {}", data.switches.customs_duties);
    for (buyer, seller, bt, st) in [(ai, bi, a, b), (bi, ai, b, a)] {
        let rule = charge.rule[buyer];
        let table = w.tariffs.table(buyer);
        let points = table.map_or(Fixed::ZERO, |t| t.partner(seller));
        let own = (rule + points).max(Fixed::ZERO);
        println!(
            "{bt} on {st}: own {:.1}, points {:+.1}, together {:.1}, after agreements {:.1}",
            100.0 * f(rule),
            100.0 * f(points),
            100.0 * f(own),
            100.0 * f(charge.pairs.apply(seller, buyer, own))
        );
        for &(g, _) in table.map_or(&[][..], |t| t.goods.as_slice()) {
            let g = usize::from(g);
            let Some(good) = data.catalogue.goods.get(g) else {
                continue;
            };
            println!(
                "    {} fixed at {:.1}, after agreements {:.1}",
                good.key,
                100.0 * f(table.and_then(|t| t.good(g)).unwrap_or(rule)),
                100.0 * f(charge.rate(seller, buyer, g))
            );
        }
    }

    println!("\n== 3. Trade, base prices (the unit of GDP), services of the union included");
    let t = &w.econ.trade;
    let n = usize::from(t.n);
    let passed = day_of_year(date) - 1.0;
    let pace = |x: f64| {
        if passed >= 1.0 {
            x * 365.0 / passed
        } else {
            0.0
        }
    };
    println!("                         last year    this year   at this pace, a year");
    let row = |name: String, last: f64, year: f64| {
        println!("{name:<22} {last:>12.0} {year:>12.0} {:>12.0}", pace(year));
    };
    for (x, y, xt, yt) in [(ai, bi, a, b), (bi, ai, b, a)] {
        row(
            format!("{xt} sells to {yt}"),
            flow(&t.last_year, n, x, y),
            flow(&t.year, n, x, y),
        );
    }
    for (x, xt) in [(ai, a), (bi, b)] {
        for (name, out) in [("sells, all", true), ("buys, all", false)] {
            row(
                format!("{xt} {name}"),
                all_of(&t.last_year, n, x, out),
                all_of(&t.year, n, x, out),
            );
        }
        let m = &w.econ.markets[x];
        row(format!("{xt} GDP"), f(m.gdp_last_year), f(m.gdp_running));
    }

    println!(
        "\n== 4. Preference: the partner among all the buyer's sellers and its own product, %"
    );
    println!("now: this month's; tends to: where it goes with today's prices and tariffs;");
    println!("no union: the same without the union; way: how much of the difference is done.");
    println!(
        "Every month it does {:.1} % of what is left. The groups are the five the buyer lacks",
        100.0 * data.catalogue.trade.monthly_step
    );
    println!("most (net imports of the week from everybody, base prices).");
    let now = trade::dense(&t.pref, nm);
    let goal = tends_to(&data, w, date);
    let mut apart = w.clone();
    part(&mut apart, a, b);
    let without = tends_to(&data, &apart, date);
    drop(apart);
    let groups = BUILDING_GROUPS.len();
    for (buyer, seller, bt, st) in [(ai, bi, a, b), (bi, ai, b, a)] {
        println!("{bt} for {st}          net imports      now  tends to  no union   way");
        let m = &w.econ.markets[buyer];
        let mut worth = vec![0.0; groups];
        for (g, good) in data.catalogue.goods.iter().enumerate() {
            if let Some(k) = data.catalogue.good_group[g].filter(|_| good.tradable) {
                worth[usize::from(k)] += f(m.net_import[g].max(Fixed::ZERO)) * f(good.base_price);
            }
        }
        let mut order: Vec<usize> = (0..groups).collect();
        order.sort_by(|x, y| worth[*y].total_cmp(&worth[*x]));
        for k in order.into_iter().take(5).filter(|k| worth[*k] > 0.0) {
            let i = buyer * groups + k;
            let of = |p: &[Vec<Fixed>]| p.get(i).map_or(0.0, |r| share(r, seller));
            let (x, to, from) = (of(&now), of(&goal), of(&without));
            let way = if bound && (to - from).abs() > 0.05 {
                format!("{:.0} %", 100.0 * (x - from) / (to - from))
            } else {
                "-".into()
            };
            println!(
                "    {:<18} {:>12.0} {x:>8.2} {to:>9.2} {from:>9.2} {way:>5}",
                BUILDING_GROUPS[k], worth[k]
            );
        }
    }

    println!("\n== 5. Services and finance across customs unions, and customs revenue");
    println!("services cross unions: {}", data.switches.union_services);
    for (x, xt) in [(ai, a), (bi, b)] {
        if let Some(p) = w.payments.markets.get(x) {
            println!(
                "{xt} services: week {:.0} sold, {:.0} bought; year {:.0}, {:.0}; last year {:.0}, {:.0}",
                f(p.week.services_exports),
                f(p.week.services_imports),
                f(p.year.services_exports),
                f(p.year.services_imports),
                f(p.last_year.services_exports),
                f(p.last_year.services_imports)
            );
        }
        let week = w.tariffs.revenue.get(x).copied().unwrap_or(Fixed::ZERO);
        let revenue = w.econ.markets[x].budget.revenue_avg;
        println!(
            "{xt} customs revenue: {:.0} last week, {:.1} % of the treasury's revenue",
            f(week),
            if revenue > Fixed::ZERO {
                f(percent_of(week, revenue))
            } else {
                0.0
            }
        );
        let others = (w.treaties.customs_unions(&tags(w), &iso).iter())
            .filter(|&&(p, q)| usize::from(p) == x && usize::from(q) != ai && usize::from(q) != bi)
            .count();
        println!("{xt} is in a union with {others} other countries");
    }

    if months == 0 {
        return Ok(());
    }
    println!("\n== 6. {months} months on from {iso}, in memory, no orders of the player in either");
    if !bound {
        println!("no customs union between the two: nothing was simulated");
        return Ok(());
    }
    drop(s);
    let with = go_on(load()?, ai, bi, months);
    let mut other = load()?;
    let (cut, others) = part(other.sim.world_mut(), a, b);
    println!("without: the clause left {cut} agreement(s); others who lose it too: {others:?}");
    println!("(any other clause between the two, as a tariff preference, stays in both)");
    let alone = go_on(other, ai, bi, months);
    println!(
        "united at the end: {} with, {} without",
        with.united, alone.united
    );
    println!("                              with      without   difference");
    let line = |name: String, x: f64, y: f64| {
        let d = if y.abs() > 0.0 {
            format!("{:+.2} %", 100.0 * (x / y - 1.0))
        } else {
            "-".into()
        };
        println!("{name:<22} {x:>12.0} {y:>12.0} {d:>12}");
    };
    line(
        format!("{a} sells to {b}"),
        with.sold.total,
        alone.sold.total,
    );
    line(
        format!("{b} sells to {a}"),
        with.bought.total,
        alone.bought.total,
    );
    for ((x, y), xt) in with.of.iter().zip(&alone.of).zip([a, b]) {
        for (name, p, q) in [
            ("sells, all", &x.exports, &y.exports),
            ("buys, all", &x.imports, &y.imports),
            ("services sold", &x.services_out, &y.services_out),
            ("services bought", &x.services_in, &y.services_in),
            ("GDP", &x.gdp, &y.gdp),
        ] {
            line(format!("{xt} {name}"), p.total, q.total);
        }
        line(format!("{xt} customs revenue"), x.duties, y.duties);
        println!(
            "{:<22} {:>12.2} {:>12.2} {:>+7.2} points",
            format!("{xt} unemployment, %"),
            x.idle,
            y.idle,
            x.idle - y.idle
        );
    }
    println!("one run each: a small difference may be chance, not the union");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bf_sim::treaty::{Agreement, AgreementStatus, Clause, Side};

    #[test]
    fn a_year_that_turns_is_added_up() {
        let mut r = Running::new(80.0);
        r.see(95.0, 50.0);
        r.see(4.0, 100.0);
        r.see(6.0, 100.0);
        assert!((r.total - 26.0).abs() < 1e-9);
    }

    /// A campaign with Brazil and the United States in a customs union, saved, read by the
    /// probe and left as it was; the copy without the clause charges the tariff again.
    #[test]
    fn reads_a_union_and_leaves_the_save() {
        let data = GameData::load(&crate::data_root::root()).unwrap();
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
        let t = &mut s.sim.world_mut().treaties;
        let id = t.next_agreement;
        t.next_agreement += 1;
        t.agreements.push(Agreement {
            id,
            key: "probe".into(),
            side_a: vec!["BRA".into()],
            side_b: vec!["USA".into()],
            signed: 1925,
            term_years: None,
            notice_years: 1,
            kept: vec![Clause {
                kind: ClauseKind::CustomsUnion,
                giver: Side::Senior,
                receiver: Side::Junior,
                until: None,
                note: None,
            }],
            status: AgreementStatus::InForce,
        });
        s.sim.run_until(Date::new(1925, 2, 1));
        let w = s.world();
        let at = |t: &str| w.countries.iter().position(|c| c.1.tag == t).unwrap();
        let (a, b) = (at("BRA"), at("USA"));
        assert!(united(w, "1925-02-01", a, b));
        let mut apart = w.clone();
        assert_eq!(part(&mut apart, "BRA", "USA"), (1, Vec::new()));
        assert!(!united(&apart, "1925-02-01", a, b));
        // Where the tariffs of the agreements act, the union pulls the buyer to the partner.
        if data.switches.treaties_in_force && data.switches.trade_by_pair {
            let day = Date::new(1925, 2, 1);
            let (with, without) = (tends_to(&data, w, day), tends_to(&data, &apart, day));
            let groups = BUILDING_GROUPS.len();
            let more = (a * groups..(a + 1) * groups)
                .filter(|&i| share(&with[i], b) > share(&without[i], b))
                .count();
            assert!(more > 0, "the union moves no preference");
        }

        // The United States and France have none: read, and nothing simulated.
        let bytes = s.save("probe", "probe").unwrap();
        let path = std::env::temp_dir().join(format!("bf-pair-probe-{}.save", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let done = probe(path.to_str().unwrap(), "BRA", "USA", 1);
        let none = probe(path.to_str().unwrap(), "USA", "FRA", 1);
        let after = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        done.unwrap();
        none.unwrap();
        assert!(after == bytes, "the probe changed the save");
        assert!(probe("/nowhere", "BRA", "USA", 0).is_err());
    }
}
