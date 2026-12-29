//! A treaty is signed whole or not at all: when one of its border operations cannot run, no money
//! moves, no agreement is recorded and the war goes on. The cession of every state of a country is
//! its annexation. On the real scenario.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::borders::op::{self, Operation};
use bf_sim::borders::{Totals, Why};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side};
use bf_sim::treaty_exec::swallowed;
use bf_sim::treaty_table::{
    Outcome, ProposalAnswer, ends_undefeated, ends_war, respond_with, sign_now,
};
use bf_sim::war::crisis::War;
use bf_sim::war::fight::signed_peace;
use bf_sim::war::support::{Fall, Support};
use laplace_schelling::{Date, Fixed};

const TODAY: Date = Date::new(1925, 2, 1);

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn cat() -> &'static ClauseCatalogue {
    data().clauses.as_ref().unwrap()
}

/// The world a month in, so that the books are not zero.
fn world() -> GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD
        .get_or_init(|| {
            let d = data();
            let start = Date::new(1925, 1, 1);
            let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
            s.sim.run_until(TODAY);
            s.world().clone()
        })
        .clone()
}

fn ix(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// The keys of the states `tag` holds.
fn states(w: &GameWorld, tag: &str) -> Vec<String> {
    let c = ix(w, tag);
    let held = |id: u16| {
        let mut of = w.econ.regions.iter();
        of.any(|r| r.state == id && usize::from(r.market) == c)
    };
    let all = data().border_rules.state_ids.iter();
    all.filter(|(_, id)| held(**id))
        .map(|(k, _)| k.clone())
        .collect()
}

fn money(w: &GameWorld) -> Fixed {
    w.econ.markets.iter().map(|m| m.treasury).sum()
}

fn treasuries(w: &GameWorld) -> Vec<Fixed> {
    w.econ.markets.iter().map(|m| m.treasury).collect()
}

fn gives(kind: ClauseKind) -> Clause {
    Clause {
        kind,
        giver: Side::Junior,
        receiver: Side::Senior,
        until: None,
        note: None,
    }
}

fn cede(states: Vec<String>) -> Clause {
    gives(ClauseKind::CedeStates { states })
}

/// `me` pays `other` a million for `clauses`.
fn deal(me: &str, other: &str, mut clauses: Vec<Clause>) -> Proposal {
    clauses.push(Clause {
        giver: Side::Senior,
        receiver: Side::Junior,
        ..gives(ClauseKind::Payment {
            amount: Fixed::from_int(1_000_000),
        })
    });
    Proposal {
        side_a: vec![me.into()],
        side_b: vec![other.into()],
        clauses,
        term_years: None,
        notice_years: 0,
    }
}

/// `p` accepted at the table today, and how it ended there.
fn accept(w: &mut GameWorld, p: &Proposal) -> Outcome {
    let id = w.treaties.table.next_id;
    let (from, to) = (p.side_a[0].clone(), p.side_b[0].clone());
    w.treaties.table.propose(&from, &to, p.clone(), TODAY);
    sign_now(w, cat(), id, TODAY);
    let closed = w.treaties.table.closed.iter().find(|c| c.id == id);
    closed.expect("closed at once").outcome.clone()
}

fn run(w: &mut GameWorld) {
    let before = (Totals::of(w), money(w));
    op::run_pending(w, &data().border_rules, TODAY);
    assert!(w.borders.refused.is_empty(), "{:?}", w.borders.refused);
    let after = Totals::of(w);
    assert_eq!((after.people, money(w)), (before.0.people, before.1));
    assert!(op::tables_agree(w));
}

/// The world with Brazil at war with `foe`.
fn at_war(foe: &str) -> (GameWorld, War) {
    let mut w = world();
    let war = War {
        id: 1,
        side_a: vec![ix(&w, "BRA") as u16],
        side_b: vec![ix(&w, foe) as u16],
        crisis: 0,
        demand: deal("BRA", foe, vec![gives(ClauseKind::Union)]),
        since: (1925, 1, 10),
    };
    w.war.conflicts.wars.push(war.clone());
    (w, war)
}

#[test]
fn a_country_of_one_state_that_cedes_it_is_annexed() {
    let (mut w, war) = at_war("URY");
    let land = states(&w, "URY");
    assert_eq!(land.len(), 1);
    let total = money(&w);
    let base = gives(ClauseKind::Base { at: land.clone() });
    let p = deal("BRA", "URY", vec![cede(land), base]);
    let gone = swallowed(&w, cat(), &p).unwrap();
    assert_eq!(gone, [("URY".to_owned(), "BRA".to_owned())]);
    assert!(matches!(accept(&mut w, &p), Outcome::Signed(_)));
    assert_eq!(money(&w), total);
    assert!(signed_peace(&w, &war, TODAY, true).is_some(), "it is over");
    run(&mut w);
    assert!(states(&w, "URY").is_empty());
    assert!(states(&w, "BRA").contains(&"URY".to_owned()));

    // A second one has nothing left to give, and Brazil pays nothing for it.
    let before = treasuries(&w);
    let signed = w.treaties.agreements.len();
    let p = deal("BRA", "URY", vec![cede(vec!["URY".into()])]);
    let Outcome::Failed(why) = accept(&mut w, &p) else {
        panic!("signed");
    };
    assert!(
        matches!(&why, Why::Gone { country } if country == "URY"),
        "{why}"
    );
    assert_eq!(treasuries(&w), before);
    assert_eq!(w.treaties.agreements.len(), signed);
}

#[test]
fn a_country_of_many_states_ceding_all_or_all_but_one() {
    let w0 = world();
    let land = states(&w0, "POL");
    assert!(land.len() > 2, "{land:?}");

    let mut w = w0.clone();
    let p = deal("GER", "POL", vec![cede(land.clone())]);
    assert_eq!(swallowed(&w, cat(), &p).unwrap().len(), 1);
    assert!(matches!(accept(&mut w, &p), Outcome::Signed(_)));
    assert!(matches!(
        &w.borders.pending[..],
        [Operation::Annex { colony: false, .. }]
    ));
    run(&mut w);
    assert!(states(&w, "POL").is_empty());

    // Two cessions of one treaty that together give everything.
    let (first, rest) = land.split_at(1);
    let mut w = w0.clone();
    let p = deal("GER", "POL", vec![cede(first.into()), cede(rest.into())]);
    assert_eq!(swallowed(&w, cat(), &p).unwrap().len(), 1);
    assert!(matches!(accept(&mut w, &p), Outcome::Signed(_)));
    run(&mut w);
    assert!(states(&w, "POL").is_empty());

    let mut w = w0;
    let p = deal("GER", "POL", vec![cede(rest.into())]);
    assert!(swallowed(&w, cat(), &p).unwrap().is_empty());
    assert!(matches!(accept(&mut w, &p), Outcome::Signed(_)));
    assert!(matches!(
        w.borders.pending[..],
        [Operation::Transfer { .. }]
    ));
    run(&mut w);
    assert_eq!(states(&w, "POL"), first);
}

#[test]
fn a_treaty_that_cannot_run_moves_nothing_and_ends_no_war() {
    let (mut w, war) = at_war("URY");
    let before = treasuries(&w);
    let signed = w.treaties.agreements.len();
    // The union first, and then a state Uruguay no longer holds.
    let land = states(&w, "URY");
    let p = deal("BRA", "URY", vec![gives(ClauseKind::Union), cede(land)]);
    assert!(swallowed(&w, cat(), &p).is_err());
    assert!(matches!(accept(&mut w, &p), Outcome::Failed(_)));
    assert_eq!(treasuries(&w), before);
    assert_eq!(w.treaties.agreements.len(), signed);
    assert!(w.borders.pending.is_empty());
    assert_eq!(signed_peace(&w, &war, TODAY, false), None);
}

/// Both signed the same day, before the borders run: the second sees what the first will do.
#[test]
fn two_treaties_of_one_day_do_not_sell_the_same_state() {
    let mut w = world();
    let land = states(&w, "POL")[..1].to_vec();
    let p = deal("GER", "POL", vec![cede(land.clone())]);
    assert!(matches!(accept(&mut w, &p), Outcome::Signed(_)));
    let before = treasuries(&w);
    let q = deal("FRA", "POL", vec![cede(land)]);
    assert!(matches!(accept(&mut w, &q), Outcome::Failed(_)));
    assert_eq!(treasuries(&w), before);
    run(&mut w);
}

/// `country_not_for_sale`: with it off a country at war signs its end for a million, or for nothing
/// but the end of the war (FN9, `treaty_table::war_end`); on, only once it is defeated, whatever it
/// gains.
/// A part of the land is as before, and so is a country at peace.
#[test]
fn at_war_a_country_signs_its_end_only_once_defeated() {
    let on = ClauseCatalogue {
        keeps_country: true,
        ..cat().clone()
    };
    let (mut w, _) = at_war("URY");
    let union = deal("BRA", "URY", vec![gives(ClauseKind::Union)]);
    let whole = deal("BRA", "URY", vec![cede(states(&w, "URY"))]);
    let free = |p: &Proposal| {
        let mut p = p.clone();
        p.clauses
            .retain(|c| !matches!(c.kind, ClauseKind::Payment { .. }));
        assert_eq!(p.clauses.len(), 1);
        p
    };
    // Each with what the end of the war is worth: the least there is for the free ones.
    let ends = [
        (free(&union), Fixed::from_raw(1)),
        (free(&whole), Fixed::from_raw(1)),
        (union.clone(), Fixed::ZERO),
        (whole, Fixed::ZERO),
    ];
    let with = |w: &GameWorld, cat: &ClauseCatalogue, p: &Proposal, bonus: Fixed| {
        respond_with(w, cat, p, &p.side_b[0], true, bonus).0
    };
    let answer = |w: &GameWorld, cat: &ClauseCatalogue, p: &Proposal| with(w, cat, p, Fixed::ZERO);
    for (p, bonus) in &ends {
        assert_eq!(with(&w, cat(), p, *bonus), ProposalAnswer::Accept);
        assert_eq!(with(&w, &on, p, *bonus), ProposalAnswer::Refuse);
        assert!(ends_undefeated(&w, &on, p, "URY"));
        assert!(!ends_undefeated(&w, &on, p, "BRA"), "it takes the land");
    }
    let country = ix(&w, "URY") as u16;
    w.war.fighting.support = vec![Support {
        country,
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
    }];
    for (p, bonus) in &ends {
        assert_eq!(with(&w, &on, p, *bonus), ProposalAnswer::Accept);
    }

    let (w, _) = at_war("POL");
    let land = states(&w, "POL");
    let part = deal("BRA", "POL", vec![cede(land[1..].to_vec())]);
    assert_eq!(answer(&w, &on, &part), answer(&w, cat(), &part));
    assert!(ends_undefeated(
        &w,
        &on,
        &deal("BRA", "POL", vec![cede(land)]),
        "POL"
    ));
    assert!(!ends_undefeated(&world(), &on, &union, "URY"), "at peace");
}

/// `even_peace`: between the leaders of a war a treaty that gives and takes nothing is signed with a
/// balance of zero; a loss is not, nor is the same treaty between countries at peace.
#[test]
fn a_peace_at_no_loss_is_signed() {
    let on = ClauseCatalogue {
        even_peace: true,
        ..cat().clone()
    };
    let plain = |me: &str| {
        let mut p = deal(me, "URY", vec![gives(ClauseKind::NonAggression)]);
        p.clauses.pop();
        p.clauses[0].giver = Side::All;
        p.clauses[0].receiver = Side::All;
        p
    };
    let answer = |w: &GameWorld, cat: &ClauseCatalogue, p: &Proposal| {
        respond_with(w, cat, p, "URY", false, Fixed::ZERO).0
    };
    let (w, _) = at_war("URY");
    let p = plain("BRA");
    assert!(ends_war(&w, &p));
    assert_eq!(answer(&w, cat(), &p), ProposalAnswer::Refuse);
    assert_eq!(answer(&w, &on, &p), ProposalAnswer::Accept);

    let mut asks = p.clone();
    asks.clauses
        .push(gives(ClauseKind::Payment { amount: Fixed::ONE }));
    assert_eq!(answer(&w, &on, &asks), ProposalAnswer::Refuse);

    // Argentina is in no war, and between Brazil and Uruguay at peace there is none to end.
    assert_eq!(answer(&w, &on, &plain("ARG")), ProposalAnswer::Refuse);
    assert_eq!(answer(&world(), &on, &p), ProposalAnswer::Refuse);
}
