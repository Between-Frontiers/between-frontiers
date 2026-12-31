//! `Switches::gone_countries_leave` (docs/borders.pt-BR.md, "O país que deixou de existir"): a
//! country annexed whole proposes nothing, is a party to nothing and is nobody's enemy.

use std::path::PathBuf;

use bf_sim::alliance::{DealKind, deal_proposal};
use bf_sim::borders::op::{self, Operation, Terms};
use bf_sim::borders::{BorderRules, Why};
use bf_sim::data::GameData;
use bf_sim::extinct;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Agreement, Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Outcome, put};
use bf_sim::war::crisis::{War, open_crisis};
use laplace_schelling::Date;

const PACTS: &str = "war,crisis,forces,negotiation,ai_alliance,ai_agreements";
const DAY: Date = Date::new(1925, 1, 5);

fn load(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules = if on {
        format!("{PACTS},gone_countries_leave")
    } else {
        PACTS.to_owned()
    };
    GameData::load_with(&root, &rules).unwrap_or_else(|e| panic!("{e}"))
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn annex(from: &str, into: &str) -> Operation {
    Operation::Annex {
        from: from.into(),
        into: into.into(),
        colony: false,
        terms: Terms::default(),
    }
}

fn run(w: &mut GameWorld, rules: &BorderRules, op: Operation) {
    w.borders.pending.push(op);
    op::run_pending(w, rules, DAY);
    assert!(w.borders.refused.is_empty(), "{:?}", w.borders.refused);
}

fn alliance(d: &GameData, a: &str, b: &str) -> Proposal {
    let setup = d.rules().ai_alliance.expect("the alliance system");
    deal_proposal(&setup.rules, DealKind::Alliance, a, b)
}

fn agreement(a: &[&str], b: &[&str]) -> Agreement {
    let tags = |v: &[&str]| v.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    Agreement {
        id: 0,
        key: "test".into(),
        side_a: tags(a),
        side_b: tags(b),
        signed: 1925,
        term_years: None,
        notice_years: 1,
        kept: vec![Clause {
            kind: ClauseKind::Defence,
            giver: Side::All,
            receiver: Side::All,
            until: None,
            note: None,
        }],
        status: Default::default(),
    }
}

/// Whether any proposal, open or closed after `since`, or any agreement is of `tag`.
fn speaks(w: &GameWorld, tag: &str, since: Date) -> bool {
    let is = |p: &Proposal| p.side_a.iter().chain(&p.side_b).any(|t| t == tag);
    let t = &w.treaties;
    t.table.open.iter().any(|p| is(&p.proposal))
        || (t.table.closed.iter()).any(|c| c.date > since && is(&c.proposal))
        || (t.agreements.iter()).any(|a| a.side_a.iter().chain(&a.side_b).any(|t| t == tag))
}

/// Bolivia proposed an alliance to the player, who then annexed it: the proposal closes that day
/// with the reason, and in the year after it proposes nothing and signs nothing.
#[test]
fn an_annexed_country_falls_silent() {
    let d = load(true);
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.sim.run_until(Date::new(1925, 1, 20));
    let day = Date::new(1925, 1, 20);
    let offer = alliance(&d, "BOL", "BRA");
    let table = &mut s.sim.world_mut().treaties.table;
    table.open.clear();
    let id = table.propose_by("BOL", "BRA", offer, day, true).unwrap();
    s.submit(GameCommand::Borders {
        op: annex("BOL", "BRA"),
    });
    s.sim.run_until(Date::new(1925, 1, 23));
    let w = s.world();
    assert!(!extinct::exists(w, ix(w, "BOL")), "{:?}", w.borders.refused);
    let closed = w.treaties.table.closed.iter().find(|c| c.id == id);
    let closed = closed.expect("closed the day it was annexed");
    let gone = Outcome::Failed(Why::Gone {
        country: "BOL".into(),
    });
    assert_eq!(closed.outcome, gone);
    let after = Date::new(1925, 1, 23);
    assert!(!speaks(w, "BOL", after));
    // The player asks it for a pact: nobody is there to answer.
    s.submit(GameCommand::ProposeTreaty {
        tag: "BRA".into(),
        to: "BOL".into(),
        proposal: alliance(&d, "BRA", "BOL"),
    });
    for month in 2..=12 {
        s.sim.run_until(Date::new(1925, month, 8));
        assert!(!speaks(s.world(), "BOL", after), "month {month}");
    }
    s.sim.run_until(Date::new(1926, 2, 8));
    assert!(!speaks(s.world(), "BOL", after), "the pacts of January");
}

/// Its agreements end, one among several goes on without it; it leaves the crises, and the war
/// that lost a side ends. The AI's proposals to it and from it are refused.
#[test]
fn it_leaves_what_only_a_country_does() {
    let d = load(true);
    let rules = d.rules();
    let borders = rules.borders.clone().unwrap();
    let cat = rules.treaties.clone().unwrap().clauses.clone().unwrap();
    let mut w = d.new_world();
    let (bol, chl, arg) = (ix(&w, "BOL"), ix(&w, "CHL"), ix(&w, "ARG"));
    let pry = ix(&w, "PRY");
    let pair = w.treaties.sign(agreement(&["BOL"], &["PER"]));
    let many = w.treaties.sign(agreement(&["BOL", "PER", "ARG"], &[]));
    let ask = alliance(&d, "BOL", "PER");
    open_crisis(&mut w, bol, pry, ask.clone(), None);
    assert_eq!(w.war.conflicts.crises.len(), 1);
    let war = |id, side_a: &[u16], side_b: &[u16]| War {
        id,
        side_a: side_a.to_vec(),
        side_b: side_b.to_vec(),
        crisis: u32::MAX,
        demand: ask.clone(),
        since: (1925, 1, 1),
    };
    w.war.conflicts.wars = vec![war(7, &[chl], &[bol]), war(8, &[chl], &[arg, bol])];
    run(&mut w, &borders, annex("BOL", "BRA"));
    let ids = |v: &[Agreement]| v.iter().map(|a| a.id).collect::<Vec<_>>();
    assert!(ids(&w.treaties.ended).contains(&pair));
    let left = w.treaties.agreements.iter().find(|a| a.id == many).unwrap();
    assert_eq!(left.side_a, ["PER", "ARG"]);
    let c = &w.war.conflicts;
    assert!(c.crises.is_empty());
    assert_eq!(c.wars.len(), 1, "the war with it alone ended");
    assert_eq!((c.wars[0].id, &c.wars[0].side_b[..]), (8, &[arg][..]));
    for (from, to) in [("BOL", "PER"), ("PER", "BOL")] {
        assert_eq!(
            put(&mut w, &cat, from, to, alliance(&d, from, to), DAY),
            None
        );
    }
    // Not Argentina: the agreement that stays already makes the two defend each other.
    assert!(put(&mut w, &cat, "PER", "COL", alliance(&d, "PER", "COL"), DAY).is_some());
}

/// The relations measure no country without land; with the switch off they still do, and that is
/// how Bolivia came to propose an alliance.
#[test]
fn it_is_nobodys_enemy() {
    for on in [true, false] {
        let d = load(on);
        let rules = d.rules();
        let mut w = d.new_world();
        run(&mut w, &rules.borders.clone().unwrap(), annex("BOL", "BRA"));
        let sh = rules.ai_alliance.unwrap().shadow.clone();
        let rel = bf_sim::relations::measure(&sh.relations, &sh.cat, &w, sh.table.as_deref(), 1925);
        let bol = ix(&w, "BOL");
        let measured = rel.pairs.iter().any(|p| p.a == bol || p.b == bol);
        assert_eq!(measured, !on);
    }
}

/// A country wholly occupied in an open war is still a country.
#[test]
fn an_occupied_country_exists() {
    let d = load(true);
    let mut w = d.new_world();
    let (bol, pry) = (ix(&w, "BOL"), ix(&w, "PRY"));
    let regions = w.econ.regions.iter().enumerate();
    let held = regions.filter(|(_, r)| r.market == bol);
    w.war.fighting.control = held.map(|(i, _)| (i as u32, pry)).collect();
    assert!(!w.war.fighting.control.is_empty());
    let day = w
        .treaties
        .table
        .propose("BOL", "BRA", alliance(&d, "BOL", "BRA"), DAY);
    assert!(day.is_some());
    extinct::sweep(&mut w, DAY);
    assert!(extinct::exists(&w, bol));
    assert_eq!(w.treaties.table.open.len(), 1);
}

/// Born again, it starts with no proposal, no agreement, and no old refusal in the way.
#[test]
fn born_again_it_starts_clean() {
    let d = load(true);
    let borders = d.rules().borders.clone().unwrap();
    let mut w = d.new_world();
    let bol = ix(&w, "BOL");
    let key_of = |id: u16| {
        let k = borders.state_ids.iter().find(|(_, i)| **i == id);
        k.unwrap().0.clone()
    };
    let states: Vec<String> = (w.econ.regions.iter())
        .filter(|r| r.market == bol)
        .map(|r| key_of(r.state))
        .collect();
    w.treaties.sign(agreement(&["BOL"], &["PER"]));
    let ask = alliance(&d, "BOL", "BRA");
    let table = &mut w.treaties.table;
    table.propose("BOL", "BRA", ask.clone(), DAY).unwrap();
    let p = table.open.pop().unwrap();
    table.closed.push(bf_sim::treaty_table::Closed {
        id: p.id,
        from: p.from,
        to: p.to,
        proposal: p.proposal,
        date: DAY,
        outcome: Outcome::Refused(None),
    });
    assert_eq!(table.propose("BOL", "BRA", ask.clone(), DAY), None);
    run(&mut w, &borders, annex("BOL", "BRA"));
    let free = Operation::Secede {
        from: "BRA".into(),
        states,
        tag: "BOL".into(),
        overlord: None,
        signatories: Vec::new(),
        terms: Terms::default(),
    };
    run(&mut w, &borders, free);
    assert!(extinct::exists(&w, bol));
    assert!(!speaks(&w, "BOL", DAY));
    let table = &mut w.treaties.table;
    assert!(table.propose("BOL", "BRA", ask, DAY).is_some());
}

/// The owner's save: annexed long ago, with the proposal on the table. Opened, it is gone; saved
/// and opened again, nothing more changes.
#[test]
fn an_old_save_opens_without_it() {
    let (old, new) = (load(false), load(true));
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(old.new_world(), 1925, start, 2, Some(old.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.submit(GameCommand::Borders {
        op: annex("BOL", "BRA"),
    });
    s.sim.run_until(Date::new(1925, 1, 7));
    let offer = alliance(&old, "BOL", "BRA");
    let table = &mut s.sim.world_mut().treaties.table;
    table.propose("BOL", "BRA", offer, Date::new(1925, 1, 7));
    assert!(speaks(s.world(), "BOL", start));
    let bytes = s.save("test", "old").unwrap();
    let s = Session::load(&bytes, 2, Some(new.rules())).unwrap();
    let w = s.world();
    assert!(!w.treaties.table.open.iter().any(|p| p.from == "BOL"));
    assert!(!speaks(w, "BOL", Date::new(1925, 1, 7)));
    let again = Session::load(&s.save("test", "new").unwrap(), 2, Some(new.rules())).unwrap();
    assert_eq!(s.state_hash(), again.state_hash());
}
