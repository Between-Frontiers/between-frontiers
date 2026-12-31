//! Prints of three folders in the one place they all share, with the rack beside them.
//! `cargo test -p bf-client --release --test shots_one_folder -- --ignored`; images in
//! `target/screenshots/one-folder/`.

#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use shots::*;

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn three_folders_in_one_place() {
    let user = std::env::temp_dir().join(format!("bf-shots-one-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let switches = bf_sim::data::GameData::load(&root())
        .expect("game data")
        .switches;
    let s = session("BRA", Date::new(1925, 3, 13), switches);
    for (size, tag) in [
        (egui::vec2(1280.0, 720.0), "1280"),
        (egui::vec2(1920.0, 1080.0), "1920"),
    ] {
        let home = user.join(tag);
        let save = write_campaign(&home, &s, "Pastas", "BRA");
        let mut h = harness(home, "pt-BR", size);
        open(&mut h, save);
        settle(&mut h);
        for (key, name) in [
            (egui::Key::Y, "1-populacao"),
            (egui::Key::R, "2-pesquisa"),
            (egui::Key::B, "3-orcamento"),
            (egui::Key::L, "4-leis"),
        ] {
            h.key_press(key);
            settle(&mut h);
            shot(&mut h, "one-folder", &format!("{name}-{tag}"));
        }
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::B);
        settle(&mut h);
        shot(&mut h, "one-folder", &format!("5-obras-{tag}"));
        // Moved partly off the screen, the pointer over the mark.
        let from = h.get_by_label("Mover a pasta").rect().center();
        let to = from + size * 0.35;
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        h.hover_at(from + size * 0.2);
        h.run_steps(1);
        h.hover_at(to);
        h.run_steps(1);
        h.drop_at(to);
        settle(&mut h);
        shot(&mut h, "one-folder", &format!("6-obras-movida-{tag}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
