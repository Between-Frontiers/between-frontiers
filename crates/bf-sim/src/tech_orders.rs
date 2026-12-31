//! Technologies the state orders (switch `tech_orders`; docs/research.pt-BR.md, "Encomenda
//! tecnológica"; `data/research/orders.ron`). Two forms, one of each per country at a time:
//!
//! - **Order**, for a product already understood. A share of GDP a year buys a laboratory's goods
//!   every week, and what the market delivers pays for the next stage. Three things hold it: the
//!   money, the country's own researchers (part of its research points is taken off everything
//!   else) and the time the work takes. The month's progress is the larger of the order's and of
//!   what the technology would have made without it.
//! - **Programme**, for a practice (`research::Practice`): the treasury pays a small share of GDP and
//!   the service that applies the practice reaches further. It holds no researcher. The two of the
//!   school have none: their stage is the enrolment.
//!
//! Stopping keeps the progress and loses the money. [`TechOrders`] is written with the research
//! (`RESEARCH`).

use std::sync::Arc;

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Fixed, Weekday};
use serde::{Deserialize, Serialize};

use crate::econ::Catalogue;
use crate::econ::public::{REVENUE_SMOOTHING, goods_budget};
use crate::econ::state::Market;
use crate::econ::week::ECON;
use crate::game::GameWorld;
use crate::research::{Practice, Stage, TechTree};
use crate::research_system::{PROTOTYPE_COST, RESEARCH, ahead};
use crate::war::WAR;
use crate::war::programme::basket_buy;

/// Shares of GDP are in hundredths of a thousandth.
const SHARE_UNIT: i64 = 100_000;
/// A nuclear programme's share is per mille (`war::programme::Programme::share`).
const PER_MILLE: u16 = 100;
/// The years a forecast looks ahead.
const HORIZON: i32 = 75;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub dollars_per_point: u32,
    /// The least years from the idea to the prototype.
    pub years: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeRule {
    pub cost: u16,
    pub cost_priority: u16,
    pub reach: u16,
    pub reach_priority: u16,
}

/// `data/research/orders.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrdersFile {
    pub product: Price,
    pub nuclear: Price,
    pub nuclear_family: Vec<String>,
    pub bombs: Vec<String>,
    pub programme_chain: Vec<String>,
    pub points_carried: u32,
    pub held: u16,
    pub held_priority: u16,
    pub max_share: u16,
    pub practice: PracticeRule,
}

/// The rule against the tree and the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdersSetup {
    pub rule: OrdersFile,
    nuclear_family: Vec<usize>,
    bombs: Vec<usize>,
    programme_chain: Vec<usize>,
    /// What a laboratory uses, weighted by its value at base prices.
    basket: Vec<(u16, u32)>,
}

impl OrdersFile {
    pub fn resolve(&self, tree: &TechTree, cat: &Catalogue) -> Result<OrdersSetup, String> {
        let find = |keys: &[String]| -> Result<Vec<usize>, String> {
            keys.iter()
                .map(|k| {
                    tree.tech(k)
                        .ok_or_else(|| format!("unknown technology {k}"))
                })
                .collect()
        };
        if self.points_carried == 0
            || self.held == 0
            || self.held > self.held_priority
            || self.held_priority > 1000
            || i64::from(self.max_share) > SHARE_UNIT
            || [self.product, self.nuclear]
                .iter()
                .any(|p| p.dollars_per_point == 0 || p.years == 0)
        {
            return Err("prices, years and shares must be positive, and shares at most one".into());
        }
        let lab = cat.laboratory.ok_or("no laboratory in the catalogue")?;
        let basket = cat.buildings[usize::from(lab)].methods[0]
            .inputs
            .iter()
            .map(|&(g, q)| {
                let value = (q * cat.goods[usize::from(g)].base_price).to_int_round();
                (g, u32::try_from(value).unwrap_or(u32::MAX))
            })
            .collect();
        Ok(OrdersSetup {
            nuclear_family: find(&self.nuclear_family)?,
            bombs: find(&self.bombs)?,
            programme_chain: find(&self.programme_chain)?,
            basket,
            rule: self.clone(),
        })
    }
}

/// What the state asks for: the path of the technology says which.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Order,
    Programme,
}

/// Why a country may not ask for a technology.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It, or one it requires, is still unknown there: that is science. All that is left to
    /// understand, itself included, each after what it requires: the way a research goal takes.
    /// Empty for who is not a country: it holds no land.
    Unknown(Vec<u16>),
    /// Only a nuclear programme makes it.
    Bomb,
    /// The nuclear programme under way already works on it.
    NuclearProgramme,
    /// The country already makes it at scale, or applies the practice everywhere.
    Done,
    /// A school's stage is its enrolment: the way is the schools.
    School,
}

/// What holds an order back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Money,
    People,
    Time,
}

/// The next stage of an ordered technology, with the penalty for being ahead of history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub points: Fixed,
    pub dollars: Fixed,
    pub months: Fixed,
}

/// The least share of GDP an order asks for, whoever asks: a hundredth of a percent a year.
pub const LEAST_SHARE: u16 = 10;

/// Parts of a step a [`Pace`] counts in: the three places of [`Fixed`] would give a small order up to
/// a thousandth of the step it did not pay for.
pub const STEP_PARTS: i64 = 1_000_000;
/// Those of the least progress the state keeps.
const PROGRESS_PARTS: i64 = STEP_PARTS / 1000;

/// Of a step, what each limit lets a month make, in [`STEP_PARTS`], rounded down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    pub money: i64,
    pub people: i64,
    pub time: i64,
}

/// `a × b / d`, down or up to a whole number.
fn parts(a: i64, b: i64, d: i64, up: bool) -> i64 {
    let (n, d) = (i128::from(a) * i128::from(b), i128::from(d));
    let whole = if up { (n + d - 1) / d } else { n / d };
    i64::try_from(whole).unwrap_or(i64::MAX)
}

impl Pace {
    pub fn rate(self) -> i64 {
        self.money.min(self.people).min(self.time)
    }

    pub fn limit(self) -> Limit {
        if self.time <= self.money && self.time <= self.people {
            Limit::Time
        } else if self.people <= self.money {
            Limit::People
        } else {
            Limit::Money
        }
    }
}

/// An order as it would go with the money, the research and the output of today.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Forecast {
    /// (year, month) of the prototype and of the industry; `None` past [`HORIZON`] years.
    pub prototype: Option<(i32, u8)>,
    pub industry: Option<(i32, u8)>,
    /// What it buys from today until the industry, or until the horizon.
    pub spent: Fixed,
    /// The most of the country's research it holds.
    pub held: Fixed,
    /// What holds the stage under way.
    pub limit: Option<Limit>,
    /// (year, month) the stage under way ends with the order, and without it.
    pub next: Option<(i32, u8)>,
    pub without: Option<(i32, u8)>,
    /// (year, month) of the industry without the order.
    pub without_industry: Option<(i32, u8)>,
}

impl Forecast {
    /// Whether the order brings the stage under way, or the industry, any sooner. Where it does not,
    /// `limit` says what holds the order.
    pub fn helps(&self) -> bool {
        let sooner = |with: Option<(i32, u8)>, without: Option<(i32, u8)>| match (with, without) {
            (Some(with), Some(without)) => with < without,
            (with, _) => with.is_some(),
        };
        sooner(self.next, self.without) || sooner(self.industry, self.without_industry)
    }
}

/// What a country has for an order, today.
#[derive(Clone, Copy, Debug)]
pub struct Means {
    /// Research points a month.
    pub points: Fixed,
    pub gdp: Fixed,
    /// Of GDP a year (see [`OrdersFile::max_share`]).
    pub share: u16,
    pub priority: bool,
    /// What a month makes of the stage under way without the order
    /// (`research_system::Research::alone`).
    pub alone: Fixed,
    /// The same of the industry, for a technology still at science
    /// (`research_system::Research::alone_all`); zero where it is not known.
    pub later: Fixed,
    /// What the order under way for the same technology has in hand ([`TechOrder::month`],
    /// [`TechOrder::carry`]); zero for a new one.
    pub saved: Fixed,
    pub carry: u32,
}

impl OrdersSetup {
    /// Whether country `c` may ask for technology `t`, and in which form.
    pub fn may(
        &self,
        world: &GameWorld,
        tree: &TechTree,
        c: usize,
        t: usize,
    ) -> Result<Form, Refusal> {
        let (Some(stages), Some(tech)) = (world.research.stage.get(c), tree.techs.get(t)) else {
            return Err(Refusal::Unknown(Vec::new()));
        };
        if !crate::extinct::exists(world, c as u16) {
            return Err(Refusal::Unknown(Vec::new()));
        }
        if tech.practice.and_then(Practice::cuts).is_some() {
            return Err(Refusal::School);
        }
        if self.bombs.contains(&t) {
            return Err(Refusal::Bomb);
        }
        let mut left = tree.way_to(stages, t);
        if left.is_empty() {
            // Understood itself, as a treaty may leave it: what it requires may not be.
            for &r in &tech.requires {
                for u in tree.way_to(stages, usize::from(r)) {
                    if !left.contains(&u) {
                        left.push(u);
                    }
                }
            }
        }
        if !left.is_empty() {
            return Err(Refusal::Unknown(
                left.into_iter().map(|u| u as u16).collect(),
            ));
        }
        let (form, last) = if tech.practice.is_some() {
            (Form::Programme, Stage::Diffused)
        } else {
            (Form::Order, Stage::Industrial)
        };
        if stages[t] >= last {
            return Err(Refusal::Done);
        }
        if self.programme_chain.contains(&t) && world.war.nuclear.of(c as u16).is_some() {
            return Err(Refusal::NuclearProgramme);
        }
        Ok(form)
    }

    /// The stage after `stage` of product `t`: half the technology's cost each.
    pub fn step(&self, tree: &TechTree, t: usize, stage: Stage, year: i32) -> Option<Step> {
        let tech = &tree.techs[t];
        let price = if self.nuclear_family.contains(&t) {
            self.rule.nuclear
        } else {
            self.rule.product
        };
        let (years, history) = match stage {
            Stage::Science => (i64::from(price.years), tech.demonstrated),
            Stage::Prototype => (tech.interval(), tech.industrialized),
            _ => return None,
        };
        let early = ahead(year, history);
        let points = Fixed::from_int(i64::from(tech.cost)) * PROTOTYPE_COST * early;
        Some(Step {
            points,
            dollars: points * i64::from(price.dollars_per_point),
            months: early * (years * 12),
        })
    }

    /// The points of a month, of `points`, an order may hold.
    fn holds(&self, points: Fixed, priority: bool) -> Fixed {
        let held = if priority {
            self.rule.held_priority
        } else {
            self.rule.held
        };
        Fixed::from_raw(parts(
            points.max(Fixed::ZERO).raw(),
            i64::from(held),
            1000,
            false,
        ))
    }

    /// What a month makes of `step` with `points` of research and `money` in hand.
    pub fn pace(&self, step: Step, points: Fixed, money: Fixed, priority: bool) -> Pace {
        let carried = self.holds(points, priority) * i64::from(self.rule.points_carried);
        let of = |have: Fixed, all: Fixed| {
            let all = all.max(Fixed::ONE);
            parts(have.max(Fixed::ZERO).raw(), STEP_PARTS, all.raw(), false)
        };
        Pace {
            money: of(money, step.dollars),
            people: of(carried, step.points),
            time: of(Fixed::ONE, step.months),
        }
    }

    /// The money `rate` of `step` takes: never more than what [`OrdersSetup::pace`] was given.
    pub fn cost(&self, step: Step, rate: i64) -> Fixed {
        let dollars = step.dollars.max(Fixed::ONE);
        Fixed::from_raw(parts(rate, dollars.raw(), STEP_PARTS, true))
    }

    /// The money of a month held only by the people and the time of `pace`.
    fn usable(&self, step: Step, pace: Pace) -> Fixed {
        self.cost(step, pace.people.min(pace.time))
    }

    /// The money is a ceiling: no more is bought than a month may use (`usable`), a quarter of it
    /// a week, and a quarter over `saved`, the money in hand. The most of the week and of the room
    /// left, which may be below zero.
    fn purchase(&self, usable: Fixed, saved: Fixed) -> (Fixed, Fixed) {
        (usable / 4, usable + usable / 4 - saved)
    }

    /// The country's own points a month of `rate` of `step` takes off the rest of its research:
    /// never more than the part an order may hold.
    pub fn held(&self, step: Step, rate: i64) -> Fixed {
        let carried = STEP_PARTS * i64::from(self.rule.points_carried);
        let points = step.points.max(Fixed::ONE);
        Fixed::from_raw(parts(rate, points.raw(), carried, true))
    }

    /// The share of `order` once the nuclear programme has taken its own: both under one ceiling.
    pub fn share(&self, world: &GameWorld, order: &TechOrder) -> u16 {
        let nuclear =
            (world.war.nuclear.of(order.country)).map_or(0, |p| p.share.saturating_mul(PER_MILLE));
        order.share.min(self.rule.max_share.saturating_sub(nuclear))
    }

    /// What the public programme for a practice costs a year (share of GDP) and adds to the reach.
    pub fn practice(&self, priority: bool) -> (u16, Fixed) {
        let p = self.rule.practice;
        let (cost, reach) = if priority {
            (p.cost_priority, p.reach_priority)
        } else {
            (p.cost, p.reach)
        };
        (cost, Fixed::from_ratio(i64::from(reach), 1000))
    }

    /// How an order of product `t` would go from `stage` and `progress` at (year, month), with
    /// `means` as they are today: each month is the larger of the order's and of what the technology
    /// makes without it, as in the simulation.
    pub fn forecast(
        &self,
        tree: &TechTree,
        t: usize,
        (mut stage, mut progress): (Stage, Fixed),
        (year, month): (i32, u8),
        means: Means,
    ) -> Forecast {
        let mut out = Forecast::default();
        let money = means
            .gdp
            .max(Fixed::ZERO)
            .mul_ratio(i64::from(means.share), SHARE_UNIT)
            / 12;
        let (mut saved, mut carry) = (means.saved.max(Fixed::ZERO), means.carry);
        let first = year * 12 + i32::from(month) - 1;
        let date = |m: i32| Some((m.div_euclid(12), (m.rem_euclid(12) + 1) as u8));
        // The penalty for being ahead of history falls with the years, for the order and without it.
        let tech = &tree.techs[t];
        let from = stage;
        let alone = |stage: Stage, y: i32| {
            let history = match stage {
                Stage::Science => tech.demonstrated,
                _ => tech.industrialized,
            };
            let rate = if stage == from {
                means.alone
            } else {
                means.later
            };
            rate * ahead(year, history) / ahead(y, history)
        };
        let (mut by_itself, mut at) = (progress, stage);
        for m in first..first + HORIZON * 12 {
            by_itself += alone(at, m.div_euclid(12));
            if by_itself >= Fixed::ONE {
                out.without = out.without.or(date(m));
                if at != Stage::Science {
                    out.without_industry = date(m);
                    break;
                }
                (by_itself, at) = (Fixed::ZERO, Stage::Prototype);
            }
        }
        for m in first..first + HORIZON * 12 {
            let y = m.div_euclid(12);
            let Some(step) = self.step(tree, t, stage, y) else {
                break;
            };
            // What the month's own money allows: what is in hand would hide that it falls short.
            let pace = self.pace(step, means.points, money, means.priority);
            out.limit.get_or_insert(pace.limit());
            let (week, room) = self.purchase(self.usable(step, pace), saved);
            let bought = money.min(week * 52 / 12).min(room).max(Fixed::ZERO);
            out.spent += bought;
            saved += bought;
            let rate = (self.pace(step, means.points, saved, means.priority)).rate();
            saved -= self.cost(step, rate);
            out.held = out.held.max(self.held(step, rate));
            // As in the simulation, the month is the larger of the two and the order pays for its own.
            progress += credit(&mut carry, rate).max(alone(stage, y));
            if progress >= Fixed::ONE {
                (progress, carry) = (Fixed::ZERO, 0);
                let when = date(m);
                out.next = out.next.or(when);
                if stage == Stage::Science {
                    stage = Stage::Prototype;
                    out.prototype = when;
                } else {
                    stage = Stage::Industrial;
                    out.industry = when;
                }
            }
        }
        out
    }
}

/// The progress `rate` makes with what was in `carry`, which keeps what does not make a thousandth.
fn credit(carry: &mut u32, rate: i64) -> Fixed {
    let made = i64::from(*carry) + rate.max(0);
    *carry = (made % PROGRESS_PARTS) as u32;
    Fixed::from_raw(made / PROGRESS_PARTS)
}

/// An order or a programme under way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechOrder {
    pub country: u16,
    pub tech: u16,
    /// Of GDP a year (see [`OrdersFile::max_share`]); 0 marks a public programme, whose price the
    /// rule sets.
    pub share: u16,
    pub priority: bool,
    /// (year, month, day) it was given.
    pub since: (i32, u8, u8),
    /// Money spent so far.
    pub spent: Fixed,
    /// Money delivered and not yet turned into progress.
    pub month: Fixed,
    /// Paid for and still short of a thousandth of the stage, in [`STEP_PARTS`].
    pub carry: u32,
    /// What it buys this week: good and quantity.
    pub buying: Vec<(u16, Fixed)>,
    /// What that costs at the prices it was bought at, or a week of a programme: the budget's rule
    /// takes it off the state's other purchases (`econ::public::goods_budget`).
    pub week: Fixed,
    /// The state of the pioneer plant; nothing reads it yet.
    pub site: Option<u16>,
    /// The country that carries it out for the state, `None` its own; nothing sets or reads it yet.
    pub supplier: Option<u16>,
}

impl TechOrder {
    pub fn form(&self) -> Form {
        if self.share == 0 {
            Form::Programme
        } else {
            Form::Order
        }
    }

    /// A month of `step` with `points` of research: the progress it makes, and the points it takes
    /// off the rest of the research. What it uses leaves the money in hand.
    pub fn advance(&mut self, setup: &OrdersSetup, step: Step, points: Fixed) -> (Fixed, Fixed) {
        let rate = setup.pace(step, points, self.month, self.priority).rate();
        self.month -= setup.cost(step, rate);
        (credit(&mut self.carry, rate), setup.held(step, rate))
    }
}

/// The orders and programmes under way, by country and then the order before the programme.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechOrders {
    pub rows: Vec<TechOrder>,
    /// By market, what the budget's rule takes off the other purchases for each 1 000 the orders ask
    /// for ([`line_reading`]), smoothed over a quarter. Kept while the country has an order; zero
    /// for the others, empty while nobody has one.
    pub line_share: Vec<Fixed>,
    /// By market, the week the reading is taken from: all of one settlement, so that a nuclear
    /// programme that grows or ends the Monday after does not enter it. As long as `line_share`.
    #[serde(default)]
    pub settled: Vec<PurchaseWeek>,
}

/// What a week's settlement says of the purchases of a state with an order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseWeek {
    /// The state's room for purchases by the budget's rule, and what its order and its programme
    /// asked for beside it, as the week began.
    pub room: Fixed,
    pub asked: Fixed,
    /// Of what they asked for, what came.
    pub got: Fixed,
    /// Paid on top of the room: the order's and the nuclear programme's.
    pub apart: Fixed,
}

/// What `m` delivered of `goods` in its last settlement, at its prices.
fn delivered(m: &Market, goods: &[(u16, Fixed)]) -> Fixed {
    (goods.iter())
        .map(|&(g, q)| q * m.buy_ratio[usize::from(g)] * m.price[usize::from(g)])
        .sum()
}

/// The least part of its room the line of an order counts the state as spending: below it an
/// order would take more than twice its price off the other purchases.
const SPENT_FLOOR: Fixed = Fixed::from_raw(500);

/// What comes off the state's other purchases for each 1 000 an order asks for (in thousands, or
/// the three places of [`Fixed`] would hold the average up to half a percent off): the part of it the
/// market delivers (`None` before it buys anything: all of it), over the part of its room for
/// purchases the state spends. What it asks for and the market does not have costs nothing on
/// either side, so a cut of 1 in the room saves only the part of it that would be spent.
fn line_reading(delivered: Option<Fixed>, spent: Fixed) -> Fixed {
    delivered.unwrap_or(Fixed::ONE).max(Fixed::ZERO) * 1000 / spent.max(SPENT_FLOOR).min(Fixed::ONE)
}

/// The reading `now` of a week in the average `s`, which starts at the first one.
fn follow(s: &mut Fixed, now: Fixed) {
    if *s == Fixed::ZERO {
        *s = now;
    } else {
        *s += (now - *s).mul_ratio(1, REVENUE_SMOOTHING);
    }
}

impl TechOrders {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.line_share.is_empty()
    }

    pub fn of(&self, country: usize, form: Form) -> Option<&TechOrder> {
        (self.rows.iter()).find(|o| usize::from(o.country) == country && o.form() == form)
    }

    /// Whether `country` has an order or a programme under way.
    pub fn of_country(&self, country: u16) -> bool {
        self.rows.iter().any(|o| o.country == country)
    }

    /// The goods the order of `country` buys this week.
    pub fn buying(&self, country: usize) -> Option<&[(u16, Fixed)]> {
        let order = self.of(country, Form::Order)?;
        (!order.buying.is_empty()).then_some(&order.buying)
    }

    /// Credits the order of `country` with what its market `m` has just delivered of the week's
    /// purchases and the treasury paid: once, in the settlement, so that an order that ends before
    /// the next Monday has it in its account too. `bomb` is what its nuclear programme bought.
    pub fn credit(&mut self, country: usize, m: &Market, bomb: &[(u16, Fixed)]) {
        let (mut order, mut programme) = (Fixed::ZERO, Fixed::ZERO);
        for o in (self.rows.iter_mut()).filter(|o| usize::from(o.country) == country) {
            if o.form() == Form::Order {
                order = delivered(m, &o.buying);
                o.month += order;
                o.spent += order;
            } else {
                // A programme's money is all spent.
                programme = o.week;
            }
        }
        if let Some(s) = self
            .settled
            .get_mut(country)
            .filter(|s| s.room.is_positive())
        {
            s.got = order + programme;
            s.apart = order + delivered(m, bomb);
        }
    }

    /// Gives an order (`share` above 0) or opens a programme (0). A change of money or priority
    /// goes on with the same one; another technology takes its place.
    pub fn give(&mut self, new: TechOrder) {
        let form = new.form();
        match (self.rows.iter_mut()).find(|o| o.country == new.country && o.form() == form) {
            Some(o) if o.tech == new.tech => {
                o.share = new.share;
                o.priority = new.priority;
                o.site = new.site;
            }
            Some(o) => *o = new,
            None => {
                self.rows.push(new);
                (self.rows).sort_by_key(|o| (o.country, o.form() == Form::Programme));
            }
        }
    }

    /// Ends what `country` asked of `tech`: the progress stays, the money is lost.
    pub fn stop(&mut self, country: usize, tech: u16) {
        (self.rows).retain(|o| usize::from(o.country) != country || o.tech != tech);
        self.tidy();
    }

    pub fn forget(&mut self, country: usize) {
        (self.rows).retain(|o| usize::from(o.country) != country);
        self.tidy();
    }

    /// Follows the technologies to where `to` says they are in another tree; an order for one that is
    /// not there ends.
    pub fn realign(&mut self, to: impl Fn(u16) -> Option<u16>) {
        self.rows.retain_mut(|o| match to(o.tech) {
            Some(t) => {
                o.tech = t;
                true
            }
            None => false,
        });
        self.tidy();
    }

    /// Drops the reading of the purchases of who has no order.
    fn tidy(&mut self) {
        if self.rows.is_empty() {
            self.line_share.clear();
            self.settled.clear();
        }
        let mut has = vec![false; self.line_share.len()];
        for o in &self.rows {
            if let Some(has) = has.get_mut(usize::from(o.country)) {
                *has = true;
            }
        }
        for (s, _) in (self.line_share.iter_mut().zip(&has)).filter(|(_, has)| !**has) {
            *s = Fixed::ZERO;
        }
        for (s, _) in (self.settled.iter_mut().zip(&has)).filter(|(_, has)| !**has) {
            *s = PurchaseWeek::default();
        }
    }

    /// Copies what each country's order and programme cost this week to its market, where the
    /// budget's rule reads it: after the week's orders, after a command that changes them and after
    /// loading a world.
    pub fn sync(&self, markets: &mut [Market]) {
        for m in markets.iter_mut() {
            m.ordered = Fixed::ZERO;
            m.ordered_line = Fixed::ZERO;
        }
        for o in &self.rows {
            let c = usize::from(o.country);
            if let Some(m) = markets.get_mut(c) {
                let share = self.line_share.get(c).copied().unwrap_or(Fixed::ZERO);
                m.ordered += o.week;
                m.ordered_line = m.ordered * share / 1000;
            }
        }
    }
}

impl HashState for TechOrders {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.rows.len());
        for o in &self.rows {
            h.write_u16(o.country);
            h.write_u16(o.tech);
            h.write_u16(o.share);
            h.write_u8(u8::from(o.priority));
            h.write_i64(i64::from(o.since.0));
            h.write_u8(o.since.1);
            h.write_u8(o.since.2);
            o.spent.hash_state(h);
            o.month.hash_state(h);
            h.write_u32(o.carry);
            h.write_len(o.buying.len());
            for (g, q) in &o.buying {
                h.write_u16(*g);
                q.hash_state(h);
            }
            o.week.hash_state(h);
            h.write_u32(o.site.map_or(u32::MAX, u32::from));
            h.write_u32(o.supplier.map_or(u32::MAX, u32::from));
        }
        h.write_len(self.line_share.len());
        for s in &self.line_share {
            s.hash_state(h);
        }
        h.write_len(self.settled.len());
        for s in &self.settled {
            for x in [s.room, s.asked, s.got, s.apart] {
                x.hash_state(h);
            }
        }
    }
}

/// Buys for the week for each order, before the market clears (`econ::week::Week` adds `buying` to
/// the state's purchases, paid by the treasury, and credits what came: [`TechOrders::credit`]).
pub struct OrdersWeek {
    pub setup: Arc<OrdersSetup>,
    pub tree: Arc<TechTree>,
}

impl System<GameWorld> for OrdersWeek {
    /// `None` while nobody has an order.
    type Changes = Option<TechOrders>;

    fn name(&self) -> &'static str {
        "tech-orders"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Weekly(Weekday::Monday)
    }

    fn access(&self) -> Access {
        Access::new()
            .read(ECON)
            .read(WAR)
            .read(RESEARCH)
            .write(ECON)
            .write(RESEARCH)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Option<TechOrders> {
        if world.tech_orders.is_empty() {
            return None;
        }
        let mut out = world.tech_orders.clone();
        // Done, or taken over by a nuclear programme, or not understood after a change of owner.
        out.rows.retain(|o| {
            let (c, t) = (usize::from(o.country), usize::from(o.tech));
            self.setup.may(world, &self.tree, c, t) == Ok(o.form())
        });
        // The reading of who has an order, from its first week; nobody else keeps one.
        out.line_share.resize(world.econ.markets.len(), Fixed::ZERO);
        (out.settled).resize(world.econ.markets.len(), PurchaseWeek::default());
        out.tidy();
        for row in out.rows.chunk_by(|a, b| a.country == b.country) {
            let c = usize::from(row[0].country);
            let Some(m) = world.econ.markets.get(c) else {
                continue;
            };
            let week = out.settled[c];
            let week = if week.room.is_positive() {
                week
            } else {
                // Before its first settlement, the accounts of a week without it.
                let bomb = (world.war.nuclear.of(c as u16))
                    .map_or(Fixed::ZERO, |p| delivered(m, &p.buying));
                PurchaseWeek {
                    room: goods_budget(m),
                    apart: bomb,
                    ..Default::default()
                }
            };
            if week.room.is_positive() && m.budget.goods.is_positive() {
                let spent = (m.budget.goods - week.apart).max(Fixed::ZERO) / week.room;
                let part = (week.asked.is_positive()).then(|| week.got / week.asked);
                // A week that asked for nothing says nothing of what the market delivers.
                if part.is_some() || out.line_share[c] == Fixed::ZERO {
                    follow(&mut out.line_share[c], line_reading(part, spent));
                }
            }
        }
        for o in out.rows.iter_mut().filter(|o| o.form() == Form::Programme) {
            let gdp = (world.econ.markets.get(usize::from(o.country)))
                .map_or(Fixed::ZERO, |m| m.gdp_last_year);
            let (cost, _) = self.setup.practice(o.priority);
            o.week = practice_month(gdp, cost) * 12 / 52;
        }
        for o in out.rows.iter_mut().filter(|o| o.form() == Form::Order) {
            let (c, t) = (usize::from(o.country), usize::from(o.tech));
            let Some(m) = world.econ.markets.get(c) else {
                continue;
            };
            let points = world.research.points.get(c).copied().unwrap_or(Fixed::ZERO);
            let stage = world.research.stage[c][t];
            o.buying = match self.setup.step(&self.tree, t, stage, ctx.date.year) {
                Some(step) => {
                    let pace = self.setup.pace(step, points, Fixed::ZERO, o.priority);
                    let (week, room) =
                        (self.setup).purchase(self.setup.usable(step, pace), o.month);
                    let share = i64::from(self.setup.share(world, o));
                    let budget =
                        (m.gdp_last_year.max(Fixed::ZERO)).mul_ratio(share, SHARE_UNIT) / 52;
                    let money = budget.min(week).min(room).max(Fixed::ZERO);
                    basket_buy(&self.setup.basket, money, &m.price)
                }
                None => Vec::new(),
            };
            o.week = (o.buying.iter())
                .map(|(g, q)| *q * m.price[usize::from(*g)])
                .sum();
        }
        Some(out)
    }

    fn apply(&self, _ctx: &TickCtx, changes: Option<TechOrders>, world: &mut GameWorld) {
        let Some(mut orders) = changes else {
            return;
        };
        orders.sync(&mut world.econ.markets);
        // The week the settlement will close ([`TechOrders::credit`]).
        for row in orders.rows.chunk_by(|a, b| a.country == b.country) {
            let c = usize::from(row[0].country);
            if let (Some(s), Some(m)) = (orders.settled.get_mut(c), world.econ.markets.get(c)) {
                *s = PurchaseWeek {
                    room: goods_budget(m),
                    asked: m.ordered,
                    ..Default::default()
                };
            }
        }
        world.tech_orders = orders;
    }
}

/// A month of the practices' programme in a country with an output of `gdp` a year.
pub fn practice_month(gdp: Fixed, cost: u16) -> Fixed {
    gdp.max(Fixed::ZERO).mul_ratio(i64::from(cost), SHARE_UNIT) / 12
}

#[cfg(test)]
mod line_tests {
    use super::*;

    fn ratio(a: i64, b: i64) -> Fixed {
        Fixed::from_ratio(a, b)
    }

    #[test]
    fn what_the_market_does_not_deliver_is_not_taken_off() {
        assert_eq!(line_reading(Some(Fixed::ZERO), ratio(7, 10)), Fixed::ZERO);
        assert_eq!(
            line_reading(Some(ratio(1, 2)), ratio(1, 2)),
            Fixed::from_int(1000)
        );
        assert_eq!(line_reading(None, ratio(1, 2)), Fixed::from_int(2000));
        // At most twice the price of the order.
        assert_eq!(line_reading(None, ratio(1, 10)), Fixed::from_int(2000));
        // Nothing delivered from the first week on: no line at all.
        let mut s = Fixed::ZERO;
        for _ in 0..20 {
            follow(&mut s, line_reading(Some(Fixed::ZERO), ratio(7, 10)));
        }
        assert_eq!(s, Fixed::ZERO);
    }

    /// One average, over both parts together.
    #[test]
    fn a_new_reading_enters_the_average_once() {
        let steady = line_reading(Some(ratio(9, 10)), ratio(3, 4));
        let mut s = Fixed::ZERO;
        follow(&mut s, steady);
        follow(&mut s, steady);
        assert_eq!(s, steady);
        let short = line_reading(Some(ratio(6, 10)), ratio(3, 4));
        follow(&mut s, short);
        assert_eq!(s, steady + (short - steady).mul_ratio(1, REVENUE_SMOOTHING));
    }
}
