//! Prints of the negotiation table, with the profile `rd1` and the three rules
//! that limit the table (land not for sale, its price, payment within the cash), which it leaves off:
//! empty, a clause in the air,
//! what is missing for France to sign, what it signs, land that is not for sale and eight clauses
//! on each side; and two other windows with their path in the title. Portuguese at 1280 × 720 and
//! 1920 × 1080.
//! `cargo test -p bf-client --release --test shots_treaty_drag -- --ignored`; images in
//! `target/screenshots/treaty/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::journal;
use bf_client::screens::treaty_table::{Drawer, default_kind};
use bf_sim::treaty::{Clause, ClauseKind, Side};
use egui_kittest::kittest::{NodeT, Queryable, by};
use shots::{harness, root, shot};
use treaty_drag_case::*;

const THEME: &str = "treaty";

fn settle(h: &mut H) {
    for _ in 0..25 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_table_by_the_pointer() {
    let env = rules_env::rules_env();
    let names = bf_sim::data::GameData::profile(&root().join("data"), "rd1").expect("the profile");
    env.set(&format!(
        "{names},land_not_for_sale,land_price,payment_within_cash"
    ));
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let cat = d.clauses.clone().expect("the catalogue");
    let s = session(&d);
    let user = std::env::temp_dir().join(format!("bf-shots-treaty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (size, name) in [
        (egui::vec2(1280.0, 720.0), "1280"),
        (egui::vec2(1920.0, 1080.0), "1920"),
    ] {
        let home = user.join(name);
        let mut h = harness(home.clone(), "pt-BR", size);
        open(&mut h, &home, &s);
        weighed(&mut h);
        settle(&mut h);
        shot(&mut h, THEME, &format!("570-empty-{name}"));

        let to = place(&h, "Reino Unido dá").center() + egui::vec2(20.0, 90.0);
        let from = place(&h, "Pagamento").center();
        lift(&mut h, from, to);
        settle(&mut h);
        shot(&mut h, THEME, &format!("571-in-the-air-{name}"));
        button(&mut h, to, false);

        let gdp = game(&mut h).snapshot().treaty_table.unwrap().gdp["GBR"];
        let clause = |kind, mine: bool| {
            let (giver, receiver) = if mine {
                (Side::Senior, Side::Junior)
            } else {
                (Side::Junior, Side::Senior)
            };
            Clause {
                kind,
                giver,
                receiver,
                until: None,
                note: None,
            }
        };
        let kind = |key: &str| default_kind(&cat, key, gdp).unwrap();
        let france = h.state().shared.world.as_ref().unwrap().states_of("FRA")[0]
            .def
            .key
            .clone();
        for (n, what, drawer, clauses) in [
            (
                572,
                "short",
                Drawer::Security,
                vec![
                    clause(kind("defence"), true),
                    clause(kind("tariff_cap"), false),
                    clause(kind("tribute"), false),
                ],
            ),
            (
                573,
                "accepts",
                Drawer::Trade,
                vec![
                    clause(kind("payment"), true),
                    clause(kind("tariff_cap"), false),
                ],
            ),
            (
                574,
                "land",
                Drawer::Land,
                vec![
                    clause(kind("payment"), true),
                    clause(
                        ClauseKind::CedeStates {
                            states: vec![france.clone()],
                        },
                        false,
                    ),
                ],
            ),
            (
                575,
                "eight",
                Drawer::Trade,
                [
                    "payment",
                    "tribute",
                    "tariff_cap",
                    "tariff_preference",
                    "defence",
                    "non_aggression",
                    "neutrality",
                    "border_guarantee",
                ]
                .iter()
                .flat_map(|key| [clause(kind(key), true), clause(kind(key), false)])
                .collect(),
            ),
        ] {
            let t = &mut game(&mut h).journal_window_mut().table;
            t.drawer = drawer;
            t.draft.as_mut().unwrap().1.clauses = clauses;
            h.run_steps(2);
            weighed(&mut h);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{n}-{what}-{name}"));
        }
        // What the drawing left to the rules: each kind of open line, two vetoes, everything at once,
        // and the list of the clauses that change nothing.
        let land: Vec<String> = h.state().shared.world.as_ref().unwrap().states_of("FRA")[..3]
            .iter()
            .map(|s| s.def.key.clone())
            .collect();
        let cession = || {
            clause(
                ClauseKind::CedeStates {
                    states: land.clone(),
                },
                false,
            )
        };
        let many = || -> Vec<Clause> {
            ["payment", "tribute", "tariff_cap", "defence", "neutrality"]
                .iter()
                .flat_map(|key| [clause(kind(key), true), clause(kind(key), false)])
                .chain([cession(), clause(kind("customs_union"), true)])
                .collect()
        };
        for (n, what, drawer, clauses, opened, account) in [
            (591, "cession", Drawer::Land, vec![cession()], 0, false),
            (
                592,
                "tariff",
                Drawer::Trade,
                vec![clause(kind("tariff_cap"), false)],
                0,
                true,
            ),
            (
                593,
                "tribute",
                Drawer::Money,
                vec![clause(kind("tribute"), true)],
                0,
                false,
            ),
            (
                594,
                "two-vetoes",
                Drawer::Politics,
                vec![cession(), clause(kind("union"), false)],
                1,
                false,
            ),
            (595, "all-at-once", Drawer::Security, many(), 10, true),
        ] {
            let t = &mut game(&mut h).journal_window_mut().table;
            t.drawer = drawer;
            t.draft.as_mut().unwrap().1.clauses = clauses;
            t.open = Some(opened);
            t.account_open = account;
            h.run_steps(2);
            weighed(&mut h);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{n}-{what}-{name}"));
        }
        let t = &mut game(&mut h).journal_window_mut().table;
        (t.open, t.account_open) = (None, false);
        t.drawer = Drawer::Security;
        settle(&mut h);
        let idle = h
            .query_all(by().label_contains("Sem efeito: "))
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
            .map(|n| n.rect().center());
        if let Some(at) = idle {
            button(&mut h, at, true);
            button(&mut h, at, false);
        }
        settle(&mut h);
        shot(&mut h, THEME, &format!("596-idle-{name}"));
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        for (n, page) in [(576, journal::EMBARGO), (577, journal::LIBERATE)] {
            game(&mut h).journal_window_mut().picked = Some(page.into());
            settle(&mut h);
            let what = page.trim_start_matches("decision:");
            shot(&mut h, THEME, &format!("{n}-{what}-{name}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
