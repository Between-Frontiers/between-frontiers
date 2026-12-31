//! Prints of why a peace is refused (switch `war_will`, on in `play`): Brazil played, on the
//! negotiation table with an enemy that still wants the war. Uruguay, attacked by Brazil, asked to
//! pay for the peace; Argentina, attacked by Brazil, asked for a province; Argentina, that attacked
//! Brazil, asked for the plain peace; Argentina worn out by the war
//! (`land_price_in_war`), asked for a province it still holds, and for that and one it lost. Each with the reason under the pointer. Both languages at 1280 and Portuguese at 1600.
//! `cargo test -p bf-client --release --test shots_peace_answer -- --ignored`; images in
//! `target/screenshots/peace-answer/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::journal;
use bf_client::screens::treaty_table::TableUi;
use bf_client::treaty_view::{Bar, Likely};
use bf_sim::game::Session;
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::WarOn;
use bf_sim::war::support::Support;
use bf_sim::war::will::Stance;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::{Date, Fixed};
use shots::{harness, open, root, shot, write_campaign};
use treaty_drag_case::{H, game, until, weighed};

const THEME: &str = "peace-answer";
const ME: &str = "BRA";

fn clause(kind: ClauseKind, giver: Side, receiver: Side) -> Clause {
    Clause {
        kind,
        giver,
        receiver,
        until: None,
        note: None,
    }
}

/// `from` declared on `on` a month ago for its annexation; the support of a war just begun.
fn at_war(from: &str, on: &str) -> Session {
    let dir = root().join("data");
    let switches = bf_sim::data::GameData::switches_in(&dir).expect("switches");
    assert!(switches.war_will && switches.even_peace);
    let mut s = shots::session(ME, Date::new(1925, 2, 3), switches);
    let w = s.sim.world_mut();
    let index = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
    let (a, b) = (index(from), index(on));
    w.war.conflicts.wars.push(WarOn {
        id: 900,
        side_a: vec![a],
        side_b: vec![b],
        crisis: u32::MAX,
        demand: Proposal {
            side_a: vec![from.into()],
            side_b: vec![on.into()],
            clauses: vec![clause(ClauseKind::Union, Side::Junior, Side::Senior)],
            term_years: None,
            notice_years: 0,
        },
        since: (1925, 1, 5),
    });
    // The same guns on both sides: neither wants out for being far weaker.
    let army = w.war.countries[usize::from(index(ME))].formations.clone();
    for c in [a, b] {
        w.war.countries[usize::from(c)].formations = army.clone();
        w.war.fighting.support.retain(|x| x.country != c);
        w.war.fighting.support.push(Support {
            country: c,
            value: 620,
            groups: Vec::new(),
            weeks: 4,
            killed_before: 0,
            basic_before: Fixed::ZERO,
            momentum: Fixed::ZERO,
            terms: Default::default(),
            countdown: None,
            fallen: None,
            asked: 0,
        });
    }
    w.war.fighting.support.sort_by_key(|x| x.country);
    s
}

fn settle(h: &mut H) {
    for _ in 0..25 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn why_a_peace_is_refused() {
    let env = rules_env::rules_env();
    env.set(&bf_sim::data::GameData::profile(&root().join("data"), "play").expect("play"));
    let attacked = at_war(ME, "URY");
    let invaded = at_war(ME, "ARG");
    let attacker = at_war("ARG", ME);
    // Worn out by the war, with one province lost.
    let mut worn = at_war(ME, "ARG");
    let ids = bf_sim::data::GameData::load(&root()).expect("the data");
    let lost = ids.border_rules.state_ids["ARG-LITORAL"];
    let w = worn.sim.world_mut();
    let index = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
    let (me, foe) = (index(ME), index("ARG"));
    let region = w.econ.regions.iter().position(|r| r.state == lost).unwrap() as u32;
    w.war.fighting.control.push((region, me));
    let support = &mut w.war.fighting.support;
    support.iter_mut().find(|s| s.country == foe).unwrap().value = 250;
    let both = ClauseKind::CedeStates {
        states: vec!["ARG-BUENOS-AIRES".into(), "ARG-LITORAL".into()],
    };
    let payment = ClauseKind::Payment {
        amount: Fixed::from_int(100_000),
    };
    let land = ClauseKind::CedeStates {
        states: vec!["ARG-PATAGONIA".into()],
    };
    let rich = ClauseKind::CedeStates {
        states: vec!["ARG-BUENOS-AIRES".into()],
    };
    let cases = [
        (
            "01-attacked-pays",
            &attacked,
            "URY",
            Some(payment),
            Stance::Holds,
            ["paz sem perda", "at no loss"],
        ),
        (
            "02-attacked-land",
            &invaded,
            "ARG",
            Some(land),
            Stance::Holds,
            ["não cede", "refuses to give"],
        ),
        (
            "04-worn-one",
            &worn,
            "ARG",
            Some(rich),
            Stance::WantsOut,
            ["Não está ocupado", "neither occupied"],
        ),
        (
            "05-worn-two",
            &worn,
            "ARG",
            Some(both),
            Stance::WantsOut,
            ["não está ocupado", "neither occupied"],
        ),
        (
            "03-attacker",
            &attacker,
            "ARG",
            None,
            Stance::Fights,
            ["Ainda quer a guerra", "Still wants the war"],
        ),
    ];
    let user = std::env::temp_dir().join(format!("bf-shots-answer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (locale, lang, size, name) in [
        ("pt-BR", 0, egui::vec2(1280.0, 720.0), "pt-1280"),
        ("en", 1, egui::vec2(1280.0, 720.0), "en-1280"),
        ("pt-BR", 0, egui::vec2(1600.0, 900.0), "pt-1600"),
    ] {
        for (case, session, foe, asked, stance, line) in &cases {
            let home = user.join(format!("{name}-{case}"));
            let mut h = harness(home.clone(), locale, size);
            let save = write_campaign(&home, session, "Paz", ME);
            open(&mut h, save);
            until(&mut h, "the table never came", |h| {
                h.state().shared.world.is_some() && game(h).snapshot().treaty_table.is_some()
            });
            h.state_mut().shared.keys.set_hint_mode(false);
            h.key_press(egui::Key::J);
            h.run_steps(4);
            let w = game(&mut h).journal_window_mut();
            w.picked = Some(journal::TABLE.into());
            w.table = TableUi::peace(ME, foe);
            h.run_steps(4);
            if let Some(kind) = asked {
                let t = &mut game(&mut h).journal_window_mut().table;
                let clauses = &mut t.draft.as_mut().unwrap().1.clauses;
                // The land alone: with anything else in it the peace goes on without the land.
                if case.ends_with("one") {
                    clauses.clear();
                }
                clauses.push(clause(kind.clone(), Side::Junior, Side::Senior));
            }
            h.run_steps(2);
            weighed(&mut h);
            settle(&mut h);
            let w = game(&mut h)
                .snapshot()
                .treaty_draft
                .clone()
                .expect("weighed");
            let will = w.will.expect("at war");
            assert_eq!(will.reading.stance, *stance, "{case}");
            shot(&mut h, THEME, &format!("{case}-{name}"));
            let bar = case.ends_with("land").then_some(Bar::War);
            assert_eq!(w.bar, bar, "{case}");
            let counters = matches!(w.likely, Some(Likely::Counter(_)));
            assert_eq!(counters, case.ends_with("two"), "{case}: {w:?}");
            assert_eq!(w.kept.is_some(), case.contains("worn"), "{case}");
            let at = {
                let found = h.query_all(by().label_contains(line[lang])).next();
                found.expect("why it refuses").rect().center()
            };
            // The line under the title of a refusal by the land is the one with the reason.
            let below = if bar.is_some() { 24.0 } else { 0.0 };
            h.event(egui::Event::PointerMoved(at + egui::vec2(0.0, below)));
            settle(&mut h);
            shot(&mut h, THEME, &format!("{case}-why-{name}"));
        }
    }
    let _ = std::fs::remove_dir_all(&user);
}
