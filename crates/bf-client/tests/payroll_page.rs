//! The state's payroll, a page of the budget (`screens/payroll.rs`), with the switches of the
//! player's game: what is moved waits for the confirmation, survives a trip to the budget, goes
//! back with "Undo" and only then reaches the campaign; and the page fits with the payroll in
//! arrears and a target too low, from the least window to 4K, in both languages.

mod common;
use common::layout::{app, check, no_overlapping_text, root};
#[path = "common/lever_case.rs"]
mod lever_case;
#[path = "common/rules_env.rs"]
mod rules_env;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::government::Tab;
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use egui::Key;
use egui_kittest::kittest::Queryable;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use lever_case::*;

const TAG: &str = "GBR";
const START: Date = Date::new(1925, 1, 1);

fn data() -> GameData {
    // SAFETY: the caller holds the guard of `rules_env`.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    GameData::load_with(&root(), &names).expect("game data")
}

fn market(s: &Session) -> usize {
    let mut all = s.world().countries.iter();
    all.position(|(_, c)| c.tag == TAG).expect(TAG)
}

/// Britain in March 1925, with `staff` fixed.
fn britain(d: &GameData, staff: Option<[u16; 2]>) -> Session {
    let mut s = Session::new(d.new_world(), 7, START, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
    s.submit(GameCommand::SetPayroll {
        tag: TAG.into(),
        per_mille: staff,
    });
    s.sim.run_until(Date::new(1925, 3, 10));
    s
}

fn open(s: &Session, locale: &str, case: &str) -> (H, std::path::PathBuf) {
    let name = format!("bf-payroll-{case}-{locale}-{}", std::process::id());
    let user = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&user);
    let mut save = saves::create(&user.join("saves"), "Folha", 7, START).unwrap();
    save.meta.player = Some(TAG.into());
    save.meta.date = s.clock().date;
    let world = s.save("test", "payroll").unwrap();
    std::fs::write(save.dir.join(saves::WORLD_FILE), world).unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    settle(&mut h);
    go(&mut h, Place::Folder(Tab::Budget));
    (h, user)
}

fn told_key(h: &H, key: &str) -> bool {
    !told(h, &[&tr(h, key).to_lowercase()]).is_empty()
}

fn press_key(h: &mut H, key: &str) {
    let label = tr(h, key);
    press(h, &label);
}

#[test]
fn what_is_moved_waits_for_the_confirmation() {
    let _env = rules_env::rules_env();
    let s = britain(&data(), Some([9, 1]));
    let (mut h, user) = open(&s, "pt-BR", "confirm");
    let pay = tr(&h, "payroll-pay-of");
    let nothing = tr(&h, "payroll-nothing");

    press_key(&mut h, "payroll-open");
    assert!(
        told_key(&h, "payroll-back"),
        "the page opens: {:?}",
        told(&h, &[""])
    );
    assert!(
        has(&h, &nothing) && !has(&h, &pay),
        "the pay is the government's"
    );

    // Taking the pay is a proposal: the campaign has it only after "Confirm".
    let you = tr(&h, "payroll-by-you");
    let take = |h: &mut H| {
        let b = h.query_all_by_label(&you).last().expect("the pay's holder");
        b.scroll_to_me();
        settle(h);
        h.query_all_by_label(&you)
            .last()
            .expect("the pay's holder")
            .click();
        settle(h);
    };
    take(&mut h);
    assert!(has(&h, &pay) && !has(&h, &nothing), "the pay is proposed");
    press_key(&mut h, "payroll-undo");
    assert!(!has(&h, &pay) && has(&h, &nothing), "undone");

    // A proposal stays while the budget is looked at, and Escape goes up one level at a time.
    take(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(game(&h).government_tab(), Some(Tab::Budget));
    assert!(told_key(&h, "payroll-pending"), "the budget says it waits");
    assert!(!told_key(&h, "payroll-back"), "the page closed");
    press_key(&mut h, "payroll-open");
    assert!(has(&h, &pay), "the proposal is still there");

    press_key(&mut h, "payroll-confirm");
    assert!(has(&h, &pay) && has(&h, &nothing), "in force");
    h.key_press(Key::Escape);
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(game(&h).government_tab(), None, "the window closes last");
    go(&mut h, Place::Folder(Tab::Budget));
    press_key(&mut h, "payroll-open");
    assert!(has(&h, &pay) && has(&h, &nothing), "kept by the campaign");
    drop(h);
    let _ = std::fs::remove_dir_all(&user);
}

/// Taking the treasury's folder fixes the payroll at today's staff: nothing of it is a cut the
/// player did not ask for.
#[test]
fn taking_the_folder_keeps_todays_staff() {
    let _env = rules_env::rules_env();
    // A payroll well over the government's number, handed back: it dismisses nobody by itself.
    let mut s = britain(&data(), Some([30, 8]));
    s.sim.run_until(Date::new(1925, 9, 10));
    s.submit(GameCommand::SetPayroll {
        tag: TAG.into(),
        per_mille: None,
    });
    s.sim.run_until(Date::new(1925, 10, 10));
    let (mut h, user) = open(&s, "pt-BR", "folder");
    press_key(&mut h, "folder-take-all");
    let snap = game(&h).snapshot();
    let v = snap.government.as_deref().expect("the government");
    let (levers, p) = (v.levers.as_ref().unwrap(), v.payroll.as_deref().unwrap());
    let today = &p.ahead(&Default::default(), &[0])[0];
    let lines = [
        ("servants", &levers.servants, today.servants),
        ("clergy", &levers.clergy, today.clergy),
    ];
    for (who, line, have) in lines {
        let fixed = line.fixed.expect("taken with the folder") as i64;
        let rate = have as f64 * 1000.0 / p.people() as f64;
        println!(
            "ASSUMIR {who}: hoje {rate:.3} por mil, regra {}, meta {fixed}",
            line.rule
        );
        assert_eq!(
            fixed,
            rate.ceil() as i64,
            "{who}: the target is today's staff"
        );
    }
    assert!(
        levers.servants.fixed.unwrap() > levers.servants.rule,
        "the case is over the government's number"
    );
    // One number holds for every region: those denser than the country still let people go.
    let w = s.world();
    let ci = market(&s);
    let fixed = levers.servants.fixed.unwrap() as i64;
    let over: i64 = (w.econ.regions.iter())
        .filter(|r| r.market as usize == ci)
        .map(|r| {
            let have = r.pops[bf_sim::econ::prof::CIVIL_SERVANT].size;
            (have - r.population() * fixed / 1000).max(0)
        })
        .sum();
    println!(
        "ASSUMIR acima da meta por região: {over} de {}",
        today.servants
    );
    drop(h);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn the_page_fits_with_the_payroll_in_arrears() {
    let _env = rules_env::rules_env();
    let d = data();
    let sizes = [
        (960.0, 540.0),
        (1280.0, 720.0),
        (1600.0, 900.0),
        (1920.0, 1080.0),
        (3840.0, 2160.0),
    ];
    let mut failures = Vec::new();
    for (case, staff, broke) in [
        ("paid", None, false),
        ("arrears", Some([3, 0]), true),
        ("many", Some([80, 15]), false),
    ] {
        let mut s = britain(&d, staff);
        if broke {
            let ci = market(&s);
            let m = &mut s.sim.world_mut().econ.markets[ci];
            m.treasury = m.budget.revenue_avg * Fixed::from_int(2);
        }
        for locale in ["pt-BR", "en"] {
            let (mut h, user) = open(&s, locale, case);
            press_key(&mut h, "payroll-open");
            // Both blocks as the player's, with a proposal: the page at its longest.
            let you = tr(&h, "payroll-by-you");
            let mut moves = 1;
            if staff.is_none() {
                moves = 2;
            }
            for k in 0..moves {
                let nodes: Vec<_> = h.query_all_by_label(&you).collect();
                let at = if k == 0 { nodes.len() - 1 } else { 0 };
                nodes[at].scroll_to_me();
                drop(nodes);
                settle(&mut h);
                h.query_all_by_label(&you).nth(at).unwrap().click();
                settle(&mut h);
            }
            if broke {
                for key in ["payroll-to-tax", "payroll-soldiers"] {
                    if !told_key(&h, key) {
                        failures.push(format!("{locale} {case}: no {key}"));
                    }
                }
            }
            for (w, hh) in sizes {
                h.set_size(egui::vec2(w, hh));
                h.run_steps(4);
                for (end, key) in [("top", Key::PageUp), ("bottom", Key::PageDown)] {
                    for _ in 0..12 {
                        h.key_press_modifiers(egui::Modifiers::SHIFT, key);
                        h.run_steps(2);
                    }
                    h.run_steps(4);
                    let name = format!("{w}×{hh} {locale} {case} {end}");
                    failures.extend(check(&h, &name));
                    // Scrolled down, the forecast's head stays in view and hides the rows that go
                    // under it: they are there for the harness only.
                    let held = tr(&h, "payroll-ahead-note-late");
                    let runs = no_overlapping_text(&h, &name).into_iter();
                    failures.extend(runs.filter(|f| end == "top" || !f.contains(&held)));
                }
            }
            drop(h);
            let _ = std::fs::remove_dir_all(&user);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
