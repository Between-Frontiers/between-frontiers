//! Prints of the occupied land, in the game the player opens: a state of Uruguay taken by Brazil,
//! the whole country taken, the garrison short, and a state Brazil lost.
//! `cargo test -p bf-client --release --test shots_occupied_land -- --ignored --nocapture`; images
//! in `target/screenshots/occupied-land/`.

mod common;
#[path = "common/occupied_case.rs"]
mod occupied_case;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/war_case.rs"]
mod war_case;

use bf_client::map::lens::Lens;
use bf_sim::game::{GameCommand, Session};
use occupied_case::{index, states};
use pick_case::*;

const THEME: &str = "occupied-land";

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn told(s: &Session, what: &str) {
    let w = s.world();
    println!(
        "{what}: {:?}, a week {:?}",
        s.clock().date,
        w.war.fighting.occupied
    );
}

/// The map far and near, the state's tip and its panel.
fn prints(s: &Session, name: &str, state: u16) {
    for (size, at) in [
        (egui::vec2(1920.0, 1080.0), "1920"),
        (egui::vec2(1280.0, 720.0), "1280"),
    ] {
        let user = std::env::temp_dir().join(format!("bf-land-{name}-{at}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = shots::harness(user.clone(), "pt-BR", size);
        open(&mut h, &user, s, "BRA");
        settle(&mut h);
        // The print shows what its name says.
        let world = h.state().shared.world.as_ref().unwrap();
        let land = world.live_occupation.as_ref().expect("the occupation");
        let how = land.state(state).expect("the state held").garrisoned();
        let whole = how == bf_client::occupation_view::Garrisoned::Whole;
        assert!(name != "short" || !whole, "the garrison is whole");
        let texel = inside(&h, state);
        for (zoom, how) in [(0.8, "far"), (3.0, "near")] {
            let v = h.state_mut().shared.map_view.as_mut().unwrap();
            v.lens = Lens::Political;
            v.camera.as_mut().unwrap().look_at(texel, zoom);
            settle(&mut h);
            shots::shot(&mut h, THEME, &format!("{name}-{how}-{at}"));
        }
        let to = bring(&mut h, texel);
        h.event(egui::Event::PointerMoved(to));
        settle(&mut h);
        shots::shot(&mut h, THEME, &format!("{name}-tip-{at}"));
        click_state(&mut h, state);
        settle(&mut h);
        shots::shot(&mut h, THEME, &format!("{name}-panel-{at}"));
        let _ = std::fs::remove_dir_all(&user);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_land_taken_and_the_land_lost() {
    let root = shots::root();
    let names = bf_sim::data::GameData::profile(&root.join("data"), "play").expect("play");
    // SAFETY: the only test of this binary.
    unsafe { std::env::set_var("BF_RULES", &names) };
    let mut s = occupied_case::attacking(&war_case::played(&root));
    let one = occupied_case::until(&mut s, 80, |w| !states(w, "URY", "BRA").0.is_empty());
    assert!(one, "Brazil took nothing");
    for _ in 0..14 {
        s.sim.step();
    }
    told(&s, "one state");
    let first = states(s.world(), "URY", "BRA").0[0];
    prints(&s, "taken", first);
    let whole = occupied_case::until(&mut s, 120, |w| {
        let (held, all) = states(w, "URY", "BRA");
        held == all
    });
    for _ in 0..14 {
        s.sim.step();
    }
    told(&s, "the whole country");
    println!("whole: {whole}, {:?}", states(s.world(), "URY", "BRA"));
    prints(&s, "whole", first);
    // The army sent home: the garrison falls short.
    let bra = index(s.world(), "BRA");
    let of = s.world().contingents.of(bra).expect("the contingents");
    let all: Vec<u32> = of.list.iter().map(|c| c.id).collect();
    s.submit(GameCommand::DisbandContingents {
        tag: "BRA".into(),
        contingents: all,
    });
    for _ in 0..14 {
        s.sim.step();
    }
    told(&s, "short");
    let id = states(s.world(), "URY", "BRA").0[0];
    prints(&s, "short", id);

    let mut s = war_case::brazil_at_war(&occupied_case::weak_brazil(&root));
    let lost = occupied_case::until(&mut s, 80, |w| !states(w, "BRA", "URY").0.is_empty());
    assert!(lost, "Brazil lost nothing");
    for _ in 0..14 {
        s.sim.step();
    }
    told(&s, "lost");
    let id = states(s.world(), "BRA", "URY").0[0];
    prints(&s, "lost", id);
}
