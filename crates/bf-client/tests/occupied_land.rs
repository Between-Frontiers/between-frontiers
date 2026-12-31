//! The occupied land in the game the player opens: Brazil takes a state of Uruguay, and the map, the
//! panel of the state and the notices say it, with the way to a garrison.

mod common;
#[path = "common/occupied_case.rs"]
mod occupied_case;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/war_case.rs"]
mod war_case;

use bf_client::map::lens::Lens;
use bf_client::occupation_view::Garrisoned;
use bf_sim::data::GameData;
use common::layout::{app, check, no_overlapping_text, root};
use pick_case::*;

#[test]
fn a_state_taken_is_said_on_the_map_the_panel_and_the_notices() {
    let names = GameData::profile(&root().join("data"), "play").expect("the play profile");
    // SAFETY: the client takes its switches from `BF_RULES`; the only test of this binary.
    unsafe { std::env::set_var("BF_RULES", &names) };
    let mut s = occupied_case::attacking(&war_case::played(&root()));
    let took = occupied_case::until(&mut s, 60, |w| {
        !occupied_case::states(w, "URY", "BRA").0.is_empty()
    });
    assert!(took, "Brazil took nothing");
    // A week with its garrison.
    for _ in 0..14 {
        s.sim.step();
    }
    let (held, _) = occupied_case::states(s.world(), "URY", "BRA");
    let id = *held.first().expect("land held");
    let user = std::env::temp_dir().join(format!("bf-occupied-{}", std::process::id()));
    let mut failures = Vec::new();
    for (locale, title, order) in [
        ("pt-BR", "OCUPAÇÃO", "Encomendar guarnição"),
        ("en", "OCCUPATION", "Order a garrison"),
    ] {
        let _ = std::fs::remove_dir_all(&user);
        let mut h: H = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        open(&mut h, &user, &s, "BRA");
        assert!(
            until(&mut h, |h| {
                let world = h.state().shared.world.as_ref().unwrap();
                world.live_occupation.is_some()
            }),
            "no occupation read"
        );
        {
            let world = h.state().shared.world.as_ref().unwrap();
            let v = world.live_occupation.as_ref().unwrap();
            let one = v.state(id).expect("the state taken");
            assert_eq!((one.owner.as_str(), one.by.as_str()), ("URY", "BRA"));
            assert!(one.garrisoned() != Garrisoned::Coming, "{one:?}");
            assert!(one.kept <= one.need && one.posts <= one.kept, "{one:?}");
            let marks = &h.state().shared.map_view.as_ref().unwrap().garrisons;
            assert_eq!(marks.near.len(), v.states.len());
            assert!(marks.far.iter().any(|m| m.states.contains(&id)));
            assert!(marks.has_edges(), "no line round the land");
        }
        for lens in [Lens::Political, Lens::Fronts, Lens::War] {
            h.state_mut().shared.map_view.as_mut().unwrap().lens = lens;
            let at = inside(&h, id);
            bring(&mut h, at);
            h.run_steps(4);
            let marks = &h.state().shared.map_view.as_ref().unwrap().garrisons;
            assert!(!marks.marks().is_empty(), "no mark on {lens:?}");
        }
        click_state(&mut h, id);
        assert!(until(&mut h, |h| has(h, title)), "no {title}");
        for (w, t) in [(960.0, 540.0), (1280.0, 720.0), (1600.0, 900.0)] {
            h.set_size(egui::vec2(w, t));
            h.run_steps(4);
            let case = format!("{locale} {w}×{t}");
            let of_panel = |f: &String| !(w < 1000.0 && f.contains(" out of country-figures"));
            failures.extend(check(&h, &case).into_iter().filter(of_panel));
            failures.extend(no_overlapping_text(&h, &case));
        }
        h.set_size(egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        // The order comes filled in, and nothing is sent by the way there.
        let missing = {
            let world = h.state().shared.world.as_ref().unwrap();
            let v = world.live_occupation.as_ref().unwrap();
            v.occupier("BRA").expect("Brazil's land").missing()
        };
        assert!(missing > 0, "Brazil has garrison formations to spare");
        press(&mut h, order);
        assert!(
            until(&mut h, |h| !has(h, title) || has(h, &missing.to_string())),
            "the order did not open"
        );
    }
    let _ = std::fs::remove_dir_all(&user);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
