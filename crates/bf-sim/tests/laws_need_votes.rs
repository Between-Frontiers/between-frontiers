//! Laws that need votes (switch `laws_need_votes`, docs/politics.pt-BR.md, "Votos, coalizão e
//! negociação") on the real scenario of 1925. The rule is tested, never a vote of history.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::bills::{Bill, BillsSetup, WHOLE};
use bf_sim::data::GameData;
use bf_sim::econ::public::MAX_PRIORITY;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::governing::GoverningSetup;
use bf_sim::house::{Concession, HouseSetup, Mark, SeatsDef, SeatsFile, Side, Vote, seated};
use bf_sim::politics::Politics;
use bf_sim::save_format::{decode_world, encode_world};
use laplace_schelling::Date;
use laplace_schelling::hash::hash_of;

const BEFORE: &str = "banking_law,who_governs,law_takes_time";
const START: Date = Date::new(1925, 1, 1);
const TODAY: Date = Date::new(1925, 1, 3);

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(&format!("{BEFORE},laws_need_votes")))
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

fn house() -> &'static HouseSetup {
    setups().0.house.as_ref().unwrap()
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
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

/// 3 January 1925 with `tag` played from the first day.
fn begun(d: &GameData, tag: &str) -> (GameWorld, usize) {
    let mut w = d.new_world();
    w.player = Some(w.country_by_tag(tag).unwrap());
    let w = run(d, &w, START, TODAY, &[]);
    let c = index(&w, tag);
    (w, c)
}

fn usa() -> (GameWorld, usize) {
    static WORLD: OnceLock<(GameWorld, usize)> = OnceLock::new();
    WORLD.get_or_init(|| begun(data(), "USA")).clone()
}

fn set(tag: &str, law: usize) -> GameCommand {
    GameCommand::SetLaw {
        tag: tag.into(),
        law: law as u16,
    }
}

fn negotiate(group: usize, offer: Option<Concession>) -> GameCommand {
    GameCommand::NegotiateLaw {
        tag: "USA".into(),
        group: group as u16,
        offer,
    }
}

fn partner(tag: &str, group: usize, on: bool) -> GameCommand {
    GameCommand::SetPartner {
        tag: tag.into(),
        group: group as u16,
        on,
    }
}

/// The laws `c` may ask for that wait for a term.
fn waiting(w: &GameWorld, c: usize) -> Vec<usize> {
    let (b, g) = setups();
    let p = politics();
    (0..p.laws.len())
        .filter(|&l| {
            let now = w.politics.law_in_force(c, p.laws[l].group.into());
            now.is_some_and(|x| usize::from(x) != l)
                && p.law_open(&w.research, c, l)
                && b.read(g, p, w, c, l, TODAY).is_some()
        })
        .collect()
}

/// The bill of `c` for `law`, a month from its vote when `near`.
fn proposed(w: &GameWorld, c: usize, law: usize, near: bool) -> GameWorld {
    let mut w = w.clone();
    w.bills.bills = vec![Bill {
        country: c as u16,
        law: law as u16,
        since: START,
        done: if near { WHOLE - 1 } else { 0 },
        hopeless: 0,
    }];
    w
}

/// How each group votes `law`, with a concession to `given`.
fn vote(w: &GameWorld, c: usize, law: usize, given: &[u16]) -> (Vote, Vec<Side>) {
    let calm = (false, 0);
    house().vote(setups().0, politics(), w, &w.house, c, law, calm, given)
}

fn kinship(w: &GameWorld, c: usize) -> Vec<i32> {
    house().kinship(setups().0, politics(), w, &w.house, c)
}

fn offers(w: &GameWorld, c: usize, group: usize, bill: Option<usize>) -> Vec<Concession> {
    let kin = kinship(w, c);
    let about = (c, group, bill);
    house().offers(setups().0, politics(), w, &w.house, &kin, about, TODAY)
}

/// A bill of `c`, a group that can be won for it, and a step of public works it takes.
fn deal(w: &GameWorld, c: usize) -> (usize, usize, Concession) {
    let groups = politics().interest_groups.len();
    (waiting(w, c).into_iter())
        .flat_map(|l| (0..groups).map(move |g| (l, g)))
        .find_map(|(l, g)| {
            house().may_offer(politics(), w, &w.house, c, g, l).ok()?;
            let works = |o: &Concession| matches!(o, Concession::Works(_));
            Some((l, g, offers(w, c, g, Some(l)).into_iter().find(works)?))
        })
        .expect("a group to be won with public works")
}

/// `w` with the government of `c` holding a promise of public works to a group outside it.
fn owing(w: &GameWorld, c: usize) -> (GameWorld, usize, usize) {
    let (law, g, offer) = deal(w, c);
    let mut w = proposed(w, c, law, true);
    let next = Date::new(1925, 1, 4);
    w = run(data(), &w, TODAY, next, &[negotiate(g, Some(offer))]);
    assert_eq!(w.house.promises[0].bill, Some(law as u16));
    let setup = house();
    let Concession::Works(works) = offer else {
        unreachable!()
    };
    // The vote itself is another test's: here the bill is through, on the first of a month as any.
    let first = Date::new(1925, 2, 1);
    let passed = [(c as u16, law as u16)];
    let (b, gov) = setups();
    let (state, up) = setup
        .day(b, gov, politics(), &w, &w.bills, &passed, first)
        .expect("a promise that binds");
    assert_eq!(up, vec![(c, works)]);
    w.house = state;
    w.bills.bills.clear();
    w.econ.markets[c].budget.priority[works as usize] += 1;
    (w, g, works as usize)
}

#[test]
fn the_mark_counts_the_votes_cast_and_the_house() {
    let of = |yes, no, cast, house| Vote {
        yes,
        no,
        street: 0,
        deep: false,
        mark: Mark { cast, house },
    };
    assert!(of(300, 300, 500, 100).passes());
    assert!(!of(299, 300, 500, 100).passes());
    // Nobody against is not enough in an empty house.
    assert!(!of(99, 0, 500, 100).passes());
    assert!(!of(600, 300, 670, 330).passes());
    assert_eq!(of(600, 300, 670, 330).needed(), 610);
    assert!(of(610, 300, 670, 330).passes());
    assert!(!of(0, 0, 500, 0).passes());
}

#[test]
fn without_a_player_nothing_changes() {
    let off = load(BEFORE);
    let end = Date::new(1926, 2, 2);
    let (w, c) = usa();
    let ask = [set("USA", waiting(&w, c)[0])];
    let a = run(&off, &off.new_world(), START, end, &ask);
    let b = run(data(), &data().new_world(), START, end, &ask);
    assert!(b.house.is_empty());
    assert_eq!(hash_of(&a), hash_of(&b));
}

#[test]
fn a_country_where_nobody_votes_is_the_same_with_the_switch_on() {
    let off = load(BEFORE);
    let (b, g) = setups();
    let p = politics();
    let (w, _) = usa();
    let (c, tag, laws) = (w.countries.iter().enumerate())
        .filter(|(c, _)| !g.votes(&w.politics, *c) && !w.governing.groups(*c).is_empty())
        .find_map(|(c, (_, x))| {
            let laws: Vec<usize> = (0..p.laws.len())
                .filter(|&l| {
                    let now = w.politics.law_in_force(c, p.laws[l].group.into());
                    now.is_some_and(|x| usize::from(x) != l)
                        && p.law_open(&w.research, c, l)
                        && b.takes_time(p, &w.politics, &w.governing, c, l)
                })
                .collect();
            (laws.len() > 1).then(|| (c, x.tag.clone(), laws))
        })
        .expect("a country where nobody votes, with a law to ask for");
    let end = Date::new(1926, 2, 2);
    // The commands of the house do nothing there either.
    let ask = [
        set(&tag, laws[0]),
        GameCommand::SetPartner {
            tag: tag.clone(),
            group: 0,
            on: true,
        },
    ];
    let (w0, c0) = begun(&off, &tag);
    let (w1, c1) = begun(data(), &tag);
    assert_eq!((c0, c1), (c, c));
    assert_eq!(hash_of(&w0), hash_of(&w1));
    let a = run(&off, &w0, TODAY, end, &ask);
    let b = run(data(), &w1, TODAY, end, &ask);
    assert!(b.house.is_empty());
    assert_eq!(hash_of(&a), hash_of(&b), "{tag}");
}

#[test]
fn the_first_government_has_its_partners_and_a_new_one_looks_for_them() {
    let (w, c) = usa();
    let x = w.house.of(c).expect("a house");
    let f = &house().file;
    assert!(x.partners.len() <= f.partners.most.into());
    for &g in &x.partners {
        assert!(w.politics.clout(c)[usize::from(g)] >= f.partners.least);
        assert!(seated(&w, &w.house, c).contains(&g));
    }
    // Those who govern are the only ones the governing knows of.
    let own = w.governing.groups(c);
    assert_eq!(
        seated(&w, &w.house, c).len(),
        own.len() + x.partners.len(),
        "{x:?}"
    );
    // The votes add up to the house.
    for l in waiting(&w, c) {
        let (v, sides) = vote(&w, c, l, &[]);
        let all: i32 = sides.iter().map(|s| s.yes + s.no + s.abstain).sum();
        assert!((950..=1000).contains(&all), "{all}");
        assert!(v.yes + v.no <= 1000 && v.yes >= 0 && v.no >= 0);
    }
    // A government formed later begins with no partner and with no word given.
    let mut later = w.clone();
    later.governing.countries[c].since = TODAY;
    let later = run(data(), &later, TODAY, Date::new(1925, 1, 4), &[]);
    assert!(later.house.of(c).unwrap().partners.is_empty());
}

#[test]
fn the_seats_of_a_source_are_the_house_of_the_first_day() {
    let (w, c) = usa();
    let p = politics();
    let discontent = -300;
    for (own, all) in [(34, 150), (412, 615)] {
        let seats = SeatsFile {
            countries: vec![SeatsDef {
                tag: "USA".into(),
                seats: (own, all),
                source: "a test".into(),
            }],
        };
        let h = house().file.resolve(&seats, discontent, p).unwrap();
        let mut bills = setups().0.clone();
        bills.house = Some(h.clone());
        let mut w = w.clone();
        w.house = Default::default();
        let (state, _) = h
            .day(&bills, setups().1, p, &w, &w.bills, &[], TODAY)
            .expect("a house");
        assert!(state.of(c).unwrap().partners.is_empty());
        let want = i32::from(own) * 1000 / i32::from(all);
        let share = h.benches(&w, &state, c).share();
        assert!((share - want).abs() <= 6, "{share} for {want}");
    }
    let bad = |own, all, source: &str| SeatsFile {
        countries: vec![SeatsDef {
            tag: "USA".into(),
            seats: (own, all),
            source: source.into(),
        }],
    };
    for file in [bad(2, 1, "a"), bad(0, 0, "a"), bad(1, 2, " ")] {
        assert!(house().file.resolve(&file, discontent, p).is_err());
    }
}

#[test]
fn a_concession_brings_votes_and_can_be_taken_back() {
    let (w, c) = usa();
    let (law, g, offer) = deal(&w, c);
    let (without, _) = vote(&w, c, law, &[]);
    let (with, sides) = vote(&w, c, law, &[g as u16]);
    assert!(with.yes >= without.yes && with.no <= without.no);
    assert_eq!(sides[g].stance, {
        let before = vote(&w, c, law, &[]).1[g].stance;
        before + house().file.concession.worth
    });
    // Without a bill there is nothing to buy.
    let next = Date::new(1925, 1, 4);
    let ask = [negotiate(g, Some(offer))];
    let none = run(data(), &w, TODAY, next, &ask);
    assert!(none.house.promises.is_empty() && none.house.asked.is_empty());
    let w = run(data(), &proposed(&w, c, law, false), TODAY, next, &ask);
    assert_eq!(w.house.promises.len(), 1);
    // Not twice to the same group, and nothing is owed before the vote.
    let after = Date::new(1925, 1, 5);
    let twice = run(data(), &w, next, after, &ask);
    assert_eq!(twice.house.promises, w.house.promises);
    let back = run(data(), &w, next, after, &[negotiate(g, None)]);
    assert!(back.house.promises.is_empty() && back.house.grudges.is_empty());
    // A bill taken back takes the offer with it.
    let mut gone = w.clone();
    gone.bills.bills.clear();
    let gone = run(data(), &gone, next, after, &[]);
    assert!(gone.house.promises.is_empty() && gone.house.grudges.is_empty());
}

#[test]
fn a_promise_kept_ends_in_two_years_and_a_broken_one_costs() {
    let (w, c) = usa();
    let (w, g, works) = owing(&w, c);
    let x = w.house.promises[0].clone();
    assert_eq!((x.bill, usize::from(x.group)), (None, g));
    assert_eq!(x.until, Date::new(1927, 2, 1));
    assert!(x.level <= MAX_PRIORITY.into());
    let (b, gov) = setups();
    let day = |w: &GameWorld, on: Date| {
        house()
            .day(b, gov, politics(), w, &w.bills, &[], on)
            .map_or_else(|| w.house.clone(), |(s, _)| s)
    };
    let kept = day(&w, Date::new(1927, 1, 31));
    assert_eq!(kept.promises.len(), 1);
    let over = day(&w, x.until);
    assert!(over.promises.is_empty() && over.grudges.is_empty());

    let mut broken = w.clone();
    broken.econ.markets[c].budget.priority[works] = x.level as u8 - 1;
    let on = Date::new(1925, 3, 1);
    let state = day(&broken, on);
    assert!(state.promises.is_empty());
    let grudge = state.grudge(c, g).expect("a grudge");
    assert_eq!(grudge.until, Date::new(1930, 3, 1));
    let whole = i32::from(house().file.broken.legitimacy);
    assert_eq!(state.dent(house(), c, on), whole);
    assert_eq!(
        state.dent(house(), c, Date::new(1927, 9, 1)),
        whole * 30 / 60
    );
    assert!(!seated(&broken, &state, c).contains(&(g as u16)));
    // It is told no until the grudge is over, and then it is forgotten.
    broken.house = state;
    let law = waiting(&broken, c)[0];
    assert!(
        house()
            .may_offer(politics(), &broken, &broken.house, c, g, law)
            .is_err()
    );
    assert!(day(&broken, Date::new(1930, 3, 1)).grudges.is_empty());
}

#[test]
fn a_partner_enters_at_its_price_and_sent_away_with_it_unpaid_holds_a_grudge() {
    let next = Date::new(1925, 1, 4);
    let n = politics().interest_groups.len();
    // The first country, among some where the people vote, with a group close enough to enter.
    let (tag, w, c, g, kin) = ["USA", "GBR", "FRA", "GER", "BEL", "NLD", "SWE", "CZE"]
        .into_iter()
        .find_map(|tag| {
            let (mut w, c) = begun(data(), tag);
            for x in &mut w.house.houses {
                x.partners.clear();
                x.seats = None;
            }
            let kin = kinship(&w, c);
            let g = (0..n)
                .filter(|&g| !seated(&w, &w.house, c).contains(&(g as u16)))
                .find(|&g| house().may_join(&w, &w.house, &kin, c, g).is_ok())?;
            Some((tag, w, c, g, kin))
        })
        .expect("a group that would enter");
    let before = house().benches(&w, &w.house, c).share();
    let price = house().price(setups().0, politics(), &w, &w.house, &kin, (c, g), TODAY);
    let w = run(data(), &w, TODAY, next, &[partner(tag, g, true)]);
    assert!(seated(&w, &w.house, c).contains(&(g as u16)));
    assert!(house().benches(&w, &w.house, c).share() > before);
    assert_eq!(w.house.promises.first().map(|x| x.offer), price);
    let w = run(
        data(),
        &w,
        next,
        Date::new(1925, 1, 5),
        &[partner(tag, g, false)],
    );
    assert!(!seated(&w, &w.house, c).contains(&(g as u16)));
    assert_eq!(w.house.grudge(c, g).is_some(), price.is_some());
}

#[test]
fn a_save_keeps_the_house_and_its_promises() {
    let (w, c) = usa();
    let (w, _, _) = owing(&w, c);
    assert!(!w.house.houses.is_empty() && !w.house.promises.is_empty());
    let back = decode_world(&encode_world(&w, None).unwrap()).unwrap();
    assert_eq!(back.house, w.house);
}
