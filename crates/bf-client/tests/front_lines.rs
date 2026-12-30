//! The fronts on the political map, with the rules the player's own game opens with: Brazil at war
//! with Uruguay. The line lies on the border, a counter beside it says the men, another across it
//! the enemy's, and a click on any of them opens the war window at that front.

mod common;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/shots.rs"]
#[allow(dead_code)]
mod shots;
#[path = "common/war_case.rs"]
mod war_case;

use bf_client::map::front_lines::Target;
use bf_client::map::lens::Lens;
use bf_client::screens::war::Tab;
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::war::contingents::{Contingent, Stand};
use bf_sim::war::fronts::Place;
use bf_sim::war::third::{CallSide, join};
use common::layout::{app, root};
use egui::{PointerButton, Pos2, Rect};
use pick_case::*;

fn session() -> Session {
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    // SAFETY: the client takes its switches from `BF_RULES`; both tests of this binary set the same.
    unsafe { std::env::set_var("BF_RULES", &names) };
    war_case::brazil_at_war(&war_case::played(&root()))
}

fn counters(h: &H) -> Vec<(u32, Rect)> {
    let v = h.state().shared.map_view.as_ref().unwrap();
    v.fronts.counters(false)
}

fn enemies(h: &H) -> Vec<(u32, Rect)> {
    let v = h.state().shared.map_view.as_ref().unwrap();
    v.fronts.counters(true)
}

/// Brazil's first front, and a contingent taken off it: a week later it stands idle in the theatre,
/// where the next order finds it.
fn front_and_spare(s: &mut Session) -> (u32, u32) {
    let (front, spare) = {
        let w = s.world();
        let bra = w.countries.iter().position(|(_, c)| c.tag == "BRA");
        let bra = bra.expect("Brazil") as u16;
        let front = w.war.fronts.of(bra).expect("fronts").fronts[0].id;
        let list = &w.contingents.of(bra).expect("contingents").list;
        let there = |c: &&Contingent| c.stand == Stand::Front(front) && c.transit == 0;
        let on: Vec<u32> = list.iter().filter(there).map(|c| c.id).collect();
        assert!(on.len() > 1, "the front would be left empty");
        (front, on[0])
    };
    order(s, spare, Place::Idle);
    for _ in 0..6 {
        s.sim.step();
    }
    (front, spare)
}

fn transit(s: &Session, contingent: u32) -> u16 {
    let w = s.world();
    let bra = w.countries.iter().position(|(_, c)| c.tag == "BRA");
    let list = &w.contingents.of(bra.expect("Brazil") as u16).unwrap().list;
    // Gone from the list, it joined another there.
    list.iter()
        .find(|c| c.id == contingent)
        .map_or(0, |c| c.transit)
}

/// Sent, and seen by the day's step.
fn order(s: &mut Session, contingent: u32, to: Place) {
    s.submit(GameCommand::SendDivisions {
        tag: "BRA".into(),
        divisions: vec![contingent],
        to,
    });
    s.sim.step();
}

fn aim(s: &mut Session, front: u32) {
    let state = {
        let w = s.world();
        let ury = w.countries.iter().position(|(_, c)| c.tag == "URY");
        let ury = ury.expect("Uruguay") as u16;
        let regions = w.econ.regions.iter();
        regions.filter(|r| r.market == ury).map(|r| r.state).next()
    };
    s.submit(GameCommand::SetFrontObjective {
        tag: "BRA".into(),
        front,
        state,
    });
    s.sim.step();
}

fn line(h: &H, of: Target) -> Vec<Pos2> {
    let v = h.state().shared.map_view.as_ref().unwrap();
    v.fronts.line(of)
}

fn click(h: &mut H, at: Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    button(h, at, PointerButton::Primary, true);
    button(h, at, PointerButton::Primary, false);
    h.run_steps(3);
}

#[test]
fn the_front_shows_on_the_political_map() {
    let s = session();
    let user = std::env::temp_dir().join(format!("bf-front-lines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    assert!(until(&mut h, |h| game(h).snapshot().fronts.is_some()));
    h.run_steps(3);
    assert_eq!(view(&h).0, Lens::Political, "no lens was chosen");
    let v = game(&h).snapshot().fronts.clone().unwrap();
    let front = (v.fronts.iter())
        .find(|f| f.enemy == "URY" && !f.states.is_empty())
        .expect("a front against Uruguay");
    assert!(front.men > 0);
    let ink = line(&h, Target::Front(front.id));
    assert!(!ink.is_empty(), "no line on the border");

    // The counter, then the line away from it: each opens the window at the fronts.
    bring(&mut h, ink[ink.len() / 2]);
    let piece = counters(&h).into_iter().find(|c| c.0 == front.id);
    let piece = piece.expect("no counter beside the line").1;
    let rect = h.ctx.content_rect();
    let camera = view(&h).1;
    let on = |p: &Pos2| camera.to_screen(rect, *p);
    let foe = enemies(&h).into_iter().find(|c| c.0 == front.id);
    let foe = foe.expect("no counter across the line").1;
    assert!(!foe.intersects(piece));
    for p in &ink {
        assert!(
            !piece.contains(on(p)) && !foe.contains(on(p)),
            "on the line"
        );
    }
    // What the enemy's says is what the war window reads there, and when.
    let war = game(&h).snapshot().war.clone().unwrap();
    let theirs = war.wars[0].fronts.iter().find(|f| f.enemy == "URY");
    let theirs = theirs.expect("the war against Uruguay").men(1);
    let words = &h.state().shared.map_view.as_ref().unwrap().fronts.words;
    let (men, read) = &words[&front.id].enemies["URY"];
    let digits: String = men.chars().filter(char::is_ascii_digit).collect();
    assert_eq!(digits, format!("{}", theirs.round() as i64));
    // 15 April 1925 is a Wednesday.
    assert!(read.as_ref().unwrap().starts_with("13 "), "{read:?}");

    click(&mut h, piece.center());
    let tab = |h: &H| game(h).war_window().map(|w| w.tab);
    assert_eq!(tab(&h), Some(Tab::Fronts), "the counter opens the fronts");
    assert!(has(&h, "Frente contra"), "the front's row");
    assert_eq!(game(&h).selected_state(), None, "nothing selected under it");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(tab(&h), None);
    let far = (ink.iter().copied())
        .find(|p| !piece.expand(20.0).contains(view(&h).1.to_screen(rect, *p)))
        .expect("the line goes on past its counter");
    let at = bring(&mut h, far);
    click(&mut h, at);
    assert_eq!(tab(&h), Some(Tab::Fronts), "the line opens the fronts");
    let _ = std::fs::remove_dir_all(&user);
}

/// Who is sent to a front is on its counter with the days left, which are those the simulation
/// takes.
#[test]
fn who_is_on_the_way_comes_with_the_days() {
    let mut s = session();
    let (front, spare) = front_and_spare(&mut s);
    order(&mut s, spare, Place::Front(front));
    assert!(transit(&s, spare) > 0);
    // Read the day after the order, then after the first weekly step.
    let mut said: Vec<(i32, String)> = Vec::new();
    let mut day = 0;
    while transit(&s, spare) > 0 {
        if day == 0 || day == 8 {
            let user = std::env::temp_dir().join(format!("bf-front-way-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&user);
            let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
            open(&mut h, &user, &s, "BRA");
            assert!(until(&mut h, |h| game(h).snapshot().fronts.is_some()));
            h.run_steps(3);
            let words = &h.state().shared.map_view.as_ref().unwrap().fronts.words;
            said.push((day, words[&front].coming.clone().expect("nobody coming")));
            let _ = std::fs::remove_dir_all(&user);
        }
        s.sim.step();
        day += 1;
        assert!(day < 400, "it never arrives");
    }
    for (at, said) in said {
        let left = day - at;
        let days = if left == 1 { "dia" } else { "dias" };
        let end = format!(" em {left} {days}");
        assert!(
            said.starts_with('+') && said.ends_with(&end),
            "{said:?}, not {end:?}"
        );
    }
}

/// With its fronts deleted the line is still there, open, and a click on it leads to where a front
/// is made.
#[test]
fn line_without_a_front_shows_too() {
    let mut s = session();
    let ids: Vec<u32> = {
        let w = s.world();
        let bra = w.countries.iter().position(|(_, c)| c.tag == "BRA");
        let fronts = w.war.fronts.of(bra.expect("Brazil") as u16);
        fronts
            .expect("fronts")
            .fronts
            .iter()
            .map(|f| f.id)
            .collect()
    };
    for front in ids {
        s.submit(GameCommand::DeleteFront {
            tag: "BRA".into(),
            front,
        });
    }
    let user = std::env::temp_dir().join(format!("bf-front-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    assert!(until(&mut h, |h| {
        let fronts = game(h).snapshot().fronts.clone();
        fronts.is_some_and(|v| v.fronts.is_empty())
    }));
    h.run_steps(3);
    let ink = line(&h, Target::Uncovered);
    assert!(!ink.is_empty(), "no open line");
    assert!(counters(&h).is_empty());
    let at = bring(&mut h, ink[ink.len() / 2]);
    click(&mut h, at);
    assert_eq!(game(&h).war_window().map(|w| w.tab), Some(Tab::Fronts));
    // Already choosing the states of the new front, with those of the line in.
    let pick = game(&h).map_pick().expect("no choice of states");
    assert!(!pick.states().is_empty(), "{pick:?}");
    let _ = std::fs::remove_dir_all(&user);
}

/// A frame of the map with the fronts and without them, in turns: the tenth fastest of each.
fn cost(h: &mut egui_kittest::Harness<'_, bf_client::App>, what: &str) {
    let mut times = [Vec::new(), Vec::new()];
    for round in 0..22 {
        let off = round % 2;
        for frame in 0..7 {
            let view = h.state_mut().shared.map_view.as_mut().unwrap();
            view.fronts.off = off == 1;
            let t = std::time::Instant::now();
            h.run_steps(1);
            h.render().expect("render");
            if round > 1 && frame >= 2 {
                times[off].push(t.elapsed().as_secs_f64() * 1e3);
            }
        }
    }
    h.state_mut().shared.map_view.as_mut().unwrap().fronts.off = false;
    let [with, without] = times.map(|mut t| {
        t.sort_by(f64::total_cmp);
        t[t.len() / 10]
    });
    let more = with - without;
    println!("{what}: {with:.3} ms, {without:.3} without, {more:+.3}");
}

/// No counter of the player's stands on an enemy's ground, nor an enemy's on the player's.
fn sides(h: &egui_kittest::Harness<'_, bf_client::App>, tag: &str) {
    let shared = &h.state().shared;
    let (view, map) = (
        shared.map_view.as_ref().unwrap(),
        shared.map.as_ref().unwrap(),
    );
    let world = shared.world.as_ref().unwrap();
    let camera = view.camera.unwrap();
    for enemy in [false, true] {
        for (front, piece) in view.fronts.counters(enemy) {
            let at = camera.to_texel(h.ctx.content_rect(), piece.center());
            let id = map.id_at(at);
            let there = world.provinces.iter().find(|p| p.def.id == id);
            let Some(owner) = there.and_then(|p| p.owner) else {
                continue;
            };
            let owner = world.countries[owner].tag();
            let wrong = if enemy {
                owner == tag
            } else {
                view.fronts.words[&front].enemies.contains_key(owner)
            };
            assert!(!wrong, "a counter of front {front} stands on {owner}");
        }
    }
}

/// Prints `name` for the campaign, by lens and zoom, looking at the line of `of`.
fn print_case(
    (s, tag): (&Session, &str),
    of: Target,
    name: &str,
    looks: &[(Lens, &str, f32, &str)],
) {
    let user = std::env::temp_dir().join(format!("bf-front-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let save = shots::write_campaign(&user, s, "Frente", tag);
    let mut h = shots::harness(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    shots::open(&mut h, save);
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
    let v = h.state().shared.map_view.as_ref().unwrap();
    let ink = v.fronts.line(of);
    assert!(!ink.is_empty(), "no line for {name}");
    let around = Rect::from_points(&ink);
    for (lens, sheet, zoom, what) in looks {
        let shared = &mut h.state_mut().shared;
        let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world) else {
            panic!("no map");
        };
        view.lens = *lens;
        view.set_palette(bf_client::map::lens::palette(world, *lens, 1925));
        let camera = view.camera.as_mut().unwrap();
        camera.look_at(around.center(), *zoom);
        h.run_steps(20);
        shots::shot(&mut h, "front-lines", &format!("{name}-{sheet}-{what}"));
        if *zoom >= 2.0 {
            sides(&h, tag);
        }
        if name == "long" {
            cost(&mut h, &format!("{sheet} {what}"));
        }
    }
    // What the pointer on the line says.
    let (_, _, zoom, _) = looks[looks.len() - 1];
    let shared = &mut h.state_mut().shared;
    let camera = shared.map_view.as_mut().unwrap().camera.as_mut().unwrap();
    let on = ink[ink.len() / 5];
    camera.look_at(on, zoom);
    h.run_steps(2);
    let rect = h.ctx.content_rect();
    let camera = h.state().shared.map_view.as_ref().unwrap().camera.unwrap();
    h.event(egui::Event::PointerMoved(camera.to_screen(rect, on)));
    h.run_steps(10);
    shots::shot(&mut h, "front-lines", &format!("{name}-tip"));
    let _ = std::fs::remove_dir_all(&user);
}

/// `cargo test -p bf-client --release --test front_lines -- --ignored`; images in
/// `target/screenshots/front-lines/`: the front with nobody on the way, then with a contingent sent
/// and an objective, then the line with its fronts deleted. `two_enemies` is one front across from two.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored"]
fn prints() {
    let mut s = session();
    let (front, spare) = front_and_spare(&mut s);
    let of = Target::Front(front);
    let political = |zoom, what| (Lens::Political, "political", zoom, what);
    print_case((&s, "BRA"), of, "held", &[political(2.0, "country")]);
    order(&mut s, spare, Place::Front(front));
    aim(&mut s, front);
    let looks = [
        political(0.6, "far"),
        political(2.0, "country"),
        political(5.0, "close"),
        (Lens::Fronts, "fronts", 0.6, "far"),
        (Lens::Fronts, "fronts", 2.0, "country"),
        (Lens::Fronts, "fronts", 5.0, "close"),
    ];
    print_case((&s, "BRA"), of, "sent", &looks);
    s.submit(GameCommand::DeleteFront {
        tag: "BRA".into(),
        front,
    });
    s.sim.step();
    let looks = [
        political(0.6, "far"),
        political(2.0, "country"),
        (Lens::Fronts, "fronts", 2.0, "country"),
    ];
    print_case((&s, "BRA"), Target::Uncovered, "open", &looks);
}

/// Argentina beside Uruguay, and one front of Brazil's against both: a counter for each.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored"]
fn two_enemies() {
    let mut s = session();
    let index = |s: &Session, t: &str| {
        let mut all = s.world().countries.iter();
        all.position(|(_, c)| c.tag == t).expect("the country") as u16
    };
    let (bra, ury, arg) = (index(&s, "BRA"), index(&s, "URY"), index(&s, "ARG"));
    let wars = &s.world().war.conflicts.wars;
    let war = (wars.iter()).find(|w| w.side_a.contains(&bra) && w.side_b.contains(&ury));
    let war = war.expect("the war").id;
    join(s.sim.world_mut(), war, arg, CallSide::Defender);
    let fronts = |s: &Session| {
        let of = s.world().war.fronts.of(bra).expect("fronts");
        of.fronts.clone()
    };
    for _ in 0..14 {
        s.sim.step();
    }
    let front = fronts(&s)[0].id;
    let mut states: Vec<u16> = fronts(&s).iter().flat_map(|f| f.states.clone()).collect();
    states.sort_unstable();
    states.dedup();
    s.submit(GameCommand::DrawFront {
        tag: "BRA".into(),
        front: Some(front),
        enemy: "URY".into(),
        states,
    });
    for _ in 0..14 {
        s.sim.step();
    }
    for f in fronts(&s) {
        println!("front {} against {}: {:?}", f.id, f.enemy, f.states);
    }
    let looks = [
        (Lens::Political, "political", 0.6, "far"),
        (Lens::Political, "political", 2.0, "country"),
        (Lens::Fronts, "fronts", 2.0, "country"),
    ];
    print_case((&s, "BRA"), Target::Front(front), "two", &looks);
}

/// The Soviet Union against Poland and who stands with it: the longest line of 1925, and what it
/// weighs on a frame.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored"]
fn long_front() {
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    // SAFETY: as in `session`.
    unsafe { std::env::set_var("BF_RULES", &names) };
    let s = war_case::at_war(&war_case::played(&root()));
    let front = {
        let w = s.world();
        let sov = w.countries.iter().position(|(_, c)| c.tag == "SOV");
        let fronts = w.war.fronts.of(sov.expect("the Union") as u16);
        let fronts = &fronts.expect("fronts").fronts;
        for f in fronts {
            println!("front {} against {}: {:?}", f.id, f.enemy, f.states);
        }
        fronts[0].id
    };
    let looks = [
        (Lens::Political, "political", 0.6, "far"),
        (Lens::Political, "political", 2.0, "country"),
        (Lens::Political, "political", 5.0, "close"),
    ];
    print_case((&s, "SOV"), Target::Front(front), "long", &looks);
}
