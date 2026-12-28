//! Prints of the power lines (switch `power_lines`): the lens of the systems from afar and up
//! close, and the lines beside the railways on the political map; and what a frame of them costs.
//! `BF_PROFILE=play cargo test -p bf-client --release --test shots_power_lines -- --ignored`;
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

/// Asks the pointer to stand on a point of the map, in texels.
fn point_at(h: &mut Game<'_>, at: egui::Pos2) -> egui::Pos2 {
    let screen = h.ctx.content_rect();
    let view = h.state_mut().shared.map_view.as_ref().unwrap();
    let pos = view.camera.as_ref().unwrap().to_screen(screen, at);
    h.hover_at(pos);
    settle(h);
    pos
}

fn snapshot(h: &Game<'_>) -> bf_client::sim::Snapshot {
    match &h.state().screen {
        bf_client::screens::Screen::Game(g) => g.snapshot(),
        _ => panic!("no game on the screen"),
    }
}

fn click_at(h: &mut Game<'_>, at: egui::Pos2) {
    let pos = point_at(h, at);
    h.drag_at(pos);
    h.run_steps(1);
    h.drop_at(pos);
    settle(h);
}

/// A staged world of 1934: Germany with one line cut by the border, one going up over a state
/// without a line, one asked for on the map; the tips; the lens with the rule off.
#[test]
#[ignore = "needs a GPU, the generated map and BF_PROFILE=play; run with --ignored"]
fn the_marks_and_the_choice_on_the_map() {
    use bf_sim::econ::power_lines::{Line, LineWork};
    use laplace_schelling::Fixed;
    let user = std::env::temp_dir().join(format!("bf-shots-power-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    assert!(data.switches.power_lines, "run with BF_PROFILE=play");
    let mut s = session("GER", Date::new(YEAR, 1, 2), data.switches);
    let w = s.sim.world_mut();
    let ger = (w.countries.iter())
        .position(|(_, c)| c.tag == "GER")
        .unwrap() as u16;
    let regions = &w.econ.regions;
    let of_state: std::collections::BTreeMap<u16, u32> = (regions.iter().enumerate())
        .map(|(i, r)| (r.state, i as u32))
        .collect();
    let near = |home: bool| -> Vec<(u32, u32)> {
        (regions.iter().enumerate())
            .filter(|(_, r)| r.market == ger)
            .flat_map(|(i, r)| {
                let beside = data.border_rules.neighbours.get(&r.state);
                (beside.into_iter().flatten())
                    .filter_map(|n| of_state.get(n))
                    .map(move |&n| (i as u32, n))
            })
            .filter(|&(_, n)| (regions[n as usize].market == ger) == home)
            .filter(|&(i, n)| !home || i < n)
            .collect()
    };
    let (home, abroad) = (near(true), near(false));
    let power = &mut w.power_lines;
    // The line over the border, and all of one state's lines gone: another goes up to it.
    let (a, b) = abroad[abroad.len() / 2];
    let cut = (a.min(b), a.max(b));
    let (from, to) = *(home.iter().find(|p| p.0 != a && p.1 != a)).expect("two states");
    power
        .lines
        .retain(|l| ![l.a, l.b].contains(&to) && (l.a, l.b) != cut);
    power.works.retain(|w| ![w.a, w.b].contains(&to));
    let line = Line {
        a: cut.0,
        b: cut.1,
        class: 0,
        circuits: 1,
        flow: Fixed::ZERO,
    };
    power.lines.push(line);
    power.lines.sort_by_key(|l| (l.a, l.b));
    power.works.push(LineWork {
        a: from,
        b: to,
        class: 0,
        circuits: 2,
        to,
        load: Fixed::from_int(2000),
        public: true,
        points: Fixed::from_int(100),
        left: Fixed::from_int(60),
    });
    let state = |r: u32| usize::from(regions_state(&s, r)) - 1;
    let (cut, up) = ([state(cut.0), state(cut.1)], [state(from), state(to)]);
    for (locale, size) in [
        ("pt-BR", egui::vec2(1280.0, 720.0)),
        ("pt-BR", egui::vec2(1920.0, 1080.0)),
        ("en", egui::vec2(1280.0, 720.0)),
    ] {
        let home = user.join(format!("{locale}-{}", size.x));
        let save = write_campaign(&home, &s, "Linhas", "GER");
        let mut h = harness(home, locale, size);
        open(&mut h, save);
        settle(&mut h);
        set(&mut h, Lens::Systems);
        settle(&mut h);
        let name = |what: &str| format!("{what}-{locale}-{}", size.x);
        let place = |h: &mut Game<'_>, s: usize| -> egui::Pos2 {
            let view = h.state_mut().shared.map_view.as_ref().unwrap();
            view.cities.of_state(s).expect("a city")
        };
        for (what, states) in [("cut", cut), ("going-up", up)] {
            let [a, b] = states.map(|s| place(&mut h, s));
            let middle = a + (b - a) / 2.0;
            look(&mut h, middle, (320.0_f32 / a.distance(b)).clamp(2.4, 9.0));
            settle(&mut h);
            let view = h.state_mut().shared.map_view.as_ref().unwrap();
            let on = |l: &&(bf_client::power_view::MapLine, bf_client::map::rails::Way)| {
                l.0.states == states || l.0.states == [states[1], states[0]]
            };
            let at = view
                .wires
                .lines()
                .iter()
                .find(on)
                .expect("the staged line")
                .1
                .at(0.35);
            point_at(&mut h, at);
            shot(&mut h, THEME, &name(&format!("tip-line-{what}")));
            click_at(&mut h, at);
            shot(&mut h, THEME, &name(&format!("card-{what}")));
        }
        // The state's own tip, away from its node.
        let at = place(&mut h, up[0]);
        point_at(&mut h, at + egui::vec2(5.0, 5.0));
        shot(&mut h, THEME, &name("tip-state"));
        // A line asked for from node to node: the first border with an offer.
        let works = snapshot(&h).works.clone();
        let offers = works.and_then(|w| w.lines.as_ref().map(|l| l.all.clone()));
        let offers = offers.unwrap_or_default();
        println!("{} lines could be asked for", offers.len());
        let power = h
            .state_mut()
            .shared
            .world
            .as_ref()
            .unwrap()
            .live_power
            .clone();
        let power = power.expect("the lines");
        // One that joins what is apart, if there is any, tells the most.
        let ends =
            |o: &bf_client::lines_view::LineOffer| [o.from, o.to].map(|s| usize::from(s) - 1);
        let apart = |s: [usize; 2]| power.of[s[0]] != power.of[s[1]] || power.of[s[0]].is_none();
        let best = (offers.iter()).max_by_key(|o| apart(ends(o)));
        if let Some(states) = best.map(ends) {
            let [a, b] = states.map(|s| place(&mut h, s));
            look(
                &mut h,
                a + (b - a) / 2.0,
                (300.0_f32 / a.distance(b)).clamp(2.4, 9.0),
            );
            settle(&mut h);
            h.state_mut()
                .shared
                .map_view
                .as_mut()
                .unwrap()
                .wires
                .choose_nothing();
            click_at(&mut h, a);
            shot(&mut h, THEME, &name("from"));
            click_at(&mut h, b);
            shot(&mut h, THEME, &name("preview"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}

fn regions_state(s: &bf_sim::game::Session, region: u32) -> u16 {
    s.world().econ.regions[region as usize].state
}

/// The lens says so when the rule is off.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored"]
fn the_lens_with_the_rule_off() {
    let user = std::env::temp_dir().join(format!("bf-shots-power-off-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut switches = (bf_sim::data::GameData::load(&root()).expect("game data")).switches;
    if switches.power_lines {
        println!("run without BF_PROFILE for this print");
        return;
    }
    switches.power_lines = false;
    let s = session("GER", Date::new(1925, 1, 9), switches);
    let save = write_campaign(&user, &s, "Linhas", "GER");
    let mut h = harness(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, save);
    settle(&mut h);
    set(&mut h, Lens::Systems);
    look(&mut h, egui::pos2(4400.0, 1330.0), 3.0);
    settle(&mut h);
    shot(&mut h, THEME, "off-folded-1280");
    h.state_mut().shared.hud.layout.map_modes_open = true;
    settle(&mut h);
    shot(&mut h, THEME, "off-1280");
    let _ = std::fs::remove_dir_all(&user);
}

/// Germany in January 1934, by when many countries have lines.
#[test]
#[ignore = "needs a GPU, the generated map and BF_PROFILE=play; run with --ignored"]
fn the_lines_and_their_systems() {
    let user = std::env::temp_dir().join(format!("bf-shots-power-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let switches = (bf_sim::data::GameData::load(&root()).expect("game data")).switches;
    assert!(switches.power_lines, "run with BF_PROFILE=play");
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
            "{} systems, largest {:?} states; {} working, {} full, {} cut, {} going up; {:?}",
            view.systems.len(),
            view.systems.iter().map(|s| s.states.len()).max(),
            many(Standing::Working),
            many(Standing::Full),
            many(Standing::Parted) + many(Standing::Fought),
            many(Standing::GoingUp),
            view.home(),
        );
        assert!(!view.lines.is_empty());
        let open = |h: &mut Game<'_>, on| h.state_mut().shared.hud.layout.map_modes_open = on;
        // Middle of the map in texels, and pixels per texel.
        for (what, lens, legend, at, zoom) in [
            ("folded-europe", Lens::Systems, false, (4400.0, 1330.0), 0.9),
            ("world", Lens::Systems, true, (4550.0, 1900.0), 0.17),
            ("europe", Lens::Systems, true, (4400.0, 1330.0), 0.9),
            ("germany", Lens::Systems, false, (4400.0, 1330.0), 3.0),
            ("close", Lens::Systems, false, (4379.0, 1320.0), 9.0),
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
