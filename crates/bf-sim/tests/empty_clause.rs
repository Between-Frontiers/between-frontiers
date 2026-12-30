//! Clauses that would change nothing between the parties do not come to the table
//! (docs/treaties.pt-BR.md, "Cláusula que não muda nada").
//! `cargo test -p bf-sim --test empty_clause`.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::borders::Why;
use bf_sim::data::GameData;
use bf_sim::empty_clause::{Empty, covered_by_union, drop_covered, empty, shut, stilled};
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{
    Agreement, AgreementStatus, Clause, ClauseCatalogue, ClauseKind, Proposal, Side, ValueTerm,
};
use bf_sim::treaty_table::{Outcome, put, week};
use laplace_schelling::{Date, Fixed};

const DAY: Date = Date::new(1925, 1, 5);

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        GameData::load_with(&root, "negotiation,tariff_offers").unwrap_or_else(|e| panic!("{e}"))
    })
}

fn cat() -> ClauseCatalogue {
    let setup = data().rules().tariff_offers.expect("the switch is on");
    (*setup.clauses).clone()
}

/// Brazil and Argentina with no agreement in force, charging each other 200 per mille.
fn world() -> GameWorld {
    let mut w = data().new_world();
    w.treaties.agreements.clear();
    for tag in ["BRA", "ARG"] {
        let i = w.countries.iter().position(|(_, c)| c.tag == tag).unwrap();
        w.econ.markets[i].laws.effects[0].tariff = per_mille(200);
    }
    w
}

/// The world with Brazil played.
fn played() -> GameWorld {
    let mut w = world();
    let found = w.countries.iter().find(|(_, c)| c.tag == "BRA");
    let id = found.map(|(id, _)| id);
    w.player = id;
    w
}

fn per_mille(x: i64) -> Fixed {
    Fixed::from_ratio(x, 1000)
}

fn both(kind: ClauseKind) -> Clause {
    Clause {
        kind,
        giver: Side::All,
        receiver: Side::All,
        until: None,
        note: None,
    }
}

fn cut(margin: i64) -> ClauseKind {
    ClauseKind::TariffPreference {
        margin: per_mille(margin),
    }
}

fn cap(rate: i64) -> ClauseKind {
    ClauseKind::TariffCap {
        rate: Some(per_mille(rate)),
    }
}

fn offer(kinds: &[ClauseKind], term_years: Option<u16>) -> Proposal {
    Proposal {
        side_a: vec!["BRA".into()],
        side_b: vec!["ARG".into()],
        clauses: kinds.iter().cloned().map(both).collect(),
        term_years,
        notice_years: 0,
    }
}

/// Brazil and Argentina already agreed on `kinds`, in 1925.
fn agreed(w: &mut GameWorld, kinds: &[ClauseKind], term_years: Option<u16>) -> u32 {
    w.treaties.sign(Agreement {
        id: 0,
        key: "agreement-test".into(),
        side_a: vec!["BRA".into()],
        side_b: vec!["ARG".into()],
        signed: 1925,
        term_years,
        notice_years: 0,
        kept: kinds.iter().cloned().map(both).collect(),
        status: AgreementStatus::InForce,
    })
}

fn one(w: &GameWorld, kind: ClauseKind, term: Option<u16>) -> Option<Empty> {
    let found = empty(w, &cat(), &offer(&[kind], term));
    found.first().map(|(_, e)| *e)
}

#[test]
fn a_union_in_force_leaves_no_tariff_to_lower() {
    let mut w = world();
    assert_eq!(one(&w, cut(100), None), None);
    assert_eq!(one(&w, cap(100), None), None);
    let id = agreed(&mut w, &[ClauseKind::CustomsUnion], None);
    let union = Empty::Union {
        agreement: Some(id),
    };
    assert_eq!(one(&w, cut(100), None), Some(union));
    assert_eq!(one(&w, cap(100), None), Some(union));
    let says: Vec<_> = shut(&w, &cat(), &offer(&[], None));
    assert!(says.contains(&("tariff_preference", union)), "{says:?}");
    assert!(says.contains(&("tariff_cap", union)), "{says:?}");
}

#[test]
fn a_union_of_the_same_proposal_does_the_same() {
    let w = world();
    let p = offer(&[cut(100), ClauseKind::CustomsUnion, cap(50)], None);
    let union = Empty::Union { agreement: None };
    assert_eq!(empty(&w, &cat(), &p), [(0, union), (2, union)]);
}

#[test]
fn a_tariff_clause_must_lower_the_tariff_of_today() {
    let w = world();
    let today = per_mille(200);
    assert_eq!(one(&w, cap(200), None), Some(Empty::Tariff { today }));
    assert_eq!(one(&w, cap(300), None), Some(Empty::Tariff { today }));
    assert_eq!(one(&w, cap(190), None), None);
    // It lowers one of the two: it stays.
    let mut w = world();
    let bra = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "BRA")
        .unwrap();
    w.econ.markets[bra].laws.effects[0].tariff = Fixed::ZERO;
    assert_eq!(one(&w, cut(50), None), None);
}

#[test]
fn a_promise_already_in_force_is_not_made_again() {
    for kind in [
        ClauseKind::Defence,
        ClauseKind::BorderGuarantee,
        ClauseKind::NonAggression,
        ClauseKind::CustomsUnion,
        cap(100),
    ] {
        let mut w = world();
        assert_eq!(one(&w, kind.clone(), None), None, "{kind:?}");
        let agreement = agreed(&mut w, std::slice::from_ref(&kind), None);
        let held = Empty::InForce {
            agreement,
            ends: None,
        };
        assert_eq!(one(&w, kind.clone(), Some(10)), Some(held), "{kind:?}");
        assert_eq!(one(&w, kind, None), Some(held));
    }
    // Two tributes are paid twice.
    let mut w = world();
    let tribute = ClauseKind::Tribute {
        yearly: Fixed::from_int(1000),
    };
    agreed(&mut w, std::slice::from_ref(&tribute), None);
    assert_eq!(one(&w, tribute, None), None);
}

#[test]
fn an_agreement_with_an_end_can_be_extended() {
    let mut w = world();
    let agreement = agreed(&mut w, &[ClauseKind::Defence, cap(100)], Some(10));
    let held = Empty::InForce {
        agreement,
        ends: Some(1935),
    };
    for kind in [ClauseKind::Defence, cap(100)] {
        assert_eq!(one(&w, kind.clone(), Some(5)), Some(held));
        assert_eq!(one(&w, kind.clone(), Some(10)), Some(held));
        assert_eq!(one(&w, kind.clone(), Some(15)), None);
        assert_eq!(one(&w, kind, None), None);
    }
    // The table still offers it, to extend.
    let says = shut(&w, &cat(), &offer(&[], None));
    assert!(says.iter().all(|(key, _)| *key != "defence"), "{says:?}");
}

#[test]
fn the_same_promise_twice_in_a_proposal_counts_once() {
    let w = world();
    let p = offer(&[ClauseKind::Defence, ClauseKind::Defence], None);
    assert_eq!(empty(&w, &cat(), &p), [(1, Empty::Twice)]);
}

#[test]
fn a_union_tells_which_preference_it_stills() {
    let mut w = world();
    let id = agreed(&mut w, &[cut(100)], None);
    let p = offer(&[ClauseKind::CustomsUnion], None);
    assert_eq!(empty(&w, &cat(), &p), []);
    assert_eq!(stilled(&w, &cat(), &p), [(0, vec![id])]);
    // The old agreement stays as it was.
    assert_eq!(w.treaties.agreements.len(), 1);
}

/// The union prices the whole tariff: a preference or a cap beside it adds nothing.
#[test]
fn the_account_does_not_count_the_tariff_twice() {
    let mut w = world();
    let n = w.countries.len();
    let at = |w: &GameWorld, t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap();
    let (bra, arg, usa) = (at(&w, "BRA"), at(&w, "ARG"), at(&w, "USA"));
    w.econ.trade.fit(n);
    for (s, b) in [(bra, arg), (arg, bra), (usa, arg), (usa, bra)] {
        w.econ.trade.last_year[s * n + b] = Fixed::from_int(100_000_000);
    }
    let trade = |w: &GameWorld, kinds: &[ClauseKind], party: &str| -> Fixed {
        let v = bf_sim::treaty_table::account(w, &cat(), &offer(kinds, None), party);
        let lines = v.lines.iter().filter(|l| l.term == ValueTerm::Trade);
        lines.map(|l| l.value).sum()
    };
    let union = ClauseKind::CustomsUnion;
    for party in ["BRA", "ARG"] {
        assert_ne!(trade(&w, &[cut(100)], party), Fixed::ZERO);
        let alone = trade(&w, std::slice::from_ref(&union), party);
        assert_ne!(alone, Fixed::ZERO);
        let together = [union.clone(), cut(100), cap(50)];
        assert_eq!(trade(&w, &together, party), alone, "{party}");
    }
    // Under a union in force neither a preference nor another union moves the trade.
    agreed(&mut w, std::slice::from_ref(&union), None);
    for kind in [cut(100), cap(50), union] {
        assert_eq!(trade(&w, &[kind], "BRA"), Fixed::ZERO);
    }
}

/// The preference signed before the union has no effect while it lasts, and comes back after.
#[test]
fn the_preference_counts_again_when_the_union_ends() {
    let mut w = world();
    agreed(&mut w, &[cut(100)], None);
    let worth = cat().trade_worth.expect("the switch is on");
    let tags: Vec<_> = w.countries.iter().map(|(_, c)| c.tag.clone()).collect();
    let at = |t: &str| tags.iter().position(|x| x == t).unwrap();
    let tariff = |w: &GameWorld| {
        let links = w.treaties.tariff_relations(&tags, "1925-01-05");
        worth.tariff(w, &links, at("BRA"), at("ARG"))
    };
    let covered = |w: &GameWorld| covered_by_union(w, None, &cut(100), ("BRA", "ARG"));
    let before = tariff(&w);
    assert!(before > Fixed::ZERO);
    assert_eq!(covered(&w), None);
    let id = agreed(&mut w, &[ClauseKind::CustomsUnion], None);
    assert_eq!(tariff(&w), Fixed::ZERO);
    let held = Some(Empty::Union {
        agreement: Some(id),
    });
    assert_eq!(covered(&w), held);
    let union = covered_by_union(&w, None, &ClauseKind::CustomsUnion, ("ARG", "BRA"));
    assert_eq!(union, held);
    let defence = covered_by_union(&w, None, &ClauseKind::Defence, ("BRA", "ARG"));
    assert_eq!(defence, None);
    w.treaties.agreements.retain(|a| a.id != id);
    assert_eq!(tariff(&w), before);
    assert_eq!(covered(&w), None);
}

/// The union that comes in takes out of the draft what it covers, and only that.
#[test]
fn a_union_takes_the_tariff_clauses_out_of_the_draft() {
    let mut p = offer(&[cut(100), ClauseKind::Defence, cap(50)], None);
    assert_eq!(drop_covered(&mut p), 0);
    p.clauses.push(both(ClauseKind::CustomsUnion));
    assert_eq!(drop_covered(&mut p), 2);
    let left: Vec<_> = p.clauses.iter().map(|c| c.kind.clone()).collect();
    assert_eq!(left, [ClauseKind::Defence, ClauseKind::CustomsUnion]);
}

/// Of a mixed proposal of the AI's, only the clause that changes nothing goes.
#[test]
fn only_the_empty_clause_leaves_a_mixed_proposal() {
    let mut w = played();
    agreed(&mut w, &[ClauseKind::CustomsUnion], None);
    let mut p = offer(
        &[ClauseKind::NonAggression, cut(100), ClauseKind::Defence],
        None,
    );
    std::mem::swap(&mut p.side_a, &mut p.side_b);
    put(&mut w, &cat(), "ARG", "BRA", p.clone(), DAY).expect("it is proposed");
    let kinds = |p: &Proposal| p.clauses.iter().map(|c| c.kind.clone()).collect::<Vec<_>>();
    let left = [ClauseKind::NonAggression, ClauseKind::Defence];
    assert_eq!(kinds(&w.treaties.table.open[0].proposal), left);
    // With nothing else in it, it is not proposed.
    p.clauses.retain(|c| c.kind == cut(100));
    assert_eq!(put(&mut w, &cat(), "ARG", "BRA", p, DAY), None);
}

/// The player's proposal comes back with the reason, and leaves the table whole.
#[test]
fn the_players_is_refused_with_the_reason() {
    let mut w = played();
    agreed(&mut w, &[ClauseKind::CustomsUnion], None);
    let p = offer(&[ClauseKind::NonAggression, cut(100)], None);
    w.treaties.table.propose("BRA", "ARG", p, DAY);
    week(&mut w, &cat(), DAY);
    assert!(w.treaties.table.open.is_empty());
    let last = w.treaties.table.closed.last().expect("it closed");
    let why = Why::UnionHolds { clause: 1 };
    assert_eq!(last.outcome, Outcome::Failed(why));
    assert_eq!(w.treaties.agreements.len(), 1, "nothing was signed");
}

/// What was on the table before the union loses only the clause it emptied.
#[test]
fn a_proposal_waiting_for_the_player_loses_what_a_union_emptied() {
    let mut w = played();
    let mut p = offer(&[ClauseKind::NonAggression, cut(100)], None);
    std::mem::swap(&mut p.side_a, &mut p.side_b);
    put(&mut w, &cat(), "ARG", "BRA", p, DAY).expect("it is proposed");
    assert_eq!(w.treaties.table.open[0].proposal.clauses.len(), 2);
    agreed(&mut w, &[ClauseKind::CustomsUnion], None);
    week(&mut w, &cat(), DAY);
    assert_eq!(w.treaties.table.open[0].proposal.clauses.len(), 1);
}

/// An agreement signed before the rule keeps its preference under a union, through a save.
#[test]
fn a_saved_agreement_stays_as_it_is() {
    let d = data();
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.sim.run_until(Date::new(1925, 1, 6));
    let id = agreed(
        s.sim.world_mut(),
        &[ClauseKind::CustomsUnion, cut(100)],
        None,
    );
    let bytes = s.save("test", "empty").unwrap();
    let back = Session::load(&bytes, 2, Some(d.rules())).unwrap();
    let held = back.world().treaties.in_force(id).expect("still in force");
    assert_eq!(held.kept.len(), 2);
}
