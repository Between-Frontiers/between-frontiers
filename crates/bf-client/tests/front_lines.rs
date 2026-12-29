//! The fronts on the political map, with the rules the player's own game opens with: Brazil at war
//! with Uruguay. The line lies on the border, a counter beside it says the men, and a click on
//! either opens the war window at that front.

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
use common::layout::{app, root};
use egui::{PointerButton, Pos2, Rect};
use pick_case::*;

fn session() -> bf_sim::game::Session {
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    // SAFETY: the client takes its switches from `BF_RULES`; both tests of this binary set the same.
    unsafe { std::env::set_var("BF_RULES", &names) };
    war_case::brazil_at_war(&war_case::played(&root()))
}

fn counters(h: &H) -> Vec<(u32, Rect)> {
    let v = h.state().shared.map_view.as_ref().unwrap();
    v.fronts.counters().to_vec()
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
    click(&mut h, piece.center());
    let tab = |h: &H| game(h).war_window().map(|w| w.tab);
    assert_eq!(tab(&h), Some(Tab::Fronts), "the counter opens the fronts");
    assert!(has(&h, "Frente contra"), "the front's row");
    assert_eq!(game(&h).selected_state(), None, "nothing selected under it");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(tab(&h), None);
    let rect = h.ctx.content_rect();
    let far = (ink.iter().copied())
        .find(|p| !piece.expand(20.0).contains(view(&h).1.to_screen(rect, *p)))
        .expect("the line goes on past its counter");
    let at = bring(&mut h, far);
    click(&mut h, at);
    assert_eq!(tab(&h), Some(Tab::Fronts), "the line opens the fronts");
    let _ = std::fs::remove_dir_all(&user);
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
        s.submit(bf_sim::game::GameCommand::DeleteFront {
            tag: "BRA".into(),
            front,
        });
    }
    let user = std::env::temp_dir().join(format!("bf-front-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    assert!(until(&mut h, |h| {
        let fronts = game(h).snapshot().fronts.as_ref();
        fronts.is_some_and(|v| v.fronts.is_empty())
    }));
    h.run_steps(3);
    let ink = line(&h, Target::Uncovered);
    assert!(!ink.is_empty(), "no open line");
    assert!(counters(&h).is_empty());
    let at = bring(&mut h, ink[ink.len() / 2]);
    click(&mut h, at);
    assert_eq!(game(&h).war_window().map(|w| w.tab), Some(Tab::Fronts));
    let _ = std::fs::remove_dir_all(&user);
}

/// `cargo test -p bf-client --release --test front_lines -- --ignored`; images in
/// `target/screenshots/front-lines/`.
#[test]
#[ignore = "needs a GPU and the generated map; run with --ignored"]
fn prints() {
    let s = session();
    let user = std::env::temp_dir().join(format!("bf-front-prints-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let save = shots::write_campaign(&user, &s, "Frente", "BRA");
    let mut h = shots::harness(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    shots::open(&mut h, save);
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
    let v = h.state().shared.map_view.as_ref().unwrap();
    let id = v.fronts.counters().first().map(|c| c.0);
    let id = id.or_else(|| {
        let w = h.state().shared.world.as_ref()?;
        Some(w.live_fronts.as_ref()?.fronts.first()?.id)
    });
    let ink = v.fronts.line(Target::Front(id.expect("a front")));
    let around = Rect::from_points(&ink);
    for (lens, name) in [(Lens::Political, "political"), (Lens::Fronts, "fronts")] {
        for (zoom, what) in [(0.6, "far"), (2.0, "country"), (5.0, "close")] {
            let shared = &mut h.state_mut().shared;
            let (Some(view), Some(world)) = (&mut shared.map_view, &shared.world) else {
                panic!("no map");
            };
            view.lens = lens;
            view.set_palette(bf_client::map::lens::palette(world, lens, 1925));
            let camera = view.camera.as_mut().unwrap();
            camera.look_at(around.center(), zoom);
            h.run_steps(20);
            shots::shot(&mut h, "front-lines", &format!("{name}-{what}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
