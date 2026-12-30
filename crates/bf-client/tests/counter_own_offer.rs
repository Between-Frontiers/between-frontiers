//! The table that counters a proposal received starts at the answer of who proposed it: its own
//! proposal, which it accepts. Each clause tells what it moves from there, and the draft left as
//! it came is accepted, not sent back. Brazil, played, and the mutual defence Bolivia proposes.
//! Prints: `cargo test -p bf-client --release --test counter_own_offer -- --ignored`; images in
//! `target/screenshots/counter-own-offer/`.

mod common;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::treaty_meter;
use bf_client::treaty_view::{Likely, Weighed};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::Pending;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;
use shots::{open, root, write_campaign};
use treaty_drag_case::{H, draft, game, until, weighed};

const ID: u32 = 900;
const THEME: &str = "counter-own-offer";

fn clause(kind: ClauseKind, giver: Side, receiver: Side) -> Clause {
    Clause {
        kind,
        giver,
        receiver,
        until: None,
        note: None,
    }
}

/// Bolivia's proposal on Brazil's table, with the rules the player's game has.
fn proposed(rules: &str) -> Session {
    let d = GameData::load_with(&root(), rules).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.sim.run_until(Date::new(1925, 1, 7));
    let table = &mut s.sim.world_mut().treaties.table;
    table.open.retain(|p| p.to != "BRA");
    table.open.push(Pending {
        id: ID,
        from: "BOL".into(),
        to: "BRA".into(),
        proposal: Proposal {
            side_a: vec!["BOL".into()],
            side_b: vec!["BRA".into()],
            clauses: vec![clause(ClauseKind::Defence, Side::All, Side::All)],
            term_years: Some(10),
            notice_years: 1,
        },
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

fn press(h: &mut H, part: &str) {
    until(h, part, |h| button(h, part).is_some());
    button(h, part).unwrap().scroll_to_me();
    h.run_steps(4);
    button(h, part).unwrap().click();
    wait(h);
}

/// Opens the proposal and puts it on the table to be countered.
fn counter(h: &mut H, english: bool) {
    until(h, "the table never came", |h| {
        game(h).snapshot().treaty_table.is_some()
    });
    h.state_mut().shared.keys.set_hint_mode(false);
    h.key_press(egui::Key::J);
    wait(h);
    let (offer, counter) = if english {
        ("proposes an agreement", "Counter…")
    } else {
        ("propõe um acordo", "Contrapropor…")
    };
    press(h, offer);
    press(h, counter);
    assert_eq!(draft(h), proposal_seen());
    weighed(h);
}

/// The proposal as the draft holds it: the player first.
fn proposal_seen() -> Proposal {
    Proposal {
        side_a: vec!["BRA".into()],
        side_b: vec!["BOL".into()],
        clauses: vec![clause(ClauseKind::Defence, Side::All, Side::All)],
        term_years: Some(10),
        notice_years: 1,
    }
}

fn answer(h: &mut H) -> Weighed {
    weighed(h);
    let w = game(h).snapshot().treaty_draft.unwrap();
    wait(h);
    (*w).clone()
}

/// Puts a payment on the draft, by Brazil or by Bolivia.
fn pay(h: &mut H, dollars: i64, brazil: bool) -> Weighed {
    let kind = ClauseKind::Payment {
        amount: Fixed::from_int(dollars),
    };
    let (giver, receiver) = if brazil {
        (Side::Senior, Side::Junior)
    } else {
        (Side::Junior, Side::Senior)
    };
    let mut p = draft(h);
    p.clauses.truncate(1);
    p.clauses.push(clause(kind, giver, receiver));
    game(h).journal_window_mut().table.draft.as_mut().unwrap().1 = p;
    h.run_steps(2);
    answer(h)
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
fn the_table_starts_from_what_it_proposed() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let s = proposed(&rules);
    let user = folder("counter-own-offer");
    let save = write_campaign(&user, &s, "Rio", "BRA");
    let mut h = common::layout::app(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, save);
    counter(&mut h, false);

    // As it came: it accepts, no clause moves anything, and there is nothing to send.
    let w = answer(&mut h);
    assert!(w.unchanged(), "{:?}", w.own);
    assert_eq!(w.likely, Some(Likely::Accept));
    assert_eq!(w.own.as_ref().unwrap().moves, [0.0]);
    let r = treaty_meter::read(&w, 1e9);
    assert_eq!((r.words, r.signs), ("table-meter-own", true), "{r:?}");
    assert!(button(&h, "Aceitar como está").is_some());
    assert!(button(&h, "Enviar a contraproposta").is_none());

    // A little for Bolivia: it still accepts, and the payment tells what it moved.
    let w = pay(&mut h, 100_000, true);
    let own = w.own.clone().unwrap();
    assert!(!own.same);
    assert_eq!(own.moves[0], 0.0);
    assert!(own.moves[1] > 0.0, "{own:?}");
    assert_eq!(w.likely, Some(Likely::Accept));
    assert!(button(&h, "Enviar a contraproposta").is_some());
    assert!(button(&h, "Aceitar como está").is_none());

    // Too much from Bolivia: below what it had proposed.
    let w = pay(&mut h, 200_000_000, false);
    assert!(w.own.as_ref().unwrap().moves[1] < 0.0);
    assert!(w.margin() < 0.0);
    assert_ne!(w.likely, Some(Likely::Accept));
    assert!(!treaty_meter::read(&w, 1e9).signs);

    // Back to what it proposed, accepting it goes to the page that signs.
    game(&mut h)
        .journal_window_mut()
        .table
        .draft
        .as_mut()
        .unwrap()
        .1 = proposal_seen();
    h.run_steps(2);
    assert!(answer(&mut h).unchanged());
    press(&mut h, "Aceitar como está");
    let table = &game(&mut h).journal_window_mut().table;
    assert_eq!((table.counter, table.confirm), (None, Some((ID, true))));
    until(&mut h, "the page that signs", |h| {
        button(h, "Assinar o acordo").is_some()
    });
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn prints() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let s = proposed(&rules);
    let user = folder("counter-own-offer-prints");
    for (locale, name, size, account) in [
        ("pt-BR", "pt-1280", egui::vec2(1280.0, 720.0), "Ver conta"),
        ("pt-BR", "pt-1600", egui::vec2(1600.0, 900.0), "Ver conta"),
        ("en", "en-1280", egui::vec2(1280.0, 720.0), "See account"),
    ] {
        let home = user.join(name);
        let save = write_campaign(&home, &s, "Rio", "BRA");
        let mut h = shots::harness(home, locale, size);
        open(&mut h, save);
        counter(&mut h, locale == "en");
        answer(&mut h);
        shots::shot(&mut h, THEME, &format!("1-as-it-came-{name}"));
        press(&mut h, account);
        shots::shot(&mut h, THEME, &format!("2-account-{name}"));
        pay(&mut h, 2_000_000, false);
        shots::shot(&mut h, THEME, &format!("3-bolivia-pays-{name}"));
        pay(&mut h, 200_000_000, false);
        shots::shot(&mut h, THEME, &format!("4-too-much-{name}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
