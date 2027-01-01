//! Study only: every colonial unit's movement and the metropole's account, year by year.
//! BF_DEBT: public debt added to every holder of colonies in January 1946, per mille of its GDP.
use bf_sim::borders::independence::{
    Answer, Demand, account, material, push, stances, tiredness, troops, value_terms,
};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::treaty::Proposal;
use bf_sim::war::crisis::War;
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
    let setup = rules.independence.clone().expect("independence is on");
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    let nudge = env("BF_PERTURB_PERMILLE");
    for m in &mut s.sim.world_mut().econ.markets {
        m.pool = m.pool.mul_ratio(1000 + nudge, 1000);
    }
    let debt = env("BF_DEBT");
    let case = std::env::var("BF_CASE").unwrap_or_default();
    let theatres = d.theatres.clone().unwrap();
    let mut seen = 0;
    // The dependent people of January 1926 and of January 1945, by region: (people, Raj).
    let mut bases: Vec<(i32, Vec<(i64, bool, Option<u16>)>)> = Vec::new();
    for y in 1926..=1961 {
        // The imposed input: from January 1946, the people of the subjects that are neither
        // dominions nor satellites are in the movement.
        if y == 1946 && env("BF_SUPPORT") > 0 {
            s.sim.run_until(Date::new(y, 1, 1));
            let support = env("BF_SUPPORT") as u16;
            let w = s.sim.world_mut();
            for k in ["RAJ", "IRQ", "TRJ", "OMA", "BHU", "KUW"] {
                if let Some(u) = w.independence.units.iter_mut().find(|u| u.key == k) {
                    u.movement.support = support;
                }
                for l in w.community_support.units.get_mut(k).into_iter().flatten() {
                    l.support = support;
                }
            }
        }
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
        // P: at war with all the reserve called up on the day of the measure, 1940 to 1945; the
        // forces of before come back the day after, so nothing else of a war enters.
        if (1940..=1945).contains(&y) && case == "P" {
            s.sim.run_until(Date::new(y, 1, 1));
            let w = s.sim.world_mut();
            let before = w.war.clone();
            let (owners, other) = owners_and_other(w);
            for &c in &owners {
                let c = &mut w.war.countries[usize::from(c)];
                c.formations.iter_mut().for_each(|f| f.called_up = true);
                c.reserve = 0;
            }
            w.war.conflicts.wars.push(War {
                id: u32::MAX,
                side_a: owners,
                side_b: vec![other],
                crisis: u32::MAX,
                demand: Proposal {
                    side_a: Vec::new(),
                    side_b: Vec::new(),
                    clauses: Vec::new(),
                    term_years: None,
                    notice_years: 0,
                },
                since: (y - 1, 9, 1),
            });
            s.sim.run_until(Date::new(y, 1, 3));
            s.sim.world_mut().war = before;
        }
        // X: the largest units of South and Southeast Asia, up to half its dependent people, leave
        // by agreement. Y: the same of Southeast Asia alone.
        if y == 1946 && (case == "X" || case == "Y") {
            s.sim.run_until(Date::new(y, 1, 1));
            let w = s.sim.world_mut();
            let place = |st: u16| {
                theatres
                    .of(st)
                    .map(|t| theatres.list[usize::from(t)].0.clone())
            };
            let mut there: Vec<(i64, String)> = Vec::new();
            for u in &w.independence.units {
                let n: i64 = (u.regions.iter())
                    .map(|&r| &w.econ.regions[r as usize])
                    .filter(|r| {
                        let p = place(r.state);
                        p.as_deref() == Some("southeast_asia")
                            || case == "X" && p.as_deref() == Some("south_asia")
                    })
                    .map(|r| r.population())
                    .sum();
                if n > 0 {
                    there.push((n, u.key.clone()));
                }
            }
            there.sort_by(|a, b| b.cmp(a));
            let all: i64 = there.iter().map(|x| x.0).sum();
            let mut done = 0;
            for (n, key) in there {
                if done * 2 >= all {
                    break;
                }
                done += n;
                println!("IMPOSED,{key},{}", n / 1000);
                let u = w.independence.units.iter_mut().find(|u| u.key == key);
                u.unwrap().demand = Some(Demand {
                    since: Date::new(y, 1, 1),
                    answer: Answer::Pending,
                    account: Default::default(),
                });
                w.independence.answers.push((key, Answer::Independence));
            }
        }
        if y == 1946 && debt > 0 {
            s.sim.run_until(Date::new(y, 1, 1));
            let w = s.sim.world_mut();
            let holds: std::collections::BTreeSet<u16> = (w.econ.regions.iter())
                .filter(|r| r.colony)
                .map(|r| r.market)
                .collect();
            for c in holds {
                let m = &mut w.econ.markets[usize::from(c)];
                m.money.debt_home += m.gdp_last_year.mul_ratio(debt, 1000);
            }
        }
        // The account the metropole reads tomorrow, before anyone leaves.
        s.sim.run_until(Date::new(y, 1, 1));
        {
            let w = s.world();
            let stance = stances(&setup.rules, w);
            for u in w.independence.units.iter().filter(|u| u.mobilized > 0) {
                let o = usize::from(u.owner);
                let a = account(&setup, w, u, &stance, material(&setup, w, o, &stance, y)).0;
                println!(
                    "PRE,{y},{},{},{},{},{},{},{}",
                    u.key,
                    u.mobilized,
                    a.value.raw(),
                    a.legitimacy.raw(),
                    a.international.raw(),
                    a.material.raw(),
                    troops(&setup, w, u, y).raw()
                );
            }
            // The account in money, finer than a thousandth of the GDP.
            for u in &w.independence.units {
                let o = usize::from(u.owner);
                let people: i64 = (u.regions.iter())
                    .map(|&r| w.econ.regions[r as usize].population())
                    .sum();
                let value = value_terms(&setup, w, u).map_or(Fixed::ZERO, |t| t.total());
                println!(
                    "MONEY,{y},{},{},{people},{},{}",
                    u.key,
                    u.owner,
                    u.mobilized,
                    value.raw()
                );
            }
            // Who presses each holder, and by which channel (issue Money).
            let inf = setup.influence.as_ref().unwrap();
            let all = bf_sim::influence::Readings::new(w, inf, y);
            let owners: std::collections::BTreeSet<u16> =
                w.independence.units.iter().map(|u| u.owner).collect();
            let tag = |c: u16| {
                w.countries
                    .iter()
                    .nth(usize::from(c))
                    .unwrap()
                    .1
                    .tag
                    .clone()
            };
            let mil = &setup.wake.as_ref().unwrap().military;
            for &o in &owners {
                let m = &w.econ.markets[usize::from(o)];
                let home: i64 = (w.econ.regions.iter())
                    .filter(|r| r.market == o && !r.colony)
                    .map(|r| r.population())
                    .sum();
                println!(
                    "HOLDER,{y},{o},{},{},{home},{},{},{},{}",
                    tag(o),
                    m.gdp_last_year.raw(),
                    bf_sim::war::crisis::land_men(mil, &w.war, usize::from(o)),
                    (bf_sim::econ::public::military_room(m, &setup.cat) * 52).raw(),
                    tiredness(&setup.rules, w, o, y),
                    material(&setup, w, usize::from(o), &stance, y).raw()
                );
                for (x, v) in bf_sim::influence::influence_on(w, inf, usize::from(o), y) {
                    if v[0] <= Fixed::ZERO {
                        continue;
                    }
                    let p = all.pair(usize::from(x), usize::from(o));
                    let parts: Vec<String> = (p.issues[0].channels.iter())
                        .map(|c| format!("{:?}:{}", c.kind, c.part.raw()))
                        .collect();
                    println!(
                        "PRESS,{y},{},{},{},{},{},{}",
                        tag(o),
                        tag(x),
                        stance[usize::from(x)],
                        v[0].raw(),
                        parts.join(" "),
                        p.issues[0].goodwill.raw()
                    );
                }
            }
            for (c, _) in w
                .countries
                .iter()
                .enumerate()
                .filter(|(_, c)| c.1.tag.as_str() == "USA")
            {
                let held: Vec<u32> = (w.econ.regions.iter())
                    .filter(|r| usize::from(r.market) == c && r.colony)
                    .map(|r| u32::from(r.state))
                    .collect();
                println!("USA,{y},{},{held:?}", stance[c]);
            }
            for p in w.war_memory.peaces.iter().flatten() {
                if p.until.year == y - 1 || p.until == Date::new(y, 1, 1) {
                    let tag = |c: u16| {
                        w.countries
                            .iter()
                            .nth(usize::from(c))
                            .unwrap()
                            .1
                            .tag
                            .clone()
                    };
                    println!(
                        "PEACE,{y},{},{},{:?},{},{},{}",
                        tag(p.country),
                        tag(p.against),
                        p.until,
                        p.support,
                        p.weeks,
                        w.war_memory.broke_away(p.country, p.against)
                    );
                }
            }
        }
        s.sim.run_until(Date::new(y, 1, 5));
        let w = s.world();
        let tags: Vec<&str> = w.countries.iter().map(|(_, c)| c.tag.as_str()).collect();
        let stance = stances(&setup.rules, w);
        let mut owners = std::collections::BTreeSet::new();
        for u in &w.independence.units {
            let o = usize::from(u.owner);
            owners.insert(o);
            let m = material(&setup, w, o, &stance, y);
            let a = account(&setup, w, u, &stance, m).0;
            let people: i64 = (u.regions.iter())
                .map(|&r| w.econ.regions[r as usize].population())
                .sum();
            let p = push(&setup, w, u, y);
            println!(
                "PUSH,{y},{},{},{},{},{}",
                u.key, p.spent, p.promise, p.example, u.seized
            );
            let ans = (u.demand.as_ref())
                .map_or("-".into(), |d| format!("{:?}{}", d.answer, d.since.year));
            println!(
                "UNIT,{y},{},{},{},{},{},{},{},{ans},{},{},{},{}",
                u.key,
                tags[o],
                people / 1000,
                u.movement.support,
                u.movement.pressure,
                u.movement.weakest,
                u.mobilized,
                a.value,
                a.legitimacy,
                a.international,
                a.material
            );
        }
        // The Raj's own men, for the report.
        owners.extend(tags.iter().position(|t| *t == "RAJ"));
        for o in owners {
            println!(
                "TIRED,{y},{},{}",
                tags[o],
                tiredness(&setup.rules, w, o as u16, y)
            );
            let m = &w.econ.markets[o];
            let mil = &setup.wake.as_ref().unwrap().military;
            println!(
                "ARMY,{y},{},{},{}",
                tags[o],
                bf_sim::war::crisis::land_men(mil, &w.war, o),
                bf_sim::econ::public::military_room(m, &setup.cat) * 52
                    / m.gdp_last_year.max(Fixed::ONE)
            );
            let k = &m.money;
            let all = k.debt_home + k.debt_bank + k.debt_abroad + k.debt_fx;
            let ratio = if m.gdp_last_year > Fixed::ZERO {
                all / m.gdp_last_year
            } else {
                Fixed::ZERO
            };
            println!(
                "OWNER,{y},{},{ratio},{},{},{}",
                tags[o],
                m.gdp_last_year.raw() / 1_000_000_000,
                w.politics.legitimacy.get(o).copied().unwrap_or(0),
                k.defaults
            );
        }
        for r in &w.independence.history[seen..] {
            println!(
                "GONE,{:?},{},{},{:?}",
                r.date,
                r.unit,
                tags[usize::from(r.owner)],
                r.how
            );
        }
        // The countries bound to another: how many, and their people.
        let mut bound: std::collections::BTreeMap<&str, i64> = Default::default();
        for r in &w.econ.regions {
            let c = usize::from(r.market);
            if setup.borders.overlord_of(w, c).is_some() {
                *bound.entry(tags[c]).or_default() += r.population();
            }
        }
        let list: Vec<String> = (bound.iter())
            .map(|(t, n)| format!("{t}:{}", n / 1_000_000))
            .collect();
        println!("BOUND,{y},{}", list.join(" "));
        seen = w.independence.history.len();
        let bond = |c: usize| setup.borders.subject_of(w, c);
        let dominion =
            |c: usize| bond(c).is_some_and(|b| b.kind == bf_sim::scenario::SubjectKind::Dominion);
        if y == 1926 || y == 1945 {
            let of = (w.econ.regions.iter())
                .map(|r| {
                    let c = usize::from(r.market);
                    let dependent = r.colony || bond(c).is_some() && !dominion(c);
                    let people = if dependent { r.population() } else { 0 };
                    // A colony made home soil of its metropole did not leave.
                    (
                        people,
                        tags[c] == "RAJ" && !r.colony,
                        r.colony.then_some(r.market),
                    )
                })
                .collect();
            bases.push((y, of));
        }
        // LEFT, year, base, with or without the Raj, people of the base, now sovereign, now under
        // a dominion (thousands).
        for (base, of) in &bases {
            for raj in [true, false] {
                let (mut all, mut free, mut dom) = (0i64, 0i64, 0i64);
                for (r, &(n, is_raj, metropole)) in w.econ.regions.iter().zip(of) {
                    if is_raj && !raj {
                        continue;
                    }
                    let c = usize::from(r.market);
                    all += n;
                    if !r.colony && dominion(c) {
                        dom += n;
                    } else if !r.colony && bond(c).is_none() && metropole != Some(r.market) {
                        free += n;
                    }
                }
                println!(
                    "LEFT,{y},{base},{raj},{},{},{}",
                    all / 1000,
                    free / 1000,
                    dom / 1000
                );
            }
        }
    }
}
