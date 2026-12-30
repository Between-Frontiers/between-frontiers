//! The generation as a method of production on the sheet of a type (switch `generation_choice`),
//! in the game the player opens (profile `play`): one click chooses, the pace too, what the
//! country cannot equip says what it lacks, and at sea nothing is chosen until the player does.
//! The prints, in both languages: `cargo test -p bf-client --test generation_choice_screen --
//! --ignored`; images in `target/screenshots/generations/`.

#[path = "common/rules_env.rs"]
#[allow(dead_code)] // The rules here are the profile's: `set` is not used.
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::screens::forces;
use bf_sim::game::{GameCommand, Session};
use bf_sim::research::Stage;
use bf_sim::war::refit::Pace;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::*;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Britain in 1925 with 60,000 infantry of the first generation and the second within reach;
/// `pace`: its government chose it two months ago, at this pace. Without a choice the army
/// changes to the newest all the same.
fn britain(pace: Option<Pace>) -> Session {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    s.sim.step();
    let mil = data.rules().war.expect("war rules").0;
    let infantry = mil.unit("infantry").expect("infantry");
    let w = s.sim.world_mut();
    let me = (w.countries.iter()).position(|(_, c)| c.tag == "GBR");
    let me = me.expect("Britain");
    for &t in &mil.spec(infantry, 1).requires {
        w.research.stage[me][usize::from(t)] = Stage::Industrial;
    }
    let c = &mut w.war.countries[me];
    let first = (c.formations.iter_mut()).find(|f| f.unit == infantry && !f.colonial);
    first.expect("infantry in service").elements = Fixed::from_int(60);
    if let Some(pace) = pace {
        s.submit(GameCommand::SetGeneration {
            tag: "GBR".into(),
            unit: "infantry".into(),
            generation: Some(1),
            pace,
        });
    }
    s.sim.run_until(Date::new(1925, 3, 4));
    s
}

fn folder(name: &str, s: &Session, locale: &str, size: egui::Vec2) -> H {
    let home = std::env::temp_dir().join(format!("bf-generations-{}/{name}", std::process::id()));
    let save = write_campaign(&home, s, "Defesa", "GBR");
    let mut h = harness(home, locale, size);
    open(&mut h, save);
    settle(&mut h);
    for key in [egui::Key::G, egui::Key::T] {
        h.key_press(key);
        settle(&mut h);
    }
    h
}

/// Presses the button or the option whose words start with `part`, scrolled into view.
fn press(h: &mut H, part: &str) {
    use egui::accesskit::Role;
    let find = |h: &H, view: bool| {
        let mut all = h.query_all(by().label_contains(part));
        let n = all.find(|n| {
            let node = n.accesskit_node();
            matches!(node.role(), Role::Button | Role::RadioButton)
                && node.label().is_some_and(|l| l.starts_with(part))
        })?;
        if view {
            n.scroll_to_me();
        }
        Some(n.rect().center())
    };
    find(h, true).unwrap_or_else(|| panic!("no button: {part}"));
    settle(h);
    let at = find(h, false).unwrap();
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(4);
    h.hover_at(egui::pos2(4.0, 4.0));
    settle(h);
}

fn sheet(h: &mut H, name: &str) {
    forces::open_orders(&h.ctx);
    settle(h);
    press(h, name);
}

fn says(h: &H, part: &str) -> bool {
    h.query_all(by().label_contains(part)).next().is_some()
        || h.query_all(by().value(part)).next().is_some()
}

/// The words of the screen in each language: the type, its second generation, the choice made,
/// the ships, and what is said where nothing was chosen.
const WORDS: [(&str, [&str; 7]); 2] = [
    (
        "pt-BR",
        [
            "Infantaria",
            "2ª · ",
            "Acelerado",
            "Escolha feita.",
            "Contratorpedeiros",
            "Sem uma escolha sua",
            "Sempre a mais nova",
        ],
    ),
    (
        "en",
        [
            "Infantry",
            "2nd · ",
            "Fast",
            "Chosen.",
            "Destroyers",
            "Without a choice",
            "Always the newest",
        ],
    ),
];

#[test]
fn one_click_chooses_the_generation_and_another_the_pace() {
    let env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let s = britain(None);
    for (locale, [infantry, second, fast, chosen, ships, none, newest]) in WORDS {
        let mut h = folder(locale, &s, locale, egui::vec2(1600.0, 1000.0));
        sheet(&mut h, infantry);
        assert!(says(&h, newest), "{locale}: no choice on the sheet");
        assert!(!says(&h, chosen), "{locale}: chosen before the click");
        press(&mut h, second);
        assert!(says(&h, chosen), "{locale}: the generation was not chosen");
        press(&mut h, fast);
        assert!(says(&h, chosen), "{locale}: the pace was not chosen");
        sheet(&mut h, ships);
        assert!(
            says(&h, none),
            "{locale}: the ships do not say that nothing is chosen"
        );
        press(&mut h, newest);
        assert!(says(&h, chosen), "{locale}: the ships were not chosen");
    }
    unsafe { std::env::remove_var("BF_PROFILE") };
    drop(env);
}

/// The line of the older generation in service leads to the change, whose row then shows whole;
/// the ladder over it says it is the order's. An army that is changing already is shown the
/// change, and one whose change is on hold is led to the pace, where one click takes it up again.
#[test]
fn the_older_generation_leads_to_its_change() {
    let env = rules_env::rules_env();
    // SAFETY: as above.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let (on_hold, by_itself) = (britain(Some(Pace::Hold)), britain(None));
    for (locale, unit, order, to, see, newest, chosen) in [
        (
            "pt-BR",
            "Infantaria",
            "Geração do pedido",
            "Trocar para a 2ª",
            "Ver a troca para a 2ª",
            "Sempre a mais nova",
            "Escolha feita.",
        ),
        (
            "en",
            "Infantry",
            "Generation of the order",
            "Change to the 2nd",
            "See the change to the 2nd",
            "Always the newest",
            "Chosen.",
        ),
    ] {
        let mut h = folder("lead", &on_hold, locale, egui::vec2(1280.0, 720.0));
        sheet(&mut h, unit);
        assert!(
            says(&h, &order.to_uppercase()),
            "{locale}: the ladder has no title"
        );
        assert!(!says(&h, see), "{locale}: nothing is changing");
        let at = |h: &H, words: &str| {
            let mut all = h.query_all(by().label_contains(words));
            all.next().expect("the change is on the sheet").rect()
        };
        assert!(at(&h, "Normal").top() > 600.0, "{locale}: led for nothing");
        press(&mut h, to);
        let pace = at(&h, "Normal");
        println!("{locale}: the pace is at {pace:?}");
        assert!(pace.top() > 370.0, "{locale}: the pace is not in sight");
        assert!(pace.bottom() < 560.0, "{locale}: the pace is not in sight");
        press(&mut h, "Normal");
        assert!(says(&h, chosen), "{locale}: the change was not taken up");
        let mut h = folder("led", &by_itself, locale, egui::vec2(1280.0, 720.0));
        sheet(&mut h, unit);
        assert!(says(&h, see), "{locale}: the change under way is not said");
        assert!(!says(&h, to), "{locale}: it asks for what is under way");
        let far = at(&h, newest);
        press(&mut h, see);
        let near = at(&h, newest);
        println!("{locale}: the row was at {far:?}, now at {near:?}");
        assert!(near.top() < far.top(), "{locale}: the sheet did not move");
        assert!(near.bottom() < 560.0, "{locale}: the row is not in sight");
    }
    unsafe { std::env::remove_var("BF_PROFILE") };
    drop(env);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn prints_of_the_choice() {
    let env = rules_env::rules_env();
    // SAFETY: as above.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let (before, under_way) = (britain(None), britain(Some(Pace::Fast)));
    let on_hold = britain(Some(Pace::Hold));
    for (locale, [infantry, second, .., ships, _, newest]) in WORDS {
        let (see_second, to_second) = if locale == "en" {
            ("See the change to the 2nd", "Change to the 2nd")
        } else {
            ("Ver a troca para a 2ª", "Trocar para a 2ª")
        };
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(1920.0, 1080.0)] {
            let print = |h: &mut H, name: &str| {
                shot(h, "generations", &format!("{name}-{locale}-{}", size.x));
            };
            let mut h = folder("before", &before, locale, size);
            sheet(&mut h, infantry);
            print(&mut h, "infantry-sheet");
            press(&mut h, see_second);
            print(&mut h, "infantry-led");
            press(&mut h, second);
            print(&mut h, "infantry-chosen");
            sheet(&mut h, ships);
            press(&mut h, newest);
            print(&mut h, "destroyers-chosen");
            drop(h);
            let mut h = folder("hold", &on_hold, locale, size);
            sheet(&mut h, infantry);
            print(&mut h, "infantry-on-hold");
            press(&mut h, to_second);
            print(&mut h, "infantry-on-hold-led");
            drop(h);
            let mut h = folder("after", &under_way, locale, size);
            sheet(&mut h, infantry);
            press(&mut h, second);
            print(&mut h, "infantry-under-way");
        }
    }
    unsafe { std::env::remove_var("BF_PROFILE") };
    drop(env);
}
