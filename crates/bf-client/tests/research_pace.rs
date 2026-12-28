//! The time the research screen tells is the simulation's: `research_pace` repeats arithmetic that
//! is private to `bf_sim::research_system`, and here its month is the month that really ran.

mod common;
use common::layout::root;

use bf_client::research_pace::{SCIENCE_SHARE, ahead, costs, months};
use bf_sim::game::{GameCommand, Session};
use bf_sim::research::Stage;
use laplace_schelling::calendar::Date;

/// Britain, at the frontier, and Brazil, which learns what others know: each month another science
/// that nobody makes at scale yet (what is made is copied too, and the reading leaves that out),
/// some of them years ahead of history.
#[test]
fn a_month_of_research_is_what_the_screen_reads() {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let rules = data.rules();
    let tree = rules.tree.clone().expect("the tree");
    let mut s = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    s.sim.run_until(Date::new(1925, 2, 1));
    let tags = ["GBR", "BRA"];
    let index = tags.map(|tag| {
        let all = &s.world().countries;
        all.iter().position(|(_, c)| c.tag == tag).expect(tag)
    });
    let (mut read, mut early, mut spilled) = (0, 0, 0);
    let mut tried = std::collections::BTreeSet::new();
    for month in 2..=7 {
        let world = s.world();
        let mut picked = Vec::new();
        // One country a month, by turns.
        {
            let (c, tag) = (index[month as usize % 2], tags[month as usize % 2]);
            let stage = &world.research.stage;
            let new = |t: &usize| {
                let tech = &tree.techs[*t];
                stage[c][*t] == Stage::Unknown
                    && !tech.programme_only
                    && !tried.contains(&(c, *t))
                    && tech
                        .requires
                        .iter()
                        .all(|&r| stage[c][usize::from(r)] >= Stage::Science)
                    && stage.iter().all(|s| s[*t] < Stage::Industrial)
            };
            let Some(t) = (0..tree.techs.len()).find(new) else {
                continue;
            };
            tried.insert((c, t));
            let cost = costs(world, &tree, c)[t];
            picked.push((c, t, cost, world.research.progress[c][t].to_f64_lossy()));
            s.submit(GameCommand::SetResearch {
                tag: tag.into(),
                tech: Some(t as u16),
            });
        }
        s.sim.run_until(Date::new(1925, month + 1, 1));
        for (c, t, cost, before) in picked {
            let r = &s.world().research;
            if r.stage[c][t] != Stage::Unknown {
                continue;
            }
            let penalty = ahead(1925, tree.techs[t].science_from());
            let points = r.points[c].to_f64_lossy();
            let read_as = points * SCIENCE_SHARE / (cost * penalty);
            let ran = r.progress[c][t].to_f64_lossy() - before;
            let key = &tree.techs[t].key;
            assert!(
                (read_as - ran).abs() <= 0.002 + ran * 0.03,
                "{key}: the screen reads {read_as:.4} a month, the simulation ran {ran:.4}"
            );
            read += 1;
            early += usize::from(penalty > 1.0);
            spilled += usize::from(cost < f64::from(tree.techs[t].cost) * 0.99);
        }
    }
    assert!(read >= 4, "only {read} months could be compared");
    println!("{read} months: {early} ahead of history, {spilled} cheaper for what is known");
}

/// Steps add up, the penalty shrinks as the calendar nears the year of history, and without points
/// there is no time to tell.
#[test]
fn a_queue_adds_up() {
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let tree = data.rules().tree.expect("the tree");
    let radar = tree.tech("radar").expect("radar");
    let rocket = tree.tech("liquid_fuel_rocket").expect("the rocket");
    let costs: Vec<f64> = tree.techs.iter().map(|t| f64::from(t.cost)).collect();
    let progress = vec![0.0; costs.len()];
    let time = |points, year, steps: &[usize]| {
        months(
            &tree,
            &costs,
            &progress,
            points,
            Date::new(year, 1, 1),
            steps,
        )
    };
    let late = |steps: &[usize]| time(13.0, 1990, steps).expect("a time");
    assert_eq!(late(&[radar, rocket]), late(&[radar]) + late(&[rocket]));
    assert!(time(13.0, 1925, &[radar]) > time(13.0, 1990, &[radar]));
    assert_eq!(time(0.0, 1990, &[radar]), None);
    assert_eq!(time(0.0001, 1990, &[radar]), None, "past a century");
}
