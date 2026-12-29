//! What the works ordered against a crisis (switch `crisis_works`, docs/confidence.pt-BR.md, "Obra
//! contra o desemprego") change in the measured world: from the month a country's first crisis opens,
//! two years with the order and two without it.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::gold::Regime;
use bf_sim::econ::money::crisis_room;
use bf_sim::econ::state::{Market, Project};
use bf_sim::game::{GameCommand, GameWorld, Rules, Session};
use laplace_schelling::{Date, Fixed};

const COUNTRIES: [&str; 6] = ["CHL", "BRA", "NLD", "USA", "GER", "GBR"];

/// Covers, per mille: the British legal cover, one and a half times its floor, and the one under
/// which lenders begin to leave (the floor and `risk_band`).
const MARKS: [i64; 3] = [300, 225, 187];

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
    /// The week the order was taken back (`least`), what was missing of its works by then and what
    /// was paid for them from then on.
    ended: Option<Date>,
    missing: Fixed,
    after: Fixed,
    /// The first weeks on gold with the cover under each of [`MARKS`].
    under: [Option<Date>; MARKS.len()],
    trace: Vec<String>,
    weeks: Vec<String>,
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

/// The output of last year, or that of this one where the country had none.
fn year_of(m: &Market) -> Fixed {
    let years = [m.gdp_last_year, m.gdp_running];
    (years.into_iter().find(|y| *y > Fixed::ZERO)).unwrap_or(Fixed::ONE)
}

/// `least`: the country on gold takes the order back, for good, once its cover is under this.
fn arm(
    w: &GameWorld,
    d: &GameData,
    rules: &Rules,
    from: Date,
    tag: &str,
    (order, least): (u16, Option<Fixed>),
) -> Arm {
    let ci = (w.countries.iter().position(|(_, c)| c.tag == tag)).expect("tag");
    let cg = usize::from(d.catalogue.construction.expect("the building trade"));
    let gdp = year_of(&w.econ.markets[ci]);
    let mut s = Session::new(w.clone(), 1925, from, 2, Some(rules.clone()));
    let ask = |works| GameCommand::SetCrisisResponse {
        tag: tag.into(),
        works,
        hold_taxes: false,
    };
    if order > 0 {
        s.submit(ask(order));
    }
    let mut a = Arm {
        jobless: Vec::new(),
        debt: Fixed::ZERO,
        begun: Fixed::ZERO,
        paid: Fixed::ZERO,
        room: Fixed::ZERO,
        cover: Fixed::from_int(9),
        off_gold: None,
        ended: None,
        missing: Fixed::ZERO,
        after: Fixed::ZERO,
        under: [None; MARKS.len()],
        trace: Vec::new(),
        weeks: Vec::new(),
    };
    let mut old = w.econ.markets[ci].queue.clone();
    let (mut month, start) = (from.month, from.to_days());
    for week in 1..=104 {
        let day = Date::from_days(start + week * 7);
        s.sim.run_until(day);
        let g = &s.world().gold.countries[ci];
        let on = g.regime == Regime::Gold;
        for (at, mark) in a.under.iter_mut().zip(MARKS) {
            if on && at.is_none() && g.cover < Fixed::from_ratio(mark, 1000) {
                *at = Some(day);
            }
        }
        if on && a.ended.is_none() && least.is_some_and(|l| g.cover < l) {
            a.ended = Some(day);
            let price = s.world().econ.markets[ci].price[cg];
            let works = s.world().crisis_orders.account(ci);
            let left = works.map_or(Fixed::ZERO, |a| a.works.iter().map(|w| w.left).sum());
            a.missing = left * price * 100 / gdp;
            s.submit(ask(0));
        }
        let w = s.world();
        let m = &w.econ.markets[ci];
        if week <= 52 {
            a.begun += new_works(&old, &m.queue) * m.price[cg] * 100 / gdp;
            a.paid += m.budget.works * 100 / gdp;
        }
        old.clone_from(&m.queue);
        let (g, l) = (&w.gold.countries[ci], &w.payments.markets[ci].week);
        let issued = m.money.debt_bank + m.money.credit + g.base_other;
        a.weeks.push(format!(
            "{}-{:02}-{:02};{:?};{};{};{};{};{};{};{};{}",
            day.year,
            day.month,
            day.day,
            g.regime,
            g.cover,
            issued * 100 / gdp,
            m.money.bond_rate,
            l.goods() + l.services(),
            l.income(),
            l.capital_long(),
            l.capital_short(),
            l.bonds_sold - l.bonds_bought,
        ));
        if day.month == month {
            continue;
        }
        month = day.month;
        let standing = w.crisis_orders.of(ci).works;
        if a.jobless.len() < 12 && standing > 0 {
            a.room += crisis_room(m, standing) * 100 / gdp;
        }
        a.jobless.push(w.slump.countries[ci].jobless * 100);
        a.debt = m.money.total_debt() * 100 / year_of(m);
        let g = &w.gold.countries[ci];
        if g.regime == Regime::Gold {
            a.cover = a.cover.min(g.cover);
        } else if a.off_gold.is_none() {
            a.off_gold = Some(day);
        }
        let account = w.crisis_orders.account(ci);
        // Paid on the 8th of the month before, after the order was over by then.
        if a.ended.is_some_and(|e| e.to_days() + 24 < day.to_days())
            && let Some(paid) = account.and_then(|a| a.paid.last())
        {
            a.after += *paid * 100 / gdp;
        }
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

/// The first crisis of each of `tags`, by order, one line each; with `gold`, that of every other
/// country on gold when it opens too.
fn report(d: &GameData, push: i64, tags: &[&str], gold: bool, arms: &[(u16, Option<Fixed>)]) {
    let rules = d.rules();
    let mut w = d.new_world();
    for m in &mut w.econ.markets {
        m.pool = m.pool.mul_ratio(1000 + push, 1000);
    }
    let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(rules.clone()));
    let mut left: Vec<String> = (s.world().countries.iter())
        .map(|(_, c)| c.tag.clone())
        .filter(|t| gold || tags.contains(&t.as_str()))
        .collect();
    let from: Option<i32> = std::env::var("BF_FROM_YEAR")
        .ok()
        .map(|y| y.parse().expect("a year"));
    for i in 0..72 {
        let day = Date::new(1925 + i / 12, (i % 12 + 1) as u8, 2);
        s.sim.run_until(day);
        let w = s.world();
        left.retain(|tag| {
            let ci = (w.countries.iter().position(|(_, c)| c.tag == *tag)).expect("tag");
            if w.slump.countries.len() <= ci {
                return false;
            }
            if !w.slump.open(ci) {
                return true;
            }
            // The crises before `BF_FROM_YEAR` were measured by another run.
            if from.is_some_and(|y| day.year < y) {
                return false;
            }
            let m = &w.econ.markets[ci];
            println!("PIB;{tag};{};{}", m.gdp_last_year, m.gdp_running);
            let g = &w.gold.countries[ci];
            let legal = rules.gold.as_ref().map(|r| r.legal_cover[ci]);
            println!(
                "ABRE;{push};{tag};{day:?};{};{legal:?};{:?};{}",
                g.cover, g.regime, g.weeks_short
            );
            if !tags.contains(&tag.as_str()) && g.regime != Regime::Gold {
                return false;
            }
            for &(order, least) in arms {
                let a = arm(w, d, &rules, day, tag, (order, least));
                println!(
                    "LINHA;{push};{tag};{day:?};{order};{};{};{};{};{};{};{};{:?};{:?};{};{};{:?};{least:?}",
                    a.begun,
                    a.paid,
                    a.room,
                    a.jobless.iter().max().unwrap(),
                    mean(&a.jobless[..12]),
                    a.debt,
                    a.cover,
                    a.off_gold,
                    a.ended,
                    a.missing,
                    a.after,
                    a.under,
                );
                for t in a.weeks {
                    println!("SEM;{push};{tag};{order};{least:?};{t}");
                }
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

fn load() -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rd1 = GameData::profile(&root.join("data"), "rd1").expect("rd1");
    let rules = format!("{rd1},economic_crisis,crisis_works");
    let d = GameData::load_with(&root, &rules).unwrap_or_else(|e| panic!("{e}"));
    println!(
        "LINHA;empurrão;país;abre;ordem;começada;paga;verba após o freio;desemprego no fundo;médio 12 m;dívida/PIB;cobertura mínima;saiu do ouro;ordem retirada;falta da obra;paga depois;abaixo de 300, 225 e 187 por mil;linha"
    );
    d
}

/// `bf-cargo test --release -p bf-sim --test crisis_works_measure -- --ignored --nocapture`, in the slot.
#[test]
#[ignore = "long: six years and two more by country and order, run in the slot"]
fn two_years_with_the_order_and_without_it() {
    let d = load();
    let arms = [0, 10, 20].map(|o| (o, None));
    report(&d, 0, &COUNTRIES, false, &arms);
    for push in [4, -4] {
        report(&d, push, &["GBR"], false, &arms);
    }
}

/// Whether a country that sees its gold go and takes the order back keeps the standard, by the cover
/// at which it does, from the legal one to the one under which lenders begin to leave.
#[test]
#[ignore = "long: run in the slot"]
fn the_order_taken_back_as_the_gold_goes() {
    let d = load();
    let mut arms = vec![(0, None)];
    for order in [10, 20] {
        arms.push((order, None));
        for cover in [300, 250, 225, 210, 200, 187] {
            arms.push((order, Some(Fixed::from_ratio(cover, 1000))));
        }
    }
    for push in [0, 4, -4] {
        report(&d, push, &["GBR"], false, &arms);
    }
}

/// The order that begins nothing under the legal cover: Great Britain by push and order, then every
/// country on gold when its crisis opens, and the four judged.
#[test]
#[ignore = "long: run in the slot"]
fn the_order_held_back_under_the_legal_cover() {
    let d = load();
    for push in [0, 4, -4] {
        report(&d, push, &["GBR"], false, &[0, 10, 20].map(|o| (o, None)));
    }
    let judged = &COUNTRIES[..4];
    report(&d, 0, judged, true, &[0, 20].map(|o| (o, None)));
}
