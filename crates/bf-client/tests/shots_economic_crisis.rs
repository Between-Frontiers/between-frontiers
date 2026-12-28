//! Prints of the economic crisis: the notice of the month it opens, and its entry in the journal
//! from top to bottom. The crisis is written by hand in the save.
//! `cargo test -p bf-client --release --test shots_economic_crisis -- --ignored`; images in
//! `target/screenshots/economic-crisis/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_sim::slump::{OpenSlump, Slump};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "economic-crisis";
const RULES: &str = "payments_settle,gold_standard,confidence,banking_law";

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// The United States in February 1926 with the three signs lit. Portuguese at
/// 1600 × 900, English at 1280 × 720.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn notice_and_entry() {
    let rules = rules_env::rules_env();
    let user = std::env::temp_dir().join(format!("bf-shots-slump-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let shipped = bf_sim::data::GameData::load(&root())
        .expect("game data")
        .switches;
    let day = Date::new(1926, 2, 1);
    let mut s = session("USA", day, shipped.with(RULES).expect("switches"));
    let w = s.sim.world_mut();
    let usa = (w.countries.iter().position(|(_, c)| c.tag == "USA")).expect("USA");
    let mut countries = vec![Slump::default(); w.econ.markets.len()];
    countries[usa] = Slump {
        drop: 90,
        fall: 310,
        weak: 4,
        jobless: Fixed::from_ratio(14, 100),
        lit: [true; 3],
        open: Some(OpenSlump {
            since: day,
            opened_by: [true; 3],
            jobless: Fixed::from_ratio(6, 100),
            calm: 0,
        }),
        ..Slump::default()
    };
    w.slump.countries = countries;
    rules.set(RULES);
    for (locale, size, tag, title, gold) in [
        (
            "pt-BR",
            egui::vec2(1600.0, 900.0),
            "pt",
            "Crise econômica",
            "Decidir sobre o padrão-ouro",
        ),
        (
            "en",
            egui::vec2(1280.0, 720.0),
            "en-1280",
            "Economic crisis",
            "Decide on the gold standard",
        ),
    ] {
        let home = user.join(tag);
        let save = write_campaign(&home, &s, "Crise", "USA");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        shot(&mut h, THEME, &format!("1-notice-{tag}"));
        assert!(
            click_containing(&mut h, title),
            "the notice opens the entry"
        );
        settle(&mut h);
        shot(&mut h, THEME, &format!("2-entry-{tag}"));
        for n in 3..6 {
            h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::PageDown);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{n}-entry-{tag}"));
        }
        assert!(
            click_containing(&mut h, gold),
            "the gold standard's decision"
        );
        settle(&mut h);
        shot(&mut h, THEME, &format!("6-gold-{tag}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
