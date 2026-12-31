//! A change of method read ahead (`econ::method_ahead`), against what the world then does.

use std::path::PathBuf;
use std::time::Instant;

use bf_sim::data::GameData;
use bf_sim::econ::method_ahead::{Ahead, GoodAhead, Imports, Shift, ahead, of_the_state, whole};
use bf_sim::econ::supply::Contracted;
use bf_sim::econ::{Unlocks, monthly};
use bf_sim::game::{GameWorld, Session};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

fn data() -> GameData {
    GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn until(s: &mut Session, day: Date) {
    while s.clock().date < day {
        s.sim.step();
    }
}

fn country(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// Without a change the two readings are the same; opening paper users raises the price of paper
/// and never lowers what is asked for.
#[test]
fn only_the_change_moves_the_reading() {
    let d = data();
    let rules = d.rules();
    let (cat, tree) = (rules.catalogue.clone(), rules.tree.clone());
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    until(&mut s, Date::new(1925, 2, 3));
    let w = s.sim.world();
    let mi = country(w, "BRA");
    let same = ahead(&cat, tree.as_deref(), w, mi, &[], Imports::Spare, false);
    assert!(same.goods.iter().all(|g| g.price.still == g.price.then));
    assert!(same.kinds.iter().all(|k| k.profit.still == k.profit.then));

    let paper = cat.goods.iter().position(|g| g.key == "paper").unwrap() as u16;
    let (kind, method) = (cat.buildings.iter().enumerate())
        .find_map(|(k, b)| {
            let takes = |m: &bf_sim::econ::catalogue::Method| {
                m.inputs.iter().any(|i| i.0 == paper) && !m.outputs.iter().any(|o| o.0 == paper)
            };
            Some((k as u16, b.methods.iter().position(takes)? as u8))
        })
        .unwrap();
    let region = (w.econ.regions.iter())
        .position(|r| usize::from(r.market) == mi)
        .unwrap() as u32;
    let open = Shift {
        region,
        kind,
        from: None,
        to: method,
        levels: 200,
    };
    let more = ahead(
        &cat,
        tree.as_deref(),
        w,
        mi,
        &[open],
        Imports::AsToday,
        false,
    );
    let line = |a: &Ahead| -> GoodAhead { *a.goods.iter().find(|g| g.good == paper).unwrap() };
    let p = line(&more);
    assert!(p.demand.then > p.demand.still, "{p:?}");
    assert!(p.price.then >= p.price.still, "{p:?}");
}

/// Where an order reaches only the state's levels, the reading moves those alone.
#[test]
fn an_order_for_the_states_levels_moves_only_those() {
    let d = data();
    let mut w = d.new_world();
    let mi = country(&w, "BRA");
    let (ri, kind, from, levels) = (w.econ.regions.iter().enumerate())
        .filter(|(_, r)| usize::from(r.market) == mi)
        .find_map(|(ri, r)| {
            let p = (r.plants.iter()).find(|p| {
                let methods = &d.catalogue.buildings[usize::from(p.kind)].methods;
                p.levels > 3 && methods.len() > 1 && w.industry.state_level(ri, p.kind) == 0
            })?;
            Some((ri, p.kind, p.method, p.levels))
        })
        .unwrap();
    let to = u8::from(from == 0);
    let at = Some(ri as u32);
    assert!(of_the_state(&w, mi, at, kind, to).is_empty());
    w.industry.add_state_level(ri, kind, 3);
    let moved = |s: &[Shift]| s.iter().map(|s| s.levels).sum::<i64>();
    assert_eq!(moved(&of_the_state(&w, mi, at, kind, to)), 3);
    assert_eq!(moved(&whole(&w, mi, at, kind, to)), levels);
}

/// What is owed abroad leaves whole: in a shortage the home gets less than if the same exports
/// were free, as in the week (`week::close_good`).
#[test]
fn a_contract_is_served_before_the_home() {
    let d = data();
    let rules = d.rules();
    let (cat, tree) = (rules.catalogue.clone(), rules.tree.clone());
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    until(&mut s, Date::new(1925, 2, 3));
    let mut w = s.sim.world().clone();
    let mi = country(&w, "BRA");
    let m = &mut w.econ.markets[mi];
    let good = cat.goods.iter().position(|g| g.key == "coffee").unwrap();
    let sent = -m.net_import[good];
    assert!(sent > Fixed::ZERO, "Brazil exports coffee");
    // Short at home: it asks for all it makes, beside what leaves.
    m.demand[good] = m.demand[good] + m.supply[good];
    let met = |w: &GameWorld| {
        let read = ahead(&cat, tree.as_deref(), w, mi, &[], Imports::AsToday, false);
        let line = read.goods.iter().find(|g| usize::from(g.good) == good);
        line.unwrap().met.still
    };
    let free = met(&w);
    w.econ.markets[mi].contracted = vec![Contracted {
        good: good as u16,
        left: sent,
        came: Fixed::ZERO,
    }];
    let owed = met(&w);
    assert!(owed < free, "{owed:?} under contract, {free:?} free");
}

/// The error of the reading (`docs`: the measure behind the method's page): each country is run a
/// year with a kind's main method fixed and with another in all its plants, and both readings are
/// set against the last quarter of the two worlds. `cargo test --release -- --ignored`.
#[test]
#[ignore = "a measure: two years of the world for each case"]
fn measure_against_the_world() {
    let d = data();
    let rules = d.rules();
    let (cat, tree) = (rules.catalogue.clone(), rules.tree.clone());
    let switches = rules.switches;
    let from = Date::new(1926, 1, 6);
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    until(&mut s, from);
    let world = s.sim.world().clone();
    let mut seen = Vec::new();
    for tag in ["BRA", "GBR", "USA", "NLD", "SWE", "ARG"] {
        let mi = country(&world, tag);
        for key in ["paper", "electricity", "transportation"] {
            let g = cat.goods.iter().position(|g| g.key == key).unwrap() as u16;
            let unlocks = Unlocks::new(&cat, 1926, tree.as_deref(), &world.research)
                .with_own_input(switches.own_input_fix)
                .with_input_loss(switches.method_by_input_loss);
            let m = &world.econ.markets[mi];
            let mut best: Option<(Fixed, u16, u8, u8)> = None;
            for (k, b) in cat.buildings.iter().enumerate() {
                let mut levels = vec![0i64; b.methods.len()];
                for r in (world.econ.regions.iter()).filter(|r| usize::from(r.market) == mi) {
                    for p in r.plants.iter().filter(|p| usize::from(p.kind) == k) {
                        levels[usize::from(p.method)] += p.levels;
                    }
                }
                let Some((main, n)) = levels.iter().enumerate().max_by_key(|e| e.1) else {
                    continue;
                };
                if *n == 0 {
                    continue;
                }
                let takes = |x: usize| -> Fixed {
                    let i = &b.methods[x].inputs;
                    i.iter().filter(|i| i.0 == g).map(|i| i.1).sum()
                };
                for to in 0..b.methods.len() {
                    if to == main
                        || !monthly::method_usable(&cat, k, to, &unlocks, mi, &m.buy_ratio)
                    {
                        continue;
                    }
                    let more = (takes(to) - takes(main)) * *n;
                    if more > Fixed::ZERO && best.is_none_or(|x| more > x.0) {
                        best = Some((more, k as u16, main as u8, to as u8));
                    }
                }
            }
            let Some((_, kind, main, to)) = best else {
                println!("CASO {tag} {key}: nenhum método disponível toma mais");
                continue;
            };
            // The same change answers for more than one good.
            if seen.contains(&(mi, kind, main, to)) {
                continue;
            }
            seen.push((mi, kind, main, to));
            let b = &cat.buildings[usize::from(kind)];
            println!(
                "CASO {tag} {key}: {} {} → {}",
                b.key,
                b.methods[usize::from(main)].key,
                b.methods[usize::from(to)].key
            );
            let start = |method: u8| -> GameWorld {
                let mut w = world.clone();
                for x in whole(&w, mi, None, kind, method) {
                    let r = &mut w.econ.regions[x.region as usize];
                    let n = r.leave_method(kind, x.from.unwrap(), x.levels);
                    r.plant_with(kind, method).levels += n;
                    r.drop_empty_twins(kind);
                }
                w.industry.set_method(mi, kind, Some(method));
                w
            };
            let control = start(main);
            let shifts = whole(&control, mi, None, kind, to);
            let t = Instant::now();
            let read = [Imports::AsToday, Imports::Spare].map(|i| {
                ahead(
                    &cat,
                    tree.as_deref(),
                    &control,
                    mi,
                    &shifts,
                    i,
                    switches.wage_by_scarcity,
                )
            });
            println!(
                "  leitura: {:.1} ms as duas",
                t.elapsed().as_secs_f64() * 1e3
            );
            let year = |w: GameWorld| {
                let mut s = Session::new(w, 1925, from, 2, Some(d.rules()));
                let mut sums: Vec<[f64; 4]> = Vec::new();
                for week in 0..52 {
                    let day = Date::from_days(s.clock().date.to_days() + 7);
                    until(&mut s, day);
                    if week < 39 {
                        continue;
                    }
                    let now = figures(s.sim.world(), &cat, mi, kind, &read[0]);
                    sums.resize(now.len(), [0.0; 4]);
                    for (a, b) in sums.iter_mut().zip(now) {
                        for i in 0..4 {
                            a[i] += b[i] / 13.0;
                        }
                    }
                }
                let w = s.sim.world();
                let still = (w.econ.regions.iter())
                    .filter(|r| usize::from(r.market) == mi)
                    .flat_map(|r| &r.plants)
                    .filter(|p| p.kind == kind)
                    .fold([0i64; 8], |mut a, p| {
                        a[usize::from(p.method).min(7)] += p.levels;
                        a
                    });
                println!("  níveis por método no fim: {still:?}");
                sums
            };
            // The year's own spread: every pool 3 per mille larger or smaller, without the change.
            let nudged = |n: i64| {
                let mut w = control.clone();
                for m in &mut w.econ.markets {
                    m.pool = m.pool.mul_ratio(1000 + n, 1000);
                }
                w
            };
            let spread = [nudged(3), nudged(-3)].map(year);
            let (c, t) = (year(control), year(start(to)));
            compare(&cat, &read, &c, &t, g);
            for n in &spread {
                println!("RUIDO, sem a troca (a coluna do mundo):");
                compare(&cat, &read, &c, n, g);
                let last = |x: &[[f64; 4]]| x.last().unwrap()[0];
                println!("  RUIDO lucro {:.0} → {:.0}", last(&c), last(n));
            }
            let (c, t) = (c.last().unwrap(), t.last().unwrap());
            let k = |i: usize| (read[i].kinds.iter().find(|x| x.kind == kind)).unwrap();
            for (i, name) in ["A", "B"].iter().enumerate() {
                let (v, p) = (k(i).value, k(i).profit);
                println!(
                    "  {name} valor {:.0} → {:.0}; lucro {:.0} → {:.0}",
                    f(v.still),
                    f(v.then),
                    f(p.still),
                    f(p.then)
                );
            }
            println!("  MUNDO lucro {:.0} → {:.0}", c[0], t[0]);
        }
    }
}

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

/// Price, share found, demand and supply of each line of `like`; last, the profit of `kind`.
fn figures(
    w: &GameWorld,
    cat: &bf_sim::econ::Catalogue,
    mi: usize,
    kind: u16,
    like: &Ahead,
) -> Vec<[f64; 4]> {
    let m = &w.econ.markets[mi];
    let mut out: Vec<[f64; 4]> = (like.goods.iter())
        .map(|g| {
            let x = usize::from(g.good);
            match g.region {
                None => [m.price[x], m.buy_ratio[x], m.demand[x], m.supply[x]].map(f),
                Some(ri) => {
                    let li = cat.local.iter().position(|l| *l == g.good).unwrap();
                    let l = &w.econ.regions[ri as usize].local[li];
                    [l.price, l.buy, l.demand, Fixed::ZERO].map(f)
                }
            }
        })
        .collect();
    let profit: Fixed = (w.econ.regions.iter())
        .filter(|r| usize::from(r.market) == mi)
        .flat_map(|r| &r.plants)
        .filter(|p| p.kind == kind)
        .map(|p| p.profit)
        .sum();
    out.push([f(profit), 0.0, 0.0, 0.0]);
    out
}

/// Price moved in percent, share found before and after.
type Moved = (f64, f64, f64);
/// A good, the two readings and the world, the states short of it, and the states read.
type Row = (u16, Moved, Moved, Moved, [usize; 4], usize);

/// The goods the readings or the world move most, side by side.
fn compare(
    cat: &bf_sim::econ::Catalogue,
    read: &[Ahead; 2],
    control: &[[f64; 4]],
    treated: &[[f64; 4]],
    asked: u16,
) {
    let up = |a: f64, b: f64| if a > 0.0 { (b / a - 1.0) * 100.0 } else { 0.0 };
    let mut rows: Vec<Row> = Vec::new();
    for g in 0..cat.goods.len() as u16 {
        let lines: Vec<usize> = (0..read[0].goods.len())
            .filter(|&i| read[0].goods[i].good == g)
            .collect();
        if lines.is_empty() {
            continue;
        }
        // A local good is weighed over its states by what they ask for.
        let mean = |v: &dyn Fn(usize) -> (f64, f64)| -> f64 {
            let (mut n, mut d) = (0.0, 0.0);
            for &i in &lines {
                let (x, weight) = v(i);
                n += x * weight;
                d += weight;
            }
            if d > 0.0 { n / d } else { 0.0 }
        };
        let told = |k: usize| {
            let p = |i: usize| read[k].goods[i];
            (
                up(
                    mean(&|i| (f(p(i).price.still), f(p(i).demand.still))),
                    mean(&|i| (f(p(i).price.then), f(p(i).demand.then))),
                ),
                mean(&|i| (f(p(i).met.still), f(p(i).demand.still))),
                mean(&|i| (f(p(i).met.then), f(p(i).demand.then))),
            )
        };
        let price = |v: &[[f64; 4]]| mean(&|i| (v[i][0], v[i][2]));
        let met = |v: &[[f64; 4]]| mean(&|i| (v[i][1], v[i][2]));
        let was = (
            up(price(control), price(treated)),
            met(control),
            met(treated),
        );
        // States where the good is short, told and seen.
        let short = |x: &dyn Fn(usize) -> f64| lines.iter().filter(|&&i| x(i) < 0.95).count();
        let states = [
            short(&|i| f(read[1].goods[i].met.still)),
            short(&|i| f(read[1].goods[i].met.then)),
            short(&|i| control[i][1]),
            short(&|i| treated[i][1]),
        ];
        rows.push((g, told(0), told(1), was, states, lines.len()));
    }
    let size = |r: &Row| (r.1.0.abs()).max(r.2.0.abs()).max(r.3.0.abs());
    rows.sort_by(|a, b| {
        (b.0 == asked, size(b))
            .partial_cmp(&(a.0 == asked, size(a)))
            .unwrap()
    });
    println!(
        "  bem | preço % A, B, mundo | achado B antes→depois, mundo antes→depois | estados em falta B, mundo"
    );
    for (g, a, b, w, s, n) in rows.iter().take(9) {
        println!(
            "  {:<22} {:>7.1} {:>7.1} {:>7.1} | {:.2}→{:.2}  {:.2}→{:.2} | {}→{} {}→{} de {n}",
            cat.goods[usize::from(*g)].key,
            a.0,
            b.0,
            w.0,
            b.1,
            b.2,
            w.1,
            w.2,
            s[0],
            s[1],
            s[2],
            s[3]
        );
    }
}
