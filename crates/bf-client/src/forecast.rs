//! The first accounts of a campaign, before its days run: a copy of it runs the first month behind
//! the loading screen ([`Forecast::of`]), and what the copy's first closed week and first count of
//! the people say is laid over the campaign's own world ([`Forecast::over`]) for the screens to
//! read. The campaign itself does not move, and nothing else of the copy is kept: an event, a law,
//! a death or a war of that month is not in what [`Forecast`] holds.
//!
//! Each part gives way to the campaign's own figures on the day they close.
//!
//! The economy reads the laws once a month, and first when the first day runs: until then the world
//! has no ceiling on the taxes, no tariff of the trade law and no share of the services paid. What
//! the laws in force do is laid with the rest, so that no two screens tell two rates.

use bf_sim::demography::DemographyState;
use bf_sim::demography::education::EducationState;
use bf_sim::econ::Economy;
use bf_sim::econ::capital::CapitalState;
use bf_sim::econ::confidence::ConfidenceState;
use bf_sim::econ::confidence_series::ConfidenceSeries;
use bf_sim::econ::gold::{GoldRules, GoldState};
use bf_sim::econ::mood::MoodState;
use bf_sim::econ::payments::{PaymentsState, ReservesState, SettleRules};
use bf_sim::econ::power_lines::PowerLinesState;
use bf_sim::econ::public::cap_taxes;
use bf_sim::econ::state::{LawEffects, Market, Region};
use bf_sim::game::{GameWorld, Rules, Session};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::budget_weeks::Week;

/// The copy stops here when the accounts have not closed by then.
const MOST_DAYS: u32 = 62;

/// What a week that closed leaves in the world.
#[derive(Clone)]
struct Accounts {
    econ: Economy,
    duties: Vec<Fixed>,
    payments: PaymentsState,
    received: Vec<Vec<Fixed>>,
    /// The exchange regimes, the reserves, the capital across the borders and the power lines: the
    /// world has none of them before the first week lays out those of 1925.
    gold: GoldState,
    reserves: ReservesState,
    capital: CapitalState,
    lines: PowerLinesState,
}

/// What the month's count of the people leaves in the world.
#[derive(Clone)]
struct People {
    demography: DemographyState,
    education: EducationState,
}

/// What the month's investment day writes down of the confidence and of the share market.
#[derive(Clone)]
struct Readings {
    confidence: ConfidenceState,
    series: ConfidenceSeries,
    mood: MoodState,
}

#[derive(Clone)]
pub struct Forecast {
    /// The month foreseen.
    pub month: (i32, u8),
    /// What the laws in force do to each market, as its first day reads them.
    laws: Option<Vec<[LawEffects; 2]>>,
    accounts: Option<Accounts>,
    people: Option<People>,
    readings: Option<Readings>,
    /// The treasury's weeks of the month, for the player's country.
    pub(crate) weeks: Vec<Week>,
}

/// What of the forecast a snapshot still shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foreseen {
    pub month: (i32, u8),
    /// What the laws do to the economy: the ceilings of the taxes, the tariff.
    pub laws: bool,
    /// The week's accounts: production, prices, trade, jobs, income, budget.
    pub accounts: bool,
    /// Births, deaths, migration and the communities.
    pub people: bool,
    /// The month's reading of the confidence and of the share market.
    pub readings: bool,
}

/// Whether a week was run: the scenario opens with no demand anywhere.
pub fn week_closed(world: &GameWorld) -> bool {
    let markets = &world.econ.markets;
    markets.is_empty() || markets.iter().any(week_closed_in)
}

pub fn week_closed_in(m: &Market) -> bool {
    m.demand.iter().any(|d| *d > Fixed::ZERO)
}

/// Whether the economy read the laws once.
pub fn laws_read(world: &GameWorld) -> bool {
    let markets = &world.econ.markets;
    markets.is_empty() || (markets.iter()).any(|m| m.laws.effects.iter().any(|e| !e.is_neutral()))
}

/// Whether the people were counted once.
pub fn people_counted(world: &GameWorld) -> bool {
    world.econ.regions.is_empty() || !world.demography.vital.is_empty()
}

/// Whether a month of the confidence was written down.
pub fn month_read(world: &GameWorld) -> bool {
    world.econ.markets.is_empty() || !world.confidence_series.months.is_empty()
}

impl Forecast {
    /// Runs a copy of `session` through its month. `None` when every account of it is closed.
    pub fn of(session: &Session, rules: &Rules) -> Result<Option<Self>, String> {
        let world = session.world();
        let (week, people) = (week_closed(world), people_counted(world));
        if week && people {
            return Ok(None);
        }
        let bytes = session
            .save(crate::saves::GAME_VERSION, "")
            .map_err(|e| e.to_string())?;
        let copy = Session::load(&bytes, 0, Some(rules.clone())).map_err(|e| e.to_string())?;
        drop(bytes);
        Ok(Some(Self::run(copy, !week, !people, rules)))
    }

    fn run(mut copy: Session, week: bool, people: bool, rules: &Rules) -> Self {
        let first = copy.clock().date;
        let laws = !laws_read(copy.world());
        let mut out = Self {
            month: (first.year, first.month),
            laws: None,
            accounts: None,
            people: None,
            readings: None,
            weeks: Vec::new(),
        };
        for _ in 0..MOST_DAYS {
            let day = copy.clock().date;
            let waits = (week && out.accounts.is_none()) || (people && out.people.is_none());
            if (day.year, day.month) != out.month && !waits {
                break;
            }
            copy.sim.step();
            let w = copy.world();
            if laws && out.laws.is_none() && laws_read(w) {
                let all = w.econ.markets.iter().map(|m| m.laws.effects.clone());
                out.laws = Some(all.collect());
            }
            if week && out.accounts.is_none() && week_closed(w) {
                out.accounts = Some(Accounts::of(w, rules));
            }
            if people && out.people.is_none() && people_counted(w) {
                out.people = Some(People {
                    demography: w.demography.clone(),
                    education: w.education.clone(),
                });
            }
            if people && out.readings.is_none() && month_read(w) {
                out.readings = Some(Readings {
                    confidence: w.confidence.clone(),
                    series: w.confidence_series.clone(),
                    mood: w.mood.clone(),
                });
            }
            if (day.year, day.month) == out.month {
                out.weeks.extend(Week::closed_on(&copy, day));
            }
        }
        out
    }

    /// What of it still stands for figures `world` has not.
    pub fn stands(&self, world: &GameWorld) -> Foreseen {
        Foreseen {
            month: self.month,
            laws: self.laws.is_some() && !laws_read(world),
            accounts: self.accounts.is_some() && !week_closed(world),
            people: self.people.is_some() && !people_counted(world),
            readings: self.readings.is_some() && !month_read(world),
        }
    }

    /// `world` with the figures it has not closed yet; `None` when it has them all.
    pub fn over(&self, world: &GameWorld) -> Option<GameWorld> {
        let on = self.stands(world);
        if !on.laws && !on.accounts && !on.people && !on.readings {
            return None;
        }
        let mut out = world.clone();
        if let Some(laws) = self.laws.as_ref().filter(|_| on.laws) {
            for (m, effects) in out.econ.markets.iter_mut().zip(laws) {
                m.laws.effects.clone_from(effects);
                // As the first day does: the rates in force, the player's too, go under the
                // ceilings, and what they cut goes to consumption.
                cap_taxes(m);
            }
        }
        if let Some(a) = self.accounts.as_ref().filter(|_| on.accounts) {
            a.lay(&mut out);
        }
        if let Some(p) = self.people.as_ref().filter(|_| on.people) {
            p.lay(&mut out);
        }
        if let Some(r) = self.readings.as_ref().filter(|_| on.readings) {
            if out.confidence.is_empty() {
                out.confidence.clone_from(&r.confidence);
                out.confidence.sync(&mut out.econ.markets);
            }
            out.confidence_series.clone_from(&r.series);
            out.mood.clone_from(&r.mood);
        }
        Some(out)
    }
}

impl Accounts {
    fn of(w: &GameWorld, rules: &Rules) -> Self {
        Self {
            econ: w.econ.clone(),
            duties: w.tariffs.revenue.clone(),
            payments: w.payments.clone(),
            received: w.sales.received.clone(),
            gold: opening(&w.gold, rules.gold.as_deref()),
            reserves: held(&w.reserves, rules.settle.as_deref()),
            capital: w.capital.clone(),
            lines: w.power_lines.clone(),
        }
    }

    /// Only what a week writes as its result. What the player orders before the first Monday
    /// (rates, works, methods, laws) and what the world owns (levels, cash, debt, people) stay the
    /// campaign's.
    fn lay(&self, w: &mut GameWorld) {
        for (m, from) in w.econ.markets.iter_mut().zip(&self.econ.markets) {
            market(m, from);
        }
        for (r, from) in w.econ.regions.iter_mut().zip(&self.econ.regions) {
            region(r, from);
        }
        w.econ.world_price.clone_from(&self.econ.world_price);
        w.econ.trade.clone_from(&self.econ.trade);
        w.tariffs.revenue.clone_from(&self.duties);
        w.payments.clone_from(&self.payments);
        w.sales.received.clone_from(&self.received);
        if w.gold.is_empty() {
            w.gold.clone_from(&self.gold);
        }
        if w.reserves.is_empty() {
            w.reserves.clone_from(&self.reserves);
        }
        if w.capital.is_empty() {
            w.capital.clone_from(&self.capital);
        }
        // What is going up and what was asked for are the campaign's.
        let (to, from) = (&mut w.power_lines, &self.lines);
        if !to.opened {
            to.opened = from.opened;
            to.lines.clone_from(&from.lines);
            to.asked.clone_from(&from.asked);
            to.due.clone_from(&from.due);
        }
        to.sent.clone_from(&from.sent);
    }
}

/// The exchange regimes of `gold` as the campaign opens: with the regime and the parity of the
/// data where the copy's first week already changed them, and without the news of that week.
fn opening(gold: &GoldState, rules: Option<&GoldRules>) -> GoldState {
    let mut out = gold.clone();
    out.events.clear();
    let start = rules.map_or(&[][..], |r| &r.start);
    for (s, &(regime, parity)) in out.countries.iter_mut().zip(start) {
        if (s.regime, s.parity) != (regime, parity) {
            (s.regime, s.parity) = (regime, parity);
            (s.premium, s.defense) = (Fixed::ZERO, Fixed::ZERO);
            (s.weeks_short, s.weeks_floor) = (0, 0);
        }
    }
    out
}

/// The reserves as the campaign opens: those of the data, which the copy's first week has already
/// added the gold of the mines to.
fn held(reserves: &ReservesState, rules: Option<&SettleRules>) -> ReservesState {
    let mut out = reserves.clone();
    if let Some(rules) = rules {
        for (mi, r) in out.markets.iter_mut().enumerate() {
            r.gold = rules.start.get(mi).copied().unwrap_or_default();
            r.fx = rules.start_fx.get(mi).cloned().unwrap_or_default();
        }
    }
    out
}

fn market(m: &mut Market, from: &Market) {
    m.price.clone_from(&from.price);
    m.supply.clone_from(&from.supply);
    m.demand.clone_from(&from.demand);
    m.buy_ratio.clone_from(&from.buy_ratio);
    m.sell_ratio.clone_from(&from.sell_ratio);
    m.net_import.clone_from(&from.net_import);
    m.uncollected = from.uncollected;
    m.admin_efficiency = from.admin_efficiency;
    m.admin_computers = from.admin_computers;
    m.propaganda_spent = from.propaganda_spent;
    m.issue_last.clone_from(&from.issue_last);
    let (b, f) = (&mut m.budget, &from.budget);
    b.revenue = f.revenue;
    b.issued = f.issued;
    b.payroll = f.payroll;
    b.goods = f.goods;
    b.services = f.services;
    b.works = f.works;
    b.interest = f.interest;
    b.beyond_rule = f.beyond_rule;
    b.revenue_indirect = f.revenue_indirect;
    b.revenue_firms = f.revenue_firms;
    // The debt owed is the campaign's own, once anything has read it.
    if b.debt == Fixed::ZERO {
        b.debt = f.debt;
    }
}

fn region(r: &mut Region, from: &Region) {
    for (p, f) in r.pops.iter_mut().zip(&from.pops) {
        p.employed = f.employed.min(p.size);
        p.income = f.income;
        p.satisfaction = f.satisfaction;
    }
    for p in &mut r.plants {
        // A plant opened since the copy was made has no week foreseen.
        if let Some(f) = from.plants.iter().find(|f| f.kind == p.kind) {
            p.staffing = f.staffing;
            p.input_ratio = f.input_ratio;
            p.utilization = f.utilization;
            p.profit = f.profit;
        }
    }
    r.local.clone_from(&from.local);
}

impl People {
    /// The waves of migration are news of the month: they stay out.
    fn lay(&self, w: &mut GameWorld) {
        let d = &self.demography;
        if d.vital.len() != w.econ.regions.len() {
            return;
        }
        let to = &mut w.demography;
        to.ages.clone_from(&d.ages);
        to.schooling.clone_from(&d.schooling);
        to.land_1925.clone_from(&d.land_1925);
        to.vital.clone_from(&d.vital);
        to.territories.clone_from(&d.territories);
        to.communities.clone_from(&d.communities);
        if to.diaspora.is_empty() {
            to.diaspora.clone_from(&d.diaspora);
        }
        if w.education.regions.is_empty() {
            w.education.regions.clone_from(&self.education.regions);
        }
    }
}

/// Until the first week closes the simulation has nowhere to write an order about the exchange, the
/// capital or the power lines, and drops it: the screens show these foreseen and say, in place of
/// the order, from when it counts. `None` once they take orders.
pub fn orders_from(snap: &crate::sim::Snapshot, i18n: &bf_i18n::I18n) -> Option<String> {
    snap.foreseen.filter(|f| f.accounts)?;
    let day = snap.weeks.ahead().first().map_or(snap.date, |w| w.day);
    let day = bf_i18n::Arg::String(crate::text::date_long(i18n, day));
    Some(i18n.tr_args("forecast-orders-from", &[("day", day)]))
}

/// An order the simulation has nowhere to write until something of the first month ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    /// The laws read by the economy, on the first day: what the government may decide in industry.
    Laws,
    /// The people counted, on the 15th: the schools and who cannot read.
    People,
}

/// In place of an order that would be dropped today, the day it counts from. `None` once the
/// simulation takes it.
pub fn order_from(ctx: &egui::Context, i18n: &bf_i18n::I18n, needs: Needs) -> Option<String> {
    let on = ctx.data(|d| d.get_temp::<Foreseen>(note()))?;
    let day = match needs {
        Needs::Laws => on.laws.then_some(2),
        Needs::People => on.people.then_some(16),
    }?;
    let day = Date::new(on.month.0, on.month.1, day);
    let day = bf_i18n::Arg::String(crate::text::date_long(i18n, day));
    Some(i18n.tr_args("forecast-order-from", &[("day", day)]))
}

/// What closes the figures of a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closes {
    /// The economy's week.
    Week,
    /// The month's count of the people and its investment day.
    Month,
}

impl Foreseen {
    /// "Previsto para a primeira semana de janeiro de 1925, sem contar ordens novas." `None` once
    /// the campaign's own figures closed.
    pub fn tip(self, i18n: &bf_i18n::I18n, closes: Closes) -> Option<String> {
        let (on, key) = match closes {
            Closes::Week => (self.laws || self.accounts, "forecast-tip-week"),
            Closes::Month => (self.people || self.readings, "forecast-tip"),
        };
        let month = crate::text::month_year(i18n, self.month);
        on.then(|| i18n.tr_args(key, &[("month", bf_i18n::Arg::String(month))]))
    }

    /// Kept for the frame's screens, which mark their figures with [`noted`].
    pub fn keep(on: Option<Self>, ctx: &egui::Context) {
        ctx.data_mut(|d| match on {
            Some(f) => {
                d.insert_temp(note(), f);
            }
            None => d.remove::<Self>(note()),
        });
    }
}

fn note() -> egui::Id {
    egui::Id::unique("figures-foreseen")
}

/// The line of a screen that says how its figures are read, with the week or the month they are
/// foreseen for under the pointer while they are.
pub fn noted(line: egui::Response, i18n: &bf_i18n::I18n, closes: Closes) -> egui::Response {
    let on = line.ctx.data(|d| d.get_temp::<Foreseen>(note()));
    match on.and_then(|f| f.tip(i18n, closes)) {
        Some(tip) => line.on_hover_text(bf_ui_kit::tooltip_text(&tip)),
        None => line,
    }
}
