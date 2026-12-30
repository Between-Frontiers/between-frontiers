//! What the agreements on tariffs in force did to the player's trade: with each country bound by
//! one, the tariff each way with and without the latest of them, and what was sold and bought last
//! year against the pace of the year running. The sheet of the lens of trade and the notices read
//! it; it is read again once a week, or when a tariff or a treaty changed.
//!
//! The game keeps the year an agreement was signed, and its day only for the six months the table
//! remembers the proposal. The trade of the pair on that day is not kept: what is told is last
//! year and this year, each by its name, never "before" and "after" the signature.

use bf_sim::econ::customs::{Charge, Duties};
use bf_sim::econ::trade::PairRules;
use bf_sim::game::{GameWorld, Rules};
use bf_sim::treaty::{Agreement, TariffLink, TariffTerm, TreatyState};
use bf_sim::treaty_table::Outcome;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::trade_lens::{Held, held, mean};

/// Weeks of the year running before its pace says anything.
const PACE_WEEKS: i64 = 4;

/// What was sold to a country, or bought from it, in dollars a year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flow {
    /// In the last year closed; `None` before the first.
    pub last: Option<f64>,
    /// The year running, at its pace so far; `None` in its first weeks.
    pub pace: Option<f64>,
}

impl Flow {
    /// The newest figure there is.
    pub fn now(&self) -> f64 {
        self.pace.or(self.last).unwrap_or(0.0)
    }
}

/// A mean rate without the agreement, and with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub without: Fixed,
    pub with: Fixed,
}

/// The agreement on tariffs in force with a country: the union if there is one, which covers the
/// others, or else the latest.
#[derive(Clone, Debug, PartialEq)]
pub struct Deal {
    pub agreement: u32,
    pub country: usize,
    pub tag: String,
    /// The day it was signed, while the table remembers it.
    pub since: Option<Date>,
    /// The year it was signed.
    pub signed: i32,
    /// What it does to its tariff on our goods, and to ours on its goods.
    pub to_us: Vec<TariffTerm>,
    pub to_it: Vec<TariffTerm>,
    pub charges_us: Moved,
    pub we_charge: Moved,
    pub exports: Flow,
    pub imports: Flow,
}

impl Deal {
    /// The customs no longer charged on what is bought from it, a year.
    pub fn forgone(&self) -> f64 {
        let less = self.we_charge.without - self.we_charge.with;
        (self.imports.now() * less.to_f64_lossy()).max(0.0)
    }

    pub fn union(&self) -> bool {
        self.to_us.contains(&TariffTerm::Union)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Deals {
    pub tag: String,
    /// Day the view was read on (`Date::to_days`).
    days: i64,
    held: Held,
    /// The year running.
    pub year: i32,
    /// Months the trade takes to go half the way to where the new tariffs lead it.
    pub half_months: f64,
    /// One for each country bound, in the order of the map.
    pub deals: Vec<Deal>,
}

impl Deals {
    pub fn with(&self, tag: &str) -> Option<&Deal> {
        self.deals.iter().find(|d| d.tag == tag)
    }
}

pub fn fresh(last: &Deals, world: &GameWorld, tag: &str, date: Date) -> bool {
    let Some(ci) = world.countries.iter().position(|(_, c)| c.tag == tag) else {
        return false;
    };
    last.tag == tag
        && (last.days..last.days + 7).contains(&date.to_days())
        && held(world, ci, date) == last.held
}

/// The terms that move the tariff of `giver` on the goods of `receiver`.
fn terms(links: &[TariffLink], giver: usize, receiver: usize) -> Vec<TariffTerm> {
    (links.iter())
        .filter(|l| usize::from(l.giver) == giver && usize::from(l.receiver) == receiver)
        .map(|l| l.rule)
        .collect()
}

/// The half-life of a step that goes `step` of the way each month.
fn half_months(step: f64) -> f64 {
    if step > 0.0 && step < 1.0 {
        0.5f64.ln() / (1.0 - step).ln()
    } else {
        0.0
    }
}

/// `None` without a player, an economy or trade by pair.
pub fn read(world: &GameWorld, tag: &str, date: Date, rules: &Rules) -> Option<Deals> {
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)?;
    let t = &world.econ.trade;
    let n = usize::from(t.n);
    if ci >= n {
        return None;
    }
    let cat = &rules.catalogue;
    let tags: Vec<String> = world.countries.iter().map(|(_, c)| c.tag.clone()).collect();
    let day = format!("{:04}-{:02}-{:02}", date.year, date.month, date.day);
    let me = &tags[ci];

    // The agreements the player is in, each with the links it alone makes.
    let alone = |a: &Agreement| TreatyState {
        agreements: vec![a.clone()],
        breaches: world.treaties.breaches.clone(),
        ..TreatyState::default()
    };
    let mine: Vec<(&Agreement, Vec<TariffLink>)> = (world.treaties.agreements.iter())
        .filter(|a| a.side_a.contains(me) || a.side_b.contains(me))
        .map(|a| (a, alone(a).tariff_relations(&tags, &day)))
        .collect();

    let duties = Duties::default();
    let duties = rules.duties.as_deref().unwrap_or(&duties);
    let markets = &world.econ.markets;
    let rule: Vec<Fixed> = (markets.iter().enumerate())
        .map(|(i, m)| duties.rate(i, m))
        .collect();
    let traded: Vec<usize> = (0..cat.goods.len())
        .filter(|g| cat.goods[*g].tradable && cat.goods[*g].available_from <= date.year)
        .collect();
    let charge = |links: &[TariffLink]| Charge {
        rule: rule.clone(),
        tables: &world.tariffs,
        pairs: PairRules::new(None, &day, Some(links), n),
    };
    let rate = |c: &Charge<'_>, seller: usize, buyer: usize| {
        mean(
            &traded
                .iter()
                .map(|&g| c.rate(seller, buyer, g))
                .collect::<Vec<_>>(),
        )
    };

    let closed = t.last_year.iter().any(|x| x.is_positive());
    let gone = (date.to_days() - Date::new(date.year, 1, 1).to_days()).div_euclid(7);
    let flow = |s: usize, b: usize| {
        let at = |v: &[Fixed]| v.get(s * n + b).map_or(0.0, |x| x.to_f64_lossy());
        Flow {
            last: closed.then(|| at(&t.last_year)),
            pace: (gone >= PACE_WEEKS).then(|| at(&t.year) * 52.0 / gone as f64),
        }
    };
    let signed_on = |id: u32| {
        let c = world.treaties.table.closed.iter().rev();
        (c.into_iter())
            .find(|c| c.outcome == Outcome::Signed(id))
            .map(|c| c.date)
    };

    let all = world.treaties.tariff_relations(&tags, &day);
    let now = charge(&all);
    let mut deals = Vec::new();
    for (c, name) in tags.iter().enumerate().take(n.min(markets.len())) {
        if c == ci {
            continue;
        }
        // The union, or else the latest signed: the ids are handed out in order.
        let latest = (mine.iter())
            .filter(|(_, l)| !terms(l, c, ci).is_empty() || !terms(l, ci, c).is_empty())
            .max_by_key(|(a, l)| (terms(l, c, ci).contains(&TariffTerm::Union), a.id));
        let Some((a, own)) = latest else { continue };
        let rest = TreatyState {
            agreements: (world.treaties.agreements.iter())
                .filter(|x| x.id != a.id)
                .cloned()
                .collect(),
            breaches: world.treaties.breaches.clone(),
            ..TreatyState::default()
        };
        let before = charge(&rest.tariff_relations(&tags, &day));
        let moved = |s: usize, b: usize| Moved {
            without: rate(&before, s, b),
            with: rate(&now, s, b),
        };
        deals.push(Deal {
            agreement: a.id,
            country: c,
            tag: name.clone(),
            since: signed_on(a.id),
            signed: a.signed,
            to_us: terms(own, c, ci),
            to_it: terms(own, ci, c),
            charges_us: moved(ci, c),
            we_charge: moved(c, ci),
            exports: flow(ci, c),
            imports: flow(c, ci),
        });
    }
    Some(Deals {
        tag: tag.to_owned(),
        days: date.to_days(),
        held: held(world, ci, date),
        year: date.year,
        half_months: half_months(f64::from(cat.trade.monthly_step)),
        deals,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sixth_a_month_goes_half_the_way_in_about_four() {
        assert!((half_months(1.0 / 6.0) - 3.8).abs() < 0.05);
        assert_eq!(half_months(0.0), 0.0);
    }

    #[test]
    fn the_customs_forgone_follow_the_newest_figure() {
        let moved = |without: f64, with: f64| Moved {
            without: Fixed::from_f64_lossy(without),
            with: Fixed::from_f64_lossy(with),
        };
        let mut d = Deal {
            agreement: 1,
            country: 0,
            tag: "USA".into(),
            since: None,
            signed: 1938,
            to_us: vec![TariffTerm::Union],
            to_it: vec![TariffTerm::Union],
            charges_us: moved(0.1, 0.0),
            we_charge: moved(0.2, 0.0),
            exports: Flow::default(),
            imports: Flow {
                last: Some(100.0),
                pace: None,
            },
        };
        assert!((d.forgone() - 20.0).abs() < 1e-6);
        d.imports.pace = Some(150.0);
        assert!((d.forgone() - 30.0).abs() < 1e-6);
    }
}
