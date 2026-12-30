//! Prints of the folder of the laws while laws take time (switch `law_takes_time`): a law with
//! its term before it is proposed, the bill on its way, another subject meanwhile, and Agendas.
//! `cargo test -p bf-client --release --test shots_bills -- --ignored`; images in
//! `target/screenshots/bills/`.

#[path = "common/law_hold_case.rs"]
mod law_hold_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_sim::game::GameCommand;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "bills";
const RULES: &str = "banking_law,who_governs,law_takes_time";

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    h.run_steps(20);
}

/// Clicks the button whose name starts with `part`, brought into sight.
fn press(h: &mut H, part: &str) {
    let find = |h: &H, act: fn(&egui_kittest::Node<'_>)| {
        let button = by()
            .role(egui::accesskit::Role::Button)
            .label_contains(part);
        let found = h.query_all(button).find(|n| {
            n.accesskit_node()
                .label()
                .is_some_and(|l| l.starts_with(part))
        });
        act(&found.unwrap_or_else(|| panic!("no button {part:?}")));
    };
    find(h, |n| n.scroll_to_me());
    settle(h);
    find(h, |n| n.click());
    settle(h);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_bills_in_the_folder_of_the_laws() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let user = std::env::temp_dir().join(format!("bf-shots-bills-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let switches = data.switches.with(RULES).expect("switches");
    let politics = data.politics.as_deref().expect("politics");
    let insured = politics.law("deposit_insurance").expect("the law") as u16;
    let mut s = session("GBR", Date::new(1926, 2, 1), switches);
    let sizes = [
        (
            "pt-BR",
            1600.0,
            900.0,
            [
                "Bancos: ",
                "Garantia de depósitos",
                "Propriedade: ",
                "Economia mista",
            ],
        ),
        (
            "en",
            1280.0,
            720.0,
            [
                "Banking: ",
                "Deposit insurance",
                "Ownership: ",
                "Mixed economy",
            ],
        ),
    ];
    for proposed in [false, true] {
        if proposed {
            s.submit(GameCommand::SetLaw {
                tag: "GBR".into(),
                law: insured,
            });
            while s.clock().date < Date::new(1926, 4, 3) {
                s.sim.step();
            }
            assert!(!s.world().bills.bills.is_empty(), "no bill on its way");
        }
        for (locale, w, hh, [group, law, other, mixed]) in sizes {
            let home = user.join(format!("{locale}-{proposed}"));
            let save = write_campaign(&home, &s, "Leis", "GBR");
            let mut h = harness(home, locale, egui::vec2(w, hh));
            open(&mut h, save);
            settle(&mut h);
            if proposed {
                shot(&mut h, THEME, &format!("5-desk-{w}"));
            }
            h.key_press(egui::Key::L);
            settle(&mut h);
            press(&mut h, group);
            press(&mut h, law);
            let name = if proposed { "2-underway" } else { "1-before" };
            shot(&mut h, THEME, &format!("{name}-{w}"));
            press(&mut h, other);
            press(&mut h, mixed);
            let name = if proposed { "4-busy" } else { "3-other" };
            shot(&mut h, THEME, &format!("{name}-{w}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// Ruling by decree (switch `rule_by_decree`): shut without an emergency, open under an economic
/// crisis, and the decree in force.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn a_law_by_decree() {
    let rules = format!("{RULES},rule_by_decree");
    let env = rules_env::rules_env();
    env.set(&rules);
    let user = std::env::temp_dir().join(format!("bf-shots-decree-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let switches = data.switches.with(&rules).expect("switches");
    let politics = data.politics.as_deref().expect("politics");
    let insured = politics.law("deposit_insurance").expect("the law") as u16;
    let start = Date::new(1926, 2, 3);
    let calm = session("GBR", start, switches);
    let mut w = calm.world().clone();
    let c = (w.countries.iter())
        .position(|(_, c)| c.tag == "GBR")
        .expect("GBR");
    let n = w.countries.iter().count();
    w.slump.countries.resize_with(n, Default::default);
    w.slump.countries[c].open = Some(bf_sim::slump::OpenSlump {
        since: Date::new(1925, 11, 1),
        opened_by: [true, false, false],
        jobless: laplace_schelling::Fixed::from_ratio(8, 100),
        calm: 0,
    });
    let slump = bf_sim::game::Session::new(w.clone(), 1925, start, 2, Some(rules_of(switches)));
    let mut decreed = bf_sim::game::Session::new(w, 1925, start, 2, Some(rules_of(switches)));
    decreed.submit(GameCommand::DecreeLaw {
        tag: "GBR".into(),
        law: insured,
    });
    while decreed.clock().date < Date::new(1926, 2, 5) {
        decreed.sim.step();
    }
    assert!(!decreed.world().decrees.is_empty(), "no decree in force");
    for (name, s) in [
        ("6-no-grounds", &calm),
        ("7-offer", &slump),
        ("8-in-force", &decreed),
    ] {
        for (locale, w, hh, group, law) in [
            ("pt-BR", 1600.0, 900.0, "Bancos: ", "Garantia de depósitos"),
            ("en", 1280.0, 720.0, "Banking: ", "Deposit insurance"),
        ] {
            let home = user.join(format!("{locale}-{name}"));
            let save = write_campaign(&home, s, "Leis", "GBR");
            let mut h = harness(home, locale, egui::vec2(w, hh));
            open(&mut h, save);
            settle(&mut h);
            h.key_press(egui::Key::L);
            settle(&mut h);
            press(&mut h, group);
            press(&mut h, law);
            shot(&mut h, THEME, &format!("{name}-{w}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// A law that takes hold little by little (switch `laws_take_hold`): on its way with the treasury
/// short, and one only looked at.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn a_law_taking_hold() {
    let env = rules_env::rules_env();
    env.set(law_hold_case::RULES);
    let user = std::env::temp_dir().join(format!("bf-shots-hold-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = law_hold_case::data(&root());
    let parts = [("great_estates", 74), ("land_reform", 26)];
    let s = law_hold_case::brazil(&data, &parts);
    for (locale, w, hh, group, other) in [
        ("pt-BR", 1600.0, 900.0, "Posse da terra: ", "Latifúndio"),
        ("en", 1280.0, 720.0, "Land tenure: ", "Great estates"),
    ] {
        let home = user.join(locale);
        let save = write_campaign(&home, &s, "Leis", "BRA");
        let mut h = harness(home, locale, egui::vec2(w, hh));
        open(&mut h, save);
        settle(&mut h);
        h.key_press(egui::Key::L);
        settle(&mut h);
        press(&mut h, group);
        shot(&mut h, THEME, &format!("9-taking-hold-{w}"));
        press(&mut h, other);
        shot(&mut h, THEME, &format!("10-going-back-{w}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}

fn rules_of(switches: bf_sim::game::Switches) -> bf_sim::game::Rules {
    let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
    data.switches = switches;
    data.rules()
}
