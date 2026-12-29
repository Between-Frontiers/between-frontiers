//! The price of a nuclear plant (switch `nuclear_capital`, docs/economy.pt-BR.md, "Capital por
//! método").

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::monthly::method_capital;
use bf_sim::econ::public::level_points;
use laplace_schelling::Fixed;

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
