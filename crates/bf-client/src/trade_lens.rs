//! What the lens of trade shows (`docs/trade.pt-BR.md`): the player's goods, what it has over and
//! what it lacks first; every other country with what was sold to it and bought from it, the
//! tariff each charges the other and what it has over or lacks of each good; and, for the country
//! looked at, the agreements on tariffs that could be proposed to it, each weighed by the rule the
//! simulation answers with. Read beside the session once a week, or when the question or what the
//! player can change of it did.
//!
//! The simulation keeps the trade of a pair as one sum, not good by good: with a good chosen the
//! lens tells what each market lacks or has over, never what was sold of it to whom.

use bf_sim::econ::Catalogue;
use bf_sim::econ::customs::{Charge, Duties};
use bf_sim::econ::trade::PairRules;
use bf_sim::game::{GameWorld, Rules};
use bf_sim::treaty::{Clause, ClauseCatalogue, Proposal, Side, TariffTerm};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::treaty_view::{Likely, Peace, Weighed, weigh};

/// The market keeps a week's figures; they are shown a year at that pace.
const WEEKS: f64 = 52.0;

/// What the player looks at in the lens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    /// The country whose sheet is open (tag).
    pub country: Option<String>,
}

/// What the map of the lens is painted by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    /// Who buys from the player, or lacks the good chosen.
    #[default]
    Sell,
    /// Who sells to it, or has the good over.
    Buy,
    /// The agreements on tariffs, and the rate each country charges on the player's goods.
    Deals,
}

/// How a country stands to the player by the agreements on tariffs, the closest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Standing {
    Union,
    Preference,
    Cap,
    /// None with the player, but in a customs union with others.
    Others,
    None,
}

impl Standing {
    pub const ALL: [Standing; 5] = [
        Standing::Union,
        Standing::Preference,
        Standing::Cap,
        Standing::Others,
        Standing::None,
    ];
}

/// A good sold across borders, as the player's market stands in it.
#[derive(Clone, Debug, PartialEq)]
pub struct GoodLine {
    /// Index into the catalogue's goods, and its key.
    pub good: u16,
    pub key: String,
    pub category: String,
    /// What the country makes less what it asks for, in dollars at base prices over a year:
    /// above zero it has some over, below it lacks some.
    pub balance: f64,
    /// Countries on the other side of it: that lack what we have over, or have over what we lack.
    pub others: usize,
}

/// Another country, as the player's trade sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct CountryLine {
    /// Index into the countries (the map's and the simulation's order).
    pub country: usize,
    pub tag: String,
    /// What the player sold to it and bought from it in the year of [`LensView::year`].
    pub exports: f64,
    pub imports: f64,
    /// Its balance of each good of [`LensView::goods`], in their order, as [`GoodLine::balance`].
    pub balance: Vec<f64>,
    /// What it brings in of each of them (above zero) or sends out (below), from and to everyone,
    /// at the same pace and prices.
    pub net_import: Vec<f64>,
    /// The mean rate it charges on the player's goods, and the player on its goods, each good
    /// weighing the same.
    pub charges_us: Fixed,
    pub we_charge: Fixed,
    /// The same, of each good of [`LensView::goods`].
    pub charges_us_on: Vec<Fixed>,
    pub we_charge_on: Vec<Fixed>,
    /// What the agreements in force do to its tariff on our goods, and to ours on its goods.
    pub terms_to_us: Vec<TariffTerm>,
    pub terms_to_it: Vec<TariffTerm>,
    /// The other countries it is in a customs union with (tags): what they sell it pays no tariff.
    pub unions: Vec<String>,
    pub closed: Option<Closed>,
    /// A proposal between the two is on the table.
    pub waiting: bool,
}

/// Why nothing is traded with a country.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// Our embargo on it.
    Ours,
    /// Its embargo on us.
    Theirs,
    /// War, or a blockade.
    War,
}

impl CountryLine {
    /// Its need (above zero) or what it has over (below) of the `k`-th good.
    pub fn lacks(&self, k: usize) -> f64 {
        -self.balance.get(k).copied().unwrap_or(0.0)
    }

    /// Inside one customs territory with the player.
    pub fn union(&self) -> bool {
        self.terms_to_us.contains(&TariffTerm::Union)
    }

    pub fn standing(&self) -> Standing {
        let any = |f: fn(&TariffTerm) -> bool| {
            self.terms_to_us.iter().any(f) || self.terms_to_it.iter().any(f)
        };
        if self.union() {
            Standing::Union
        } else if any(|t| matches!(t, TariffTerm::Margin(_))) {
            Standing::Preference
        } else if any(|t| matches!(t, TariffTerm::Cap(_))) {
            Standing::Cap
        } else if !self.unions.is_empty() {
            Standing::Others
        } else {
            Standing::None
        }
    }

    pub fn agreement(&self) -> bool {
        !self.terms_to_us.is_empty() || !self.terms_to_it.is_empty()
    }
}

/// An agreement that would lower its tariff on our goods, ready to be opened on the table.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub what: Offered,
    pub weighed: Weighed,
    /// The mean rate it would charge on our goods once signed.
    pub charges_us: Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offered {
    /// It lowers its tariff on our goods, by these points (a fraction).
    Alone(Fixed),
    /// Each lowers its own for the other.
    Both(Fixed),
    Union,
}

impl Offer {
    pub fn accepts(&self) -> bool {
        self.weighed.likely == Some(Likely::Accept) && self.weighed.cannot.is_none()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LensView {
    pub tag: String,
    /// Day the view was read on (`Date::to_days`).
    pub days: i64,
    pub ask: Ask,
    /// What the player can change of it, as it was read.
    held: Held,
    pub year: i32,
    /// The year running, before the first one closed.
    pub so_far: bool,
    /// The goods on the market this year that the player's market has over or lacks, in catalogue
    /// order.
    pub goods: Vec<GoodLine>,
    /// Every other country, in the order of the map.
    pub countries: Vec<CountryLine>,
    /// Of the country asked about, the gentlest first; empty where nothing can be proposed.
    pub offers: Vec<Offer>,
}

/// What a week's view stops being true on: the player's table, the embargoes and the treaties.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Held {
    table: bf_sim::econ::customs::TariffTable,
    embargoes: Vec<(u16, u16)>,
    treaties: crate::treaty_view::Signature,
}

pub(crate) fn held(world: &GameWorld, ci: usize, date: Date) -> Held {
    let tables = &world.tariffs.countries;
    Held {
        table: tables.get(ci).cloned().unwrap_or_default(),
        embargoes: world.tariffs.embargoes.clone(),
        treaties: crate::treaty_view::signature(world, date),
    }
}

/// What the view reads besides the world.
pub struct Sources<'a> {
    pub rules: &'a Rules,
    /// The clauses that may be negotiated; `None` with the table off.
    pub clauses: Option<&'a ClauseCatalogue>,
    pub peace: Peace,
}

/// Whether a view read before still answers `ask`.
pub fn fresh(last: &LensView, world: &GameWorld, tag: &str, date: Date, ask: &Ask) -> bool {
    let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == tag) else {
        return false;
    };
    let days = date.to_days();
    last.tag == tag
        && last.ask == *ask
        && (last.days..last.days + 7).contains(&days)
        && held(world, ci, date) == last.held
}

/// What a market makes of a good less what it asks for, met or not, in dollars at base prices over
/// a year.
fn balance(m: &bf_sim::econ::Market, cat: &Catalogue, g: u16) -> f64 {
    let at = |v: &[Fixed]| v.get(usize::from(g)).copied().unwrap_or(Fixed::ZERO);
    // The supply counts what came in, and the demand what went out.
    a_year(at(&m.supply) - at(&m.demand) - at(&m.net_import), cat, g)
}

/// What a market brought in of a good last week (below zero, sent out), as [`balance`].
fn net_import(m: &bf_sim::econ::Market, cat: &Catalogue, g: u16) -> f64 {
    let net = m.net_import.get(usize::from(g)).copied();
    a_year(net.unwrap_or(Fixed::ZERO), cat, g)
}

/// A week's quantity of a good, in dollars at base prices over a year.
fn a_year(week: Fixed, cat: &Catalogue, g: u16) -> f64 {
    let good = cat.goods.get(usize::from(g));
    let base = good.map_or(Fixed::ZERO, |d| d.base_price);
    week.to_f64_lossy() * base.to_f64_lossy() * WEEKS
}

/// The view; `None` without a player, an economy or trade by pair.
pub fn read(
    world: &GameWorld,
    tag: &str,
    date: Date,
    src: &Sources<'_>,
    ask: &Ask,
) -> Option<LensView> {
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)?;
    let cat = &src.rules.catalogue;
    let mine = world.econ.markets.get(ci)?;
    let t = &world.econ.trade;
    let n = usize::from(t.n);
    if ci >= n {
        return None;
    }
    let any = |v: &[Fixed]| v.iter().any(|x| x.is_positive());
    let (flows, year, so_far) = if any(&t.last_year) {
        (&t.last_year, date.year - 1, false)
    } else {
        (&t.year, date.year, true)
    };
    let flow = |s: usize, b: usize| flows.get(s * n + b).map_or(0.0, |x| x.to_f64_lossy());

    let on_market = |g: &usize| {
        let d = &cat.goods[*g];
        d.tradable && d.available_from <= date.year
    };
    let traded: Vec<u16> = (0..cat.goods.len())
        .filter(on_market)
        .filter_map(|g| u16::try_from(g).ok())
        .collect();
    let mut goods: Vec<GoodLine> = (traded.iter())
        .map(|&g| GoodLine {
            good: g,
            key: cat.goods[usize::from(g)].key.clone(),
            category: cat.goods[usize::from(g)].category.clone(),
            balance: balance(mine, cat, g),
            others: 0,
        })
        .collect();

    // The same rates the week's duties are charged at.
    let alone = Duties::default();
    let duties = src.rules.duties.as_deref().unwrap_or(&alone);
    let tags: Vec<String> = world.countries.iter().map(|(_, c)| c.tag.clone()).collect();
    let day = format!("{:04}-{:02}-{:02}", date.year, date.month, date.day);
    let links = world.treaties.tariff_relations(&tags, &day);
    let markets = world.econ.markets.iter().enumerate();
    let charge = Charge {
        rule: markets.map(|(i, m)| duties.rate(i, m)).collect(),
        tables: &world.tariffs,
        pairs: PairRules::new(None, &day, Some(&links), n),
    };
    let rates = |s: usize, b: usize| -> Vec<Fixed> {
        let of = |g: &u16| charge.rate(s, b, usize::from(*g));
        traded.iter().map(of).collect()
    };
    let terms = |giver: usize, receiver: usize| -> Vec<TariffTerm> {
        (links.iter())
            .filter(|l| usize::from(l.giver) == giver && usize::from(l.receiver) == receiver)
            .map(|l| l.rule)
            .collect()
    };
    let unions = |c: usize| -> Vec<String> {
        let mut with: Vec<usize> = (links.iter())
            .filter(|l| l.rule == TariffTerm::Union && usize::from(l.giver) == c)
            .map(|l| usize::from(l.receiver))
            .filter(|o| *o != ci)
            .collect();
        with.sort_unstable();
        with.dedup();
        with.into_iter()
            .filter_map(|o| tags.get(o).cloned())
            .collect()
    };
    let war = crate::trade_view::closed(world, true);
    let me = u16::try_from(ci).ok()?;
    let closed = |c: u16| {
        let e = &world.tariffs.embargoes;
        if e.contains(&(me, c)) {
            Some(Closed::Ours)
        } else if e.contains(&(c, me)) {
            Some(Closed::Theirs)
        } else {
            war.contains(&(me.min(c), me.max(c))).then_some(Closed::War)
        }
    };
    let waiting = |other: &str| {
        let pair = [tag, other];
        (world.treaties.table.open.iter())
            .any(|p| pair.contains(&p.from.as_str()) && pair.contains(&p.to.as_str()))
    };

    let countries: Vec<CountryLine> = (world.econ.markets.iter().enumerate())
        .filter(|(c, _)| *c != ci && *c < tags.len())
        .filter_map(|(c, m)| {
            let id = u16::try_from(c).ok()?;
            let (theirs, ours) = (rates(ci, c), rates(c, ci));
            Some(CountryLine {
                country: c,
                exports: flow(ci, c),
                imports: flow(c, ci),
                balance: traded.iter().map(|&g| balance(m, cat, g)).collect(),
                net_import: traded.iter().map(|&g| net_import(m, cat, g)).collect(),
                charges_us: mean(&theirs),
                we_charge: mean(&ours),
                charges_us_on: theirs,
                we_charge_on: ours,
                terms_to_us: terms(c, ci),
                terms_to_it: terms(ci, c),
                unions: unions(c),
                closed: closed(id),
                waiting: waiting(&tags[c]),
                tag: tags[c].clone(),
            })
        })
        .collect();
    for (k, g) in goods.iter_mut().enumerate() {
        g.others = (countries.iter())
            .filter(|c| c.closed.is_none() && c.lacks(k) * g.balance > 0.0)
            .count();
    }
    let offers = (ask.country.as_deref())
        .and_then(|other| countries.iter().find(|c| c.tag == other))
        .map_or_else(Vec::new, |c| offers(world, tag, date, src, c));
    Some(LensView {
        tag: tag.to_owned(),
        days: date.to_days(),
        ask: ask.clone(),
        held: held(world, ci, date),
        year,
        so_far,
        goods,
        countries,
        offers,
    })
}

pub(crate) fn mean(rates: &[Fixed]) -> Fixed {
    let k = i64::try_from(rates.len()).unwrap_or(0);
    if k == 0 {
        return Fixed::ZERO;
    }
    rates.iter().copied().fold(Fixed::ZERO, |s, r| s + r) / k
}

/// The agreements that would lower the tariff of `c` on our goods, each as the table would open it.
fn offers(
    world: &GameWorld,
    me: &str,
    date: Date,
    src: &Sources<'_>,
    c: &CountryLine,
) -> Vec<Offer> {
    let Some(cat) = src.clauses else {
        return Vec::new();
    };
    // Nothing to ask of a union, nor where trade is closed.
    if c.closed.is_some() || c.union() {
        return Vec::new();
    }
    let kind = |key: &str| crate::screens::treaty_table::default_kind(cat, key, 0.0);
    let clause = |kind, giver, receiver| Clause {
        kind,
        giver,
        receiver,
        until: None,
        note: None,
    };
    let mut out = Vec::new();
    let mut add = |what: Offered, clauses: Vec<Clause>, charges_us: Fixed| {
        let mut p: Proposal = crate::screens::treaty_table::empty(me, &c.tag);
        p.clauses = clauses;
        let peace = Peace {
            today: Some(date),
            ..src.peace
        };
        out.push(Offer {
            what,
            weighed: weigh(world, cat, me, &c.tag, &p, true, peace),
            charges_us,
        });
    };
    // A preference in force is not asked for twice.
    let has = |v: &[TariffTerm]| v.iter().any(|t| matches!(t, TariffTerm::Margin(_)));
    if !has(&c.terms_to_us)
        && c.charges_us.is_positive()
        && let Some(k) = kind("tariff_preference")
        && let bf_sim::treaty::ClauseKind::TariffPreference { margin } = k
    {
        let after = c.charges_us_on.iter();
        let after: Vec<Fixed> = after.map(|r| (*r - margin).max(Fixed::ZERO)).collect();
        let after = mean(&after);
        let theirs = clause(k.clone(), Side::Junior, Side::Senior);
        add(Offered::Alone(margin), vec![theirs], after);
        let both = clause(k, Side::All, Side::All);
        add(Offered::Both(margin), vec![both], after);
    }
    if let Some(k) = kind("customs_union") {
        add(
            Offered::Union,
            vec![clause(k, Side::All, Side::All)],
            Fixed::ZERO,
        );
    }
    out
}

impl LensView {
    pub fn country(&self, tag: &str) -> Option<&CountryLine> {
        self.countries.iter().find(|c| c.tag == tag)
    }

    /// Where good `g` stands in [`Self::goods`].
    pub fn place(&self, g: u16) -> Option<usize> {
        self.goods.iter().position(|l| l.good == g)
    }

    /// What the map paints a country by: with a good, what it lacks of it, or has over; without
    /// one, what it bought from the player, or sold to it. By the agreements, the trade both ways,
    /// which only puts the countries in order. Never below zero.
    pub fn value(&self, c: &CountryLine, good: Option<usize>, way: Way) -> f64 {
        let v = match (good, way) {
            (_, Way::Deals) => c.exports + c.imports,
            (Some(k), Way::Sell) => c.lacks(k),
            (Some(k), Way::Buy) => -c.lacks(k),
            (None, Way::Sell) => c.exports,
            (None, Way::Buy) => c.imports,
        };
        v.max(0.0)
    }

    /// The offer to put forward: the first it would sign, or else the gentlest.
    pub fn best(&self) -> Option<&Offer> {
        (self.offers.iter().find(|o| o.accepts())).or_else(|| self.offers.first())
    }
}

/// The upper ends of the first bands of a scale whose highest value is `top`: round figures, so
/// that the legend reads well. Above the last one is the darkest band.
pub fn bands(top: f64) -> [f64; 3] {
    [0.15, 0.35, 0.65].map(|share| round_up(top * share))
}

/// The band `v` falls in: 0 for nothing, 1 to 4 from the lightest.
pub fn band(v: f64, bands: &[f64; 3]) -> usize {
    if v <= 0.0 {
        0
    } else {
        1 + bands.iter().filter(|b| v > **b).count()
    }
}

/// The next figure of two digits.
fn round_up(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let step = 10f64.powf(x.log10().floor() - 1.0);
    (x / step).ceil() * step
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bands_part_the_scale_in_round_figures() {
        let b = bands(34.8e6);
        for (is, says) in b.iter().zip([5.3e6, 13e6, 23e6]) {
            assert!((is - says).abs() < 1.0, "{is} {says}");
        }
        let of = |v| band(v, &b);
        assert_eq!(
            [of(0.0), of(1.0), of(5.3e6), of(6e6), of(20e6)],
            [0, 1, 1, 2, 3]
        );
        assert_eq!(of(34.8e6), 4);
    }

    #[test]
    fn a_scale_of_nothing_has_no_bands() {
        assert_eq!(bands(0.0), [0.0; 3]);
        assert_eq!(band(0.0, &bands(0.0)), 0);
    }
}
