//! `even_peace` under the player's profile: Brazil frees Rio Grande do Sul and takes it back in a
//! war. The new country has one state, occupied, no government and an army that buys nothing, so
//! the end of the war is worth zero to it.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::records::WarEnd;
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Pending, ProposalAnswer, ai_answer, war_end};
use bf_sim::war::crisis::War;
use bf_sim::war::support::{Fall, Support};
use laplace_schelling::{Date, Fixed};

const STATE: &str = "BRA-RS";
/// A Tuesday: the table meets on the 9th.
const TODAY: Date = Date::new(1925, 2, 3);
const MONDAY: Date = Date::new(1925, 2, 9);
/// FN9's year of the forces' cost, as in `data/military/war.ron`.
const END_YEARS: u32 = 1000;

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let play = GameData::profile(&root.join("data"), "play").unwrap();
        GameData::load_with(&root, &play).unwrap()
    })
}

/// The catalogue the simulation answers with, `even_peace` on or off.
fn cat(even_peace: bool) -> ClauseCatalogue {
    let rules = data().rules();
    let cat = rules.treaties.unwrap().clauses.as_deref().unwrap().clone();
    assert!(cat.even_peace && cat.keeps_country, "the player's profile");
    ClauseCatalogue { even_peace, ..cat }
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn treaty(kind: ClauseKind, giver: Side, receiver: Side) -> Proposal {
    Proposal {
        side_a: vec!["BRA".into()],
        side_b: vec!["X00".into()],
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

/// The peace alone, the state and the union.
fn proposals() -> [Proposal; 3] {
    let states = vec![STATE.into()];
    let gives = |kind| treaty(kind, Side::Junior, Side::Senior);
    [
        treaty(ClauseKind::NonAggression, Side::All, Side::All),
        gives(ClauseKind::CedeStates { states }),
        gives(ClauseKind::Union),
    ]
}

/// The world with the new country beaten, and the number of its region.
fn beaten() -> &'static (GameWorld, u32) {
    static WORLD: OnceLock<(GameWorld, u32)> = OnceLock::new();
    WORLD.get_or_init(|| {
        let d = data();
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
        s.submit(GameCommand::Liberate {
            by: "BRA".into(),
            states: vec![STATE.into()],
            tag: None,
            subject: false,
        });
        s.sim.run_until(TODAY);
        let mut w = s.world().clone();
        let (bra, new) = (ix(&w, "BRA"), ix(&w, "X00"));
        let mut land = w.econ.regions.iter().zip(0u32..);
        let region = land.find(|(r, _)| r.market == new).unwrap().1;
        w.war.conflicts.crises.clear();
        w.war.conflicts.wars = vec![War {
            id: 7,
            side_a: vec![bra],
            side_b: vec![new],
            crisis: 0,
            demand: proposals()[2].clone(),
            since: (1925, 1, 21),
        }];
        w.war.fighting.control = vec![(region, bra)];
        w.war.fighting.support = vec![Support {
            country: new,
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
        w.war.countries[usize::from(new)].orders.clear();
        (w, region)
    })
}

#[test]
fn the_beaten_country_signs_the_peace_the_cession_and_the_union() {
    let (w, _) = beaten();
    for proposal in proposals() {
        assert_eq!(war_end(w, &proposal, "X00", END_YEARS), Fixed::ZERO);
        let sent = Pending {
            id: 0,
            from: "BRA".into(),
            to: "X00".into(),
            proposal,
            sent: TODAY,
            deadline: MONDAY,
            round: 1,
        };
        let answer = |even| ai_answer(w, &cat(even), &sent, true, END_YEARS);
        let kind = &sent.proposal.clauses[0].kind;
        assert_eq!(answer(true).0, ProposalAnswer::Accept, "{kind:?}");
        // Off: refused, and no term weighed against it.
        assert_eq!(answer(false), (ProposalAnswer::Refuse, None), "{kind:?}");
    }
}

/// The war is over on the day the table signs, and not in the next week of the forces.
#[test]
fn the_war_ends_on_the_day_of_the_signature() {
    let (w, region) = beaten();
    let (bra, new) = (ix(w, "BRA"), ix(w, "X00"));
    for (proposal, owner) in proposals().into_iter().zip([new, bra, bra]) {
        let mut s = Session::new(w.clone(), 1925, TODAY, 2, Some(data().rules()));
        s.submit(GameCommand::ProposeTreaty {
            tag: "BRA".into(),
            to: "X00".into(),
            proposal: proposal.clone(),
        });
        s.sim.run_until(MONDAY);
        assert_eq!(s.world().war.conflicts.wars.len(), 1, "before the table");
        s.sim.step();
        let w = s.world();
        let kind = &proposal.clauses[0].kind;
        let closed = &w.treaties.table.closed;
        assert!(w.war.conflicts.wars.is_empty(), "{kind:?}: {closed:?}");
        let past = w.records.wars.last().unwrap();
        assert_eq!((past.until, past.end), (MONDAY, WarEnd::Peace));
        assert!(past.agreement.is_some());
        assert_eq!(w.econ.regions[*region as usize].market, owner, "{kind:?}");
        assert!(w.war.fighting.control.is_empty());
        assert!(w.war.fighting.support.is_empty());
        // `peace_memory`: how the new country stood that day outlives its support.
        let kept: Vec<_> = w.war_memory.peaces_of(new).collect();
        assert_eq!(kept.len(), 1, "{kind:?}");
        assert_eq!((kept[0].against, kept[0].until), (bra, MONDAY));
        assert!(kept[0].weeks >= 1, "{:?}", kept[0]);
        for c in [bra, new] {
            assert!(!w.war.countries[usize::from(c)].mobilized);
        }
        // And the week after finds nothing left to end.
        s.sim.run_until(Date::new(1925, 2, 17));
        assert_eq!(s.world().records.wars.len(), 1);
        let after = s.world().war_memory.peaces_of(new).count();
        assert_eq!(after, 1, "the month of the memories keeps it");
    }
}
