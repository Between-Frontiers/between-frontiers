//! FN16 (switch `ai_denounce`, with `ai_alliance`; docs/ai.pt-BR.md, "Denunciar ou quebrar pela
//! conta"): each January a country without a player leaves a security pact whose defence it would
//! not honour; with notice it denounces, without it breaks, and the breach weighs on its security
//! reputation.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::treaty::{
    Agreement, AgreementStatus, BreachCause, Clause, ClauseKind, DebtTerms, Side,
};
use laplace_schelling::{Date, Fixed};

const BASE: &str = "war,crisis,forces,treaties_in_force,reputation,ai_alliance";

fn data(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

fn run(rules: &str, until: Date) -> Session {
    let d = data(rules);
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.sim.run_until(until);
    s
}

/// The keys of the agreements ended, and by whom (the breaches of `Denounced`).
fn broken(w: &GameWorld) -> Vec<(String, String, Fixed)> {
    w.treaties
        .breaches
        .iter()
        .filter(|b| matches!(b.cause, BreachCause::Denounced))
        .map(|b| {
            let key = w
                .treaties
                .ended
                .iter()
                .chain(&w.treaties.agreements)
                .find(|a| a.id == b.agreement)
                .map(|a| a.key.clone())
                .unwrap_or_default();
            (key, b.by.clone(), b.value)
        })
        .collect()
}

#[test]
fn it_needs_the_alliances() {
    assert!(
        data("war,crisis,forces,ai_denounce")
            .rules()
            .ai_denounce
            .is_none()
    );
    assert!(
        data(&format!("{BASE},ai_denounce"))
            .rules()
            .ai_denounce
            .is_some()
    );
}

/// January 1925: a pact without notice whose defence a party would not honour is broken, the
/// breach valued and on its security reputation; off, nothing is broken.
#[test]
fn a_pact_it_would_not_honour_is_broken() {
    let off = run(BASE, Date::new(1925, 2, 1));
    assert!(broken(off.world()).is_empty());
    let on = run(&format!("{BASE},ai_denounce"), Date::new(1925, 2, 1));
    let w = on.world();
    let b = broken(w);
    println!("broken in January 1925: {b:?}");
    assert!(!b.is_empty(), "a pact broken");
    for (key, by, value) in &b {
        assert!(*value > Fixed::ZERO, "{key} by {by}: valued");
        assert!(
            w.treaties.ended.iter().any(|a| &a.key == key),
            "{key} ended"
        );
        let r = w.treaties.reputation.get(by).copied().unwrap_or_default();
        assert!(r.security > Fixed::ZERO, "{by}'s security reputation");
    }
}

/// With notice the pact is denounced, not broken: the Romanian-Yugoslav pact given a year of
/// notice, Yugoslavia denounces it in January 1925, it stays in force until the notice runs out
/// (1926), and nothing is breached.
#[test]
fn with_notice_it_is_denounced() {
    // The term runs out by the treaties' month, which needs `clause_tests`.
    let d = data(&format!("{BASE},ai_denounce,clause_tests"));
    let mut world = d.new_world();
    let pact = world
        .treaties
        .agreements
        .iter_mut()
        .find(|a| a.key == "rom_yug_alliance")
        .expect("the pact");
    pact.notice_years = 1;
    let (id, signed) = (pact.id, pact.signed);
    let mut s = Session::new(world, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 2, 1));
    let w = s.world();
    let a = w.treaties.in_force(id).expect("still in force");
    println!(
        "term after the notice: {:?} (signed {signed})",
        a.term_years
    );
    assert_eq!(a.term_years, Some((1925 - signed + 1) as u16));
    assert!(!broken(w).iter().any(|(k, ..)| k == "rom_yug_alliance"));
    s.sim.run_until(Date::new(1927, 1, 2));
    assert!(s.world().treaties.in_force(id).is_none(), "ended by 1927");
    assert!(
        !broken(s.world())
            .iter()
            .any(|(k, ..)| k == "rom_yug_alliance")
    );
}

/// AD4: a debt eased in the same treaty (`debt_relief`) is a memory. The pact is left all the same,
/// only its defence is breached, the ended pact still tells of the relief, and an agreement that
/// only eased a debt is left alone.
#[test]
fn a_relief_neither_holds_a_pact_nor_is_breached() {
    let d = data(&format!("{BASE},ai_denounce"));
    let mut world = d.new_world();
    let pact = world
        .treaties
        .agreements
        .iter_mut()
        .find(|a| a.key == "rom_yug_alliance")
        .expect("the pact");
    // By name: a pact between equals has every party on one side.
    let giver = Side::Parties(vec!["YUG".into()]);
    let receiver = Side::Parties(vec!["ROM".into()]);
    let relief = Clause {
        kind: ClauseKind::ReviseDebt {
            treaty: "a debt".into(),
            terms: DebtTerms {
                principal: Fixed::ONE,
                rate: Fixed::ZERO,
                annuity: Fixed::ONE,
                years: 10,
                currency: Default::default(),
                deferrable: Fixed::ZERO,
                transfer_cap: None,
                pledge: None,
                contingent: Fixed::ZERO,
                grace_years: 1,
            },
        },
        giver,
        receiver,
        until: None,
        note: None,
    };
    let at = pact.kept.len();
    pact.kept.push(relief.clone());
    pact.notice_years = 0;
    let id = pact.id;
    let alone = Agreement {
        id: 0,
        key: "relief".into(),
        side_a: pact.side_a.clone(),
        side_b: pact.side_b.clone(),
        signed: 1925,
        term_years: Some(5),
        notice_years: 0,
        kept: vec![relief],
        status: AgreementStatus::InForce,
    };
    let alone = world.treaties.sign(alone);
    let mut s = Session::new(world, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 2, 1));
    let w = s.world();
    let ended = w.treaties.ended.iter().find(|a| a.id == id).expect("ended");
    assert!(matches!(ended.kept[at].kind, ClauseKind::ReviseDebt { .. }));
    let clauses: Vec<_> = w
        .treaties
        .breaches
        .iter()
        .filter(|b| b.agreement == id && b.by == "YUG")
        .map(|b| usize::from(b.clause))
        .collect();
    assert!(!clauses.is_empty() && !clauses.contains(&at), "{clauses:?}");
    assert!(w.treaties.in_force(alone).is_some());
}

/// The conference (`--ignored`): 1925–1950, each January's exits, and the pacts in force at the
/// end. `BF_AI_RULES` adds rules.
#[test]
#[ignore]
fn exits_1925_1950() {
    let extra = std::env::var("BF_AI_RULES").unwrap_or_default();
    let rules = if extra.is_empty() {
        format!("{BASE},ai_denounce")
    } else {
        format!("{BASE},ai_denounce,{extra}")
    };
    println!("rules: {rules}");
    let d = data(&rules);
    let setup = d.rules().ai_denounce.expect("the setup");
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    for y in 1925..1950 {
        s.sim.run_until(Date::new(y, 1, 5));
        {
            let w = s.world();
            let sh = &setup.shadow;
            let rel = bf_sim::relations::measure(&sh.relations, &sh.cat, w, sh.table.as_deref(), y);
            for x in bf_sim::denounce::exits(&setup, w, &rel, y) {
                let key = w
                    .treaties
                    .agreements
                    .iter()
                    .find(|a| a.id == x.agreement)
                    .map(|a| a.key.clone())
                    .unwrap_or_default();
                println!(
                    "{y} {} leaves {key} (partner's enemy {}), {}",
                    x.tag,
                    x.against,
                    if x.notice { "with notice" } else { "broken" }
                );
            }
        }
        s.sim.run_until(Date::new(y + 1, 1, 1));
    }
    let w = s.world();
    let defences: Vec<_> = w
        .treaties
        .agreements
        .iter()
        .filter(|a| {
            a.kept
                .iter()
                .any(|c| matches!(c.kind, bf_sim::treaty::ClauseKind::Defence))
        })
        .map(|a| a.key.clone())
        .collect();
    println!("defences in force in 1950: {defences:?}");
}
