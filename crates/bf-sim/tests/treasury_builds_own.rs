//! What the treasury pays for is the state's (`Switches::treasury_builds_own`,
//! docs/economy.pt-BR.md, "O que o Tesouro paga é do Estado"), on the real scenario: a railway the
//! rule builds becomes a state level, a fund's stays the owners', and a state level that loses
//! money closes only in a country nobody plays.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::state::Project;
use bf_sim::game::{GameCommand, GameWorld, Session};
use laplace_schelling::{Date, Fixed};

fn session(on: bool, until: Date) -> (GameData, Session) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.fixed_methods = true;
    d.switches.gradual_switches = true;
    d.switches.switch_by_level = true;
    d.switches.state_industry = true;
    d.switches.state_levels_obey = true;
    d.switches.treasury_builds_own = on;
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "FRA".into() });
    s.sim.run_until(until);
    (d, s)
}

fn country(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// The first region of `tag`.
fn home(w: &GameWorld, tag: &str) -> usize {
    let mi = country(w, tag);
    let here = |r: &bf_sim::econ::Region| usize::from(r.market) == mi;
    w.econ.regions.iter().position(here).unwrap()
}

/// The state's levels of `key` in Switzerland's first region after a work of that kind, nearly
/// done and paid by the treasury or by the fund, comes out of the queue.
fn after_a_work(on: bool, key: &str, public: bool) -> i64 {
    // Friday: the queue moves on Monday the 5th.
    let (d, mut s) = session(on, Date::new(1925, 1, 2));
    let kind = d.catalogue.building(key).unwrap() as u16;
    let ri = home(s.world(), "CHE");
    let mi = country(s.world(), "CHE");
    assert_eq!(s.world().industry.state_level(ri, kind), 0);
    let work = Project {
        region: ri as u32,
        kind,
        method: 0,
        public,
        points: Fixed::from_int(10),
        left: Fixed::from_ratio(1, 1000),
        unpaid: None,
    };
    s.sim.world_mut().econ.markets[mi].queue.insert(0, work);
    let before = s.world().econ.regions[ri].levels_of(kind);
    s.sim.run_until(Date::new(1925, 1, 6));
    let w = s.world();
    assert_eq!(w.econ.regions[ri].levels_of(kind), before + 1, "{key}");
    w.industry.state_level(ri, kind)
}

#[test]
fn what_the_treasury_pays_for_is_the_states() {
    assert_eq!(after_a_work(true, "railway", true), 1);
    assert_eq!(after_a_work(false, "railway", true), 0);
    // The fund's work is the owners', and a school was public already.
    assert_eq!(after_a_work(true, "railway", false), 0);
    assert_eq!(after_a_work(true, "school", true), 0);
}

/// A losing plant of `tag` whose every level but `private` is the state's, on the day the losing
/// plants close: levels before and after, and the state's before and after.
fn closing(tag: &str, private: i64) -> ((i64, i64), (i64, i64)) {
    // Sunday 8 February: no market that day.
    let (d, mut s) = session(true, Date::new(1925, 2, 8));
    let mi = country(s.world(), tag);
    let w = s.sim.world_mut();
    let (ri, kind) = (w.econ.regions.iter().enumerate())
        .filter(|(_, r)| usize::from(r.market) == mi)
        .find_map(|(ri, r)| {
            let alone = |k: u16| r.plants.iter().filter(|p| p.kind == k).count() == 1;
            let p = r.plants.iter().find(|p| {
                let b = &d.catalogue.buildings[usize::from(p.kind)];
                p.levels >= 20 && bf_sim::econ::industry::state_builds(b) && alone(p.kind)
            })?;
            Some((ri, p.kind))
        })
        .expect("a region with a plant of twenty levels");
    let before = w.econ.regions[ri].levels_of(kind);
    let own = before - private;
    let had = w.industry.state_level(ri, kind);
    w.industry.add_state_level(ri, kind, own - had);
    w.econ.regions[ri].plant_mut(kind).losing_weeks = 60;
    s.sim.step();
    let w = s.world();
    let after = w.econ.regions[ri].levels_of(kind);
    ((before, after), (own, w.industry.state_level(ri, kind)))
}

#[test]
fn a_losing_state_level_closes_only_where_nobody_plays() {
    // Played: with none of the owners' nothing closes, and of their two levels one goes this month.
    let ((before, after), _) = closing("FRA", 0);
    assert_eq!(after, before);
    let ((before, after), (own, left)) = closing("FRA", 2);
    assert_eq!((after, left), (before - 1, own));
    // Not played: a tenth goes, and the state owns no more than what stands.
    let ((before, after), (own, left)) = closing("GER", 0);
    assert_eq!((own, after), (before, before - before / 10));
    assert_eq!(left, after);
    // The owners' go first.
    let ((before, after), (own, left)) = closing("GER", 1);
    let shut = before / 10;
    assert_eq!((after, left), (before - shut, own.min(before - shut)));
}
