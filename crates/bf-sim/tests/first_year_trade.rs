//! `first_year_trade` (`docs/trade.pt-BR.md`, "O primeiro ano"): until a year has closed,
//! diplomacy reads the trade of the weeks already run. Under the player's profile.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session, Switches};
use bf_sim::pressure::{Move, PressureRules, moves_of};
use bf_sim::relations::{Relations, measure};
use bf_sim::war::grievance;
use laplace_schelling::{Date, Fixed};

/// The day of the trade folder's first quarter, 9 January 1925, after one week of trade.
const QUARTER: Date = Date::new(1925, 1, 9);

fn root() -> PathBuf {
    // `BF_ROOT`: the long report runs from a copy of the binary, on another worktree's data.
    std::env::var_os("BF_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    )
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let play = GameData::profile(&root().join("data"), "play").unwrap();
        GameData::load_with(&root(), &play).unwrap()
    })
}

/// The world of the player's profile on the morning of the first quarter.
fn world() -> &'static GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD.get_or_init(|| {
        let d = data();
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
        s.sim.run_until(QUARTER);
        s.world().clone()
    })
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// The rules and the relations the quarter reads, with the switch on or off.
fn reads(w: &GameWorld, on: bool) -> (PressureRules, Relations) {
    let setup = data().rules().pressure.expect("the player's profile");
    assert!(setup.rules.first_year && setup.relations.first_year);
    let rules = PressureRules {
        first_year: on,
        ..setup.rules.clone()
    };
    let mut relations = setup.relations.clone();
    relations.first_year = on;
    let rel = measure(&relations, &setup.cat, w, setup.table.as_deref(), 1925);
    (rules, rel)
}

/// Who `a` puts a surcharge on this quarter.
fn pressed(w: &GameWorld, on: bool, a: u16) -> Vec<u16> {
    surcharges(w, &reads(w, on), a)
}

/// The same, with the rules and the relations already read: they are of the whole world.
fn surcharges(w: &GameWorld, (rules, rel): &(PressureRules, Relations), a: u16) -> Vec<u16> {
    moves_of(rules, w, rel, usize::from(a))
        .into_iter()
        .filter_map(|(m, _)| match m {
            Move::Tariff(_, b, Some(v)) if v > 0 => Some(b),
            _ => None,
        })
        .collect()
}

#[test]
fn shipped_off() {
    assert!(!Switches::shipped().first_year_trade);
}

#[test]
fn brazil_spares_its_great_supplier_in_january_1925() {
    let w = world();
    assert!(w.econ.trade.first_year());
    let (bra, gbr) = (ix(w, "BRA"), ix(w, "GBR"));
    assert!(pressed(w, false, bra).contains(&gbr), "off: as it was");
    assert!(!pressed(w, true, bra).contains(&gbr));
    // A week of trade against a week of output weighs in the hostility; against a year's it
    // hardly does.
    let trade = |on| reads(w, on).1.pair(bra, gbr).map_or(0, |p| p.terms.trade);
    let (off, on) = (trade(false), trade(true));
    println!("BRA-GBR trade term: {off} off, {on} on");
    assert!(on > 10 * off.max(1), "{off} off, {on} on");
}

/// The switch spares who sells much, not who is hostile: old enemies that trade little still pay.
#[test]
fn a_hostile_pair_still_pays() {
    let w = world();
    let (bol, pry) = (ix(w, "BOL"), ix(w, "PRY"));
    for on in [false, true] {
        assert!(pressed(w, on, bol).contains(&pry), "switch {on}");
    }
}

/// Before the first week nobody has bought anything: nothing is known, and nobody is pressed.
#[test]
fn no_trade_seen_presses_nobody() {
    let mut w = world().clone();
    w.econ.trade.year.fill(Fixed::ZERO);
    let read = reads(&w, true);
    for a in 0..w.countries.len() as u16 {
        assert!(surcharges(&w, &read, a).is_empty(), "{a}");
    }
}

/// Once a year has closed, the switch reads what was read before it.
#[test]
fn after_the_first_year_nothing_changes() {
    let mut w = world().clone();
    w.econ.trade.roll_year();
    let (off, on) = (reads(&w, false), reads(&w, true));
    assert_eq!(off.1.pairs, on.1.pairs);
    for a in 0..w.countries.len() {
        assert_eq!(
            moves_of(&off.0, &w, &off.1, a),
            moves_of(&on.0, &w, &on.1, a)
        );
    }
}

/// The neutral whose trade a blockade cuts holds it against the blockader from 1925 on.
#[test]
fn a_neutral_minds_a_blockade_in_the_first_year() {
    let mut w = world().clone();
    let (gbr, ger, usa) = (ix(&w, "GBR"), ix(&w, "GER"), ix(&w, "USA"));
    w.war.sea.blockades = vec![(gbr, ger)];
    w.war.sea.cut = vec![(usa.min(ger), usa.max(ger))];
    let rules = data().rules().grievance.expect("the player's profile");
    assert!(rules.first_year);
    let off = grievance::GrievanceRules {
        first_year: false,
        ..rules.clone()
    };
    assert_eq!(grievance::month(&off, &w).of(usa, gbr), 0);
    assert!(grievance::month(&rules, &w).of(usa, gbr) > 0);
}

/// The measure of the docs: hostility and surcharges by quarter in 1925, then the surcharges,
/// wars and alliances of ten years. `BF_ON=0` runs with the switch off; nobody plays.
#[test]
#[ignore = "report: ten years of the player's profile"]
fn ten_years() {
    let on = std::env::var("BF_ON").as_deref() != Ok("0");
    let d = data();
    let setup = d.rules().pressure.unwrap();
    let mut relations = setup.relations.clone();
    relations.first_year = on;
    let names: Vec<String> = GameData::profile(&root().join("data"), "play")
        .unwrap()
        .split(',')
        .filter(|n| on || n.trim() != "first_year_trade")
        .map(str::to_owned)
        .collect();
    let own = GameData::load_with(&root(), &names.join(",")).unwrap();
    assert_eq!(own.switches.first_year_trade, on);
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(own.new_world(), 1925, start, 2, Some(own.rules()));
    let tag = |w: &GameWorld, i: u16| {
        w.countries
            .iter()
            .nth(usize::from(i))
            .unwrap()
            .1
            .tag
            .clone()
    };
    let shot = |w: &GameWorld, date: Date| {
        let rel = measure(&relations, &setup.cat, w, setup.table.as_deref(), date.year);
        let over = |h: i32| rel.pairs.iter().filter(|p| p.hostility >= h).count();
        let mean = |f: &dyn Fn(&bf_sim::relations::Pair) -> i32| {
            rel.pairs.iter().map(|p| i64::from(f(p))).sum::<i64>() / rel.pairs.len().max(1) as i64
        };
        let charged: Vec<(u16, u16, i16)> = w
            .tariffs
            .countries
            .iter()
            .enumerate()
            .flat_map(|(a, t)| t.partners.iter().map(move |&(b, p)| (a as u16, b, p)))
            .filter(|x| x.2 > 0)
            .collect();
        println!(
            "ZZ {date} on={on} pairs {} hostility {} trade {} over150 {} over400 {} over600 {} \
             surcharges {} embargoes {} wars {} ended {}",
            rel.pairs.len(),
            mean(&|p| p.hostility),
            mean(&|p| p.terms.trade),
            over(150),
            over(400),
            over(600),
            charged.len(),
            w.tariffs.embargoes.len(),
            w.war.conflicts.wars.len(),
            w.records.wars.len(),
        );
        charged
    };
    for (m, day) in [(1, 10), (4, 10), (7, 10), (10, 10)] {
        let date = Date::new(1925, m, day);
        s.sim.run_until(date);
        let list: Vec<String> = shot(s.world(), date)
            .into_iter()
            .map(|(a, b, p)| format!("{}>{} {p}", tag(s.world(), a), tag(s.world(), b)))
            .collect();
        println!("ZZ {}", list.join(", "));
    }
    let years: i32 = std::env::var("BF_YEARS").map_or(10, |y| y.parse().unwrap());
    for y in 1926..=1925 + years {
        let date = Date::new(y, 1, 10);
        s.sim.run_until(date);
        shot(s.world(), date);
    }
    let w = s.world();
    let side = |v: &[u16]| v.iter().map(|&c| tag(w, c)).collect::<Vec<_>>().join("+");
    for x in &w.records.wars {
        let (a, b) = (side(&x.side_a), side(&x.side_b));
        println!("ZZ ended {a} x {b} {} to {}: {:?}", x.since, x.until, x.end);
    }
    for x in &w.war.conflicts.wars {
        println!("ZZ war {} x {}", side(&x.side_a), side(&x.side_b));
    }
    for a in &w.treaties.agreements {
        if a.kept
            .iter()
            .any(|c| matches!(c.kind, bf_sim::treaty::ClauseKind::Defence))
        {
            println!("ZZ alliance {:?} x {:?}", a.side_a, a.side_b);
        }
    }
}
