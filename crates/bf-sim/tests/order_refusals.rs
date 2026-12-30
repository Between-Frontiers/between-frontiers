//! A work or a line the state may not start is refused at the click, with the reason of the check
//! that would have queued it, and the world stays as it was.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::refusal::{LineRefusal, Refused, WorkRefusal};
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

fn session(day: Date) -> (GameData, Session) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let names = GameData::profile(&root.join("data"), "play").expect("the play profile");
    let data = GameData::load_with(&root, &names).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 7, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "USA".into() });
    while s.clock().date < day {
        s.sim.step();
    }
    (data, s)
}

/// Regions of the country and, second, of another.
fn regions(s: &Session) -> (Vec<u32>, u32) {
    let w = s.world();
    let ci = w.countries.iter().position(|(_, c)| c.tag == "USA");
    let ci = ci.expect("the United States");
    let mine = |r: &bf_sim::econ::Region| usize::from(r.market) == ci;
    let all = || w.econ.regions.iter().enumerate();
    let own = all().filter(|(_, r)| mine(r)).map(|(i, _)| i as u32);
    let other = all().find(|(_, r)| !mine(r)).expect("another country").0;
    (own.collect(), other as u32)
}

#[test]
fn a_work_refused_says_why_and_changes_nothing() {
    let (data, mut s) = session(Date::new(1925, 1, 1));
    let cat = &data.catalogue;
    let (mine, abroad) = regions(&s);
    let kind = |key: &str| cat.building(key).expect(key) as u16;
    let work = |region, kind| GameCommand::AddWork {
        tag: "USA".into(),
        region,
        kind,
    };
    let before = s.state_hash();
    let port = kind("port");
    let inland = (mine.iter().copied())
        .find(|r| {
            let state = s.world().econ.regions[*r as usize].state;
            cat.lacks_coast(usize::from(port), state)
        })
        .expect("a state without a coast");
    s.submit(work(inland, port));
    s.submit(work(abroad, kind("railway")));
    let whys: Vec<WorkRefusal> = (s.take_refused().into_iter())
        .map(|r| match r {
            Refused::Work { why, .. } => why,
            Refused::Line { .. } => panic!("no line was asked for"),
        })
        .collect();
    assert_eq!(whys, [WorkRefusal::NoCoast, WorkRefusal::Foreign]);
    assert!(s.take_refused().is_empty(), "told once");
    assert_eq!(s.state_hash(), before);

    // One it takes is refused by nobody.
    s.submit(work(mine[0], kind("railway")));
    assert!(s.take_refused().is_empty());
    assert_ne!(s.state_hash(), before);
}

#[test]
fn a_line_refused_says_why_and_is_not_asked_for() {
    let (_data, mut s) = session(Date::new(1925, 1, 7));
    let (mine, abroad) = regions(&s);
    // Two states of the country that touch and have no line between them, the lower index first.
    let w = s.world();
    assert!(w.power_lines.opened, "the first week opens the lines");
    let all = &w.power_lines.lines;
    let ours = all.iter().filter(|l| mine.contains(&l.a)).count();
    println!("lines: {} in the world, {ours} of the country", all.len());
    let bare = |a: u32, b: u32| !all.iter().any(|l| (l.a, l.b) == (a, b));
    let near = |a: u32| w.econ.regions[a as usize].neighbours.iter().copied();
    let (a, b) = (mine.iter())
        .flat_map(|&a| near(a).map(move |b| (a, b)))
        .find(|&(a, b)| a < b && mine.contains(&b) && bare(a, b))
        .expect("two states that touch");
    let build = |a, b, class| GameCommand::BuildLine {
        tag: "USA".into(),
        a,
        b,
        class,
        circuits: 1,
    };
    let whys = |s: &mut Session| -> Vec<LineRefusal> {
        let all = s.take_refused().into_iter();
        all.map(|r| match r {
            Refused::Line { why, .. } => why,
            Refused::Work { .. } => panic!("no work was asked for"),
        })
        .collect()
    };
    // The strongest class, which nobody knows how to string in 1925; and a state far away.
    s.submit(build(a, b, 2));
    s.submit(build(a, abroad, 0));
    assert_eq!(whys(&mut s), [LineRefusal::Unknown, LineRefusal::Apart]);
    assert!(s.world().power_lines.requests.is_empty());

    s.submit(build(a, b, 0));
    assert!(whys(&mut s).is_empty());
    s.sim.step();
    let works = &s.world().power_lines.works;
    assert!(works.iter().any(|w| (w.a, w.b) == (a, b)));
    s.submit(build(a, b, 0));
    assert_eq!(whys(&mut s), [LineRefusal::Underway]);
}
