//! Prints of "New forces" in the Defence folder, the nine cases of its drawing and those it left
//! open: the catalogue, a type with no room in the budget, a treaty's cap, the ladder, what is
//! bought abroad, the table that leads there, orders one after the other and the queue.
//! `cargo test -p bf-client --test shots_new_forces -- --ignored`; images in
//! `target/screenshots/new-forces/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;

use bf_client::screens::forces;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Agreement, AgreementStatus, ArmsCap, ArmsCategory, Clause, ClauseKind, Side};
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::*;

const THEME: &str = "new-forces";
const RULES: &str = "war,crisis,forces,ai_budget,threat_orders,equip_abroad,arms_by_type";
const SMALL: egui::Vec2 = egui::vec2(1280.0, 720.0);
const LARGE: egui::Vec2 = egui::vec2(1920.0, 1080.0);

/// What was not found to press: the prints go on, and the test fails at the end with the list.
static MISSED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

type H = egui_kittest::Harness<'static, bf_client::App>;

fn settle(h: &mut H) {
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

/// Clicks the line or the button whose label starts with `part`, scrolled into view. The title of
/// a fold is a label that takes clicks: it is asked for with the "·" after its name.
fn press(h: &mut H, part: &str) {
    let fold = part.ends_with('·');
    let button = |h: &H, view: bool| {
        let all = h.query_all(by().label_contains(part));
        let mut all = all.filter(|n| {
            let node = n.accesskit_node();
            let text = matches!(
                node.role(),
                egui::accesskit::Role::Label | egui::accesskit::Role::Cell
            );
            // A label's text is its value.
            let said = node.label().or_else(|| node.value());
            text == fold && said.is_some_and(|l| l.starts_with(part))
        });
        all.next().map(|n| {
            if view {
                n.scroll_to_me();
            }
            n.rect().center()
        })
    };
    button(h, true);
    settle(h);
    let Some(at) = button(h, false) else {
        MISSED.lock().unwrap().push(part.to_owned());
        return;
    };
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(4);
    // Off what was clicked, so no tip covers the print.
    h.hover_at(egui::pos2(4.0, 4.0));
    settle(h);
}

/// Scrolls until the line that starts with `part` is in sight.
fn reveal(h: &mut H, part: &str) {
    let found = {
        let mut all = h.query_all(by().label_contains(part));
        let line = all.find(|n| {
            let node = n.accesskit_node();
            let said = node.label().or_else(|| node.value());
            said.is_some_and(|l| l.starts_with(part))
        });
        line.map(|n| n.scroll_to_me()).is_some()
    };
    if !found {
        MISSED.lock().unwrap().push(part.to_owned());
    }
    settle(h);
}

/// `tag` in 1925, with `orders` placed on the first day.
fn campaign(tag: &str, orders: &[(&str, u32)], until: Date) -> Session {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    for (unit, elements) in orders {
        s.submit(GameCommand::OrderForces {
            tag: tag.into(),
            unit: (*unit).into(),
            elements: *elements,
            colonial: *unit == "light_infantry",
        });
    }
    s.sim.run_until(until);
    s
}

/// No room left in the military budget: the orders stall.
fn without_room(s: &mut Session, tag: &str, until: Date) {
    s.submit(GameCommand::SetStatePurchases {
        tag: tag.into(),
        goods: None,
        military: Some(0),
    });
    s.sim.run_until(until);
}

/// A treaty's cap on the submarines of `tag` with room for one more. For the screen: no
/// agreement of 1925 limits a country's submarines to other than none.
fn one_more_submarine(s: &mut Session, tag: &str) {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let military = data.rules().war.expect("war rules").0;
    let unit = military.unit("submarine").expect("submarine");
    let w = s.sim.world_mut();
    let me = w.countries.iter().position(|(_, c)| c.tag == tag);
    let army = &w.war.countries[me.expect("the country")];
    let held: Fixed = (army.formations.iter())
        .filter(|f| f.unit == unit)
        .map(|f| f.elements)
        .sum();
    let asked: Fixed = (army.queue.iter())
        .filter(|o| o.unit == "submarine")
        .map(|o| o.ordered - o.delivered)
        .sum();
    let max = (held + asked).to_int_trunc() as u32 + 1;
    w.treaties.sign(Agreement {
        id: 0,
        key: "test_submarines".into(),
        side_a: vec![tag.into()],
        side_b: vec!["FRA".into()],
        signed: 1925,
        term_years: None,
        notice_years: 0,
        kept: vec![Clause {
            kind: ClauseKind::ArmsLimit {
                caps: vec![ArmsCap {
                    party: tag.into(),
                    category: ArmsCategory::Submarines,
                    max,
                }],
            },
            giver: Side::Senior,
            receiver: Side::Junior,
            until: None,
            note: None,
        }],
        status: AgreementStatus::InForce,
    });
}

fn folder(name: &str, s: &Session, tag: &str, locale: &str, size: egui::Vec2) -> H {
    let home = std::env::temp_dir().join(format!("bf-new-forces-{}/{name}", std::process::id()));
    let save = write_campaign(&home, s, "Defesa", tag);
    let mut h = harness(home, locale, size);
    open(&mut h, save);
    settle(&mut h);
    for key in [egui::Key::G, egui::Key::T] {
        h.key_press(key);
        settle(&mut h);
    }
    h
}

/// The sheet of a type, from the catalogue.
fn sheet(h: &mut H, name: &str) {
    forces::open_orders(&h.ctx);
    settle(h);
    press(h, name);
}

fn print(h: &mut H, name: &str) {
    shot(h, THEME, name);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn the_cases_of_new_forces() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let orders = [
        ("infantry", 6),
        ("light_infantry", 4),
        ("destroyer", 6),
        ("cruiser", 2),
        ("fighter", 24),
        ("submarine", 3),
        ("artillery", 5),
    ];
    let mut britain = campaign("GBR", &orders, Date::new(1925, 9, 2));
    // A: the catalogue. D: the ladder of five. H: an order of years, and the way back.
    for (locale, lang, fighters, carriers) in [
        ("pt-BR", "pt", "Caças", "Porta-aviões"),
        ("en", "en", "Fighters", "Aircraft carriers"),
    ] {
        let mut h = folder(&format!("a-{lang}"), &britain, "GBR", locale, SMALL);
        // F: the table with its bar, a filter on.
        print(&mut h, &format!("f-table-{lang}"));
        press(&mut h, if lang == "en" { "Sea" } else { "Mar" });
        print(&mut h, &format!("f-table-sea-{lang}"));
        forces::open_orders(&h.ctx);
        settle(&mut h);
        print(&mut h, &format!("a-catalogue-{lang}"));
        press(
            &mut h,
            if lang == "en" {
                "Strategic ·"
            } else {
                "Estratégico ·"
            },
        );
        print(&mut h, &format!("a-strategic-{lang}"));
        sheet(&mut h, fighters);
        print(&mut h, &format!("d-fighters-{lang}"));
        reveal(&mut h, if lang == "en" { "5th · " } else { "5ª · " });
        print(&mut h, &format!("d-fighters-ladder-{lang}"));
        sheet(&mut h, carriers);
        print(&mut h, &format!("h-carrier-{lang}"));
        press(
            &mut h,
            if lang == "en" {
                "Build 1 "
            } else {
                "Construir 1 "
            },
        );
        print(&mut h, &format!("h-carrier-placed-{lang}"));
        // Three clicks on the same button, the last one taken back.
        sheet(&mut h, fighters);
        for _ in 0..3 {
            press(
                &mut h,
                if lang == "en" {
                    "Produce 1 "
                } else {
                    "Fabricar 1 "
                },
            );
        }
        print(&mut h, &format!("j-three-{lang}"));
        press(&mut h, if lang == "en" { "Undo" } else { "Desfazer" });
        print(&mut h, &format!("j-sent-{lang}"));
        // I: the queue, and a cancellation asked.
        forces::open_queue(&h.ctx);
        settle(&mut h);
        print(&mut h, &format!("i-queue-{lang}"));
        press(&mut h, if lang == "en" { "Cancel" } else { "Cancelar" });
        print(&mut h, &format!("i-queue-cancel-{lang}"));
    }
    // The smallest window, and the largest.
    let mut h = folder("small", &britain, "GBR", "pt-BR", egui::vec2(960.0, 540.0));
    print(&mut h, "f-table-960");
    forces::open_orders(&h.ctx);
    settle(&mut h);
    print(&mut h, "a-catalogue-960");
    sheet(&mut h, "Caças");
    print(&mut h, "d-fighters-960");
    sheet(&mut h, "Porta-aviões");
    print(&mut h, "h-carrier-960");
    press(&mut h, "Construir 1 ");
    print(&mut h, "h-carrier-placed-960");
    forces::open_queue(&h.ctx);
    settle(&mut h);
    print(&mut h, "i-queue-960");
    let mut h = folder("large", &britain, "GBR", "pt-BR", LARGE);
    forces::open_orders(&h.ctx);
    settle(&mut h);
    print(&mut h, "a-catalogue-1920");
    sheet(&mut h, "Infantaria");
    print(&mut h, "g-infantry-1920");
    sheet(&mut h, "Porta-aviões");
    press(&mut h, "Construir 1 ");
    print(&mut h, "h-carrier-placed-1920");
    drop(h);

    // C: three submarines asked under a cap with room for one.
    one_more_submarine(&mut britain, "GBR");
    let mut h = folder("cap", &britain, "GBR", "pt-BR", SMALL);
    sheet(&mut h, "Submarinos");
    press(&mut h, "+10");
    print(&mut h, "c-submarines-cap");
    drop(h);
    // B: no room in the budget. The worst case of the sheet: the cap over it too.
    without_room(&mut britain, "GBR", Date::new(1925, 11, 2));
    let mut h = folder("poor", &britain, "GBR", "pt-BR", SMALL);
    sheet(&mut h, "Infantaria");
    print(&mut h, "b-infantry-no-room");
    sheet(&mut h, "Submarinos");
    press(&mut h, "+10");
    print(&mut h, "c-submarines-cap-no-room");
    forces::open_queue(&h.ctx);
    settle(&mut h);
    print(&mut h, "i-queue-stalled");
    sheet(&mut h, "Caças");
    press(&mut h, "Fabricar 1 ");
    print(&mut h, "j-sent-no-room");
    drop(h);
    // An order for the colonies, one of ships and one of aircraft, each with what cancelling does.
    let few = [("light_infantry", 4), ("submarine", 3), ("fighter", 24)];
    let s = campaign("GBR", &few, Date::new(1925, 2, 2));
    let mut h = folder("colonial", &s, "GBR", "pt-BR", SMALL);
    // From the table, to which closing the queue comes back.
    press(&mut h, "Em preparo");
    print(&mut h, "i-queue-colonial");
    press(&mut h, "Recolher");
    print(&mut h, "i-queue-closed-to-table");
    drop(h);

    // E: what is bought abroad, and a treaty that bans the type (Germany's aircraft).
    for (tag, unit) in [("HUN", "cavalry"), ("CHL", "fighter"), ("GER", "infantry")] {
        let s = campaign(tag, &[(unit, 4)], Date::new(1925, 3, 2));
        let mut h = folder(tag, &s, tag, "pt-BR", SMALL);
        forces::open_orders(&h.ctx);
        settle(&mut h);
        print(&mut h, &format!("e-catalogue-{tag}"));
        press(&mut h, "Caças");
        print(&mut h, &format!("e-fighters-{tag}"));
        if tag == "CHL" {
            reveal(&mut h, "5ª · ");
            print(&mut h, "e-fighters-ladder-CHL");
            forces::open_queue(&h.ctx);
            settle(&mut h);
            print(&mut h, "i-queue-abroad");
        }
    }
    // Nothing on order, and a type no one makes yet.
    let s = campaign("CHL", &[], Date::new(1925, 2, 2));
    let mut h = folder("empty", &s, "CHL", "pt-BR", SMALL);
    sheet(&mut h, "Helicópteros");
    print(&mut h, "x-locked");
    forces::open_queue(&h.ctx);
    settle(&mut h);
    print(&mut h, "x-queue-empty");
    let home = std::env::temp_dir().join(format!("bf-new-forces-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(home);
    let missed = MISSED.lock().unwrap();
    assert!(missed.is_empty(), "no button: {missed:?}");
}

/// Three orders one after the other and the last taken back, with the switches the player's game
/// opens with.
#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn three_orders_in_the_players_game() {
    let _env = rules_env::rules_env();
    // SAFETY: the lock of `rules_env` is held to the end of the test.
    unsafe { std::env::set_var("BF_PROFILE", "play") };
    let britain = campaign("GBR", &[], Date::new(1925, 2, 4));
    let mut h = folder("play", &britain, "GBR", "pt-BR", SMALL);
    forces::open_orders(&h.ctx);
    settle(&mut h);
    sheet(&mut h, "Caças");
    for n in 1..=3 {
        press(&mut h, "Fabricar 1 ");
        print(&mut h, &format!("play-order-{n}"));
    }
    press(&mut h, "Desfazer");
    print(&mut h, "play-undo");
    forces::open_queue(&h.ctx);
    settle(&mut h);
    print(&mut h, "play-queue");
    unsafe { std::env::remove_var("BF_PROFILE") };
    let missed = MISSED.lock().unwrap();
    assert!(missed.is_empty(), "no button: {missed:?}");
}
