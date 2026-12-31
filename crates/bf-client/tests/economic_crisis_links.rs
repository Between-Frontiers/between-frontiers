//! The page of the economic crisis leads where its words say: each link opens its folder with the
//! control in sight, and back from the gold standard's decision the crisis is where it was left. It
//! fits from 960 × 540 to 4K, whole and scrolled, in both languages. The month it closes, a notice
//! tells it without a link: nothing keeps a crisis that closed.

mod common;
#[path = "common/rules_env.rs"]
mod rules_env;
use common::layout::*;

use bf_client::app::Transition;
use bf_client::saves;
use bf_sim::game::{GameCommand, Session};
use bf_sim::slump::{OpenSlump, Slump};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

const TAG: &str = "USA";
const START: Date = Date::new(1925, 1, 1);
const RULES: &str = "payments_settle,gold_standard,confidence,banking_law,economic_crisis";

/// The country in the fourth month of a crisis, with the three signs lit and gold short.
fn campaign() -> Session {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let mut s = Session::new(data.new_world(), 7, START, 1, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
    while s.clock().date < Date::new(1925, 2, 3) {
        s.sim.step();
    }
    let w = s.sim.world_mut();
    let me = (w.countries.iter().position(|(_, c)| c.tag == TAG)).expect("the country");
    w.confidence.markets[me].run = true;
    let gold = &mut w.gold.countries[me];
    (gold.cover, gold.weeks_short) = (Fixed::from_ratio(34, 100), 6);
    let months = [
        100, 101, 100, 101, 100, 100, 99, 100, 99, 96, 95, 93, 91, 90, 90,
    ];
    w.slump.countries[me] = Slump {
        output: months.map(Fixed::from_int).to_vec(),
        drop: 99,
        fall: 310,
        weak: 4,
        jobless: Fixed::from_ratio(14, 100),
        lit: [true; 3],
        open: Some(OpenSlump {
            since: Date::new(1924, 11, 1),
            opened_by: [true, false, false],
            jobless: Fixed::from_ratio(8, 100),
            calm: 0,
        }),
        ..w.slump.countries[me].clone()
    };
    s
}

type Shown = Harness<'static, bf_client::App>;

/// The campaign open on the page of the crisis.
fn open(s: &Session, locale: &str, user: &std::path::Path, title: &str) -> Shown {
    let mut save = saves::create(&user.join("saves"), "Crisis", 7, START).unwrap();
    save.meta.player = Some(TAG.into());
    save.meta.date = s.clock().date;
    let world = s.save("test", "crisis").unwrap();
    std::fs::write(save.dir.join(saves::WORLD_FILE), world).unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.to_path_buf(), locale, egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    settle(&mut h);
    // Its notice, between the two bars, is a disc with the crisis for a name.
    h.get_by_role_and_label(Role::Button, title).click();
    h.run_steps(8);
    h.event(egui::Event::PointerGone);
    h.run_steps(8);
    h
}

/// Whether `label` is drawn in the part of the window that shows.
fn in_sight(h: &Shown, label: &str) -> bool {
    nodes(h)
        .iter()
        .any(|n| n.label.contains(label) && !n.scrolled)
}

/// Where the link of an answer is, brought into sight.
fn reach(h: &mut Shown, link: &str) -> egui::Rect {
    h.get_by_role_and_label(Role::Link, link).scroll_to_me();
    h.run_steps(16);
    h.get_by_role_and_label(Role::Link, link).rect()
}

#[test]
fn the_links_lead_to_the_control_and_gold_leads_back() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let s = campaign();
    let mut failures = Vec::new();
    let cases = [
        (
            "pt-BR",
            "Crise econômica",
            "Decidir: Sair do padrão-ouro",
            "Valor da moeda",
            [
                ("Leis: Garantir os depósitos", "Depósitos sem garantia"),
                ("Moeda: Baixar os juros", "Política monetária"),
                ("Orçamento: Aceitar um déficit maior", "Teto de déficit"),
            ],
        ),
        (
            "en",
            "Economic crisis",
            "Decide: Leave the gold standard",
            "Currency's worth",
            [
                ("Laws: Insure the deposits", "Uninsured deposits"),
                ("Money: Lower interest rates", "Monetary policy"),
                ("Budget: Accept a larger deficit", "Deficit cap"),
            ],
        ),
    ];
    for (locale, title, gold, choice, links) in cases {
        let user = std::env::temp_dir().join(format!("bf-crisis-{locale}-{}", std::process::id()));
        for (link, control) in links {
            let _ = std::fs::remove_dir_all(&user);
            let mut h = open(&s, locale, &user, title);
            reach(&mut h, link);
            h.get_by_role_and_label(Role::Link, link).click();
            h.run_steps(16);
            settle(&mut h);
            if !in_sight(&h, control) {
                failures.push(format!("{locale}: {link:?} does not show {control:?}"));
            }
        }
        let _ = std::fs::remove_dir_all(&user);
        let mut h = open(&s, locale, &user, title);
        for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (3840.0, 2160.0)] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(8);
            let case = format!("{locale} crisis {w}×{hh}");
            failures.extend(check(&h, &case));
            failures.extend(no_overlapping_text(&h, &case));
        }
        h.set_size(egui::vec2(1280.0, 720.0));
        h.run_steps(8);
        let before = reach(&mut h, gold);
        failures.extend(no_overlapping_text(
            &h,
            &format!("{locale} crisis scrolled"),
        ));
        h.get_by_role_and_label(Role::Link, gold).click();
        h.run_steps(8);
        if !in_sight(&h, choice) {
            failures.push(format!("{locale}: the decision does not open"));
        }
        h.key_press(egui::Key::Escape);
        h.run_steps(8);
        let back = h.get_by_role_and_label(Role::Link, gold).rect();
        if (back.top() - before.top()).abs() > 1.0 {
            failures.push(format!("{locale}: back at {back:?}, left at {before:?}"));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Gold under the legal cover holds the works ordered back: the page of the orders says so with
/// both numbers, leads to the gold standard's decision, and back from there is the crisis.
#[test]
fn the_orders_held_back_by_gold_lead_to_its_decision() {
    let env = rules_env::rules_env();
    env.set(&format!("{RULES},crisis_works"));
    let s = campaign();
    let mut failures = Vec::new();
    for (locale, title, works, told, gold, choice) in [
        (
            "pt-BR",
            "Crise econômica",
            "Decidir: Fazer obras públicas",
            ["O ouro cobre 34", "a lei exige 40"],
            "Decidir sobre o padrão-ouro",
            "Valor da moeda",
        ),
        (
            "en",
            "Economic crisis",
            "Decide: Build public works",
            ["Gold covers 34", "the law asks for 40"],
            "Decide on the gold standard",
            "Currency's worth",
        ),
    ] {
        let user = std::env::temp_dir().join(format!("bf-orders-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = open(&s, locale, &user, title);
        reach(&mut h, works);
        h.get_by_role_and_label(Role::Link, works).click();
        h.run_steps(16);
        settle(&mut h);
        for part in told {
            if !in_sight(&h, part) {
                failures.push(format!("{locale}: the orders do not say {part:?}"));
            }
        }
        for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (3840.0, 2160.0)] {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(8);
            let case = format!("{locale} orders {w}×{hh}");
            failures.extend(check(&h, &case));
            failures.extend(no_overlapping_text(&h, &case));
        }
        h.set_size(egui::vec2(1280.0, 720.0));
        h.run_steps(8);
        // A link outside a table is a button to who reads the screen.
        h.get_by_role_and_label(Role::Button, gold).scroll_to_me();
        h.run_steps(16);
        h.get_by_role_and_label(Role::Button, gold).click();
        h.run_steps(8);
        if !in_sight(&h, choice) {
            failures.push(format!("{locale}: the gold decision does not open"));
        }
        h.key_press(egui::Key::Escape);
        h.run_steps(8);
        if h.query_by_role_and_label(Role::Link, works).is_none() {
            failures.push(format!("{locale}: back from gold is not the crisis"));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The same country on the eve of the twelfth month with nothing lit.
fn eve() -> Session {
    let mut s = campaign();
    while s.clock().date < Date::new(1925, 2, 26) {
        s.sim.step();
    }
    let w = s.sim.world_mut();
    let me = (w.countries.iter().position(|(_, c)| c.tag == TAG)).expect("the country");
    w.confidence.markets[me].run = false;
    // Half of what the country makes a week: the month read on the 1st is no fall.
    let half = w.econ.markets[me].gdp_running / 16;
    let slump = &mut w.slump.countries[me];
    slump.output = vec![half; 15];
    (slump.lit, slump.drop, slump.fall, slump.weak) = ([false; 3], 0, 0, 0);
    slump.open.as_mut().expect("the crisis").calm = 11;
    s
}

#[test]
fn the_month_it_closes_is_told_without_a_link() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let s = eve();
    for (locale, title, over) in [
        ("pt-BR", "Crise econômica", "Crise encerrada"),
        ("en", "Economic crisis", "Crisis over"),
    ] {
        let user = std::env::temp_dir().join(format!("bf-closed-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = open(&s, locale, &user, title);
        h.key_press(egui::Key::Escape);
        h.run_steps(8);
        h.key_press(egui::Key::Space);
        let told = |h: &Shown| h.query_all(by().label_contains(over)).next().is_some();
        assert!(
            until(&mut h, told),
            "{locale}: the crisis closes on the 1st"
        );
        h.key_press(egui::Key::Space);
        h.run_steps(8);
        let clicked = (h.query_all(by().role(Role::Button).label_contains(over))).count();
        assert_eq!(clicked, 0, "{locale}: a button that leads nowhere");
        let arrow = format!("{over} →");
        assert!(h.query_by_label(&arrow).is_none(), "{locale}: {arrow}");
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
}
