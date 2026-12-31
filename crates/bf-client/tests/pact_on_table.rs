//! A guarantee proposed to the player says who asks and who gives, why, and what the player could
//! send today: Switzerland asks Brazil, played, for the guarantee of its border.
//! Prints: `cargo test -p bf-client --release --test pact_on_table -- --ignored`; images in
//! `target/screenshots/pact-on-table/`.

mod common;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_sim::alliance::{DealKind, deal_proposal};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty_table::Pending;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;
use shots::{open, root, write_campaign};
use treaty_drag_case::{H, game, until};

const THEME: &str = "pact-on-table";

fn proposed(rules: &str) -> Session {
    let d = GameData::load_with(&root(), rules).expect("game data");
    let start = Date::new(1925, 1, 1);
    let alliance = d.rules().ai_alliance.expect("the alliance system");
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.sim.run_until(Date::new(1925, 1, 7));
    let table = &mut s.sim.world_mut().treaties.table;
    table.open.retain(|p| p.to != "BRA");
    table.open.push(Pending {
        id: 900,
        from: "CHE".into(),
        to: "BRA".into(),
        proposal: deal_proposal(&alliance.rules, DealKind::Guarantee, "BRA", "CHE"),
        sent: Date::new(1925, 1, 5),
        deadline: Date::new(1925, 2, 2),
        round: 1,
    });
    s
}

fn wait(h: &mut H) {
    h.event(egui::Event::PointerGone);
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

fn button<'a>(h: &'a H, part: &'a str) -> Option<egui_kittest::Node<'a>> {
    h.query_all(by().label_contains(part))
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
}

fn says(h: &H, part: &str) -> bool {
    h.query_all(by().label_contains(part)).next().is_some()
}

/// Opens the proposal from the journal.
fn received(h: &mut H, offer: &str) {
    until(h, "the table never came", |h| {
        game(h).snapshot().treaty_table.is_some()
    });
    h.state_mut().shared.keys.set_hint_mode(false);
    h.key_press(egui::Key::J);
    wait(h);
    until(h, offer, |h| button(h, offer).is_some());
    button(h, offer).unwrap().scroll_to_me();
    h.run_steps(4);
    button(h, offer).unwrap().click();
    wait(h);
}

fn play() -> String {
    GameData::profile(&root().join("data"), "play").expect("the play profile")
}

fn folder(name: &str) -> std::path::PathBuf {
    let user = std::env::temp_dir().join(format!("bf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    user
}

#[test]
fn it_says_who_asks_and_what_brazil_can_send() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let user = folder("pact-on-table");
    let save = write_campaign(&user, &proposed(&rules), "Rio", "BRA");
    let mut h = common::layout::app(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, save);
    received(&mut h, "A Suíça pede a nossa garantia");
    until(&mut h, "who guarantees whom", |h| {
        says(h, "A Suíça pede que o Brasil garanta a fronteira dela")
    });
    assert!(says(&h, "O que podemos enviar hoje"));
    assert!(says(&h, "Nada: não há caminho"));
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn prints() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let s = proposed(&rules);
    let user = folder("pact-on-table-prints");
    for (locale, name, size, offer) in [
        (
            "pt-BR",
            "pt-1280",
            egui::vec2(1280.0, 720.0),
            "A Suíça pede a nossa garantia",
        ),
        (
            "pt-BR",
            "pt-1600",
            egui::vec2(1600.0, 900.0),
            "A Suíça pede a nossa garantia",
        ),
        (
            "en",
            "en-1280",
            egui::vec2(1280.0, 720.0),
            "asks for our guarantee",
        ),
    ] {
        let home = user.join(name);
        let save = write_campaign(&home, &s, "Rio", "BRA");
        let mut h = shots::harness(home, locale, size);
        open(&mut h, save);
        shots::shot(&mut h, THEME, &format!("1-notice-{name}"));
        received(&mut h, offer);
        shots::shot(&mut h, THEME, &format!("2-received-{name}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
