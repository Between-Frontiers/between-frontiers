//! The named profiles of `data/profiles/` (docs/rules-together.pt-BR.md): each one reads, names
//! only switches that exist, once each, and turns on over `data/rules.ron` without touching it.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{Session, Switches};
use laplace_schelling::Date;

fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

#[test]
fn every_profile_names_known_switches_once() {
    let mut seen = 0;
    for entry in std::fs::read_dir(data().join("profiles")).expect("data/profiles") {
        let path = entry.expect("entry").path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_string();
        let names = GameData::profile(&data(), &name).expect("profile reads");
        let list: Vec<&str> = names.split(',').collect();
        let mut sorted = list.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), list.len(), "{name}: a switch named twice");
        Switches::default()
            .with(&names)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        seen += 1;
    }
    assert!(seen > 0, "no profile in data/profiles");
}

/// RD1 leaves `account_by_people` out (the owner's decision AB1) and the capital switches of CP1
/// (CP2), takes the migration to the vacancy but not yet the wage by scarcity (EW2), and uses the
/// starting rule H8 in place of the six switches of H2 to H7. The savings follow the person (PS1)
/// and the first builder comes from goods (EF1), but the upkeep of the last plant stays out. The
/// call-up ceiling (CV1) and the conscripts' pay with the career cadre (OB1b, QP1) are in, and
/// so is the depot's ammunition at the front (MU1, the owner's decision DA1); the depot's ceiling
/// (D2) and the peace army by budget are not. The custom of small families comes with the schools on
/// account (NE2), and the tax cut climbs back (ES2). The small armies of 1925 are in (FM1a) and
/// so is the law by years (MB2), without the quality of 1925 or the training by class. Hunger
/// reads the first tier's own goods (FO1). Households spend all they do not save (QD1), without the
/// upkeep as replacement or the opening at rest. The chain of the crisis is in and is calibrated
/// while on (2026-12-27): the share market with its mood, the fear that keeps money, the jobs that
/// follow use, the settlement in reserves with the gold standard and the capital that follows
/// interest, and the customs duties. The shadow AI, which only records, is out too: the same hash
/// for less CPU.
#[test]
fn rd1_is_the_measured_profile() {
    let names = GameData::profile(&data(), "rd1").expect("rd1");
    let list: Vec<&str> = names.split(',').collect();
    assert_eq!(list.len(), 112);
    assert!(!list.contains(&"shadow_ai"), "it only records");
    assert!(!list.contains(&"account_by_people"));
    for cp in ["foreign_flow", "capital_brake", "capital_local_payout"] {
        assert!(!list.contains(&cp), "{cp} is out of rd1 (CP2)");
    }
    assert!(list.contains(&"migration_to_vacancy"));
    assert!(!list.contains(&"wage_by_scarcity"), "out until CG1 (EW2)");
    // PS1 and EF1, without the yearly upkeep of the last plant.
    assert!(list.contains(&"savings_follow_people"));
    assert!(list.contains(&"builder_from_goods"));
    assert!(!list.contains(&"last_plant_upkeep"));
    // CV1 acts only with the call-up from every trade.
    for war in ["call_up_from_all", "essential_men"] {
        assert!(list.contains(&war), "{war} is in rd1");
    }
    // OB1b goes with QP1: without the cadre some armies pay under 15 % of the full wage.
    for pay in ["conscript_payroll", "career_cadre"] {
        assert!(list.contains(&pay), "{pay} is in rd1");
    }
    assert!(list.contains(&"depot_ammunition"), "DA1");
    // NE2 and ES2.
    for rule in ["fertility_custom", "schools_on_account", "taxes_climb_back"] {
        assert!(list.contains(&rule), "{rule} is in rd1");
    }
    assert!(list.contains(&"forces_1925_minor"), "FM1a");
    assert!(list.contains(&"law_by_years"), "MB2");
    assert!(list.contains(&"basics_by_own_goods"), "FO1");
    assert!(list.contains(&"households_spend_spare"), "QD1");
    // The chain of the crisis: each group needs its first switch.
    for crisis in [
        "share_market",
        "market_mood",
        "fear_keeps_money",
        "jobs_follow_use",
        "laid_off_wait",
        "lost_living",
        "payments_settle",
        "gold_standard",
        "capital_follows_rate",
        "customs_duties",
    ] {
        assert!(list.contains(&crisis), "{crisis} is in rd1");
    }
    for out in ["upkeep_replaces_wear", "opening_at_rest"] {
        assert!(!list.contains(&out), "{out} is not in rd1");
    }
    for out in ["forces_1925_quality", "training_by_class"] {
        assert!(!list.contains(&out), "{out} is not in rd1");
    }
    for out in ["depot_cap", "peace_army_budget"] {
        assert!(!list.contains(&out), "{out} is not decided yet");
    }
    assert!(list.contains(&"historical_pressure"));
    for h in Switches::HISTORICAL_PRESSURE {
        assert!(!list.contains(h), "{h} comes with historical_pressure");
    }
    let bundled = Switches::default().with(&names).unwrap().bundled();
    let spelled = Switches::default()
        .with(&names)
        .unwrap()
        .with(&Switches::HISTORICAL_PRESSURE.join(","))
        .unwrap();
    assert_eq!(bundled, spelled, "H8 puts on exactly H2 to H7");
}

#[test]
fn a_name_that_is_not_a_profile_is_refused() {
    assert!(GameData::profile(&data(), "../rules").is_err());
    assert!(GameData::profile(&data(), "").is_err());
    assert!(GameData::profile(&data(), "no_such_profile").is_err());
}

/// The player's profile says of every switch whether it is on or why it is not: a new switch has to
/// be classified in data/profiles/play.ron.
#[test]
fn play_classifies_every_switch() {
    let names = GameData::profile(&data(), "play").expect("play");
    let left = GameData::profile_left_out(&data(), "play").expect("play");
    let rules = std::fs::read_to_string(data().join("rules.ron")).expect("rules.ron");
    let shipped: Switches = ron::from_str(&rules).expect("rules.ron");
    let on = shipped.with(&names).unwrap().bundled().names_on();
    for (name, reason) in &left {
        assert!(Switches::NAMES.contains(&name.as_str()), "{name}: unknown");
        assert!(!reason.trim().is_empty(), "{name}: left out with no reason");
        assert!(!on.contains(&name.as_str()), "{name}: on and left out");
    }
    let missing: Vec<&str> = (Switches::NAMES.iter().copied())
        .filter(|n| !on.contains(n) && !left.contains_key(*n))
        .collect();
    assert!(
        missing.is_empty(),
        "in neither list of data/profiles/play.ron: {missing:?}"
    );
    // The choice of the new campaign turns H2 to H7 off together: none is named on its own.
    for h in Switches::HISTORICAL_PRESSURE {
        assert!(!names.split(',').any(|n| n == *h), "{h}");
    }
}

/// A campaign saved with the rules of data/rules.ron alone goes on under `play`: the save keeps no
/// switch, so the campaign follows the profile of the day.
#[test]
fn a_campaign_of_before_goes_on_under_play() {
    let root = data().join("..");
    let names = GameData::profile(&data(), "play").expect("play");
    let before = GameData::load(&root).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(before.new_world(), 1925, start, 2, Some(before.rules()));
    s.sim.run_until(Date::new(1925, 2, 10));
    let bytes = s.save("test", "before").expect("a save");
    let held = s.world().politics.movements.clone();
    assert!(held.iter().flatten().any(|m| m.support > 0));
    let now = GameData::load_with(&root, &names).expect("game data");
    let mut s = Session::load(&bytes, 2, Some(now.rules())).expect("the save opens under play");
    // The movement against the war comes in the middle: the others stay with their own support.
    let kinds = |d: &GameData| {
        let p = d.rules().politics.expect("politics");
        let movements = p.movements.iter().map(|m| m.key.clone());
        movements.collect::<Vec<_>>()
    };
    let (then, today) = (kinds(&before), kinds(&now));
    assert!(then.len() < today.len());
    for (c, row) in s.world().politics.movements.iter().enumerate() {
        let of = |k: &String| then.iter().position(|t| t == k);
        for (k, m) in today.iter().zip(row) {
            let had = of(k).map_or(0, |i| held[c][i].support);
            assert_eq!(m.support, had, "country {c}, {k}");
        }
    }
    s.sim.run_until(Date::new(1926, 1, 20));
}

#[test]
fn debt_offer_terms_wait_for_measurement() {
    let off: Switches = ron::from_str("()").unwrap();
    assert!(!off.debt_offer_terms);
    for name in ["rd1", "play"] {
        let profile = GameData::profile(&data(), name).unwrap();
        let rules = Switches::shipped().with(&profile).unwrap();
        assert!(!rules.debt_offer_terms);
        assert!(rules.with("debt_offer_terms").unwrap().debt_offer_terms);
    }
}
