//! The enemy's request of peace to the player stays on the table (switch `peace_request_stays`,
//! off; docs/war.pt-BR.md, "O pedido de paz que fica na mesa"): while Belgium wants out of its
//! war with France, played, its request is open; other terms replace it; the week it no longer
//! wants out warns and the next one takes it back.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Closed, Outcome, Pending, ProposalAnswer, doubts, request};
use bf_sim::war::support::{Fall, Support};
use laplace_schelling::{Date, Fixed};

fn data(on: bool) -> &'static GameData {
    static DATA: [OnceLock<GameData>; 2] = [OnceLock::new(), OnceLock::new()];
    DATA[usize::from(on)].get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut rules = "war,crisis,forces,negotiation,ai_peace,even_peace".to_owned();
        if on {
            rules.push_str(",peace_request_stays");
        }
        GameData::load_with(&root, &rules).unwrap_or_else(|e| panic!("{e}"))
    })
}

fn deal(from: &str, to: &str, kind: ClauseKind, giver: Side, receiver: Side) -> Proposal {
    Proposal {
        side_a: vec![from.into()],
        side_b: vec![to.into()],
        clauses: vec![Clause {
            kind,
            giver,
            receiver,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    }
}

fn demand() -> Proposal {
    let amount = Fixed::from_int(100_000_000);
    let kind = ClauseKind::Payment { amount };
    deal("FRA", "BEL", kind, Side::Junior, Side::Senior)
}

/// Belgium at war with France, played, since 1 January 1925. The clock is on a Tuesday, the
/// first Monday of the war run and Belgium's request open.
fn asked(on: bool) -> Session {
    asked_in(data(on))
}

fn asked_in(d: &GameData) -> Session {
    let mut w = d.new_world();
    let idx = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
    let (fra, bel) = (idx("FRA"), idx("BEL"));
    w.war.conflicts.wars.push(bf_sim::war::WarOn {
        id: 0,
        side_a: vec![fra],
        side_b: vec![bel],
        crisis: u32::MAX,
        demand: demand(),
        since: (1925, 1, 1),
    });
    let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
    s.sim.run_until(Date::new(1925, 1, 6));
    assert_eq!(open(&s).len(), 1, "Belgium wants out from its first week");
    s
}

fn open(s: &Session) -> Vec<Pending> {
    let open = s.world().treaties.table.open.iter();
    open.filter(|p| p.from == "BEL").cloned().collect()
}

fn closed(s: &Session) -> Vec<Closed> {
    let closed = s.world().treaties.table.closed.iter();
    closed.filter(|p| p.from == "BEL").cloned().collect()
}

fn belgium(s: &mut Session, change: impl Fn(&mut Support)) {
    let w = s.sim.world_mut();
    let c = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "BEL")
        .unwrap() as u16;
    let list = &mut w.war.fighting.support;
    change(list.iter_mut().find(|s| s.country == c).unwrap());
}

/// One week in which Belgium wants out, or not: by its support alone, France left without an army
/// for the ratio of the two not to tell.
fn week(s: &mut Session, wants_out: bool) {
    let value = if wants_out { 200 } else { 800 };
    belgium(s, |x| {
        x.value = value;
        x.groups.fill(value);
    });
    let w = s.sim.world_mut();
    let fra = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "FRA")
        .unwrap();
    for f in &mut w.war.countries[fra].formations {
        f.elements = f.elements / 1000;
    }
    for _ in 0..7 {
        s.sim.step();
    }
}

fn answer(s: &mut Session, answer: ProposalAnswer) {
    let id = open(s)[0].id;
    s.submit(GameCommand::AnswerProposal {
        tag: "FRA".into(),
        id,
        answer,
    });
}

#[test]
fn it_stays_while_belgium_wants_out() {
    let mut s = asked(true);
    let first = open(&s);
    for n in 0..30 {
        week(&mut s, true);
        let now = open(&s);
        assert_eq!(now.len(), 1, "week {n}");
        assert_eq!(now[0].id, first[0].id, "week {n}");
        assert!(!doubts(&now[0], s.clock().date), "week {n}");
    }
    assert_eq!(closed(&s), []);
    // Without the switch it lapses in four weeks.
    let mut s = asked(false);
    (0..4).for_each(|_| week(&mut s, true));
    assert_eq!(open(&s), []);
    assert_eq!(closed(&s)[0].outcome, Outcome::Lapsed);
}

#[test]
fn other_terms_replace_it() {
    let mut s = asked(true);
    let first = open(&s);
    assert_ne!(first[0].proposal, demand(), "a part of it");
    belgium(&mut s, |x| x.fallen = Some(Fall::Cabinet));
    week(&mut s, true);
    let now = open(&s);
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].proposal, demand(), "the whole of it");
    assert_ne!(now[0].id, first[0].id);
    let old = closed(&s);
    assert_eq!(
        (old[0].id, &old[0].outcome),
        (first[0].id, &Outcome::Lapsed)
    );
}

#[test]
fn it_warns_a_week_before_it_goes() {
    let mut s = asked(true);
    let id = open(&s)[0].id;
    week(&mut s, false);
    let warned = open(&s);
    assert_eq!(warned[0].id, id, "still there to be accepted");
    assert!(doubts(&warned[0], s.clock().date));
    // It changes its mind within the week.
    week(&mut s, true);
    assert!(!doubts(&open(&s)[0], s.clock().date));
    // Two weeks without wanting out.
    week(&mut s, false);
    let day = open(&s)[0].deadline.to_days() - 7;
    week(&mut s, false);
    assert_eq!(open(&s), []);
    let gone = closed(&s);
    assert_eq!((gone[0].id, &gone[0].outcome), (id, &Outcome::Lapsed));
    assert_eq!(gone[0].date.to_days(), day, "the day told");
    // Taken back is not refused: it may ask for the same at the pace of its requests.
    (0..9).for_each(|_| week(&mut s, true));
    assert_eq!(open(&s).len(), 1);
}

#[test]
fn accepted_in_the_last_week_it_is_signed() {
    let mut s = asked(true);
    week(&mut s, false);
    answer(&mut s, ProposalAnswer::Accept);
    week(&mut s, false);
    assert!(matches!(closed(&s)[0].outcome, Outcome::Signed(_)));
    assert!(s.world().war.conflicts.wars.is_empty(), "the peace");
}

#[test]
fn refused_the_same_one_waits_180_days() {
    let mut s = asked(true);
    answer(&mut s, ProposalAnswer::Refuse);
    week(&mut s, true);
    let refused = closed(&s)[0].clone();
    assert_eq!(refused.outcome, Outcome::Refused(None));
    while open(&s).is_empty() {
        week(&mut s, true);
        assert!(s.clock().date < Date::new(1925, 12, 1), "never back");
    }
    let days = open(&s)[0].sent.to_days() - refused.date.to_days();
    assert!((180..180 + 9 * 7).contains(&days), "{days}");
}

#[test]
fn it_goes_through_a_save() {
    let mut s = asked(true);
    (0..5).for_each(|_| week(&mut s, true));
    week(&mut s, false);
    let bytes = s.save("test", "request").unwrap();
    let mut back = Session::load(&bytes, 2, Some(data(true).rules())).unwrap();
    assert_eq!(open(&back), open(&s));
    assert!(
        doubts(&open(&back)[0], back.clock().date),
        "the warning too"
    );
    for wants in [true, false, false] {
        week(&mut s, wants);
        week(&mut back, wants);
        assert_eq!(open(&back), open(&s));
    }
    assert_eq!(open(&back), []);
    assert_eq!(back.world().treaties.table, s.world().treaties.table);
}

/// France, played, proposes a peace that pays Belgium, with Belgium's request on the table.
fn france_offers(s: &mut Session) {
    let amount = Fixed::from_int(1_000_000);
    let kind = ClauseKind::Payment { amount };
    s.submit(GameCommand::ProposeTreaty {
        tag: "FRA".into(),
        to: "BEL".into(),
        proposal: deal("FRA", "BEL", kind, Side::Senior, Side::Junior),
    });
    assert!(request(s.world(), "BEL", "FRA").is_some());
}

#[test]
fn it_goes_with_the_war() {
    // The war over, its request leaves the table, with the switch or without it.
    for on in [true, false] {
        let mut s = asked(on);
        france_offers(&mut s);
        week(&mut s, true);
        let w = s.world();
        assert!(w.war.conflicts.wars.is_empty(), "{:?}", w.treaties.table);
        assert_eq!(open(&s), [], "switch {on}");
        assert_eq!(closed(&s)[0].outcome, Outcome::Lapsed);
    }
}

#[test]
fn it_goes_with_a_war_that_ends_in_the_week_of_the_forces() {
    // Without `even_peace` the war ends the week after the signature, by the other path.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules = "war,crisis,forces,negotiation,ai_peace";
    let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    let mut s = asked_in(&d);
    france_offers(&mut s);
    week(&mut s, true);
    assert_eq!(s.world().war.conflicts.wars.len(), 1);
    assert_eq!(open(&s).len(), 1, "the war goes on, and the request");
    week(&mut s, true);
    assert!(s.world().war.conflicts.wars.is_empty());
    assert_eq!(open(&s), []);
    assert_eq!(closed(&s)[0].outcome, Outcome::Lapsed);
}
