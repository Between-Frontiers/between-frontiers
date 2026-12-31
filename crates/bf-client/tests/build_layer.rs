//! The map's part of the lens for building: the colours of the states, the counts over them on
//! their own ground, and what a click and a short right click give back.

mod common;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/shots.rs"]
mod shots;

use bf_client::map::build_marks::{BuildMarks, Short, StateMark};
use bf_client::map::lens::Lens;
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use common::layout::{app, root, until};
use laplace_schelling::calendar::Date;
use pick_case::*;

/// One state of each kind, then the others with neither building nor queue.
fn marks(ids: &[u16]) -> BuildMarks {
    let kind = |i: usize| match i {
        0 => StateMark {
            has: 3,
            ..Default::default()
        },
        1 => StateMark {
            has: 1,
            queued: 2,
            urgent: true,
            ..Default::default()
        },
        2 => StateMark {
            blocked: true,
            ..Default::default()
        },
        3 => StateMark {
            short: Some(Short::Now),
            ..Default::default()
        },
        4 => StateMark {
            queued: 5,
            short: Some(Short::Queue('E')),
            ..Default::default()
        },
        _ => StateMark::default(),
    };
    BuildMarks {
        states: ids
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, kind(i)))
            .collect(),
    }
}

/// Hands marks to the map. The next frame of the game puts those of its own lens in their place, so
/// what they do is read before it.
fn show(h: &mut H, marks: Option<BuildMarks>) {
    let s = &mut h.state_mut().shared;
    let (Some(view), Some(world), Some(map)) = (&mut s.map_view, &mut s.world, &s.map) else {
        panic!("no map");
    };
    view.show_build(world, map, marks, 1925);
}

/// Opens the lens of the game, or closes it with Escape.
fn lens(h: &mut H, on: bool) {
    let bf_client::screens::Screen::Game(g) = &mut h.state_mut().screen else {
        panic!("no game");
    };
    if on {
        g.start_build(None);
    } else if g.build_lens().is_some() {
        h.key_press(egui::Key::Escape);
    }
    h.run_steps(4);
}

fn ids_of(h: &H, tag: &str) -> Vec<u16> {
    let world = h.state().shared.world.as_ref().unwrap();
    world.states_of(tag).iter().map(|s| s.def.id).collect()
}

fn opened(name: &str, tag: &str) -> (H, std::path::PathBuf) {
    let data = GameData::load(&root()).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    let user = std::env::temp_dir().join(format!("bf-build-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, tag);
    (h, user)
}

/// The colour a state has on the map now.
fn colour(h: &H, state: u16) -> [u8; 4] {
    let s = &h.state().shared;
    let world = s.world.as_ref().unwrap();
    let of =
        |p: &&bf_client::world::Province| p.state.is_some_and(|s| world.states[s].def.id == state);
    let p = world.provinces.iter().find(of).unwrap().def.id;
    s.map_view.as_ref().unwrap().colours()[usize::from(p)]
}

#[test]
fn the_states_say_whether_the_building_fits() {
    let (mut h, user) = opened("colours", "BRA");
    let mine = ids_of(&h, "BRA");
    assert!(mine.len() > 5, "{} states", mine.len());
    let other = ids_of(&h, "ARG")[0];
    let political: Vec<_> = (h.state().shared.map_view.as_ref().unwrap())
        .colours()
        .to_vec();

    show(&mut h, Some(marks(&mine)));
    assert_eq!(view(&h).0, Lens::Build);
    let seen: Vec<_> = mine[..6].iter().map(|s| colour(&h, *s)).collect();
    let (open, queued, blocked, dark) = (seen[0], seen[1], seen[2], colour(&h, other));
    assert_eq!(
        [seen[3], seen[5]],
        [open; 2],
        "a shortage is a mark, not a colour"
    );
    assert_eq!(seen[4], queued);
    for (a, b) in [
        (open, queued),
        (open, blocked),
        (queued, blocked),
        (open, dark),
        (blocked, dark),
    ] {
        assert_ne!(a, b);
    }
    assert!(
        blocked[3] < 191 && open[3] == 255,
        "only what is blocked is hatched"
    );

    // The colours follow the marks, and stay as they are while nothing changes.
    let mut more = marks(&mine);
    more.states.get_mut(&mine[0]).unwrap().queued = 1;
    show(&mut h, Some(more));
    assert_eq!(colour(&h, mine[0]), queued);

    // Closed, the lens and the colours of before come back.
    let closed = |h: &H| {
        let s = &h.state().shared;
        assert_eq!(view(h).0, Lens::Political);
        assert!(s.world.as_ref().unwrap().live_build.is_none());
        assert_eq!(s.map_view.as_ref().unwrap().colours(), political);
    };
    show(&mut h, None);
    closed(&h);

    // The same through the game: its lens stays from one frame to the next, and closes whole.
    lens(&mut h, true);
    assert_eq!(view(&h).0, Lens::Build);
    let told = |h: &H| colour(h, mine[0]) != colour(h, other);
    assert!(
        until(&mut h, told),
        "the lens tells our states from the others"
    );
    lens(&mut h, false);
    closed(&h);
    let _ = std::fs::remove_dir_all(&user);
}

/// The count of every state of every country lies on that state, where a click finds it.
#[test]
fn every_count_lies_on_its_own_state() {
    let (mut h, user) = opened("places", "BRA");
    let all: Vec<(u16, bool)> = {
        let s = &h.state().shared;
        let (world, map) = (s.world.as_ref().unwrap(), s.map.as_ref().unwrap());
        let drawn = |id: u16| {
            map.state_of
                .iter()
                .enumerate()
                .any(|(p, s)| *s == id && p > 0 && world.provinces[p - 1].def.pixels > 40)
        };
        world
            .states
            .iter()
            .map(|s| (s.def.id, drawn(s.def.id)))
            .collect()
    };
    let ids: Vec<u16> = all.iter().map(|(id, _)| *id).collect();
    show(&mut h, Some(marks(&ids)));
    let rect = h.ctx.content_rect();
    let s = &h.state().shared;
    let (view, map, world) = (
        s.map_view.as_ref().unwrap(),
        s.map.as_ref().unwrap(),
        s.world.as_ref().unwrap(),
    );
    let camera = view.camera.unwrap();
    let astray: Vec<_> = (all.iter().filter(|(_, drawn)| *drawn))
        .filter(|(id, _)| {
            let at = camera.to_texel(rect, view.build_place(rect, *id).expect("a place"));
            // The trip to the screen and back may move it a texel.
            let near = |d: (f32, f32)| map.id_at(at + egui::vec2(d.0, d.1));
            ![(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                .into_iter()
                .any(|d| map.state_of[usize::from(near(d))] == *id)
        })
        .map(|(id, _)| world.states[usize::from(*id) - 1].def.key.clone())
        .collect();
    assert!(astray.is_empty(), "{} astray: {astray:?}", astray.len());
    let _ = std::fs::remove_dir_all(&user);
}

const THEME: &str = "build-layer";

type Game = H;

fn look(h: &mut Game, at: egui::Pos2, zoom: f32) {
    let view = h.state_mut().shared.map_view.as_mut().unwrap();
    view.camera.as_mut().unwrap().look_at(at, zoom);
    h.run_steps(3);
}

/// The middle of a country and the zoom that shows it whole.
fn whole(h: &Game, ids: &[u16]) -> (egui::Pos2, f32) {
    let map = h.state().shared.map.as_ref().unwrap();
    let bounds = map.states_bounds(&ids.iter().copied().collect()).unwrap();
    let size = h.ctx.content_rect().size();
    let zoom = (size.x / bounds.width()).min(size.y / bounds.height()) * 0.8;
    (bounds.center(), zoom)
}

/// `target/screenshots/build-layer/`: a large country, a small one and a scattered one.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored"]
fn prints_and_cost() {
    for tag in ["BRA", "BEL", "SOV"] {
        let data = GameData::load(&root()).expect("game data");
        let mut s = Session::new(
            data.new_world(),
            1925,
            Date::new(1925, 1, 1),
            2,
            Some(data.rules()),
        );
        s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
        let user = std::env::temp_dir().join(format!("bf-build-p{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let save = shots::write_campaign(&user, &s, "Lente", tag);
        let mut h = shots::harness(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
        shots::open(&mut h, save);
        h.run_steps(20);
        let mine = ids_of(&h, tag);
        let (at, zoom) = whole(&h, &mine);
        for (what, k) in [("whole", 1.0), ("close", 2.5)] {
            lens(&mut h, true);
            look(&mut h, at, zoom * k);
            shots::shot(&mut h, THEME, &format!("{tag}-{what}"));
            cost(&mut h, (at, zoom * k), &format!("{tag} {what}"));
        }
        let _ = std::fs::remove_dir_all(&user);
    }
}

/// A frame with the lens and its panels and without them, in turns: the tenth fastest of each.
fn cost(h: &mut Game, (at, zoom): (egui::Pos2, f32), what: &str) {
    let mut times = [Vec::new(), Vec::new()];
    for round in 0..22 {
        let off = round % 2;
        lens(h, off == 0);
        for frame in 0..7 {
            look(h, at + egui::vec2(frame as f32 / zoom, 0.0), zoom);
            let t = std::time::Instant::now();
            h.run_steps(1);
            h.render().expect("render");
            if round > 1 && frame >= 2 {
                times[off].push(t.elapsed().as_secs_f64() * 1e3);
            }
        }
    }
    let [with, without] = times.map(|mut t| {
        t.sort_by(f64::total_cmp);
        t[t.len() / 10]
    });
    println!(
        "{what}: {with:.3} ms, {without:.3} without, {:+.3}",
        with - without
    );
}
