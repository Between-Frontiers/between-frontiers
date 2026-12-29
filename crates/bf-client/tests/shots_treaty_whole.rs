//! Prints of a peace that takes a whole country, with the player's profile (`play`): Brazil, at
//! war with Uruguay, on the negotiation table with its only state, a base and a payment; and the
//! agreements of Brazil three weeks after it sent that proposal twice on the same day: one signed,
//! with what it did, and one that could not be carried out, with the reason. Both languages at
//! 1280 × 720 and Portuguese at 1920 × 1080.
//! `cargo test -p bf-client --release --test shots_treaty_whole -- --ignored`; images in
//! `target/screenshots/treaty-whole/`.

#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use std::path::Path;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::journal;
use bf_client::screens::treaty_table::TableUi;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::Outcome;
use bf_sim::war::support::{Fall, Support};
use laplace_schelling::{Date, Fixed};
use shots::{harness, root, shot};
use treaty_drag_case::{H, game, until, weighed};

const THEME: &str = "treaty-whole";
const ME: &str = "BRA";
const FOE: &str = "URY";

fn proposal(kinds: Vec<(ClauseKind, bool)>) -> Proposal {
    let clause = |(kind, mine): (ClauseKind, bool)| Clause {
        kind,
        giver: if mine { Side::Senior } else { Side::Junior },
        receiver: if mine { Side::Junior } else { Side::Senior },
        until: None,
        note: None,
    };
    Proposal {
        side_a: vec![ME.into()],
        side_b: vec![FOE.into()],
        clauses: kinds.into_iter().map(clause).collect(),
        term_years: None,
        notice_years: 0,
    }
}

fn peace() -> Proposal {
    let land = vec![FOE.to_owned()];
    let amount = Fixed::from_int(1_000_000);
    proposal(vec![
        (ClauseKind::Payment { amount }, true),
        (
            ClauseKind::CedeStates {
                states: land.clone(),
            },
            false,
        ),
        (ClauseKind::Base { at: land }, false),
    ])
}

fn at_war(d: &bf_sim::data::GameData) -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: ME.into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    s.submit(GameCommand::Demand {
        tag: ME.into(),
        target: FOE.into(),
        demand: proposal(vec![(ClauseKind::Union, false)]),
        weeks: None,
    });
    for day in 3..28 {
        s.sim.run_until(Date::new(1925, 3, day));
        if let Some(c) = s.world().war.conflicts.crises.first().map(|c| c.id) {
            s.submit(GameCommand::Declare {
                tag: ME.into(),
                crisis: c,
                war: true,
            });
        }
    }
    assert!(!s.world().war.conflicts.wars.is_empty(), "at war");
    // Defeated: a country signs its end only then (`Switches::country_not_for_sale`).
    let w = s.sim.world_mut();
    let foe = w.countries.iter().position(|(_, c)| c.tag == FOE).unwrap() as u16;
    w.war.fighting.support.retain(|x| x.country != foe);
    w.war.fighting.support.push(Support {
        country: foe,
        value: 0,
        groups: Vec::new(),
        weeks: 1,
        killed_before: 0,
        basic_before: Fixed::ZERO,
        momentum: Fixed::ZERO,
        terms: Default::default(),
        countdown: None,
        fallen: Some(Fall::Cabinet),
        asked: 0,
    });
    w.war.fighting.support.sort_by_key(|x| x.country);
    s
}

fn open(h: &mut H, user: &Path, s: &Session) {
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Paz", 7, start).unwrap();
    save.meta.player = Some(ME.into());
    let bytes = s.save("test", "peace").unwrap();
    std::fs::write(save.dir.join(saves::WORLD_FILE), bytes).unwrap();
    saves::write(&save).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    until(h, "the table never came", |h| {
        h.state().shared.world.is_some() && game(h).snapshot().treaty_table.is_some()
    });
    h.state_mut().shared.keys.set_hint_mode(false);
    h.key_press(egui::Key::J);
    h.run_steps(4);
}

fn settle(h: &mut H) {
    for _ in 0..25 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
}

#[test]
#[ignore = "needs a GPU (or software Vulkan) and the generated map; run with --ignored"]
fn a_peace_that_takes_the_whole_country() {
    let env = rules_env::rules_env();
    env.set(&bf_sim::data::GameData::profile(&root().join("data"), "play").expect("the profile"));
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let war = at_war(&d);
    let mut after = at_war(&d);
    for _ in 0..2 {
        after.submit(GameCommand::ProposeTreaty {
            tag: ME.into(),
            to: FOE.into(),
            proposal: peace(),
        });
    }
    for _ in 0..21 {
        after.sim.step();
    }
    let closed = &after.world().treaties.table.closed;
    let ended = |signed: bool| {
        let of = closed.iter().filter(|c| c.from == ME && c.to == FOE);
        of.filter(|c| match c.outcome {
            Outcome::Signed(_) => signed,
            Outcome::Failed(_) => !signed,
            _ => false,
        })
        .count()
    };
    assert_eq!((ended(true), ended(false)), (1, 1), "{closed:?}");
    assert!(after.world().war.conflicts.wars.is_empty(), "at peace");

    let user = std::env::temp_dir().join(format!("bf-shots-whole-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    for (locale, size, name) in [
        ("pt-BR", egui::vec2(1280.0, 720.0), "1280"),
        ("en", egui::vec2(1280.0, 720.0), "1280-en"),
        ("pt-BR", egui::vec2(1920.0, 1080.0), "1920"),
    ] {
        let home = user.join(name);
        let mut h = harness(home.join("table"), locale, size);
        open(&mut h, &home.join("table"), &war);
        let w = game(&mut h).journal_window_mut();
        w.picked = Some(journal::TABLE.into());
        w.table = TableUi::with(ME, FOE);
        h.run_steps(4);
        let t = &mut game(&mut h).journal_window_mut().table;
        t.draft.as_mut().unwrap().1.clauses = peace().clauses;
        h.run_steps(2);
        weighed(&mut h);
        settle(&mut h);
        shot(&mut h, THEME, &format!("01-table-{name}"));
        drop(h);

        let mut h = harness(home.join("after"), locale, size);
        open(&mut h, &home.join("after"), &after);
        let w = game(&mut h).journal_window_mut();
        w.picked = Some(journal::AGREEMENTS.into());
        settle(&mut h);
        shot(&mut h, THEME, &format!("02-agreements-{name}"));
    }
    let _ = std::fs::remove_dir_all(&user);
}
