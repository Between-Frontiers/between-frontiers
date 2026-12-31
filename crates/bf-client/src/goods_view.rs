//! The player's market good by good, for the economy window's goods tab: the price against the
//! base and the world's, what the country makes and uses, what crosses its border, and the
//! market's stock of a storable good. The market keeps last week's figures; they are shown a
//! year at that pace (week × 52), in dollars at base prices so the goods add up. Read once a
//! month.

use bf_sim::econ::{Catalogue, Region};
use bf_sim::game::GameWorld;
use bf_sim::supply_offer::{SupplyRules, View};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::good_situation::{Local, Situation, Trend, Why, figures, trend};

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
    /// Whether it is sold across borders, and so may pay a tariff.
    pub tradable: bool,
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
    /// Who lacks what the country has over of it, and who has over what the country lacks
    /// (`supply_offer::View::partners`); empty with `Switches::supply_contracts` off.
    pub buyers: Vec<Partner>,
    pub sellers: Vec<Partner>,
}

/// Another country a supply contract of the good would fit today.
#[derive(Clone, Debug, PartialEq)]
pub struct Partner {
    pub tag: String,
    /// The first quantity of the contract a year, in units of the good.
    pub quantity: Fixed,
}

/// Partners a good shows on each side.
const PARTNERS: usize = 3;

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
    contracts: Option<&SupplyRules>,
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
    let deals = contracts.map(|r| View::new(world, r));
    let partners = |good: u16, sells: bool| -> Vec<Partner> {
        let found = (deals.as_ref()).map(|v| v.partners(ci as u16, good, sells, PARTNERS));
        (found.into_iter().flatten())
            .filter_map(|(other, c)| {
                let (_, country) = world.countries.iter().nth(usize::from(other))?;
                Some(Partner {
                    tag: country.tag.clone(),
                    quantity: c.start,
                })
            })
            .collect()
    };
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
            tradable: d.tradable,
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
            buyers: partners(gi, true),
            sellers: partners(gi, false),
        });
    }
    Some(GoodsView {
        month: (date.year, date.month),
        goods,
    })
}
