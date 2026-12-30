//! Prints of the state's payroll, in the budget and on its page, with the switches of the player's game:
//! Brazil on its first day and in March 1927, Britain in March 1929; and the figures of the
//! simulation behind them.
//! `cargo test -p bf-client --test shots_payroll -- --ignored --nocapture`; images in
//! `target/screenshots/payroll/`.

#[path = "common/lever_case.rs"]
mod lever_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::saves;
use bf_client::screens::government::Tab;
use bf_sim::data::GameData;
use bf_sim::econ::{levers, prof, public};
use bf_sim::game::{GameCommand, Session};
use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use lever_case::*;
use shots::{harness, open, root, shot, write_campaign};

const THEME: &str = "payroll";
const START: Date = Date::new(1925, 1, 1);

/// The payroll of `tag` as the simulation has it.
fn figures(s: &Session, tag: &str) {
    let w = s.world();
    let ci = (w.countries.iter().position(|(_, c)| c.tag == tag)).expect(tag);
    let m = &w.econ.markets[ci];
    let f = |x: laplace_schelling::Fixed| x.raw() as f64 / 1000.0;
    let mut have = [0i64; 3];
    let mut people = 0;
    for r in w.econ.regions.iter().filter(|r| r.market as usize == ci) {
        people += r.population();
        for (k, p) in [prof::CIVIL_SERVANT, prof::CLERGY, prof::SOLDIER]
            .into_iter()
            .enumerate()
        {
            have[k] += r.pops[p].size;
        }
    }
    let v = levers::view(m);
    println!(
        "FOLHA {tag} {:?}: gente {people}, servidores {} ({:.2} por mil), clero {}, soldados {}, \
         folha/semana {:.0}, receita/semana {:.0}, folha/receita {:.3}, caixa {:.0} ({:.1} semanas \
         da receita média), parte paga {:.3}, impostos não cobrados {:?}",
        s.clock().date,
        have[0],
        have[0] as f64 * 1000.0 / people.max(1) as f64,
        have[1],
        have[2],
        f(m.budget.payroll),
        f(m.budget.revenue),
        f(m.budget.payroll) / f(m.budget.revenue).max(1.0),
        f(m.treasury),
        f(m.treasury) / f(m.budget.revenue_avg).max(1.0),
        f(public::pay_share(m)),
        v.uncollected,
    );
}

/// `tag` played from 1925 to `until`, its figures printed every January and July; beside Britain,
/// those of two countries nobody plays whose cash falls in the same years.
fn run(data: &GameData, tag: &str, until: Date) -> Session {
    let mut s = Session::new(data.new_world(), 7, START, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    let others: &[&str] = if tag == "GBR" { &["NLD", "SWE"] } else { &[] };
    let all = |s: &Session| {
        for t in std::iter::once(&tag).chain(others) {
            figures(s, t);
        }
    };
    for year in 1925..=until.year {
        for month in [1, 7] {
            let at = Date::new(year, month, 20);
            if at < until {
                s.sim.run_until(at);
                all(&s);
            }
        }
    }
    s.sim.run_until(until);
    all(&s);
    s
}

/// The budget with the payroll's line, then its page: as it stands, and with both blocks moved.
fn prints(h: &mut H, name: &str, end: &str) {
    settle(h);
    go(h, Place::Folder(Tab::Budget));
    let open = tr(h, "payroll-open");
    let Some(b) = h.query_all_by_label(&open).next() else {
        println!("FALTA {open}");
        return;
    };
    b.scroll_to_me();
    settle(h);
    shot(h, THEME, &format!("{name}-1-budget-{end}"));
    press(h, &open);
    shot(h, THEME, &format!("{name}-2-page-{end}"));
    for _ in 0..12 {
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::PageDown);
        h.run_steps(2);
    }
    settle(h);
    shot(h, THEME, &format!("{name}-3-page-end-{end}"));
    let you = tr(h, "payroll-by-you");
    for k in 0..2 {
        let Some(b) = h.query_all_by_label(&you).nth(k) else {
            println!("FALTA {you} {k}");
            return;
        };
        b.scroll_to_me();
        settle(h);
        h.query_all_by_label(&you).nth(k).unwrap().click();
        settle(h);
    }
    shot(h, THEME, &format!("{name}-4-proposed-{end}"));
    let fewer = tr(h, "payroll-servants");
    println!(
        "PRINT {name} {end}: {:?}",
        told(h, &[&fewer.to_lowercase()])
    );
}

fn case(tag: &str, until: Date, first_day: bool, sizes: &[(f32, f32)]) {
    let _env = rules_env::rules_env();
    // SAFETY: the guard above keeps the other test of this binary out meanwhile.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    let data = GameData::load_with(&root(), &names).expect("game data");
    let user = std::env::temp_dir().join(format!("bf-shots-payroll-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    if first_day {
        for (w, height) in sizes {
            let home = user.join(format!("day1-{w}"));
            let mut save = saves::create(&home.join("saves"), "Folha", 7, START).unwrap();
            save.meta.player = Some(tag.into());
            saves::write(&save).unwrap();
            let mut h = harness(home, "pt-BR", egui::vec2(*w, *height));
            open(&mut h, save);
            prints(&mut h, &format!("{tag}-day1"), &format!("{w}"));
        }
    }
    let s = run(&data, tag, until);
    for (w, height) in sizes {
        let home = user.join(format!("run-{w}"));
        let save = write_campaign(&home, &s, "Folha", tag);
        let mut h = harness(home, "pt-BR", egui::vec2(*w, *height));
        open(&mut h, save);
        prints(&mut h, &format!("{tag}-{}", until.year), &format!("{w}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_payroll_of_brazil() {
    let sizes = [(1280.0, 720.0), (1600.0, 900.0)];
    case("BRA", Date::new(1927, 3, 10), true, &sizes);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_payroll_of_britain() {
    case("GBR", Date::new(1929, 3, 10), false, &[(1280.0, 720.0)]);
}
