//! A loan on the negotiation table: the other side says the rate it would sign, a click puts it on
//! the draft, and a country out of the market is told why nobody lends to it.
//! The United Kingdom, played, asks France. Prints: `cargo test -p bf-client --release --test
//! loan_on_table -- --ignored`; images in `target/screenshots/loan-on-table/`.

mod common;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/shots.rs"]
mod shots;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::treaty_view::{Bar, Likely, Weighed};
use bf_sim::data::GameData;
use bf_sim::game::Session;
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::Fixed;
use shots::root;
use treaty_drag_case::{H, draft, game, open, session, until, weighed};

/// The United Kingdom with a memory of `history` defaults, out of the market until `until`.
fn started(rules: &str, history: i64, until: i32) -> Session {
    let d = GameData::load_with(&root(), rules).expect("game data");
    let mut s = session(&d);
    let w = s.sim.world_mut();
    let find = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap();
    let (gbr, fra) = (find("GBR"), find("FRA"));
    w.econ.markets[fra].money.fx_rate = Fixed::from_int(4);
    w.econ.markets[fra].treasury = Fixed::from_int(1_000_000_000);
    let m = &mut w.econ.markets[gbr].money;
    m.default_history = Fixed::from_int(history);
    m.excluded_until = until;
    m.debt_fx = Fixed::ZERO;
    w.econ.ledger.debts.clear();
    w.treaties.reputation.clear();
    s
}

/// France pays ten million, against a debt of as much at 5 %.
fn ask(h: &mut H) -> Weighed {
    let amount = Fixed::from_int(10_000_000);
    let catalogue = std::fs::read_to_string(root().join("data/diplomacy/clauses.ron")).unwrap();
    let cat: bf_sim::treaty::ClauseCatalogue = ron::from_str(&catalogue).unwrap();
    let table = bf_client::screens::treaty_table::default_kind;
    let mut debt = table(&cat, "debt", 0.0).unwrap();
    let set = bf_client::screens::treaty_table::set_param;
    set(&mut debt, "principal", amount);
    set(&mut debt, "rate", Fixed::from_ratio(5, 100));
    let clause = |kind, mine: bool| Clause {
        kind,
        giver: if mine { Side::Senior } else { Side::Junior },
        receiver: if mine { Side::Junior } else { Side::Senior },
        until: None,
        note: None,
    };
    let p = Proposal {
        side_a: vec!["GBR".into()],
        side_b: vec!["FRA".into()],
        clauses: vec![
            clause(ClauseKind::Payment { amount }, false),
            clause(debt, true),
        ],
        term_years: None,
        notice_years: 0,
    };
    game(h).journal_window_mut().table.draft = Some(("FRA".into(), p));
    h.run_steps(2);
    answer(h)
}

fn answer(h: &mut H) -> Weighed {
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
    let user = std::env::temp_dir().join(format!("bf-loan-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    user
}

fn table(rules: &str, name: &str, history: i64, until: i32) -> H {
    let s = started(rules, history, until);
    let user = folder(name);
    let mut h = common::layout::app(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, &user, &s);
    h
}

fn rate(p: &Proposal) -> Option<Fixed> {
    p.clauses.iter().find_map(|c| match &c.kind {
        ClauseKind::Debt { terms: Some(t) } => Some(t.rate),
        _ => None,
    })
}

fn play() -> String {
    GameData::profile(&root().join("data"), "play").expect("the play profile")
}

#[test]
fn the_rate_it_asks_is_one_click_away() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let mut h = table(&rules, "rate", 2, 0);
    let w = ask(&mut h);
    let asked = w.loan.expect("the loan is not signed as it is");
    assert!(asked.lends && asked.history && asked.in_limit, "{asked:?}");
    assert!(
        matches!(w.likely, Some(Likely::Counter(_))),
        "{:?}",
        w.likely
    );
    let said = |h: &H, part: &str| h.query_all(by().label_contains(part)).next().is_some();
    assert!(said(&h, "histórico de calotes"));
    let button = h
        .query_all(by().label_contains("Usar "))
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .expect("a button with the rate");
    button.click();
    until(&mut h, "the rate never changed", |h| {
        rate(&draft(h)) == asked.rate
    });
    let w = answer(&mut h);
    assert_eq!(w.likely, Some(Likely::Accept));
    assert_eq!(w.loan, None);
}

#[test]
fn out_of_the_market_the_table_says_why() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    let mut h = table(&rules, "barred", 2, 1930);
    let w = ask(&mut h);
    assert_eq!(w.bar, Some(Bar::Loan));
    assert!(h.query_all(by().label_contains("1930")).next().is_some());
}

#[test]
#[ignore = "prints"]
fn prints() {
    let env = rules_env::rules_env();
    let rules = play();
    env.set(&rules);
    for (width, height) in [(1280, 720), (1600, 900)] {
        let size = egui::vec2(width as f32, height as f32);
        for (name, history, until) in [("rate", 2, 0), ("barred", 2, 1930), ("clean", 0, 0)] {
            let user = folder(name);
            let mut h = shots::harness(user.clone(), "pt-BR", size);
            open(&mut h, &user, &started(&rules, history, until));
            ask(&mut h);
            let (theme, at) = ("loan-on-table", format!("{name}-pt-{width}"));
            shots::shot(&mut h, theme, &at);
        }
    }
}
