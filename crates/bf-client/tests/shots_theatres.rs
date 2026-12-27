//! Prints of the theatres' lens from afar and up close, in Portuguese at 1280 × 720 and
//! 1920 × 1080, and what it costs a frame.
//! `cargo test -p bf-client --release --test shots_theatres -- --ignored --exact the_theatres`;
//! images in `target/screenshots/theatres/`.

#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/shots.rs"]
mod shots;

use bf_client::map::lens::Lens;
use bf_client::screens::lens_panel::choose;
use laplace_schelling::calendar::Date;
use pick_case::H;
use shots::{harness, root, shot};

fn texel(lon: f64, lat: f64) -> egui::Pos2 {
    let per_radian = 8192.0 / std::f64::consts::TAU;
    let y = |lat: f64| {
        1.25 * (std::f64::consts::FRAC_PI_4 + 0.4 * lat.to_radians())
            .tan()
            .ln()
    };
    egui::pos2(
        ((lon + 180.0).to_radians() * per_radian) as f32,
        ((y(84.0) - y(lat)) * per_radian) as f32,
    )
}

/// Britain in January 1925 at both sizes.
fn each_size(theme: &str, mut run: impl FnMut(&mut H, u32)) {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let mut session = bf_sim::game::Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    session.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: "GBR".into() });
    session.sim.run_until(Date::new(1925, 1, 3));
    let user = std::env::temp_dir().join(format!("bf-{theme}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (size, name) in [
        (egui::vec2(1280.0, 720.0), 1280),
        (egui::vec2(1920.0, 1080.0), 1920),
    ] {
        let home = user.join(name.to_string());
        let mut h = harness(home.clone(), "pt-BR", size);
        pick_case::open(&mut h, &home, &session, "GBR");
        pick_case::game_mut(&mut h).select(None);
        run(&mut h, name);
    }
    let _ = std::fs::remove_dir_all(&user);
}

fn set(h: &mut H, lens: Lens, chosen: Option<&str>) {
    let shared = &mut h.state_mut().shared;
    let (view, world) = (shared.map_view.as_mut(), shared.world.as_ref());
    let (view, world) = (view.unwrap(), world.unwrap());
    if view.lens != lens {
        choose(view, world, lens, 1925);
    }
    let list = &world.theatres.as_deref().expect("the theatres").list;
    view.selected_theatre =
        chosen.map(|key| list.iter().position(|(k, _)| k == key).unwrap() as u8);
}

fn look(h: &mut H, at: egui::Pos2, texels: f32) {
    let v = h.state_mut().shared.map_view.as_mut().unwrap();
    v.camera.as_mut().unwrap().look_at(at, 1.0 / texels);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_theatres() {
    each_size("shots-theatres", |h, size| {
        for (name, lon, lat, texels, chosen, panel) in [
            ("world", 20.0, 25.0, 6.0, None, false),
            ("world-legend", 20.0, 25.0, 6.0, None, true),
            ("europe-far", 20.0, 48.0, 2.5, None, false),
            ("europe-near", 28.0, 42.0, 0.6, None, false),
            ("urals-far", 75.0, 55.0, 3.0, None, false),
            ("urals-near", 59.0, 55.0, 0.6, None, false),
            ("pacific-far", 160.0, -12.0, 3.0, None, false),
            ("pacific-near", 141.0, -5.0, 0.6, None, false),
            ("chosen-far", 60.0, 50.0, 3.0, Some("central_asia"), false),
            ("chosen-near", 59.0, 55.0, 0.6, Some("central_asia"), false),
        ] {
            h.state_mut().shared.hud.layout.map_modes_open = panel;
            set(h, Lens::Theatres, chosen);
            look(h, texel(lon, lat), texels);
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(25));
                h.run_steps(1);
            }
            shot(h, "theatres", &format!("{name}-{size}"));
        }
    });
}

/// What a frame costs, the camera moving, in the order of `cases`: the political map, another lens
/// with the names and without, the theatres with the names and without, and one theatre chosen: `--ignored --nocapture --exact theatres_cost`.
#[test]
#[ignore = "a measure, for an idle machine with a GPU"]
fn theatres_cost() {
    let cases = [
        (Lens::Political, None, true),
        (Lens::Climate, None, true),
        (Lens::Climate, None, false),
        (Lens::Theatres, None, true),
        (Lens::Theatres, None, false),
        (Lens::Theatres, Some("central_asia"), true),
    ];
    each_size("theatres-cost", |h, size| {
        for (what, lon, lat, texels) in [
            ("the world", 20.0, 25.0, 6.0),
            ("the Urals from afar", 75.0, 55.0, 3.0),
            ("the Urals up close", 59.0, 55.0, 0.6),
            ("the Balkans up close", 28.0, 42.0, 0.3),
        ] {
            let at = texel(lon, lat);
            // In turns, each first in its round, so that a busy machine weighs on all.
            let mut times = cases.map(|_| Vec::new());
            for round in 0..7 {
                for turn in 0..cases.len() {
                    let case = (round + turn) % cases.len();
                    set(h, cases[case].0, cases[case].1);
                    h.state_mut().shared.map_view.as_mut().unwrap().show_labels = cases[case].2;
                    for i in 0..14 {
                        look(h, at + egui::vec2(i as f32 * 2.0 * texels, 0.0), texels);
                        let t = std::time::Instant::now();
                        h.run_steps(1);
                        h.render().expect("render");
                        if round > 0 && i >= 2 {
                            times[case].push(t.elapsed().as_secs_f64() * 1e3);
                        }
                    }
                }
            }
            let middle = times.map(|mut t| {
                t.sort_by(f64::total_cmp);
                t[t.len() / 2]
            });
            println!("{what}, {size}, {texels} texels per pixel: {middle:.2?}");
        }
    });
}
