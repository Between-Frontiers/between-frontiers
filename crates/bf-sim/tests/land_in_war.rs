//! `land_price_in_war` under the player's profile: what land a country gives in a peace, by how it
//! stands in the war, and the wars between AIs that still end. The two reports:
//! `cargo test --release -p bf-sim --test land_in_war -- --ignored --nocapture`.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{ProposalAnswer, end_worth, land_value, respond_to};
use bf_sim::war::ceded::priced;
use bf_sim::war::crisis::War;
use bf_sim::war::support::{Fall, Support, SupportTerms};
use bf_sim::war::will::{Stance, reading};
use laplace_schelling::{Date, Fixed};

/// `support.end_years` of data/military/war.ron.
const END_YEARS: u32 = 1000;
const START: Date = Date::new(1925, 1, 1);
/// (who asks for the land, who gives it).
const PAIRS: [(&str, &str); 6] = [
    ("URY", "BRA"),
    ("PRY", "BOL"),
    ("GER", "FRA"),
    ("SOV", "POL"),
    ("JAP", "CHN"),
    ("MEX", "USA"),
];

fn load(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let play = GameData::profile(&root.join("data"), "play").unwrap();
    let mut names: Vec<&str> = play.split(',').map(str::trim).collect();
    names.retain(|n| *n != "land_price_in_war");
    if on {
        names.push("land_price_in_war");
    }
    GameData::load_with(&root, &names.join(",")).unwrap()
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(true))
}

fn catalogue(d: &GameData) -> ClauseCatalogue {
    d.rules()
        .treaties
        .unwrap()
        .clauses
        .as_deref()
        .unwrap()
        .clone()
}

fn cat() -> &'static ClauseCatalogue {
    static CAT: OnceLock<ClauseCatalogue> = OnceLock::new();
    CAT.get_or_init(|| {
        let cat = catalogue(data());
        assert!(
            cat.war_will.as_ref().unwrap().land.is_some(),
            "the switch is read"
        );
        cat
    })
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn cession(winner: &str, loser: &str, states: &[String]) -> Proposal {
    Proposal {
        side_a: vec![winner.into()],
        side_b: vec![loser.into()],
        clauses: vec![Clause {
            kind: ClauseKind::CedeStates {
                states: states.to_vec(),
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

/// The states of `owner` with what they are worth in peace, the cheapest first.
fn states(w: &GameWorld, owner: &str) -> Vec<(String, Fixed)> {
    let owner = ix(w, owner);
    let sale = cat().land_lock.as_ref().unwrap().sale.as_ref().unwrap();
    let mut out: Vec<_> = (sale.ids.iter())
        .filter(|(_, id)| {
            let mut all = w.econ.regions.iter();
            all.any(|r| r.state == **id && r.market == owner)
        })
        .map(|(k, _)| {
            let v = land_value(w, cat(), owner, k).unwrap_or_default();
            (k.clone(), v)
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    out
}

fn declare(w: &mut GameWorld) {
    for (n, (a, b)) in PAIRS.iter().enumerate() {
        let id = 900 + n as u32;
        if w.war.conflicts.wars.iter().any(|x| x.id == id) {
            continue;
        }
        let first = states(w, b).into_iter().rfind(|(_, v)| *v > Fixed::ZERO);
        let demand = cession(a, b, &[first.unwrap().0]);
        let war = War {
            id,
            side_a: vec![ix(w, a)],
            side_b: vec![ix(w, b)],
            crisis: u32::MAX,
            demand,
            since: (1925, 1, 1),
        };
        w.war.conflicts.wars.push(war);
    }
}

/// The six wars after six weeks, no land taken: the forces buy what a war makes them buy.
fn at_war() -> &'static GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD.get_or_init(|| {
        let d = data();
        let mut s = Session::new(d.new_world(), 1925, START, 2, Some(d.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: "NZL".into() });
        s.sim.step();
        declare(s.sim.world_mut());
        for _ in 0..42 {
            s.sim.step();
        }
        let mut w = s.world().clone();
        w.war.fighting.control.clear();
        w.war.fighting.occupied.clear();
        declare(&mut w);
        w
    })
}

#[derive(Clone, Copy, Debug)]
enum Mood {
    FirstWeek,
    At(i32),
    Fallen,
}

/// The world with `loser` in `mood`, its enemy at 700, and the same guns on both sides.
fn world_in(winner: &str, loser: &str, mood: Mood) -> GameWorld {
    let mut w = at_war().clone();
    let (a, b) = (ix(&w, winner), ix(&w, loser));
    w.player = w.countries.iter().nth(usize::from(a)).map(|(id, _)| id);
    let army = w.war.countries[usize::from(b)].formations.clone();
    w.war.countries[usize::from(a)].formations = army;
    w.war
        .fighting
        .support
        .retain(|s| s.country != a && s.country != b);
    let (value, fallen) = match mood {
        Mood::FirstWeek => return w,
        Mood::At(v) => (v, None),
        Mood::Fallen => (90, Some(Fall::Cabinet)),
    };
    for country in [a, b] {
        let lost = country == b;
        w.war.fighting.support.push(Support {
            country,
            value: if lost { value } else { 700 },
            groups: vec![700],
            weeks: 6,
            killed_before: 0,
            basic_before: Fixed::ONE,
            momentum: Fixed::ZERO,
            terms: SupportTerms::default(),
            countdown: None,
            fallen: if lost { fallen } else { None },
            asked: 0,
        });
    }
    w.war.fighting.support.sort_by_key(|s| s.country);
    w
}

fn answer(w: &GameWorld, p: &Proposal, loser: &str, own: Option<&Proposal>) -> ProposalAnswer {
    respond_to(w, cat(), p, loser, true, END_YEARS, own).0
}

fn hold(w: &mut GameWorld, state: &str, by: &str) {
    let id = data().border_rules.state_ids[state];
    let r = w.econ.regions.iter().position(|r| r.state == id).unwrap() as u32;
    let by = ix(w, by);
    w.war.fighting.control.push((r, by));
    w.war.fighting.control.sort_unstable();
}

/// How many of the cheapest `land` `loser` signs away.
fn most(w: &GameWorld, winner: &str, loser: &str, land: &[(String, Fixed)]) -> usize {
    let keys: Vec<String> = land.iter().map(|(k, _)| k.clone()).collect();
    let signs = |n: &usize| {
        let p = cession(winner, loser, &keys[..*n]);
        answer(w, &p, loser, None) == ProposalAnswer::Accept
    };
    (1..=keys.len()).rev().find(signs).unwrap_or(0)
}

/// In the war's first week nobody wants out, and no land goes.
#[test]
fn in_the_first_week_a_country_gives_no_land() {
    let w = world_in("GER", "FRA", Mood::FirstWeek);
    let land = states(&w, "FRA");
    let one = cession("GER", "FRA", &[land.last().unwrap().0.clone()]);
    let r = reading(&w, cat(), &one, "FRA").unwrap();
    assert_eq!((r.stance, r.support), (Stance::Holds, 800));
    assert_eq!(answer(&w, &one, "FRA", None), ProposalAnswer::Refuse);
}

/// Poland wants out: the state the enemy holds goes, the dearest it does not hold stays, and the
/// answer to both is the first alone. A fallen government gives both.
#[test]
fn what_the_enemy_holds_goes_and_the_rest_has_a_price() {
    let mut w = world_in("SOV", "POL", Mood::At(299));
    let land = states(&w, "POL");
    let (dear, held) = (&land[land.len() - 1].0, &land[0].0);
    hold(&mut w, held, "SOV");
    let free = cession("SOV", "POL", std::slice::from_ref(held));
    assert!(priced(&w, cat(), &free, "POL").is_empty());
    assert_eq!(answer(&w, &free, "POL", None), ProposalAnswer::Accept);
    let alone = cession("SOV", "POL", std::slice::from_ref(dear));
    assert_eq!(answer(&w, &alone, "POL", None), ProposalAnswer::Refuse);
    let both = cession("SOV", "POL", &[dear.clone(), held.clone()]);
    assert_eq!(
        answer(&w, &both, "POL", None),
        ProposalAnswer::Counter(free)
    );
    // What it offered itself it signs, and not the rest of the country on top.
    let own = answer(&w, &alone, "POL", Some(&alone));
    assert_eq!(own, ProposalAnswer::Accept);
    let all: Vec<String> = land[1..].iter().map(|(k, _)| k.clone()).collect();
    let more = answer(&w, &cession("SOV", "POL", &all), "POL", Some(&alone));
    assert_ne!(more, ProposalAnswer::Accept);

    let mut w = world_in("SOV", "POL", Mood::Fallen);
    hold(&mut w, held, "SOV");
    assert!(priced(&w, cat(), &both, "POL").is_empty());
    assert_eq!(answer(&w, &both, "POL", None), ProposalAnswer::Accept);
}

/// However dear its forces, a country that wants out gives a small part of its land for the end
/// of the war alone, and more the more it is spent.
#[test]
fn the_end_of_the_war_pays_for_a_part_of_the_land() {
    for (winner, loser) in [("GER", "FRA"), ("MEX", "USA")] {
        let land = states(at_war(), loser);
        let all: Fixed = land.iter().map(|(_, v)| *v).sum();
        let share = |support| {
            let w = world_in(winner, loser, Mood::At(support));
            let n = most(&w, winner, loser, &land);
            let given: Fixed = land[..n].iter().map(|(_, v)| *v).sum();
            given.to_f64_lossy() / all.to_f64_lossy()
        };
        let (tired, spent) = (share(299), share(110));
        assert!(
            tired > 0.0 && tired < spent && spent < 0.3,
            "{loser}: {tired} {spent}"
        );
    }
}

/// The price falls with the support and with the land occupied, a colony costs less than the same
/// land at home, and no state is free while the government stands.
#[test]
fn the_price_follows_the_war() {
    let land = states(at_war(), "FRA");
    let dear = &land.last().unwrap().0;
    let one = cession("GER", "FRA", std::slice::from_ref(dear));
    let price = |w: &GameWorld| priced(w, cat(), &one, "FRA")[0].price;
    let spent = world_in("GER", "FRA", Mood::At(299));
    let worn = world_in("GER", "FRA", Mood::At(110));
    assert!(price(&worn) < price(&spent));
    assert!(price(&worn) > Fixed::ZERO);
    let mut held = spent.clone();
    for (k, _) in land.iter().rev().skip(1).take(10) {
        hold(&mut held, k, "GER");
    }
    assert!(price(&held) < price(&spent));
    let mut colony = spent.clone();
    let id = data().border_rules.state_ids[dear];
    let mut regions = colony.econ.regions.iter_mut();
    regions.find(|r| r.state == id).unwrap().colony = true;
    assert!(price(&colony) < price(&spent));
}

/// The switch off: as before, who wants out gives any land that does not end the country.
#[test]
fn off_who_wants_out_gives_all_but_the_last_state() {
    let off = catalogue(&load(false));
    assert!(off.war_will.as_ref().unwrap().land.is_none());
    let w = world_in("GER", "FRA", Mood::At(299));
    let keys: Vec<String> = (states(&w, "FRA")[1..].iter())
        .map(|(k, _)| k.clone())
        .collect();
    let p = cession("GER", "FRA", &keys);
    let a = respond_to(&w, &off, &p, "FRA", true, END_YEARS, None).0;
    assert_eq!(a, ProposalAnswer::Accept);
}

#[test]
#[ignore = "report: how much land each of six countries gives, by how it stands in the war"]
fn how_much_land_each_gives() {
    for (winner, loser) in PAIRS {
        let land = states(at_war(), loser);
        let all: Fixed = land.iter().map(|(_, v)| *v).sum();
        let end = {
            let w = world_in(winner, loser, Mood::At(299));
            let p = cession(winner, loser, &[land[0].0.clone()]);
            end_worth(&w, cat(), &p, loser, END_YEARS)
        };
        println!(
            "ZZ {loser} against {winner}: {} states, a year of value added {:.0} m, the war's end {:.1} m ({:.2} % of it)",
            land.len(),
            all.to_f64_lossy() / 20e6,
            end.to_f64_lossy() / 1e6,
            2000.0 * end.to_f64_lossy() / all.to_f64_lossy(),
        );
        for mood in [
            Mood::FirstWeek,
            Mood::At(600),
            Mood::At(299),
            Mood::At(200),
            Mood::At(110),
            Mood::Fallen,
        ] {
            for held in [0, 25] {
                let mut w = world_in(winner, loser, mood);
                // The enemy holds the dearest states up to `held` per cent of the land's worth.
                let mut free = land.clone();
                let mut sum = Fixed::ZERO;
                while held > 0 && free.len() > 1 && sum * 100 < all * held {
                    let (k, v) = free.pop().unwrap();
                    sum += v;
                    hold(&mut w, &k, winner);
                }
                let n = most(&w, winner, loser, &free);
                let v: Fixed = free[..n].iter().map(|(_, v)| *v).sum();
                let one = (free.iter().rev())
                    .find(|x| most(&w, winner, loser, std::slice::from_ref(x)) == 1);
                println!(
                    "ZZ   {mood:?}, {held} % held: {n} of {} not held, {:.1} % of the land's worth; the dearest it gives alone {:?}",
                    free.len(),
                    100.0 * v.to_f64_lossy() / all.to_f64_lossy(),
                    one.map(|(k, v)| (
                        k,
                        (1000.0 * v.to_f64_lossy() / all.to_f64_lossy()).round() / 10.0
                    )),
                );
            }
        }
    }
}

/// The six wars with no player in them: when each ends.
fn when_the_wars_end(on: bool) {
    let d = load(on);
    let mut s = Session::new(d.new_world(), 1925, START, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "NZL".into() });
    s.sim.step();
    declare(s.sim.world_mut());
    let count = |w: &GameWorld, t: &str| {
        let me = ix(w, t);
        w.econ.regions.iter().filter(|r| r.market == me).count()
    };
    let before = s.world().clone();
    let mut open: Vec<usize> = (0..PAIRS.len()).collect();
    for day in 1..=(3 * 365) {
        s.sim.step();
        let w = s.world();
        open.retain(|&n| {
            let id = 900 + n as u32;
            let goes_on = w.war.conflicts.wars.iter().any(|x| x.id == id);
            if !goes_on {
                let (a, b) = PAIRS[n];
                println!(
                    "ZZ on={on} {a} x {b}: ends on day {day}; states {} -> {} and {} -> {}",
                    count(&before, a),
                    count(w, a),
                    count(&before, b),
                    count(w, b),
                );
            }
            goes_on
        });
    }
    for n in open {
        println!("ZZ on={on} {:?}: still at war after three years", PAIRS[n]);
    }
}

#[test]
#[ignore = "report: the wars between AIs still end; three years"]
fn the_wars_between_ais_still_end() {
    when_the_wars_end(true);
}

#[test]
#[ignore = "report: the same wars without the switch; three years"]
fn the_wars_between_ais_without_the_switch() {
    when_the_wars_end(false);
}
