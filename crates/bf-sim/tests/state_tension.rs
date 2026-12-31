//! `Switches::state_tension` (`tension`, docs/politics.pt-BR.md, "Tensão por estado") on the real
//! scenario.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::Session;
use bf_sim::save_format;
use bf_sim::tension::{self, Cause, TensionSetup};
use laplace_schelling::Date;
use laplace_schelling::hash::hash_of;

fn load(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.state_tension = on;
    d
}

fn session(d: &GameData, until: Date) -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.sim.run_until(until);
    s
}

fn setup(d: &GameData) -> std::sync::Arc<TensionSetup> {
    d.rules().tension.clone().expect("the rules in tension.ron")
}

fn index(s: &Session, tag: &str) -> u16 {
    (s.world().countries.iter().position(|(_, c)| c.tag == tag)).expect("in the world") as u16
}

#[test]
fn it_measures_every_state_and_changes_nothing_else() {
    let until = Date::new(1925, 6, 1);
    let off = session(&load(false), until);
    assert!(off.world().tension.is_empty());
    let d = load(true);
    let on = session(&d, until);
    let states = &on.world().tension.states;
    assert!(states.is_sorted_by_key(|t| (t.country, t.state)));
    let held: std::collections::BTreeSet<(u16, u16)> = (on.world().econ.regions.iter())
        .filter(|r| !r.colony && r.population() > 0)
        .map(|r| (r.market, r.state))
        .collect();
    assert_eq!(states.len(), held.len());
    assert!(states.iter().any(|t| t.value > 0));
    // Without the reading, the two worlds are one.
    let mut bare = on.world().clone();
    bare.tension = Default::default();
    assert_eq!(hash_of(&bare), hash_of(off.world()));
}

#[test]
fn the_opening_and_the_colonies_are_read() {
    let mut d = load(true);
    // The colonial units exist only with the movements that measure them.
    d.switches.independence = true;
    let s = session(&d, Date::new(1925, 1, 1));
    assert!(
        s.world().tension.is_empty(),
        "nothing reckoned on the first day"
    );
    let set = setup(&d);
    let china = tension::reading(&set, s.world(), index(&s, "CHN"));
    assert!(!china.is_empty());
    assert!(china.iter().any(|r| r.target > 0 && !r.causes.is_empty()));
    assert!(china.iter().all(|r| r.people > 0 && r.unit.is_none()));

    let s = session(&d, Date::new(1926, 2, 1));
    let dutch = tension::reading(&set, s.world(), index(&s, "NLD"));
    assert!(
        dutch.iter().any(|r| r.unit.is_some()),
        "the colonies are there"
    );
    assert!(dutch.iter().any(|r| r.unit.is_none()), "and the metropole");
}

#[test]
fn a_hungry_state_goes_up_and_says_why() {
    let d = load(true);
    let mut s = session(&d, Date::new(1925, 2, 1));
    let set = setup(&d);
    let china = index(&s, "CHN");
    let state = s
        .world()
        .tension
        .states
        .iter()
        .find(|t| t.country == china)
        .unwrap()
        .state;
    {
        let w = s.sim.world_mut();
        w.politics.legitimacy[usize::from(china)] = 0;
        for r in w.econ.regions.iter_mut().filter(|r| r.state == state) {
            for p in &mut r.pops {
                p.satisfaction = Default::default();
            }
        }
        for t in &mut w.tension.states {
            t.value = 0;
        }
    }
    let next = tension::month(&set, s.world());
    let t = next.of(china, state).unwrap();
    let hunger = t.causes().into_iter().find(|c| c.0 == Cause::Hunger);
    assert_eq!(hunger, Some((Cause::Hunger, 200)));
    assert_eq!(
        t.value,
        tension::next(&set.rules, 0, t.target()),
        "one month of the way"
    );
    // An uprising next door is felt.
    let near = set.neighbours[&state]
        .iter()
        .find(|&&n| next.of(china, n).is_some());
    let near = *near.expect("a neighbour in China");
    {
        let w = s.sim.world_mut();
        for t in w.tension.states.iter_mut().filter(|t| t.state == near) {
            t.value = 1000;
        }
    }
    let after = tension::month(&set, s.world());
    let felt = after.of(china, state).unwrap().causes();
    assert!(felt.contains(&(Cause::Neighbours, 100)), "{felt:?}");
}

#[test]
fn a_save_keeps_it() {
    let d = load(true);
    let s = session(&d, Date::new(1925, 4, 1));
    let bytes = save_format::encode_world(s.world(), None).unwrap();
    let back = save_format::decode_world(&bytes).unwrap();
    assert_eq!(back.tension, s.world().tension);
}
