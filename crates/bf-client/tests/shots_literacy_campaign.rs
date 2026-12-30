//! Prints of the literacy campaign in the Agendas and of its line in the budget, with the rules
//! the game opens with.
//! `cargo test -p bf-client --release --test shots_literacy_campaign -- --ignored`; images in
//! `target/screenshots/literacy-campaign/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use egui_kittest::kittest::Queryable;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "literacy-campaign";

type Shown = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut Shown) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn press(h: &mut Shown, label: &str) {
    h.query_all_by_label(label)
        .next()
        .expect(label)
        .scroll_to_me();
    settle(h);
    h.query_all_by_label(label).next().expect(label).click();
    settle(h);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_campaign() {
    let env = rules_env::rules_env();
    let data = root().join("data");
    env.set(&bf_sim::data::GameData::profile(&data, "play").expect("the play profile"));
    let switches = bf_sim::data::GameData::switches_in(&data).expect("switches");
    let user = std::env::temp_dir().join(format!("bf-shots-literacy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut s = session("BRA", Date::new(1925, 5, 6), switches);
    let ci = (s.world().countries.iter())
        .position(|(_, c)| c.tag == "BRA")
        .expect("Brazil");
    for (state, mark) in [("offer", 0), ("under-way", 5), ("third-year", 3)] {
        let w = s.sim.world_mut();
        w.education.campaigns[ci] = mark;
        // The third year has two school years behind it.
        for (r, e) in w.econ.regions.iter().zip(&mut w.education.regions) {
            if usize::from(r.market) == ci {
                e.campaign = if mark == 3 { r.population() / 60 } else { 0 };
            }
        }
        for (locale, size, tag, title) in [
            (
                "pt-BR",
                egui::vec2(1600.0, 900.0),
                "pt-1600",
                "Campanha de alfabetização de adultos",
            ),
            (
                "pt-BR",
                egui::vec2(1280.0, 720.0),
                "pt-1280",
                "Campanha de alfabetização de adultos",
            ),
            (
                "en",
                egui::vec2(1280.0, 720.0),
                "en-1280",
                "Adult literacy campaign",
            ),
        ] {
            let home = user.join(format!("{state}-{tag}"));
            let save = write_campaign(&home, &s, "Leitura", "BRA");
            let mut h = harness(home, locale, size);
            open(&mut h, save);
            settle(&mut h);
            h.key_press(egui::Key::J);
            settle(&mut h);
            press(&mut h, title);
            shot(&mut h, THEME, &format!("440-{state}-{tag}"));
            if locale != "pt-BR" {
                continue;
            }
            if mark == 0 {
                press(&mut h, "Começar campanha…");
                shot(&mut h, THEME, &format!("441-confirm-{tag}"));
            } else {
                h.key_press(egui::Key::Escape);
                settle(&mut h);
                h.key_press(egui::Key::B);
                settle(&mut h);
                let link = h.query_all_by_label("Abrir nas Agendas").next();
                link.expect("the way to the Agendas").scroll_to_me();
                settle(&mut h);
                shot(&mut h, THEME, &format!("442-budget-{state}-{tag}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
