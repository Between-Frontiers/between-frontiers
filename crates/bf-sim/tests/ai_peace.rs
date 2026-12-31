//! IA14, the AI's peace (switch `ai_peace`, off; docs/ai.pt-BR.md): the AI that declared
//! accepts the peace that gives it its war's demand or part of it (it no longer refuses its own
//! victory, `treaties.pt-BR.md`, "A fazer").

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Pending, own_victory};
use laplace_schelling::{Date, Fixed};

fn data() -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load(&root).unwrap_or_else(|e| panic!("{e}"))
}

/// Hungary declared on Czechoslovakia for a payment; Czechoslovakia offers that payment, or half
/// of it (`part_of`): the peace Hungary fights for. Another proposal is not.
#[test]
fn the_war_s_own_demand_is_a_victory() {
    let d = data();
    let mut w = d.new_world();
    let idx = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
    let (hun, cze) = (idx("HUN"), idx("CZE"));
    let demand = Proposal {
        side_a: vec!["HUN".into()],
        side_b: vec!["CZE".into()],
        clauses: vec![Clause {
            kind: ClauseKind::Payment {
                amount: Fixed::from_int(1_000_000_000),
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
        side_a: vec![hun],
        side_b: vec![cze],
        crisis: u32::MAX,
        demand: demand.clone(),
        since: (1925, 1, 1),
    });
    let offer = |p: Proposal| Pending {
        id: 0,
        from: "CZE".into(),
        to: "HUN".into(),
        proposal: p,
        sent: Date::new(1925, 6, 1),
        deadline: Date::new(1925, 7, 1),
        round: 1,
    };
    assert!(own_victory(&w, &offer(demand.clone())));
    assert!(own_victory(
        &w,
        &offer(bf_sim::war::support::part_of(&demand))
    ));
    let mut other = demand.clone();
    other.clauses[0].kind = ClauseKind::Payment {
        amount: Fixed::from_int(7),
    };
    assert!(!own_victory(&w, &offer(other)));
    // Sent the other way (Hungary offering), it is not Hungary's victory to accept.
    let mut back = offer(demand);
    std::mem::swap(&mut back.from, &mut back.to);
    assert!(!own_victory(&w, &back));
}

/// France at war with Belgium, both the AI's: Belgium, far below a third of France's combat
/// power, asks for peace within weeks with the switch; without it, its war support still holds.
#[test]
fn the_weaker_side_asks_for_peace_by_the_force_ratio() {
    use bf_sim::game::Session;
    let asked = |on: bool| -> usize {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rules = if on {
            "war,crisis,forces,negotiation,ai_peace"
        } else {
            "war,crisis,forces,negotiation"
        };
        let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
        let mut w = d.new_world();
        let idx = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
        let (fra, bel) = (idx("FRA"), idx("BEL"));
        w.war.conflicts.wars.push(bf_sim::war::WarOn {
            id: 0,
            side_a: vec![fra],
            side_b: vec![bel],
            crisis: u32::MAX,
            demand: Proposal {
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
            },
            since: (1925, 1, 1),
        });
        let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
        s.sim.run_until(Date::new(1925, 4, 1));
        let t = &s.world().treaties.table;
        t.open.iter().filter(|p| p.from == "BEL").count()
            + t.closed.iter().filter(|p| p.from == "BEL").count()
    };
    let (off, on) = (asked(false), asked(true));
    println!("Belgium's proposals of peace by April 1925: off {off}, on {on}");
    assert_eq!(off, 0);
    assert!(on > 0);
}

/// Belgium declares on France and is far the weaker: it calls the war off in the first weeks;
/// with `declarer_fights_on` the force alone does not end it, not even with Belgian land lost: its
/// war support does, or the fall of its government.
#[test]
fn who_declared_does_not_leave_for_being_weaker() {
    use bf_sim::game::Session;
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Whether it ended, the land lost first, and whether Belgium still wanted the war the week
    // before.
    let ends = |rules: &str| -> (bool, bool, bool) {
        let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
        let mut w = d.new_world();
        let idx = |t: &str| w.countries.iter().position(|(_, c)| c.tag == t).unwrap() as u16;
        let (fra, bel) = (idx("FRA"), idx("BEL"));
        w.war.conflicts.wars.push(bf_sim::war::WarOn {
            id: 0,
            side_a: vec![bel],
            side_b: vec![fra],
            crisis: u32::MAX,
            demand: Proposal {
                side_a: vec!["BEL".into()],
                side_b: vec!["FRA".into()],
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
            },
            since: (1925, 1, 1),
        });
        let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
        // Week by week: whether French troops ever held Belgian land before the end.
        let (mut lost, mut willing) = (false, true);
        for week in 1..=12 {
            let day = Date::from_days(Date::new(1925, 1, 1).to_days() + 7 * week);
            s.sim.run_until(day);
            let w = s.world();
            if w.war.conflicts.wars.is_empty() {
                return (true, lost, willing);
            }
            lost |= (w.war.fighting.control.iter())
                .any(|&(r, by)| by == fra && w.econ.regions[r as usize].market == bel);
            // A week's fall in support is a few points: 350 is well above the limit of 300.
            willing = (w.war.fighting.support_of(bel))
                .is_none_or(|s| s.fallen.is_none() && s.value > 350);
        }
        (false, lost, willing)
    };
    let rules = "war,crisis,forces,negotiation,ai_peace";
    let off = ends(rules);
    let on = ends(&format!("{rules},declarer_fights_on"));
    println!("(ended, land lost first, willing): off {off:?}, on {on:?}");
    assert_eq!(off, (true, false, true), "it leaves for the force alone");
    assert!(
        !(on.0 && on.2),
        "it left while its people still bore the war"
    );
}
