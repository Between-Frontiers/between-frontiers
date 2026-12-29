//! Prints of the army by theatre, in the Defence folder, with the rules the player's own game
//! opens with: Britain at peace and Brazil at war with Uruguay.
//! `cargo test -p bf-client --release --test shots_contingents -- --ignored`; images in
//! `target/screenshots/contingents/`.

#[path = "common/shots.rs"]
mod shots;

#[path = "common/war_case.rs"]
mod case;

use bf_sim::game::{GameCommand, Session};
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "contingents";

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn press(h: &mut H, part: &str) {
    if let Some(n) = h.query_all(by().label_contains(part)).next() {
        n.scroll_to_me();
    }
    settle(h);
    assert!(click_containing(h, part), "no {part}");
    h.event(egui::Event::PointerGone);
    settle(h);
}

/// `423-peace-*` closed, `424-*` a theatre marked, `425-*` joined and cut, `426-*` being named,
/// `427-front-*` those on a front.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn by_theatre() {
    let user = std::env::temp_dir().join(format!("bf-shots-theatres-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let d = case::played(&root());
    let names = bf_sim::data::GameData::profile(&root().join("data"), "play").expect("play");
    // SAFETY: the only test of this binary; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("BF_RULES", &names) };
    let start = Date::new(1925, 1, 1);
    let mut peace = Session::new(d.new_world(), 7, start, 1, Some(d.rules()));
    peace.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    peace.sim.run_until(Date::new(1925, 2, 2));
    let war = case::brazil_at_war(&d);
    for (size, name) in [
        (egui::vec2(1920.0, 1080.0), "pt"),
        (egui::vec2(1280.0, 720.0), "pt-1280"),
    ] {
        let folder = |s: &Session, tag: &str| {
            let home = user.join(format!("{tag}-{name}"));
            let save = write_campaign(&home, s, "Contingentes", tag);
            let mut h = harness(home, "pt-BR", size);
            open(&mut h, save);
            settle(&mut h);
            for key in [egui::Key::G, egui::Key::T] {
                h.key_press(key);
                settle(&mut h);
            }
            h
        };
        let mut h = folder(&peace, "GBR");
        shot(&mut h, THEME, &format!("423-by-type-{name}"));
        press(&mut h, "Por teatro");
        shot(&mut h, THEME, &format!("423-peace-{name}"));
        press(&mut h, "Marcar todos: Europa");
        press(&mut h, "Europa: ");
        shot(&mut h, THEME, &format!("424-marked-{name}"));
        press(&mut h, "Juntar");
        shot(&mut h, THEME, &format!("425-joined-{name}"));
        press(&mut h, "Dividir em 2");
        shot(&mut h, THEME, &format!("425-cut-{name}"));
        press(&mut h, "Nº ");
        press(&mut h, "Dar nome");
        h.event(egui::Event::Text("Força Expedicionária".into()));
        settle(&mut h);
        shot(&mut h, THEME, &format!("426-naming-{name}"));
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        shot(&mut h, THEME, &format!("426-named-{name}"));
        let mut h = folder(&war, "BRA");
        press(&mut h, "Por teatro");
        press(&mut h, "Marcar todos: ");
        shot(&mut h, THEME, &format!("427-front-{name}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
