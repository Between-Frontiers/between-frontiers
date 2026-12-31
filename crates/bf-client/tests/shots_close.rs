//! Prints and costs of the map up close: slopes, shallows, moving water and the closest zoom.
//! `cargo test -p bf-client --release --test shots_close -- --ignored`; images in
//! `target/screenshots/close/`. `BF_ONLY=portimao,alps` draws only some places.

#[path = "common/shots.rs"]
mod shots;

use bf_client::map::{Camera, lens::Lens};
use bf_client::settings::MapQuality;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "close";

type App<'a> = egui_kittest::Harness<'a, bf_client::App>;

fn settle(h: &mut App<'_>) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
    }
}

/// The texel of a place on the map's Miller projection.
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

fn look(h: &mut App<'_>, at: egui::Pos2, zoom: f32, quality: MapQuality) {
    let view = h.state_mut().shared.map_view.as_mut().expect("the map");
    view.camera = Some(Camera::at(at, zoom));
    view.quality = quality;
}

fn choose(h: &mut App<'_>, lens: Lens) {
    let shared = &mut h.state_mut().shared;
    if let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world) {
        bf_client::screens::lens_panel::choose(view, world, lens, 1925);
    }
}

fn game(name: &str, size: egui::Vec2) -> (App<'static>, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!("bf-close-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let switches = bf_sim::data::GameData::load(&root())
        .expect("game data")
        .switches;
    let s = session("GBR", Date::new(1925, 1, 8), switches);
    let save = write_campaign(&user, &s, "De perto", "GBR");
    let mut h = harness(user.clone(), "pt-BR", size);
    open(&mut h, save);
    settle(&mut h);
    (h, user)
}

const PLACES: [(&str, f64, f64, &[f32]); 8] = [
    ("portimao", -8.54, 37.13, &[12.0, 40.0, 80.0, 160.0]),
    ("alps", 7.9, 46.2, &[6.0, 12.0, 40.0, 160.0]),
    ("andes", -72.0, -13.3, &[12.0, 40.0]),
    ("aegean", 25.2, 37.3, &[12.0, 40.0]),
    ("nile-delta", 31.0, 31.3, &[12.0, 40.0]),
    ("lisbon", -9.2, 38.7, &[40.0, 160.0]),
    ("bavaria", 11.6, 48.2, &[40.0, 160.0]),
    ("europe", 8.0, 50.0, &[0.4, 1.0, 2.5]),
];

fn wanted(name: &str) -> bool {
    std::env::var("BF_ONLY").map_or(true, |o| o.split(',').any(|n| n == name))
}

#[test]
#[ignore = "draws pictures to be looked at"]
fn close() {
    let (mut h, user) = game("shots", egui::vec2(1920.0, 1080.0));
    for (name, lon, lat, zooms) in PLACES {
        if !wanted(name) {
            continue;
        }
        for &zoom in zooms {
            for (quality, tag) in [(MapQuality::Low, "low"), (MapQuality::High, "high")] {
                if zoom > 40.0 && quality == MapQuality::Low {
                    continue;
                }
                look(&mut h, texel(lon, lat), zoom, quality);
                settle(&mut h);
                shot(&mut h, THEME, &format!("{name}-{zoom}-{tag}"));
            }
        }
    }
    if wanted("lens") {
        choose(&mut h, Lens::Climate);
        for (quality, tag) in [(MapQuality::Low, "low"), (MapQuality::High, "high")] {
            for zoom in [6.0, 40.0] {
                look(&mut h, texel(7.9, 46.2), zoom, quality);
                settle(&mut h);
                shot(&mut h, THEME, &format!("lens-{zoom}-{tag}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// Four seconds of the water, picture by picture, for a video.
#[test]
#[ignore = "draws pictures to be looked at"]
fn water() {
    let (mut h, user) = game("water", egui::vec2(1280.0, 720.0));
    for zoom in [40.0, 160.0] {
        look(&mut h, texel(-8.54, 37.10), zoom, MapQuality::High);
        settle(&mut h);
        for i in 0..120 {
            // A step of the harness is longer than the water takes at once, a tenth of a second: ten
            // pictures make a second.
            h.run_steps(1);
            let image = h.render().expect("render");
            let dir = out_dir(THEME).join(format!("water-{zoom}"));
            std::fs::create_dir_all(&dir).unwrap();
            image.save(dir.join(format!("{i:03}.png"))).unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// The same map drawn at once and from the picture kept of it: nothing may jump when it stops.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_map_at_rest_is_the_map_moving() {
    let (mut h, user) = game("rest", egui::vec2(1280.0, 720.0));
    h.state_mut()
        .shared
        .map_view
        .as_mut()
        .expect("the map")
        .water = false;
    for (lon, lat, zoom) in [
        (-8.54, 37.13, 40.0),
        (-8.54, 37.13, 160.0),
        (8.0, 50.0, 2.5),
    ] {
        look(&mut h, texel(lon, lat), zoom, MapQuality::High);
        settle(&mut h);
        h.render().expect("render");
        h.run_steps(1);
        let rest = h.render().expect("render");
        // The palette counts as new: the next frame is drawn at once.
        let view = h.state_mut().shared.map_view.as_mut().expect("the map");
        let same = view.colours().to_vec();
        view.set_palette(same);
        h.run_steps(1);
        let moving = h.render().expect("render");
        let off = (rest.pixels().zip(moving.pixels()))
            .filter(|(a, b)| (0..3).any(|k| a.0[k].abs_diff(b.0[k]) > 6))
            .count();
        assert!(off * 1000 < rest.pixels().len(), "{off} pixels at {zoom}");
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// What a frame costs, the camera moving and at rest, by quality.
#[test]
#[ignore = "a measurement, not a check"]
fn close_cost() {
    let (mut h, user) = game("cost", egui::vec2(1920.0, 1080.0));
    let places = [
        ("Europe", 8.0, 50.0),
        ("Portimao", -8.54, 37.13),
        ("Alps", 7.9, 46.2),
    ];
    for (name, lon, lat) in places {
        for zoom in [1.0 / 6.0, 0.4, 1.0 / 0.6, 1.0 / 0.16, 40.0, 160.0] {
            if name != "Europe" && zoom < 6.0 {
                continue;
            }
            for quality in MapQuality::ALL {
                if quality == MapQuality::Low && zoom > 40.0 {
                    continue;
                }
                let mut line = format!("{name}, zoom {zoom:.2}, {quality:?}");
                for moving in [true, false] {
                    let mut times = Vec::new();
                    for i in 0..45 {
                        let step = if moving { i as f32 * 0.7 / zoom } else { 0.0 };
                        look(
                            &mut h,
                            texel(lon, lat) + egui::vec2(step, 0.0),
                            zoom,
                            quality,
                        );
                        let t = std::time::Instant::now();
                        h.run_steps(1);
                        h.render().expect("render");
                        // The first frames build the cities.
                        if i >= 15 {
                            times.push(t.elapsed().as_secs_f64() * 1e3);
                        }
                    }
                    times.sort_by(f64::total_cmp);
                    let way = if moving { "moving" } else { "still" };
                    line += &format!(", {way} {:.2} ms", times[times.len() / 2]);
                }
                println!("{line}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
