//! The price of a nuclear plant (switch `nuclear_capital`, docs/economy.pt-BR.md, "Capital por
//! método").

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::levers::state_offers;
use bf_sim::econ::monthly::method_capital;
use bf_sim::econ::public::level_points;
use bf_sim::game::{GameCommand, Session, state_rule};
use bf_sim::research::Stage;
use laplace_schelling::{Date, Fixed};

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap()
}

#[test]
fn the_state_pays_six_and_a_half_coal_plants_for_a_nuclear_one() {
    for (switches, nuclear) in [
        ("nuclear_capital", Fixed::from_ratio(13, 2)),
        ("", Fixed::ONE),
    ] {
        let data = load(switches);
        let cat = &data.catalogue;
        let kind = cat.building("power_plant").unwrap();
        let cg = cat.construction.unwrap();
        let points = |method| level_points(cat, kind, method, cg, Fixed::ONE);
        for (i, m) in cat.buildings[kind].methods.iter().enumerate() {
            let share = if m.key == "nuclear" {
                nuclear
            } else {
                Fixed::ONE
            };
            let off = (points(i) - points(0) * share).abs();
            assert!(off <= Fixed::ONE, "{switches} {}: {off}", m.key);
            assert_eq!(m.capital.is_some(), !switches.is_empty(), "{}", m.key);
        }
    }
}

/// The private builder and the state pay alike once the building declares its capital.
#[test]
fn a_switch_and_a_work_cost_the_same() {
    let data = load("nuclear_capital");
    let cat = &data.catalogue;
    let kind = cat.building("power_plant").unwrap();
    let cg = cat.construction.unwrap();
    let price = cat.goods[usize::from(cg)].base_price;
    for i in 0..cat.buildings[kind].methods.len() {
        let work = level_points(cat, kind, i, cg, Fixed::ONE) * price;
        let switch = method_capital(cat, kind, i, Fixed::ONE);
        assert!((work - switch).abs() <= price, "{work} {switch}");
    }
}

/// With the switch off the state pays the first method's capital for every work, also in the bombs'
/// plants, whose methods declare theirs with or without it.
#[test]
fn without_the_switch_the_states_works_cost_the_first_method() {
    for (switches, follows) in [("", false), ("nuclear_capital", true)] {
        let data = load(switches);
        let cat = &data.catalogue;
        let kind = cat.building("weapon_core_plant").unwrap();
        let cg = cat.construction.unwrap();
        let reactor = cat.buildings[kind]
            .methods
            .iter()
            .position(|m| m.key == "production_reactor")
            .unwrap();
        assert!(cat.buildings[kind].methods[reactor].capital.unwrap() < Fixed::ONE);
        let points = |method| level_points(cat, kind, method, cg, Fixed::ONE);
        assert_eq!(points(reactor) < points(0), follows, "{switches}");
        if !follows {
            assert_eq!(points(reactor), points(0));
        }
    }
}

/// The switch is about the power plants: the bombs' plants keep the capital they declare without it.
#[test]
fn the_other_buildings_keep_their_capital() {
    let declared = |switches: &str| {
        let data = load(switches);
        let mut all = Vec::new();
        for b in data
            .catalogue
            .buildings
            .iter()
            .filter(|b| b.key != "power_plant")
        {
            all.extend(
                b.methods
                    .iter()
                    .filter_map(|m| Some((m.key.clone(), m.capital?))),
            );
        }
        all
    };
    let off = declared("");
    assert!(
        off.iter()
            .any(|(k, c)| k == "production_reactor" && *c < Fixed::ONE)
    );
    assert_eq!(off, declared("nuclear_capital"));
}

/// The state pays for the method the plant goes up with, not for the newest one known: after 1956 a
/// coal plant widened costs coal's price, in the offer and in the queue, and a nuclear one its own.
#[test]
fn a_widened_plant_costs_what_its_own_method_does() {
    let mut data = load("nuclear_capital");
    data.switches.state_industry = true;
    let cat = &data.catalogue;
    let kind = cat.building("power_plant").unwrap();
    let mut methods = cat.buildings[kind].methods.iter();
    let nuclear = methods.position(|m| m.key == "nuclear").unwrap() as u8;
    let mut w = data.new_world();
    let usa = (w.countries.iter())
        .position(|(_, c)| c.tag == "USA")
        .unwrap();
    for s in &mut w.research.stage[usa] {
        *s = Stage::Diffused;
    }
    // Two states whose plants burn coal; the second one's are nuclear by now.
    let mut coal = Vec::new();
    for (ri, r) in w.econ.regions.iter_mut().enumerate() {
        let mut plants = r.plants.iter_mut();
        let plant = plants
            .find(|p| usize::from(p.kind) == kind && p.method == 0 && p.levels > 0)
            .filter(|_| usize::from(r.market) == usa && coal.len() < 2);
        if let Some(p) = plant {
            p.method = if coal.is_empty() { 0 } else { nuclear };
            coal.push((ri, p.method));
        }
    }
    assert_eq!(coal.len(), 2);
    let rule = state_rule(&data.switches).unwrap();
    let start = Date::new(1960, 1, 5);
    let mut s = Session::new(w, 1925, start, 2, Some(data.rules()));
    let offers = state_offers(cat, s.world(), data.tree.as_deref(), 1960, usa, Some(&rule));
    for &(r, _) in &coal {
        s.submit(GameCommand::AddWork {
            tag: "USA".into(),
            region: r as u32,
            kind: kind as u16,
        });
    }
    s.sim.run_until(Date::new(1960, 1, 7));
    let market = &s.world().econ.markets[usa];
    let cg = cat.construction.unwrap();
    let price = market.price[usize::from(cg)];
    for (r, method) in coal {
        let work = (market.queue.iter())
            .find(|p| p.public && p.region as usize == r && usize::from(p.kind) == kind)
            .unwrap();
        assert_eq!(work.method, method);
        let region = &s.world().econ.regions[r];
        let tfp = bf_sim::econ::plant_tfp(region, market, &cat.buildings[kind]);
        let first = level_points(cat, kind, 0, cg, tfp);
        let share = if method == nuclear {
            Fixed::from_ratio(13, 2)
        } else {
            Fixed::ONE
        };
        let off = (work.points - first * share).abs();
        assert!(off <= Fixed::ONE, "{work:?} {first}");
        let (_, kinds) = offers.iter().find(|(x, _)| *x as usize == r).unwrap();
        let (_, offer) = (kinds.iter())
            .find(|(k, _)| usize::from(*k) == kind)
            .unwrap();
        assert!(
            (*offer - work.points * price).abs() <= price,
            "{offer} {work:?}"
        );
    }
}
