//! Laws that take time (switch `law_takes_time`, docs/politics.pt-BR.md, "Prazo e votação das
//! leis") on the real scenario of 1925. The order of things is tested, never a date of history.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::bills::{Bill, BillsSetup, Emergency, Reading, WHOLE};
use bf_sim::data::GameData;
use bf_sim::econ::confidence::MarketConfidence;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::governing::GoverningSetup;
use bf_sim::politics::Politics;
use bf_sim::polity::Enactor;
use bf_sim::save_format::{decode_world, encode_world};
use laplace_schelling::Date;
use laplace_schelling::hash::hash_of;

const SWITCHES: &str = "banking_law,who_governs,law_takes_time";
const START: Date = Date::new(1925, 1, 1);
const TODAY: Date = Date::new(1925, 1, 3);

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(SWITCHES))
}

fn politics() -> &'static Politics {
    data().politics.as_deref().unwrap()
}

fn setups() -> (&'static BillsSetup, &'static GoverningSetup) {
    static SETUPS: OnceLock<(BillsSetup, GoverningSetup)> = OnceLock::new();
    let (b, g) = SETUPS.get_or_init(|| {
        let r = data().rules();
        ((*r.bills.unwrap()).clone(), (*r.governing.unwrap()).clone())
    });
    (b, g)
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// `w` with `tag` played by someone.
fn played(mut w: GameWorld, tag: &str) -> GameWorld {
    w.player = Some(w.country_by_tag(tag).unwrap());
    w
}

/// `w` from `from` to the start of `to`, with `asked` on the first day.
fn run(d: &GameData, w: &GameWorld, from: Date, to: Date, asked: &[GameCommand]) -> GameWorld {
    let mut s = Session::new(w.clone(), 1925, from, 2, Some(d.rules()));
    for c in asked {
        s.submit(c.clone());
    }
    s.sim.run_until(to);
    s.world().clone()
}

/// The world of 3 January 1925, nobody playing.
fn seated() -> &'static GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD.get_or_init(|| run(data(), &data().new_world(), START, TODAY, &[]))
}

fn set(tag: &str, law: usize) -> GameCommand {
    GameCommand::SetLaw {
        tag: tag.into(),
        law: law as u16,
    }
}

fn read(w: &GameWorld, c: usize, law: usize) -> Option<Reading> {
    let (b, g) = setups();
    b.read(g, politics(), w, c, law, TODAY)
}

/// The laws `c` may ask for that wait for a term, each with its reading.
fn waiting(w: &GameWorld, c: usize) -> Vec<(usize, Reading)> {
    let p = politics();
    (0..p.laws.len())
        .filter(|&l| {
            let now = w.politics.law_in_force(c, p.laws[l].group.into());
            now.is_some_and(|x| usize::from(x) != l) && p.law_open(&w.research, c, l)
        })
        .filter_map(|l| Some((l, read(w, c, l)?)))
        .collect()
}

fn in_force(w: &GameWorld, c: usize, law: usize) -> bool {
    let g = usize::from(politics().laws[law].group);
    w.politics.law_in_force(c, g) == Some(law as u16)
}

/// The bill of `c` for `law`, a month from its vote.
fn nearly(w: &GameWorld, c: usize, law: usize) -> GameWorld {
    let mut w = w.clone();
    w.bills.bills = vec![Bill {
        country: c as u16,
        law: law as u16,
        since: START,
        done: WHOLE - 1,
        hopeless: 0,
    }];
    w
}

#[test]
fn without_a_player_nothing_changes() {
    let off = load("banking_law,who_governs");
    let end = Date::new(1926, 2, 2);
    let usa = index(seated(), "USA");
    let law = waiting(seated(), usa)[0].0;
    // A law the AI asks for goes in the same way.
    let a = run(&off, &off.new_world(), START, end, &[set("USA", law)]);
    let b = run(data(), &data().new_world(), START, end, &[set("USA", law)]);
    assert!(b.bills.is_empty());
    assert_eq!(hash_of(&a), hash_of(&b));
}

#[test]
fn the_law_asked_for_waits_for_its_term() {
    let w = played(seated().clone(), "USA");
    let c = index(&w, "USA");
    let (law, r) = (waiting(&w, c).into_iter())
        .filter(|(_, r)| r.passes())
        .max_by_key(|(_, r)| r.support)
        .expect("a law with a majority");
    assert!(r.votes);
    let next = run(data(), &w, TODAY, Date::new(1925, 1, 5), &[set("USA", law)]);
    assert!(!in_force(&next, c, law));
    let bill = next.bills.of(c).expect("a bill");
    assert_eq!((usize::from(bill.law), bill.done), (law, 0));
    // One at a time.
    let other = waiting(&w, c).into_iter().find(|(l, _)| *l != law).unwrap();
    let two = [set("USA", other.0)];
    let kept = run(
        data(),
        &next,
        Date::new(1925, 1, 5),
        Date::new(1925, 1, 7),
        &two,
    );
    assert_eq!(kept.bills.bills, next.bills.bills);

    let end = Date::new(1927, 1, 2);
    let done = run(data(), &next, Date::new(1925, 1, 5), end, &[]);
    assert!(in_force(&done, c, law) && done.bills.bills.is_empty());
    let record = (done.politics.changes.iter())
        .find(|x| usize::from(x.country) == c && usize::from(x.to) == law)
        .unwrap();
    assert_eq!((record.by, record.date.day), (Enactor::Command, 1));
    assert!(record.date >= Date::new(1925, 3, 1), "{:?}", record.date);
}

#[test]
fn a_law_without_a_majority_falls_and_its_subject_rests() {
    let w = played(seated().clone(), "USA");
    let c = index(&w, "USA");
    let (law, _) = (waiting(&w, c).into_iter())
        .min_by_key(|(_, r)| r.support + r.street)
        .filter(|(_, r)| !r.passes())
        .expect("a law without a majority");
    let fell = run(
        data(),
        &nearly(&w, c, law),
        TODAY,
        Date::new(1925, 2, 2),
        &[],
    );
    assert!(!in_force(&fell, c, law) && fell.bills.bills.is_empty());
    let rest = &fell.bills.rests[0];
    assert_eq!(rest.fell, Date::new(1925, 2, 1));
    assert_eq!(rest.until, Date::new(1927, 2, 1));
    // Asked for again, no bill opens; after the rest, it does.
    let ask = [set("USA", law)];
    let from = Date::new(1925, 2, 2);
    let again = run(data(), &fell, from, Date::new(1925, 2, 4), &ask);
    assert!(again.bills.bills.is_empty() && !in_force(&again, c, law));
    let mut later = fell.clone();
    later.bills.rests[0].until = from;
    let again = run(data(), &later, from, Date::new(1925, 2, 4), &ask);
    assert_eq!(usize::from(again.bills.of(c).unwrap().law), law);
}

#[test]
fn a_hopeless_law_falls_before_the_vote() {
    let mut w = played(seated().clone(), "USA");
    let c = index(&w, "USA");
    // Everybody but one group out of the count, and a law that group hates.
    let (g, law) = against(&w, c);
    alone(&mut w, c, g);
    let r = read(&w, c, law).unwrap();
    assert!(r.support < setups().0.file.hopeless.support, "{r:?}");
    let mut state = w.bills.clone();
    let (b, gov) = setups();
    b.propose(politics(), &mut state, c as u16, law as u16, TODAY);
    for month in 2..=4 {
        assert_eq!(state.bills.len(), 1, "{month}");
        let passed = b.month(gov, politics(), &w, Date::new(1925, month, 1), &mut state);
        assert!(passed.is_empty());
    }
    assert!(state.bills.is_empty() && state.rests.len() == 1);
}

/// All the clout and the government of `c` in the hands of group `g`.
fn alone(w: &mut GameWorld, c: usize, g: usize) {
    w.politics.clout[c].fill(0);
    w.politics.clout[c][g] = 1000;
    w.governing.countries[c].groups = vec![g as u16];
}

/// How group `g` alone would stand on `law` in `c`.
fn stand(w: &GameWorld, c: usize, g: usize, law: usize) -> i32 {
    let mut w = w.clone();
    alone(&mut w, c, g);
    read(&w, c, law).map_or(0, |r| r.support)
}

/// A group and a law it is wholly against.
fn against(w: &GameWorld, c: usize) -> (usize, usize) {
    let n = politics().interest_groups.len();
    (waiting(w, c).into_iter())
        .flat_map(|(l, _)| (0..n).map(move |g| (g, l)))
        .min_by_key(|&(g, l)| stand(w, c, g, l))
        .unwrap()
}

#[test]
fn a_united_government_ends_before_a_divided_one() {
    let w = seated();
    let c = index(w, "USA");
    let n = politics().interest_groups.len();
    let (law, yes, no) = (waiting(w, c).into_iter())
        .find_map(|(l, _)| {
            let yes = (0..n).find(|&g| stand(w, c, g, l) >= 200)?;
            let no = (0..n).find(|&g| stand(w, c, g, l) <= -200)?;
            Some((l, yes, no))
        })
        .expect("a law that divides");
    let of = |groups: &[usize]| {
        let mut w = w.clone();
        w.politics.clout[c].fill(0);
        for g in [yes, no] {
            w.politics.clout[c][g] = 500;
        }
        w.governing.countries[c].groups = groups.iter().map(|&g| g as u16).collect();
        read(&w, c, law).unwrap()
    };
    let (united, divided) = (of(&[yes]), of(&[yes, no]));
    assert_eq!(united.legitimacy, divided.legitimacy);
    assert!(united.term < divided.term, "{united:?} {divided:?}");
    assert_eq!(united.union, 500);
}

#[test]
fn a_dictatorship_is_fast_only_for_those_who_govern() {
    let w = seated();
    let p = politics();
    let g = p.group("franchise").unwrap();
    let none = p.law("no_free_elections").unwrap() as u16;
    let c = (0..w.politics.laws.len())
        .find(|&c| w.politics.law_in_force(c, g) == Some(none) && !waiting(w, c).is_empty())
        .unwrap();
    let all = waiting(w, c);
    assert!(all.iter().all(|(_, r)| !r.votes));
    let best = all.iter().max_by_key(|(_, r)| r.support).unwrap().1;
    let worst = all.iter().min_by_key(|(_, r)| r.support).unwrap().1;
    assert!(best.support > 0 && worst.support < 0, "{best:?} {worst:?}");
    assert!(best.months_left(0) <= 4, "{best:?}");
    assert!(worst.term > best.term && !worst.passes(), "{worst:?}");
    // Wholly against: over a year, if it does not fall first.
    let (hater, law) = against(w, c);
    let mut w = w.clone();
    alone(&mut w, c, hater);
    let r = read(&w, c, law).unwrap();
    assert!(
        r.months_left(0) > 12 || r.support < setups().0.file.hopeless.support,
        "{r:?}"
    );
}

#[test]
fn a_bank_run_hurries_the_law_about_it_and_no_other() {
    let w = played(seated().clone(), "USA");
    let c = index(&w, "USA");
    let p = politics();
    let n = p.interest_groups.len();
    let group = |k: &str| p.group(k).unwrap();
    let subject = [group("banking"), group("taxation")];
    let working = group("working_conditions");
    let of = |groups: &[usize], sign: i32| {
        (waiting(&w, c).into_iter())
            .filter(|(l, _)| groups.contains(&usize::from(p.laws[*l].group)))
            .flat_map(|(l, _)| (0..n).map(move |g| (l, g)))
            .find(|&(l, g)| stand(&w, c, g, l) * sign >= 200)
    };
    let mut calm = w.clone();
    calm.confidence.markets = vec![MarketConfidence::default(); w.countries.iter().count()];
    let mut run_on = calm.clone();
    run_on.confidence.markets[c].run = true;
    let both = |l: usize, g: usize| {
        [&calm, &run_on].map(|w| {
            let mut w = w.clone();
            alone(&mut w, c, g);
            (read(&w, c, l).unwrap(), w)
        })
    };
    let (law, g) = of(&subject, 1).expect("a law about it with a majority");
    let [(slow, _), (fast, mut hurried)] = both(law, g);
    assert_eq!(
        (slow.emergency, fast.emergency),
        (None, Some(Emergency::BankRun))
    );
    assert!(slow.months_left(0) > 1 && fast.months_left(0) == 1);
    // On the way, it is in force on the next first of the month.
    hurried.bills.bills = nearly(&hurried, c, law).bills.bills;
    hurried.bills.bills[0].done = 0;
    let after = run(data(), &hurried, TODAY, Date::new(1925, 2, 2), &[]);
    assert!(in_force(&after, c, law));
    // Labour, and a law about it without a majority, go at their own pace.
    let (law, g) = of(&[working], 1).expect("a labour law with a majority");
    let [(a, _), (b, _)] = both(law, g);
    assert_eq!(a, b);
    let (law, g) = of(&subject, -1).expect("a law about it without one");
    let [(a, _), (b, _)] = both(law, g);
    assert_eq!(a, b);
}

#[test]
fn the_form_of_government_is_immediate_and_a_bill_taken_back_rests_nothing() {
    let w = played(seated().clone(), "USA");
    let c = index(&w, "USA");
    let form = politics().law("one_party_state").unwrap();
    let day = Date::new(1925, 1, 5);
    let after = run(data(), &w, TODAY, day, &[set("USA", form)]);
    assert!(in_force(&after, c, form) && after.bills.bills.is_empty());

    let law = waiting(&w, c)[0].0;
    let open = run(data(), &w, TODAY, day, &[set("USA", law)]);
    assert!(open.bills.of(c).is_some());
    let back = GameCommand::WithdrawBill { tag: "USA".into() };
    let after = run(data(), &open, day, Date::new(1925, 1, 7), &[back]);
    assert!(after.bills.bills.is_empty() && after.bills.rests.is_empty());
}

#[test]
fn a_save_keeps_the_bill() {
    let mut w = played(seated().clone(), "USA");
    let c = index(&w, "USA");
    // Movements large enough to be seen in the street, which the first year does not have.
    for m in &mut w.politics.movements[c] {
        m.support = 500;
    }
    let law = waiting(&w, c)[0].0;
    let ask = [set("USA", law)];
    let w = run(data(), &w, TODAY, Date::new(1925, 2, 2), &ask);
    assert!(w.bills.of(c).is_some_and(|b| b.done > 0), "{:?}", w.bills);
    assert!(!w.bills.street.is_empty());
    let back = decode_world(&encode_world(&w, None).unwrap()).unwrap();
    // Not the whole world: what the population recounts each month is not kept in a save.
    assert_eq!(back.bills, w.bills);
    assert_eq!(back.politics, w.politics);
}
