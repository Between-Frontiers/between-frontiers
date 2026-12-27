//! Strikes in peace (switch `peace_strikes`, docs/politics.pt-BR.md, "Greve em paz") on the real
//! scenario: the United Kingdom, its tension put at the mark, stops, answers and goes back.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::save_format::{decode_world, encode_world};
use bf_sim::strikes::{self, StrikeAnswer, Unrest, Walkout};
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        GameData::load_with(&root, "peace_strikes").unwrap_or_else(|e| panic!("{e}"))
    })
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// The United Kingdom, played or not, on 2 February 1925 with this tension, a month already read.
fn at(tension: u16, played: bool) -> (Session, usize) {
    let d = data();
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    if played {
        s.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    }
    s.sim.run_until(Date::new(1925, 2, 1));
    let mut w = s.world().clone();
    let gbr = index(&w, "GBR");
    w.strikes.countries[gbr].tension = tension;
    let mut s = Session::new(w, 1925, Date::new(1925, 2, 1), 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 2, 3));
    (s, gbr)
}

fn unrest(s: &Session, c: usize) -> &Unrest {
    &s.world().strikes.countries[c]
}

fn walkout(s: &Session, c: usize) -> &Walkout {
    unrest(s, c).walkout.as_ref().expect("a strike")
}

fn answer(s: &mut Session, answer: StrikeAnswer) {
    s.submit(GameCommand::AnswerStrike {
        tag: "GBR".into(),
        answer,
    });
}

/// Runs week by week until the strike ends, and gives the weeks it took.
fn until_over(s: &mut Session, c: usize) -> u16 {
    let mut d = Date::new(1925, 2, 3);
    for week in 0..80 {
        if unrest(s, c).walkout.is_none() {
            return week;
        }
        d = Date::from_days(d.to_days() + 7);
        s.sim.run_until(d);
    }
    panic!("the strike did not end");
}

#[test]
fn off_nothing_is_kept_and_nobody_stops() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let d = GameData::load_with(&root, "").unwrap();
    assert!(!d.switches.peace_strikes && d.rules().strikes.is_none());
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::AnswerStrike {
        tag: "GBR".into(),
        answer: StrikeAnswer::Concede,
    });
    s.sim.run_until(Date::new(1925, 2, 15));
    assert!(s.world().strikes.is_empty());
}

#[test]
fn past_the_mark_a_sector_stops_and_its_plants_run_short() {
    let (calm, c) = at(0, true);
    assert!(unrest(&calm, c).walkout.is_none());
    let (s, _) = at(700, true);
    let w = walkout(&s, c);
    assert!(!w.general() && w.answer.is_none());
    let setup = data().rules().strikes.unwrap();
    let out = |s: &Session| strikes::sectors(&setup, s.world(), c);
    let (now, before) = (out(&s), out(&calm));
    for (i, (n, b)) in now.iter().zip(&before).enumerate() {
        let stopped = w.sectors.iter().any(|x| usize::from(x.sector) == i);
        if stopped {
            assert!(n.hands < b.hands.mul_ratio(3, 4), "sector {i}: {n:?} {b:?}");
            assert!(n.value_added < b.value_added, "sector {i}");
        } else {
            assert_eq!(n.hands, b.hands, "sector {i}");
        }
    }
    // The strikers keep their jobs.
    let jobs = |s: &Session| -> i64 {
        let regions = &s.world().econ.regions;
        regions
            .iter()
            .filter(|r| usize::from(r.market) == c)
            .flat_map(|r| r.pops.iter().map(|p| p.employed))
            .sum()
    };
    assert_eq!(jobs(&s), jobs(&calm));
    // Further up, the strike is general.
    let (s, _) = at(1000, true);
    assert!(walkout(&s, c).general());
}

#[test]
fn the_player_answers_and_each_answer_ends_it_its_own_way() {
    let rules = &data().rules().strikes.unwrap().rules;
    let mut weeks = Vec::new();
    for a in [
        StrikeAnswer::Concede,
        StrikeAnswer::Wait,
        StrikeAnswer::Repress,
    ] {
        let (mut s, c) = at(700, true);
        let setup = data().rules().strikes.unwrap();
        assert!(strikes::costs(&setup, s.world(), c).is_some());
        answer(&mut s, a);
        weeks.push(until_over(&mut s, c));
        let u = unrest(&s, c);
        assert_eq!(u.ended.len(), 1);
        assert_eq!(u.ended[0].answer, Some(a));
        assert!(u.ended[0].lost > Fixed::ZERO);
        assert!(u.rest > 0, "no other for a while");
        assert_eq!(u.raises.is_empty(), a != StrikeAnswer::Concede);
        assert_eq!(u.dent.0 > 0, a != StrikeAnswer::Wait);
        assert_eq!(u.grudge.0 > 0, a == StrikeAnswer::Repress);
        assert!(u.tension <= rules.answers.after.1);
        // Everybody is back.
        let w = s.world();
        assert!((0..8).all(|x| w.strikes.stopped(c, x) == 0));
    }
    assert!(weeks[0] < weeks[1] && weeks[2] < weeks[1], "{weeks:?}");
}

#[test]
fn silence_waits_and_the_ai_answers_by_itself() {
    let (mut s, c) = at(700, true);
    s.sim.run_until(Date::new(1925, 2, 10));
    assert_eq!(walkout(&s, c).answer, None);
    until_over(&mut s, c);
    assert_eq!(unrest(&s, c).ended[0].answer, Some(StrikeAnswer::Wait));

    let (mut s, c) = at(700, false);
    s.sim.run_until(Date::new(1925, 2, 17));
    let u = unrest(&s, c);
    assert!(u.walkout.as_ref().is_none_or(|w| w.answer.is_some()));
}

#[test]
fn a_raise_moves_income_from_the_owners_to_the_workers() {
    let (mut s, c) = at(700, true);
    let sector = usize::from(walkout(&s, c).sectors[0].sector);
    answer(&mut s, StrikeAnswer::Concede);
    let setup = data().rules().strikes.unwrap();
    let share = |s: &Session| {
        let x = strikes::sectors(&setup, s.world(), c)[sector];
        x.wages / x.value_added
    };
    let before = share(&s);
    s.sim.run_until(Date::new(1925, 2, 24));
    let after = share(&s);
    assert!(after > before, "{before} {after}");
}

#[test]
fn a_strike_survives_a_save() {
    let (s, c) = at(700, true);
    walkout(&s, c);
    let b = encode_world(s.world(), None).unwrap();
    let back = decode_world(&b).unwrap();
    assert_eq!(back.strikes, s.world().strikes);
    assert_eq!(encode_world(&back, None).unwrap(), b);
}
