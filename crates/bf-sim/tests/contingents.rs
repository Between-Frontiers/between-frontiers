//! The player's contingents (switch `contingents`, docs/war.pt-BR.md, "Contingentes e teatros") on
//! the real scenario.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::save_format::{decode_world, encode_world};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::contingents::{
    Contingent, CountryContingents, Stand, Stock, disband, forces, stocks,
};
use bf_sim::war::fronts::Place;
use bf_sim::war::moves::{Destination, Net};
use bf_sim::war::state::CountryWar;
use laplace_schelling::{Date, Fixed};

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.enable_crisis();
    d.switches.war = true;
    d.switches.fronts = true;
    d.switches.contingents = on;
    if let Some(c) = d.war.as_mut().and_then(|w| w.conduct.as_mut()) {
        c.support.overrun = 2000;
        c.support.capital_overrun = 2000;
        c.support.collapse = 0;
        c.support.peace = 0;
    }
    d
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn start(d: &GameData, player: Option<&str>) -> Session {
    let from = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, from, 2, Some(d.rules()));
    if let Some(tag) = player {
        s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    }
    s
}

fn mine<'a>(w: &'a GameWorld, tag: &str) -> &'a CountryContingents {
    w.contingents.of(index(w, tag)).expect("the player's layer")
}

/// The parts are the formations, stock by stock, and no number is there twice.
fn whole(d: &GameData, w: &GameWorld, tag: &str) {
    let mil = &d.war.as_ref().unwrap().military;
    let cc = mine(w, tag);
    let have = stocks(mil, &w.war.countries[index(w, tag) as usize]);
    assert_eq!(cc.held(), have, "{tag} on {:?}", w.countries.len());
    let mut ids: Vec<u32> = cc.list.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), cc.list.len());
}

/// France: its army in peace over Europe and the colonies, through the orders, a January and a
/// save.
#[test]
fn the_army_in_peace() {
    let d = data(true);
    let mut s = start(&d, Some("FRA"));
    s.sim.run_until(Date::new(1925, 1, 13));
    whole(&d, s.world(), "FRA");
    let theatres = d.theatres.clone().unwrap();
    let key = |t: u8| theatres.list[t as usize].0.as_str();
    let cc = mine(s.world(), "FRA");
    assert!(cc.estimated && cc.list.iter().all(|c| c.stand == Stand::Theatre));
    let at = |colonial: bool| {
        let mut v: Vec<&str> = cc
            .list
            .iter()
            .filter(|c| c.colonial() == colonial)
            .map(|c| key(c.theatre))
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    assert_eq!(at(false), ["europe"]);
    assert!(
        at(true).contains(&"north_africa") && !at(true).contains(&"europe"),
        "{:?}",
        at(true)
    );

    let europe: Vec<u32> = cc
        .list
        .iter()
        .filter(|c| !c.colonial())
        .map(|c| c.id)
        .collect();
    let n = cc.list.len();
    let tag = || "FRA".to_string();
    s.submit(GameCommand::RegroupContingents {
        tag: tag(),
        contingents: europe[..6].to_vec(),
        parts: 4,
    });
    s.submit(GameCommand::NameContingent {
        tag: tag(),
        contingent: europe[7],
        name: Some("  Rhin ".into()),
    });
    s.submit(GameCommand::SplitContingents {
        tag: tag(),
        contingents: vec![europe[7]],
        parts: 3,
    });
    s.submit(GameCommand::MergeContingents {
        tag: tag(),
        contingents: vec![europe[8], europe[9]],
        into: europe[8],
    });
    s.sim.run_until(Date::new(1925, 1, 14));
    whole(&d, s.world(), "FRA");
    let cc = mine(s.world(), "FRA");
    assert_eq!(cc.list.len(), n - 2 + 2 - 1);
    assert_eq!(cc.get(europe[7]).unwrap().name.as_deref(), Some("Rhin"));
    let tired =
        |cc: &CountryContingents| cc.list.iter().filter(|c| c.cohesion < Fixed::ONE).count();
    assert!(tired(cc) > 0);

    let men = |w: &GameWorld| -> Fixed { mine(w, "FRA").held().values().copied().sum() };
    let before = men(s.world());
    let gone = mine(s.world(), "FRA").get(europe[10]).unwrap().elements();
    s.submit(GameCommand::DisbandContingents {
        tag: tag(),
        contingents: vec![europe[10]],
    });
    s.sim.run_until(Date::new(1925, 1, 15));
    whole(&d, s.world(), "FRA");
    assert_eq!(men(s.world()), before - gone);

    let bytes = encode_world(s.world(), None).unwrap();
    assert_eq!(
        decode_world(&bytes).unwrap().contingents,
        s.world().contingents
    );

    for (y, m, day) in [(1925, 4, 1), (1926, 1, 20), (1927, 2, 1)] {
        s.sim.run_until(Date::new(y, m, day));
        whole(&d, s.world(), "FRA");
    }
    assert_eq!(tired(mine(s.world(), "FRA")), 0);
}

/// The Soviet Union, played, demands the union of Poland and declares the war: the first of April.
fn attack_poland(s: &mut Session) {
    declare(s, "SOV", "POL");
}

/// `me`, played, demands the union of `target` and declares the war: the first of April.
fn declare(s: &mut Session, me: &str, target: &str) {
    let tag = || me.to_string();
    s.sim.run_until(Date::new(1925, 3, 2));
    s.submit(GameCommand::Demand {
        tag: tag(),
        target: target.into(),
        demand: Proposal {
            side_a: vec![tag()],
            side_b: vec![target.into()],
            clauses: vec![Clause {
                kind: ClauseKind::Union,
                giver: Side::Junior,
                receiver: Side::Senior,
                until: None,
                note: None,
            }],
            term_years: None,
            notice_years: 0,
        },
        weeks: None,
    });
    s.sim.run_until(Date::new(1925, 3, 20));
    let crisis = s.world().war.conflicts.crises[0].id;
    s.submit(GameCommand::Declare {
        tag: tag(),
        crisis,
        war: true,
    });
    s.sim.run_until(Date::new(1925, 4, 1));
}

/// The Soviet Union declares on Poland: the front takes the European contingents and leaves the
/// Asian ones, refuses to mix those on it, and its losses come off them and the formations alike.
#[test]
fn the_army_at_war() {
    let d = data(true);
    let mut s = start(&d, Some("SOV"));
    let tag = || "SOV".to_string();
    attack_poland(&mut s);
    whole(&d, s.world(), "SOV");
    let me = index(s.world(), "SOV");
    let cf = s.world().war.fronts.of(me).expect("fronts").clone();
    assert!(cf.divisions.is_empty());
    let cc = mine(s.world(), "SOV").clone();
    let on = |c: &&bf_sim::war::contingents::Contingent| matches!(c.stand, Stand::Front(_));
    let fighting: Vec<u32> = cc.list.iter().filter(on).map(|c| c.id).collect();
    assert!(!fighting.is_empty());
    let asia: Vec<u32> = cc
        .list
        .iter()
        .filter(|c| c.stand == Stand::Theatre)
        .map(|c| c.id)
        .collect();
    assert!(!asia.is_empty(), "the men beyond the Urals stay there");

    // One from Asia to the front takes weeks, known at the click; those on it do not mix.
    let front = cf.fronts[0].id;
    s.submit(GameCommand::SendDivisions {
        tag: tag(),
        divisions: vec![asia[0]],
        to: Place::Front(front),
    });
    s.submit(GameCommand::MergeContingents {
        tag: tag(),
        contingents: fighting[..2].to_vec(),
        into: fighting[0],
    });
    s.sim.run_until(Date::new(1925, 4, 2));
    let cc = mine(s.world(), "SOV");
    let sent = cc.get(asia[0]).unwrap();
    assert_eq!(sent.stand, Stand::Front(front));
    assert!(sent.transit > 1 && sent.transit < 20, "{}", sent.transit);
    assert!(!cc.estimated && cc.get(fighting[1]).is_some());

    s.sim.run_until(Date::new(1925, 7, 1));
    whole(&d, s.world(), "SOV");
    let cc = mine(s.world(), "SOV");
    assert_eq!(cc.get(asia[0]).map(|c| c.transit), Some(0));
    s.submit(GameCommand::DeleteFront { tag: tag(), front });
    s.sim.run_until(Date::new(1925, 7, 2));
    let cc = mine(s.world(), "SOV");
    assert!(cc.list.iter().all(|c| c.stand != Stand::Front(front)));

    // The country left goes back to the AI's rule, its men in the formations; the new one gets
    // contingents of its own.
    let men = |s: &Session| {
        let mil = &d.war.as_ref().unwrap().military;
        let w = s.world();
        stocks(mil, &w.war.countries[me as usize])
    };
    let before = men(&s);
    s.submit(GameCommand::SwitchCountry { tag: "FRA".into() });
    s.sim.run_until(Date::new(1925, 7, 3));
    assert_eq!(men(&s), before);
    // The layer follows in the forces' next week.
    s.sim.run_until(Date::new(1925, 7, 14));
    assert!(s.world().contingents.of(me).is_none());
    whole(&d, s.world(), "FRA");
}

/// Every week of an attack, the men on a front have a line there: no front stands without a state
/// on it, and nobody is left on one that is gone. Czechoslovakia against Hungary, a front that
/// moves (`war_support::hungary_overrun_asks_for_peace`); that against Poland stands still.
#[test]
fn no_front_holds_men_without_a_line() {
    let d = data(true);
    let mut s = start(&d, Some("CZE"));
    declare(&mut s, "CZE", "HUN");
    s.submit(GameCommand::SetPosture {
        tag: "CZE".into(),
        enemy: "HUN".into(),
        attack: true,
    });
    let me = index(s.world(), "CZE");
    let mut taken = 0;
    for week in 0..40 {
        week_on(&mut s);
        let w = s.world();
        let Some(cf) = w.war.fronts.of(me) else { break };
        let held = bf_sim::war::fronts::held(w, &w.war.fighting, me);
        taken = taken.max(w.war.fighting.control.iter().filter(|c| c.1 == me).count());
        for f in &cf.fronts {
            assert!(!f.states.is_empty(), "week {week}: {f:?}");
        }
        for c in &mine(w, "CZE").list {
            if let Stand::Front(id) = c.stand {
                assert!(cf.front(id).is_some(), "week {week}: {c:?}");
            }
        }
        // The line of the week's start: a state on it is covered while the country holds it.
        assert!(
            cf.uncovered.iter().all(|(s, _)| !held.contains(s)),
            "week {week}: {:?} of {:?}",
            cf.uncovered,
            cf.fronts
        );
    }
    println!("states taken: {taken}");
    assert!(taken > 0, "the front moved");
}

/// The war over, every contingent is of the theatre it stands in again, and none is lost.
#[test]
fn the_army_after_the_war() {
    let mut s = start(&data(true), Some("SOV"));
    attack_poland(&mut s);
    let me = index(s.world(), "SOV");
    let on = |w: &GameWorld| {
        let front = |s: Stand| matches!(s, Stand::Front(_));
        mine(w, "SOV")
            .list
            .iter()
            .filter(|c| front(c.stand))
            .count()
    };
    assert!(on(s.world()) > 0);
    // The same war under rules by which Poland falls at the first steps into it.
    let mut d = data(true);
    if let Some(c) = d.war.as_mut().and_then(|w| w.conduct.as_mut()) {
        c.support.overrun = 1;
    }
    let world = decode_world(&encode_world(s.world(), None).unwrap()).unwrap();
    let mut s = Session::new(world, 1925, Date::new(1925, 4, 1), 2, Some(d.rules()));
    let mut weeks = 0;
    while s.world().war.fronts.of(me).is_some() {
        weeks += 1;
        assert!(weeks < 26, "the war goes on");
        for _ in 0..7 {
            s.sim.step();
        }
    }
    whole(&d, s.world(), "SOV");
    let cc = mine(s.world(), "SOV");
    let home = |c: &bf_sim::war::contingents::Contingent| c.stand == Stand::Theatre;
    assert!(cc.list.iter().all(|c| home(c) && c.transit == 0));
}

/// Nobody plays: the switch changes nothing at all.
#[test]
fn without_a_player_the_switch_changes_nothing() {
    let run = |on| {
        let mut s = start(&data(on), None);
        s.sim.run_until(Date::new(1925, 6, 1));
        assert!(s.world().contingents.is_empty());
        s.state_hash()
    };
    assert_eq!(run(true), run(false));
}

/// An army of one stock of `elements`, with the equipment of a French formation in proportion.
fn one_stock(d: &GameData, elements: Fixed) -> CountryWar {
    let mil = &d.war.as_ref().unwrap().military;
    let w = d.new_world();
    let mut cw = w.war.countries[index(&w, "FRA") as usize].clone();
    cw.formations.retain(|f| {
        mil.types[f.unit as usize].domain == bf_sim::war::catalogue::Domain::Land && !f.colonial
    });
    cw.formations.truncate(1);
    let f = &mut cw.formations[0];
    for (_, q) in &mut f.equipment {
        *q = q.mul_div(elements, f.elements);
    }
    f.elements = elements;
    f.training = Fixed::from_ratio(800, 1000);
    cw
}

fn on_front(id: u32, front: u32, stock: Stock, n: Fixed) -> Contingent {
    Contingent {
        id,
        name: None,
        parts: vec![(stock, n)],
        full: n,
        theatre: 0,
        stand: Stand::Front(front),
        transit: 0,
        from: None,
        cohesion: Fixed::ONE,
        march: None,
        pinned: false,
    }
}

/// A few elements of a large army are on their front as they are: a share in thousandths made 15
/// of 6,000 into 18, 5 of 20,000 into none and 33 of 20,000 into 40.
#[test]
fn a_small_part_of_a_large_army() {
    let d = data(true);
    let mil = &d.war.as_ref().unwrap().military;
    let one = Fixed::from_raw(1);
    for (n, all) in [(15, 6_000), (5, 20_000), (33, 20_000)] {
        let (n, all) = (Fixed::from_int(n), Fixed::from_int(all));
        let cw = one_stock(&d, all);
        let f = &cw.formations[0];
        let mut cc = CountryContingents::new(0);
        cc.list = vec![on_front(0, 1, Stock::of(f), n)];
        let got = &forces(mil, &cw, &cc)[&1];
        let men = mil.spec(f.unit, f.generation as usize).men as i64;
        assert_eq!(got.men as i64, (n * men).to_int_round(), "{n:?} of {all:?}");
        let fire = mil.land_fire(&f.equipment).mul_div(n, all);
        assert!(fire.is_positive() && (got.fire - fire).abs() <= one);
        assert!((got.training.unwrap() - f.training).abs() <= one);
    }
}

/// Uneven parts of an uneven army over seven fronts: together they are the army, to the man.
#[test]
fn the_fronts_hold_no_more_than_the_army() {
    let d = data(true);
    let mil = &d.war.as_ref().unwrap().military;
    let all = Fixed::from_raw(6_000_007);
    let cw = one_stock(&d, all);
    let f = &cw.formations[0];
    let mut cc = CountryContingents::new(0);
    let each = all.raw() / 600;
    for i in 0..600u32 {
        let extra = i64::from(i64::from(i) < all.raw() % 600);
        let n = Fixed::from_raw(each + extra);
        cc.list.push(on_front(i, i % 7, Stock::of(f), n));
    }
    let men = bf_sim::war::state::men(mil, f);
    let fire = mil.land_fire(&f.equipment);
    let sum = |cc: &CountryContingents| {
        let on = forces(mil, &cw, cc);
        let men: i64 = on.values().map(|x| x.men as i64).sum();
        (men, on.values().map(|x| x.fire).sum::<Fixed>())
    };
    assert_eq!(sum(&cc), (men, fire));
    // Contingents that hold more than the formations: the army, and no more.
    cc.list
        .push(on_front(600, 3, Stock::of(f), Fixed::from_int(50)));
    assert_eq!(sum(&cc), (men, fire));
}

/// An emptied formation at the head of the stock does not keep the next ones from going.
#[test]
fn disbanding_goes_past_an_empty_formation() {
    let d = data(true);
    let mut cw = one_stock(&d, Fixed::from_int(40));
    let mut empty = cw.formations[0].clone();
    empty.elements = Fixed::ZERO;
    cw.formations.insert(0, empty);
    let stock = Stock::of(&cw.formations[1]);
    let mut cc = CountryContingents::new(0);
    cc.list = vec![on_front(0, 1, stock, Fixed::from_int(15))];
    disband(&mut cw, &mut cc, &[0]);
    assert!(cc.list.is_empty());
    assert_eq!(cw.formations[1].elements, Fixed::from_int(25));
}

/// France sends two contingents from Europe to Southeast Asia: they go by sea, the weeks told
/// before the order are the weeks it takes, and the soldiers count there once they arrive.
#[test]
fn a_journey_by_sea_takes_the_weeks_told() {
    let mut d = data(true);
    d.switches.contingent_moves = true;
    let mut s = start(&d, Some("FRA"));
    s.sim.run_until(Date::new(1925, 2, 3));
    let me = index(s.world(), "FRA");
    let theatres = d.theatres.clone().unwrap();
    let (home, far) = (theatre(&d, "FRA-"), theatre(&d, "VNM-"));
    let cc = mine(s.world(), "FRA");
    let here = |c: &&Contingent| c.theatre == home && !c.colonial();
    let ids: Vec<u32> = cc.list.iter().filter(here).map(|c| c.id).take(2).collect();
    let to = Destination::Theatre(far);

    let rules = d.rules();
    let fight = rules.fight.clone().unwrap();
    let setup = fight.moves.clone().unwrap();
    let capital = fight.capitals.get("FRA").copied();
    let net = |s: &Session| {
        let date = s.sim.clock().date.to_string();
        Net::of(&setup, &theatres, s.world(), me, capital, &date)
    };
    let told = net(&s).plan(None, cc, &ids, to).unwrap();
    assert_eq!(told.len(), 2);
    assert!(told.iter().all(|f| f.by_sea), "{told:?}");
    assert!(told[0].weeks >= 4 && told[1].weeks < 30, "{told:?}");
    s.submit(GameCommand::MoveContingents {
        tag: "FRA".into(),
        contingents: ids.clone(),
        to,
    });
    for week in 0..told[1].weeks {
        // The forces' week is Monday's: from Tuesday the 3rd, the next is within seven days.
        for _ in 0..7 {
            s.sim.step();
        }
        whole(&d, s.world(), "FRA");
        for f in &told {
            let c = mine(s.world(), "FRA").get(f.id).unwrap();
            let there = week + 1 >= f.weeks;
            assert_eq!(c.theatre == far, there, "week {week} of {f:?}: {c:?}");
            assert_eq!(c.transit, f.weeks.saturating_sub(week + 1));
        }
    }
    let bytes = encode_world(s.world(), None).unwrap();
    let back = decode_world(&bytes).unwrap();
    assert_eq!(back.contingents, s.world().contingents);
}

/// The theatre of the first state whose key starts with `prefix`.
fn theatre(d: &GameData, prefix: &str) -> u8 {
    let s = d.map.states.iter().find(|s| s.key.starts_with(prefix));
    let t = d.theatres.as_ref().unwrap();
    t.of(s.unwrap_or_else(|| panic!("{prefix}")).id).unwrap()
}

/// The war against Poland with the journeys: the front fills, who is sent there arrives, and an
/// order nobody could carry out leaves everyone where they are.
#[test]
fn the_journeys_at_war() {
    let mut d = data(true);
    d.switches.contingent_moves = true;
    let mut s = start(&d, Some("SOV"));
    attack_poland(&mut s);
    let me = index(s.world(), "SOV");
    let front = s.world().war.fronts.of(me).unwrap().fronts[0].id;
    let asia = mine(s.world(), "SOV").list.iter();
    let asia = asia.filter(|c| c.stand == Stand::Theatre).map(|c| c.id);
    let asia: Vec<u32> = asia.collect();
    s.submit(GameCommand::SendDivisions {
        tag: "SOV".into(),
        divisions: vec![asia[0]],
        to: Place::Front(front),
    });
    // No Soviet land there, nor a friend's.
    s.submit(GameCommand::MoveContingents {
        tag: "SOV".into(),
        contingents: vec![asia[1]],
        to: Destination::Theatre(theatre(&d, "BRA-")),
    });
    s.sim.run_until(Date::new(1925, 4, 8));
    let cc = mine(s.world(), "SOV");
    let sent = cc.get(asia[0]).unwrap();
    assert_eq!(sent.stand, Stand::Front(front));
    assert!(sent.march.is_some_and(|m| !m.by_sea && m.under_way));
    assert!((1..20).contains(&sent.transit), "{}", sent.transit);
    let stays = cc.get(asia[1]).unwrap();
    assert_eq!((stays.stand, stays.transit), (Stand::Theatre, 0));
    s.sim.run_until(Date::new(1925, 7, 1));
    whole(&d, s.world(), "SOV");
    let cc = mine(s.world(), "SOV");
    assert_eq!(
        cc.get(asia[0]).map(|c| (c.transit, c.march)),
        Some((0, None))
    );
}

/// An order taken back before the week turns undoes itself: the contingent never leaves the line.
#[test]
fn an_order_taken_back_leaves_it_in_line() {
    let d = data(true);
    let cw = one_stock(&d, Fixed::from_int(100));
    let stock = Stock::of(&cw.formations[0]);
    let mut cc = CountryContingents::new(0);
    cc.list = vec![on_front(0, 1, stock, Fixed::from_int(10))];
    let before = cc.list.clone();
    cc.order(&[0], Place::Reserve, &[]);
    assert_eq!(cc.list[0].stand, Stand::Reserve);
    assert_ne!(cc.list[0].transit, 0);
    // By way of another front, and back.
    cc.order(&[0], Place::Front(2), &[]);
    cc.order(&[0], Place::Front(1), &[]);
    assert_eq!(cc.list, before);
}

/// A goal in Indochina: the men come from the capital's theatre and nobody leaves again for a
/// year; one pinned stays, and with the goal taken down to nothing those from Europe come back.
#[test]
fn a_theatre_reaches_its_goal_and_keeps_it() {
    let mut d = data(true);
    d.switches.contingent_moves = true;
    d.switches.theatre_goals = true;
    let mut s = start(&d, Some("FRA"));
    s.sim.run_until(Date::new(1925, 2, 3));
    let (home, far) = (theatre(&d, "FRA-"), theatre(&d, "VNM-"));
    let men = |c: &CountryContingents, t: u8| -> Fixed {
        let at = c.list.iter().filter(|c| c.theatre == t);
        at.map(|c| c.elements()).sum()
    };
    let before = men(mine(s.world(), "FRA"), far);
    let home_sizes: Vec<Fixed> = {
        let at = |c: &&Contingent| c.theatre == home;
        let l = mine(s.world(), "FRA").list.iter().filter(at);
        l.map(|c| c.elements()).collect()
    };
    eprintln!("{before} there; at home {home_sizes:?}");
    // 40 thousand more, which is no whole number of contingents of 15.
    let goal = before.to_int_floor() as u32 * 1000 + 40_000;
    let pinned = {
        let at = |c: &&Contingent| c.theatre == home && !c.colonial();
        mine(s.world(), "FRA").list.iter().find(at).unwrap().id
    };
    s.submit(GameCommand::PinContingents {
        tag: "FRA".into(),
        contingents: vec![pinned],
        on: true,
    });
    s.submit(GameCommand::SetTheatreGoal {
        tag: "FRA".into(),
        theatre: far,
        men: Some(goal),
    });
    let mut weeks = 0;
    loop {
        week_on(&mut s);
        weeks += 1;
        let g = mine(s.world(), "FRA").goals()[0];
        if g.there >= g.want - Fixed::ONE {
            break;
        }
        assert!(weeks < 40, "{g:?}");
    }
    whole(&d, s.world(), "FRA");
    let there: Vec<u32> = {
        let at = |c: &&Contingent| c.theatre == far && !c.colonial();
        let l = mine(s.world(), "FRA").list.iter().filter(at);
        l.map(|c| c.id).collect()
    };
    assert!(!there.is_empty());
    for week in 0..52 {
        week_on(&mut s);
        let cc = mine(s.world(), "FRA");
        let away = |c: &&Contingent| c.theatre == far && c.march.is_some();
        assert_eq!(cc.list.iter().filter(away).count(), 0, "week {week}");
        let g = cc.goals()[0];
        let short = g.want - g.there - g.coming;
        assert!(short < Fixed::from_int(16), "week {week}: {g:?}");
        assert!(short > Fixed::from_int(-16), "week {week}: {g:?}");
    }
    let cc = mine(s.world(), "FRA");
    assert!(cc.get(pinned).is_some_and(|c| c.theatre == home));
    let bytes = encode_world(s.world(), None).unwrap();
    assert_eq!(
        decode_world(&bytes).unwrap().contingents,
        s.world().contingents
    );
    s.submit(GameCommand::SetTheatreGoal {
        tag: "FRA".into(),
        theatre: far,
        men: Some(0),
    });
    for _ in 0..40 {
        week_on(&mut s);
    }
    let cc = mine(s.world(), "FRA");
    let left = |c: &&Contingent| c.theatre == far && !c.colonial();
    assert_eq!(cc.list.iter().filter(left).count(), 0);
    assert!(men(cc, far).is_positive(), "the colonial troops stay");
    whole(&d, s.world(), "FRA");
}

fn week_on(s: &mut Session) {
    for _ in 0..7 {
        s.sim.step();
    }
}
