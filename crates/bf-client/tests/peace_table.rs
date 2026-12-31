//! The peace from end to end with the player's profile (`play`): Brazil at war with Uruguay.
//! "Propose peace" opens on a draft that can be sent as it is; the answer of the next Monday is a
//! signature that ends the war or a refusal; and the surrender of the enemy is what the way to the
//! peace opens, instead of a new draft.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bf_client::screens::journal;
use bf_client::screens::treaty_table::TableUi;
use bf_client::treaty_view::{self, EnemyOffer, Peace, Weighed};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Outcome, ProposalAnswer};
use bf_sim::war::WarOn;
use laplace_schelling::Date;

const ME: &str = "BRA";
const FOE: &str = "URY";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let play = GameData::profile(&root().join("data"), "play").unwrap();
        GameData::load_with(&root(), &play).unwrap()
    })
}

fn catalogue() -> &'static ClauseCatalogue {
    static CAT: OnceLock<ClauseCatalogue> = OnceLock::new();
    CAT.get_or_init(|| {
        let rules = data().rules();
        let clauses = rules.treaties.as_ref().and_then(|t| t.clauses.clone());
        (*clauses.expect("the play profile has the clauses")).clone()
    })
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn annexed() -> Proposal {
    Proposal {
        side_a: vec![ME.into()],
        side_b: vec![FOE.into()],
        clauses: vec![Clause {
            kind: ClauseKind::Union,
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    }
}

/// Brazil played, at war with Uruguay for its annexation since January 1925.
fn at_war() -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data().new_world(), 1925, start, 2, Some(data().rules()));
    s.submit(GameCommand::ChoosePlayer { tag: ME.into() });
    s.sim.run_until(Date::new(1925, 2, 3));
    let w = s.sim.world_mut();
    let war = WarOn {
        id: 0,
        side_a: vec![index(w, ME)],
        side_b: vec![index(w, FOE)],
        crisis: u32::MAX,
        demand: annexed(),
        since: (1925, 1, 1),
    };
    w.war.conflicts.wars.push(war);
    s
}

fn fighting(s: &Session) -> bool {
    let w = s.world();
    let at = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t);
    match (at(ME), at(FOE)) {
        (Some(a), Some(b)) => w.war.conflicts.at_war(a as u16, b as u16),
        _ => false,
    }
}

fn weigh(s: &Session, p: &Proposal) -> Weighed {
    let conduct = data().rules().fight.as_ref().and_then(|f| {
        let c = f.conduct.as_ref()?;
        Some(c.rules.support.end_years)
    });
    let peace = Peace {
        end_years: conduct.unwrap_or(0),
        own_victory: true,
        today: Some(s.clock().date),
        answers: None,
    };
    treaty_view::weigh(s.world(), catalogue(), ME, FOE, p, true, peace)
}

#[test]
fn the_peace_opens_ready_to_be_sent_and_is_answered() {
    let mut s = at_war();
    let table = TableUi::peace(ME, FOE);
    let (to, draft) = table.draft.expect("a draft");
    assert_eq!(to, FOE);
    let w = weigh(&s, &draft);
    assert_eq!(w.refusal(), None, "{w:?}");
    assert_eq!(w.ends_war(ME), Some(true));

    s.submit(GameCommand::ProposeTreaty {
        tag: ME.into(),
        to,
        proposal: draft.clone(),
    });
    s.sim.run_until(Date::new(1925, 2, 17));
    let closed = &s.world().treaties.table.closed;
    let line = closed.iter().find(|c| c.from == ME && c.to == FOE);
    match &line.expect("answered in two weeks").outcome {
        Outcome::Signed(_) => assert!(!fighting(&s), "signed, and the war goes on"),
        Outcome::Refused(_) => {
            assert!(weigh(&s, &draft).blocked.is_some(), "the same one waits");
            // Changing the term frees it at once.
            let other = Proposal {
                term_years: Some(10),
                ..draft
            };
            assert_eq!(weigh(&s, &other).blocked, None);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_surrender_of_the_enemy_is_what_the_peace_opens() {
    let mut s = at_war();
    let today = Date::new(1925, 2, 3);
    let id = (s.sim.world_mut().treaties.table)
        .propose(FOE, ME, annexed(), today)
        .expect("on the table");
    let view = treaty_view::read(s.world(), ME, catalogue(), today, 0).expect("a player");
    let (line, offer) = view.peace_from(FOE).expect("its peace");
    assert_eq!((line.id, offer), (id, EnemyOffer::Annexed));
    let opened = journal::Window::peace(Some(&view), ME, FOE);
    assert_eq!(opened.picked, Some(format!("{}{id}", journal::RECEIVED)));
    assert!(opened.table.draft.is_none());
    // Without it on the table, a new draft.
    let opened = journal::Window::peace(None, ME, FOE);
    assert_eq!(opened.picked.as_deref(), Some(journal::TABLE));
    assert!(opened.table.draft.is_some());

    s.submit(GameCommand::AnswerProposal {
        tag: ME.into(),
        id,
        answer: ProposalAnswer::Accept,
    });
    s.sim.run_until(Date::new(1925, 2, 17));
    assert!(!fighting(&s), "accepted, and the war goes on");
}
