//! Prints of the votes of a law and of the government in the house (switch `laws_need_votes`): the
//! law before it is proposed, the bill with a group open to a promise, and the Government folder
//! with a group out of the government open.
//! `cargo test -p bf-client --release --test shots_house -- --ignored`; images in
//! `target/screenshots/house/`.

#[path = "common/governing_case.rs"]
mod governing_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::house_view::{Chamber, Join};
use bf_i18n::Locale::{En, PtBr};
use bf_sim::game::GameCommand;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "house";
const RULES: &str = "banking_law,who_governs,law_takes_time,laws_need_votes";
const TAG: &str = "GBR";

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    h.run_steps(20);
}

/// Clicks the button whose name starts with `part`, brought into sight.
fn press(h: &mut H, part: &str) {
    let find = |h: &H, act: fn(&egui_kittest::Node<'_>)| {
        let starts = |n: &egui_kittest::Node<'_>| {
            // A plain label keeps its text in the value.
            let n = n.accesskit_node();
            (n.label().or_else(|| n.value())).is_some_and(|l| l.starts_with(part))
        };
        let button = by()
            .role(egui::accesskit::Role::Button)
            .label_contains(part);
        // The title of a fold is a label that takes the click.
        let found = (h.query_all(button).find(starts))
            .or_else(|| h.query_all(by().label_contains(part)).find(starts));
        act(&found.unwrap_or_else(|| panic!("no button {part:?}")));
    };
    find(h, |n| n.scroll_to_me());
    settle(h);
    find(h, |n| n.click());
    settle(h);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_votes_of_a_law_and_the_house() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let user = std::env::temp_dir().join(format!("bf-shots-house-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let switches = data.switches.with(RULES).expect("switches");
    let p = data.politics.as_deref().expect("politics");
    let insured = p.law("deposit_insurance").expect("the law");
    let mut s = session(TAG, Date::new(1926, 2, 1), switches);
    let rules = rules_of(switches);
    let setups = (
        rules.bills.as_deref().unwrap(),
        rules.governing.as_deref().unwrap(),
    );
    let c = (s.world().countries.iter())
        .position(|(_, c)| c.tag == TAG)
        .unwrap();
    for proposed in [false, true] {
        if proposed {
            s.submit(GameCommand::SetLaw {
                tag: TAG.into(),
                law: insured as u16,
            });
            while s.clock().date < Date::new(1926, 2, 5) {
                s.sim.step();
            }
            assert!(!s.world().bills.bills.is_empty(), "no bill on its way");
        }
        let now = s.clock().date;
        let house = Chamber::read(s.world(), p, setups, c, now).expect("a house");
        println!("{house:#?}");
        // Of the groups with something to be promised, the one that keeps the most votes from the
        // law, which the sheet lists first; and the first that would come in.
        let sides = house.sides(insured).expect("the votes of the law");
        let deal = house.deals.as_ref().and_then(|d| {
            (0..d.of.len())
                .filter(|g| d.of[*g].as_ref().is_ok_and(|o| !o.is_empty()))
                .max_by_key(|g| sides[*g].no + sides[*g].abstain)
        });
        let joins = |j: &Option<Join>| matches!(j, Some(Join::At(_)));
        let out = (house.joins.iter().position(joins))
            .or_else(|| house.joins.iter().position(Option::is_some));
        for (lang, w, hh, group, law) in [
            (PtBr, 1600.0, 900.0, "Bancos: ", "Garantia de depósitos"),
            (En, 1280.0, 720.0, "Banking: ", "Deposit insurance"),
        ] {
            let locale = lang.code();
            let i18n = bf_i18n::I18n::load(&root().join("assets/i18n"), lang).expect("texts");
            let name = |g: usize| i18n.tr(&format!("ig-{}", p.interest_groups[g].key));
            let home = user.join(format!("{locale}-{proposed}"));
            let save = write_campaign(&home, &s, "Votos", TAG);
            let mut h = harness(home, locale, egui::vec2(w, hh));
            open(&mut h, save);
            settle(&mut h);
            h.key_press(egui::Key::L);
            settle(&mut h);
            press(&mut h, group);
            press(&mut h, law);
            let step = if proposed { "2-bill" } else { "1-before" };
            shot(&mut h, THEME, &format!("{step}-{w}"));
            if let Some(g) = deal {
                press(&mut h, &format!("{} · ", name(g)));
                shot(&mut h, THEME, &format!("3-deal-{w}"));
            }
            if proposed {
                let home = user.join(format!("{locale}-folder"));
                let save = write_campaign(&home, &s, "Votos", TAG);
                let mut h = harness(home, locale, egui::vec2(w, hh));
                open(&mut h, save);
                settle(&mut h);
                governing_case::open_folder(&mut h);
                shot(&mut h, THEME, &format!("4-government-{w}"));
                if let Some(g) = out {
                    press(&mut h, &format!("{}: ", name(g)));
                    shot(&mut h, THEME, &format!("5-group-{w}"));
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

fn rules_of(switches: bf_sim::game::Switches) -> bf_sim::game::Rules {
    let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
    data.switches = switches;
    data.rules()
}
