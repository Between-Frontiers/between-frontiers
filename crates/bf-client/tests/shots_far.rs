//! Prints of the pointer on France: from afar the country is selected and named, up close the
//! state, its border lit. In Portuguese at 1280 × 720 and 1920 × 1080.
//! `cargo test -p bf-client --release --test shots_far -- --ignored --exact the_pointer_far_and_near`; images in
//! `target/screenshots/far/`.

#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/shots.rs"]
mod shots;

use bf_client::map::lens::Lens;
use bf_client::screens::Screen;
use egui::{Event, PointerButton};
use laplace_schelling::calendar::Date;
use pick_case::{button, inside, view};
use shots::{harness, root, shot};

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_pointer_far_and_near() {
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
    let user = std::env::temp_dir().join(format!("bf-shots-far-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (size, name) in [
        (egui::vec2(1280.0, 720.0), "1280"),
        (egui::vec2(1920.0, 1080.0), "1920"),
    ] {
        let home = user.join(name);
        let mut h = harness(home.clone(), "pt-BR", size);
        pick_case::open(&mut h, &home, &session, "GBR");
        // By the bitmap at 1 texel per pixel and beyond, by the outlines closer; Denmark's has a
        // coast, Switzerland is pale.
        for (n, what, tag, texels, lens) in [
            ("546", "far", "FRA", 2.5, Lens::Political),
            ("547", "near", "FRA", 1.0, Lens::Political),
            ("547b", "closer", "FRA", 0.35, Lens::Political),
            ("547c", "coast", "DEN", 0.2, Lens::Political),
            ("547d", "pale", "CHE", 0.2, Lens::Political),
            ("547e", "lens", "FRA", 0.35, Lens::Climate),
            ("547f", "lens-bitmap", "FRA", 1.5, Lens::Climate),
        ] {
            let state = {
                let world = h.state().shared.world.as_ref().unwrap();
                world.states_of(tag)[0].def.id
            };
            let texel = inside(&h, state);
            let rect = h.ctx.content_rect();
            let v = h.state_mut().shared.map_view.as_mut().unwrap();
            v.lens = lens;
            v.camera.as_mut().unwrap().look_at(texel, 1.0 / texels);
            h.run_steps(2);
            let at = view(&h).1.to_screen(rect, texel);
            h.event(Event::PointerMoved(at));
            h.run_steps(2);
            button(&mut h, at, PointerButton::Primary, true);
            button(&mut h, at, PointerButton::Primary, false);
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(25));
                h.run_steps(1);
            }
            shot(&mut h, "far", &format!("{n}-{what}-{name}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// What a frame costs with a state's border lit and with only its country selected, each with its
/// own panel, the camera moving: `--ignored --nocapture --exact glow_cost`.
#[test]
#[ignore = "a measure, for an idle machine with a GPU"]
fn glow_cost() {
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
    let user = std::env::temp_dir().join(format!("bf-glow-cost-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
        let home = user.join(format!("{}", size.x));
        let mut h = harness(home.clone(), "pt-BR", size);
        pick_case::open(&mut h, &home, &session, "GBR");
        // Alsace, and the widest state of the world, which fills the screen.
        let (alsace, widest) = {
            let shared = &h.state().shared;
            let (world, map) = (shared.world.as_ref().unwrap(), shared.map.as_ref().unwrap());
            let mut texels = std::collections::BTreeMap::new();
            for id in &map.ids {
                *texels.entry(map.state_of[usize::from(*id)]).or_insert(0u32) += 1;
            }
            let owned = |s: &usize| world.states[*s].owner.is_some();
            let size = |s: &usize| texels.get(&world.states[*s].def.id).copied();
            let widest = (0..world.states.len()).filter(owned).max_by_key(size);
            let france = world.countries.iter().find(|c| c.tag() == "FRA").unwrap();
            (france.states[0], widest.unwrap())
        };
        for (what, state, texels) in [
            ("Alsace", alsace, 2.0),
            ("Alsace", alsace, 1.0),
            ("Alsace", alsace, 0.35),
            ("Alsace", alsace, 0.1),
            ("the widest", widest, 1.0),
            ("the widest", widest, 0.35),
        ] {
            let (country, id) = {
                let s = &h.state().shared.world.as_ref().unwrap().states[state];
                (s.owner.unwrap(), s.def.id)
            };
            let texel = inside(&h, id);
            // In turns, each first in every other round, so that a busy machine weighs on both.
            let mut times = [Vec::new(), Vec::new()];
            for round in 0..5 {
                for lit in [round % 2, 1 - round % 2] {
                    let app = h.state_mut();
                    let (Screen::Game(g), Some(world)) = (&mut app.screen, &app.shared.world)
                    else {
                        panic!("not in a campaign")
                    };
                    if lit == 1 {
                        g.select_state(world, state);
                    } else {
                        g.select(Some(country));
                    }
                    for i in 0..14 {
                        let v = h.state_mut().shared.map_view.as_mut().unwrap();
                        let step = egui::vec2(i as f32 * 2.0 * texels, 0.0);
                        v.camera
                            .as_mut()
                            .unwrap()
                            .look_at(texel + step, 1.0 / texels);
                        let t = std::time::Instant::now();
                        h.run_steps(1);
                        h.render().expect("render");
                        if round > 0 && i >= 2 {
                            times[lit].push(t.elapsed().as_secs_f64() * 1e3);
                        }
                    }
                }
            }
            let [country, state] = times.map(|mut t| {
                t.sort_by(f64::total_cmp);
                t[t.len() / 2]
            });
            println!(
                "{what}, {} x {}, {texels} texels per pixel: country {country:.2} ms, state {state:.2} ms, {:+.2}",
                size.x,
                size.y,
                state - country
            );
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
