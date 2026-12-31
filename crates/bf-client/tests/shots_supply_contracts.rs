//! Prints of the supply contracts: one being written on the table, one in force on the agreements
//! screen, and one proposed to the player.
//! `cargo test -p bf-client --release --test shots_supply_contracts -- --ignored`; images in
//! `target/screenshots/supply-contracts/`.

#[path = "common/contract_case.rs"]
mod contract_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::journal;
use bf_sim::treaty::{Clause, Side, SupplyMode, SupplyPrice};
use shots::{harness, root, shot};
use treaty_drag_case::*;

const THEME: &str = "supply-contracts";

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a graphics driver; writes images"]
fn the_supply_contracts() {
    let env = rules_env::rules_env();
    env.set(&format!("{RULES},supply_contracts"));
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = contract_case::selling(&d, session(&d));
    for (w, tall) in [(1600.0, 900.0), (960.0, 540.0)] {
        let user = std::env::temp_dir().join(format!("bf-shots-supply-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = harness(user.clone(), "pt-BR", egui::vec2(w, tall));
        h.run_steps(4);
        open(&mut h, &user, &s);
        weighed(&mut h);
        let goods = game(&mut h).snapshot().treaty_draft.unwrap().goods.clone();
        let good = goods[0].first().expect("a good to promise");
        let table = &mut game(&mut h).journal_window_mut().table;
        let p = &mut table.draft.as_mut().unwrap().1;
        p.clauses = vec![Clause {
            kind: bf_sim::treaty::ClauseKind::Supply {
                good: good.key.clone(),
                quantity: good.start,
                price: SupplyPrice::Agreed {
                    price: good.price * 2,
                },
                mode: SupplyMode::Firm,
            },
            giver: Side::Senior,
            receiver: Side::Junior,
            until: None,
            note: None,
        }];
        p.term_years = Some(5);
        table.open = Some(0);
        h.run_steps(2);
        weighed(&mut h);
        settle(&mut h);
        shot(&mut h, THEME, &format!("table-{w}"));
        let table = game(&mut h).snapshot().treaty_table.expect("the table");
        let received = format!("{}{}", journal::RECEIVED, table.incoming[0].id);
        for (name, page) in [
            ("in-force", journal::AGREEMENTS.to_owned()),
            ("received", received),
        ] {
            game(&mut h).journal_window_mut().picked = Some(page);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{name}-{w}"));
        }
        let _ = std::fs::remove_dir_all(&user);
    }
}
