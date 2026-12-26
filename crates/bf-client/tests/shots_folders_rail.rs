//! Prints of the government's folders in their rack: closed, and one open at three sizes.
//! `cargo test -p bf-client --release --test shots_folders_rail -- --ignored`; images in
//! `target/screenshots/folders/`.

#[path = "common/shots.rs"]
mod shots;

use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "folders";

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_rack_and_its_folders() {
    let user = std::env::temp_dir().join(format!("bf-shots-folders-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let s = session(
        "GBR",
        Date::new(1926, 2, 1),
        bf_sim::data::GameData::load(&root())
            .expect("game data")
            .switches,
    );
    for (locale, size, tag, prints) in [
        (
            "pt-BR",
            egui::vec2(1600.0, 900.0),
            "pt",
            vec![(None, "540-rack"), (Some(egui::Key::M), "541-forces")],
        ),
        (
            "en",
            egui::vec2(1280.0, 720.0),
            "en-1280",
            vec![(Some(egui::Key::L), "542-laws")],
        ),
        (
            "pt-BR",
            egui::vec2(960.0, 540.0),
            "pt-960",
            vec![(Some(egui::Key::B), "543-budget")],
        ),
    ] {
        let home = user.join(tag);
        let save = write_campaign(&home, &s, "Pastas", "GBR");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        for (key, name) in prints {
            if let Some(key) = key {
                h.key_press(key);
                settle(&mut h);
            }
            shot(&mut h, THEME, &format!("{name}-{tag}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
