//! `BF_GROWTH_OUT=PATH`: what each state's output is made of, on the second Tuesday of July of
//! every year. Reads the world alone.

use std::fmt::Write as _;

use bf_sim::data::GameData;
use bf_sim::demography::education::ENROLS;
use bf_sim::econ::public::{self, CARE_PER_PERSON, PublicKinds};
use bf_sim::econ::week;
use bf_sim::economy::BUILDING_GROUPS;
use bf_sim::game::GameWorld;
use laplace_schelling::Fixed;

pub const HEAD: &str = "year,state,owner,colony,people,literacy,tfp,tfp_start,levels,capital,workers,base,with_tfp,with_tech,made,real,own_food,pools,births,deaths,life,tfr,f_survival,f_school,f_off_farm,f_comfort,f_pill,custom,food,comfort,care,medicine,pill,enrol1,enrol2,enrol3,target1,target2,target3,gap1,gap2,gap3,school1,school2,school3,hospital,pupils1,pupils2,pupils3,purse_share,purse_natives,revenue,works,treasury,with_start,groups\n";

/// A row for each state. `base` is what its plants would add, at base prices, with the
/// productivity of a level of the catalogue; then with the region's, with the techniques of the
/// country, with the inputs it got; `real` at the prices it sold for.
pub fn rows(out: &mut String, data: &GameData, w: &GameWorld, year: i32) {
    let cat = &data.catalogue;
    let f = Fixed::to_f64_lossy;
    let grain = cat.good("grain").map(usize::from);
    let kinds = PublicKinds::new(cat);
    let mut purses: Vec<Option<(f64, f64)>> = vec![None; w.econ.markets.len()];
    for (ri, r) in w.econ.regions.iter().enumerate() {
        let mi = usize::from(r.market);
        let m = &w.econ.markets[mi];
        let mut x = [0.0f64; 7];
        // The same region at its productivity of 1925: what it closed in since is the rest.
        let mut then = r.clone();
        then.tfp = r.tfp_start;
        let mut with_start = 0.0;
        let mut groups = [[0.0f64; 3]; BUILDING_GROUPS.len()];
        let mut levels = 0;
        for p in &r.plants {
            let b = &cat.buildings[usize::from(p.kind)];
            let method = &b.methods[usize::from(p.method)];
            let price = |g: u16| f(cat.goods[usize::from(g)].base_price);
            let made: f64 = method.outputs.iter().map(|(g, q)| f(*q) * price(*g)).sum();
            let used: f64 = method.inputs.iter().map(|(g, q)| f(*q) * price(*g)).sum();
            let sold: f64 = (method.outputs.iter())
                .map(|(g, q)| f(*q) * price(*g) * f(m.sell_ratio[usize::from(*g)]))
                .sum();
            let paid: f64 = (method.inputs.iter())
                .map(|(g, q)| f(*q) * price(*g) * f(m.buy_ratio[usize::from(*g)]))
                .sum();
            let on = p.levels as f64 * f(p.staffing) * f(p.utilization);
            let own = f(r.tfp_for(b));
            let all = f(bf_sim::econ::plant_tfp(r, m, b));
            let got = f(p.input_ratio);
            levels += p.levels;
            x[0] += p.levels as f64 * (made - used);
            x[1] += p.levels as f64 * f(p.staffing) * method.workers as f64;
            x[2] += on * (made - used);
            x[3] += on * own * (made - used);
            let start = f(then.tfp_for(b));
            with_start += on * start * (made - used);
            let g = &mut groups[usize::from(b.group_ix)];
            for (sum, by) in g.iter_mut().zip([start, own, all]) {
                *sum += on * by * (made - used);
            }
            x[4] += on * all * (made - used);
            x[5] += on * all * (made * got - used);
            x[6] += on * all * (sold * got - paid);
        }
        let own_food = grain.map_or(0.0, |g| {
            let own = week::subsistence_food(cat, r, m);
            f(own + week::peasant_surplus(m, own)) * f(cat.goods[g].base_price)
        });
        let key = (data.map.states.iter())
            .find(|d| d.id == r.state)
            .map_or("", |d| d.key.as_str());
        let owner = w
            .countries
            .iter()
            .nth(mi)
            .map_or("", |(_, c)| c.tag.as_str());
        let _ = write!(
            out,
            "{year},{key},{owner},{},{},{},{},{},{levels}",
            u8::from(r.colony),
            r.population(),
            f(r.literacy),
            f(r.tfp),
            f(r.tfp_start),
        );
        for v in x {
            let _ = write!(out, ",{v:.3}");
        }
        let _ = write!(out, ",{own_food:.3},{:.3}", f(m.pool));
        people(out, data, w, ri, &kinds);
        let (share, natives) = *purses[mi].get_or_insert_with(|| {
            let of = |x: &usize| usize::from(w.econ.regions[*x].market) == mi;
            let here: Vec<usize> = (0..w.econ.regions.len()).filter(of).collect();
            let purse = public::colonial_purse(&w.econ, m, &here);
            (f(purse.share), f(purse.natives))
        });
        let b = &m.budget;
        let _ = write!(
            out,
            ",{share},{natives},{:.3},{:.3},{:.3}",
            f(b.revenue_avg),
            f(b.works),
            f(m.treasury)
        );
        // By building group: at the productivity of 1925, at today's, with the techniques.
        let by_group = groups.map(|[a, b, c]| format!("{a:.2}:{b:.2}:{c:.2}"));
        let _ = writeln!(out, ",{with_start:.3},{}", by_group.join(";"));
    }
}

/// The births, deaths and schooling of region `ri` and what they come from, as columns.
fn people(out: &mut String, data: &GameData, w: &GameWorld, ri: usize, kinds: &PublicKinds) {
    let cat = &data.catalogue;
    let f = Fixed::to_f64_lossy;
    let r = &w.econ.regions[ri];
    let mut all: Vec<f64> = Vec::new();
    match w.demography.vital.get(ri) {
        Some(v) => {
            all.extend([v.births, v.deaths, v.life, v.tfr].map(f));
            all.extend(v.fertility_terms.map(f));
        }
        None => all.extend([0.0; 9]),
    }
    all.push(w.family_custom.get(ri).map_or(0.0, |&c| f64::from(c)));
    let n = r.population().max(1) as f64;
    for need in [0, 2] {
        let sum: f64 = (r.pops.iter())
            .map(|p| p.size as f64 * f(p.satisfaction[need]))
            .sum();
        all.push(sum / n);
    }
    all.push(f(public::coverage(cat, r, kinds.hospital, CARE_PER_PERSON)));
    let effects = w.research.effects.get(usize::from(r.market));
    all.extend(effects.map_or([0.0; 2], |e| [f(e[0]), f(e[1])]));
    match w.education.regions.get(ri) {
        Some(s) => {
            for of in [&s.enrolment, &s.target, &s.gap] {
                all.extend(of.map(f64::from));
            }
        }
        None => all.extend([0.0; 9]),
    }
    let made = |k: Option<usize>| k.map_or(0.0, |k| f(public::yearly_output(cat, r, k)));
    all.extend(kinds.schools.map(made));
    all.push(made(kinds.hospital));
    all.extend(ENROLS.clone().map(|ages| {
        w.demography
            .ages
            .get(ri)
            .map_or(0.0, |of| ages.map(|g| of[g].max(0) as f64).sum())
    }));
    for v in all {
        let _ = write!(out, ",{v:.4}");
    }
}
