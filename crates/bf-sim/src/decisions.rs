//! The player's decisions that weigh, with how the country stood when each took effect, a year
//! later and two years later, beside countries of like income (`docs/saves.pt-BR.md`, "Registro das
//! decisões"). A record only: no rule reads it and the world's hash leaves it out, so a world runs
//! the same with it. What follows a decision is not proved to come from it; the screen has to say so.
//!
//! On the first of each month [`DecisionsMonth`] compares the player's country with the values last
//! recorded ([`Seen`]): orders repeated in a month make one entry, one done and undone makes none,
//! and a rate raised a little each month is kept once it adds up. The commands only note the day
//! of the order ([`DecisionsState::ordered`]); without an order noted, a lever that moved (the rule's,
//! a minister's, the ceiling of a new law) is no decision of the player's. The thresholds are in
//! `data/politics/decisions.ron`. A save from before this record opens with it empty.

use std::sync::Arc;

use laplace_schelling::{Access, Cadence, Date, Fixed, System, TickCtx};
use serde::{Deserialize, Serialize};

use crate::econ::Catalogue;
use crate::econ::customs::Duties;
use crate::econ::state::{Market, Project, TAX_CLASSES};
use crate::game::{GameCommand, GameWorld};
use crate::polity::Enactor;
use crate::records::WarEnd;

/// Months of the running year ([`Window`]).
const YEAR: usize = 12;

/// When the portraits of a decision are taken, in months after it.
pub const PORTRAITS: [i32; 3] = [0, 12, 24];

/// `data/politics/decisions.ron`. Shares and points in per mille.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionRules {
    pub tax_points: u16,
    pub tariff_points: u16,
    pub import_share: u16,
    pub works_share: u16,
    pub landmarks: Vec<Landmark>,
    pub method_jobs: u16,
    pub group: GroupRules,
    pub kept: usize,
}

/// A kind of building whose works are recorded under `works_share` too, unless the record has works
/// of the kind from the last `months`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Landmark {
    pub kind: String,
    pub months: i32,
}

/// The countries a decision is compared with.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupRules {
    pub size: usize,
    /// With fewer than this there is no comparison.
    pub least: usize,
    pub people: i64,
}

/// What was decided. Countries are market indices, rates per mille. The save writes a variant by
/// its index: new ones go at the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    /// A law the player asked for came into force.
    Law { from: u16, to: u16 },
    /// The income tax of each class.
    Tax {
        from: [Fixed; TAX_CLASSES],
        to: [Fixed; TAX_CLASSES],
    },
    /// The tariff of some goods, moved together: (good, before, after), `None` by the rule.
    Tariff {
        goods: Vec<(u16, Option<u16>, Option<u16>)>,
    },
    /// The points over the tariff for one partner.
    PartnerTariff { partner: u16, from: i16, to: i16 },
    /// An embargo imposed (`on`) or lifted.
    Embargo { on_whom: u16, on: bool },
    /// Works of a kind of building the player ordered, done in the month, and what they cost.
    Works { kind: u16, works: u32, cost: Fixed },
    /// An agreement with the countries of the other side, signed or denounced or broken to its end.
    Agreement {
        id: u32,
        others: Vec<u16>,
        signed: bool,
    },
    /// A war with the countries of the other side, begun (`end` empty) or ended.
    War {
        id: u32,
        others: Vec<u16>,
        end: Option<WarEnd>,
    },
    /// The method of a kind of building, fixed or (`None`) left to the owners.
    Method {
        kind: u16,
        from: Option<u8>,
        to: Option<u8>,
    },
}

impl Decision {
    /// The countries on the other side of it, which are no measure of what came after.
    fn others(&self) -> &[u16] {
        match self {
            Self::Agreement { others, .. } | Self::War { others, .. } => others,
            Self::PartnerTariff { partner: c, .. } | Self::Embargo { on_whom: c, .. } => {
                std::slice::from_ref(c)
            }
            _ => &[],
        }
    }

    /// Past the ceiling, the lowest goes first.
    fn rank(&self) -> u8 {
        match self {
            Self::Method { .. } => 0,
            Self::Tariff { .. } | Self::PartnerTariff { .. } | Self::Embargo { .. } => 1,
            Self::Tax { .. } => 2,
            Self::Works { .. } => 3,
            Self::Law { .. } | Self::Agreement { .. } | Self::War { .. } => 4,
        }
    }
}

/// How a country stood on a day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Portrait {
    /// Months the first two cover: twelve, or fewer at the start of the record.
    pub months: u8,
    /// GDP per person over the last twelve months, at 1925 base prices, in units of GDP per
    /// thousand people; with fewer months, brought to a year.
    pub gdp_per_thousand: Fixed,
    /// What the government took in less what it spent over the same months, per mille of GDP.
    pub result: Fixed,
    /// Life expectancy at birth, years.
    pub life: Fixed,
    /// 0–1.
    pub literacy: Fixed,
    /// The price level (`Money::price_level`) and the inflation, percent a year.
    pub price_level: Fixed,
    pub inflation: Fixed,
    /// 0–1.
    pub legitimacy: Fixed,
}

/// The country and the median of the group on the same day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortraitPair {
    /// The day it was taken, the first of the month at or after the day it is for.
    pub date: Date,
    pub own: Portrait,
    /// `None` with too few countries left in the group.
    pub group: Option<Portrait>,
}

/// One decision and what came after.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionEntry {
    /// The country the player had, which may not be the one it has now.
    pub country: u16,
    /// The day it took effect; for an agreement, the first of the month that found it.
    pub date: Date,
    /// The day of the order, when there was one.
    pub ordered: Option<Date>,
    pub what: Decision,
    /// The countries it is compared with, fixed on the day it was recorded ([`group`]).
    pub group: Vec<u16>,
    /// By [`PORTRAITS`].
    pub portraits: [Option<PortraitPair>; PORTRAITS.len()],
}

impl DecisionEntry {
    fn complete(&self) -> bool {
        self.portraits.iter().all(Option::is_some)
    }
}

/// What an order was about, to give its day to the entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ordered {
    Law(u16),
    Tax,
    Good(u16),
    Partner(u16),
    Embargo(u16),
    Method(u16),
    /// One for each work, region and kind.
    Work(u32, u16),
    /// Any dealing with a country: a proposal, an answer.
    Deal(u16),
    Agreement(u32),
    Crisis(u32),
    War(u32),
}

/// Works of the player's done since the last reading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Built {
    pub kind: u16,
    pub works: u32,
    pub cost: Fixed,
    pub done: Date,
    /// The oldest order among them.
    pub ordered: Date,
}

/// The player's country as last recorded, to compare with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub country: u16,
    pub tax: [Fixed; TAX_CLASSES],
    pub goods: Vec<(u16, u16)>,
    pub partners: Vec<(u16, i16)>,
    pub embargoes: Vec<u16>,
    pub methods: Vec<(u16, u8)>,
    /// Agreements in force and wars under way with the country in them.
    pub agreements: Vec<(u32, Vec<u16>)>,
    pub wars: Vec<u32>,
    /// Law changes and ended wars of the world already read.
    pub laws: usize,
    pub ended: usize,
}

/// The last twelve months of a country, the oldest first: GDP and the government's result, per
/// thousand people. Per person, so that a province won or lost is no growth.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub months: Vec<(Fixed, Fixed)>,
    /// Whether the month under way was followed from its first day. The one the player came in
    /// was not: it is dropped, not counted as a month.
    pub whole: bool,
    /// The month under way, in all.
    pub gdp: Fixed,
    pub result: Fixed,
}

impl Window {
    fn close(&mut self, people: i64) {
        if people > 0 && self.whole {
            if self.months.len() == YEAR {
                self.months.remove(0);
            }
            let per = |x: Fixed| x.mul_ratio(1000, people);
            self.months.push((per(self.gdp), per(self.result)));
        } else {
            self.months.clear();
        }
        self.whole = people > 0;
        (self.gdp, self.result) = (Fixed::ZERO, Fixed::ZERO);
    }
}

/// `GameWorld::decisions`; empty without a player.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionsState {
    /// In the order they were recorded.
    pub entries: Vec<DecisionEntry>,
    /// Orders waiting for their effect, with their day.
    pub orders: Vec<(Ordered, Date)>,
    pub built: Vec<Built>,
    pub seen: Option<Seen>,
    /// By market.
    pub windows: Vec<Window>,
    /// What the player's government spent in each of the last twelve months, the oldest first,
    /// and in the month under way.
    pub spent: Vec<Fixed>,
    pub spending: Fixed,
}

impl DecisionsState {
    /// Notes the day of an order: the last one, but for the works, which have one each.
    fn note(&mut self, s: Ordered, date: Date) {
        if !matches!(s, Ordered::Work(..)) {
            self.orders.retain(|(x, _)| *x != s);
        }
        self.orders.push((s, date));
    }

    /// The day of the order about `s`, which then waits no more.
    fn take(&mut self, s: Ordered) -> Option<Date> {
        let i = self.orders.iter().position(|(x, _)| *x == s)?;
        Some(self.orders.remove(i).1)
    }

    fn day(&self, s: Ordered) -> Option<Date> {
        self.orders.iter().find(|(x, _)| *x == s).map(|(_, d)| *d)
    }

    /// The day of the last order about one of `s`; all of them are used up.
    fn take_last(&mut self, s: impl IntoIterator<Item = Ordered>) -> Option<Date> {
        s.into_iter().filter_map(|s| self.take(s)).max()
    }

    /// A work paid by the state is done: the player's, if one ordered there waits.
    pub fn work_done(&mut self, p: &Project, cost: Fixed, date: Date) {
        let Some(ordered) = self.take(Ordered::Work(p.region, p.kind)) else {
            return;
        };
        match self.built.iter_mut().find(|b| b.kind == p.kind) {
            Some(b) => {
                b.works += 1;
                b.cost += cost;
                b.done = date;
                b.ordered = b.ordered.min(ordered);
            }
            None => self.built.push(Built {
                kind: p.kind,
                works: 1,
                cost,
                done: date,
                ordered,
            }),
        }
    }

    /// Adds a week of the markets: `gdp` is what each made in it.
    pub fn add_week(&mut self, markets: &[Market], gdp: &[Fixed], player: usize) {
        self.windows.resize_with(markets.len(), Window::default);
        for ((w, m), gdp) in self.windows.iter_mut().zip(markets).zip(gdp) {
            w.gdp += *gdp;
            w.result += m.budget.revenue - spending(m);
        }
        self.spending += markets.get(player).map_or(Fixed::ZERO, spending);
    }

    /// `country` begins again as another: it is no longer the one of the entries' groups.
    pub fn forget(&mut self, country: usize) {
        if let Some(w) = self.windows.get_mut(country) {
            *w = Window::default();
        }
        for e in &mut self.entries {
            e.group.retain(|c| usize::from(*c) != country);
        }
    }

    /// Past the ceiling, the oldest of the lowest rank with every portrait taken goes.
    fn trim(&mut self, kept: usize) {
        while self.entries.len() > kept {
            let out = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(i, e)| (!e.complete(), e.what.rank(), *i))
                .map(|(i, _)| i);
            let Some(i) = out else { return };
            self.entries.remove(i);
        }
    }
}

/// What a treasury spent last week.
fn spending(m: &Market) -> Fixed {
    let b = &m.budget;
    b.payroll + b.goods + b.services + b.works + b.interest
}

/// The day of an order of the player's, noted before the command runs.
pub fn ordered(world: &mut GameWorld, command: &GameCommand, date: Date) {
    let Some(id) = world.player else { return };
    let ix = |world: &GameWorld, tag: &str| {
        let i = world.countries.iter().position(|(_, c)| c.tag == tag)?;
        u16::try_from(i).ok()
    };
    let one = |s: Option<Ordered>| s.into_iter().collect::<Vec<_>>();
    use GameCommand as G;
    let (tag, subjects) = match command {
        G::SetLaw { tag, law } | G::DecreeLaw { tag, law } => {
            // Asked again while on its way, it keeps the day it was first asked for.
            let c = ix(world, tag);
            let going = (world.bills.bills.iter()).any(|b| Some(b.country) == c && b.law == *law);
            if going && world.decisions.day(Ordered::Law(*law)).is_some() {
                return;
            }
            (tag, vec![Ordered::Law(*law)])
        }
        G::SetTaxRates { tag, .. } => (tag, vec![Ordered::Tax]),
        G::SetGoodsTariff { tag, goods, .. } => {
            (tag, goods.iter().copied().map(Ordered::Good).collect())
        }
        G::SetPartnerTariff { tag, partner, .. } => {
            (tag, one(ix(world, partner).map(Ordered::Partner)))
        }
        G::Embargo { tag, target, .. } => (tag, one(ix(world, target).map(Ordered::Embargo))),
        // The session turns the order for a public building, and with `state_levels_obey` for every
        // kind, into a `FixMethod` of the whole country (`Session::method_order`).
        G::SetMethod { tag, kind, .. }
        | G::FixMethod {
            tag,
            region: None,
            kind,
            ..
        } => (tag, vec![Ordered::Method(*kind)]),
        G::QueueWork { tag, work } | G::QueueStateWork { tag, work } => {
            (tag, vec![Ordered::Work(work.region, work.kind)])
        }
        G::QueueMonument { tag, work, .. } => (tag, vec![Ordered::Work(work.region, work.kind)]),
        G::ProposeTreaty { tag, to, .. }
        | G::Demand {
            tag, target: to, ..
        } => (tag, one(ix(world, to).map(Ordered::Deal))),
        G::AnswerProposal { tag, id, .. } => {
            let from = world.treaties.table.open.iter().find(|p| p.id == *id);
            let from = from.and_then(|p| ix(world, &p.from));
            (tag, one(from.map(Ordered::Deal)))
        }
        G::Denounce { tag, agreement } | G::DenounceArms { tag, agreement } => {
            (tag, vec![Ordered::Agreement(*agreement)])
        }
        G::Declare { tag, crisis, .. } | G::AnswerCrisis { tag, crisis, .. } => {
            (tag, vec![Ordered::Crisis(*crisis)])
        }
        G::AnswerCall { tag, war, .. } => (tag, vec![Ordered::War(*war)]),
        _ => return,
    };
    if world
        .countries
        .iter()
        .any(|(i, c)| i == id && c.tag == *tag)
    {
        for s in subjects {
            world.decisions.note(s, date);
        }
    }
}

/// A decision found, the day it took effect and that of its order.
type Found = (Decision, Date, Option<Date>);

/// Writes the entries and their portraits on the first of each month.
pub struct DecisionsMonth {
    pub rules: Arc<DecisionRules>,
    pub catalogue: Arc<Catalogue>,
    pub borders: Option<Arc<crate::borders::BorderRules>>,
    pub duties: Option<Arc<Duties>>,
}

impl System<GameWorld> for DecisionsMonth {
    type Changes = ();

    fn name(&self) -> &'static str {
        "decisions"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 1 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .read(crate::war::state::WAR)
    }

    fn compute(&self, _: &TickCtx, _: &GameWorld) {}

    fn apply(&self, ctx: &TickCtx, (): (), world: &mut GameWorld) {
        self.read(ctx.date, world);
    }
}

impl DecisionsMonth {
    /// The reading of a first of the month.
    pub fn read(&self, date: Date, world: &mut GameWorld) {
        let ci = crate::delegation::player(world).and_then(|ci| u16::try_from(ci).ok());
        let Some(ci) = ci.filter(|c| usize::from(*c) < world.econ.markets.len()) else {
            return;
        };
        let mut state = std::mem::take(&mut world.decisions);
        self.month(date, world, ci, &mut state);
        world.decisions = state;
    }
    fn month(&self, today: Date, world: &GameWorld, c: u16, state: &mut DecisionsState) {
        let ci = usize::from(c);
        let mut people = vec![0i64; world.econ.markets.len()];
        for r in &world.econ.regions {
            people[usize::from(r.market)] += r.population();
        }
        state
            .windows
            .resize_with(world.econ.markets.len(), Window::default);
        for (w, n) in state.windows.iter_mut().zip(&people) {
            w.close(*n);
        }
        let same = state.seen.take().filter(|s| s.country == c);
        let spending = std::mem::take(&mut state.spending);
        if same.is_none() {
            // Another country, or the first reading: what it already had is no decision, and the
            // month was not followed whole.
            state.spent.clear();
            state.built.clear();
        } else {
            if state.spent.len() == YEAR {
                state.spent.remove(0);
            }
            state.spent.push(spending);
        }
        let mut seen = same.clone().unwrap_or_else(|| Seen::of(world, c));
        if same.is_some() {
            let mut found = Vec::new();
            self.laws(world, state, &mut seen, &mut found);
            self.taxes(world, state, &mut seen, &mut found);
            self.tariffs(world, state, &mut seen, &mut found);
            self.works(world, state, ci, &mut found);
            agreements(world, state, &mut seen, today, &mut found);
            wars(world, state, &mut seen, &mut found);
            self.methods(world, state, &mut seen, &mut found);
            for (what, date, ordered) in found {
                let group = group(
                    &self.rules.group,
                    self.borders.as_deref(),
                    world,
                    &people,
                    ci,
                    &what,
                );
                state.entries.push(DecisionEntry {
                    country: c,
                    date,
                    ordered,
                    what,
                    group,
                    portraits: [None; PORTRAITS.len()],
                });
            }
        }
        state.seen = Some(seen);
        self.portraits(today, world, &people, state);
        state.trim(self.rules.kept);
    }

    /// The laws asked for that came into force since the last reading.
    fn laws(
        &self,
        world: &GameWorld,
        state: &mut DecisionsState,
        seen: &mut Seen,
        found: &mut Vec<Found>,
    ) {
        let changes = &world.politics.changes;
        for l in changes.iter().skip(seen.laws) {
            if l.country == seen.country && l.by == Enactor::Command {
                let ordered = state.take(Ordered::Law(l.to));
                found.push((
                    Decision::Law {
                        from: l.from,
                        to: l.to,
                    },
                    l.date,
                    ordered,
                ));
            }
        }
        seen.laws = changes.len();
    }

    fn taxes(
        &self,
        world: &GameWorld,
        state: &mut DecisionsState,
        seen: &mut Seen,
        found: &mut Vec<Found>,
    ) {
        let b = &world.econ.markets[usize::from(seen.country)].budget;
        let day = state.day(Ordered::Tax).filter(|_| !b.tax_auto);
        let Some(day) = day else {
            state.take(Ordered::Tax);
            seen.tax = b.tax_rates;
            return;
        };
        let least = Fixed::from_ratio(self.rules.tax_points.into(), 1000);
        // Under the threshold the order goes on waiting: the next ones may add up to it.
        if (b.tax_rates.iter().zip(&seen.tax)).any(|(a, b)| (*a - *b).abs() >= least) {
            let from = std::mem::replace(&mut seen.tax, b.tax_rates);
            found.push((
                Decision::Tax {
                    from,
                    to: b.tax_rates,
                },
                day,
                state.take(Ordered::Tax),
            ));
        }
    }

    fn tariffs(
        &self,
        world: &GameWorld,
        state: &mut DecisionsState,
        seen: &mut Seen,
        found: &mut Vec<Found>,
    ) {
        let c = seen.country;
        let ci = usize::from(c);
        let m = &world.econ.markets[ci];
        let least = i64::from(self.rules.tariff_points);
        let empty = Default::default();
        let table = world.tariffs.table(ci).unwrap_or(&empty);
        let get = |t: &[(u16, u16)], g: u16| t.iter().find(|x| x.0 == g).map(|x| x.1);
        let rule = self
            .duties
            .as_ref()
            .map_or_else(
                || m.laws.effects.first().map_or(Fixed::ZERO, |e| e.tariff),
                |d| d.rate(ci, m),
            )
            .raw();

        // The goods: what the player ordered, among those the country imports enough of.
        let worth = |g: usize| (m.net_import[g].max(Fixed::ZERO)) * m.price[g];
        let all: Fixed = (0..m.net_import.len()).map(worth).sum();
        let mut moved = Vec::new();
        let mut days = Vec::new();
        for g in 0..m.net_import.len() {
            let good = g as u16;
            let (from, to) = (get(&seen.goods, good), get(&table.goods, good));
            let Some(day) = state.day(Ordered::Good(good)) else {
                set(&mut seen.goods, good, to);
                continue;
            };
            let points = (to.map_or(rule, i64::from) - from.map_or(rule, i64::from)).abs();
            let weighs = worth(g) >= all.mul_ratio(self.rules.import_share.into(), 1000)
                && worth(g) > Fixed::ZERO;
            if from != to && weighs && points < least {
                continue;
            }
            state.take(Ordered::Good(good));
            set(&mut seen.goods, good, to);
            if from != to && weighs {
                moved.push((good, from, to));
                days.push(day);
            }
        }
        if let Some(day) = days.into_iter().max() {
            found.push((Decision::Tariff { goods: moved }, day, Some(day)));
        }

        // The partners.
        let trade = &world.econ.trade;
        let n = usize::from(trade.n);
        let from_partner = |p: usize| {
            let sold = |v: &[Fixed]| v.get(p * n + ci).copied().unwrap_or(Fixed::ZERO);
            if ci < n && p < n {
                sold(&trade.year) + sold(&trade.last_year)
            } else {
                Fixed::ZERO
            }
        };
        let imports: Fixed = (0..n).map(from_partner).sum();
        for p in 0..world.econ.markets.len() {
            let partner = p as u16;
            let from = (seen.partners.iter().find(|x| x.0 == partner)).map_or(0, |x| x.1);
            let to = table.points(partner);
            let Some(day) = state.day(Ordered::Partner(partner)) else {
                set(&mut seen.partners, partner, (to != 0).then_some(to));
                continue;
            };
            let weighs = from_partner(p) >= imports.mul_ratio(self.rules.import_share.into(), 1000)
                && from_partner(p) > Fixed::ZERO;
            if from != to && weighs && (i64::from(to) - i64::from(from)).abs() < least {
                continue;
            }
            state.take(Ordered::Partner(partner));
            set(&mut seen.partners, partner, (to != 0).then_some(to));
            if from != to && weighs {
                found.push((
                    Decision::PartnerTariff { partner, from, to },
                    day,
                    Some(day),
                ));
            }
        }

        // Every embargo.
        let now: Vec<u16> = (world.tariffs.embargoes.iter())
            .filter(|e| e.0 == c)
            .map(|e| e.1)
            .collect();
        for p in 0..world.econ.markets.len() {
            let on_whom = p as u16;
            let on = now.contains(&on_whom);
            let day = state.take(Ordered::Embargo(on_whom));
            if let Some(day) = day
                && on != seen.embargoes.contains(&on_whom)
            {
                found.push((Decision::Embargo { on_whom, on }, day, Some(day)));
            }
        }
        seen.embargoes = now;
    }

    /// Whether small works are of a kind recorded all the same, and not recorded of late.
    fn landmark(&self, state: &DecisionsState, ci: usize, b: &Built) -> bool {
        let key = &self.catalogue.buildings[usize::from(b.kind)].key;
        let Some(l) = self.rules.landmarks.iter().find(|l| l.kind == *key) else {
            return false;
        };
        !(state.entries.iter()).any(|e| {
            usize::from(e.country) == ci
                && matches!(e.what, Decision::Works { kind, .. } if kind == b.kind)
                && months(e.date, b.done) < l.months
        })
    }

    /// The works done in the month, and the orders of works that are no longer in the queue.
    fn works(
        &self,
        world: &GameWorld,
        state: &mut DecisionsState,
        ci: usize,
        found: &mut Vec<Found>,
    ) {
        let months = state.spent.len().max(1) as i64;
        let year = state
            .spent
            .iter()
            .copied()
            .sum::<Fixed>()
            .mul_ratio(YEAR as i64, months);
        let least = year.mul_ratio(self.rules.works_share.into(), 1000);
        for b in std::mem::take(&mut state.built) {
            if b.cost > Fixed::ZERO && (b.cost >= least || self.landmark(state, ci, &b)) {
                let (kind, works, cost) = (b.kind, b.works, b.cost);
                found.push((
                    Decision::Works { kind, works, cost },
                    b.done,
                    Some(b.ordered),
                ));
            }
        }
        let mut waiting: Vec<(u32, u16)> = world.econ.markets[ci]
            .queue
            .iter()
            .filter(|p| p.public)
            .map(|p| (p.region, p.kind))
            .collect();
        state.orders.retain(|(s, _)| match s {
            Ordered::Work(r, k) => match waiting.iter().position(|w| *w == (*r, *k)) {
                Some(i) => {
                    waiting.swap_remove(i);
                    true
                }
                None => false,
            },
            _ => true,
        });
    }

    fn methods(
        &self,
        world: &GameWorld,
        state: &mut DecisionsState,
        seen: &mut Seen,
        found: &mut Vec<Found>,
    ) {
        let ci = usize::from(seen.country);
        let now = world
            .industry
            .methods
            .get(ci)
            .map_or(&[][..], Vec::as_slice);
        let ordered: Vec<u16> = (state.orders.iter())
            .filter_map(|(s, _)| match s {
                Ordered::Method(k) => Some(*k),
                _ => None,
            })
            .collect();
        if !ordered.is_empty() {
            let jobs = jobs(&self.catalogue, world, ci);
            let all: i64 = jobs.iter().sum();
            for kind in ordered {
                let get = |v: &[(u16, u8)]| v.iter().find(|x| x.0 == kind).map(|x| x.1);
                let (from, to) = (get(&seen.methods), get(now));
                let day = state.take(Ordered::Method(kind));
                let here = jobs.get(usize::from(kind)).copied().unwrap_or(0);
                if let Some(day) = day
                    && from != to
                    && here > 0
                    && here * 1000 >= all * i64::from(self.rules.method_jobs)
                {
                    found.push((Decision::Method { kind, from, to }, day, Some(day)));
                }
            }
        }
        seen.methods = now.to_vec();
    }

    /// Takes the portraits due today.
    fn portraits(
        &self,
        today: Date,
        world: &GameWorld,
        people: &[i64],
        state: &mut DecisionsState,
    ) {
        let mut taken: Vec<Option<Option<Portrait>>> = vec![None; people.len()];
        let mut of = |c: u16| -> Option<Portrait> {
            let slot = taken.get_mut(usize::from(c))?;
            *slot.get_or_insert_with(|| portrait(world, people, &state.windows, usize::from(c)))
        };
        for e in &mut state.entries {
            for (slot, after) in e.portraits.iter_mut().zip(PORTRAITS) {
                if slot.is_some() || months(e.date, today) < after {
                    continue;
                }
                let group: Vec<Portrait> = e.group.iter().filter_map(|c| of(*c)).collect();
                *slot = Some(PortraitPair {
                    date: today,
                    own: of(e.country).unwrap_or_default(),
                    group: (group.len() >= self.rules.group.least).then(|| median(&group)),
                });
            }
        }
    }
}

impl Seen {
    fn of(world: &GameWorld, country: u16) -> Self {
        let ci = usize::from(country);
        let table = world.tariffs.table(ci);
        Self {
            country,
            tax: world.econ.markets[ci].budget.tax_rates,
            goods: table.map(|t| t.goods.clone()).unwrap_or_default(),
            partners: table.map(|t| t.partners.clone()).unwrap_or_default(),
            embargoes: (world.tariffs.embargoes.iter())
                .filter(|e| e.0 == country)
                .map(|e| e.1)
                .collect(),
            methods: world.industry.methods.get(ci).cloned().unwrap_or_default(),
            agreements: in_force(world, country),
            wars: (world.war.conflicts.wars.iter())
                .filter(|w| w.side_a.contains(&country) || w.side_b.contains(&country))
                .map(|w| w.id)
                .collect(),
            laws: world.politics.changes.len(),
            ended: world.records.wars.len(),
        }
    }
}

/// Sets or takes off the value of `key` in a sorted table.
fn set<V>(table: &mut Vec<(u16, V)>, key: u16, value: Option<V>) {
    match (table.binary_search_by_key(&key, |x| x.0), value) {
        (Ok(i), Some(v)) => table[i].1 = v,
        (Ok(i), None) => {
            table.remove(i);
        }
        (Err(i), Some(v)) => table.insert(i, (key, v)),
        (Err(_), None) => {}
    }
}

/// The agreements in force with `country` in them, and who is on the other side.
fn in_force(world: &GameWorld, country: u16) -> Vec<(u32, Vec<u16>)> {
    let ix = |tag: &String| {
        let i = world.countries.iter().position(|(_, c)| c.tag == *tag)?;
        u16::try_from(i).ok()
    };
    let Some((_, own)) = world.countries.iter().nth(usize::from(country)) else {
        return Vec::new();
    };
    (world.treaties.agreements.iter())
        .filter_map(|a| {
            let other = if a.side_a.contains(&own.tag) {
                &a.side_b
            } else if a.side_b.contains(&own.tag) {
                &a.side_a
            } else {
                return None;
            };
            Some((a.id, other.iter().filter_map(ix).collect()))
        })
        .collect()
}

/// The agreements signed since the last reading, and those that ended by a notice or a breach. One
/// whose term ran out is no decision.
fn agreements(
    world: &GameWorld,
    state: &mut DecisionsState,
    seen: &mut Seen,
    today: Date,
    found: &mut Vec<Found>,
) {
    let now = in_force(world, seen.country);
    let has = |v: &[(u32, Vec<u16>)], id: u32| v.iter().any(|a| a.0 == id);
    for (id, others) in &now {
        if !has(&seen.agreements, *id) {
            let ordered = state.take_last(others.iter().copied().map(Ordered::Deal));
            let (id, others, signed) = (*id, others.clone(), true);
            found.push((Decision::Agreement { id, others, signed }, today, ordered));
        }
    }
    for (id, others) in std::mem::take(&mut seen.agreements) {
        let broken = (world.records.notices.iter()).any(|n| n.agreement == id)
            || world.treaties.breaches.iter().any(|b| b.agreement == id);
        if !has(&now, id) && broken {
            let ordered = state.take(Ordered::Agreement(id));
            let signed = false;
            found.push((Decision::Agreement { id, others, signed }, today, ordered));
        }
    }
    seen.agreements = now;
}

/// The wars begun and ended since the last reading; one that did both makes two entries.
fn wars(world: &GameWorld, state: &mut DecisionsState, seen: &mut Seen, found: &mut Vec<Found>) {
    let c = seen.country;
    let against = |a: &[u16], b: &[u16]| {
        if a.contains(&c) {
            Some(b.to_vec())
        } else {
            b.contains(&c).then(|| a.to_vec())
        }
    };
    let mut begun = |state: &mut DecisionsState, id, crisis: Option<u32>, others: &[u16], since| {
        let of_crisis = crisis.map(Ordered::Crisis);
        let ordered = state.take_last([Ordered::War(id)].into_iter().chain(of_crisis));
        let others = others.to_vec();
        let end = None;
        found.push((Decision::War { id, others, end }, since, ordered));
    };
    let mut now = Vec::new();
    for w in &world.war.conflicts.wars {
        if let Some(others) = against(&w.side_a, &w.side_b) {
            if !seen.wars.contains(&w.id) {
                let (y, m, d) = w.since;
                begun(state, w.id, Some(w.crisis), &others, Date::new(y, m, d));
            }
            now.push(w.id);
        }
    }
    let mut over = Vec::new();
    for w in world.records.wars.iter().skip(seen.ended) {
        let Some(others) = against(&w.side_a, &w.side_b) else {
            continue;
        };
        if !seen.wars.contains(&w.id) {
            begun(state, w.id, None, &others, w.since);
        }
        let ordered = state.take_last(others.iter().copied().map(Ordered::Deal));
        let (id, end) = (w.id, Some(w.end));
        over.push((Decision::War { id, others, end }, w.until, ordered));
    }
    found.extend(over);
    seen.ended = world.records.wars.len();
    seen.wars = now;
}

/// The jobs filled in `ci`, by kind of building.
fn jobs(cat: &Catalogue, world: &GameWorld, ci: usize) -> Vec<i64> {
    let mut out = Vec::new();
    for r in world
        .econ
        .regions
        .iter()
        .filter(|r| usize::from(r.market) == ci)
    {
        for p in &r.plants {
            let k = usize::from(p.kind);
            if out.len() <= k {
                out.resize(k + 1, 0);
            }
            let workers = (cat.buildings.get(k))
                .and_then(|b| b.methods.get(usize::from(p.method)))
                .map_or(0, |m| m.workers);
            out[k] += (p.staffing * p.levels).mul_ratio(workers, 1).to_int_round();
        }
    }
    out
}

/// The countries a decision of `ci` is compared with: the sovereign ones nearest to it in GDP per
/// person over the last closed year, without those it touches (`ci`'s own subjects, who is at war
/// with it, the other side of what was decided). The only place that chooses them.
fn group(
    rules: &GroupRules,
    borders: Option<&crate::borders::BorderRules>,
    world: &GameWorld,
    people: &[i64],
    ci: usize,
    what: &Decision,
) -> Vec<u16> {
    let income = |c: usize| {
        let m = &world.econ.markets[c];
        (people[c] > 0).then(|| m.gdp_last_year.mul_ratio(1_000_000, people[c]))
    };
    let Some(own) = income(ci) else {
        return Vec::new();
    };
    let mut near: Vec<(Fixed, u16)> = (0..world.econ.markets.len())
        .filter(|&c| {
            let ix = c as u16;
            c != ci
                && people[c] >= rules.people
                && borders.is_none_or(|b| b.overlord_of(world, c).is_none())
                && !world.war.conflicts.at_war(ci as u16, ix)
                && !what.others().contains(&ix)
        })
        .filter_map(|c| Some((ratio(income(c)?, own), c as u16)))
        .collect();
    near.sort_unstable();
    near.truncate(rules.size);
    near.into_iter().map(|(_, c)| c).collect()
}

/// How many times the larger is the smaller: twice as rich is as far as half as rich.
fn ratio(a: Fixed, b: Fixed) -> Fixed {
    let (low, high) = (a.min(b), a.max(b));
    if low > Fixed::ZERO {
        high.mul_div(Fixed::from_int(1000), low)
    } else {
        Fixed::MAX
    }
}

/// How country `c` stands; `None` for one with no people left.
fn portrait(world: &GameWorld, people: &[i64], windows: &[Window], c: usize) -> Option<Portrait> {
    let n = *people.get(c)?;
    if n == 0 {
        return None;
    }
    let m = &world.econ.markets[c];
    let window = windows.get(c).map_or(&[][..], |w| &w.months);
    let months = window.len();
    let gdp: Fixed = window.iter().map(|x| x.0).sum();
    let result: Fixed = window.iter().map(|x| x.1).sum();
    let market = c as u16;
    let mut literacy = Fixed::ZERO;
    let (mut life, mut lives) = (Fixed::ZERO, 0i64);
    for r in world.econ.regions.iter().filter(|r| r.market == market) {
        literacy += r.literacy.mul_ratio(r.population(), n);
    }
    for colony in [false, true] {
        if let Some(v) = world
            .demography
            .territory_rates(&world.econ, market, colony)
        {
            let here: i64 = (world.econ.regions.iter())
                .filter(|r| r.market == market && r.colony == colony)
                .map(crate::econ::state::Region::population)
                .sum();
            life += v.life.mul_ratio(here, n);
            lives += here;
        }
    }
    Some(Portrait {
        months: months as u8,
        gdp_per_thousand: gdp.mul_ratio(YEAR as i64, months.max(1) as i64),
        result: if gdp > Fixed::ZERO {
            result.mul_div(Fixed::from_int(1000), gdp)
        } else {
            Fixed::ZERO
        },
        life: if lives > 0 { life } else { Fixed::ZERO },
        literacy,
        price_level: m.money.price_level,
        inflation: m.money.inflation,
        legitimacy: Fixed::from_ratio(world.politics.legitimacy(c).into(), 1000),
    })
}

/// The median of each number, on its own; with an even count, the mean of the two in the middle.
fn median(of: &[Portrait]) -> Portrait {
    let mid = |f: fn(&Portrait) -> Fixed| {
        let mut v: Vec<Fixed> = of.iter().map(f).collect();
        v.sort_unstable();
        let n = v.len();
        (v[(n - 1) / 2] + v[n / 2]) / 2
    };
    Portrait {
        months: of.iter().map(|p| p.months).min().unwrap_or(0),
        gdp_per_thousand: mid(|p| p.gdp_per_thousand),
        result: mid(|p| p.result),
        life: mid(|p| p.life),
        literacy: mid(|p| p.literacy),
        price_level: mid(|p| p.price_level),
        inflation: mid(|p| p.inflation),
        legitimacy: mid(|p| p.legitimacy),
    }
}

/// Whole months from `a` to `b`.
fn months(a: Date, b: Date) -> i32 {
    let m = |d: Date| d.year * 12 + i32::from(d.month);
    m(b) - m(a) - i32::from(b.day < a.day)
}
