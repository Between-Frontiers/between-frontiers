//! Prints of the levers that left the "historical rule", with the switches of the player's game:
//! each delegated and taken, in both languages.
//! `cargo test -p bf-client --test shots_levers -- --ignored`; images in
//! `target/screenshots/levers/`.

#[path = "common/colonial_case.rs"]
mod colonial_case;
#[path = "common/lever_case.rs"]
mod lever_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/war_case.rs"]
mod war_case;

use egui_kittest::kittest::Queryable;
use lever_case::*;
use shots::{harness, open, root, shot, write_campaign};

const THEME: &str = "levers";

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_levers_by_folder() {
    let _env = rules_env::rules_env();
    // SAFETY: the only test of this binary; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let data = war_case::played(&root());
    let brazil = war_case::brazil_at_war(&data);
    let (britain, _) = colonial_case::malaya(&data);
    let user = std::env::temp_dir().join(format!("bf-shots-levers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (locale, width, height) in [
        ("pt-BR", 1280.0, 720.0),
        ("pt-BR", 1600.0, 900.0),
        ("en", 1280.0, 720.0),
        ("en", 1600.0, 900.0),
    ] {
        for (tag, s, levers) in [
            ("BRA", &brazil, &BRAZIL[..]),
            ("GBR", &britain, &BRITAIN[..]),
        ] {
            let end = format!("{locale}-{width}");
            let home = user.join(format!("{tag}-{end}"));
            let save = write_campaign(&home, s, "Alavancas", tag);
            let mut h = harness(home, locale, egui::vec2(width, height));
            open(&mut h, save);
            settle(&mut h);
            for (place, name) in levers {
                go(&mut h, *place);
                for take in [true, false] {
                    let label = button(&h, name, take);
                    h.get_all_by_label(&label)
                        .next()
                        .expect(&label)
                        .scroll_to_me();
                    settle(&mut h);
                    let state = if take { "folder" } else { "yours" };
                    shot(&mut h, THEME, &format!("{name}-{state}-{end}"));
                    press(&mut h, &label);
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
