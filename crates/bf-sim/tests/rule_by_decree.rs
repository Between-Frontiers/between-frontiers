//! Ruling by decree (switch `rule_by_decree`, docs/politics.pt-BR.md, "Decreto") on the real
//! scenario of 1925. The order of things is tested, never a date of history.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::bills::{Bill, Emergency};
use bf_sim::data::GameData;
use bf_sim::decrees::{Decree, DecreesSetup, Shut, Terms};
use bf_sim::game::{GameCommand, GameWorld, Rules, Session};
use bf_sim::politics::Politics;
use bf_sim::polity::{Enactor, stances};
use bf_sim::save_format::{decode_world, encode_world};
use bf_sim::slump::OpenSlump;
use laplace_schelling::Date;
use laplace_schelling::hash::hash_of;

const SWITCHES: &str = "banking_law,who_governs,law_takes_time,rule_by_decree";
const START: Date = Date::new(1925, 1, 1);
const TODAY: Date = Date::new(1925, 1, 3);
const LATER: Date = Date::new(1925, 1, 5);

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(SWITCHES))
}

fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| data().rules())
}

fn setup() -> &'static DecreesSetup {
    rules().decrees.as_deref().unwrap()
}

fn politics() -> &'static Politics {
    data().politics.as_deref().unwrap()
}

/// `w` from `from` to the start of `to`, with `asked` on the first day.
fn run(d: &GameData, w: &GameWorld, from: Date, to: Date, asked: &[GameCommand]) -> GameWorld {
    let mut s = Session::new(w.clone(), 1925, from, 7, Some(d.rules()));
    for a in asked {
        s.submit(a.clone());
    }
    s.sim.run_until(to);
    s.world().clone()
}

/// The world of 3 January 1925 with the United States played, and their index.
fn usa() -> (GameWorld, usize) {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    let w = WORLD.get_or_init(|| run(data(), &data().new_world(), START, TODAY, &[]));
    let mut w = w.clone();
    w.player = Some(w.country_by_tag("USA").unwrap());
    let c = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "USA")
        .unwrap();
    (w, c)
}

fn law(key: &str) -> usize {
    politics().law(key).unwrap()
}

fn group(key: &str) -> usize {
    politics().group(key).unwrap()
}

fn read(w: &GameWorld, c: usize, law: usize) -> Option<Result<Terms, Shut>> {
    let (b, g) = (rules().bills.as_deref(), rules().governing.as_deref());
    setup().read(b.unwrap(), g.unwrap(), politics(), w, c, law, TODAY)
}

/// The laws of `subject` that `c` does not hold and could enter.
fn others(w: &GameWorld, c: usize, subject: usize) -> Vec<usize> {
    (0..politics().laws.len())
        .filter(|&l| usize::from(politics().laws[l].group) == subject && read(w, c, l).is_some())
        .collect()
}

fn in_force(w: &GameWorld, c: usize, law: usize) -> bool {
    let g = usize::from(politics().laws[law].group);
    w.politics.law_in_force(c, g) == Some(law as u16)
}

/// `w` under the law of emergency powers.
fn powers(mut w: GameWorld, c: usize) -> GameWorld {
    w.politics.laws[c][group("policing")] = Some(law("emergency_powers") as u16);
    w
}

fn decree(law: usize) -> GameCommand {
    GameCommand::DecreeLaw {
        tag: "USA".into(),
        law: law as u16,
    }
}

/// A law about trade or taxes and two groups, one that gains with it and one that loses.
fn divisive(w: &GameWorld, c: usize) -> (usize, usize, usize) {
    let subjects = ["taxation", "working_conditions", "trade"].map(group);
    (subjects.into_iter())
        .flat_map(|g| others(w, c, g))
        .find_map(|l| {
            let s = stances(politics(), &w.politics, c, l);
            let yes = s.iter().position(|x| x.total > 0)?;
            let no = s.iter().position(|x| x.total < 0)?;
            Some((l, yes, no))
        })
        .expect("a law that divides")
}

/// `w` with the government of `c` in `ruler` and the clout as given.
fn split(w: &GameWorld, c: usize, ruler: usize, clout: &[(usize, u16)]) -> GameWorld {
    let mut w = w.clone();
    w.politics.clout[c].fill(0);
    for &(g, v) in clout {
        w.politics.clout[c][g] = v;
    }
    w.governing.countries[c].groups = vec![ruler as u16];
    w
}

/// `w` with `law` decreed on 3 January, and what it cost.
fn standing(w: &GameWorld, c: usize, law: usize) -> (GameWorld, Decree) {
    let after = run(data(), w, TODAY, LATER, &[decree(law)]);
    let d = after.decrees.of(c).expect("a decree").clone();
    assert!(in_force(&after, c, law));
    (after, d)
}

#[test]
fn without_a_player_nothing_changes() {
    let off = load("banking_law,who_governs,law_takes_time");
    let end = Date::new(1926, 2, 2);
    let (w, c) = usa();
    let law = others(&powers(w, c), c, group("taxation"))[0];
    let a = run(&off, &off.new_world(), START, end, &[decree(law)]);
    let b = run(data(), &data().new_world(), START, end, &[decree(law)]);
    assert!(a.decrees.is_empty() && b.decrees.is_empty());
    assert_eq!(hash_of(&a), hash_of(&b));
}

#[test]
fn only_an_emergency_or_the_emergency_powers_open_a_decree() {
    let (mut w, c) = usa();
    w.politics.laws[c][group("policing")] = Some(
        (0..politics().laws.len())
            .find(|&l| {
                usize::from(politics().laws[l].group) == group("policing")
                    && l != law("emergency_powers")
            })
            .unwrap() as u16,
    );
    let shut = Some(Err(Shut::NoGrounds));
    let subjects = ["taxation", "banking", "working_conditions"].map(group);
    let of = |g: usize| others(&w, c, g)[0];
    let laws = subjects.map(of);
    assert_eq!(laws.map(|l| read(&w, c, l)), [shut; 3]);
    let refused = run(data(), &w, TODAY, LATER, &[decree(laws[0])]);
    assert!(refused.decrees.is_empty() && !in_force(&refused, c, laws[0]));

    // An economic crisis opens banking and taxation, not labour.
    let mut slump = w.clone();
    let n = slump.countries.iter().count();
    slump.slump.countries.resize_with(n, Default::default);
    slump.slump.countries[c].open = Some(OpenSlump {
        since: START,
        opened_by: [true; 3],
        jobless: Default::default(),
        calm: 0,
    });
    let opened = laws.map(|l| read(&slump, c, l).unwrap().map(|t| t.emergency));
    let by = Ok(Some(Emergency::Slump));
    assert_eq!(opened, [by, by, Err(Shut::NoGrounds)]);
    let opened = laws.map(|l| {
        read(&powers(w.clone(), c), c, l)
            .unwrap()
            .map(|t| t.emergency)
    });
    assert_eq!(opened, [Ok(None); 3]);
    // Never the form of government.
    assert_eq!(read(&powers(w, c), c, law("one_party_state")), None);
}

#[test]
fn a_decree_is_in_force_the_next_day_and_costs_by_who_is_against() {
    let (w, c) = usa();
    let w = powers(w, c);
    let (law, yes, no) = divisive(&w, c);
    let price = |against: u16, legitimacy: u16| {
        let mut w = split(&w, c, yes, &[(yes, 1000 - against), (no, against)]);
        w.politics.legitimacy[c] = legitimacy;
        read(&w, c, law).unwrap().unwrap().price
    };
    assert_eq!(price(0, 1000), 0);
    assert!(price(200, 1000) < price(400, 1000));
    assert!(price(400, 1000) < price(400, 600));

    let mut world = split(&w, c, yes, &[(yes, 600), (no, 400)]);
    // A bill about the same subject has nothing left to do.
    world.bills.bills = vec![Bill {
        country: c as u16,
        law: law as u16,
        since: START,
        done: 0,
        hopeless: 0,
    }];
    let before = world.politics.legitimacy(c);
    let (after, d) = standing(&world, c, law);
    assert!(d.price > 0 && !d.confirmed);
    assert_eq!(after.politics.legitimacy(c), before - d.price);
    assert!(after.bills.of(c).is_none());
    // One at a time.
    let other = others(&w, c, group("banking"))[0];
    assert_eq!(
        read(&after, c, other),
        Some(Err(Shut::Standing(law as u16)))
    );
}

#[test]
fn a_stronger_opposition_overturns_it_in_two_months() {
    let (w, c) = usa();
    let w = powers(w, c);
    let (law, yes, no) = divisive(&w, c);
    let before = w
        .politics
        .law_in_force(c, politics().laws[law].group.into());
    let (after, d) = standing(&split(&w, c, yes, &[(yes, 400), (no, 600)]), c, law);
    assert_eq!(Some(d.before), before);
    let eve = Date::new(1925, 2, 28);
    let w = run(data(), &after, LATER, eve, &[]);
    assert!(in_force(&w, c, law) && w.decrees.standing == [d.clone()]);
    let voted = Date::new(1925, 3, 2);
    // The clout is measured again each month: the sides are set on the eve.
    let hostile = split(&w, c, yes, &[(yes, 400), (no, 600)]);
    let fell = run(data(), &hostile, eve, voted, &[]);
    assert!(in_force(&fell, c, d.before.into()) && fell.decrees.standing.is_empty());
    assert_eq!(
        fell.politics.changes.last().unwrap().by,
        Enactor::Overturned
    );
    assert_eq!(fell.decrees.rests[0].until, Date::new(1927, 3, 1));
    // Charged again, and gone in a year.
    let setup = setup();
    assert_eq!(setup.dent(&fell.decrees, c), 2 * i32::from(d.price));
    assert_eq!(
        fell.politics.legitimacy(c),
        hostile.politics.legitimacy(c).saturating_sub(d.price)
    );
    let healed = run(data(), &fell, voted, Date::new(1926, 3, 2), &[]);
    assert_eq!(setup.dent(&healed.decrees, c), 0);
    assert!(healed.decrees.scars.is_empty() && !healed.decrees.rests.is_empty());
    // Neither a decree nor a bill brings the subject back.
    let set = GameCommand::SetLaw {
        tag: "USA".into(),
        law: law as u16,
    };
    let day = Date::new(1925, 3, 4);
    let again = run(data(), &fell, voted, day, &[decree(law), set]);
    assert!(!in_force(&again, c, law));
    assert!(again.decrees.standing.is_empty() && again.bills.of(c).is_none());

    // With the majority inside the government, it is confirmed.
    let friendly = split(&w, c, yes, &[(yes, 600), (no, 400)]);
    let kept = run(data(), &friendly, eve, voted, &[]);
    assert!(in_force(&kept, c, law) && kept.decrees.of(c).unwrap().confirmed);
    assert_eq!(setup.dent(&kept.decrees, c), i32::from(d.price));
}

#[test]
fn a_law_voted_the_day_a_decree_would_fall_stays() {
    let (w, c) = usa();
    let w = powers(w, c);
    let (law, yes, no) = divisive(&w, c);
    let (after, d) = standing(&split(&w, c, yes, &[(yes, 400), (no, 600)]), c, law);
    let (eve, voted) = (Date::new(1925, 2, 28), Date::new(1925, 3, 2));
    let w = run(data(), &after, LATER, eve, &[]);
    let mut hostile = split(&w, c, yes, &[(yes, 400), (no, 600)]);
    let subject = politics().laws[law].group;
    let third = (0..politics().laws.len())
        .find(|&l| {
            politics().laws[l].group == subject
                && l != law
                && l != usize::from(d.before)
                && politics().law_open(&w.research, c, l)
        })
        .expect("a third law of the subject");
    // Its bill comes to the vote on the day the decree is due, with the street behind it.
    hostile.bills.bills = vec![Bill {
        country: c as u16,
        law: third as u16,
        since: START,
        done: u32::MAX,
        hopeless: 0,
    }];
    hostile.bills.street = vec![(c as u16, third as u16, 1000)];
    let end = run(data(), &hostile, eve, voted, &[]);
    assert!(in_force(&end, c, third) && end.decrees.is_empty());
    assert_eq!(end.politics.changes.last().unwrap().by, Enactor::Command);
    assert_eq!(
        end.politics.legitimacy(c),
        hostile.politics.legitimacy(c) + d.price
    );
}

#[test]
fn without_elections_it_lasts_a_year_and_is_then_voted() {
    let (w, c) = usa();
    let mut w = powers(w, c);
    let p = politics();
    let g = rules().governing.as_deref().unwrap();
    let franchise = (0..p.laws.len())
        .find(|&l| {
            let mut w = w.clone();
            w.politics.laws[c][usize::from(p.laws[l].group)] = Some(l as u16);
            p.laws[l].group == p.laws[law("universal_suffrage")].group && !g.votes(&w.politics, c)
        })
        .expect("a franchise without a vote");
    w.politics.laws[c][usize::from(p.laws[franchise].group)] = Some(franchise as u16);
    let (law, yes, no) = divisive(&w, c);
    let world = split(&w, c, yes, &[(yes, 300), (no, 700)]);
    // Who is outside does not count: those who rule pay, and all of them want it.
    let (after, d) = standing(&world, c, law);
    assert!(d.confirmed && d.price == 0);
    assert_eq!(setup().due(&d), Date::new(1926, 1, 1));
    // The vote at the end, before and after those who govern turn against it.
    let (b, day) = (rules().bills.as_deref().unwrap(), Date::new(1926, 1, 1));
    for (ruler, stays) in [(yes, true), (no, false)] {
        let world = split(&after, c, ruler, &[(yes, 500), (no, 500)]);
        let mut state = world.decrees.clone();
        let back = setup().day(b, g, p, &world, day, &mut state);
        assert_eq!(back.is_empty(), stays);
        assert_eq!(state.is_empty(), stays, "{state:?}");
        assert_eq!(state.rests.len(), usize::from(!stays));
    }
}

#[test]
fn the_movements_for_another_law_of_the_subject_grow_faster() {
    let (w, c) = usa();
    let w = powers(w, c);
    let (law, yes, no) = divisive(&w, c);
    let (after, _) = standing(&split(&w, c, yes, &[(yes, 600), (no, 400)]), c, law);
    let growth = |l: usize| setup().growth(politics(), &after.decrees, c, l as u16);
    let subject = usize::from(politics().laws[law].group);
    let same = (0..politics().laws.len())
        .find(|&l| l != law && usize::from(politics().laws[l].group) == subject)
        .unwrap();
    let apart = others(&w, c, group("banking"))[0];
    assert_eq!([law, same, apart].map(growth), [1000, 1500, 1000]);
}

#[test]
fn a_law_changed_by_another_way_ends_the_decree_and_a_new_owner_forgets_it() {
    let (w, c) = usa();
    let w = powers(w, c);
    let (law, yes, no) = divisive(&w, c);
    let (mut after, d) = standing(&split(&w, c, yes, &[(yes, 600), (no, 400)]), c, law);
    let mut forgotten = after.decrees.clone();
    forgotten.forget(c);
    assert!(forgotten.is_empty());
    let low = after.politics.legitimacy(c);
    let subject = usize::from(politics().laws[law].group);
    after.politics.laws[c][subject] = Some(d.before);
    let next = run(data(), &after, LATER, Date::new(1925, 1, 7), &[]);
    assert!(next.decrees.is_empty());
    assert_eq!(next.politics.legitimacy(c), low + d.price);
}

#[test]
fn a_save_keeps_the_decree() {
    let (w, c) = usa();
    let w = powers(w, c);
    let (law, yes, no) = divisive(&w, c);
    let (w, _) = standing(&split(&w, c, yes, &[(yes, 600), (no, 400)]), c, law);
    let back = decode_world(&encode_world(&w, None).unwrap()).unwrap();
    // Not the whole world: what the population recounts each month is not kept in a save.
    assert_eq!(back.decrees, w.decrees);
    assert_eq!(back.bills, w.bills);
    assert_eq!(back.politics, w.politics);
}
