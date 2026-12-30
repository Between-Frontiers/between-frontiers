//! `--debt-probe SAVE [TAG]`: the public debt of one country in a saved campaign, and which
//! rule of default is armed. Reads the file and writes nothing. `BF_PROBE_YEARS=N` goes on N
//! years in memory, with nobody giving orders, and prints a line for every default.
//! Reads the save twice, with `Switches::default_needs_debt` off and on: the two runs are the
//! same campaign and differ only in that rule.

use bf_sim::data::GameData;
use bf_sim::econ::money::percent_of;
use bf_sim::game::{GameWorld, Session, Switches};
use laplace_schelling::Fixed;

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

struct Reading {
    revenue: Fixed,
    /// Service in foreign currency over the revenue, %: the limit is 30.
    foreign: Fixed,
    /// The treasury in weeks of revenue: the limit is −13, with debt abroad.
    weeks: Fixed,
    /// Interest over the revenue, %: the limit is 50.
    interest: Fixed,
    owes_abroad: bool,
    /// Everything owed abroad over a year's revenue, %: the least a treasury in arrears defaults
    /// on is 10 with `default_needs_debt`.
    owed: Fixed,
    treaty: Fixed,
    treaty_service: Fixed,
}

/// The same accounts as `money::settle_week`.
fn read(w: &GameWorld, mi: usize, year: i32) -> Reading {
    let m = &w.econ.markets[mi];
    let base = Fixed::from_int(100);
    let ex = m.money.real_exchange();
    let k = u16::try_from(mi).unwrap_or(u16::MAX);
    let treaty = w.econ.ledger.owed_by(k).mul_div(ex, base);
    let treaty_service = w.econ.ledger.yearly_service(k, year).mul_div(ex, base);
    let revenue = m.budget.revenue_avg * 52;
    let service = m
        .money
        .debt_fx_local()
        .mul_div(m.money.cost_fx + Fixed::from_int(10), base)
        + treaty_service;
    let over = |x: Fixed| {
        if revenue > Fixed::ZERO {
            percent_of(x, revenue)
        } else {
            Fixed::ZERO
        }
    };
    Reading {
        revenue,
        foreign: over(service),
        weeks: if m.budget.revenue_avg > Fixed::ZERO {
            m.treasury / m.budget.revenue_avg
        } else {
            Fixed::ZERO
        },
        interest: over(m.budget.interest * 52 + treaty_service),
        owes_abroad: m.money.debt_fx > Fixed::ZERO
            || m.money.debt_abroad > Fixed::ZERO
            || treaty > Fixed::ZERO,
        owed: over(m.money.debt_fx_local() + m.money.debt_abroad + treaty),
        treaty,
        treaty_service,
    }
}

fn armed(r: &Reading, needs_debt: bool) -> String {
    let worth = !needs_debt || r.owed >= Fixed::from_int(10);
    let mut out = Vec::new();
    if r.interest > Fixed::from_int(50) {
        out.push("(c) interest over half the revenue");
    }
    if r.foreign > Fixed::from_int(30) {
        out.push("(a) foreign service over 30 % of the revenue");
    }
    if r.weeks < Fixed::from_int(-13) && r.owes_abroad && worth {
        out.push("(b) arrears of a quarter");
    }
    if out.is_empty() {
        "none".into()
    } else {
        out.join(" + ")
    }
}

pub fn main(path: &str, tag: &str) -> Result<(), String> {
    let data = GameData::load(&crate::data_root::root())?;
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    for needs_debt in [false, true] {
        println!("=== default_needs_debt {needs_debt} ===");
        probe(&data, &bytes, tag, needs_debt)?;
    }
    Ok(())
}

fn probe(data: &GameData, bytes: &[u8], tag: &str, needs_debt: bool) -> Result<(), String> {
    let switches = Switches {
        default_needs_debt: needs_debt,
        ..data.switches
    };
    let rules = data.rules_with(switches);
    let mut s = Session::load(bytes, 0, Some(rules)).map_err(|e| e.to_string())?;
    let mi = (s.world().countries.iter())
        .position(|c| c.1.tag == tag)
        .ok_or_else(|| format!("no country {tag}"))?;
    let date = s.clock().date;
    let w = s.world();
    let m = &w.econ.markets[mi];
    let money = &m.money;
    let r = read(w, mi, date.year);
    let gdp = |x: Fixed| f(percent_of(x, m.gdp_last_year));
    println!("country                 {tag}");
    println!("date                    {date:?}");
    println!("armed today             {}", armed(&r, needs_debt));
    println!("defaults so far         {}", money.defaults);
    println!("history                 {:.3}", f(money.default_history));
    println!("excluded until          {}", money.excluded_until);
    println!("GDP last year           {:.0}", f(m.gdp_last_year));
    println!("revenue a year, % GDP   {:.2}", gdp(r.revenue));
    println!("treasury, weeks of rev. {:.2}", f(r.weeks));
    println!("reserve asked, weeks    {}", m.levers.reserve_weeks());
    println!("surplus goes to         {:?}", m.levers.surplus());
    println!("debt at home, % GDP     {:.2}", gdp(money.debt_home));
    println!("debt at the bank        {:.2}", gdp(money.debt_bank));
    println!("debt abroad, own cur.   {:.2}", gdp(money.debt_abroad));
    println!("debt in foreign cur.    {:.2}", gdp(money.debt_fx_local()));
    println!("debt to governments     {:.2}", gdp(r.treaty));
    println!("their service a year    {:.2}", gdp(r.treaty_service));
    println!("new bond, own cur., %   {:.2}", f(money.bond_rate));
    println!("new bond, foreign, %    {:.2}", f(money.fx_rate));
    println!("cost of the old, own    {:.2}", f(money.cost_local));
    println!("cost of the old, for.   {:.2}", f(money.cost_fx));
    println!("policy rate             {:.2}", f(money.policy_rate));
    println!(
        "inflation, last year    {:.2}",
        f(money.inflation_last_year)
    );
    println!("inflation now           {:.2}", f(money.inflation));
    println!("(a) foreign service, %  {:.1} of 30", f(r.foreign));
    println!("(b) treasury, weeks     {:.1} of -13", f(r.weeks));
    println!("    owed abroad, % rev. {:.1} of 10", f(r.owed));
    println!("(c) interest, % revenue {:.1} of 50", f(r.interest));
    println!("central bank lent, % rev {:.1}", {
        if m.budget.revenue_avg > Fixed::ZERO {
            f(percent_of(m.budget.issued, m.budget.revenue_avg))
        } else {
            0.0
        }
    });
    println!(
        "central bank            {:?}, subordinate {}",
        money.bank,
        money.subordinate(date.year)
    );
    println!(
        "money beyond the rule   {:.2} % GDP a year",
        f(money.monetized)
    );
    println!("real exchange           {:.1}", f(money.real_exchange()));
    println!(
        "exchange regime         {:?}",
        w.gold.countries.get(mi).map(|g| g.regime)
    );
    if let Some(net) = w.reserves.net().get(mi) {
        println!("reserves, net, % GDP    {:.2}", gdp(*net));
        println!("owed past the reserves  {:.2}", gdp(w.reserves.owed(mi)));
    }

    accounts(w, mi, data.catalogue.construction);

    let years: i32 = std::env::var("BF_PROBE_YEARS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let end = date.year + years;
    let mut before = (read(s.world(), mi, date.year), money_count(&s, mi));
    let mut quarter = Quarter::open(s.world(), mi);
    while years > 0 && s.clock().date.year < end {
        let month = s.clock().date.month;
        s.sim.step();
        let now = s.clock().date;
        quarter.add(s.world(), mi);
        if now.month != month && (now.month - 1) % 3 == 0 {
            quarter.print(s.world(), mi, &format!("{now:?}"));
            quarter = Quarter::open(s.world(), mi);
        }
        let count = money_count(&s, mi);
        if count != before.1 {
            println!(
                "default {count} on {now:?}: {}; foreign {:.1} %, treasury {:.1} weeks, interest {:.1} %",
                armed(&before.0, needs_debt),
                f(before.0.foreign),
                f(before.0.weeks),
                f(before.0.interest),
            );
        }
        before = (read(s.world(), mi, now.year), count);
    }
    Ok(())
}

/// Last week's accounts over the smoothed revenue, and what the public works in the queue still
/// ask of the treasury: this shows which line keeps the cash falling once the pay is cut.
fn accounts(w: &GameWorld, mi: usize, building: Option<u16>) {
    let m = &w.econ.markets[mi];
    let b = &m.budget;
    let over = |x: Fixed| {
        if b.revenue_avg > Fixed::ZERO {
            f(percent_of(x, b.revenue_avg))
        } else {
            0.0
        }
    };
    println!("last week, % of the smoothed revenue:");
    println!("  revenue               {:.1}", over(b.revenue));
    println!("  payroll               {:.1}", over(b.payroll));
    println!("  goods and army        {:.1}", over(b.goods));
    println!("  public services       {:.1}", over(b.services));
    println!("  public works          {:.1}", over(b.works));
    println!("  interest              {:.1}", over(b.interest));
    println!(
        "  pay met, per mille    {}",
        bf_sim::econ::public::pay_share(m).raw()
    );
    let price = building.map_or(Fixed::ZERO, |g| m.price[usize::from(g)]);
    let (mut works, mut left) = (0, Fixed::ZERO);
    for p in m.queue.iter().filter(|p| p.public) {
        works += 1;
        left += p.left;
    }
    println!(
        "public works queued     {works}, {:.1} weeks of revenue to pay",
        over(left * price) / 100.0
    );
    println!("issue split             {:?}", m.levers.issuance_shares());
    println!("purchases, per mille    {:?}", m.levers.purchases);
    println!("private fund            {:.2} weeks", over(m.pool) / 100.0);
}

fn lines(b: &bf_sim::econ::state::Budget) -> [Fixed; 6] {
    [
        b.revenue, b.payroll, b.goods, b.services, b.works, b.interest,
    ]
}

/// A quarter's accounts, week by week. `other` is the change in cash that no line explains: the
/// bonds sold come in there, and so do the payments that are in no line of the budget.
struct Quarter {
    cash: Fixed,
    last: [Fixed; 6],
    /// Revenue, payroll, goods and army, public services, public works, interest.
    sum: [Fixed; 6],
}

impl Quarter {
    fn open(w: &GameWorld, mi: usize) -> Self {
        let m = &w.econ.markets[mi];
        Self {
            cash: m.treasury,
            last: lines(&m.budget),
            sum: [Fixed::ZERO; 6],
        }
    }

    fn add(&mut self, w: &GameWorld, mi: usize) {
        let week = lines(&w.econ.markets[mi].budget);
        // A day without the economy's week leaves the accounts as they were.
        if week == self.last {
            return;
        }
        for (s, x) in self.sum.iter_mut().zip(week) {
            *s += x;
        }
        self.last = week;
    }

    fn print(&self, w: &GameWorld, mi: usize, when: &str) {
        let m = &w.econ.markets[mi];
        let weeks = |x: Fixed| {
            if m.budget.revenue_avg > Fixed::ZERO {
                f(x / m.budget.revenue_avg)
            } else {
                0.0
            }
        };
        let [revenue, payroll, goods, services, works, interest] = self.sum;
        let change = m.treasury - self.cash;
        let other = change - (revenue - payroll - goods - services - works - interest);
        println!(
            "quarter to {when}, weeks of revenue: cash {:.1} ({:+.1}); revenue {:.1}, payroll {:.1}, goods and army {:.1}, services {:.1}, works {:.1}, interest {:.1}, other {:+.1}",
            weeks(m.treasury),
            weeks(change),
            weeks(revenue),
            weeks(payroll),
            weeks(goods),
            weeks(services),
            weeks(works),
            weeks(interest),
            weeks(other),
        );
    }
}

fn money_count(s: &Session, mi: usize) -> u16 {
    s.world().econ.markets[mi].money.defaults
}

#[cfg(test)]
mod tests {
    use super::*;
    use laplace_schelling::Date;

    /// A campaign saved, read by the probe and left as it was; a foreign debt far past the
    /// revenue arms the first rule.
    #[test]
    fn reads_a_save_and_leaves_it() {
        let data = bf_sim::data::GameData::load(&crate::data_root::root()).unwrap();
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
        s.sim.run_until(Date::new(1925, 2, 1));
        let bytes = s.save("probe", "probe").unwrap();
        let path = std::env::temp_dir().join(format!("bf-debt-probe-{}.save", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let done = main(path.to_str().unwrap(), "BRA");
        let after = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        done.unwrap();
        assert!(after == bytes, "the probe changed the save");
        assert!(main("/nowhere", "BRA").is_err());

        let mut w = s.world().clone();
        let mi = w.countries.iter().position(|c| c.1.tag == "BRA").unwrap();
        let r = read(&w, mi, 1925);
        assert!(r.revenue > Fixed::ZERO);
        let m = &mut w.econ.markets[mi];
        m.treasury = -r.revenue;
        m.money.debt_abroad = r.revenue.mul_ratio(1, 20);
        m.money.debt_fx = Fixed::ZERO;
        w.econ.ledger = Default::default();
        let small = read(&w, mi, 1925);
        assert!(armed(&small, false).contains("(b)"));
        assert!(!armed(&small, true).contains("(b)"));
        w.econ.markets[mi].money.debt_fx = r.revenue * 3;
        assert!(armed(&read(&w, mi, 1925), true).contains("(a)"));
    }
}
