//! The symbols of the production methods against the real catalogue, with every rule the player's
//! game has on: each method has its engraving and its name, no building has two alike, and the
//! schools and laboratories follow the method the government fixes like any other building.

use std::collections::BTreeSet;
use std::path::PathBuf;

use bf_i18n::{I18n, Locale};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use laplace_schelling::calendar::Date;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_method_has_a_symbol_of_its_own_and_a_name() {
    let names = GameData::profile(&root().join("data"), "play").expect("play");
    let data = GameData::load_with(&root(), &names).expect("game data");
    let texts = Locale::ALL.map(|l| (l, I18n::load(&root().join("assets/i18n"), l).unwrap()));
    let mut wrong = Vec::new();
    for b in &data.catalogue.buildings {
        let mut seen = BTreeSet::new();
        for m in &b.methods {
            let case = format!("{}.{}", b.key, m.key);
            if bf_ui_kit::methods::source(&m.key).is_none() {
                wrong.push(format!("{case}: no symbol"));
            }
            // A key is one drawing (`bf_ui_kit::methods`, `every_method_is_engraved_once`).
            if !seen.insert(&m.key) {
                wrong.push(format!(
                    "{case}: the symbol of another method of the building"
                ));
            }
            for (locale, i18n) in &texts {
                if !i18n.has(&format!("method-{}", m.key)) {
                    wrong.push(format!("{case}: no name in {locale}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let of = |key: &str| {
        let b = (data.catalogue.buildings.iter()).find(|b| b.key == key);
        b.map_or(0, |b| b.methods.len())
    };
    assert!(of("university") > 1 && of("laboratory") > 1);
}

/// Levels of `kind` in the markets `fixed`, and how many of them run the first method.
fn levels(w: &GameWorld, fixed: &[usize], kind: u16) -> (i64, i64) {
    (w.econ.regions.iter())
        .filter(|r| fixed.contains(&usize::from(r.market)))
        .flat_map(|r| r.plants.iter())
        .filter(|p| p.kind == kind)
        .fold((0, 0), |(all, on), p| {
            (all + p.levels, on + i64::from(p.method == 0) * p.levels)
        })
}

/// With the rules the player's game has on (the state opens universities only with `schooling`):
/// the universities and the laboratories start on the method with computers, which 1925 cannot
/// supply; the governments fix the older one, and by the second January the plants run it.
#[test]
fn the_university_and_the_laboratory_follow_the_fixed_method() {
    let names = GameData::profile(&root().join("data"), "play").expect("play");
    let data = GameData::load_with(&root(), &names).expect("data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    // Two months: the works the states ordered in January have begun to open.
    s.sim.run_until(Date::new(1925, 3, 2));
    let kinds = ["university", "laboratory"].map(|key| {
        let at = (data.catalogue.buildings.iter()).position(|b| b.key == key);
        at.expect("in the catalogue") as u16
    });
    let may_fix = |m: &bf_sim::econ::Market| bf_sim::econ::industry::may_fix(&m.laws.effects[0]);
    let world = s.sim.world_mut();
    let fixed: Vec<usize> = (world.econ.markets.iter().enumerate())
        .filter(|(_, m)| may_fix(m))
        .map(|(mi, _)| mi)
        .collect();
    for p in world.econ.regions.iter_mut().flat_map(|r| &mut r.plants) {
        if kinds.contains(&p.kind) {
            p.method = 1;
        }
    }
    let tags: Vec<String> = (fixed.iter())
        .map(|&mi| world.countries.iter().nth(mi).unwrap().1.tag.clone())
        .collect();
    for kind in kinds {
        let (all, first) = levels(s.world(), &fixed, kind);
        assert!(all > 0 && first == 0, "{kind}: {first} of {all}");
        for tag in &tags {
            s.submit(GameCommand::SetMethod {
                tag: tag.clone(),
                kind,
                method: Some(0),
            });
        }
    }
    s.sim.run_until(Date::new(1927, 1, 8));
    for kind in kinds {
        assert!(
            fixed
                .iter()
                .any(|&mi| s.world().industry.fixed(mi, kind) == Some(0))
        );
        let (all, first) = levels(s.world(), &fixed, kind);
        assert!(
            first * 2 > all,
            "{kind}: {first} of {all} on the fixed method"
        );
    }
}
