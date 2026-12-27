//! Prints of the map's lenses with their legends, and of the panels being arranged (F8): what a
//! change of colours must keep.
//! `cargo test -p bf-client --release --test shots_lenses -- --ignored`; images in
//! `target/screenshots/lenses/`.

#[path = "common/shots.rs"]
mod shots;

use bf_client::map::lens::Lens;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "lenses";

/// One lens of each kind.
const LENSES: [(&str, Lens); 14] = [
    ("political", Lens::Political),
    ("resource", Lens::Resource(0)),
    ("resource-3", Lens::Resource(3)),
    ("climate", Lens::Climate),
    ("farm", Lens::Farm(0)),
    ("local", Lens::Local(0)),
    ("sea", Lens::Sea),
    (
        "influence",
        Lens::Influence {
            issue: 0,
            on: false,
        },
    ),
    ("blocs", Lens::Blocs(0)),
    ("war", Lens::War),
    ("fronts", Lens::Fronts),
    ("gold", Lens::Gold),
    ("state", Lens::State(1)),
    ("theatres", Lens::Theatres),
];

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Britain in February 1926, as a campaign under `user`.
fn britain(user: &std::path::Path) -> bf_client::saves::Save {
    let _ = std::fs::remove_dir_all(user);
    let s = session(
        "GBR",
        Date::new(1926, 2, 1),
        bf_sim::data::GameData::load(&root())
            .expect("game data")
            .switches,
    );
    write_campaign(user, &s, "Lentes", "GBR")
}

/// Britain in February 1926, in Portuguese at 1600 × 900: one print for each kind of lens, with
/// the panel of lenses open; then the panels being arranged.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn every_lens() {
    let user = std::env::temp_dir().join(format!("bf-shots-lenses-{}", std::process::id()));
    let save = britain(&user);
    let mut h = harness(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, save);
    settle(&mut h);
    for (name, lens) in LENSES {
        let app = h.state_mut();
        app.shared.hud.layout.map_modes_open = true;
        if let (Some(view), Some(world)) = (&mut app.shared.map_view, &app.shared.world) {
            bf_client::screens::lens_panel::choose(view, world, lens, 1926);
        }
        settle(&mut h);
        shot(&mut h, THEME, &format!("277-{name}"));
    }
    h.state_mut().shared.hud.layout.map_modes_open = false;
    h.key_press(egui::Key::F8);
    settle(&mut h);
    shot(&mut h, THEME, "278-arranging");
    let _ = std::fs::remove_dir_all(&user);
}

/// What a frame costs in each lens, the camera moving, in milliseconds (the median):
/// `tools/bench/frame-cost.sh` runs it on the graphics card and keeps the record.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored --nocapture"]
fn lens_cost() {
    let user = std::env::temp_dir().join(format!("bf-lens-cost-{}", std::process::id()));
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
        let save = britain(&user);
        let mut h = harness(user.clone(), "pt-BR", size);
        open(&mut h, save);
        settle(&mut h);
        // Middle of the map in texels: the world, then Central Europe closer and closer.
        for (what, at, texels) in [
            ("world", egui::pos2(4550.0, 1900.0), 6.0),
            ("Europe", egui::pos2(4400.0, 1330.0), 2.5),
            ("Europe", egui::pos2(4400.0, 1330.0), 0.6),
            ("Europe", egui::pos2(4400.0, 1330.0), 0.16),
        ] {
            // In turns, each first in its round, so that a busy machine weighs on all. The first
            // round only warms up: the sea routes and the ground come from other threads.
            let mut times = LENSES.map(|_| Vec::new());
            for round in 0..5 {
                for turn in 0..LENSES.len() {
                    let i = (round + turn) % LENSES.len();
                    let shared = &mut h.state_mut().shared;
                    if let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world) {
                        bf_client::screens::lens_panel::choose(view, world, LENSES[i].1, 1926);
                    }
                    for frame in 0..12 {
                        let view = h.state_mut().shared.map_view.as_mut().unwrap();
                        let at = at + egui::vec2(frame as f32 * 2.0 * texels, 0.0);
                        view.camera.as_mut().unwrap().look_at(at, 1.0 / texels);
                        let t = std::time::Instant::now();
                        h.run_steps(1);
                        h.render().expect("render");
                        if round > 0 && frame >= 2 {
                            times[i].push(t.elapsed().as_secs_f64() * 1e3);
                        }
                    }
                }
            }
            // What was measured, for the reader of the numbers.
            shot(&mut h, THEME, &format!("cost-{what}-{texels}-{}", size.x));
            for (i, mut t) in times.into_iter().enumerate() {
                t.sort_by(f64::total_cmp);
                println!(
                    "{what}, {texels} texels per pixel, {}, {}: {:.2} ms",
                    size.x,
                    LENSES[i].0,
                    t[t.len() / 2]
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
