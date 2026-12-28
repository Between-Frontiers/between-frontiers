//! What the works ordered against a crisis (switch `crisis_works`, docs/confidence.pt-BR.md, "Obra
//! contra o desemprego") change in the measured world: from the month a country's first crisis opens,
//! two years with the order and two without it.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Rules, Session};
use laplace_schelling::{Date, Fixed};

const COUNTRIES: [&str; 8] = ["USA", "GBR", "GER", "FRA", "NLD", "BRA", "CHL", "ARG"];

/// One arm: who has no job and the debt on the 1st of each month, and the public works paid by week.
struct Arm {
    jobless: Vec<Fixed>,
    debt: Vec<Fixed>,
    works: Vec<Fixed>,
    /// What else may explain it, on the 1st of each month.
    trace: Vec<String>,
    /// Months the crisis stayed open.
    open: usize,
}

fn arm(w: &GameWorld, rules: &Rules, from: Date, ci: usize, tag: &str, order: u16) -> Arm {
    let mut s = Session::new(w.clone(), 1925, from, 2, Some(rules.clone()));
    if order > 0 {
        s.submit(GameCommand::SetCrisisResponse {
            tag: tag.into(),
            works: order,
            hold_taxes: false,
        });
    }
    let mut a = Arm {
        jobless: Vec::new(),
        debt: Vec::new(),
        works: Vec::new(),
        trace: Vec::new(),
        open: 0,
    };
    let (mut month, start) = (from.month, from.to_days());
    for week in 1..=104 {
        let day = Date::from_days(start + week * 7);
        s.sim.run_until(day);
        let w = s.world();
        a.works.push(w.econ.markets[ci].budget.works);
        if day.month != month {
            month = day.month;
            a.jobless.push(w.slump.countries[ci].jobless);
            a.debt.push(w.econ.markets[ci].money.total_debt());
            let (m, g) = (&w.econ.markets[ci], &w.gold.countries[ci]);
            let c = &w.confidence.markets[ci];
            a.trace.push(format!(
                "{}-{:02};{};{};{};{:?};{};{};{};{};{};{};{};{};{}",
                day.year,
                day.month,
                w.slump.countries[ci].jobless,
                m.money.policy_rate,
                m.money.bond_rate,
                g.regime,
                g.cover,
                g.weeks_short,
                c.run,
                c.investor,
                c.bank,
                c.household,
                m.money.price_level,
                m.budget.works,
                w.slump.open(ci),
            ));
            a.open += usize::from(w.slump.open(ci));
        }
    }
    a
}

/// `bf-cargo test --release -p bf-sim --test crisis_works_measure -- --ignored --nocapture`, in the slot.
#[test]
#[ignore = "long: six years and two more by country and arm, run in the slot"]
fn two_years_with_the_order_and_without_it() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rd1 = GameData::profile(&root.join("data"), "rd1").expect("rd1");
    let rules = format!("{rd1},economic_crisis,crisis_works");
    let d = GameData::load_with(&root, &rules).unwrap_or_else(|e| panic!("{e}"));
    let rules = d.rules();
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(rules.clone()));
    let mut left = COUNTRIES.to_vec();
    println!(
        "país;abre;aberta com;aberta sem;desemprego no fundo com;sem;dívida/PIB no fim com;sem;gasto a mais em 12 meses, % do PIB"
    );
    for i in 0..72 {
        let day = Date::new(1925 + i / 12, (i % 12 + 1) as u8, 2);
        s.sim.run_until(day);
        let w = s.world();
        left.retain(|tag| {
            let ci = (w.countries.iter().position(|(_, c)| c.tag == *tag)).expect("tag");
            if !w.slump.open(ci) {
                return true;
            }
            let gdp = w.econ.markets[ci].gdp_last_year;
            let with = arm(w, &rules, day, ci, tag, 20);
            let without = arm(w, &rules, day, ci, tag, 0);
            let worst = |a: &Arm| a.jobless.iter().copied().max().unwrap_or_default();
            let owed = |a: &Arm| a.debt.last().copied().unwrap_or_default() / gdp;
            let year = |a: &Arm| a.works[..52].iter().copied().sum::<Fixed>();
            println!(
                "{tag};{day:?};{};{};{};{};{};{};{}",
                with.open,
                without.open,
                worst(&with),
                worst(&without),
                owed(&with),
                owed(&without),
                (year(&with) - year(&without)) * 100 / gdp,
            );
            println!("  {tag} desemprego com {:?}", with.jobless);
            println!("  {tag} desemprego sem {:?}", without.jobless);
            // Smaller orders: an effect grows with the order, an accident does not.
            println!(
                "{tag} doses;ordem, por mil;mês;desemprego;juro;juro do título;regime;cobertura;semanas curtas;corrida;investidor;banco;família;preços;obra na semana;aberta"
            );
            for order in [0, 1, 5, 10, 20] {
                for t in arm(w, &rules, day, ci, tag, order).trace {
                    println!("{tag} doses;{order};{t}");
                }
            }
            false
        });
    }
    println!("sem crise até 1930: {left:?}");
}
