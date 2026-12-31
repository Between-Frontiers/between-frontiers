//! Power lines between states (`econ::power_lines`, `Switches::power_lines`): off, the world holds
//! none; on, the first week strings those the free exchange would have used, the states are served
//! as before, and a line cut by a front or a border carries nothing until both ends are in one hand.

#[path = "common/old_war.rs"]
mod old_war;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::econ::line_works::{Asked, Offer, Short, order, prospects, unserved};
use bf_sim::econ::power_lines::{Line, LineRequest, LineWork, live};
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::research::Stage;
use bf_sim::save_format::{
    WORLD_MAGIC, WORLD_VERSION, decode_world, encode_world, encode_world_postcard,
};
use laplace_schelling::hash::hash_of;
use laplace_schelling::{Date, Fixed};
use old_war::before_126;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn off() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| GameData::load(&root()).unwrap())
}

fn on() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load_with(&root(), "power_lines,seller_gets_what_was_paid").unwrap()
    })
}

fn session(d: &GameData, threads: usize) -> Session {
    Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        threads,
        Some(d.rules()),
    )
}

/// Share of the states' demand for power met last week.
fn met(w: &GameWorld, d: &GameData) -> f64 {
    let g = d.catalogue.good("electricity").unwrap();
    let li = bf_sim::econ::local::local_index(&d.catalogue, g).unwrap();
    let (mut want, mut got) = (0.0, 0.0);
    for l in w.econ.regions.iter().filter_map(|r| r.local.get(li)) {
        want += l.demand.to_f64_lossy();
        got += (l.demand * l.buy).to_f64_lossy();
    }
    got / want
}

#[test]
fn off_there_are_no_lines_and_the_grid_joins_the_country() {
    let mut s = session(off(), 2);
    s.sim.run_until(Date::new(1925, 3, 1));
    assert!(s.world().power_lines.is_empty());
    let cat = &off().catalogue;
    assert!(cat.power_lines.is_none());
    let g = usize::from(cat.good("electricity").unwrap());
    assert!(cat.goods[g].national_with.is_some());
    assert!(
        on().catalogue.goods[g].national_with.is_none(),
        "the technology alone joins no country"
    );
}

#[test]
fn the_opening_serves_the_states_as_before() {
    let (mut before, mut after) = (session(off(), 2), session(on(), 2));
    let first = Date::new(1925, 1, 7);
    before.sim.run_until(first);
    after.sim.run_until(first);
    let (w, d) = (after.world(), on());
    let rules = d.catalogue.power_lines.as_deref().unwrap();
    assert!(w.power_lines.opened && !w.power_lines.lines.is_empty());
    for l in &w.power_lines.lines {
        let (a, b) = (&w.econ.regions[l.a as usize], &w.econ.regions[l.b as usize]);
        assert!(l.a < l.b && a.market == b.market && a.neighbours.contains(&l.b));
        assert!(rules.km(a.state, b.state).unwrap() <= rules.opening_km);
        assert!(l.flow <= rules.capacity(l));
    }
    let (was, is) = (met(before.world(), off()), met(w, d));
    println!(
        "met {was:.4} -> {is:.4}, {} lines",
        w.power_lines.lines.len()
    );
    assert!((is - was).abs() <= 0.01, "met {was} before, {is} after");
}

#[test]
fn the_threads_and_the_save_change_nothing() {
    let end = Date::new(1926, 3, 1);
    let (mut one, mut four) = (session(on(), 1), session(on(), 4));
    one.sim.run_until(end);
    four.sim.run_until(end);
    let w = one.world();
    assert_eq!(hash_of(w), hash_of(four.world()));
    let back = decode_world(&encode_world(w, None).unwrap()).unwrap();
    assert_eq!(back.power_lines, w.power_lines);
    assert_eq!(hash_of(&back), hash_of(w));
    // Every sale is explained: at most one last digit by payee is not.
    for (mi, crumbs) in w.sales.crumbs.iter().enumerate() {
        let payees: usize = w
            .econ
            .regions
            .iter()
            .filter(|r| usize::from(r.market) == mi)
            .map(|r| r.pops.len() + r.plants.len())
            .sum();
        assert!(crumbs.abs() <= Fixed::from_raw(payees as i64), "{mi}");
    }
}

#[test]
fn an_electric_railway_pays_for_its_wires() {
    use bf_sim::econ::monthly::{level_capital, wires};
    let cat = &on().catalogue;
    let (rail, plant) = (
        cat.building("railway").unwrap(),
        cat.building("power_plant").unwrap(),
    );
    let method = |key: &str| {
        let methods = &cat.buildings[rail].methods;
        methods.iter().position(|m| m.key == key).unwrap() as u8
    };
    let electric = method("electric_railway");
    // A quarter of the plant's power (30,000 of 120,000 MWh) at 670.7 / 109.5 of its cost.
    let part = wires(cat, rail, electric, Fixed::ONE).to_f64_lossy()
        / level_capital(cat, plant, 0, Fixed::ONE).to_f64_lossy();
    assert!((part - 0.25 * 670.7 / 109.5).abs() < 0.01, "{part}");
    assert_eq!(
        wires(cat, rail, method("steam_railway"), Fixed::ONE),
        Fixed::ZERO
    );
    let off = &off().catalogue;
    assert_eq!(wires(off, rail, electric, Fixed::ONE), Fixed::ZERO);
}

#[test]
fn a_line_between_two_hands_waits() {
    let mut s = session(on(), 2);
    s.sim.run_until(Date::new(1925, 1, 7));
    let mut w = s.world().clone();
    let l = w.power_lines.lines[0].clone();
    assert!(live(&w, std::slice::from_ref(&l))[0]);
    // The far end becomes another country's, and then comes back.
    let owner = w.econ.regions[l.b as usize].market;
    let other = (0..w.econ.markets.len() as u16)
        .find(|m| *m != owner)
        .unwrap();
    w.econ.regions[l.b as usize].market = other;
    assert!(!live(&w, std::slice::from_ref(&l))[0]);
    w.econ.regions[l.b as usize].market = owner;
    assert!(live(&w, std::slice::from_ref(&l))[0]);
}

/// A country that had the national grid when the switch came on keeps its inner borders joined.
#[test]
fn a_campaign_with_the_grid_gets_the_better_line() {
    let d = on();
    let mut w = d.new_world();
    let tree = d.tree.as_deref().unwrap();
    let grid = tree.tech("national_grid").unwrap();
    let usa = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "USA")
        .unwrap();
    w.research.stage[usa][grid] = bf_sim::research::Stage::Industrial;
    let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 1, 7));
    let w = s.world();
    let rules = d.catalogue.power_lines.as_deref().unwrap();
    let mut borders = 0;
    for (ri, r) in w.econ.regions.iter().enumerate() {
        if usize::from(r.market) != usa {
            continue;
        }
        for &n in r.neighbours.iter().filter(|&&n| n as usize > ri) {
            let l = (w.power_lines.lines.iter())
                .find(|l| (l.a, l.b) == (ri as u32, n))
                .expect("a line on every inner border");
            assert_eq!(rules.classes[usize::from(l.class)].tech, rules.grid_tech);
            borders += 1;
        }
    }
    assert!(borders > 20, "{borders}");
}

/// Saves of version 128 lack the technologies ordered, two lists, those of 127 the methods fixed by
/// state and those of 126 the laws taking hold; those of 125 write the war as they always did where
/// nobody has an army; those of 124 lack the decrees, four lists, those of 123 the orders against a
/// crisis,
/// those of 122 the laws on their way, three lists, those of 121 the goals and those of 120 the journeys of contingents nobody has yet, those of 119 the men disbanded, those of 118
/// the economic crisis, those of 117 the last four lists of the power lines, those of 116 the
/// part-time forces, those of 115 who governs, and those of 113 and 114 the lines at all. In a new
/// world each of these is an empty list, a zero.
#[test]
fn saves_of_113_to_128_open() {
    let w = off().new_world();
    let mut b = encode_world_postcard(&w, None).unwrap();
    let at = WORLD_MAGIC.len();
    assert_eq!(b[at..at + 4], WORLD_VERSION.to_le_bytes());
    // 128 lacks the technologies ordered, 127 the methods fixed by state, 126 the laws taking hold.
    for (old, zeros) in [(128u32, 2), (127, 1), (126, 1)] {
        assert_eq!(b.split_off(b.len() - zeros), vec![0; zeros]);
        b[at..at + 4].copy_from_slice(&old.to_le_bytes());
        assert_eq!(decode_world(&b).unwrap(), w);
    }
    let mut b = before_126(&w, encode_world_postcard(&w, None).unwrap());
    for (old, zeros) in [
        (125u32, 0),
        (124, 4),
        (123, 1),
        (122, 3),
        (121, 0),
        (120, 0),
        (119, 1),
        (118, 1),
        (117, 4),
        (116, 1),
        (115, 1),
        (114, 3),
        (113, 0),
    ] {
        for _ in 0..zeros {
            assert_eq!(b.pop(), Some(0));
        }
        b[at..at + 4].copy_from_slice(&old.to_le_bytes());
        assert_eq!(decode_world(&b).unwrap(), w);
    }
}

/// The player's order goes up as a public work and adds its circuits; what the country may not
/// string is dropped, and a line given up leaves the queue.
#[test]
fn the_player_strings_and_gives_up_a_line() {
    let mut s = session(on(), 2);
    s.sim.run_until(Date::new(1925, 1, 7));
    let w = s.world();
    let usa = (w.countries.iter())
        .position(|(_, c)| c.tag == "USA")
        .unwrap();
    let mut mine = (w.power_lines.lines.iter())
        .filter(|l| usize::from(w.econ.regions[l.a as usize].market) == usa);
    let (first, second) = (mine.next().unwrap().clone(), mine.next().unwrap().clone());
    let build = |tag: &str, l: &bf_sim::econ::power_lines::Line, class, circuits| {
        GameCommand::BuildLine {
            tag: tag.to_owned(),
            // The ends in either order.
            a: l.b,
            b: l.a,
            class,
            circuits,
        }
    };
    // Another's land, a line nobody knows how to string yet, and no circuit at all.
    s.submit(build("FRA", &first, 0, 1));
    s.submit(build("USA", &first, 2, 1));
    s.submit(build("USA", &first, 0, 0));
    s.sim.run_until(Date::new(1925, 1, 9));
    assert!(s.world().power_lines.requests.is_empty());
    assert!(s.world().power_lines.works.iter().all(|w| !w.public));

    // Asked for and given up on the same day: no work begins, and another's word changes nothing.
    let cancel = |tag: &str, l: &bf_sim::econ::power_lines::Line| GameCommand::CancelLine {
        tag: tag.to_owned(),
        a: l.a,
        b: l.b,
    };
    s.submit(build("USA", &first, 0, 1));
    s.submit(cancel("USA", &first));
    s.submit(build("USA", &second, 0, 1));
    s.submit(cancel("FRA", &second));
    s.sim.run_until(Date::new(1925, 1, 10));
    let public: Vec<_> = (s.world().power_lines.works.iter())
        .filter(|w| w.public)
        .map(|w| (w.a, w.b))
        .collect();
    assert_eq!(public, [(second.a, second.b)]);
    s.submit(cancel("USA", &second));

    s.submit(build("USA", &first, 0, 2));
    s.submit(build("USA", &first, 0, 3));
    s.submit(build("USA", &second, 0, 1));
    s.sim.run_until(Date::new(1925, 1, 12));
    let public: Vec<_> = (s.world().power_lines.works.iter())
        .filter(|w| w.public)
        .map(|w| (w.a, w.b, w.circuits))
        .collect();
    assert_eq!(
        public,
        [(first.a, first.b, 2), (second.a, second.b, 1)],
        "one line by border"
    );
    s.submit(cancel("USA", &second));
    s.sim.run_until(Date::new(1926, 7, 1));
    let circuits = |w: &GameWorld, l: &bf_sim::econ::power_lines::Line| {
        (w.power_lines.lines.iter())
            .find(|x| (x.a, x.b) == (l.a, l.b))
            .map(|x| x.circuits)
            .unwrap()
    };
    let w = s.world();
    assert!(circuits(w, &first) >= first.circuits + 2);
    assert!(!(w.power_lines.works.iter()).any(|x| x.public && (x.a, x.b) == (second.a, second.b)));
}

/// A line asked for as it was offered carries, once it goes up, what the offer said it would bring,
/// to the same end.
#[test]
fn an_order_brings_what_the_offer_said() {
    let d = on();
    let mut seen = 0;
    let mut s = session(d, 2);
    s.sim.run_until(Date::new(1925, 9, 1));
    let (w, tree) = (s.world(), d.tree.as_deref());
    for mi in 0..w.econ.markets.len() {
        let Some(found) = prospects(&d.catalogue, tree, w, mi) else {
            continue;
        };
        for o in &found.offers {
            let request = LineRequest {
                market: mi as u16,
                a: o.work.a,
                b: o.work.b,
                class: o.work.class,
                circuits: o.work.circuits,
            };
            let work = order(&d.catalogue, tree, w, &request).expect("an offer may be ordered");
            assert_eq!((work.to, work.load), (o.work.to, o.brings), "{request:?}");
            seen += 1;
        }
    }
    assert!(seen > 10, "{seen} offers");
}

/// More circuits, or a stronger class, on a border whose line has room for nine tenths of the load
/// bring only what that line has no room for.
#[test]
fn a_reinforcement_brings_only_what_it_adds() {
    let d = on();
    let rules = d.catalogue.power_lines.as_deref().unwrap();
    let tree = d.tree.as_deref().unwrap();
    let mut s = session(d, 2);
    s.sim.run_until(Date::new(1925, 9, 1));
    let mut w = s.world().clone();
    let weak = 0;
    let other = (0..rules.classes.len())
        .find(|&c| rules.classes[c].tech != rules.classes[weak].tech)
        .unwrap();
    let (mut more, mut stronger) = (0, 0);
    for mi in 0..w.econ.markets.len() {
        for class in [weak, other] {
            // The country knows how to string this class alone.
            for c in &rules.classes {
                w.research.stage[mi][tree.tech(&c.tech).unwrap()] = Stage::Unknown;
            }
            let tech = tree.tech(&rules.classes[class].tech).unwrap();
            w.research.stage[mi][tech] = Stage::Industrial;
            let offers = |w: &GameWorld| {
                prospects(&d.catalogue, Some(tree), w, mi).map_or(Vec::new(), |p| p.offers)
            };
            for o in offers(&w) {
                if [more, stronger][usize::from(class != weak)] >= 12 {
                    break;
                }
                let border = (o.work.a, o.work.b);
                let at = w
                    .power_lines
                    .lines
                    .binary_search_by_key(&border, |l| (l.a, l.b));
                // A line full to the last circuit, then the same line with room.
                let mut line = Line {
                    a: border.0,
                    b: border.1,
                    class: weak as u8,
                    circuits: 40,
                    flow: Fixed::ZERO,
                };
                let all = rules.capacity(&line);
                let mut with = |room: Fixed| {
                    let mut w = w.clone();
                    line.flow = all - room;
                    let line = line.clone();
                    match at {
                        Ok(i) => w.power_lines.lines[i] = line,
                        Err(i) => w.power_lines.lines.insert(i, line),
                    }
                    let found = offers(&w);
                    let one = found.into_iter().find(|x| (x.work.a, x.work.b) == border);
                    (w, one)
                };
                let (_, Some(whole)) = with(Fixed::ZERO) else {
                    continue;
                };
                let room = whole.takes * 9 / 10;
                let (held, Some(rest)) = with(room) else {
                    continue;
                };
                // Where the other end does not pay more, and the circuits reach all of the load.
                let reaches = |o: &Offer, room: Fixed| {
                    let strung = rules.classes[class].capacity * i64::from(o.work.circuits) + room;
                    strung - if class == weak { Fixed::ZERO } else { all } > whole.takes
                };
                if rest.work.to != whole.work.to
                    || !reaches(&whole, Fixed::ZERO)
                    || !reaches(&rest, room)
                {
                    continue;
                }
                let km = rules
                    .km(
                        w.econ.regions[border.0 as usize].state,
                        w.econ.regions[border.1 as usize].state,
                    )
                    .unwrap();
                let there = room * rules.kept(weak as u8, km);
                let off = |a: Fixed, b: Fixed| (a - b).abs() > Fixed::ONE;
                assert!(!off(rest.takes, whole.takes - room), "{rest:?} {whole:?}");
                assert!(
                    !off(rest.brings, whole.brings - there),
                    "{rest:?} {whole:?}"
                );
                assert_eq!(rest.work.load, rest.brings);
                // The plant it is weighed against makes no more than that.
                let share = |o: &Offer| o.plant.unwrap() / o.brings;
                assert!(!off(share(&rest), share(&whole)), "{rest:?} {whole:?}");
                let request = LineRequest {
                    market: mi as u16,
                    a: border.0,
                    b: border.1,
                    class: rest.work.class,
                    circuits: rest.work.circuits,
                };
                let work = order(&d.catalogue, Some(tree), &held, &request).unwrap();
                assert_eq!((work.to, work.load), (rest.work.to, rest.brings));
                if class == weak {
                    more += 1;
                } else {
                    stronger += 1;
                }
            }
        }
    }
    assert!(more > 5 && stronger > 5, "{more} and {stronger} offers");
}

/// What each region of every country lacks, once the lines going up are finished.
fn short(w: &GameWorld) -> Vec<Short> {
    let d = on();
    (0..w.econ.markets.len())
        .filter_map(|mi| prospects(&d.catalogue, d.tree.as_deref(), w, mi))
        .flat_map(|p| p.short)
        .collect()
}

/// A line going up into `to`, that is to bring `load` there.
fn going_up(w: &GameWorld, to: usize, load: Fixed) -> LineWork {
    let r = &w.econ.regions[to];
    let from = (r.neighbours.iter().copied())
        .find(|&n| w.econ.regions[n as usize].market == r.market)
        .expect("a neighbour of the same country");
    LineWork {
        a: from.min(to as u32),
        b: from.max(to as u32),
        class: 0,
        circuits: 1,
        to: to as u32,
        load,
        public: false,
        points: Fixed::ONE,
        left: Fixed::ONE,
    }
}

#[test]
fn a_line_going_up_is_counted_once() {
    let d = on();
    let mut s = session(d, 2);
    s.sim.run_until(Date::new(1926, 3, 1));
    let mut w = s.world().clone();
    w.power_lines.works.clear();
    let least = Fixed::ONE;
    // Five states that use power and touch another of their country: half of their demand goes
    // unmet, and their factories wait for more than they have to spare.
    let g = d.catalogue.good("electricity").unwrap();
    let li = bf_sim::econ::local::local_index(&d.catalogue, g).unwrap();
    let regions = &w.econ.regions;
    let staged: Vec<usize> = (0..regions.len())
        .filter(|&i| {
            let r = &regions[i];
            (r.local.get(li)).is_some_and(|l| l.demand > least)
                && (r.neighbours.iter()).any(|&n| regions[n as usize].market == r.market)
        })
        .take(5)
        .collect();
    let ask = Asked {
        lack: Fixed::from_int(1_000_000),
        worth: Fixed::from_int(1_000_000),
    };
    w.power_lines.asked = vec![Asked::default(); w.econ.regions.len()];
    for &i in &staged {
        w.econ.regions[i].local[li].buy = Fixed::ONE / 2;
        w.power_lines.asked[i] = ask;
    }
    let of = |w: &GameWorld, region: usize| short(w).into_iter().find(|x| x.region == region);
    let both: Vec<Short> = (short(&w).into_iter())
        .filter(|x| staged.contains(&x.region))
        .collect();
    assert_eq!(both.len(), 5);
    assert!(
        both.iter()
            .all(|x| x.unmet.is_positive() && x.waiting > least)
    );
    for was in &both {
        let asked = |w: &GameWorld| unserved(&d.catalogue, w).unwrap().asked[was.region].lack;
        let whole = asked(&w);
        // Less than either; then all of the demand unmet and half of what the switches ask.
        for load in [was.unmet.min(was.waiting) / 2, was.unmet + was.waiting / 2] {
            w.power_lines.works = vec![going_up(&w, was.region, load)];
            let is = of(&w, was.region).expect("it still lacks power");
            let to_unmet = load.min(was.unmet);
            assert_eq!(is.lack(), was.lack() - load, "{was:?}, {load:?} going up");
            assert_eq!(is.unmet, was.unmet - to_unmet);
            assert_eq!(is.waiting, was.waiting - (load - to_unmet));
            // The plants see all of the line served to the switches, as before.
            assert_eq!(asked(&w), whole - load.min(whole));
        }
        w.power_lines.works.clear();
    }
}
