//! The land border of France and Germany in 1925 as the war sees it: a segment for each pair of
//! neighbouring states in opposite hands (`docs/war.pt-BR.md`, "Frente e segmento").

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::Proposal;
use laplace_schelling::{Date, Fixed};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// A German war on France and `allies` from January 1925, Germany played: the segments of each
/// week between the two.
fn report(name: &str, d: &GameData, allies: &[&str], weeks: usize) -> Vec<Vec<String>> {
    let mut lines = Vec::new();
    let mut w = d.new_world();
    let (ger, fra) = (index(&w, "GER"), index(&w, "FRA"));
    let state = |id: u16| {
        let key = (d.border_rules.state_ids.iter()).find(|(_, s)| **s == id);
        key.map_or("?", |(k, _)| k.as_str()).to_owned()
    };
    let tag = |w: &GameWorld, c: u16| w.countries.iter().nth(c.into()).unwrap().1.tag.clone();
    // By the map alone: each neighbour of a French or German state across a border.
    for r in &w.econ.regions {
        if (r.market != fra && r.market != ger) || !allies.is_empty() {
            continue;
        }
        for n in d
            .border_rules
            .neighbours
            .get(&r.state)
            .into_iter()
            .flatten()
        {
            let near = w.econ.regions.iter().find(|x| x.state == *n);
            let Some(near) = near.filter(|x| x.market != r.market) else {
                continue;
            };
            let (a, b) = (tag(&w, r.market), tag(&w, near.market));
            if r.market == ger || near.market == ger || b == "SAA" {
                println!("ZZ {name} map {a} {} - {b} {}", state(r.state), state(*n));
            }
        }
    }
    let none = Proposal {
        side_a: Vec::new(),
        side_b: Vec::new(),
        clauses: Vec::new(),
        term_years: None,
        notice_years: 0,
    };
    let start = Date::new(1925, 1, 1);
    let foes = std::iter::once(fra)
        .chain(allies.iter().map(|t| index(&w, t)))
        .collect();
    bf_sim::war::crisis::open_war(&mut w, vec![ger], foes, u32::MAX, none, start, false);
    let mut s = Session::new(w, 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "GER".into() });
    for week in 1..=weeks {
        for _ in 0..7 {
            s.sim.step();
        }
        let w = s.world();
        let men = |c: u16| -> Fixed {
            (w.war.countries[usize::from(c)].formations.iter())
                .filter(|f| {
                    d.war.as_ref().unwrap().military.types[f.unit as usize].domain
                        == bf_sim::war::Domain::Land
                })
                .map(|f| f.elements)
                .sum()
        };
        let at = |r: u32| state(w.econ.regions[r as usize].state);
        let line: Vec<String> = (w.war.fighting.last_week.iter())
            .filter(|g| [g.a, g.b] == [ger, fra] || [g.a, g.b] == [fra, ger])
            .map(|g| {
                format!(
                    "{} {}-{} {}",
                    tag(w, g.a),
                    at(g.from),
                    tag(w, g.b),
                    at(g.into)
                )
            })
            .collect();
        let taken: Vec<String> = (w.econ.regions.iter().enumerate())
            .filter_map(|(i, r)| {
                let by = w.war.fighting.controller(i as u32, r.market);
                let ours = [ger, fra].contains(&r.market);
                (ours && by != r.market).then(|| format!("{}<{}", state(r.state), tag(w, by)))
            })
            .collect();
        println!(
            "ZZ {name} week {week} wars {} GER {} FRA {} segments {} {line:?} taken {taken:?}",
            w.war.conflicts.wars.len(),
            men(ger),
            men(fra),
            line.len(),
        );
        lines.push(line);
    }
    println!("ZZ {name} ended {:?}", s.world().records.wars);
    lines
}

/// The border runs through Alsace and Lorraine, Baden and the Palatinate; the Saar, a territory of
/// its own in 1925, is in no segment.
#[test]
fn france_and_germany_meet_on_three_segments() {
    let d = GameData::load_with(&root(), "war,crisis,forces").unwrap();
    let weeks = report("war alone", &d, &[], 1);
    let three = [
        "FRA FRA-ALSACE-GER DEU-BW",
        "FRA FRA-ALSACE-GER DEU-RP",
        "FRA FRA-LORRAINE-GER DEU-RP",
    ];
    assert_eq!(weeks, [three]);
}

#[test]
#[ignore = "report: eight weeks of war, with the bare rules and with the player's profile"]
fn the_segments_by_week() {
    let war = GameData::load_with(&root(), "war,crisis,forces").unwrap();
    let play = GameData::profile(&root().join("data"), "play").unwrap();
    let play = GameData::load_with(&root(), &play).unwrap();
    for (name, d) in [("war", &war), ("play", &play)] {
        report(&format!("{name} alone"), d, &[], 8);
        report(&format!("{name} coalition"), d, &["BEL", "CZE", "POL"], 8);
    }
}
