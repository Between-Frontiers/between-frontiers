//! The state's own levels obey the government under any ownership law
//! (`Switches::state_levels_obey`, docs/economy.pt-BR.md, "O governo manda no método do que é
//! dele"), on the real scenario: under laissez-faire an order moves as many levels as the state
//! owns and no more, the treasury pays for them, a state of the country with none is refused, and
//! handing the order back leaves the levels to the owners.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::industry::{may_fix, state_order};
use bf_sim::econ::refusal::Refused;
use bf_sim::econ::yearly::{
    MethodSwitches, StateOrderReading, SwitchRule, read_state_order, switch_month,
};
use bf_sim::game::{GameCommand, GameWorld, Session};
use laplace_schelling::schedule::{System, TickCtx};
use laplace_schelling::{Date, Fixed};

/// Levels the state gets in the chosen region.
const OWN: i64 = 3;

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.fixed_methods = true;
    d.switches.gradual_switches = true;
    d.switches.switch_by_level = true;
    d.switches.state_industry = true;
    d.switches.orders_on_monday = true;
    d.switches.state_levels_obey = on;
    d
}

/// Tuesday, 3 March 1925, the day after the week's market, from the world `change` leaves.
fn session(d: &GameData, change: impl FnOnce(&mut GameWorld)) -> Session {
    let mut w = d.new_world();
    change(&mut w);
    let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 3, 3));
    s
}

struct Case {
    mi: usize,
    tag: String,
    kind: u16,
    /// Where the state will own levels, and a region of the country with levels and none of its.
    ri: usize,
    other: usize,
}

/// (levels on the first method, all of them).
fn on_first(w: &GameWorld, ri: usize, kind: u16) -> (i64, i64) {
    (w.econ.regions[ri].plants.iter())
        .filter(|p| p.kind == kind)
        .fold((0, 0), |(a, b), p| {
            (a + if p.method == 0 { p.levels } else { 0 }, b + p.levels)
        })
}

/// A laissez-faire country and a kind that left its first method in two of its regions, one of
/// them with levels to share, that the state's levels there could run again.
fn case(d: &GameData) -> Case {
    let s = session(d, |_| {});
    let w = s.world();
    for (mi, m) in w.econ.markets.iter().enumerate() {
        if may_fix(&m.laws.effects[0]) {
            continue;
        }
        for (k, b) in d.catalogue.buildings.iter().enumerate() {
            if !bf_sim::econ::industry::state_builds(b) || b.methods.len() < 2 {
                continue;
            }
            let kind = k as u16;
            let at: Vec<_> = (0..w.econ.regions.len())
                .filter(|&ri| usize::from(w.econ.regions[ri].market) == mi)
                .map(|ri| (ri, on_first(w, ri, kind)))
                .collect();
            for &(ri, _) in at.iter().filter(|x| x.1.0 == 0 && x.1.1 >= 3 * OWN) {
                let other = at.iter().find(|x| x.0 != ri && x.1.0 == 0 && x.1.1 > 0);
                let Some(&(other, _)) = other else {
                    continue;
                };
                let tag = w.countries.iter().nth(mi).unwrap().1.tag.clone();
                let c = Case {
                    mi,
                    tag,
                    kind,
                    ri,
                    other,
                };
                // The market has the method's inputs, and its machines cost something.
                let mut owned = w.clone();
                owned.industry.add_state_level(ri, kind, OWN);
                let said = read(d, &owned, &c);
                if (said.to_switch, said.cannot) == (OWN, 0) && said.price.is_positive() {
                    return c;
                }
            }
        }
    }
    panic!("no laissez-faire country has such a kind");
}

/// The case's session with the state owning [`OWN`] levels, and a treasury that can pay, over all the
/// public works it promised: the money comes at the end, or the works of the months before would
/// have it.
fn owning(d: &GameData, c: &Case) -> Session {
    let mut s = session(d, |w| w.industry.add_state_level(c.ri, c.kind, OWN));
    s.sim.world_mut().econ.markets[c.mi].treasury += Fixed::from_int(100_000_000_000);
    s
}

fn order(s: &mut Session, c: &Case, region: Option<usize>, method: Option<u8>) {
    s.submit(GameCommand::FixMethod {
        tag: c.tag.clone(),
        region: region.map(|r| r as u32),
        kind: c.kind,
        method,
        public: false,
    });
}

fn read(d: &GameData, w: &GameWorld, c: &Case) -> StateOrderReading {
    let rules = d.rules();
    let rule = SwitchRule::new(rules.catalogue.clone(), rules.tree.clone(), &d.switches);
    read_state_order(&rule, w, 1925, c.mi, None, c.kind, 0)
}

#[test]
fn under_laissez_faire_only_the_states_levels_obey_and_it_lasts() {
    let d = data(true);
    let c = case(&d);
    for whole_country in [false, true] {
        let mut s = owning(&d, &c);
        let mut plain = owning(&d, &c);
        // The country's button works with either command.
        if whole_country {
            s.submit(GameCommand::SetMethod {
                tag: c.tag.clone(),
                kind: c.kind,
                method: Some(0),
            });
        } else {
            order(&mut s, &c, Some(c.ri), Some(0));
        }
        assert!(s.take_refused().is_empty());
        s.sim.step();
        assert_eq!(state_order(s.world(), c.ri, c.kind), Some(0));
        for x in [&mut s, &mut plain] {
            x.sim.run_until(Date::new(1926, 6, 1));
        }
        let own = s.world().industry.state_level(c.ri, c.kind);
        assert!(own > 0);
        assert_eq!(on_first(plain.world(), c.ri, c.kind).0, 0, "without it");
        let (first, all) = on_first(s.world(), c.ri, c.kind);
        assert_eq!(first, own, "{} {}: of {all}", c.tag, c.kind);
        assert!(all > own, "the private levels are there, on their method");
        assert_eq!(on_first(s.world(), c.other, c.kind).0, 0, "no state level");
        assert_eq!(read(&d, s.world(), &c).to_switch, 0);
    }
}

#[test]
fn a_region_without_the_states_levels_is_refused_with_the_reason() {
    let d = data(true);
    let c = case(&d);
    let mut s = owning(&d, &c);
    order(&mut s, &c, Some(c.other), Some(0));
    let region = Some(c.other as u32);
    assert_eq!(
        s.take_refused(),
        [Refused::Method {
            region,
            kind: c.kind
        }]
    );
    s.sim.step();
    assert!(s.world().state_methods.is_empty());
    // With the rule off no order holds under laissez-faire, the state's levels or not.
    let d = data(false);
    let mut s = owning(&d, &c);
    order(&mut s, &c, Some(c.ri), Some(0));
    s.sim.step();
    assert!(s.world().state_methods.is_empty());
}

#[test]
fn the_treasury_pays_the_fund_what_the_reading_said() {
    let d = data(true);
    let c = case(&d);
    let mut s = owning(&d, &c);
    let mut plain = owning(&d, &c);
    order(&mut s, &c, None, Some(0));
    // The Monday's market is the same in both; the order comes after it.
    for x in [&mut s, &mut plain] {
        x.sim.run_until(Date::new(1925, 3, 10));
    }
    let said = read(&d, plain.world(), &c);
    assert_eq!((said.own, said.on_it, said.to_switch), (OWN, 0, OWN));
    assert_eq!((said.cannot, said.pays_now), (0, OWN));
    assert!(said.price.is_positive());
    let m = |x: &Session| x.world().econ.markets[c.mi].clone();
    let (with, without) = (m(&s), m(&plain));
    assert_eq!(
        without.treasury - with.treasury,
        said.price,
        "out of the treasury"
    );
    assert_eq!(with.pool - without.pool, said.price, "into the fund");
    assert_eq!(
        with.budget.works - without.budget.works,
        said.price,
        "a public work"
    );
    let now = read(&d, s.world(), &c);
    assert_eq!(
        (now.coming, now.to_switch, now.price),
        (OWN, 0, Fixed::ZERO)
    );
}

#[test]
fn a_poor_treasury_pays_a_part_and_the_rest_waits() {
    let d = data(true);
    let c = case(&d);
    let s = owning(&d, &c);
    let mut w = s.world().clone();
    let level = read(&d, &w, &c).price / OWN;
    let m = &mut w.econ.markets[c.mi];
    m.queue.clear();
    m.budget.revenue_avg = Fixed::ZERO;
    // In per cent: nobody lends for works at this rate.
    m.money.bond_rate = Fixed::from_int(100);
    m.treasury = level + level / 2;
    let r = read(&d, &w, &c);
    assert_eq!((r.pays_now, r.to_switch, r.cannot), (1, OWN, 0));
    w.econ.markets[c.mi].treasury = -level;
    assert_eq!(read(&d, &w, &c).pays_now, 0);
}

/// Handed back, the state's levels switch as the owners' do: on the region's turn the world where
/// the state owns them and the one where it owns none there make the same choices.
#[test]
fn handed_back_the_levels_are_the_owners_choice_again() {
    let d = data(true);
    let c = case(&d);
    let mut s = owning(&d, &c);
    order(&mut s, &c, None, Some(0));
    s.sim.run_until(Date::new(1926, 1, 15));
    assert!(on_first(s.world(), c.ri, c.kind).0 > 0);
    order(&mut s, &c, None, None);
    s.sim.run_until(Date::new(1926, 1, 17));
    let mut w = s.world().clone();
    assert_eq!(state_order(&w, c.ri, c.kind), None);
    let own = w.industry.state_level(c.ri, c.kind);
    assert!(own > 0);
    let mut private = w.clone();
    private.industry.add_state_level(c.ri, c.kind, -own);
    let rules = d.rules();
    let turns = MethodSwitches {
        rule: SwitchRule::new(rules.catalogue.clone(), rules.tree.clone(), &d.switches),
    };
    let ctx = TickCtx {
        date: Date::new(1926, switch_month(c.ri), 1),
        tick: 1,
        seed: 7,
        stream: 0,
    };
    for w in [&mut w, &mut private] {
        let changes = turns.compute(&ctx, w);
        turns.apply(&ctx, changes, w);
    }
    assert_eq!(w.switching, private.switching);
    assert_eq!(
        w.econ.regions[c.ri].plants,
        private.econ.regions[c.ri].plants
    );
}

#[test]
fn without_an_order_nothing_changes() {
    let c = case(&data(true));
    let hash = |on: bool| {
        let d = data(on);
        let mut s = owning(&d, &c);
        s.sim.run_until(Date::new(1926, 2, 15));
        s.state_hash()
    };
    assert_eq!(hash(true), hash(false));
}
