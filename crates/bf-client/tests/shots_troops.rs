//! Prints of the troops' screen over the map, with the rules the player's own game opens with:
//! Brazil against three enemies, and Britain in peace with one contingent, forty and as many as
//! there may be.
//! `cargo test -p bf-client --release --test shots_troops -- --ignored`; images in
//! `target/screenshots/troops/`.

mod common;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/troops_case.rs"]
mod troops_case;
#[path = "common/war_case.rs"]
mod war_case;

use bf_client::screens::troops::Lens;
use bf_client::troops_view::{Spot, units};
use bf_sim::game::Session;
use bf_sim::war::contingents::MOST;
use egui_kittest::kittest::{NodeT, Queryable, by};
use pick_case::{H, game, game_mut};
use troops_case::{crowd, peace, play, three_fronts};

const THEME: &str = "troops";
const SCREENS: [(f32, f32); 3] = [(1280.0, 720.0), (1440.0, 860.0), (1920.0, 1080.0)];

fn settle(h: &mut H) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Clicks the button that starts with `part`, if there is one.
fn click(h: &mut H, part: &str) -> bool {
    let mut all = h.query_all(by().label_contains(part));
    let found = all.find(|n| {
        let node = n.accesskit_node();
        let plain = node.role() == egui::accesskit::Role::Label;
        !plain && !node.is_disabled() && node.label().is_some_and(|l| l.starts_with(part))
    });
    let found = found.map(|n| n.click()).is_some();
    drop(all);
    settle(h);
    h.event(egui::Event::PointerGone);
    settle(h);
    found
}

fn go(h: &mut H, at: Option<Spot>) {
    game_mut(h).start_troops(Lens::new(at));
    settle(h);
}

fn opened(s: &Session, tag: &str, size: (f32, f32)) -> (H, std::path::PathBuf) {
    let name = format!("bf-shots-troops-{tag}-{}-{}", size.0, std::process::id());
    let user = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&user);
    let mut h = shots::harness(user.clone(), "pt-BR", egui::vec2(size.0, size.1));
    pick_case::open(&mut h, &user, s, tag);
    settle(&mut h);
    (h, user)
}

/// `A` every place, `B` a front, `C` some chosen with what a click on a place does, `D` where to
/// send them, `E` the second step, `F` those on their way.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn three_enemies() {
    play();
    let s = three_fronts(&shots::root());
    for size in SCREENS {
        let (mut h, user) = opened(&s, "BRA", size);
        let shot = |h: &mut H, what: &str| shots::shot(h, THEME, &format!("{what}-{}", size.0));
        go(&mut h, None);
        shot(&mut h, "A-places");
        let v = game(&h).snapshot().army.unwrap();
        let most = v.fronts.iter().max_by_key(|f| f.divisions);
        let front = most.expect("a front").id;
        go(&mut h, Some(Spot::Front(front)));
        shot(&mut h, "B-front");
        assert!(click(&mut h, "Escolher 1"));
        assert!(click(&mut h, "5"));
        // Points at the counter of another front, or at the reserve's.
        let view = h.state().shared.map_view.as_ref().unwrap();
        let other = (view.fronts.counters(false).into_iter()).find(|c| c.0 != front);
        if let Some((_, at)) = other {
            h.event(egui::Event::PointerMoved(at.center()));
            settle(&mut h);
        }
        shot(&mut h, "C-effect");
        h.event(egui::Event::PointerGone);
        assert!(click(&mut h, "Mandar para…"));
        shot(&mut h, "D-where");
        assert!(click(&mut h, "Todos"));
        // "Mais" alone is the speed of the clock too.
        for _ in 0..8 {
            let more = ('1'..='9').any(|n| click(&mut h, &format!("Mais {n}")));
            if !more && !('1'..='9').any(|n| click(&mut h, &format!("Escolher {n}"))) {
                break;
            }
        }
        if !h
            .query_all(by().label_contains("Fechar destinos"))
            .any(|_| true)
        {
            assert!(click(&mut h, "Mandar para…"));
        }
        assert!(click(&mut h, "Reserva"));
        shot(&mut h, "E-second-step");
        assert!(click(&mut h, "Mandar assim"));
        // The screen opens again where it was left: up to the list of places.
        for _ in 0..3 {
            if game(&h).troops().is_some_and(|l| l.open.is_none()) {
                break;
            }
            h.key_press(egui::Key::Escape);
            settle(&mut h);
        }
        assert!(click(&mut h, "A caminho"));
        shot(&mut h, "F-under-way");
        let _ = std::fs::remove_dir_all(&user);
    }
}

/// `G` the places, `H` the theatre with the most, `I` a group one by one with one chosen, `J` the
/// second step of disbanding.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn one_forty_and_the_most() {
    play();
    for n in [1, 40, MOST] {
        let mut s = peace("GBR", &shots::root());
        let n = crowd(&mut s, "GBR", n);
        println!("{n} contingents");
        for size in &SCREENS[..2] {
            let (mut h, user) = opened(&s, "GBR", *size);
            let shot =
                |h: &mut H, what: &str| shots::shot(h, THEME, &format!("{what}-{n}-{}", size.0));
            go(&mut h, None);
            shot(&mut h, "G-places");
            let v = game(&h).snapshot().army.unwrap();
            let mut by = std::collections::BTreeMap::new();
            for u in units(&v) {
                *by.entry(u.at.clone()).or_insert(0_usize) += 1;
            }
            let most = by.into_iter().max_by_key(|(_, n)| *n);
            go(&mut h, most.map(|(at, _)| at));
            shot(&mut h, "H-theatre");
            assert!(click(&mut h, "Um a um"));
            let row = common::layout::nodes(&h).into_iter();
            let row = row.filter(|n| n.role == egui::accesskit::Role::CheckBox);
            let row = row.map(|n| n.label).next().expect("a contingent");
            assert!(click(&mut h, &row));
            shot(&mut h, "I-one-by-one");
            assert!(click(&mut h, "Dissolver…"));
            shot(&mut h, "J-disband");
            let _ = std::fs::remove_dir_all(&user);
        }
    }
}
