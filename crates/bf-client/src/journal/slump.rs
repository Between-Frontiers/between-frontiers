//! The entry of the economic crisis (`bf_sim::slump`): what is lit against its limit, what the
//! usual rules already do about it, what the government may do, and what is left for it to close.
//! It repeats no control: each answer leads to the folder that owns it.

use super::*;
use bf_sim::delegation::{Lever, taken};
use bf_sim::econ::gold::Regime;
use bf_sim::slump::{CALM_MONTHS, Held, WorksAccount};

/// How an answer stands today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The government may give it.
    Open,
    /// The law is in force, since the day it changed, if the campaign saw it.
    InForce(Option<Date>),
    /// The lever is fixed, by the government or by its folder. The simulation keeps no date.
    Fixed { folder: bool },
    /// The central bank decides the rate, not the government.
    BankDecides,
    /// Asked for, to take effect with the week's run.
    Asked,
    /// The country is off the gold standard.
    OffGold,
}

/// Something the government may do about the crisis. Its texts are `slump-answer-{key}`, with
/// `-does`, `-costs` and `-pace`.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub key: &'static str,
    /// The sign it works against, in the order of `Slump::lit`.
    pub against: usize,
    /// The folder that owns the control; `None` for a decision of the journal's own window: the gold
    /// standard, or the orders against the crisis.
    pub folder: Option<Screen>,
    pub state: State,
    /// Today's number and what goes with it; `None` where it is read elsewhere (the tariffs) or
    /// there is none.
    pub today: Option<Label>,
    pub under: Option<Label>,
}

/// Gold under the legal cover: for how many weeks in a row, the cover and the legal one, shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoldShort {
    pub weeks: u16,
    pub cover: f64,
    pub legal: f64,
}

/// The open crisis of the player's country, as its page shows it. Shares are of 1.
#[derive(Clone, Debug, PartialEq)]
pub struct SlumpView {
    pub since: Date,
    /// Which month of the crisis this is, the one it opened in being the first.
    pub month: u32,
    /// Months in a row with nothing lit.
    pub calm: u8,
    /// Output, run on the banks, profit.
    pub lit: [bool; 3],
    pub opened_by: [bool; 3],
    /// Output against the same months of the year before, and profit against its trend: a fall is
    /// negative.
    pub output: f64,
    pub profit: f64,
    /// Months in a row with the profit past its limit.
    pub weak: u8,
    pub jobless: f64,
    pub jobless_then: f64,
    /// The gold standard's cover, while it is under the legal one.
    pub gold_short: Option<GoldShort>,
    /// The output per week of each month kept, the oldest first; the last is the month before
    /// this one.
    pub months: Vec<f64>,
    /// What the usual rules changed: the tax, and what the state buys. Zero for no change.
    pub tax: f64,
    pub bought: f64,
    /// In the order of the signs they work against.
    pub answers: Vec<Answer>,
    /// What may be ordered against it; `None` with `crisis_works` off.
    pub orders: Option<OrdersView>,
}

/// The works the government may order, per mille of GDP a year.
pub const WORKS_STEPS: [u16; 4] = [0, 5, 10, bf_sim::slump::WORKS_MILLE];

/// The orders against the crisis (`bf_sim::slump::Orders`), with what they weigh on. Money by year.
#[derive(Clone, Debug, PartialEq)]
pub struct OrdersView {
    pub works: u16,
    pub hold_taxes: bool,
    pub gdp: f64,
    /// What the lenders would let through of each of [`WORKS_STEPS`].
    pub room: [f64; 4],
    /// Paid for the works ordered in the last twelve months, and what is left to pay of them.
    pub paid: f64,
    pub owed: f64,
    /// Why no more of the order becomes works now; `None` with nothing ordered.
    pub held: Option<Label>,
    /// Share of the year's output.
    pub debt: f64,
    /// Percent a year, of the bonds.
    pub rate: f64,
    pub cover: Option<Cover>,
}

/// Of a country on gold: the reserves over the money.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    pub now: f64,
    /// What the law asks for.
    pub legal: f64,
    /// Lenders start to leave from here.
    pub leaves: f64,
    /// Under the legal one by the week's reading: the order begins nothing.
    pub short: bool,
}

fn orders(world: &GameWorld, c: usize, m: &Market, rules: &Rules<'_>) -> OrdersView {
    let cover = (rules.gold.zip(world.gold.countries.get(c)))
        .filter(|(_, g)| g.regime == Regime::Gold)
        .and_then(|(r, g)| {
            let legal = *r.legal_cover.get(c)?;
            let floor = legal * r.floor;
            let leaves = floor + floor * rules.risk_band.unwrap_or_default();
            Some(Cover {
                now: f(g.cover),
                legal: f(legal),
                leaves: f(leaves),
                short: world.gold.short(c),
            })
        });
    let o = world.crisis_orders.of(c);
    let gdp = f(m.gdp_last_year);
    let account = world.crisis_orders.account(c);
    let trade = rules.catalogue.construction.map(usize::from);
    let price = trade.map_or(0.0, |g| f(m.price[g]));
    OrdersView {
        works: o.works,
        hold_taxes: o.hold_taxes,
        gdp,
        room: WORKS_STEPS.map(|n| f(bf_sim::econ::money::crisis_room(m, n)) * 12.0),
        paid: account.map_or(0.0, |a| f(a.paid.iter().sum())),
        owed: account.map_or(0.0, |a| f(a.works.iter().map(|w| w.left).sum()) * price),
        held: (o.works > 0).then(|| held(world, c, m, rules, account)),
        debt: if gdp > 0.0 {
            f(m.money.total_debt()) / gdp
        } else {
            0.0
        },
        rate: f(m.money.bond_rate),
        cover,
    }
}

/// The first thing that holds the works ordered back: the lenders, the building trade, then what
/// the month's account says. The gold ([`Cover::short`]) is told apart, before any order is given.
fn held(
    world: &GameWorld,
    c: usize,
    m: &Market,
    rules: &Rules<'_>,
    account: Option<&WorksAccount>,
) -> Label {
    if bf_sim::econ::money::crisis_room(m, world.crisis_orders.of(c).works) <= Fixed::ZERO {
        return label("slump-orders-refused");
    }
    let met = (rules.catalogue.construction)
        .and_then(|g| good_state(m, rules.catalogue, usize::from(g)))
        .map_or(1.0, |(met, _)| met);
    let at_work = account.is_some_and(|a| !a.works.is_empty());
    if at_work && met < 1.0 - LEAST_GAP {
        return label("slump-orders-builders").value("met", Value::Share(met));
    }
    label(match account.map_or(Held::Waiting, |a| a.held) {
        Held::Waiting | Held::Lenders | Held::Gold => "slump-orders-waiting",
        Held::Saving => "slump-orders-saving",
        Held::Queue => "slump-orders-queue",
        Held::Nothing => "slump-orders-nothing",
    })
}

/// Months from the one `a` is in to the one `b` is in.
pub fn months_between(a: (i32, u8), b: (i32, u8)) -> u32 {
    ((b.0 - a.0) * 12 + i32::from(b.1) - i32::from(a.1)).max(0) as u32
}

pub(super) fn entry(
    world: &GameWorld,
    c: usize,
    date: Date,
    rules: &Rules<'_>,
    works: &Works,
    out: &mut Vec<Entry>,
) {
    let (Some(s), Some(m)) = (world.slump.countries.get(c), world.econ.markets.get(c)) else {
        return;
    };
    let Some(open) = &s.open else { return };
    let lit = s.lit.iter().filter(|on| **on).count();
    let mut e = super::entry(
        Kind::Slump { since: open.since },
        if lit > 0 { Tone::Danger } else { Tone::Warning },
        label("slump-title"),
        label("slump-cause"),
        Screen::Budget,
    );
    e.progress = Some((
        f32::from(open.calm) / f32::from(CALM_MONTHS),
        label("slump-progress")
            .value("lit", Value::Count(lit as i64))
            .value("calm", Value::Count(i64::from(open.calm)))
            .value("all", Value::Count(i64::from(CALM_MONTHS))),
    ));

    let gold = rules.gold.and(world.gold.countries.get(c));
    let milli = |v: i32| f64::from(v) / 1000.0;
    let month = |d: Date| (d.year, d.month);
    // The correction of the tax counts only while its rule decides.
    let adjust = if m.budget.tax_auto {
        m.budget.adjust
    } else {
        Fixed::ONE
    };
    e.slump = Some(SlumpView {
        since: open.since,
        month: months_between(month(open.since), month(date)) + 1,
        calm: open.calm,
        lit: s.lit,
        opened_by: open.opened_by,
        output: -milli(s.drop),
        profit: -milli(s.fall),
        weak: s.weak,
        jobless: f(s.jobless),
        jobless_then: f(open.jobless),
        gold_short: gold
            .filter(|g| g.regime == Regime::Gold && g.weeks_short > 0)
            .zip(rules.gold.and_then(|r| r.legal_cover.get(c)))
            .map(|(g, legal)| GoldShort {
                weeks: g.weeks_short,
                cover: f(g.cover),
                legal: f(*legal),
            }),
        months: s.output.iter().map(|v| f(*v)).collect(),
        tax: f(adjust - Fixed::ONE),
        bought: f(austerity(m) - Fixed::ONE),
        answers: answers(world, c, m, date, rules, works),
        orders: rules.crisis_works.then(|| orders(world, c, m, rules)),
    });
    out.push(e);
}

/// The answers the game has today, in the order of the signs they work against.
fn answers(
    world: &GameWorld,
    c: usize,
    m: &Market,
    date: Date,
    rules: &Rules<'_>,
    works: &Works,
) -> Vec<Answer> {
    const OUTPUT: usize = 0;
    const RUN: usize = 1;
    const PROFIT: usize = 2;
    let new = |key, against, folder| Answer {
        key,
        against,
        folder,
        state: State::Open,
        today: None,
        under: None,
    };
    let fixed = |lever| State::Fixed {
        folder: !taken(world, c, lever),
    };
    let mut out = Vec::new();
    // A law nobody may be told of does nothing: the insurance acts through the confidence.
    if let Some(p) = rules.politics.filter(|_| !world.confidence.is_empty())
        && let Some(law) = p.law("deposit_insurance")
    {
        let state = in_force(world, c, p, law);
        out.push(Answer {
            state,
            today: Some(label(match state {
                State::InForce(_) => "slump-today-insured",
                _ => "slump-today-uninsured",
            })),
            ..new("deposits", RUN, Some(Screen::Laws))
        });
    }
    let b = &m.budget;
    let ordered = rules.crisis_works.then(|| world.crisis_orders.of(c));
    let given = |on: bool| match on {
        true => State::Fixed { folder: false },
        false => State::Open,
    };
    out.push(Answer {
        state: given(ordered.is_some_and(|o| o.works > 0)),
        today: Some(label("slump-today-works").value("money", Value::MoneyShort(f(b.works)))),
        under: Some(label("slump-today-works-queue").value("n", Value::Count(works.public as i64))),
        ..new("works", OUTPUT, ordered.is_none().then_some(Screen::Works))
    });
    // The rule raises only the taxes it decides.
    if let Some(o) = ordered.filter(|_| b.tax_auto) {
        let over = f(b.adjust - Fixed::ONE);
        out.push(Answer {
            state: given(o.hold_taxes),
            today: Some(if over == 0.0 {
                label("slump-today-tax-same")
            } else {
                label(if over > 0.0 {
                    "slump-today-tax-over"
                } else {
                    "slump-today-tax-under"
                })
                .value("share", Value::Share(over.abs()))
            }),
            under: Some(label("slump-today-tax-rule")),
            ..new("tax", OUTPUT, None)
        });
    }
    let paid = b.payroll + b.goods + b.services + b.works + b.interest;
    let balance = f(b.revenue - paid) * WEEKS;
    let gdp = f(m.gdp_last_year);
    out.push(Answer {
        state: match m.levers.deficit_cap {
            Some(_) => fixed(Lever::DeficitCap),
            None => State::Open,
        },
        today: Some(
            label(if balance < 0.0 {
                "slump-today-deficit"
            } else {
                "slump-today-surplus"
            })
            .value("money", Value::MoneyShort(balance.abs())),
        ),
        under: (gdp > 0.0)
            .then(|| label("slump-today-of-gdp").value("share", Value::Share(balance.abs() / gdp))),
        ..new("deficit", OUTPUT, Some(Screen::Budget))
    });
    out.push(Answer {
        state: if !m.money.subordinate(date.year) {
            State::BankDecides
        } else if m.money.rate_command.is_some() {
            State::Fixed { folder: false }
        } else {
            State::Open
        },
        today: Some(label("slump-today-rate").value("rate", Value::Rate(f(m.money.policy_rate)))),
        ..new("rate", PROFIT, Some(Screen::Money))
    });
    if let Some(g) = rules.gold.and(world.gold.countries.get(c)) {
        let on = g.regime == Regime::Gold;
        out.push(Answer {
            state: match (on, g.pending) {
                (true, Some(_)) => State::Asked,
                (true, None) => State::Open,
                (false, _) => State::OffGold,
            },
            today: Some(label(crate::screens::gold::regime_key(g.regime))),
            under: on.then(|| label("slump-today-cover").value("cover", Value::Share(f(g.cover)))),
            ..new("gold", PROFIT, None)
        });
    }
    out.push(new("tariff", PROFIT, Some(Screen::Trade)));
    out
}

/// Weeks the budget's week stands for, in a year.
const WEEKS: f64 = 52.0;

/// Whether `law` is in force, and since when.
fn in_force(world: &GameWorld, c: usize, p: &Politics, law: usize) -> State {
    let s = &world.politics;
    if s.law_in_force(c, usize::from(p.laws[law].group)) != Some(law as u16) {
        return State::Open;
    }
    let change =
        (s.changes.iter().rev()).find(|r| usize::from(r.country) == c && usize::from(r.to) == law);
    State::InForce(change.map(|r| r.date))
}
