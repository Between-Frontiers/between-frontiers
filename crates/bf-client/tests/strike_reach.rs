//! The nuclear use counts what reaches the target (FN3, `launcher_range`), in the game the player
//! opens (profile `play`): Germany at war with the United States in 1925, with 100 warheads. On
//! B-29s alone none leaves, and the window says why and which launcher would reach; with ten jet
//! bombers a part leaves, and the confirmation says how many of the total.
//! The prints, in both languages: `cargo test -p bf-client --test strike_reach -- --ignored`;
//! images in `target/screenshots/strike-reach/`.

#[path = "common/rules_env.rs"]
#[allow(dead_code)] // The rules here are the profile's: `set` is not used.
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::{forces_view, nuclear_view};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::Proposal;
use bf_sim::war::nuclear_use::{Mode, Use, strike};
use bf_sim::war::{Formation, Military};
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::*;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn play() -> (rules_env::RulesEnv, GameData) {
    let env = rules_env::rules_env();
    // SAFETY: every test here holds the lock while it loads the data and draws.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let data = GameData::load(&root()).expect("game data");
    (env, data)
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// `elements` of generation `g` of `key`, in Germany's forces.
fn give(m: &Military, w: &mut GameWorld, key: &str, g: u8, elements: Fixed) {
    let c = usize::from(ix(w, "GER"));
    w.war.countries[c].formations.push(Formation {
        unit: m.unit(key).unwrap(),
        generation: g,
        elements,
        colonial: false,
        called_up: false,
        equipment: Vec::new(),
        training: Fixed::ONE,
        raised: true,
        refit: Vec::new(),
    });
}

/// Germany at war with the United States: 100 warheads on 60 B-29s and `jets` jet bombers.
fn at_war(d: &GameData, jets: i64) -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "GER".into() });
    s.sim.step();
    let m = d.rules().war.expect("war rules").0;
    let w = s.sim.world_mut();
    give(&m, w, "nuclear_warhead", 1, Fixed::from_int(100));
    give(&m, w, "strategic_bomber", 0, Fixed::from_int(60));
    if jets > 0 {
        give(&m, w, "strategic_bomber", 1, Fixed::from_int(jets));
    }
    let (ger, usa) = (ix(w, "GER"), ix(w, "USA"));
    let none = Proposal {
        side_a: vec!["GER".into()],
        side_b: vec!["USA".into()],
        clauses: Vec::new(),
        term_years: None,
        notice_years: 0,
    };
    let at = Date::new(1925, 1, 2);
    bf_sim::war::crisis::open_war(w, vec![ger], vec![usa], u32::MAX, none, at, false);
    s
}

/// The window offers what the simulation launches, for none, a part and all of the arsenal.
#[test]
fn the_window_offers_what_the_simulation_launches() {
    let (_env, d) = play();
    let m = d.rules().war.expect("war rules").0;
    for (jets, reach) in [(0, 0), (10, 20), (50, 100)] {
        let s = at_war(&d, jets);
        let w = s.world();
        let (ger, usa) = (ix(w, "GER"), ix(w, "USA"));
        let v = nuclear_view::strike_view(w, &m, ger, usa, 0).expect("warheads on launchers");
        assert_eq!((v.deliverable, v.ready), (reach, 100), "{jets} jet bombers");
        let all = Use {
            by: ger,
            target: usa,
            mode: Mode::Counterforce,
            warheads: 100,
            answer: false,
        };
        let done = strike(&m, &mut w.clone(), &all, Date::new(1925, 1, 9));
        let launched = done.map_or(0, |s| u64::from(s.launched));
        assert_eq!(launched, v.deliverable, "{jets} jet bombers");
        // The B-29 falls short, and the jet bomber is the first of its type that does not.
        let short = &v.short[0];
        assert_eq!(short.launcher.unit, "strategic_bomber");
        assert_eq!(short.launcher.km, Some(2600));
        assert!(short.away > 2600 && short.away < 7200, "{} km", short.away);
        let jet = v.would.iter().find(|l| l.unit == "strategic_bomber");
        assert_eq!(jet.map(|l| (l.generation, l.km)), Some((2, Some(7200))));
    }
}

/// The test asks for one whole warhead, as the simulation does: two halves are not one.
#[test]
fn two_halves_are_not_a_warhead_to_test() {
    let (_env, d) = play();
    let r = d.rules();
    let m = r.war.as_ref().expect("war rules").0.clone();
    let setup = (r.fight.as_ref()).and_then(|f| f.programme.clone());
    let (setup, tree) = (setup.expect("a programme"), r.tree.clone().expect("a tree"));
    let whole = |parts: &[Fixed]| {
        let mut w = d.new_world();
        for &p in parts {
            give(&m, &mut w, "nuclear_warhead", 0, p);
        }
        let ger = usize::from(ix(&w, "GER"));
        let v = forces_view::programme_view(&w, &r.catalogue, &m, &setup, &tree, ger);
        let v = v.expect("the programme's reading");
        (v.warheads > 1.0, v.whole)
    };
    let part = Fixed::from_ratio(3, 5);
    assert_eq!(whole(&[part, part]), (true, false));
    assert_eq!(whole(&[part, Fixed::ONE]), (true, true));
}

fn settle(h: &mut H) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn says(h: &H, part: &str) -> bool {
    h.query_all(by().label_contains(part)).next().is_some()
}

/// The war window of `s`, at the nuclear use.
fn window(name: &str, s: &Session, locale: &str, size: egui::Vec2, at: &str) -> H {
    let home = std::env::temp_dir().join(format!("bf-strike-{}/{name}", std::process::id()));
    let save = write_campaign(&home, s, "Alcance", "GER");
    let mut h = harness(home, locale, size);
    open(&mut h, save);
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::W);
    settle(&mut h);
    scroll(&mut h, at);
    h
}

fn scroll(h: &mut H, part: &str) {
    let mut all = h.query_all(by().label_contains(part));
    let n = all
        .next()
        .unwrap_or_else(|| panic!("not on screen: {part}"));
    n.scroll_to_me();
    drop(all);
    settle(h);
}

/// The button whose words start with `part`: whether it can be pressed, and where it is.
fn button(h: &H, part: &str) -> Option<(bool, egui::Pos2)> {
    h.query_all(by().label_contains(part)).find_map(|n| {
        let node = n.accesskit_node();
        let named = node.label().is_some_and(|l| l.starts_with(part));
        (named && node.role() == egui::accesskit::Role::Button)
            .then(|| (!node.is_disabled(), n.rect().center()))
    })
}

fn press(h: &mut H, part: &str) {
    scroll(h, part);
    let (_, at) = button(h, part).unwrap_or_else(|| panic!("no button: {part}"));
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(4);
    h.hover_at(egui::pos2(4.0, 4.0));
    settle(h);
}

struct Words {
    locale: &'static str,
    none: &'static str,
    launch: &'static str,
    see: &'static str,
    sheet: &'static str,
    part: &'static str,
}

const WORDS: [Words; 2] = [
    Words {
        locale: "pt-BR",
        none: "Nenhum lançador alcança Washington",
        launch: "Lançar…",
        see: "Ver Bombardeiros estratégicos",
        sheet: "Bombardeiros estratégicos",
        part: "Sai 1 das 100 ogivas prontas: só 20 alcançam o alvo.",
    },
    Words {
        locale: "en",
        none: "No launcher reaches Washington",
        launch: "Launch…",
        see: "See Strategic bombers",
        sheet: "Strategic bombers",
        part: "1 of the 100 warheads ready leaves: only 20 can reach the target.",
    },
];

/// Blocked, with the reason and a way out that leads to the launcher's sheet; with a part in
/// reach, the confirmation says how many of the total leave.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn prints_of_the_reach() {
    let (_env, d) = play();
    let (none, part) = (at_war(&d, 0), at_war(&d, 10));
    for t in WORDS {
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
            let print = |h: &mut H, name: &str| {
                shot(
                    h,
                    "strike-reach",
                    &format!("{name}-{}-{}", t.locale, size.x),
                );
            };
            let mut h = window("none", &none, t.locale, size, t.none);
            assert_eq!(button(&h, t.launch).map(|b| b.0), Some(false), "blocked");
            scroll(&mut h, t.see);
            print(&mut h, "none-reaches");
            press(&mut h, t.see);
            assert!(!says(&h, t.none), "the war window closed");
            assert!(says(&h, t.sheet), "the launcher's sheet");
            print(&mut h, "launcher-sheet");
            let mut h = window("part", &part, t.locale, size, t.launch);
            assert!(!says(&h, t.none));
            press(&mut h, t.launch);
            scroll(&mut h, t.part);
            print(&mut h, "part-confirm");
        }
    }
}
