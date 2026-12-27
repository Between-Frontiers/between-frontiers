//! Prints of the standard of 1925 in the forces tab (IA10): China, two months in.
//! `cargo test -p bf-client --release --test shots_standard -- --ignored`; images in
//! `target/screenshots/standard/`. Skipped without the local quality file of 1925.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/standard_case.rs"]
mod standard_case;

use bf_client::screens::forces;
use egui_kittest::kittest::Queryable;
use shots::*;

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn standard_of_1925() {
    if !standard_case::local(&root()) {
        return;
    }
    let env = rules_env::rules_env();
    env.set(standard_case::RULES);
    let user = std::env::temp_dir().join(format!("bf-shots-standard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = standard_case::china(&data);
    for (locale, size, name, home_army) in [
        (
            "pt-BR",
            egui::vec2(1600.0, 900.0),
            "pt",
            "Terra, na metrópole:",
        ),
        (
            "en",
            egui::vec2(1280.0, 720.0),
            "en-1280",
            "Land, in the metropole:",
        ),
    ] {
        let home = user.join(name);
        let save = write_campaign(&home, &s, "Padrão", "CHN");
        let mut h = harness(home.clone(), locale, size);
        open(&mut h, save);
        h.key_press(egui::Key::G);
        h.run_steps(4);
        forces::open_page(&h.ctx, forces::Page::Doctrine);
        h.key_press(egui::Key::T);
        h.run_steps(4);
        shot(&mut h, "standard", &format!("260-standard-{name}"));
        // The table: the standard beside the equipment held, of the origin and of each type.
        forces::open_page(&h.ctx, forces::Page::Strength);
        h.run_steps(4);
        shot(&mut h, "standard", &format!("261-table-{name}"));
        h.get_by_label_contains(home_army).click();
        h.run_steps(8);
        shot(&mut h, "standard", &format!("262-table-open-{name}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
