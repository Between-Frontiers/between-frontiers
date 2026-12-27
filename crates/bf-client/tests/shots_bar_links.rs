//! Prints of the bar's figures as links: the tip that says where the click leads, and the
//! windows two of them open.
//! `cargo test -p bf-client --release --test shots_bar_links -- --ignored`; images in
//! `target/screenshots/bar/`.

#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "bar";

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_figures_as_links() {
    let user = std::env::temp_dir().join(format!("bf-shots-bar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let s = session(
        "GBR",
        Date::new(1926, 2, 1),
        bf_sim::data::GameData::load(&root())
            .expect("game data")
            .switches,
    );
    for (locale, size, tag, names) in [
        (
            "pt-BR",
            egui::vec2(1600.0, 900.0),
            "pt",
            ["Alfabetização: ", "PIB per capita: "],
        ),
        (
            "en",
            egui::vec2(1280.0, 720.0),
            "en-1280",
            ["Literacy: ", "GDP per capita: "],
        ),
    ] {
        let home = user.join(tag);
        let save = write_campaign(&home, &s, "Barra", "GBR");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        for (n, name) in names.iter().enumerate() {
            let at = h
                .query_all(egui_kittest::kittest::by().label_contains(name))
                .next()
                .unwrap_or_else(|| panic!("no {name}"))
                .rect()
                .center();
            h.event(egui::Event::PointerMoved(at));
            settle(&mut h);
            let first = 306 + 2 * n;
            shot(&mut h, THEME, &format!("{first}-bar-tip-{tag}"));
            assert!(click_containing(&mut h, name));
            settle(&mut h);
            shot(&mut h, THEME, &format!("{}-bar-opened-{tag}", first + 1));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
