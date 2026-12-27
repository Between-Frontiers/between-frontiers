//! The sound's volumes on the settings screen, at 1280 and 1920.
//!
//!   cargo test -p bf-client --test shots_sound -- --ignored --nocapture

#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::Queryable;
use shots::{harness, shot};

#[test]
#[ignore = "writes prints"]
fn the_volumes() {
    let user = std::env::temp_dir().join(format!("bf-shots-sound-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (locale, w, height, settings, last) in [
        ("pt-BR", 1920.0, 1080.0, "Configurações", "Mudo"),
        ("en", 1280.0, 720.0, "Settings", "Mute"),
    ] {
        let mut h = harness(user.join(locale), locale, egui::vec2(w, height));
        h.run_steps(4);
        h.get_by_label(settings).click();
        h.run_steps(6);
        h.get_by_label(last).scroll_to_me();
        shot(&mut h, "sound", &format!("volumes-{w}-{locale}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
