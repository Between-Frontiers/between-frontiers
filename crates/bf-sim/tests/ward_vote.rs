//! The Saar waits for its treaty: the claimant for the year of the vote (switch
//! `claim_waits_treaty`, docs/relations.pt-BR.md, "Data da exigência"), and the people for the end
//! of the term, when they choose (switch `ward_vote`, docs/borders.pt-BR.md, "O fim do prazo de
//! uma tutela").

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::borders::op::{Operation, Subject};
use bf_sim::borders::vote::{WardVotes, choice};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::land_offers::offers;
use bf_sim::scenario::SubjectKind;
use bf_sim::treaty::ClauseCatalogue;
use bf_sim::treaty_table::land_worth;
use laplace_schelling::Date;

fn load(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load("ward_vote"))
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn regions(w: &GameWorld, tag: &str) -> Vec<usize> {
    let c = ix(w, tag);
    (w.econ.regions.iter().enumerate())
        .filter(|(_, r)| r.market == c)
        .map(|(i, _)| i)
        .collect()
}

/// `w` run from one date to another with the rules of `d`.
fn run(d: &GameData, w: GameWorld, from: Date, to: Date) -> GameWorld {
    let mut s = Session::new(w, 1925, from, 2, Some(d.rules()));
    s.sim.run_until(to);
    s.world().clone()
}

/// The world of 1925 with the rows by community, which the demography fills on the 15th.
fn world() -> GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD
        .get_or_init(|| {
            let d = data();
            run(
                d,
                d.new_world(),
                Date::new(1935, 1, 14),
                Date::new(1935, 1, 17),
            )
        })
        .clone()
}

/// The people of the Saar, profession by profession, split evenly among `cultures`.
fn peopled(cultures: &[&str]) -> GameWorld {
    let table = data().community_table.as_ref().unwrap();
    let ids: Vec<u16> = (cultures.iter())
        .map(|c| {
            let known = &table.catalogue.cultures;
            table.arrival[known.iter().position(|x| x.key == *c).unwrap()]
        })
        .collect();
    let mut w = world();
    for r in regions(&w, "SAA") {
        let rows = &mut w.demography.communities[r];
        let mut all = rows.people[0];
        for p in &rows.people[1..] {
            for (a, n) in all.iter_mut().zip(p) {
                *a += n;
            }
        }
        let n = ids.len() as i64;
        // The rest of the division is left out: one person more would make a majority.
        let people = vec![all.map(|a| a / n); ids.len()];
        (rows.ids, rows.people, rows.others) = (ids.clone(), people, Vec::new());
    }
    w
}

/// February 1935, the first month after the fifteen years of the treaty.
fn vote(d: &GameData, w: GameWorld) -> GameWorld {
    run(d, w, Date::new(1935, 1, 28), Date::new(1935, 2, 3))
}

/// The three ways out: the people of 1925 choose Germany; a French majority, France; a population
/// with no majority keeps the commission. Nobody but the Saar changes hands, without a war.
#[test]
fn the_people_choose() {
    let was = |w: &GameWorld| -> Vec<u16> { w.econ.regions.iter().map(|r| r.market).collect() };
    for (w, to) in [
        (world(), Some("GER")),
        (peopled(&["french"]), Some("FRA")),
        (peopled(&["german", "french"]), None),
        (peopled(&["polish"]), None),
    ] {
        let (before, saar) = (was(&w), regions(&w, "SAA"));
        let w = vote(data(), w);
        assert!(w.borders.refused.is_empty(), "{:?}", w.borders.refused);
        assert!(w.war.conflicts.is_empty());
        let mut want = before;
        for &r in saar.iter().filter(|_| to.is_some()) {
            want[r] = ix(&w, to.unwrap());
        }
        assert_eq!(was(&w), want, "{to:?}");
        let ops: Vec<&Operation> = w.borders.changes.iter().map(|c| &c.op).collect();
        match to {
            Some(to) => assert!(
                matches!(&ops[..], [Operation::Annex { from, into, colony: false, .. }]
                    if from == "SAA" && into == to),
                "{ops:?}"
            ),
            None => assert!(ops.is_empty(), "{ops:?}"),
        }
    }
}

/// Off, the term is not read; on, no other month votes, neither before the term nor after a vote
/// that kept the regime.
#[test]
fn one_vote_and_only_with_the_switch() {
    let off = load("");
    assert!(off.rules().ward_votes.is_none());
    assert!(vote(&off, world()).borders.is_empty());
    for (from, to) in [
        (Date::new(1934, 12, 28), Date::new(1935, 1, 3)),
        (Date::new(1935, 2, 26), Date::new(1935, 3, 3)),
    ] {
        assert!(run(data(), world(), from, to).borders.is_empty(), "{to:?}");
    }
}

/// Danzig has no term; the Saar's options and years come from the data.
#[test]
fn the_term_comes_from_the_treaty() {
    let votes = data().rules().ward_votes.unwrap();
    let terms: Vec<_> = (votes.terms.iter())
        .map(|t| (t.ward.as_str(), t.ends, t.options.join(" ")))
        .collect();
    assert_eq!(
        terms,
        [("SAA", Date::new(1935, 1, 10), "FRA GER".to_owned())]
    );
}

/// There is no vote while another power holds part of the land or it has an overlord, and a
/// country at war with it, or gone, does not receive it.
#[test]
fn the_vote_needs_a_free_ward_and_a_country_at_peace_with_it() {
    let votes: std::sync::Arc<WardVotes> = data().rules().ward_votes.unwrap();
    let chosen = |w: &GameWorld| choice(&votes, &votes.terms[0], w);
    let w = world();
    let (ger, saa, fra) = (ix(&w, "GER"), ix(&w, "SAA"), ix(&w, "FRA"));
    assert_eq!(chosen(&w).as_deref(), Some("GER"));

    let mut held = w.clone();
    let r = regions(&w, "SAA")[0] as u32;
    held.war.fighting.control.push((r, fra));
    assert_eq!(chosen(&held), None);

    let mut subject = w.clone();
    subject.borders.subjects = vec![None; w.countries.len()];
    assert_eq!(chosen(&subject).as_deref(), Some("GER"));
    subject.borders.subjects[usize::from(saa)] = Some(Subject {
        overlord: fra,
        kind: SubjectKind::Protectorate,
        since: Date::new(1930, 1, 1),
    });
    assert_eq!(chosen(&subject), None);

    let mut fight = w.clone();
    fight.war.conflicts.wars.push(bf_sim::war::WarOn {
        id: 1,
        side_a: vec![ger],
        side_b: vec![saa],
        crisis: 0,
        demand: bf_sim::treaty::Proposal {
            side_a: vec!["GER".into()],
            side_b: vec!["SAA".into()],
            clauses: Vec::new(),
            term_years: None,
            notice_years: 0,
        },
        since: (1934, 12, 1),
    });
    assert_eq!(chosen(&fight), None);

    // Its land goes to a country the treaty does not name: with all of Germany, France would be a
    // country of German culture, and the people could choose it.
    let (mut gone, pol) = (w.clone(), ix(&w, "POL"));
    for r in regions(&w, "GER") {
        gone.econ.regions[r].market = pol;
    }
    assert_eq!(chosen(&gone), None);
}

/// The claim on the Saar weighs in the hostility from 1925 and may be demanded, or fought for,
/// only in 1935; a claim without a date, from its first year. Off, from 1925 as every claim.
#[test]
fn the_claimant_waits_for_the_year_of_the_treaty() {
    const RULES: &str = "war,crisis,forces,relations,casus_belli";
    for on in [false, true] {
        let d = load(&format!(
            "{RULES}{}",
            if on { ",claim_waits_treaty" } else { "" }
        ));
        let s = d.relations_setup().expect("relations");
        let w = d.new_world();
        let (ger, saa, pol) = (ix(&w, "GER"), ix(&w, "SAA"), ix(&w, "POL"));
        let at = |y: i32| (s.waits(ger, saa, y), s.demandable(ger, saa, y));
        assert_eq!((at(1925), at(1934)), ((on, !on), (on, !on)));
        assert_eq!(at(1935), (false, true));
        assert_eq!(at(1936), (false, false), "the claim is closed");
        assert!(!s.waits(ger, pol, 1925) && s.demandable(ger, pol, 1925));
        assert!(s.claims.contains(&(ger, saa, 1925, Some(1935))));
        if !on {
            assert_eq!(s.claims, s.demands);
        }
        let setup = d.rules().casus_belli.expect("on");
        let holds = |y: i32| {
            bf_sim::war::casus_belli::gather(&setup, &w, Date::new(y, 2, 1))
                .iter()
                .any(|x| (x.0, x.1) == (ger, saa))
        };
        assert_eq!((holds(1925), holds(1935)), (!on, true));
    }
}

/// With the wait, the crisis of 1925 over the Saar (`tests/ai_crisis.rs`) does not open.
#[test]
fn germany_does_not_demand_the_saar_in_1925() {
    let d = load("war,crisis,forces,negotiation,ai_peace,ai_crisis,claim_waits_treaty");
    let start = d.new_world();
    let saar = regions(&start, "SAA");
    let w = run(&d, start, Date::new(1925, 1, 1), Date::new(1925, 7, 1));
    assert_eq!(regions(&w, "SAA"), saar);
    let asks = |s: &[u16]| s.contains(&ix(&w, "GER"));
    assert!(!w.war.conflicts.wars.iter().any(|x| asks(&x.side_a)));
}

/// The Saar is not for sale: it is no colony nor in the list. Even if it were, Germany would not
/// offer to buy it before the year of the treaty.
#[test]
fn germany_does_not_offer_to_buy_the_saar_before_the_vote() {
    const RULES: &str = "war,crisis,forces,relations,negotiation,land_not_for_sale,land_price";
    for on in [false, true] {
        let d = load(&format!(
            "{RULES}{}",
            if on { ",claim_waits_treaty" } else { "" }
        ));
        let w = d.new_world();
        let (ger, saa) = (ix(&w, "GER"), ix(&w, "SAA"));
        let mut cat = (*d.rules().treaties.unwrap().clauses.clone().unwrap()).clone();
        let offered = |cat: &ClauseCatalogue| -> Vec<i32> {
            (1925..1935)
                .filter(|&y| {
                    (offers(&w, cat, Date::new(y, 1, 1)).iter())
                        .any(|(from, to, _)| (*from, *to) == (ger, saa))
                })
                .collect()
        };
        assert_eq!(land_worth(&w, &cat, saa, "DEU-SL"), None);
        assert!(offered(&cat).is_empty());

        let sale = cat.land_lock.as_mut().unwrap().sale.as_mut().unwrap();
        sale.rule.also.push("DEU-SL".into());
        assert!(land_worth(&w, &cat, saa, "DEU-SL").is_some());
        // Off, one offer: a state comes up once every ten years.
        assert_eq!(offered(&cat).len(), usize::from(!on), "{on}");
    }
}
