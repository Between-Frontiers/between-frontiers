//! What the works ordered against a crisis (switch `crisis_works`, docs/confidence.pt-BR.md, "Obra
//! contra o desemprego") change in the measured world: from the month a country's first crisis opens,
//! two years with the order and two without it.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::money::crisis_room;
use bf_sim::econ::state::Project;
use bf_sim::game::{GameCommand, GameWorld, Rules, Session};
use laplace_schelling::{Date, Fixed};

const COUNTRIES: [&str; 6] = ["CHL", "BRA", "NLD", "USA", "GER", "GBR"];

/// Two years of one country. Money as a share of the output it had when its crisis opened.
struct Arm {
    /// On the 1st of each month.
    jobless: Vec<Fixed>,
    debt: Fixed,
    /// Public works begun and paid in the first twelve months, and what the lenders let the order
    /// begin in the months it stood.
    begun: Fixed,
    paid: Fixed,
    room: Fixed,
    /// The least cover of the money by gold, and the first month off the standard.
    cover: Fixed,
    off_gold: Option<Date>,
    trace: Vec<String>,
}

/// New public works: the old ones keep their order in the queue, less those finished.
fn new_works(old: &[Project], new: &[Project]) -> Fixed {
    let mut at = 0;
    let mut sum = Fixed::ZERO;
    for p in new.iter().filter(|p| p.public) {
        let same = old[at..].iter().position(|o| {
            o.public
                && (o.region, o.kind, o.method, o.points) == (p.region, p.kind, p.method, p.points)
                && o.left >= p.left
        });
        match same {
            Some(i) => at += i + 1,
            None => sum += p.points,
        }
    }
    sum
}

fn arm(w: &GameWorld, d: &GameData, rules: &Rules, from: Date, tag: &str, order: u16) -> Arm {
    let ci = (w.countries.iter().position(|(_, c)| c.tag == tag)).expect("tag");
    let cg = usize::from(d.catalogue.construction.expect("the building trade"));
    let gdp = w.econ.markets[ci].gdp_last_year;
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
        debt: Fixed::ZERO,
        begun: Fixed::ZERO,
        paid: Fixed::ZERO,
        room: Fixed::ZERO,
        cover: Fixed::from_int(9),
        off_gold: None,
        trace: Vec::new(),
    };
    let mut old = w.econ.markets[ci].queue.clone();
    let (mut month, start) = (from.month, from.to_days());
    for week in 1..=104 {
        let day = Date::from_days(start + week * 7);
        s.sim.run_until(day);
        let w = s.world();
        let m = &w.econ.markets[ci];
        if week <= 52 {
            a.begun += new_works(&old, &m.queue) * m.price[cg] * 100 / gdp;
            a.paid += m.budget.works * 100 / gdp;
        }
        old.clone_from(&m.queue);
        if day.month == month {
            continue;
        }
        month = day.month;
        let standing = w.crisis_orders.of(ci).works;
        if a.jobless.len() < 12 && standing > 0 {
            a.room += crisis_room(m, standing) * 100 / gdp;
        }
        a.jobless.push(w.slump.countries[ci].jobless * 100);
        a.debt = m.money.total_debt() * 100 / m.gdp_last_year;
        let g = &w.gold.countries[ci];
        if g.regime == bf_sim::econ::gold::Regime::Gold {
            a.cover = a.cover.min(g.cover);
        } else if a.off_gold.is_none() {
            a.off_gold = Some(day);
        }
        let account = w.crisis_orders.account(ci);
        a.trace.push(format!(
            "{}-{:02};{};{};{:?};{};{};{:?}",
            day.year,
            day.month,
            w.slump.countries[ci].jobless,
            m.money.bond_rate,
            g.regime,
            g.cover,
            account.map_or(Fixed::ZERO, |a| a.room) * 100 / gdp,
            account.map(|a| a.held),
        ));
    }
    a
}

fn mean(v: &[Fixed]) -> Fixed {
    v.iter().sum::<Fixed>() / v.len() as i64
}

/// The country's first crisis, by order, one line each.
fn report(d: &GameData, push: i64, tags: &[&str]) {
    let rules = d.rules();
    let mut w = d.new_world();
    for m in &mut w.econ.markets {
        m.pool = m.pool.mul_ratio(1000 + push, 1000);
    }
    let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(rules.clone()));
    let mut left = tags.to_vec();
    for i in 0..72 {
        let day = Date::new(1925 + i / 12, (i % 12 + 1) as u8, 2);
        s.sim.run_until(day);
        let w = s.world();
        left.retain(|tag| {
            let ci = (w.countries.iter().position(|(_, c)| c.tag == *tag)).expect("tag");
            if !w.slump.open(ci) {
                return true;
            }
            for order in [0, 10, 20] {
                let a = arm(w, d, &rules, day, tag, order);
                println!(
                    "LINHA;{push};{tag};{day:?};{order};{};{};{};{};{};{};{};{:?}",
                    a.begun,
                    a.paid,
                    a.room,
                    a.jobless.iter().max().unwrap(),
                    mean(&a.jobless[..12]),
                    a.debt,
                    a.cover,
                    a.off_gold,
                );
                for t in a.trace {
                    println!("MES;{push};{tag};{order};{t}");
                }
            }
            false
        });
        if left.is_empty() {
            return;
        }
    }
    println!("sem crise até 1930: {left:?}");
}

/// `bf-cargo test --release -p bf-sim --test crisis_works_measure -- --ignored --nocapture`, in the slot.
#[test]
#[ignore = "long: six years and two more by country and order, run in the slot"]
fn two_years_with_the_order_and_without_it() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rd1 = GameData::profile(&root.join("data"), "rd1").expect("rd1");
    let rules = format!("{rd1},economic_crisis,crisis_works");
    let d = GameData::load_with(&root, &rules).unwrap_or_else(|e| panic!("{e}"));
    println!(
        "LINHA;empurrão;país;abre;ordem;começada;paga;verba após o freio;desemprego no fundo;médio 12 m;dívida/PIB;cobertura mínima;saiu do ouro"
    );
    report(&d, 0, &COUNTRIES);
    for push in [4, -4] {
        report(&d, push, &["GBR"]);
    }
}
