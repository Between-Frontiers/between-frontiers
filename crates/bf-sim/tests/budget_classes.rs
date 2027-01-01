//! A short replay check and the opt-in paired measurements for the spending rule.
use bf_sim::{
    data::GameData,
    econ::public,
    game::{GameCommand, Session},
};
use laplace_schelling::{Date, Fixed, Weekday};
use std::io::{BufWriter, Write};
use std::path::Path;

fn play(on: bool) -> GameData {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let profile = GameData::profile(&root.join("data"), "play").unwrap();
    let rules = profile
        .split(',')
        .filter(|&name| name != "budget_classes")
        .chain(on.then_some("budget_classes"))
        .collect::<Vec<_>>()
        .join(",");
    let data = GameData::load_with(&root, &rules).unwrap();
    assert_eq!(
        data.switches.budget_classes, on,
        "unset BF_PROFILE and BF_RULES"
    );
    data
}

#[test]
fn a_weekly_appropriation_survives_a_reload_on_another_thread_count() {
    let data = play(true);
    let mut s = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        1,
        Some(data.rules()),
    );
    s.submit(GameCommand::SetStatePurchases {
        tag: "BRA".into(),
        goods: Some(1500),
        military: None,
    });
    s.sim.run_until(Date::new(1925, 1, 20));
    let w = s.world();
    assert_eq!(w.econ.markets.len(), w.budget_classes.countries.len());
    for (a, m) in w.budget_classes.countries.iter().zip(&w.econ.markets) {
        assert_eq!(a.pay, public::pay_share(m));
        if a.pay < Fixed::ONE {
            assert_eq!(a.discretionary + a.starts + m.budget.works, Fixed::ZERO);
        }
    }
    let bytes = s.save("test", "budget").unwrap();
    let mut loaded = Session::load(&bytes, 2, Some(data.rules())).unwrap();
    for (i, a) in w.budget_classes.countries.iter().enumerate() {
        let view =
            bf_sim::econ::levers::purchases_view(&loaded.world().econ.markets[i], &data.catalogue)
                .with_budget(&loaded.world().budget_classes.countries[i]);
        let detail = view.classes.unwrap();
        assert_eq!(detail.wanted, a.purchase_wanted);
        assert_eq!(detail.funded, a.purchase_funded);
        assert!(detail.funded <= detail.wanted);
        assert_eq!(
            view.goods.week_effect,
            view.goods
                .fixed
                .map(|_| (a.purchase_rule - a.purchase_funded).raw() as f64 / 1000.0)
        );
    }
    let off = Session::load(&bytes, 1, Some(play(false).rules())).unwrap();
    assert!(off.world().budget_classes.countries.is_empty());
    assert!(
        off.world()
            .econ
            .markets
            .iter()
            .all(|m| m.budget.class_pay.is_none())
    );
    for session in [&mut s, &mut loaded] {
        session.sim.run_until(Date::new(1925, 2, 12));
    }
    assert_eq!(s.state_hash(), loaded.state_hash());
    let mut replay = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    replay.sim.replay(&s.history());
    replay.sim.run_until(s.clock().date);
    assert_eq!(s.state_hash(), replay.state_hash());
}

#[test]
fn missing_forecast_keeps_the_previous_budget_and_hash() {
    let data = play(false);
    let mut s = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        1,
        Some(data.rules()),
    );
    s.sim.run_until(Date::new(1925, 1, 8));
    assert!(s.world().budget_classes.countries.is_empty());
    let snapshot = bf_sim::save_format::encode_world(s.world(), None).unwrap();
    let before = bf_sim::save_format::decode_world(&snapshot).unwrap();
    assert_eq!(laplace_schelling::hash::hash_of(&before), s.state_hash());
    let (old, _) =
        bf_sim::save_format::migrate(128, include_bytes!("schema/world-v128.postcard")).unwrap();
    assert!(old.budget_classes.countries.is_empty());
    assert!(
        old.econ
            .markets
            .iter()
            .all(|m| m.budget.class_pay.is_none())
    );
}

#[test]
fn d3_cannot_preempt_the_works_budget_through_the_military_ceiling() {
    let data = play(true);
    let mut m = bf_sim::econ::Market::empty(0);
    m.budget.revenue_avg = Fixed::from_int(100);
    m.levers.military = Some(400);
    for classes in [false, true] {
        m.budget.class_pay = classes.then_some(Fixed::ONE);
        m.levers.purchases = None;
        let rule = public::military_room(&m, &data.catalogue);
        assert!(rule.is_positive());
        m.levers.purchases = Some(1500);
        assert_eq!(
            public::military_room(&m, &data.catalogue),
            if classes { rule } else { rule.mul_ratio(3, 2) }
        );
        m.levers.purchases = Some(500);
        assert_eq!(public::military_room(&m, &data.catalogue), rule / 2);
    }
}

/// Per-country weekly panel. Money is in thousandths. GDP is the year's running sum,
/// so the final Monday supplies the annual observation. No save is overwritten.
#[test]
#[ignore = "long paired campaigns, scheduled separately"]
fn measure_budget_classes() {
    use std::env::var;
    let on = var("BF_CLASSES").as_deref() != Ok("0");
    let data = play(on);
    let mut s = if let Ok(path) = var("BF_SAVE") {
        Session::load(&std::fs::read(path).unwrap(), 1, Some(data.rules())).unwrap()
    } else {
        let mut w = data.new_world();
        let k = var("BF_PERTURB").map_or(0, |s| s.parse::<i64>().unwrap());
        let n = var("BF_PERTURB_PERMILLE").map_or(0, |s| s.parse::<i64>().unwrap());
        for m in &mut w.econ.markets {
            m.pool += Fixed::from_int(k);
            m.pool = m.pool.mul_ratio(1000 + n, 1000);
        }
        Session::new(w, 1925, Date::new(1925, 1, 1), 1, Some(data.rules()))
    };
    if let Ok(tag) = var("BF_PLAYER") {
        s.submit(GameCommand::ChoosePlayer { tag: tag.clone() });
        let cap = var("BF_CAP").unwrap().parse::<u16>().unwrap();
        s.submit(GameCommand::SetDeficitCap {
            tag,
            per_mille_gdp: Some(cap),
        });
    }
    use bf_sim::econ::budget::{ADMISSIONS, PANEL};
    PANEL.lock().unwrap().resize(512, [0; 17]);
    let start = s.clock().date;
    let years = var("BF_YEARS").unwrap().parse::<i32>().unwrap();
    let end = Date::new(
        start.year + years,
        start.month,
        start
            .day
            .min(Date::days_in_month(start.year + years, start.month)),
    );
    let mut out = BufWriter::new(std::fs::File::create_new(var("BF_BUDGET_CSV").unwrap()).unwrap());
    writeln!(out,"year,month,day,tag,population,gdp,cash,debt,revenue,smoothed,interest,payroll,services,goods,works,pay_mille,room,discretionary,crisis,school,hospital,railway,pool,reserve,unpaid_estimate,start_budget,unused_starts,recent,mi,total_debt,over_min,share,civil_req,civil_paid,army_req,army_paid,army_left,pool_bonds,forecast_balance,army_cap,starts,edu_start,power_state,power_pool,private_cost,civil_got,army_got,legacy_pay").unwrap();
    let kinds =
        ["school", "hospital", "railway"].map(|name| data.catalogue.building(name).unwrap() as u16);
    while s.clock().date < end {
        let date = s.clock().date;
        let before: Vec<_> = if !on && date.weekday() == Weekday::Monday {
            s.world()
                .econ
                .markets
                .iter()
                .map(public::pay_share)
                .collect()
        } else {
            Vec::new()
        };
        s.sim.step();
        if date.weekday() != Weekday::Monday {
            continue;
        }
        let w = s.world();
        let mut totals = vec![[0i64; 4]; w.econ.markets.len()];
        for r in &w.econ.regions {
            let row = &mut totals[r.market as usize];
            row[0] += r.population();
            for (i, k) in kinds.iter().enumerate() {
                row[i + 1] += r.levels_of(*k);
            }
        }
        let mut panel = PANEL.lock().unwrap();
        for (i, ((_, c), m)) in w.countries.iter().zip(&w.econ.markets).enumerate() {
            let b = &m.budget;
            let [pop, schools, hospitals, rail] = totals[i];
            let account = w.budget_classes.countries.get(i);
            let pay = account.map_or_else(|| before[i], |a| a.pay);
            let unpaid = if pay.is_positive() {
                b.payroll / pay - b.payroll
            } else {
                Fixed::ZERO
            };
            let reserve = b.revenue_avg * m.levers.reserve_weeks();
            let [room, optional, starts, unused, recent] = account
                .map(|a| {
                    [a.room, a.discretionary, a.starts, a.unused_starts, a.recent]
                        .map(|v| v.raw().to_string())
                })
                .unwrap_or_default();
            write!(out,"{},{},{},{},{pop},{},{},{},{},{},{},{},{},{},{},{},{room},{optional},{},{schools},{hospitals},{rail},{},{},{},{starts},{unused},{recent}",
                date.year,date.month,date.day,c.tag,m.gdp_running.raw(),m.treasury.raw(),b.debt.raw(),b.revenue.raw(),b.revenue_avg.raw(),b.interest.raw(),b.payroll.raw(),b.services.raw(),b.goods.raw(),b.works.raw(),pay.raw(),w.crisis_orders.of(i).works,m.pool.raw(),reserve.raw(),unpaid.raw()).unwrap();
            write!(
                out,
                ",{i},{},{}",
                m.money.total_debt().raw(),
                account.map_or(0, |a| a.purchase_funded.raw())
            )
            .unwrap();
            for x in panel[i] {
                write!(out, ",{x}").unwrap();
            }
            writeln!(out).unwrap();
            panel[i] = [0; 17];
        }
    }
    out.flush().unwrap();
    let mut builds = BufWriter::new(std::fs::File::create_new(var("BF_BUILDS").unwrap()).unwrap());
    writeln!(
        builds,
        "ym,mi,education,power_state,power_home,power_abroad"
    )
    .unwrap();
    for [ym, i, e, p, h, a] in ADMISSIONS.lock().unwrap().iter() {
        writeln!(builds, "{ym},{i},{e},{p},{h},{a}").unwrap();
    }
    builds.flush().unwrap();
    println!("final hash {}", s.state_hash());
    for system in s
        .sim
        .schedule()
        .stats()
        .iter()
        .filter(|x| x.name == "economy-week")
    {
        println!(
            "economy-week {:?}, {} weeks",
            system.compute + system.apply,
            system.runs
        );
    }
}

#[test]
fn defence_and_the_peace_dividend_read_the_appropriated_basket() {
    let data = play(true);
    let mut m = bf_sim::econ::Market::empty(0);
    m.budget.class_pay = Some(Fixed::ONE);
    m.budget.class_basket = Some(Fixed::from_int(100));
    m.levers.military = Some(400);
    for works in [0, 100] {
        m.budget.works = Fixed::from_int(works);
        assert_eq!(
            public::military_room(&m, &data.catalogue),
            Fixed::from_int(40)
        );
        assert_eq!(
            public::peace_dividend(&m, &data.catalogue, Fixed::from_int(50)),
            Fixed::from_int(10)
        );
    }
}
