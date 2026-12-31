//! How much land a country that wants out of a war gives in a counterproposal, against the one
//! state it offered (docs/treaties.pt-BR.md, "Quem propôs sustenta o que propôs"). A report: no
//! rule sets a limit there yet. `cargo test -p bf-sim --test peace_more_land -- --ignored
//! --nocapture`.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::GameWorld;
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Inputs, Outcome, ProposalAnswer, land_value, week_full};
use bf_sim::war::crisis::War;
use bf_sim::war::support::{Fall, Support, SupportTerms};
use laplace_schelling::{Date, Fixed};

const DAY: Date = Date::new(1925, 1, 5);
/// `support.end_years` of data/military/war.ron.
const END_YEARS: u32 = 1000;

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn cession(player: &str, loser: &str, states: &[(String, Fixed)]) -> Proposal {
    Proposal {
        side_a: vec![player.into()],
        side_b: vec![loser.into()],
        clauses: vec![Clause {
            kind: ClauseKind::CedeStates {
                states: states.iter().map(|(k, _)| k.clone()).collect(),
            },
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    }
}

/// The states of `owner` with what they are worth, the dearest first.
fn states(w: &GameWorld, cat: &ClauseCatalogue, owner: u16) -> Vec<(String, Fixed)> {
    let sale = cat.land_lock.as_ref().unwrap().sale.as_ref().unwrap();
    let mut out: Vec<_> = (sale.ids.iter())
        .filter(|(_, id)| {
            let mut all = w.econ.regions.iter();
            all.any(|r| r.state == **id && r.market == owner)
        })
        .map(|(k, _)| (k.clone(), land_value(w, cat, owner, k).unwrap_or_default()))
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

/// Whether `loser` signs `asked`: as the answer to its own `offer`, or proposed afresh.
fn signs(
    w: &GameWorld,
    cat: &ClauseCatalogue,
    (player, loser): (&str, &str),
    offer: Option<&Proposal>,
    asked: Proposal,
) -> bool {
    let mut w = w.clone();
    let table = &mut w.treaties.table;
    if let Some(offer) = offer {
        let id = table
            .propose_by(loser, player, offer.clone(), DAY, true)
            .unwrap();
        let answer = (id, player.into(), ProposalAnswer::Counter(asked));
        table.answers.push(answer);
    } else {
        table.propose(player, loser, asked, DAY).unwrap();
    }
    week_full(&mut w, cat, DAY, true, END_YEARS);
    let closed = &w.treaties.table.closed;
    let back = closed.iter().rev().find(|c| c.from == player).unwrap();
    matches!(back.outcome, Outcome::Signed(_))
}

#[test]
#[ignore = "report: how much land a country that wants out gives"]
fn how_much_land_who_wants_out_gives() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules = GameData::profile(&root.join("data"), "play").unwrap();
    let d = GameData::load_with(&root, &rules).unwrap_or_else(|e| panic!("{e}"));
    let cat = (*d.rules().treaties.unwrap().clauses.clone().unwrap()).clone();
    let new = d.new_world();
    // (value, fallen) of the loser's support; none is the war's first week.
    let moods = [
        ("first week", None),
        ("holds", Some((700, None))),
        ("spent", Some((299, None))),
        ("fallen", Some((299, Some(Fall::Cabinet)))),
    ];
    for (player, loser) in [
        ("URY", "BRA"),
        ("PRY", "BOL"),
        ("GER", "FRA"),
        ("SOV", "POL"),
        ("JAP", "CHN"),
        ("MEX", "USA"),
    ] {
        let mut w = new.clone();
        let (a, b) = (ix(&w, player), ix(&w, loser));
        w.player = w.countries.iter().nth(usize::from(a)).map(|(id, _)| id);
        let land = states(&w, &cat, b);
        let worth = |s: &[(String, Fixed)]| s.iter().map(|(_, v)| *v).sum::<Fixed>();
        // It offers the cheapest state that is worth something.
        let last = land.iter().rposition(|(_, v)| *v > Fixed::ZERO).unwrap();
        let mut order = land.clone();
        let offered = order.remove(last);
        order.insert(0, offered.clone());
        let offer = cession(player, loser, &order[..1]);
        w.war.conflicts.wars.push(War {
            id: 900,
            side_a: vec![a],
            side_b: vec![b],
            crisis: u32::MAX,
            demand: offer.clone(),
            since: (1925, 1, 3),
        });
        println!(
            "ZZ {loser} against {player}: {} states worth {:.1} m, GDP {:.1} m; offers {} worth {:.2} m",
            order.len(),
            worth(&order).to_f64_lossy() / 1e6,
            Inputs::of(&w).gdp[loser].to_f64_lossy() / 1e6,
            offered.0,
            offered.1.to_f64_lossy() / 1e6,
        );
        for (mood, support) in &moods {
            let mut w = w.clone();
            if let Some((value, fallen)) = support {
                for country in [a.min(b), a.max(b)] {
                    let of_loser = country == b;
                    w.war.fighting.support.push(Support {
                        country,
                        value: if of_loser { *value } else { 700 },
                        groups: vec![700],
                        weeks: 1,
                        killed_before: 0,
                        basic_before: Fixed::ONE,
                        momentum: Fixed::ZERO,
                        terms: SupportTerms::default(),
                        countdown: None,
                        fallen: if of_loser { *fallen } else { None },
                        asked: 0,
                    });
                }
            }
            let stance = bf_sim::war::will::reading(&w, &cat, &offer, loser).map(|r| r.stance);
            let most = |own: Option<&Proposal>| {
                (1..=order.len())
                    .rev()
                    .find(|&n| {
                        let asked = cession(player, loser, &order[..n]);
                        signs(&w, &cat, (player, loser), own, asked)
                    })
                    .unwrap_or(0)
            };
            for (how, n) in [("counter", most(Some(&offer))), ("afresh", most(None))] {
                let v = worth(&order[..n]);
                println!(
                    "ZZ   {mood} ({stance:?}) {how}: {n} of {} states, {:.1} m, {:.0} times the offer, {:.0} % of its land's worth",
                    order.len(),
                    v.to_f64_lossy() / 1e6,
                    v.to_f64_lossy() / offered.1.to_f64_lossy(),
                    100.0 * v.to_f64_lossy() / worth(&order).to_f64_lossy(),
                );
            }
        }
    }
}
