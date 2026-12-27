//! From afar the pointer means the country: a click selects it whole and the tip names it. Up
//! close, the state, as always, and its border is lit until its panel closes.

mod common;
#[path = "common/pick_case.rs"]
mod pick_case;

use common::layout::{app, root};
use egui::{Event, PointerButton, Pos2};
use laplace_schelling::calendar::Date;
use pick_case::*;

/// How many times `text` is painted, tips drawn straight on a layer included.
fn painted(h: &H, text: &str) -> usize {
    fn count(shape: &egui::Shape, text: &str) -> usize {
        match shape {
            egui::Shape::Text(t) => usize::from(t.galley.text() == text),
            egui::Shape::Vec(v) => v.iter().map(|s| count(s, text)).sum(),
            _ => 0,
        }
    }
    let shapes = &h.output().shapes;
    shapes.iter().map(|s| count(&s.shape, text)).sum()
}

/// The pointer on `texel` with the camera at `texels` per pixel, and a click there.
fn click_from(h: &mut H, texel: Pos2, texels: f32) {
    let rect = h.ctx.content_rect();
    let v = h.state_mut().shared.map_view.as_mut().unwrap();
    v.camera
        .as_mut()
        .unwrap()
        .look_at(texel - egui::vec2(0.0, 40.0) * texels, 1.0 / texels);
    h.run_steps(2);
    let at = view(h).1.to_screen(rect, texel);
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    button(h, at, PointerButton::Primary, true);
    button(h, at, PointerButton::Primary, false);
    h.run_steps(2);
}

#[test]
fn far_the_country_near_the_state() {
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
    let user = std::env::temp_dir().join(format!("bf-far-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "en", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &session, "GBR");
    let (france, state, id, name) = {
        let s = &h.state().shared;
        let world = s.world.as_ref().unwrap();
        let c = world
            .countries
            .iter()
            .position(|c| c.tag() == "FRA")
            .unwrap();
        let state = world.countries[c].states[0];
        let def = &world.states[state].def;
        (c, state, def.id, bf_client::text::state_name(&s.i18n, def))
    };
    let texel = inside(&h, id);
    // Just past the cut and well past it, and on this side of it; the last one again from afar,
    // so that the state left open does not stay.
    for (texels, whole) in [
        (3.0, true),
        (2.3, true),
        (2.1, false),
        (0.5, false),
        (3.0, true),
    ] {
        click_from(&mut h, texel, texels);
        let g = game(&h);
        let country = h.state().shared.map_view.as_ref().unwrap().selected_owner;
        let case = format!("{texels} texels per pixel");
        assert_eq!(country, Some(france), "{case}");
        assert_eq!(g.selected_state(), (!whole).then_some(state), "{case}");
        // The view took the state on the frame after the click.
        let lit = h.state().shared.map_view.as_ref().unwrap().selected_state;
        assert_eq!(lit, (!whole).then_some(id), "{case}: the lit border");
        let tips = painted(&h, &name);
        if whole {
            assert_eq!(tips, 0, "{case}: the state is named");
        } else {
            assert!(tips > 0, "{case}: the state is not named");
        }
    }
    // Esc closes the panel of the state, and its border goes out.
    click_from(&mut h, texel, 0.5);
    let lit = |h: &H| h.state().shared.map_view.as_ref().unwrap().selected_state;
    assert_eq!(lit(&h), Some(id));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(game(&h).selected_state(), None);
    assert_eq!(lit(&h), None, "the border stays lit with the panel closed");
    let _ = std::fs::remove_dir_all(&user);
}

/// On the theatres' lens the first click chooses the theatre and nothing else, the second one
/// inside it does what a click always does, and the sea lets the theatre go. A theatre written
/// from elsewhere holds with the lens off, and lights when it comes on.
#[test]
fn a_theatre_is_chosen_before_a_country() {
    use bf_client::map::lens::Lens;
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
    let user = std::env::temp_dir().join(format!("bf-theatre-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "en", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &session, "GBR");
    let (france, europe, state, far_east) = {
        let world = h.state().shared.world.as_ref().unwrap();
        let all = world.theatres.as_deref().expect("the theatres");
        let number = |key| all.list.iter().position(|(k, _)| k == key).unwrap() as u8;
        let c = world.countries.iter().position(|c| c.tag() == "FRA");
        let state = world.states[world.countries[c.unwrap()].states[0]].def.id;
        assert_eq!(all.of(state), Some(number("europe")));
        (c, Some(number("europe")), state, Some(number("far_east")))
    };
    let chosen = |h: &H| h.state().shared.map_view.as_ref().unwrap().selected_theatre;
    let colour = |h: &H| {
        h.state()
            .shared
            .map_view
            .as_ref()
            .unwrap()
            .colours()
            .to_vec()
    };
    let set = |h: &mut H, lens| {
        let shared = &mut h.state_mut().shared;
        let (view, world) = (shared.map_view.as_mut(), shared.world.as_ref());
        bf_client::screens::lens_panel::choose(view.unwrap(), world.unwrap(), lens, 1925);
        h.run_steps(3);
    };
    // Written with the lens off: kept, and lit once it is on.
    h.state_mut()
        .shared
        .map_view
        .as_mut()
        .unwrap()
        .selected_theatre = far_east;
    h.run_steps(3);
    set(&mut h, Lens::Theatres);
    assert_eq!(chosen(&h), far_east);
    let faded = colour(&h);
    h.state_mut()
        .shared
        .map_view
        .as_mut()
        .unwrap()
        .selected_theatre = None;
    h.run_steps(3);
    assert_ne!(colour(&h), faded, "none chosen, none faded");

    let texel = inside(&h, state);
    game_mut(&mut h).select(None);
    click_from(&mut h, texel, 3.0);
    assert_eq!(chosen(&h), europe);
    let owner = |h: &H| h.state().shared.map_view.as_ref().unwrap().selected_owner;
    assert_eq!(owner(&h), None, "the first click opens no country");
    assert!(
        painted(&h, "Theatre: Europe") > 0,
        "the tip names the theatre"
    );
    click_from(&mut h, texel, 3.0);
    assert_eq!((chosen(&h), owner(&h)), (europe, france));
    click_from(&mut h, texel, 0.5);
    assert_eq!(game(&h).selected_state(), Some(usize::from(state) - 1));

    // Off the lens it stays chosen, and a click is the usual one.
    set(&mut h, Lens::Political);
    game_mut(&mut h).select(None);
    click_from(&mut h, texel, 3.0);
    assert_eq!((chosen(&h), owner(&h)), (europe, france));

    // The middle of the Bay of Biscay.
    set(&mut h, Lens::Theatres);
    let per_radian = 8192.0 / std::f32::consts::TAU;
    let y = |lat: f32| {
        1.25 * (std::f32::consts::FRAC_PI_4 + 0.4 * lat.to_radians())
            .tan()
            .ln()
    };
    let sea = egui::pos2(
        174.0_f32.to_radians() * per_radian,
        (y(84.0) - y(45.5)) * per_radian,
    );
    click_from(&mut h, sea, 0.5);
    assert_eq!((chosen(&h), owner(&h)), (None, None));
    let _ = std::fs::remove_dir_all(&user);
}
