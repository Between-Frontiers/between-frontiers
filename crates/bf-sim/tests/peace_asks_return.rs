//! The enemy whose request of peace the player refused, or let lapse, asks again when the
//! cooldown is over, with nothing else on the table (`Switches::even_peace`; docs/treaties.pt-BR.md).

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Outcome, Pending, ProposalAnswer};
use laplace_schelling::{Date, Fixed};

/// Belgium at war with France, played, since 1 January 1925, its first request open.
fn asked() -> Session {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Without `ai_peace` the war support alone says who wants out.
    let rules = "war,crisis,forces,negotiation,even_peace";
    let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    let mut w = d.new_world();
    let idx = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
    let (fra, bel) = (idx("FRA"), idx("BEL"));
    let demand = Proposal {
        side_a: vec!["FRA".into()],
        side_b: vec!["BEL".into()],
        clauses: vec![Clause {
            kind: ClauseKind::Payment {
                amount: Fixed::from_int(100_000_000),
            },
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    };
    w.war.conflicts.wars.push(bf_sim::war::WarOn {
        id: 0,
        side_a: vec![fra],
        side_b: vec![bel],
        crisis: u32::MAX,
        demand,
        since: (1925, 1, 1),
    });
    let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
    s.sim.run_until(Date::new(1925, 1, 6));
    week(&mut s);
    assert_eq!(open(&s).len(), 1, "Belgium wants out");
    s
}

fn open(s: &Session) -> Vec<Pending> {
    let open = s.world().treaties.table.open.iter();
    open.filter(|p| p.from == "BEL").cloned().collect()
}

/// One week in which Belgium wants out and France's people stand by the war.
fn week(s: &mut Session) {
    let w = s.sim.world_mut();
    for (tag, value) in [("BEL", 200), ("FRA", 800)] {
        let c = w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16;
        let x = w.war.fighting.support.iter_mut().find(|s| s.country == c);
        let x = x.expect("still at war");
        x.value = value;
        x.groups.fill(value);
    }
    for _ in 0..7 {
        s.sim.step();
    }
}

#[test]
fn a_request_refused_or_lapsed_comes_back() {
    for refuse in [true, false] {
        let mut s = asked();
        if refuse {
            s.submit(GameCommand::AnswerProposal {
                tag: "FRA".into(),
                id: open(&s)[0].id,
                answer: ProposalAnswer::Refuse,
            });
        }
        while !open(&s).is_empty() {
            week(&mut s);
        }
        let closed = s.world().treaties.table.closed.last().unwrap().clone();
        let outcome = if refuse {
            Outcome::Refused(None)
        } else {
            Outcome::Lapsed
        };
        assert_eq!(closed.outcome, outcome);
        while open(&s).is_empty() {
            week(&mut s);
            let today = s.clock().date;
            assert!(today < Date::new(1926, 1, 1), "never back: {outcome:?}");
        }
        // The cooldown, and at most the eight weeks between two requests.
        let days = open(&s)[0].sent.to_days() - closed.date.to_days();
        assert!((180..180 + 9 * 7).contains(&days), "{outcome:?}: {days}");
    }
}

/// Whoever puts proposals on the table reads its switches: the war, the pacts, the breaking
/// of pacts and the tariff offers, each with its own copy of the clauses.
#[test]
fn every_proposer_reads_the_switches_of_the_table() {
    let base = "war,crisis,forces,negotiation,ai_alliance,ai_agreements,ai_denounce,tariff_offers";
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for on in [false, true] {
        let more = if on {
            ",even_peace,gone_countries_leave"
        } else {
            ""
        };
        let d = GameData::load_with(&root, &format!("{base}{more}"));
        let r = d.unwrap_or_else(|e| panic!("{e}")).rules();
        let war = r.crisis.expect("the crises");
        let pacts = r.ai_alliance.expect("the pacts");
        let breaks = r.ai_denounce.expect("the breaking of pacts");
        let offers = r.tariff_offers.expect("the tariff offers");
        for (who, cat) in [
            ("war", war.clauses.as_ref().expect("the clauses")),
            ("pacts", &*pacts.clauses),
            ("breaks", &*breaks.clauses),
            ("offers", &*offers.clauses),
        ] {
            assert_eq!((cat.even_peace, cat.gone_leave), (on, on), "{who}");
        }
    }
}
