//! Link 4 of 1929-1960 (`docs/ai.pt-BR.md`, "A agenda de expansão"): with `agenda_demands` an
//! agenda of expansion is a motive to demand land; with `agenda_rearms` its country arms for it
//! against the treaties; with `join_to_contain` a great power enters a war on the weaker side.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::relations::state_over_the_border;
use bf_sim::treaty::Proposal;
use bf_sim::war::ai_orders::caps;
use bf_sim::war::third::CallSide;
use laplace_schelling::{Date, Fixed};

fn data(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

const BASE: &str = "war,crisis,forces,negotiation,ai_peace,ai_crisis,history_agendas";

/// `tag` has no free elections any more.
fn no_elections(d: &GameData, w: &mut GameWorld, tag: &str) {
    let p = d.politics.as_deref().unwrap();
    let law = p.law("no_free_elections").unwrap() as u16;
    let g = usize::from(p.laws[usize::from(law)].group);
    let c = usize::from(index(w, tag));
    w.politics.laws[c][g] = Some(law);
}

/// Japan's oil comes from abroad.
fn oil_from_abroad(d: &GameData, w: &mut GameWorld) {
    let oil = usize::from(d.catalogue.good("crude_oil").unwrap());
    let japan = usize::from(index(w, "JAP"));
    let m = &mut w.econ.markets[japan];
    m.demand[oil] = Fixed::from_int(100);
    m.net_import[oil] = Fixed::from_int(80);
}

#[test]
fn only_a_government_without_elections_demands() {
    let d = data(&format!("{BASE},agenda_demands"));
    let s = d.rules().ai_crisis.unwrap();
    let mut w = d.new_world();
    let (ger, pol, jap, chn) = (
        index(&w, "GER"),
        index(&w, "POL"),
        index(&w, "JAP"),
        index(&w, "CHN"),
    );
    oil_from_abroad(&d, &mut w);
    let now = s.ambitions(&w);
    assert!(!now.contains(&(ger, pol)) && !now.contains(&(jap, chn)));
    no_elections(&d, &mut w, "GER");
    no_elections(&d, &mut w, "JAP");
    let now = s.ambitions(&w);
    assert!(now.contains(&(ger, pol)) && now.contains(&(jap, chn)));
    // The Soviet belt is no agenda of expansion.
    let sov = index(&w, "SOV");
    assert!(now.iter().all(|&(a, _)| a != sov));
    // Off, nobody.
    assert!(
        data(BASE)
            .rules()
            .ai_crisis
            .unwrap()
            .ambitions(&w)
            .is_empty()
    );
}

/// Japan asks China for a state across the Yalu; a country without a land border is asked nothing.
#[test]
fn the_state_over_the_border() {
    let d = data(BASE);
    let w = d.new_world();
    let r = d.relations_setup().unwrap();
    let at = |a: &str, b: &str| {
        let id = state_over_the_border(&r, &w, (index(&w, a), index(&w, b)))?;
        let (k, _) = d.border_rules.state_ids.iter().find(|(_, x)| **x == id)?;
        Some(k.clone())
    };
    let china = at("JAP", "CHN").expect("Korea borders China");
    assert!(["CHN-LN", "CHN-JL"].contains(&china.as_str()), "{china}");
    assert!(at("GER", "AUT").is_some_and(|k| k.starts_with("AUT-")));
    assert_eq!(at("JAP", "MEX"), None);
}

/// With the thresholds of force opened, Japan without elections demands of China within a year.
#[test]
fn japan_demands_of_china() {
    let run = |rules: &str| {
        let mut d = data(rules);
        let m = d.shadow.as_mut().unwrap().ambition.as_mut().unwrap();
        (m.power_ratio, m.threat_max, m.stake) = (0, u32::MAX, 1_000_000);
        let mut w = d.new_world();
        no_elections(&d, &mut w, "JAP");
        let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
        let mut seen = false;
        for month in 2..=14u8 {
            let (y, m) = (1925 + i32::from((month - 1) / 12), (month - 1) % 12 + 1);
            s.sim.run_until(Date::new(y, m, 3));
            let w = s.world();
            let (jap, chn) = (index(w, "JAP"), index(w, "CHN"));
            let c = &w.war.conflicts;
            seen |= c.crises.iter().any(|k| (k.by, k.target) == (jap, chn)) || c.at_war(jap, chn);
        }
        seen
    };
    assert!(!run(BASE));
    assert!(run(&format!("{BASE},agenda_demands")));
}

/// Germany without elections arms for its agenda: the full drive, a budget by what it lacks, and
/// no cap by type left; off, it keeps the caps.
#[test]
fn germany_rearms_against_the_treaty() {
    let base = format!("{BASE},agenda_demands,ai_budget,ai_mobilise,arms_by_type");
    let run = |rules: &str| {
        let d = data(rules);
        let mut w = d.new_world();
        no_elections(&d, &mut w, "GER");
        let mobilise = d.rules().ai_mobilise.unwrap();
        let ger = usize::from(index(&w, "GER"));
        let ambitious = mobilise.ambitious(&w, ger);
        let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
        s.sim.run_until(Date::new(1925, 2, 3));
        let left = caps(s.world(), "GER")
            .iter()
            .filter(|(c, _)| c.by_type())
            .count();
        (ambitious, left)
    };
    let (off, kept) = run(&base);
    assert!(!off && kept > 0, "{kept}");
    assert_eq!(run(&format!("{base},agenda_rearms")), (true, 0));
}

/// The Soviet Union on Poland, with the cost of a war set aside: a hostile great power enters on
/// the Polish side; off, nobody does.
#[test]
fn a_great_power_enters_to_contain() {
    let run = |rules: &str| {
        let mut d = data(rules);
        let sh = d.shadow.as_mut().unwrap();
        sh.war_years = 0;
        let k = sh.contain.as_mut().unwrap();
        (k.ratio, k.hostility_min) = (0, 1);
        let setup = d.rules().ai_join.unwrap();
        let mut s = Session::new(
            d.new_world(),
            1925,
            Date::new(1925, 1, 1),
            2,
            Some(d.rules()),
        );
        s.sim.run_until(Date::new(1925, 2, 1));
        let mut w = s.world().clone();
        let (sov, pol) = (index(&w, "SOV"), index(&w, "POL"));
        bf_sim::war::crisis::open_war(
            &mut w,
            vec![sov],
            vec![pol],
            u32::MAX,
            Proposal {
                side_a: Vec::new(),
                side_b: Vec::new(),
                clauses: Vec::new(),
                term_years: None,
                notice_years: 0,
            },
            Date::new(1925, 1, 1),
            false,
        );
        let table = setup.table.as_deref();
        let rel = bf_sim::relations::measure(&setup.relations, &setup.cat, &w, table, 1925);
        let entries = bf_sim::war::join::entries(&setup, &rel, &w, 1925);
        for e in &entries {
            println!("{rules}: {e:?}");
        }
        entries
            .iter()
            .any(|e| e.side == CallSide::Defender && e.against == sov)
    };
    let base = format!("{BASE},ai_join_war");
    assert!(!run(&base));
    assert!(run(&format!("{base},join_to_contain")));
}
