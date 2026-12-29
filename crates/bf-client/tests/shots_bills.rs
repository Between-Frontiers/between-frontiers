//! Prints of the folder of the laws while laws take time (switch `law_takes_time`): a law with
//! its term before it is proposed, the bill on its way, another subject meanwhile, and Agendas.
//! `cargo test -p bf-client --release --test shots_bills -- --ignored`; images in
//! `target/screenshots/bills/`.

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
