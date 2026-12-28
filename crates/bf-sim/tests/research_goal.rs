//! A technology chosen before its requirements are known is a goal: the country researches what
//! is missing first, in the order `TechTree::way_to` says, and what only a nuclear programme
//! opens never enters by itself.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::research::Stage;
use laplace_schelling::Date;

const TAG: &str = "FRA";

fn data() -> GameData {
    GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn the_way_to_a_goal_puts_each_technology_after_what_it_requires() {
    let data = data();
    let rules = data.rules();
    let tree = rules.tree.as_ref().unwrap();
    let mut stages = vec![Stage::Unknown; tree.techs.len()];
    let goal = tree.tech("production_reactor").unwrap();
    let way = tree.way_to(&stages, goal);
    assert_eq!(way.last(), Some(&goal));
    for (i, &t) in way.iter().enumerate() {
        for &r in &tree.techs[t].requires {
            assert!(way[..i].contains(&usize::from(r)), "{}", tree.techs[t].key);
        }
    }
    // Followed one by one: the next is always the first of the way still missing.
    for &t in &way[..way.len() - 1] {
        assert_eq!(tree.next_toward(&stages, goal, false), Some(t));
        stages[t] = Stage::Science;
    }
    assert_eq!(tree.next_toward(&stages, goal, false), None, "no programme");
    assert_eq!(tree.next_toward(&stages, goal, true), Some(goal));
    stages[goal] = Stage::Science;
    assert!(tree.way_to(&stages, goal).is_empty(), "understood");
}

#[test]
fn a_country_with_a_far_goal_researches_the_first_step_of_the_way() {
    let data = data();
    let rules = data.rules();
    let tree = rules.tree.clone().unwrap();
    let mut s = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(rules),
    );
    s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
    let ci = s
        .world()
        .countries
        .iter()
        .position(|(_, c)| c.tag == TAG)
        .unwrap();
    // A goal whose first step is not the cheapest open science, which it would get anyway.
    let stages = s.world().research.stage[ci].clone();
    let goal = (0..tree.techs.len())
        .filter(|&t| tree.way_to(&stages, t).len() > 3)
        .max_by_key(|&t| {
            let step = tree.next_toward(&stages, t, false);
            step.map_or(0, |x| tree.techs[x].cost)
        })
        .unwrap();
    let step = tree.next_toward(&stages, goal, false).unwrap();
    assert_ne!(step, goal);
    s.submit(GameCommand::SetResearch {
        tag: TAG.into(),
        tech: Some(goal as u16),
    });
    let before = s.world().research.progress[ci].clone();
    s.sim.run_until(Date::new(1925, 3, 5));
    let r = &s.world().research;
    assert_eq!(r.focus[ci], Some(goal as u16), "the goal stays");
    let moved: Vec<usize> = (0..tree.techs.len())
        .filter(|&t| stages[t] == Stage::Unknown)
        .filter(|&t| r.stage[ci][t] != stages[t] || r.progress[ci][t] != before[t])
        .collect();
    assert!(
        moved.contains(&step),
        "the first step did not move: {moved:?}"
    );
}
