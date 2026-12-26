//! Prints of the negotiation table: empty, a clause in the air, what is missing for France to
//! sign, what it signs, and land that is not for sale. Portuguese at 1600 × 900 and 1280 × 720.
//! `cargo test -p bf-client --release --test shots_treaty_drag -- --ignored`; images in
//! `target/screenshots/treaty/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::treaty_table::{Drawer, default_kind};
use bf_sim::treaty::{Clause, ClauseKind, Side};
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
    env.set(RULES);
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let cat = d.clauses.clone().expect("the catalogue");
    let s = session(&d);
    let user = std::env::temp_dir().join(format!("bf-shots-treaty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (size, name) in [
        (egui::vec2(1600.0, 900.0), "1600"),
        (egui::vec2(1280.0, 720.0), "1280"),
    ] {
        let home = user.join(name);
        let mut h = harness(home.clone(), "pt-BR", size);
        open(&mut h, &home, &s);
        weighed(&mut h);
        settle(&mut h);
        shot(&mut h, THEME, &format!("301-empty-{name}"));

        let to = place(&h, "O Reino Unido dá").center() + egui::vec2(20.0, 50.0);
        let from = place(&h, "Pagamento").center();
        lift(&mut h, from, to);
        settle(&mut h);
        shot(&mut h, THEME, &format!("302-in-the-air-{name}"));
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
                303,
                "short",
                Drawer::Security,
                vec![
                    clause(kind("defence"), true),
                    clause(kind("tariff_cap"), false),
                    clause(kind("tribute"), false),
                ],
            ),
            (
                304,
                "accepts",
                Drawer::Trade,
                vec![
                    clause(kind("payment"), true),
                    clause(kind("tariff_cap"), false),
                ],
            ),
            (
                305,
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
        ] {
            let t = &mut game(&mut h).journal_window_mut().table;
            t.drawer = drawer;
            t.draft.as_mut().unwrap().1.clauses = clauses;
            h.run_steps(2);
            weighed(&mut h);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{n}-{what}-{name}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
