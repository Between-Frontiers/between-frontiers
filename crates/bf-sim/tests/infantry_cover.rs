//! `infantry_cover` (`docs/war.pt-BR.md`, "A cobertura da infantaria"): the guns and the tanks need
//! men of the line in front of them, with the arms of the real data.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::war::Military;
use bf_sim::war::crisis::combat_power;
use laplace_schelling::Fixed;

fn data(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap();
    d.enable_crisis();
    d.switches.war = true;
    d.switches.infantry_cover = on;
    d
}

/// The power of an army of thousands of men of each arm, all of the first generation, fully
/// equipped and trained.
fn power(d: &GameData, arms: &[(&str, i64)]) -> Fixed {
    let rules = d.rules();
    let mil: &Military = &rules.war.as_ref().unwrap().0;
    let mut world = d.new_world();
    let own = &mut world.war.countries[0].formations;
    let model = own.iter().find(|f| !f.colonial).unwrap().clone();
    own.clear();
    for &(key, n) in arms {
        let mut f = model.clone();
        f.unit = mil.unit(key).unwrap();
        f.generation = 0;
        f.elements = Fixed::from_int(n);
        f.training = Fixed::ONE;
        let full = &mil.spec(f.unit, 0).equipment;
        f.equipment = full.iter().map(|&(g, q)| (g, q * n)).collect();
        own.push(f);
    }
    combat_power(mil, &world.war, 0)
}

#[test]
fn guns_alone_no_longer_win() {
    let (off, on) = (data(false), data(true));
    let inf = [("infantry", 12)];
    let guns = [("artillery", 12)];
    let two = [("infantry", 8), ("artillery", 4)];
    // Without the switch, the more guns the better.
    assert!(power(&off, &guns) > power(&off, &inf) * 5);
    assert!(power(&off, &guns) > power(&off, &two));
    // With it, infantry and the covered mix keep their fire; the guns alone fall to the light arms.
    assert_eq!(power(&on, &inf), power(&off, &inf));
    assert_eq!(power(&on, &two), power(&off, &two));
    assert!(power(&on, &guns) < power(&on, &inf));
    // Two of the line for one behind it is the mix with the most fire.
    for n in 0..=12 {
        let mix = [("infantry", 12 - n), ("artillery", n)];
        assert!(power(&on, &mix) <= power(&on, &two), "{n} thousand gunners");
    }
}

#[test]
fn tanks_ask_for_cover_and_engineers_do_not() {
    let (off, on) = (data(false), data(true));
    let tanks = [("armor", 3)];
    assert!(power(&on, &tanks) < power(&off, &tanks));
    let covered = [("cavalry", 6), ("armor", 3)];
    assert_eq!(power(&on, &covered), power(&off, &covered));
    let none = [("engineers", 6), ("garrison", 3)];
    assert_eq!(power(&on, &none), power(&off, &none));
    // Engineers cover nobody.
    let alone = power(&on, &[("artillery", 3)]);
    let with = power(&on, &[("artillery", 3), ("engineers", 6)]);
    assert_eq!(with, alone + power(&on, &[("engineers", 6)]));
}
