//! A clause that would change nothing, on the negotiation table: the reason on its line, the way to
//! the agreement that already does it, and the union that stills an old preference.
//! The United Kingdom, played, asks France. Prints: `cargo test -p bf-client --release --test
//! empty_clause_on_table -- --ignored`; images in `target/screenshots/empty-clause/`.

mod common;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::journal::AGREEMENTS;
use bf_client::treaty_view::Weighed;
use bf_sim::data::GameData;
use bf_sim::empty_clause::Empty;
use bf_sim::game::Session;
use bf_sim::treaty::{Agreement, AgreementStatus, Clause, ClauseKind, Proposal, Side};
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::Fixed;
use shots::root;
use treaty_drag_case::{H, game, open, session, until, weighed};

const SHARED: Side = Side::All;

fn both(kind: ClauseKind) -> Clause {
    Clause {
        kind,
        giver: SHARED,
        receiver: SHARED,
        until: None,
        note: None,
    }
}

fn cut() -> ClauseKind {
    ClauseKind::TariffPreference {
        margin: Fixed::from_ratio(10, 100),
    }
}

/// The United Kingdom and France with only an agreement of `kept` between them, for `term` years.
fn started(rules: &str, kept: &[ClauseKind], term: Option<u16>) -> (Session, u32) {
    let d = GameData::load_with(&root(), rules).expect("game data");
    let mut s = session(&d);
    let w = s.sim.world_mut();
    w.treaties.agreements.clear();
    w.treaties.reputation.clear();
    let id = w.treaties.sign(Agreement {
        id: 0,
        key: "agreement-test".into(),
        side_a: vec!["GBR".into()],
        side_b: vec!["FRA".into()],
        signed: 1925,
        term_years: term,
        notice_years: 0,
        kept: kept.iter().cloned().map(both).collect(),
        status: AgreementStatus::InForce,
    });
    (s, id)
}

fn ask(h: &mut H, kinds: &[ClauseKind], term_years: Option<u16>) -> Weighed {
    let p = Proposal {
        side_a: vec!["GBR".into()],
        side_b: vec!["FRA".into()],
        clauses: kinds.iter().cloned().map(both).collect(),
        term_years,
        notice_years: 0,
    };
    game(h).journal_window_mut().table.draft = Some(("FRA".into(), p));
    h.run_steps(2);
    weighed(h);
    let w = game(h).snapshot().treaty_draft.unwrap();
    h.event(egui::Event::PointerGone);
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        h.run_steps(1);
    }
    (*w).clone()
}

fn folder(name: &str) -> std::path::PathBuf {
    let user = std::env::temp_dir().join(format!("bf-empty-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    user
}

fn play() -> String {
    GameData::profile(&root().join("data"), "play").expect("the play profile")
}

fn said(h: &H, part: &str) -> bool {
    h.query_all(by().label_contains(part)).next().is_some()
}

#[test]
fn under_a_union_a_preference_leads_to_the_agreement() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let (s, id) = started(&rules, &[ClauseKind::CustomsUnion], None);
    let user = folder("union");
    let mut h = common::layout::app(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, &user, &s);
    let w = ask(&mut h, &[ClauseKind::NonAggression, cut()], None);
    let agreement = Some(id);
    assert_eq!(w.notes[0].empty, None);
    assert_eq!(w.notes[1].empty, Some(Empty::Union { agreement }));
    assert_eq!(w.refusal(), Some("table-refusal-nothing"));
    assert!(said(&h, "não muda nada"));
    let link = h
        .query_all(by().label_contains("Ver o acordo"))
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .expect("the way to the agreement");
    link.click();
    until(&mut h, "the agreements never opened", |h| {
        game(h).journal_window_mut().picked.as_deref() == Some(AGREEMENTS)
    });
    h.run_steps(4);
    // The draft waits for the way back.
    let kept = game(&mut h).journal_window_mut().table.draft.clone();
    assert_eq!(kept.expect("the draft is kept").1.clauses.len(), 2);
}

#[test]
fn a_union_says_it_stills_the_old_preference() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let (s, id) = started(&rules, &[cut()], None);
    let user = folder("stills");
    let mut h = common::layout::app(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, &user, &s);
    let w = ask(&mut h, &[ClauseKind::CustomsUnion], None);
    assert_eq!(w.notes[0].empty, None);
    assert_eq!(w.notes[0].stills, [id]);
    assert!(said(&h, "fica sem efeito"));
}

#[test]
#[ignore = "prints"]
fn prints() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let union = [ClauseKind::CustomsUnion];
    let defence = [ClauseKind::Defence];
    let mixed = [ClauseKind::NonAggression, cut()];
    type Case<'a> = (&'a str, &'a [ClauseKind], &'a [ClauseKind], Option<u16>);
    let old = [cut()];
    let cases: [Case<'_>; 3] = [
        ("union", &union, &mixed, None),
        ("extend", &defence, &defence, Some(10)),
        ("stills", &old, &union, None),
    ];
    for (width, height) in [(1280, 720), (1600, 900)] {
        let size = egui::vec2(width as f32, height as f32);
        for (name, kept, asked, term) in cases {
            let user = folder(name);
            let mut h = shots::harness(user.clone(), "pt-BR", size);
            open(&mut h, &user, &started(&rules, kept, term).0);
            ask(&mut h, asked, term.map(|t| t / 2));
            shots::shot(&mut h, "empty-clause", &format!("{name}-pt-{width}"));
        }
    }
}
