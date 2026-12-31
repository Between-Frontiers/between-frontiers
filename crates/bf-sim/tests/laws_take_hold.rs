//! Laws that take hold little by little (switch `laws_take_hold`, docs/politics.pt-BR.md, "Lei que
//! entra aos poucos") on the real scenario of 1925. The order of things is tested, never a date of
//! history.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::econ::public::pay_share;
use bf_sim::econ::state::LawEffects;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::politics::Politics;
use bf_sim::polity::backing;
use bf_sim::rollout::{Brake, POINTS, Reach, Reading, Rollout, RolloutSetup, WHOLE, first_in};
use bf_sim::save_format::{decode_world, encode_world};
use laplace_schelling::hash::hash_of;
use laplace_schelling::{Date, Fixed};

const START: Date = Date::new(1925, 1, 1);
const TODAY: Date = Date::new(1925, 1, 3);
const LATER: Date = Date::new(1925, 1, 5);
/// Two first days of the month after the law.
const MARCH: Date = Date::new(1925, 3, 3);

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load("laws_take_hold"))
}

fn off() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(""))
}

fn politics() -> &'static Politics {
    data().politics.as_deref().unwrap()
}

fn setup() -> &'static RolloutSetup {
    static SETUP: OnceLock<RolloutSetup> = OnceLock::new();
    SETUP.get_or_init(|| {
        data()
            .rollout
            .as_ref()
            .unwrap()
            .resolve(politics())
            .unwrap()
    })
}

fn law(key: &str) -> u16 {
    politics().law(key).unwrap() as u16
}

fn group(key: &str) -> usize {
    politics().group(key).unwrap()
}

fn run(d: &GameData, w: &GameWorld, from: Date, to: Date, asked: &[&str]) -> GameWorld {
    let mut s = Session::new(w.clone(), 1925, from, 7, Some(d.rules()));
    for key in asked {
        s.submit(GameCommand::SetLaw {
            tag: "BRA".into(),
            law: law(key),
        });
    }
    s.sim.run_until(to);
    s.world().clone()
}

/// The world of 3 January 1925 and Brazil, a country of great estates with no state industry.
fn brazil() -> (GameWorld, usize) {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    let w = WORLD.get_or_init(|| run(data(), &data().new_world(), START, TODAY, &[]));
    let c = (w.countries.iter()).position(|(_, c)| c.tag == "BRA");
    let c = c.unwrap();
    let held = w.politics.law_in_force(c, group("land_tenure"));
    assert_eq!(held, Some(law("great_estates")));
    (w.clone(), c)
}

fn effects(w: &GameWorld, c: usize) -> &LawEffects {
    &w.econ.markets[c].laws.effects[0]
}

fn whole(l: &str) -> Rollout {
    let group = politics().laws[usize::from(law(l))].group;
    Rollout::new(0, group, law(l), vec![(law(l), WHOLE)], TODAY)
}

/// Steps until nothing is left outside `to`, and how many it took.
fn months(r: &mut Rollout, to: &str, pace: Fixed) -> u32 {
    let mut n = 0;
    while r.part(law(to)) < WHOLE {
        setup().step(r, law(to), pace);
        let sum: u32 = r.parts.iter().map(|p| p.1).sum();
        assert_eq!(sum, WHOLE, "the parts add up");
        n += 1;
        assert!(n < 10_000, "never ends");
    }
    assert_eq!(r.parts.len(), 1);
    n
}

#[test]
fn each_term_ends_when_the_file_says() {
    for (from, to, term) in [
        ("great_estates", "land_reform", 84),
        ("land_reform", "great_estates", 120),
        ("freehold_farming", "collective_farming", 48),
        ("collective_farming", "freehold_farming", 12),
        ("laissez_faire", "planned_economy", 24),
        ("mixed_economy", "laissez_faire", 36),
    ] {
        assert_eq!(
            months(&mut whole(from), to, Fixed::ONE),
            term,
            "{from} to {to}"
        );
    }
}

/// The posts each month of `n` leaves under the laws before, as a part of those there were.
fn left(n: i32) -> f64 {
    let file = data().rollout.as_ref().unwrap();
    let g = (file.groups.iter()).find(|g| g.group == "civil_service");
    let months = f64::from(g.unwrap().vacancies.unwrap().months);
    libm::pow(1.0 - 1.0 / months, n.into())
}

fn tax_collection(r: &Rollout, w: &GameWorld) -> Fixed {
    let mut state = w.rollouts.clone();
    state.running = vec![r.clone()];
    let mut laws = w.politics.laws[0].clone();
    laws.fill(None);
    let e = bf_sim::politics::effect_index("tax_collection").unwrap();
    let scope = bf_sim::politics::Scope::Metropole;
    (setup().effect(politics(), &state, 0, &laws, scope, e)).unwrap()
}

#[test]
fn the_civil_service_changes_with_its_vacancies_and_back_on_the_same_curve() {
    let (w, _) = brazil();
    let (old, new) = (law("patronage"), law("merit_service"));
    let part = |r: &Rollout, l: u16| f64::from(r.part(l)) / f64::from(WHOLE);
    // The curve until 28 per mille are left, then a straight line; no month more than the last.
    let run_to = |r: &mut Rollout, from: u16, to: u16, months: u32| {
        let (had, mut last, mut n) = (part(r, from), WHOLE / 160 + 1, 0);
        while r.part(to) < WHOLE && n < months {
            let (before, tax) = (r.part(to), tax_collection(r, &w));
            setup().step(r, to, Fixed::ONE);
            n += 1;
            let moved = r.part(to) - before;
            assert!(moved > 0 && moved <= last + 1, "{n}: {moved} after {last}");
            last = moved;
            assert!((tax_collection(r, &w) - tax).abs() <= Fixed::ONE / 100);
            if part(r, from) > 0.029 {
                assert!((part(r, from) - had * left(n as i32)).abs() < 0.001, "{n}");
            }
        }
        n
    };
    let mut r = whole("patronage");
    let all = run_to(&mut r, old, new, u32::MAX);
    assert!((725..=735).contains(&all), "{all} months, not 61 years");
    // Repealed after 20 years: what the merit system had goes down the same curve.
    let mut r = whole("patronage");
    run_to(&mut r, old, new, 240);
    assert!((0.77..0.79).contains(&part(&r, new)));
    run_to(&mut r, new, old, u32::MAX);
    assert_eq!(r.parts, [(old, WHOLE)]);
}

#[test]
fn a_brake_slows_the_vacancies() {
    let new = law("merit_service");
    let (mut free, mut half) = (whole("patronage"), whole("patronage"));
    setup().step(&mut free, new, Fixed::ONE);
    setup().step(&mut half, new, Fixed::ONE / 2);
    assert!(half.part(new) > 0 && half.part(new) < free.part(new));
}

#[test]
fn a_law_repealed_half_way_only_undoes_what_it_had_done() {
    // A quarter of the reform done: a quarter of the time to undo it.
    let mut r = whole("great_estates");
    for _ in 0..21 {
        setup().step(&mut r, law("land_reform"), Fixed::ONE);
    }
    let done = r.part(law("land_reform"));
    assert!((249_000..=251_000).contains(&done), "{done}");
    let back = months(&mut r, "great_estates", Fixed::ONE);
    assert!((29..=31).contains(&back), "{back}");
}

#[test]
fn three_laws_at_once_end_under_the_last() {
    let mut r = whole("great_estates");
    for _ in 0..40 {
        setup().step(&mut r, law("land_reform"), Fixed::ONE);
    }
    for _ in 0..5 {
        setup().step(&mut r, law("collective_farming"), Fixed::ONE);
    }
    assert_eq!(r.parts.len(), 3);
    // Both entries are into the same law, at its term.
    assert!((43..=44).contains(&months(&mut r, "collective_farming", Fixed::ONE)));
}

/// Brazil with a land reform stopped at 43 % of the country.
fn stopped_reform() -> (GameWorld, usize) {
    let (mut w, c) = brazil();
    let g = group("land_tenure");
    let (old, reform) = (law("great_estates"), law("land_reform"));
    w.politics.laws[c][g] = Some(reform);
    let mut parts = vec![(old, WHOLE / 100 * 57), (reform, WHOLE / 100 * 43)];
    parts.sort_unstable();
    w.rollouts.running = vec![Rollout::new(c as u16, g as u16, reform, parts, TODAY)];
    // The economy reads the laws on the first of the month and when one changes: another subject's.
    let w = run(data(), &w, TODAY, LATER, &["free_trade"]);
    assert_eq!(
        w.politics.law_in_force(c, group("trade")),
        Some(law("free_trade"))
    );
    (w, c)
}

#[test]
fn a_law_changed_half_way_goes_on_from_the_mixture() {
    let (w, c) = stopped_reform();
    let g = group("land_tenure");
    let at = effects(&w, c).landowner_rent;
    let next = Date::new(1925, 1, 7);
    for (to, term) in [("collective_farming", 48), ("great_estates", 120)] {
        // The day of the change moves nothing.
        let day = run(data(), &w, LATER, next, &[to]);
        assert_eq!(day.politics.law_in_force(c, g), Some(law(to)));
        let (now, was) = (day.rollouts.of(c, g).unwrap(), w.rollouts.of(c, g).unwrap());
        assert_eq!((&now.parts, &now.start), (&was.parts, &was.parts), "{to}");
        // The curve goes on, with the day of the change marked.
        assert_eq!(now.curve[..now.curve.len() - 1], was.curve);
        let mark = now.curve.last().unwrap();
        assert_eq!((mark.date, mark.law), (now.since, law(to)));
        assert!(now.since >= LATER && now.since < next);
        assert_eq!(effects(&day, c).landowner_rent, at, "{to}");
        // The first month moves no more than a month of the term of the whole span of the laws.
        let month = run(data(), &day, next, Date::new(1925, 2, 3), &[]);
        let moved = (effects(&month, c).landowner_rent - at).abs();
        let e = bf_sim::politics::effect_index("landowner_rent").unwrap();
        let rents = ["great_estates", "land_reform", "collective_farming"]
            .map(|l| politics().law_effect(law(l).into(), e));
        let span = rents.iter().max().unwrap() - rents.iter().min().unwrap();
        let most = Fixed::from_ratio(i64::from(span), 1000 * term) + Fixed::from_raw(1);
        assert!(moved > Fixed::ZERO && moved <= most, "{to}: {moved:?}");
        // The parts add up every month to the end, and no month jumps.
        let read = read(&day, c, to);
        assert!(!read.forecast.is_empty());
        for parts in &read.forecast {
            assert_eq!(parts.iter().map(|q| q.1).sum::<u32>(), WHOLE);
        }
        assert_eq!(read.forecast.last().unwrap(), &vec![(law(to), WHOLE)]);
        let mut before = 0;
        for parts in &read.forecast {
            let part = parts.iter().find(|q| q.0 == law(to)).map_or(0, |q| q.1);
            let had = if before == 0 {
                w.rollouts.of(c, g).unwrap().part(law(to))
            } else {
                before
            };
            assert!(
                part > had && part - had <= WHOLE / term as u32 + 3,
                "{to}: {part}"
            );
            before = part;
        }
    }
}

fn read(w: &GameWorld, c: usize, to: &str) -> Reading {
    let scope = bf_sim::politics::Scope::Metropole;
    (setup().read(politics(), w, c, law(to), scope)).unwrap()
}

#[test]
fn the_reading_foretells_what_the_steps_do() {
    let (w, c) = stopped_reform();
    let seen = read(&w, c, "land_reform");
    assert!(seen.in_force);
    let mut r = w.rollouts.of(c, group("land_tenure")).unwrap().clone();
    assert_eq!(seen.parts, r.parts);
    for parts in &seen.forecast {
        setup().step(&mut r, law("land_reform"), seen.brakes.pace());
        assert_eq!(&r.parts, parts);
    }
    assert_eq!(seen.end, Reach::In(seen.forecast.len() as u32));
    let (Reach::In(half), Reach::In(end)) = (seen.half, seen.end) else {
        panic!("{:?} {:?}", seen.half, seen.end);
    };
    assert!(half < end);
    // The effect the screen shows is the one the economy reads.
    let e = bf_sim::politics::effect_index("landowner_rent").unwrap();
    let rent = seen.effects.iter().find(|x| x.effect == e).unwrap();
    assert_eq!(rent.today, effects(&w, c).landowner_rent);
    assert_eq!(rent.end, Fixed::ONE * 6 / 10);
    assert_eq!((rent.on_day, seen.since), (Some(rent.today), Some(TODAY)));
    // A brake let go never makes it later; one that takes a tenth of the pace is worth a month.
    for d in seen.delays {
        let Reach::In(n) = d.end else { panic!("{d:?}") };
        assert!(n <= end, "{d:?}");
        assert!(d.pace < Fixed::ONE || n == end, "{d:?}");
        assert!(d.pace > Fixed::ONE * 9 / 10 || n < end, "{d:?}");
    }
}

#[test]
fn a_law_not_asked_for_is_foretold_as_it_would_go() {
    let (w, c) = brazil();
    let seen = read(&w, c, "land_reform");
    assert!(!seen.in_force);
    assert_eq!(seen.parts, [(law("great_estates"), WHOLE)]);
    let day = run(data(), &w, TODAY, LATER, &["land_reform"]);
    let after = read(&day, c, "land_reform");
    assert!(after.in_force);
    assert_eq!(after.parts, seen.parts);
    let of = |r: &Reading| {
        r.effects
            .iter()
            .map(|x| (x.today, x.end))
            .collect::<Vec<_>>()
    };
    assert_eq!(of(&after), of(&seen));
    // The law in force and whole has nothing ahead; one that holds at once has no reading.
    let still = read(&w, c, "great_estates");
    assert!(still.forecast.is_empty() && still.end == Reach::Done);
    let free = politics()
        .groups
        .iter()
        .position(|g| g.key == "conscription")
        .unwrap();
    let l = politics().groups[free].laws[0];
    let scope = bf_sim::politics::Scope::Metropole;
    assert!(setup().read(politics(), &w, c, l, scope).is_none());
}

#[test]
fn with_no_servants_a_law_never_ends_and_the_reading_says_why() {
    let (mut w, c) = stopped_reform();
    for r in (w.econ.regions.iter_mut()).filter(|r| usize::from(r.market) == c) {
        r.pops[bf_sim::econ::prof::CIVIL_SERVANT].size = 0;
    }
    let seen = read(&w, c, "land_reform");
    assert_eq!((seen.half, seen.end), (Reach::Never, Reach::Never));
    assert!(seen.forecast.is_empty());
    for d in seen.delays {
        let freed = d.brake == Brake::Servants;
        assert_eq!(matches!(d.end, Reach::In(_)), freed, "{d:?}");
    }
}

#[test]
fn the_firsts_of_the_month_ahead() {
    let day = Date::new(1925, 11, 15);
    assert_eq!(first_in(day, 1), Date::new(1925, 12, 1));
    assert_eq!(first_in(day, 2), Date::new(1926, 1, 1));
    assert_eq!(first_in(day, 26), Date::new(1928, 1, 1));
}

#[test]
fn a_slower_pace_takes_longer_and_none_stops_it() {
    let half = Fixed::ONE / 2;
    let n = months(&mut whole("great_estates"), "land_reform", half);
    assert!((167..=168).contains(&n), "{n}");
    let mut r = whole("great_estates");
    setup().step(&mut r, law("land_reform"), Fixed::ZERO);
    assert_eq!(r, whole("great_estates"));
}

#[test]
fn off_a_law_holds_the_next_day_and_nothing_is_kept() {
    let (w, c) = brazil();
    let after = run(off(), &w, TODAY, LATER, &["land_reform"]);
    assert!(after.rollouts.is_empty());
    assert_eq!(effects(&after, c).landowner_rent, Fixed::ONE * 6 / 10);
}

#[test]
fn on_and_no_law_changed_the_world_is_the_same() {
    let (w, _) = brazil();
    let (a, b) = (
        run(off(), &w, TODAY, MARCH, &[]),
        run(data(), &w, TODAY, MARCH, &[]),
    );
    assert_eq!(hash_of(&a), hash_of(&b));
}

#[test]
fn on_the_rent_moves_by_the_month_and_never_by_a_step() {
    let (w, c) = brazil();
    let before = effects(&w, c).landowner_rent;
    let day = run(data(), &w, TODAY, LATER, &["land_reform"]);
    let held = day.politics.law_in_force(c, group("land_tenure"));
    assert_eq!(held, Some(law("land_reform")));
    assert_eq!(effects(&day, c).landowner_rent, before);
    let two = run(data(), &day, LATER, MARCH, &[]);
    let r = two.rollouts.of(c, group("land_tenure")).unwrap();
    let done = r.part(law("land_reform"));
    assert!(done > 0 && done <= 2 * (WHOLE / 84 + 1), "{done}");
    // No month is more than 5 % of the way from 1.3 to 0.6.
    let moved = before - effects(&two, c).landowner_rent;
    let all = before - Fixed::ONE * 6 / 10;
    assert!(moved > Fixed::ZERO && moved <= all / 20 * 2, "{moved:?}");
}

#[test]
fn what_is_not_the_part_of_the_state_holds_at_once() {
    let (w, c) = brazil();
    let (on, plain) = (
        run(data(), &w, TODAY, LATER, &["planned_economy"]),
        run(off(), &w, TODAY, LATER, &["planned_economy"]),
    );
    let (a, b) = (effects(&on, c), effects(&plain, c));
    assert_eq!(a.state_ownership, effects(&w, c).state_ownership);
    assert!(b.state_ownership > a.state_ownership);
    assert_eq!(a.foreign_investment, b.foreign_investment);
    assert_eq!(a.research_priority, b.research_priority);
}

#[test]
fn the_treasury_gets_the_sum_of_the_parts() {
    // Half under a mixed economy (0.25 of the profit, 0.5 of it to the treasury), half planned
    // (0.95, all of it): 0.5 × 0.125 + 0.5 × 0.95 of the profit.
    let (mut w, c) = brazil();
    let g = group("ownership");
    let (a, b) = (law("mixed_economy"), law("planned_economy"));
    w.politics.laws[c][g] = Some(b);
    w.rollouts.running = vec![Rollout::new(
        c as u16,
        g as u16,
        b,
        vec![(a, WHOLE / 2), (b, WHOLE / 2)],
        TODAY,
    )];
    let read = |key: &str| {
        let e = bf_sim::politics::effect_index(key).unwrap();
        let scope = bf_sim::politics::Scope::Metropole;
        (setup().effect(politics(), &w.rollouts, c, &w.politics.laws[c], scope, e)).unwrap()
    };
    let got = read("state_ownership") * read("state_profit_to_treasury");
    let want = Fixed::ONE * 5375 / 10_000;
    // A thousandth, for the rounding of the two.
    assert!((got - want).abs() <= Fixed::ONE / 1000, "{got:?}");
    let e = bf_sim::politics::effect_index("landowner_rent").unwrap();
    let scope = bf_sim::politics::Scope::Metropole;
    assert_eq!(
        setup().effect(politics(), &w.rollouts, c, &w.politics.laws[c], scope, e),
        None
    );
}

#[test]
fn each_brake_alone_slows_and_none_hurries() {
    let (w, c) = brazil();
    let g = group("land_tenure");
    let mut w = run(data(), &w, TODAY, LATER, &["land_reform"]);
    let old = usize::from(law("great_estates"));
    // Nobody against, and a treasury in cash.
    w.politics.clout[c].fill(0);
    w.econ.markets[c].treasury = w.econ.markets[c].budget.revenue_avg * 100;
    let pace = |w: &GameWorld| setup().pace(politics(), w, w.rollouts.of(c, g).unwrap());
    let free = pace(&w);
    assert!(free > Fixed::ZERO && free <= Fixed::ONE);

    let mut short = w.clone();
    for r in (short.econ.regions.iter_mut()).filter(|r| usize::from(r.market) == c) {
        r.pops[bf_sim::econ::prof::CIVIL_SERVANT].size /= 2;
    }
    assert!(pace(&short) < free);

    let mut broke = w.clone();
    broke.econ.markets[c].treasury = Fixed::ZERO;
    assert!(pay_share(&broke.econ.markets[c]) < Fixed::ONE);
    assert!(pace(&broke) < free);

    // All the clout to the group that most wants the estates back.
    let mut against = w.clone();
    let strongest = (0..politics().interest_groups.len())
        .max_by_key(|&i| {
            let mut x = w.clone();
            x.politics.clout[c][i] = 1000;
            backing(politics(), &x.politics, c, old)
        })
        .unwrap();
    against.politics.clout[c][strongest] = 1000;
    assert!(backing(politics(), &against.politics, c, old) > 0);
    assert_eq!(pace(&against), free / 2);
}

#[test]
fn repealed_before_the_first_month_nothing_stays() {
    let (w, c) = brazil();
    let day = run(data(), &w, TODAY, LATER, &["land_reform"]);
    assert!(day.rollouts.of(c, group("land_tenure")).is_some());
    let back = run(
        data(),
        &day,
        LATER,
        Date::new(1925, 1, 7),
        &["great_estates"],
    );
    assert!(back.rollouts.is_empty());
    assert_eq!(effects(&back, c), effects(&w, c));
}

#[test]
fn a_repeal_goes_on_from_where_it_was() {
    let (w, c) = brazil();
    let two = run(data(), &w, TODAY, MARCH, &["land_reform"]);
    let at = effects(&two, c).landowner_rent;
    let back = run(
        data(),
        &two,
        MARCH,
        Date::new(1925, 3, 5),
        &["great_estates"],
    );
    assert_eq!(effects(&back, c).landowner_rent, at);
    // What two months did is undone in three (120 months against 84), or in twice that while the
    // interest groups back the reform; the unpaid servants of a bad month add a little.
    let (g, reform) = (group("land_tenure"), law("land_reform"));
    let part = |w: &GameWorld| w.rollouts.of(c, g).map_or(0, |r| r.part(reform));
    let (mut end, mut day, mut n) = (back, Date::new(1925, 3, 5), 0);
    while !end.rollouts.is_empty() {
        let before = part(&end);
        let next = Date::new(1925, 4 + n, 3);
        end = run(data(), &end, day, next, &[]);
        assert!(part(&end) < before, "month {n}");
        (day, n) = (next, n + 1);
        assert!(n <= 8, "{} left", part(&end));
    }
    assert!(n >= 2, "{n}");
    assert!(end.rollouts.is_empty());
    assert_eq!(effects(&end, c), effects(&w, c));
}

#[test]
fn a_new_country_takes_the_law_as_far_as_it_holds() {
    let (w, c) = brazil();
    let mut s = run(data(), &w, TODAY, MARCH, &["land_reform"]).rollouts;
    let g = group("land_tenure");
    let parts = s.of(c, g).unwrap().parts.clone();
    let born = Date::new(1925, 3, 9);
    s.copy(c, 0, born);
    assert_eq!(s.of(0, g).unwrap().parts, parts);
    assert_eq!(s.of(c, g).unwrap().parts, parts);
    let new = s.of(0, g).unwrap();
    assert_eq!((new.since, &new.start, new.curve.len()), (born, &parts, 1));
    assert_eq!(
        (new.curve[0].date, new.curve[0].law),
        (born, law("land_reform"))
    );
    // Born again of a country with everything whole, it has nothing on its way.
    s.copy(1, 0, born);
    assert!(s.of(0, g).is_none());
}

#[test]
fn the_curve_has_a_point_a_quarter_and_never_more_than_its_ceiling() {
    let (w, c) = brazil();
    let w = run(data(), &w, TODAY, Date::new(1925, 7, 3), &["land_reform"]);
    let r = w.rollouts.of(c, group("land_tenure")).unwrap();
    let dates: Vec<Date> = r.curve.iter().map(|q| q.date).collect();
    let quarters = [Date::new(1925, 4, 1), Date::new(1925, 7, 1)];
    assert_eq!(dates, [&[r.since], &quarters[..]].concat());
    for q in &r.curve {
        assert_eq!(q.parts.iter().map(|x| x.1).sum::<u16>(), 1000);
        assert_eq!(q.law, law("land_reform"));
    }
    // Three hundred laws a day apart, back and forth.
    let mut state = w.rollouts.clone();
    let g = group("land_tenure") as u16;
    let (a, b) = (law("land_reform"), law("collective_farming"));
    let days = (1..=300).map(|n| Date::from_days(Date::new(1925, 7, 3).to_days() + n));
    for (n, day) in days.enumerate() {
        let change = if n % 2 == 0 { (a, b) } else { (b, a) };
        setup().enacted(&mut state, c as u16, g, change, day);
    }
    let r = state.of(c, g.into()).unwrap();
    assert_eq!(r.curve.len(), POINTS);
    assert!(r.curve.is_sorted_by_key(|q| q.date) && r.curve[0].date > Date::new(1925, 7, 3));
}

#[test]
fn a_save_on_the_way_goes_on_the_same() {
    let (w, _) = brazil();
    let two = run(data(), &w, TODAY, MARCH, &["land_reform"]);
    let next = Date::new(1925, 3, 5);
    let changed = run(data(), &two, MARCH, next, &["collective_farming"]);
    // Half way, and just after a change of law.
    for (at, w) in [(MARCH, two), (next, changed)] {
        assert!(!w.rollouts.is_empty());
        let open = decode_world(&encode_world(&w, None).unwrap()).unwrap();
        assert_eq!(hash_of(&open), hash_of(&w));
        assert_eq!(open.rollouts, w.rollouts);
        let end = Date::new(1925, 4, 3);
        assert_eq!(
            hash_of(&run(data(), &open, at, end, &[])),
            hash_of(&run(data(), &w, at, end, &[]))
        );
    }
}

/// The tax on consumption is what the ceilings of the tax law cut from the income's. Another law,
/// or one on its way read again each month, cuts nothing and ends nothing.
#[test]
fn a_law_that_is_not_of_taxes_leaves_the_tax_on_consumption() {
    let (w, c) = brazil();
    let rates = |w: &GameWorld| {
        let b = &w.econ.markets[c].budget;
        (b.tax_rates, b.indirect_rate)
    };
    let before = rates(&w);
    assert!(before.1 > Fixed::ZERO, "Brazil has no tax on consumption");
    for (d, law) in [
        (off(), "free_trade"),
        (off(), "land_reform"),
        (data(), "land_reform"),
    ] {
        let after = run(d, &w, TODAY, MARCH, &[law]);
        assert_eq!(rates(&after), before, "{law}");
    }
}

/// Rates fixed by hand over the ceilings: what was cut stays on consumption past the new year.
#[test]
fn rates_fixed_by_hand_keep_their_tax_on_consumption_in_january() {
    let (w, c) = brazil();
    let mut s = Session::new(w, 1925, TODAY, 7, Some(off().rules()));
    s.submit(GameCommand::SetTaxRates {
        tag: "BRA".into(),
        rates: Some([300; 3]),
    });
    s.sim.run_until(LATER);
    let budget = |s: &Session| s.world().econ.markets[c].budget.clone();
    let fixed = budget(&s);
    assert!(!fixed.tax_auto && fixed.indirect_rate > Fixed::ZERO);
    s.sim.run_until(Date::new(1926, 1, 20));
    let next = budget(&s);
    assert_eq!(
        (next.tax_rates, next.indirect_rate),
        (fixed.tax_rates, fixed.indirect_rate)
    );
}

/// One class raised by a point, by hand, from the taxes of the rule: Brazil collects no less.
#[test]
fn a_class_raised_by_a_point_does_not_lower_what_brazil_collects() {
    use bf_sim::econ::public::whole_rates;
    let (w, c) = brazil();
    let m = &w.econ.markets[c];
    assert!(m.budget.tax_auto && m.budget.indirect_rate > Fixed::ZERO);
    let whole = whole_rates(&m.budget, m.laws.effects[0].tax_caps).map(|r| r.raw() as u16);
    let collected = |rates: Option<[u16; 3]>| {
        let mut s = Session::new(w.clone(), 1925, TODAY, 7, Some(off().rules()));
        if let Some(r) = rates {
            s.submit(GameCommand::SetTaxRates {
                tag: "BRA".into(),
                rates: Some(r),
            });
        }
        s.sim.run_until(Date::new(1925, 2, 10));
        s.world().econ.markets[c].budget.revenue
    };
    let before = collected(None);
    assert_eq!(collected(Some(whole)), before, "the same taxes, by hand");
    for class in 0..3 {
        let mut r = whole;
        r[class] += 10;
        assert!(collected(Some(r)) >= before, "class {class}");
    }
}

/// A campaign played without the rule and opened with it, both under the rules of the player's own
/// game: the laws already in force hold whole, and nothing jumps, New Year's Day included. A law
/// changed from there on starts from the whole of the one before.
#[test]
fn a_campaign_saved_without_the_rule_opens_with_its_laws_whole() {
    let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let play = GameData::profile(&data_dir, "play").unwrap();
    let names: Vec<&str> = play.split(',').collect();
    assert!(names.contains(&"laws_take_hold"));
    let before: Vec<&str> = (names.into_iter())
        .filter(|&n| n != "laws_take_hold")
        .collect();
    let (with, without) = (load(&play), load(&before.join(",")));

    // From the first day under `play`: it opens with a world of its own (more markets).
    let w = run(&without, &without.new_world(), START, TODAY, &[]);
    let c = (w.countries.iter()).position(|(_, c)| c.tag == "BRA");
    let c = c.unwrap();
    let asked = ["land_reform", "planned_economy", "merit_service"];
    let saved = run(&without, &w, TODAY, LATER, &asked);
    for key in asked {
        let g = usize::from(politics().laws[usize::from(law(key))].group);
        assert_eq!(saved.politics.law_in_force(c, g), Some(law(key)));
    }
    let open = decode_world(&encode_world(&saved, None).unwrap()).unwrap();
    assert!(open.rollouts.is_empty());

    // The same world day by day, past two first days of the month.
    let (a, b) = (
        run(&without, &open, LATER, MARCH, &[]),
        run(&with, &open, LATER, MARCH, &[]),
    );
    assert_eq!(effects(&b, c), effects(&saved, c));
    assert_eq!(hash_of(&a), hash_of(&b));

    // Past New Year's Day, when every country's laws and taxes are read again.
    let new_year = |d: &GameData| run(d, &open, LATER, Date::new(1926, 1, 3), &[]);
    let (a, b) = (new_year(&without), new_year(&with));
    assert_eq!(effects(&b, c), effects(&saved, c));
    assert_eq!(effects(&b, c), effects(&a, c));
    assert_eq!(b.politics.taxes[c], a.politics.taxes[c]);
    for key in asked {
        let g = usize::from(politics().laws[usize::from(law(key))].group);
        assert!(b.rollouts.of(c, g).is_none(), "{key}");
    }

    let undone = run(
        &with,
        &open,
        LATER,
        Date::new(1925, 1, 7),
        &["great_estates"],
    );
    let r = undone.rollouts.of(c, group("land_tenure")).unwrap();
    assert_eq!(r.part(law("land_reform")), WHOLE);
    assert_eq!(
        effects(&undone, c).landowner_rent,
        effects(&saved, c).landowner_rent
    );
}
