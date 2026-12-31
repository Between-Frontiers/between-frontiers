//! Prints of a war against a coalition: Germany against France, Belgium, Czechoslovakia and
//! Poland, three weeks in, on the map and in the "Frentes" tab, played by Germany and by France
//! (`docs/war.pt-BR.md`, "Frente e segmento").
//! `cargo test -p bf-client --release --test shots_west_front -- --ignored`; images in
//! `target/screenshots/west-front/`.

#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::map::lens::Lens;
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::Proposal;
use laplace_schelling::calendar::Date;
use pick_case::inside;
use shots::{click_containing, harness, root, shot};

const THEME: &str = "west-front";

fn settle(h: &mut egui_kittest::Harness<'_, bf_client::App>) {
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// The third week of the war, `me` played, or its last week if Germany gives up before.
fn third_week(d: &GameData, me: &str) -> Session {
    let (mut s, mut days) = after(d, me, 21);
    while !at_war(&s) {
        days = days.checked_sub(1).expect("a day of war");
        (s, _) = after(d, me, days);
    }
    println!("{me}: day {days} of the war");
    s
}

fn at_war(s: &Session) -> bool {
    let (ger, fra) = (index(s, "GER"), index(s, "FRA"));
    s.world().war.conflicts.at_war(ger, fra)
}

/// `days` days into the war, `me` played.
fn after(d: &GameData, me: &str, days: u32) -> (Session, u32) {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: me.into() });
    s.sim.step();
    let today = s.clock().date;
    let ger = index(&s, "GER");
    let foes = ["FRA", "BEL", "CZE", "POL"].map(|t| index(&s, t)).to_vec();
    let none = Proposal {
        side_a: Vec::new(),
        side_b: Vec::new(),
        clauses: Vec::new(),
        term_years: None,
        notice_years: 0,
    };
    let w = s.sim.world_mut();
    bf_sim::war::crisis::open_war(w, vec![ger], foes, u32::MAX, none, today, false);
    for _ in 0..days {
        s.sim.step();
    }
    (s, days)
}

fn index(s: &Session, tag: &str) -> u16 {
    let mut all = s.world().countries.iter();
    all.position(|(_, c)| c.tag == tag).unwrap() as u16
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn a_front_against_a_coalition() {
    let rules = rules_env::rules_env();
    let names = GameData::profile(&root().join("data"), "play").expect("play");
    let d = GameData::load_with(&root(), &names).expect("game data");
    rules.set(&names);
    let user = std::env::temp_dir().join(format!("bf-shots-west-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for me in ["GER", "FRA"] {
        let s = third_week(&d, me);
        let home = user.join(me);
        let mut h = harness(home.clone(), "pt-BR", egui::vec2(1920.0, 1080.0));
        pick_case::open(&mut h, &home, &s, me);
        let hesse = d.border_rules.state_ids["DEU-HE"];
        let texel = inside(&h, hesse);
        for (n, what, lens, zoom) in [
            ("600", "political", Lens::Political, 1.6),
            ("601", "war", Lens::War, 1.6),
            ("602", "fronts", Lens::Fronts, 1.6),
            ("603", "fronts-near", Lens::Fronts, 3.0),
        ] {
            let v = h.state_mut().shared.map_view.as_mut().unwrap();
            v.lens = lens;
            v.camera.as_mut().unwrap().look_at(texel, zoom);
            settle(&mut h);
            shot(&mut h, THEME, &format!("{n}-{what}-{me}"));
        }
        // The lens has the tab's name: the click below is for the tab.
        h.state_mut().shared.map_view.as_mut().unwrap().lens = Lens::Political;
        h.key_press(egui::Key::K);
        settle(&mut h);
        shot(&mut h, THEME, &format!("604-war-window-{me}"));
        assert!(click_containing(&mut h, "Frentes"), "no tab");
        settle(&mut h);
        shot(&mut h, THEME, &format!("605-fronts-tab-{me}"));
    }
    rules.set("");
    let _ = std::fs::remove_dir_all(&user);
}
