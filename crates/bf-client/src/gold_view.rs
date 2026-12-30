//! The player's exchange regime, reserves and capital, read from the world for the money tab
//! and the Agendas (gold standard slice 5): `econ::gold`, `econ::payments`'s reserves and
//! `econ::capital`. `None` while the gold standard is off; the capital part only with
//! `capital_follows_rate`.

use bf_sim::econ::gold::{self, GoldChoice, GoldRules, Posture, Refusal, Regime};
use bf_sim::game::GameWorld;
use laplace_schelling::Fixed;

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

/// What a choice of regime would mean this week (`gold::preview`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub parity: f64,
    /// Ratios.
    pub cover: f64,
    pub legal: f64,
    pub floor: f64,
    /// Points above the Taylor rule the cover asks for on gold.
    pub defense: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GoldView {
    pub regime: Regime,
    /// The exchange rate held on gold or under control (1925 = 100), and the day's.
    pub parity: f64,
    pub today: f64,
    /// Zero when the data has none.
    pub prewar: f64,
    pub posture: Posture,
    /// The player chose the regime; the rule's return leaves it alone.
    pub chosen: bool,
    pub pending: Option<GoldChoice>,
    /// Ratios: the cover of last week, the legal cover and the floor.
    pub cover: f64,
    pub legal: f64,
    pub floor: f64,
    pub weeks_short: u16,
    pub weeks_floor: u16,
    /// The rule's weeks: short of the legal cover before money is withdrawn, below the floor
    /// before leaving.
    pub withdraw_weeks: u16,
    pub exit_weeks: u16,
    /// Points the rate stood above the Taylor rule to hold the parity.
    pub defense: f64,
    /// Points of risk premium an exit left.
    pub premium: f64,
    /// Reserves, reference units (dollars at base prices): gold, and foreign exchange by the
    /// issuer's tag, largest first.
    pub gold: f64,
    pub fx: Vec<(String, f64)>,
    /// The country's own currency in the other countries' reserves.
    pub owed: f64,
    /// Share by which a devaluation moves the parity.
    pub devaluation: f64,
    /// Points of GDP a year the bank withdraws once short of the legal cover long enough.
    pub withdraw: f64,
    /// The policy rate this week, percent a year.
    pub rate: f64,
    /// The government fixed the policy rate: the cover's points do not apply.
    pub rate_fixed: bool,
    /// `folder_delegation` is on: what the government does not choose is its folder's.
    pub folders: bool,
    /// Each choice of regime, as `gold::preview` reads it, in the order of [`CHOICES`].
    pub choices: Vec<Result<Preview, Refusal>>,
    pub capital: Option<CapitalView>,
    /// The central bank lends the treasury what nobody else does.
    pub lends: bool,
    /// Of the floor, how far above it the capital starts to leave (`CapitalRules::risk_band`);
    /// `None` where capital does not follow the rate.
    pub risk_band: Option<f64>,
    /// The debt in foreign money, as a share of the GDP, from which a country that leaves gold
    /// goes behind exchange control instead of floating.
    pub control_debt: f64,
    /// Worth and reserves week by week since this session opened (`crate::gold_weeks`).
    pub weeks: std::sync::Arc<Vec<crate::gold_weeks::GoldWeek>>,
}

/// The choices of regime the Agendas offer, in order.
pub const CHOICES: [GoldChoice; 4] = [
    GoldChoice::Prewar,
    GoldChoice::Market,
    GoldChoice::Float,
    GoldChoice::Control,
];

#[derive(Clone, Debug, PartialEq)]
pub struct CapitalView {
    /// Controls in force this week, and the player's choice (`None`: the rule).
    pub controls: bool,
    pub chosen: Option<bool>,
    /// Claims of the country's savers abroad (long, short) and of savers abroad on it.
    pub abroad: (f64, f64),
    pub from_abroad: (f64, f64),
    /// Points of premium controls add.
    pub control_premium: f64,
}

/// Reads country `ci`; `None` while the gold standard is off.
pub fn read(
    world: &GameWorld,
    ci: usize,
    rules: Option<&GoldRules>,
    capital: Option<&bf_sim::econ::capital::CapitalRules>,
    year: i32,
) -> Option<GoldView> {
    let rules = rules?;
    let s = world.gold.countries.get(ci)?;
    let m = world.econ.markets.get(ci)?;
    let legal = rules
        .legal_cover
        .get(ci)
        .copied()
        .unwrap_or(Fixed::from_ratio(35, 100));
    let reserve = world.reserves.markets.get(ci).cloned().unwrap_or_default();
    let tag = |mi: u16| {
        world
            .countries
            .iter()
            .nth(usize::from(mi))
            .map_or_else(String::new, |(_, c)| c.tag.clone())
    };
    let mut fx: Vec<(String, f64)> = reserve.fx.iter().map(|&(mi, x)| (tag(mi), f(x))).collect();
    fx.sort_by(|a, b| b.1.total_cmp(&a.1));
    let choices = CHOICES
        .iter()
        .map(|&c| {
            gold::preview(rules, s, ci, m, c).map(|p| Preview {
                parity: f(p.parity),
                cover: f(p.cover),
                legal: f(p.legal),
                floor: f(p.floor),
                defense: f(p.defense),
            })
        })
        .collect();
    let risk_band = capital.map(|c| f(c.risk_band));
    let capital = capital.and_then(|c| {
        let cs = &world.capital;
        if cs.is_empty() {
            return None;
        }
        let ((lo, so), (li, si)) = cs.position(ci);
        Some(CapitalView {
            controls: cs.controls.get(ci).copied().unwrap_or(false),
            chosen: cs.chosen.get(ci).copied().flatten(),
            abroad: (f(lo), f(so)),
            from_abroad: (f(li), f(si)),
            control_premium: f(c.control_premium),
        })
    });
    Some(GoldView {
        regime: s.regime,
        parity: f(s.parity),
        today: f(m.money.exchange_rate),
        prewar: f(s.prewar),
        posture: s.posture,
        chosen: s.chosen,
        pending: s.pending,
        cover: f(s.cover),
        legal: f(legal),
        floor: f(legal * rules.floor),
        weeks_short: s.weeks_short,
        weeks_floor: s.weeks_floor,
        withdraw_weeks: rules.withdraw_weeks,
        exit_weeks: rules.exit_weeks,
        defense: f(s.defense),
        premium: f(s.premium),
        gold: f(reserve.gold),
        fx,
        owed: f(world.reserves.owed(ci)),
        devaluation: f(rules.devaluation),
        withdraw: f(rules.withdraw),
        rate: f(m.money.policy_rate),
        rate_fixed: m.money.rate_command.is_some(),
        folders: false,
        choices,
        capital,
        lends: m.money.subordinate(year),
        risk_band,
        control_debt: f(rules.control_debt),
        weeks: std::sync::Arc::default(),
    })
}

impl GoldView {
    /// What the currency is worth at `rate`, 1 in 1925. The rate counts what the reference unit
    /// costs in it, so the currency is worth its inverse.
    pub fn worth(rate: f64) -> f64 {
        if rate > 0.0 { 100.0 / rate } else { 0.0 }
    }

    /// Whether, on gold with this cover, capital is leaving for fear of a devaluation.
    pub fn flees(&self, cover: f64) -> bool {
        self.risk_band
            .is_some_and(|b| cover < self.floor * (1.0 + b))
    }

    /// The policy rate a choice would leave this week: today's, with the points the cover asks for
    /// under it in place of today's.
    pub fn rate_with(&self, p: &Preview) -> f64 {
        if self.rate_fixed {
            self.rate
        } else {
            (self.rate - self.defense + p.defense).max(0.0)
        }
    }
}

/// One country on the gold standard's map lens.
#[derive(Clone, Debug, PartialEq)]
pub struct MapCountry {
    pub tag: String,
    pub regime: Regime,
    /// Index, 1925 = 100.
    pub parity: f64,
    /// Ratios.
    pub cover: f64,
    pub legal: f64,
}

/// Every country's regime, for the map lens; `None` while the gold standard is off.
pub fn map(world: &GameWorld, rules: Option<&GoldRules>) -> Option<Vec<MapCountry>> {
    let rules = rules?;
    if world.gold.countries.is_empty() {
        return None;
    }
    Some(
        world
            .countries
            .iter()
            .zip(&world.gold.countries)
            .enumerate()
            .map(|(ci, ((_, c), s))| MapCountry {
                tag: c.tag.clone(),
                regime: s.regime,
                parity: f(s.parity),
                cover: f(s.cover),
                legal: f(rules
                    .legal_cover
                    .get(ci)
                    .copied()
                    .unwrap_or(Fixed::from_ratio(35, 100))),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Brazil's prewar parity, 33.7 against 100 today: the currency would be worth 2.97 times
    /// what it is. The fall of the rate, 66.3 %, is not that number.
    #[test]
    fn a_parity_says_how_much_more_the_currency_is_worth() {
        let times = |parity| GoldView::worth(parity) / GoldView::worth(100.0);
        assert!((times(33.7) - 2.967).abs() < 0.001, "{}", times(33.7));
        assert!((times(125.0) - 0.8).abs() < 1e-9, "{}", times(125.0));
    }
}
