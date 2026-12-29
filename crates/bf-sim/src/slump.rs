//! The economic crisis of each country (switch `economic_crisis`, `docs/confidence.pt-BR.md`, "Crise
//! econômica"): what is lit, since when, and what closes it. Read from what the simulation measures,
//! never from a date. Not the diplomatic crisis (`crate::crisis`).

use std::sync::Arc;

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::schedule::{Access, Cadence, ResourceId, System, TickCtx};
use laplace_schelling::{Date, Fixed, Weekday};
use serde::{Deserialize, Serialize};

use crate::econ::Economy;
use crate::game::GameWorld;

pub const SLUMP: ResourceId = ResourceId(20);

/// DESIGN VALUE: three months' real output this far under the same months of the year before, per
/// mille, is a slump. A fall of a tenth in two years always holds a year of at least this much.
pub const OUTPUT_FALL: i32 = 50;
/// DESIGN VALUE: the plants' profit this far under its trend, per mille, is a fall.
pub const PROFIT_FALL: i32 = 200;
/// DESIGN VALUE: months of such a fall in a row that light the sign.
pub const PROFIT_MONTHS: u8 = 3;
/// DESIGN VALUE: months in a row with nothing lit that close the crisis.
pub const CALM_MONTHS: u8 = 12;
/// Months of output compared at once, and kept: those and the same ones a year before.
const QUARTER: usize = 3;
const KEPT: usize = 12 + QUARTER;

/// The signs, in the order of the masks. The output opens the crisis alone; the run and the profit,
/// only together. Any of them keeps it open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Output,
    /// A run on the banks.
    Run,
    Profit,
}

/// An open crisis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenSlump {
    pub since: Date,
    /// What was lit the day it opened, by [`Sign`].
    pub opened_by: [bool; 3],
    /// Who had no job that day, to show against today's.
    pub jobless: Fixed,
    /// Months in a row with nothing lit.
    pub calm: u8,
}

/// The month's reading of one country.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slump {
    /// Real output per week of each of the last [`KEPT`] months, the oldest first.
    pub output: Vec<Fixed>,
    /// The year's output already counted (`Market::gdp_running` at the last reading), and what the
    /// month had made before the borders last moved in it.
    pub counted: Fixed,
    pub carried: Fixed,
    /// The output's fall under the year before, per mille (a rise negative).
    pub drop: i32,
    /// The profit's trend up to last month, and the fall under it, per mille of it (a gain negative).
    pub trend: Option<Fixed>,
    pub fall: i32,
    /// Months in a row with the fall past [`PROFIT_FALL`].
    pub weak: u8,
    /// Who has no job (`polity::measure::jobless`). Shown, lights nothing.
    pub jobless: Fixed,
    /// By [`Sign`].
    pub lit: [bool; 3],
    pub open: Option<OpenSlump>,
}

/// `now`'s fall under `before`, per mille of it; nothing to compare is no fall.
fn fall(before: Fixed, now: Fixed) -> i32 {
    if before == Fixed::ZERO {
        return 0;
    }
    let (b, n) = (i128::from(before.raw()), i128::from(now.raw()));
    ((b - n) * 1000 / b.abs()).clamp(-1000, 1000) as i32
}

/// What a country's month brings to the reading.
#[derive(Clone, Copy, Debug, Default)]
struct Month {
    /// The output of this year and of the last one (`Market::gdp_running`, `gdp_last_year`).
    year: [Fixed; 2],
    /// Weeks of output since the last reading.
    weeks: i64,
    profit: Fixed,
    /// The profit's trend with this month in it, which next month compares with.
    trend: Option<Fixed>,
    run: bool,
    jobless: Fixed,
}

impl Slump {
    /// Output made since the last reading; the year's account starts again each January.
    fn made(&self, [now, last]: [Fixed; 2]) -> Fixed {
        if now >= self.counted {
            now - self.counted
        } else {
            last - self.counted + now
        }
    }

    fn month(&mut self, x: &Month, date: Date) {
        let made = self.carried + self.made(x.year);
        self.carried = Fixed::ZERO;
        self.counted = x.year[0];
        if self.output.len() == KEPT {
            self.output.remove(0);
        }
        self.output.push(made / x.weeks.max(1));
        self.drop = if self.output.len() == KEPT {
            let sum = |v: &[Fixed]| v.iter().copied().sum::<Fixed>();
            fall(sum(&self.output[..QUARTER]), sum(&self.output[12..]))
        } else {
            0
        };
        self.fall = self.trend.map_or(0, |t| fall(t, x.profit));
        self.trend = x.trend;
        self.weak = if self.fall >= PROFIT_FALL {
            self.weak.saturating_add(1)
        } else {
            0
        };
        self.jobless = x.jobless;
        self.lit = [self.drop >= OUTPUT_FALL, x.run, self.weak >= PROFIT_MONTHS];
        let [output, run, profit] = self.lit;
        match &mut self.open {
            None if output || (run && profit) => {
                self.open = Some(OpenSlump {
                    since: date,
                    opened_by: self.lit,
                    jobless: x.jobless,
                    calm: 0,
                });
            }
            None => {}
            Some(c) => {
                c.calm = if output || run || profit {
                    0
                } else {
                    c.calm + 1
                };
                if c.calm >= CALM_MONTHS {
                    self.open = None;
                }
            }
        }
    }
}

/// Mondays, the day the economy's week runs, after the 1st of last month and up to `date`, a 1st.
fn weeks(date: Date) -> i64 {
    let (y, m) = if date.month == 1 {
        (date.year - 1, 12)
    } else {
        (date.year, date.month - 1)
    };
    let days = 1..=Date::days_in_month(y, m);
    let after = |d: u8| if d == 1 { date } else { Date::new(y, m, d) };
    days.filter(|&d| after(d).weekday() == Weekday::Monday)
        .count() as i64
}

/// `GameWorld::slump`: by country; empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlumpState {
    pub countries: Vec<Slump>,
}

/// The income of the people of each country, that says how much of it changes hands.
fn incomes(econ: &Economy) -> Vec<Fixed> {
    let mut out = vec![Fixed::ZERO; econ.markets.len()];
    for r in &econ.regions {
        if let Some(o) = out.get_mut(usize::from(r.market)) {
            *o += r.pops.iter().map(|p| p.income.max(Fixed::ZERO)).sum();
        }
    }
    out
}

/// DESIGN VALUE: most works against a crisis, per mille of GDP a year.
pub const WORKS_MILLE: u16 = 20;

/// What a government does about the crisis open in its country (switch `crisis_works`). It ends with
/// the crisis; the works begun are finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orders {
    /// Public works beyond the rule, per mille of last year's GDP a year, on the debt.
    pub works: u16,
    /// January raises no tax.
    pub hold_taxes: bool,
}

/// Why the works ordered did not all begin on the last 8th, the day of the investment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Held {
    /// Not asked yet: the works begin on the 8th.
    #[default]
    Waiting,
    /// The lenders bring nothing: too much debt, or too dear.
    Lenders,
    /// On gold with the cover under the legal one: the works spend the gold that is missing.
    Gold,
    /// The next work costs more than what is put by for it.
    Saving,
    /// More than a year of the order's own works in the queue.
    Queue,
    /// Nothing to build in the subjects the government gives weight to.
    Nothing,
}

/// A work the order began, while it is in the country's queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderedWork {
    pub region: u32,
    pub kind: u16,
    pub method: u8,
    pub points: Fixed,
    /// Points missing on the last 8th.
    pub left: Fixed,
}

/// Months of works paid that an account keeps, and of the order it may put by.
pub const ACCOUNT_MONTHS: usize = 12;

/// The works ordered, month by month. The room is a leave to begin works, never money: the
/// treasury pays each work as it advances, as any other.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorksAccount {
    /// Leave not used yet; up to [`ACCOUNT_MONTHS`] of what the lenders bring in a month now.
    pub room: Fixed,
    /// Begun since the order was given, by category of public works.
    pub begun: [Fixed; crate::econ::state::PUBLIC_CATEGORIES],
    pub works: Vec<OrderedWork>,
    /// Paid for these works in each of the last [`ACCOUNT_MONTHS`] months, the oldest first.
    pub paid: Vec<Fixed>,
    pub held: Held,
}

impl WorksAccount {
    /// The order ended: no leave is kept for another. The works begun go on.
    fn close(&mut self) {
        self.room = Fixed::ZERO;
        self.begun = Default::default();
        self.held = Held::Waiting;
    }

    fn pay(&mut self, paid: Fixed) {
        if self.paid.len() >= ACCOUNT_MONTHS {
            self.paid.remove(0);
        }
        self.paid.push(paid);
    }
}

/// What a country ordered, and the account of its works.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    pub orders: Orders,
    pub account: WorksAccount,
}

/// `GameWorld::crisis_orders`: by country; empty with nothing ordered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrdersState {
    pub countries: Vec<Response>,
}

impl OrdersState {
    pub fn is_empty(&self) -> bool {
        self.countries.is_empty()
    }

    pub fn of(&self, country: usize) -> Orders {
        (self.countries.get(country)).map_or_else(Orders::default, |r| r.orders)
    }

    pub fn account(&self, country: usize) -> Option<&WorksAccount> {
        self.countries.get(country).map(|r| &r.account)
    }

    pub fn set(&mut self, country: usize, orders: Orders) {
        if self.of(country) == orders {
            return;
        }
        if self.countries.len() <= country {
            self.countries.resize_with(country + 1, Response::default);
        }
        let r = &mut self.countries[country];
        r.orders = orders;
        if orders.works == 0 {
            r.account.close();
        }
        self.trim();
    }

    /// `country` begins again under another owner.
    pub fn forget(&mut self, country: usize) {
        if let Some(r) = self.countries.get_mut(country) {
            *r = Response::default();
            self.trim();
        }
    }

    /// The month's step of the works ordered (`econ::public::public_works`): what they paid since
    /// the last, those still in the queue and those begun now.
    pub fn month(&mut self, country: usize, account: WorksAccount, paid: Fixed) {
        let Some(r) = self.countries.get_mut(country) else {
            return;
        };
        r.account = account;
        r.account.pay(paid);
        if r.orders.works == 0 {
            r.account.close();
            if r.account.works.is_empty() && r.account.paid.iter().all(|p| *p <= Fixed::ZERO) {
                r.account = WorksAccount::default();
            }
        }
        self.trim();
    }

    /// The orders of a country whose crisis closed end.
    fn end(&mut self, slump: &SlumpState) {
        for (i, r) in self.countries.iter_mut().enumerate() {
            if !slump.open(i) {
                r.orders = Orders::default();
                r.account.close();
            }
        }
        self.trim();
    }

    /// One way to write the same orders, for the hash.
    fn trim(&mut self) {
        while self.countries.last() == Some(&Response::default()) {
            self.countries.pop();
        }
    }
}

impl HashState for OrdersState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.countries.len());
        for r in &self.countries {
            h.write_u16(r.orders.works);
            h.write_u8(u8::from(r.orders.hold_taxes));
            let a = &r.account;
            h.write_i64(a.room.raw());
            for b in &a.begun {
                h.write_i64(b.raw());
            }
            h.write_len(a.works.len());
            for w in &a.works {
                h.write_u32(w.region);
                h.write_u16(w.kind);
                h.write_u8(w.method);
                h.write_i64(w.points.raw());
                h.write_i64(w.left.raw());
            }
            h.write_len(a.paid.len());
            for p in &a.paid {
                h.write_i64(p.raw());
            }
            h.write_u8(a.held as u8);
        }
    }
}

impl SlumpState {
    pub fn is_empty(&self) -> bool {
        self.countries.is_empty()
    }

    /// Whether `country` has a crisis open.
    pub fn open(&self, country: usize) -> bool {
        self.countries
            .get(country)
            .is_some_and(|s| s.open.is_some())
    }

    /// `country` begins again under another owner: what was read of it is gone.
    pub fn forget(&mut self, country: usize) {
        if let Some(s) = self.countries.get_mut(country) {
            *s = Slump::default();
        }
    }

    /// Before the borders move: closes the output made so far. Gives what [`Self::moved`] asks for.
    pub fn moving(&mut self, econ: &Economy) -> Vec<Fixed> {
        if self.is_empty() {
            return Vec::new();
        }
        for (s, m) in self.countries.iter_mut().zip(&econ.markets) {
            s.carried += s.made([m.gdp_running, m.gdp_last_year]);
            s.counted = m.gdp_running;
        }
        incomes(econ)
    }

    /// After they moved: what each country made before counts by the part of it that is left or was
    /// won, so that a lost province is no slump, and a new one hides none.
    pub fn moved(&mut self, econ: &Economy, before: &[Fixed]) {
        if self.is_empty() {
            return;
        }
        self.countries
            .resize_with(econ.markets.len(), Slump::default);
        let now = incomes(econ);
        for (i, (s, m)) in self.countries.iter_mut().zip(&econ.markets).enumerate() {
            s.counted = m.gdp_running;
            let was = before.get(i).copied().unwrap_or(Fixed::ZERO);
            if was == now[i] {
                continue;
            }
            if was <= Fixed::ZERO || now[i] <= Fixed::ZERO {
                (s.output, s.carried) = (Vec::new(), Fixed::ZERO);
                continue;
            }
            for v in s.output.iter_mut().chain([&mut s.carried]) {
                *v = v.mul_div(now[i], was);
            }
        }
    }
}

/// The monthly reading, on the 1st, after the confidence and before the year turns.
pub struct SlumpMonth {
    pub cat: Arc<crate::econ::Catalogue>,
}

impl System<GameWorld> for SlumpMonth {
    type Changes = Vec<Slump>;

    fn name(&self) -> &'static str {
        "slump"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 1 }
    }

    fn access(&self) -> Access {
        Access::new().read(crate::econ::week::ECON).write(SLUMP)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        let econ = &world.econ;
        let mut profit = vec![Fixed::ZERO; econ.markets.len()];
        for r in &econ.regions {
            if let Some(o) = profit.get_mut(usize::from(r.market)) {
                *o += r.plants.iter().map(|p| p.profit).sum();
            }
        }
        let jobless = crate::polity::measure::jobless(&self.cat, world);
        let weeks = weeks(ctx.date);
        (econ.markets.iter().enumerate())
            .map(|(i, m)| {
                // A game that turns the switch on in the middle of a year counts from then on.
                let Some(mut s) = world.slump.countries.get(i).cloned() else {
                    return Slump {
                        counted: m.gdp_running,
                        ..Slump::default()
                    };
                };
                let c = world.confidence.markets.get(i);
                let x = Month {
                    year: [m.gdp_running, m.gdp_last_year],
                    weeks,
                    profit: profit[i],
                    trend: c.and_then(|c| c.trend_profit),
                    run: c.is_some_and(|c| c.run),
                    jobless: jobless[i],
                };
                s.month(&x, ctx.date);
                s
            })
            .collect()
    }

    fn apply(&self, _ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        world.slump.countries = changes;
        world.crisis_orders.end(&world.slump);
    }
}

impl HashState for SlumpState {
    fn hash_state(&self, h: &mut StateHasher) {
        let mask = |v: &[bool; 3]| {
            v.iter()
                .enumerate()
                .fold(0, |m, (i, &on)| m | u8::from(on) << i)
        };
        h.write_len(self.countries.len());
        for s in &self.countries {
            h.write_len(s.output.len());
            for v in &s.output {
                v.hash_state(h);
            }
            s.counted.hash_state(h);
            s.carried.hash_state(h);
            h.write_i64(i64::from(s.drop));
            h.write_u8(u8::from(s.trend.is_some()));
            s.trend.unwrap_or(Fixed::ZERO).hash_state(h);
            h.write_i64(i64::from(s.fall));
            h.write_u8(s.weak);
            s.jobless.hash_state(h);
            h.write_u8(mask(&s.lit));
            h.write_u8(u8::from(s.open.is_some()));
            if let Some(c) = &s.open {
                c.since.hash_state(h);
                h.write_u8(mask(&c.opened_by));
                c.jobless.hash_state(h);
                h.write_u8(c.calm);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `months` from February 1926 with the output per week and the profit and run given.
    fn run(
        months: usize,
        week: impl Fn(usize) -> i64,
        x: impl Fn(usize) -> (i64, bool),
    ) -> Vec<Slump> {
        let mut year = [Fixed::ZERO; 2];
        let mut s = Slump::default();
        let (mut y, mut mo) = (1926, 2u8);
        (0..months)
            .map(|i| {
                let date = Date::new(y, mo, 1);
                let n = weeks(date);
                year[0] += Fixed::from_int(week(i) * n);
                let (profit, run) = x(i);
                let x = Month {
                    year,
                    weeks: n,
                    profit: Fixed::from_int(profit),
                    trend: Some(Fixed::from_int(100)),
                    run,
                    jobless: Fixed::ZERO,
                };
                s.month(&x, date);
                // The year turns after the reading of January 1st.
                if mo == 1 {
                    year = [Fixed::ZERO, year[0]];
                }
                (y, mo) = if mo == 12 { (y + 1, 1) } else { (y, mo + 1) };
                s.clone()
            })
            .collect()
    }

    fn quiet(_: usize) -> (i64, bool) {
        (100, false)
    }

    #[test]
    fn a_month_of_five_weeks_is_no_boom() {
        let v = run(60, |_| 700, quiet);
        assert!(v.iter().all(|s| s.drop == 0 && s.open.is_none()));
        assert!(v[59].output.iter().all(|&o| o == Fixed::from_int(700)));
    }

    #[test]
    fn output_opens_it_alone_and_a_calm_year_closes_it_on_the_new_level() {
        // A tenth less for good: two months of three show 67 per mille.
        let v = run(60, |i| if i < 30 { 100 } else { 90 }, quiet);
        assert!(v[30].open.is_none() && v[31].open.is_some());
        assert_eq!(v[31].open.unwrap().opened_by, [true, false, false]);
        // The comparison with the good year ends with 43 (two low months of three: 34 per mille).
        let last = (0..60).rfind(|&i| v[i].lit[0]).unwrap();
        assert!(v[last + 11].open.is_some() && v[last + 12].open.is_none());
    }

    #[test]
    fn a_run_needs_the_profit() {
        let alone = run(40, |_| 100, |i| (100, i >= 20));
        assert!(alone.iter().all(|s| s.open.is_none()));
        let both = run(40, |_| 100, |i| (if i >= 20 { 75 } else { 100 }, i >= 20));
        assert!(both[21].open.is_none() && both[22].open.is_some());
        assert_eq!(both[22].open.unwrap().opened_by, [false, true, true]);
        let profit = run(40, |_| 100, |i| (if i >= 20 { 75 } else { 100 }, false));
        assert!(profit.iter().all(|s| s.open.is_none()));
    }

    #[test]
    fn weeks_are_the_mondays_since_the_last_reading() {
        // January 1925: Mondays 5, 12, 19, 26.
        assert_eq!(weeks(Date::new(1925, 2, 1)), 4);
        // June 1st 1925 is a Monday, counted in May's reading and not in June's.
        assert_eq!(weeks(Date::new(1925, 6, 1)), 5);
        assert_eq!(weeks(Date::new(1925, 7, 1)), 4);
        let year: i64 = (2..=12).map(|m| weeks(Date::new(1925, m, 1))).sum::<i64>()
            + weeks(Date::new(1926, 1, 1));
        assert_eq!(year, 52);
    }
}
