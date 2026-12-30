//! Prints of the enemy's request of peace that stays on the table (switch `peace_request_stays`,
//! on in `play`): Uruguay, at war with Brazil, played. The notice beside the map in its four
//! states (it stands, may be taken back, was taken back, changed its terms) and the request
//! opened from it. Portuguese and English at 1280 × 720.
//! `cargo test -p bf-client --release --test shots_peace_request -- --ignored`; images in
//! `target/screenshots/peace-request/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_sim::game::Session;
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Closed, Outcome, Pending};
use egui_kittest::kittest::Queryable;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::*;

/// What Uruguay offers for the end of the war: the demand Brazil declared it for, or a part.
fn request(paid: i64) -> Proposal {
    let amount = Fixed::from_int(paid);
    Proposal {
        side_a: vec!["BRA".into()],
        side_b: vec!["URY".into()],
        clauses: vec![Clause {
            kind: ClauseKind::Payment { amount },
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    }
}

/// The table on `today`: the request `open` with its days left, and whether one was taken back.
fn table(s: &mut Session, today: Date, open: Option<(i64, i64)>, taken_back: bool) {
    let t = &mut s.sim.world_mut().treaties.table;
    t.open.clear();
    t.closed.clear();
    if let Some((paid, days)) = open {
        t.open.push(Pending {
            id: 901,
            from: "URY".into(),
            to: "BRA".into(),
            proposal: request(paid),
            sent: today,
            deadline: Date::from_days(today.to_days() + days),
            round: 1,
        });
    }
    if taken_back {
        t.closed.push(Closed {
            id: 900,
            from: "URY".into(),
            to: "BRA".into(),
            proposal: request(5_000_000),
            date: today,
            outcome: Outcome::Lapsed,
        });
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_request_that_stays() {
    let env = rules_env::rules_env();
    let dir = root().join("data");
    env.set(&bf_sim::data::GameData::profile(&dir, "play").expect("play"));
    let switches = bf_sim::data::GameData::switches_in(&dir).expect("switches");
    assert!(switches.peace_request_stays);
    let today = Date::new(1925, 2, 3);
    let mut s = session("BRA", today, switches);
    let w = s.sim.world_mut();
    let idx = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
    let (bra, ury) = (idx("BRA"), idx("URY"));
    w.war.conflicts.wars.push(bf_sim::war::WarOn {
        id: 0,
        side_a: vec![bra],
        side_b: vec![ury],
        crisis: u32::MAX,
        demand: request(5_000_000),
        since: (1925, 1, 5),
    });
    let user = std::env::temp_dir().join(format!("bf-shots-peace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let states = [
        ("500-stands", Some((5_000_000, 28)), false),
        ("501-may-go", Some((5_000_000, 13)), false),
        ("502-gone", None, true),
        ("503-changed", Some((10_000_000, 28)), true),
    ];
    for (locale, name, titles) in [
        (
            "pt-BR",
            "pt-1280",
            [
                "pede a paz",
                "pensa em retirar",
                "retirou o pedido",
                "mudou os termos",
            ],
        ),
        (
            "en",
            "en-1280",
            [
                "asks for peace",
                "may take back",
                "took back the request",
                "changed the terms",
            ],
        ),
    ] {
        for ((state, open_request, taken_back), title) in states.iter().zip(titles) {
            table(&mut s, today, *open_request, *taken_back);
            let home = user.join(format!("{name}-{state}"));
            let save = write_campaign(&home, &s, "Rio", "BRA");
            let mut h = harness(home, locale, egui::vec2(1280.0, 720.0));
            open(&mut h, save);
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(25));
                h.run_steps(1);
            }
            shot(&mut h, "peace-request", &format!("{state}-{name}"));
            assert!(
                h.query_all_by_label_contains(title).next().is_some(),
                "{state} {name}: no notice with {title:?}"
            );
            if open_request.is_some() && !taken_back {
                assert!(click_containing(&mut h, title));
                shot(&mut h, "peace-request", &format!("{state}-open-{name}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
