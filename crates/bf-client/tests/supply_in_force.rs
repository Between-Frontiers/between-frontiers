//! A supply contract in force, on the agreements screen: what it promises, what each year sent of
//! what it owed, what is late and what the treasuries settled; and a contract proposed to the
//! player says what its buyer lacks. At every screen size, in the two languages, it stays inside
//! its window with no text over another.

mod common;
use common::layout::*;
#[path = "common/contract_case.rs"]
mod contract_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::journal;
use egui_kittest::kittest::{Queryable, by};
use treaty_drag_case::*;

fn shows(h: &mut H, part: &str) {
    treaty_drag_case::until(h, &format!("no \"{part}\""), |h| {
        h.query_all(by().label_contains(part)).next().is_some()
    });
}

/// The agreements, then the proposal received.
fn pages(h: &mut H) -> [String; 2] {
    let table = game(h).snapshot().treaty_table.expect("the table");
    let received = format!("{}{}", journal::RECEIVED, table.incoming[0].id);
    [journal::AGREEMENTS.to_owned(), received]
}

#[test]
fn a_contract_in_force_tells_its_years_and_a_proposal_its_reason() {
    let env = rules_env::rules_env();
    env.set(&format!("{RULES},supply_contracts"));
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = contract_case::selling(&d, session(&d));
    let mut failures = Vec::new();
    for locale in ["pt-BR", "en"] {
        for (w, tall) in SIZES {
            let user = std::env::temp_dir().join(format!(
                "bf-supply-force-{}-{locale}-{w}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&user);
            let mut h = app(user.clone(), locale, egui::vec2(w, tall));
            h.run_steps(4);
            open(&mut h, &user, &s);
            let [agreements, received] = pages(&mut h);
            for (what, page, told) in [
                (
                    "agreements",
                    agreements,
                    match locale {
                        "en" => vec![
                            "10% under the world price",
                            "1924: 480 of 520",
                            "This year's count includes 40",
                        ],
                        _ => vec![
                            "10\u{a0}% abaixo do preço mundial",
                            "1924: 480 de 520",
                            "A conta deste ano inclui 40",
                        ],
                    },
                ),
                (
                    "received",
                    received,
                    match locale {
                        "en" => vec!["finds only"],
                        _ => vec!["só acha"],
                    },
                ),
            ] {
                game(&mut h).journal_window_mut().picked = Some(page);
                h.run_steps(4);
                for part in told {
                    shows(&mut h, part);
                }
                let case = format!("{locale} {w}x{tall} {what}");
                failures.extend(check(&h, &case));
                failures.extend(no_overlapping_text(&h, &case));
            }
            let _ = std::fs::remove_dir_all(&user);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
