//! Prints of the power lines (switch `power_lines`): the lens of the systems from afar and up
//! close, and the lines beside the railways on the political map; and what a frame of them costs.
//! `BF_RULES=power_lines cargo test -p bf-client --release --test shots_power_lines -- --ignored`;
//! images in `target/screenshots/power-lines/`.

#[path = "common/shots.rs"]
mod shots;

use bf_client::map::lens::Lens;
use bf_client::power_view::Standing;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "power-lines";
const YEAR: i32 = 1934;

type Game<'a> = egui_kittest::Harness<'a, bf_client::App>;

fn settle(h: &mut Game<'_>) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn set(h: &mut Game<'_>, lens: Lens) {
    let shared = &mut h.state_mut().shared;
    if let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world) {
        bf_client::screens::lens_panel::choose(view, world, lens, YEAR);
    }
}

fn look(h: &mut Game<'_>, at: egui::Pos2, zoom: f32) {
    let view = h.state_mut().shared.map_view.as_mut().unwrap();
    view.camera.as_mut().unwrap().look_at(at, zoom);
}

/// Germany in January 1934, by when many countries have lines.
#[test]
#[ignore = "needs a GPU, the generated map and BF_RULES=power_lines; run with --ignored"]
fn the_lines_and_their_systems() {
    let user = std::env::temp_dir().join(format!("bf-shots-power-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let switches = (bf_sim::data::GameData::load(&root()).expect("game data")).switches;
    assert!(switches.power_lines, "run with BF_RULES=power_lines");
    let s = session("GER", Date::new(YEAR, 1, 2), switches);
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
        let save = write_campaign(&user, &s, "Linhas", "GER");
        let mut h = harness(user.clone(), "pt-BR", size);
        open(&mut h, save);
        settle(&mut h);
        let world = h.state_mut().shared.world.as_ref().unwrap();
        let view = world.live_power.clone().expect("the lines");
        let many = |s: Standing| view.lines.iter().filter(|l| l.standing == s).count();
        println!(
            "{} systems, largest {:?} states; {} working, {} full, {} stopped, {} going up",
            view.systems.len(),
            view.systems.iter().map(|s| s.states.len()).max(),
            many(Standing::Working),
            many(Standing::Full),
            many(Standing::Stopped),
            many(Standing::GoingUp),
        );
        assert!(!view.lines.is_empty());
        let open = |h: &mut Game<'_>, on| h.state_mut().shared.hud.layout.map_modes_open = on;
        // Middle of the map in texels, and pixels per texel.
        for (what, lens, legend, at, zoom) in [
            ("world", Lens::Systems, true, (4550.0, 1900.0), 0.17),
            ("europe", Lens::Systems, true, (4400.0, 1330.0), 0.9),
            ("germany", Lens::Systems, false, (4400.0, 1330.0), 3.0),
            ("close", Lens::Systems, false, (4400.0, 1330.0), 9.0),
            (
                "close-political",
                Lens::Political,
                false,
                (4400.0, 1330.0),
                9.0,
            ),
            ("america", Lens::Systems, false, (2300.0, 1600.0), 1.2),
        ] {
            open(&mut h, legend);
            set(&mut h, lens);
            look(&mut h, egui::pos2(at.0, at.1), zoom);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{what}-{}", size.x));
        }
        // The cost, with and without the lines in turns, the camera moving.
        for (what, lens, zoom) in [
            ("systems", Lens::Systems, 0.17),
            ("systems", Lens::Systems, 0.9),
            ("systems", Lens::Systems, 6.0),
            ("political", Lens::Political, 6.0),
        ] {
            open(&mut h, false);
            set(&mut h, lens);
            let mut times = [Vec::new(), Vec::new()];
            for round in 0..12 {
                let hidden = round % 2;
                (h.state_mut().shared.map_view.as_mut().unwrap().wires).hidden = hidden == 1;
                for frame in 0..12 {
                    let at = egui::pos2(4400.0 + frame as f32 * 2.0 / zoom, 1330.0);
                    look(&mut h, at, zoom);
                    let t = std::time::Instant::now();
                    h.run_steps(1);
                    h.render().expect("render");
                    // The first rounds only warm up.
                    if round > 1 && frame >= 2 {
                        times[hidden].push(t.elapsed().as_secs_f64() * 1e3);
                    }
                }
            }
            let [with, without] = times.map(|mut t| {
                t.sort_by(f64::total_cmp);
                t[t.len() / 2]
            });
            println!(
                "{} {what} zoom {zoom}: {with:.2} ms, {without:.2} without, {:+.2}",
                size.x,
                with - without
            );
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
