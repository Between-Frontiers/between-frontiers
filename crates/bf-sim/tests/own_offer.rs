//! A country stands by what it proposed to the player (docs/treaties.pt-BR.md, "Quem propôs
//! sustenta o que propôs"), for each system that puts a proposal before the player: the proposal
//! sent back unchanged is signed, one better for it is signed, one that asks too much is not.

use std::path::PathBuf;

use bf_sim::alliance::{Deal, DealKind, deal_proposal, deals};
use bf_sim::data::GameData;
use bf_sim::game::GameWorld;
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side, ValueTerm};
use bf_sim::treaty_table::{
    Outcome, Pending, ProposalAnswer, account, own_offer, same_terms, swapped, week_full,
};
use bf_sim::war::crisis::War;
use bf_sim::war::support::{Support, SupportTerms};
use bf_sim::war::will::Stance;
use laplace_schelling::{Date, Fixed};

const PACTS: &str = "war,crisis,forces,negotiation,ai_alliance,ai_agreements";
const DAY: Date = Date::new(1925, 1, 5);

fn load(rules: &str) -> (GameData, ClauseCatalogue) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    let cat = (*d.rules().treaties.unwrap().clauses.clone().unwrap()).clone();
    (d, cat)
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn tag(w: &GameWorld, i: u16) -> String {
    let c = w.countries.iter().nth(usize::from(i)).unwrap();
    c.1.tag.clone()
}

fn play(w: &mut GameWorld, tag: &str) {
    let c = w.countries.iter().find(|(_, c)| c.tag == tag);
    w.player = c.map(|(id, _)| id);
    assert!(w.player.is_some());
}

fn gdp(w: &GameWorld, tag: &str) -> Fixed {
    bf_sim::treaty_table::Inputs::of(w).gdp[tag]
}

/// `by` pays `amount` more in `p`: on top of its payment, or out of the other's.
fn pays(p: &mut Proposal, by: &str, amount: Fixed) {
    let side = |a: bool| if a { Side::Senior } else { Side::Junior };
    let mine = p.side_a.iter().any(|t| t == by);
    for c in &mut p.clauses {
        if let ClauseKind::Payment { amount: old } = &mut c.kind {
            if c.giver == side(mine) {
                *old += amount;
            } else {
                *old -= amount;
            }
            assert!(*old > Fixed::ZERO);
            return;
        }
    }
    p.clauses.push(Clause {
        kind: ClauseKind::Payment { amount },
        giver: side(mine),
        receiver: side(!mine),
        until: None,
        note: None,
    });
}

/// `from` proposes `offer` to the player, who answers with it changed: how the counterproposal
/// ended, by the table's own week.
fn countered(
    w: &GameWorld,
    cat: &ClauseCatalogue,
    (from, player): (&str, &str),
    offer: &Proposal,
    end_years: u32,
    change: impl Fn(&mut Proposal),
) -> Outcome {
    let mut w = w.clone();
    play(&mut w, player);
    let table = &mut w.treaties.table;
    let id = table
        .propose_by(from, player, offer.clone(), DAY, true)
        .expect("nothing bars it");
    let mut q = offer.clone();
    change(&mut q);
    table
        .answers
        .push((id, player.into(), ProposalAnswer::Counter(q)));
    week_full(&mut w, cat, DAY, true, end_years);
    let closed = &w.treaties.table.closed;
    let back = closed.iter().rev().find(|c| c.from == player);
    back.expect("answered in the week").outcome.clone()
}

fn signed(o: &Outcome) -> bool {
    matches!(o, Outcome::Signed(_))
}

/// The three cases, with a payment as the change: nothing, the player pays a little, and the
/// other side is asked for half its GDP.
fn stands_by(
    w: &GameWorld,
    cat: &ClauseCatalogue,
    who: (&str, &str),
    offer: &Proposal,
    end_years: u32,
) {
    let (from, player) = who;
    let same = countered(w, cat, who, offer, end_years, |_| {});
    assert!(signed(&same), "{who:?} unchanged: {same:?}, {offer:?}");
    let little = gdp(w, player) / 10_000;
    let more = countered(w, cat, who, offer, end_years, |q| pays(q, player, little));
    assert!(signed(&more), "{who:?} better for it: {more:?}, {offer:?}");
    let half = gdp(w, from) / 2;
    let less = countered(w, cat, who, offer, end_years, |q| pays(q, from, half));
    assert!(!signed(&less), "{who:?} asked for too much: {offer:?}");
}

/// This January's deals to `player`, with the side that proposes and the proposal.
fn pacts(d: &GameData, w: &GameWorld, player: &str) -> Vec<(Deal, String, Proposal)> {
    let setup = d.rules().ai_alliance.expect("the alliance system");
    let sh = &setup.shadow;
    let rel = bf_sim::relations::measure(&sh.relations, &sh.cat, w, sh.table.as_deref(), 1925);
    let all = deals(&setup, w, &rel);
    all.into_iter()
        .filter(|x| x.to_player)
        .map(|x| {
            let (a, b) = (tag(w, x.a), tag(w, x.b));
            let p = deal_proposal(&setup.rules, x.kind, &a, &b);
            let from = if a == player { b } else { a };
            (x, from, p)
        })
        .collect()
}

/// IA16 and FN15: the three pacts, for every country that is proposed one in January 1925. The
/// other side pays for the pact up to what the threat makes it worth, and accepts it as well when
/// it is the player who proposes.
#[test]
fn a_pact_out_of_fear() {
    let (d, cat) = load(PACTS);
    let world = d.new_world();
    let mut kinds = [0; 4];
    for (_, c) in world.countries.iter() {
        let player = c.tag.as_str();
        let mut w = world.clone();
        play(&mut w, player);
        for (deal, from, offer) in pacts(&d, &w, player) {
            let who = (from.as_str(), player);
            let gives = deal.kind == DealKind::Guarantee && tag(&w, deal.a) == from;
            let kind = match deal.kind {
                DealKind::Alliance => 0,
                DealKind::NonAggression => 1,
                DealKind::Guarantee if gives => 2,
                DealKind::Guarantee => 3,
            };
            kinds[kind] += 1;
            // Every pair is weighed; the week is run for the first of each kind.
            let v = account(&w, &cat, &offer, &from);
            let security = v.term(ValueTerm::Security);
            if gives {
                // It gives the guarantee and gets nothing in it: it has no margin.
                assert_eq!(security, Fixed::ZERO, "{who:?}");
                assert!(v.total < Fixed::ZERO, "{who:?}");
            } else {
                assert!(v.total > Fixed::ZERO, "{who:?}: {v:?}");
                assert!(v.total <= gdp(&w, &from) / 100, "one point at most: {v:?}");
            }
            if kinds[kind] > 3 && from != "BOL" {
                continue;
            }
            println!("{who:?} {:?} margin {}", deal.kind, v.total.to_f64_lossy());
            stands_by(&w, &cat, who, &offer, 0);
            if gives {
                continue;
            }
            let most = v.total.mul_ratio(9, 10);
            let paid = countered(&w, &cat, who, &offer, 0, |q| pays(q, &from, most));
            assert!(signed(&paid), "{who:?} pays inside the margin: {paid:?}");
            let past = v.total.mul_ratio(11, 10);
            let paid = countered(&w, &cat, who, &offer, 0, |q| pays(q, &from, past));
            assert!(!signed(&paid), "{who:?} does not pay past it");
            // The player proposes the same pact.
            let mut w = w.clone();
            let table = &mut w.treaties.table;
            table.propose(player, &from, offer.clone(), DAY).unwrap();
            week_full(&mut w, &cat, DAY, true, 0);
            let last = w.treaties.table.closed.last().unwrap();
            assert!(signed(&last.outcome), "{who:?} asked: {:?}", last.outcome);
        }
    }
    println!("alliance, non-aggression, guarantee given, guarantee asked: {kinds:?}");
    assert!(kinds[0] + kinds[1] > 0 && kinds[2] + kinds[3] > 0);
}

/// Between two countries without a player the account has no such line and nobody stands by
/// anything: the simulation without a player is the same.
#[test]
fn nothing_changes_without_the_player() {
    let (d, cat) = load(PACTS);
    let mut w = d.new_world();
    let (from, offer) = {
        let mut w = w.clone();
        let tags: Vec<String> = w.countries.iter().map(|(_, c)| c.tag.clone()).collect();
        let first = tags.iter().find_map(|t| {
            play(&mut w, t);
            pacts(&d, &w, t).into_iter().next()
        });
        let (_, from, offer) = first.expect("a pact in January 1925");
        (from, offer)
    };
    let to = if offer.side_a[0] == from {
        offer.side_b[0].clone()
    } else {
        offer.side_a[0].clone()
    };
    for t in [&from, &to] {
        assert_eq!(
            account(&w, &cat, &offer, t).term(ValueTerm::Security),
            Fixed::ZERO
        );
    }
    let table = &mut w.treaties.table;
    let id = table.propose(&from, &to, offer.clone(), DAY).unwrap();
    let mut p: Pending = table.open.pop().unwrap();
    table.closed.push(bf_sim::treaty_table::Closed {
        id,
        from: from.clone(),
        to: to.clone(),
        proposal: offer.clone(),
        date: DAY,
        outcome: Outcome::Countered(id + 1),
    });
    (p.id, p.from, p.to) = (id + 1, to.clone(), from.clone());
    assert!(own_offer(&w, &p).is_none());
    play(&mut w, &to);
    assert!(own_offer(&w, &p).is_some_and(|own| same_terms(own, &swapped(&offer))));
}

/// The tariff preference of a dominion (`tariff_offers`).
#[test]
fn a_tariff_preference() {
    let (d, cat) = load("negotiation,tariff_offers");
    let mut w = d.new_world();
    let n = w.countries.len();
    let [gbr, can, usa] = ["GBR", "CAN", "USA"].map(|t| usize::from(ix(&w, t)));
    w.econ.trade.fit(n);
    for (s, b) in [(gbr, can), (can, gbr)] {
        w.econ.trade.last_year[s * n + b] = Fixed::from_int(1_000_000_000);
        w.econ.trade.last_year[usa * n + b] = Fixed::from_int(3_000_000_000);
    }
    for c in [gbr, can] {
        w.econ.markets[c].laws.effects[0].tariff = Fixed::from_ratio(250, 1000);
    }
    play(&mut w, "GBR");
    let setup = d.rules().tariff_offers.unwrap();
    let all = bf_sim::preference::offers(&setup, &w);
    let o = all.iter().find(|o| o.to_player).expect("Canada's offer");
    stands_by(&w, &cat, (&o.from, &o.to), &o.proposal, 0);
}

/// The offers for land of the historical cases (`land_price`): the buyer pays no more than it
/// offered beyond what the land is worth to it.
#[test]
fn an_offer_for_land() {
    let (d, cat) = load("war,crisis,forces,relations,negotiation,land_not_for_sale,land_price");
    let world = d.new_world();
    for (year, month, seller) in [(1929, 10, "GBR"), (1936, 9, "GBR"), (1946, 12, "DEN")] {
        let mut w = world.clone();
        play(&mut w, seller);
        let date = Date::new(year, month, 5);
        let all = bf_sim::land_offers::offers(&w, &cat, date);
        let (from, _, p) = all.first().expect("the case comes");
        let from = tag(&w, *from);
        let who = (from.as_str(), seller);
        let same = countered(&w, &cat, who, p, 0, |_| {});
        assert!(signed(&same), "{year} unchanged: {same:?}, {p:?}");
        let half = gdp(&w, &from) / 2;
        let less = countered(&w, &cat, who, p, 0, |q| pays(q, &from, half));
        assert!(!signed(&less), "{year}: asked for too much");
        let one = Fixed::from_int(1000);
        let more = countered(&w, &cat, who, p, 0, |q| pays(q, seller, one));
        assert!(signed(&more), "{year}: a little cheaper: {more:?}");
    }
}

/// The relief a debtor in strain asks (`debtor_asks_relief`).
#[test]
fn a_debtor_that_asks_for_relief() {
    let (d, cat) = load("negotiation,debt_worth_by_flow,relief_small_loss,debtor_asks_relief");
    let mut w = d.new_world();
    w.econ.ledger.year = 1925;
    let ger = usize::from(ix(&w, "GER"));
    let service = w.econ.ledger.yearly_service(ger as u16, 1925);
    let m = &mut w.econ.markets[ger];
    m.money.debt_fx = Fixed::ZERO;
    m.money.exchange_rate = m.money.parity;
    m.budget.revenue_avg = service.mul_ratio(100, 15) / 52;
    play(&mut w, "FRA");
    let all = bf_sim::relief_ask::requests(&w, &cat, Date::new(1925, 1, 7));
    let (from, to, p) = all
        .iter()
        .find(|(from, to, _)| from == "GER" && to == "FRA")
        .expect("Germany asks France");
    stands_by(&w, &cat, (from, to), p, 0);
}

/// Uruguay declared on Brazil, which offers it peace; Brazil's own guns still hold, so that by
/// the account alone (`war_will`) it would give nothing.
#[test]
fn a_peace_it_offered() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules = GameData::profile(&root.join("data"), "play").unwrap();
    let (d, cat) = load(&rules);
    let mut w = d.new_world();
    let (bra, ury) = (ix(&w, "BRA"), ix(&w, "URY"));
    let clause = |kind| Clause {
        kind,
        giver: Side::Junior,
        receiver: Side::Senior,
        until: None,
        note: None,
    };
    let cede = |states: &[&str]| ClauseKind::CedeStates {
        states: states.iter().map(|s| (*s).to_owned()).collect(),
    };
    // As the war support writes it: the side that declared is side A, though Brazil sends it.
    let offer = Proposal {
        side_a: vec!["URY".into()],
        side_b: vec!["BRA".into()],
        clauses: vec![clause(cede(&["BRA-RS"]))],
        term_years: None,
        notice_years: 0,
    };
    w.war.conflicts.wars.push(War {
        id: 900,
        side_a: vec![ury],
        side_b: vec![bra],
        crisis: u32::MAX,
        demand: offer.clone(),
        since: (1925, 1, 3),
    });
    let who = ("BRA", "URY");
    let years = 1000;
    let less = |w: &GameWorld| {
        countered(w, &cat, who, &offer, years, |q| {
            q.clauses[0].kind = ClauseKind::Payment {
                amount: Fixed::from_int(1_000_000),
            };
        })
    };
    // Before the war's first week no support is written, and the end of the war weighs.
    let same = countered(&w, &cat, who, &offer, years, |_| {});
    assert!(signed(&same), "unchanged, first week: {same:?}");
    let first = less(&w);
    assert!(signed(&first), "a payment, first week: {first:?}");
    // The support of a war just begun: Brazil holds.
    for country in [bra, ury] {
        let s = Support {
            country,
            value: 700,
            groups: vec![700],
            weeks: 1,
            killed_before: 0,
            basic_before: Fixed::ONE,
            momentum: Fixed::ZERO,
            terms: SupportTerms::default(),
            countdown: None,
            fallen: None,
            asked: 0,
        };
        w.war.fighting.support.push(s);
    }
    w.war.fighting.support.sort_by_key(|s| s.country);
    let read = bf_sim::war::will::reading(&w, &cat, &offer, "BRA").unwrap();
    assert_eq!(read.stance, Stance::Holds);
    let same = countered(&w, &cat, who, &offer, years, |_| {});
    assert!(signed(&same), "unchanged: {same:?}");
    // Less than it offered: a payment in place of the state.
    let less = less(&w);
    assert!(signed(&less), "a payment for the state: {less:?}");
    // Up to what the state is worth to it, and no more.
    let worth = bf_sim::treaty_table::land_value(&w, &cat, bra, "BRA-RS").unwrap();
    let pay = |part: i64| {
        countered(&w, &cat, who, &offer, years, |q| {
            q.clauses[0].kind = ClauseKind::Payment {
                amount: worth.mul_ratio(part, 10),
            };
        })
    };
    assert!(signed(&pay(9)), "a little under the state");
    assert!(!signed(&pay(20)), "twice the state");
    // Another state is not the one it offered.
    let other = countered(&w, &cat, who, &offer, years, |q| {
        q.clauses[0].kind = cede(&["BRA-SC"]);
    });
    assert!(!signed(&other), "another state");
    // One state more is one it did not offer.
    let more = countered(&w, &cat, who, &offer, years, |q| {
        q.clauses[0].kind = cede(&["BRA-RS", "BRA-SC"]);
    });
    assert!(!signed(&more), "a second state");
}

/// The last round: the player proposes, the other side counters, and the player sends its
/// counterproposal back.
#[test]
fn its_counterproposal_at_the_last_round() {
    let (d, cat) = load("war,crisis,forces,relations,negotiation,land_not_for_sale,land_price");
    let mut w = d.new_world();
    play(&mut w, "USA");
    let gbr = ix(&w, "GBR");
    let price = bf_sim::treaty_table::land_worth(&w, &cat, gbr, "JAM").unwrap();
    let low = Proposal {
        side_a: vec!["USA".into()],
        side_b: vec!["GBR".into()],
        clauses: vec![
            Clause {
                kind: ClauseKind::CedeStates {
                    states: vec!["JAM".into()],
                },
                giver: Side::Junior,
                receiver: Side::Senior,
                until: None,
                note: None,
            },
            Clause {
                kind: ClauseKind::Payment { amount: price / 2 },
                giver: Side::Senior,
                receiver: Side::Junior,
                until: None,
                note: None,
            },
        ],
        term_years: None,
        notice_years: 0,
    };
    let table = &mut w.treaties.table;
    table.propose("USA", "GBR", low, DAY).unwrap();
    week_full(&mut w, &cat, DAY, true, 0);
    let back = w.treaties.table.open.first().expect("it counters").clone();
    assert_eq!((back.from.as_str(), back.round), ("GBR", 2));
    for (cut, sign) in [(false, true), (true, false)] {
        let mut w = w.clone();
        let mut q = back.proposal.clone();
        if cut {
            pays(&mut q, "GBR", price / 4);
        }
        let answer = (back.id, "USA".to_owned(), ProposalAnswer::Counter(q));
        w.treaties.table.answers.push(answer);
        week_full(&mut w, &cat, DAY, true, 0);
        let last = w.treaties.table.closed.last().unwrap();
        assert_eq!(last.from, "USA");
        assert_eq!(signed(&last.outcome), sign, "{:?}", last.outcome);
    }
}
