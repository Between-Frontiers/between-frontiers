//! The player's market good by good, for the economy window's goods tab: the price against the
//! base and the world's, what the country makes and uses, what crosses its border, and the
//! market's stock of a storable good. The market keeps last week's figures; they are shown a
//! year at that pace (week × 52), in dollars at base prices so the goods add up. Read once a
//! month.
//!
//! What the country asks for is the market's demand less what went abroad, which the market
//! counts as demand; what is short is the part of it nobody met. A plant that does not sell cuts
//! its output, and the market then looks even: the capacity left idle counts as plenty too.

use bf_sim::econ::{Catalogue, Market, Plant, Region};
use bf_sim::game::GameWorld;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

/// Where a good stops being in step with what is asked of it. All shares, 0–1.
pub mod limits {
    /// Of what is asked for, unmet: from here the good is short.
    pub const SHORT: f64 = 0.03;
    /// Of what is asked for, imported: from here the good comes from abroad.
    pub const ABROAD: f64 = 0.25;
    /// Of what is made, unsold: from here there is too much of it.
    pub const UNSOLD: f64 = 0.05;
    /// Of the capacity, idle for want of buyers: from here there is too much of it.
    pub const IDLE: f64 = 0.15;
    /// Of the capacity, lost to missing workers or inputs: from here it is the reason given.
    pub const LOST: f64 = 0.10;
    /// Of a state's demand for a local good, unmet: from here the state is short.
    pub const STATE: f64 = 0.05;
    /// Over the base price: from here the price is high, and from there it is low.
    pub const DEAR: f64 = 1.25;
    pub const CHEAP: f64 = 0.80;
    /// Against last year's price: from here it rises or falls.
    pub const TREND: f64 = 0.05;
}

/// How a good stands against what the country asks for, the worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Situation {
    Short,
    Abroad,
    Plenty,
    Even,
}

/// Why it stands so, from the plants that make it; shares of their capacity.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// No plant makes it (of a local good: none in the states that lack it).
    NobodyMakes,
    NoWorkers(f64),
    /// The input most lacking (good key).
    NoInput(f64, String),
    /// Plants run under their capacity: they follow what they sold.
    Idle(f64),
    /// Everything runs.
    AtLimit,
    NobodyAsks,
    /// Made and not sold.
    Unsold,
    /// Even, at a high price.
    Dear,
}

/// The price against last year's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trend {
    Rising,
    #[default]
    Steady,
    Falling,
}

/// A good that clears state by state (transport; electricity before the national grid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    /// Index in `Catalogue::local`, as the infrastructure lens counts them.
    pub index: usize,
    /// States that lack it, and those that ask for it.
    pub short: usize,
    pub states: usize,
}

/// What the market did of one good last week, in units.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figures {
    /// Asked for in the country, what went abroad left out.
    pub asked: f64,
    /// Of it, what was met.
    pub used: f64,
    pub made: f64,
    pub imports: f64,
    pub exports: f64,
    /// Made, and neither used nor sent abroad.
    pub unsold: f64,
    /// Of the plants that make it.
    pub capacity: Capacity,
    pub local: Option<Local>,
}

/// What the plants of a good could make, and what took the rest, in units a week.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Capacity {
    pub full: f64,
    pub no_workers: f64,
    pub no_input: f64,
    pub idle: f64,
    /// The input that took most (good index).
    pub input: Option<u16>,
}

impl Figures {
    pub fn short(&self) -> f64 {
        (self.asked - self.used).max(0.0)
    }

    pub fn situation(&self) -> Situation {
        let of = |x: f64, whole: f64| if whole > 0.0 { x / whole } else { 0.0 };
        if of(self.short(), self.asked) > limits::SHORT {
            Situation::Short
        } else if of(self.imports, self.asked) > limits::ABROAD {
            Situation::Abroad
        } else if of(self.unsold, self.made) > limits::UNSOLD
            || of(self.capacity.idle, self.capacity.full) > limits::IDLE
        {
            Situation::Plenty
        } else {
            Situation::Even
        }
    }

    /// The reason, for a good at `price` over its base.
    pub fn why(&self, cat: &Catalogue, price: f64) -> Option<Why> {
        let c = &self.capacity;
        let of = |x: f64| if c.full > 0.0 { x / c.full } else { 0.0 };
        match self.situation() {
            Situation::Short | Situation::Abroad => {
                if c.full <= 0.0 {
                    return Some(Why::NobodyMakes);
                }
                let (workers, input, idle) = (of(c.no_workers), of(c.no_input), of(c.idle));
                let most = workers.max(input).max(idle);
                Some(if most < limits::LOST {
                    Why::AtLimit
                } else if workers >= most {
                    Why::NoWorkers(workers)
                } else if input >= most {
                    let key = c.input.and_then(|g| cat.goods.get(usize::from(g)));
                    match key {
                        Some(g) => Why::NoInput(input, g.key.clone()),
                        None => Why::Idle(input),
                    }
                } else {
                    Why::Idle(idle)
                })
            }
            Situation::Plenty => Some(if self.asked <= 0.0 && self.exports <= 0.0 {
                Why::NobodyAsks
            } else if of(c.idle) > limits::IDLE {
                Why::Idle(of(c.idle))
            } else {
                Why::Unsold
            }),
            Situation::Even => (price > limits::DEAR).then_some(Why::Dear),
        }
    }
}

/// Reads good `g` of a market whose states are `regions`. `grid`: the local good already flows
/// across the country (`econ::local::national`).
pub fn figures(cat: &Catalogue, m: &Market, regions: &[&Region], g: u16, grid: bool) -> Figures {
    let at = |v: &[Fixed]| v.get(usize::from(g)).map_or(0.0, |x| f(*x));
    let net = at(&m.net_import);
    let (imports, exports) = (net.max(0.0), (-net).max(0.0));
    let made = (at(&m.supply) - imports).max(0.0);
    let asked = (at(&m.demand) - exports).max(0.0);
    let li = cat.local.iter().position(|l| *l == g).filter(|_| !grid);
    let mut local = None;
    let mut used = asked * at(&m.buy_ratio);
    // Of a local good the market's ratio is only the country-wide buyers': the states' come
    // from each of them.
    let lacks = |r: &Region| {
        li.and_then(|li| r.local.get(li))
            .is_some_and(|l| l.demand.is_positive() && 1.0 - f(l.buy) > limits::STATE)
    };
    if let Some(li) = li {
        let here = || regions.iter().filter_map(|r| r.local.get(li));
        let states: f64 = here().map(|l| f(l.demand)).sum();
        let met: f64 = here().map(|l| f(l.demand) * f(l.buy)).sum();
        used = met + (asked - states).max(0.0) * at(&m.buy_ratio);
        local = Some(Local {
            index: li,
            short: regions.iter().filter(|r| lacks(r)).count(),
            states: here().filter(|l| l.demand.is_positive()).count(),
        });
    }
    let used = used.min(asked);
    let only_lacking = local.is_some_and(|l| l.short > 0);
    let capacity = capacity(
        cat,
        m,
        regions
            .iter()
            .copied()
            .filter(|r| !only_lacking || lacks(r)),
        g,
        |i| cat.local.iter().position(|l| *l == i),
    );
    Figures {
        asked,
        used,
        made,
        imports,
        exports,
        unsold: (made + imports - used - exports).max(0.0),
        capacity,
        local,
    }
}

/// What the plants of `regions` that make `g` could make of it, and what they lost.
fn capacity<'a>(
    cat: &Catalogue,
    m: &Market,
    regions: impl Iterator<Item = &'a Region>,
    g: u16,
    local: impl Fn(u16) -> Option<usize>,
) -> Capacity {
    let mut out = Capacity::default();
    // Value missing of each input.
    let mut missing: std::collections::BTreeMap<u16, f64> = Default::default();
    for r in regions {
        for p in r.plants.iter().filter(|p| p.levels > 0) {
            let Some((method, main, q)) = output_of(cat, p, g) else {
                continue;
            };
            let b = &cat.buildings[usize::from(p.kind)];
            let full = q * p.levels as f64 * f(bf_sim::econ::plant_tfp(r, m, b));
            let staffed = full * f(p.staffing);
            let fed = staffed * f(p.input_ratio);
            out.full += full;
            out.no_workers += full - staffed;
            out.no_input += staffed - fed;
            // A plant follows the sales of its main output: the rest says nothing of the others.
            if main {
                out.idle += fed * (1.0 - f(p.utilization));
            }
            if staffed - fed > 0.0 {
                for (i, want) in &method.inputs {
                    if method.fading.iter().any(|(x, _)| x == i) {
                        continue;
                    }
                    let got = local(*i)
                        .and_then(|li| r.local.get(li))
                        .map(|l| l.buy)
                        .or_else(|| m.buy_ratio.get(usize::from(*i)).copied())
                        .map_or(1.0, f);
                    let base = cat
                        .goods
                        .get(usize::from(*i))
                        .map_or(0.0, |d| f(d.base_price));
                    *missing.entry(*i).or_default() +=
                        f(*want) * base * (1.0 - got).max(0.0) * p.levels as f64 * f(p.staffing);
                }
            }
        }
    }
    out.input = missing
        .into_iter()
        .filter(|(_, v)| *v > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    out
}

/// The plant's method, whether `g` is its main output, and how much of it a level makes.
fn output_of<'c>(
    cat: &'c Catalogue,
    p: &Plant,
    g: u16,
) -> Option<(&'c bf_sim::econ::catalogue::Method, bool, f64)> {
    let method = cat
        .buildings
        .get(usize::from(p.kind))?
        .methods
        .get(usize::from(p.method))?;
    let k = method.outputs.iter().position(|(o, _)| *o == g)?;
    Some((method, k == 0, f(method.outputs[k].1)))
}

/// `price` against the last closed year of `years` before `year`.
pub fn trend(price: f64, years: &[(i32, f64)], year: i32) -> Trend {
    let last = years.iter().filter(|y| y.0 < year).max_by_key(|y| y.0);
    match last {
        Some((_, was)) if *was > 0.0 && price > was * (1.0 + limits::TREND) => Trend::Rising,
        Some((_, was)) if price < was * (1.0 - limits::TREND) => Trend::Falling,
        _ => Trend::Steady,
    }
}

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

/// One good of the market.
#[derive(Clone, Debug, PartialEq)]
pub struct GoodRow {
    /// Index into the catalogue's goods.
    pub good: u16,
    pub key: String,
    pub category: String,
    /// The market's price over the base price, and the world's.
    pub price: f64,
    pub world: f64,
    /// A year at last week's pace, dollars at base prices.
    pub made: f64,
    pub used: f64,
    pub imports: f64,
    pub exports: f64,
    /// What the country asks for, what of it nobody met, and what was made and not sold.
    pub asked: f64,
    pub short: f64,
    pub unsold: f64,
    /// What plants idle for want of buyers could make besides.
    pub idle: f64,
    pub situation: Situation,
    pub why: Option<Why>,
    pub local: Option<Local>,
    pub trend: Trend,
    /// The market's stock of a storable good (`econ::stock`), at base prices; `None` for a
    /// good that does not keep.
    pub stock: Option<f64>,
    /// The price over the base, year by year, in the years the good had a market here
    /// (`econ::series`, from save 45).
    pub price_years: Vec<(i32, f64)>,
    /// Buildings whose methods make it (catalogue index and key), and the keys of those that
    /// take it.
    pub makers: Vec<(u16, String)>,
    pub takers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoodsView {
    pub month: (i32, u8),
    pub goods: Vec<GoodRow>,
}

/// The player's market, good by good; `None` without a player or an economy. Goods not yet
/// available, and those nobody makes, asks for or trades, are left out.
pub fn read(
    world: &GameWorld,
    tag: &str,
    cat: &Catalogue,
    tree: Option<&bf_sim::research::TechTree>,
    date: Date,
) -> Option<GoodsView> {
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)?;
    let m = world.econ.markets.get(ci)?;
    let regions: Vec<&Region> = world
        .econ
        .regions
        .iter()
        .filter(|r| usize::from(r.market) == ci)
        .collect();
    let grids = bf_sim::econ::local::national(cat, tree, &world.research, world.econ.markets.len());
    let mut goods = Vec::new();
    for (g, d) in cat.goods.iter().enumerate() {
        if d.available_from > date.year {
            continue;
        }
        let base = f(d.base_price);
        let at = |q: f64| q * base;
        let gi = g as u16;
        let grid = cat
            .local
            .iter()
            .position(|l| *l == gi)
            .is_some_and(|li| grids[ci][li]);
        let w = figures(cat, m, &regions, gi, grid);
        let stock = d.stock.map(|_| at(f(world.stocks.of(ci, g))));
        // A good asked for and met by nobody is listed: it is the one to build.
        if w.made <= 0.0
            && w.asked <= 0.0
            && w.imports <= 0.0
            && w.exports <= 0.0
            && stock.is_none_or(|s| s <= 0.0)
        {
            continue;
        }
        let makers = (0..cat.buildings.len())
            .filter(|&b| {
                cat.buildings[b]
                    .methods
                    .iter()
                    .any(|me| me.outputs.iter().any(|(o, _)| *o == gi))
            })
            .map(|b| (b as u16, cat.buildings[b].key.clone()))
            .collect();
        let takers = (0..cat.buildings.len())
            .filter(|&b| {
                cat.buildings[b]
                    .methods
                    .iter()
                    .any(|me| me.inputs.iter().any(|(i, _)| *i == gi))
            })
            .map(|b| cat.buildings[b].key.clone())
            .collect();
        let price = |p: Option<&Fixed>| {
            if base > 0.0 {
                p.map_or(1.0, |x| f(*x) / base)
            } else {
                1.0
            }
        };
        let price_years: Vec<(i32, f64)> = world
            .series
            .prices
            .iter()
            .filter(|y| usize::from(y.market) == ci)
            .filter_map(|y| {
                let pm = *y.per_mille.get(g)?;
                (pm > 0).then(|| (y.year, f64::from(pm) / 1000.0))
            })
            .collect();
        let now = price(m.price.get(g));
        let year = |q: f64| at(q) * 52.0;
        goods.push(GoodRow {
            trend: trend(now, &price_years, date.year),
            price_years,
            good: gi,
            key: d.key.clone(),
            category: d.category.clone(),
            price: now,
            world: price(world.econ.world_price.get(g)),
            made: year(w.made),
            used: year(w.used),
            imports: year(w.imports),
            exports: year(w.exports),
            asked: year(w.asked),
            short: year(w.short()),
            unsold: year(w.unsold),
            idle: year(w.capacity.idle),
            situation: w.situation(),
            why: w.why(cat, now),
            local: w.local,
            stock,
            makers,
            takers,
        });
    }
    Some(GoodsView {
        month: (date.year, date.month),
        goods,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bf_sim::econ::Building;
    use bf_sim::econ::catalogue::{Good, Method};
    use bf_sim::econ::milli;
    use bf_sim::econ::state::LocalGood;

    const WHEAT: u16 = 0;
    const CEMENT: u16 = 1;
    const STEEL: u16 = 2;
    const TOOLS: u16 = 3;
    const TRANSPORT: u16 = 4;

    fn good(key: &str) -> Good {
        Good {
            key: key.into(),
            category: "industrial".into(),
            base_price: Fixed::from_int(10),
            available_from: 1925,
            tradable: true,
            local: key == "transport",
            split: false,
            national_with: None,
            stock: None,
        }
    }

    /// Five goods, each made by the building of its index, ten a level a week; tools take steel
    /// and wheat.
    fn cat() -> Catalogue {
        let keys = ["wheat", "cement", "steel", "tools", "transport"];
        Catalogue {
            goods: keys.iter().map(|k| good(k)).collect(),
            local: vec![TRANSPORT],
            buildings: keys
                .iter()
                .enumerate()
                .map(|(g, k)| Building {
                    key: (*k).into(),
                    methods: vec![Method {
                        outputs: vec![(g as u16, Fixed::from_int(10))],
                        inputs: if g as u16 == TOOLS {
                            vec![(STEEL, Fixed::from_int(4)), (WHEAT, Fixed::from_int(4))]
                        } else {
                            Vec::new()
                        },
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    /// A market where each good has (supply, demand, net import), the ratios as the week sets
    /// them (`week::clear_market`).
    fn market(rows: [(i64, i64, i64); 5]) -> Market {
        let fill = |x: i64, of: i64| {
            if of > 0 {
                Fixed::from_ratio(x, of)
            } else {
                Fixed::ONE
            }
        };
        let col = |c: fn(&(i64, i64, i64)) -> i64| {
            rows.iter()
                .map(|r| Fixed::from_int(c(r)))
                .collect::<Vec<_>>()
        };
        Market {
            supply: col(|r| r.0),
            demand: col(|r| r.1),
            net_import: col(|r| r.2),
            buy_ratio: rows.iter().map(|r| fill(r.0.min(r.1), r.1)).collect(),
            sell_ratio: rows.iter().map(|r| fill(r.0.min(r.1), r.0)).collect(),
            ..Default::default()
        }
    }

    fn plant(kind: u16, levels: i64) -> Plant {
        Plant {
            levels,
            staffing: Fixed::ONE,
            ..Plant::empty(kind)
        }
    }

    fn state(plants: Vec<Plant>) -> Region {
        Region {
            plants,
            tfp: Fixed::ONE,
            ..Default::default()
        }
    }

    #[test]
    fn four_goods_and_what_holds_each() {
        let cat = cat();
        // Wheat: half of what is asked for comes from abroad. Cement: 60 of 100 met, its
        // plants full. Steel: 100 made, 70 sold here and 10 abroad. Tools: 50 of 100 met, half
        // the plants stopped without steel.
        let m = market([
            (100, 100, 50),
            (60, 100, 0),
            (100, 80, -10),
            (50, 100, 0),
            (0, 0, 0),
        ]);
        let mut m = m;
        // The tools' plants got half their steel, and all their wheat.
        let mut tools = plant(TOOLS, 10);
        tools.input_ratio = milli(500);
        m.buy_ratio[usize::from(STEEL)] = milli(500);
        let r = state(vec![
            plant(WHEAT, 5),
            plant(CEMENT, 6),
            plant(STEEL, 10),
            tools,
        ]);
        let read = |g| figures(&cat, &m, &[&r], g, false);

        let wheat = read(WHEAT);
        assert_eq!(wheat.situation(), Situation::Abroad);
        assert_eq!(wheat.why(&cat, 1.0), Some(Why::AtLimit));

        let cement = read(CEMENT);
        assert_eq!(cement.situation(), Situation::Short);
        assert!((cement.short() - 40.0).abs() < 1e-6, "{cement:?}");
        assert_eq!(cement.why(&cat, 1.0), Some(Why::AtLimit));

        let tools = read(TOOLS);
        assert_eq!(tools.situation(), Situation::Short);
        assert!(
            matches!(tools.why(&cat, 1.0), Some(Why::NoInput(x, k)) if k == "steel" && (x - 0.5).abs() < 1e-6)
        );

        m.buy_ratio[usize::from(STEEL)] = Fixed::ONE;
        let steel = figures(&cat, &m, &[&r], STEEL, false);
        assert_eq!(steel.situation(), Situation::Plenty);
        assert!(
            (steel.asked - 70.0).abs() < 1e-6,
            "exports are not asked for here"
        );
        assert!((steel.unsold - 20.0).abs() < 1e-6, "{steel:?}");
        assert_eq!(steel.why(&cat, 1.0), Some(Why::Unsold));
    }

    /// The plants cut to what they sell: made and asked for agree, and the good is still in
    /// plenty.
    #[test]
    fn idle_plants_count_as_plenty() {
        let cat = cat();
        let m = market([(0, 0, 0), (50, 50, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)]);
        let mut p = plant(CEMENT, 10);
        p.utilization = milli(500);
        let w = figures(&cat, &m, &[&state(vec![p])], CEMENT, false);
        assert_eq!(w.unsold, 0.0);
        assert_eq!(w.situation(), Situation::Plenty);
        assert!(matches!(w.why(&cat, 1.0), Some(Why::Idle(x)) if (x - 0.5).abs() < 1e-6));
    }

    #[test]
    fn missing_workers_no_maker_and_a_high_price() {
        let cat = cat();
        let m = market([(0, 10, 0), (20, 40, 0), (30, 30, 0), (5, 0, 0), (0, 0, 0)]);
        let mut p = plant(CEMENT, 4);
        p.staffing = milli(500);
        let r = state(vec![p, plant(STEEL, 3), plant(TOOLS, 1)]);
        let why = |g, price| figures(&cat, &m, &[&r], g, false).why(&cat, price);
        assert_eq!(why(WHEAT, 1.0), Some(Why::NobodyMakes));
        assert_eq!(why(CEMENT, 1.0), Some(Why::NoWorkers(0.5)));
        assert_eq!(why(STEEL, 1.0), None);
        assert_eq!(why(STEEL, 1.5), Some(Why::Dear));
        assert_eq!(why(TOOLS, 1.0), Some(Why::NobodyAsks));
    }

    /// Transport is met in one state and half met in the other: the shortage is the second's, and
    /// so is the reason. Once it flows across the country it is a good like any other.
    #[test]
    fn a_local_good_is_short_state_by_state() {
        let cat = cat();
        let mut m = market([(0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0), (150, 200, 0)]);
        // The country-wide buyers' ratio, nobody here.
        m.buy_ratio[usize::from(TRANSPORT)] = Fixed::ONE;
        let with = |buy: i64, plants| Region {
            local: vec![LocalGood {
                buy: milli(buy),
                demand: Fixed::from_int(100),
                ..Default::default()
            }],
            ..state(plants)
        };
        let met = with(1000, vec![plant(TRANSPORT, 10)]);
        let half = with(500, Vec::new());
        let w = figures(&cat, &m, &[&met, &half], TRANSPORT, false);
        assert_eq!(
            w.local,
            Some(Local {
                index: 0,
                short: 1,
                states: 2
            })
        );
        assert!((w.short() - 50.0).abs() < 1e-6, "{w:?}");
        assert_eq!(w.situation(), Situation::Short);
        assert_eq!(w.why(&cat, 1.0), Some(Why::NobodyMakes));
        let grid = figures(&cat, &m, &[&met, &half], TRANSPORT, true);
        assert_eq!(grid.local, None);
        assert_eq!(grid.situation(), Situation::Even);
    }

    #[test]
    fn the_price_is_read_against_the_last_closed_year() {
        let years = [(1926, 1.0), (1927, 2.0), (1928, 9.0)];
        assert_eq!(trend(2.2, &years, 1928), Trend::Rising);
        assert_eq!(trend(2.05, &years, 1928), Trend::Steady);
        assert_eq!(trend(1.8, &years, 1928), Trend::Falling);
        assert_eq!(trend(1.8, &[], 1928), Trend::Steady);
    }
}
