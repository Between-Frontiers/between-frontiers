//! A country listed in both files of the forces of 1925 (switch `forces_1925_join`, off; on in the
//! player's profile): Uruguay, with its ships in `forces.ron` and its army in `forces_minor.ron`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side};
use bf_sim::war::catalogue::Domain;
use bf_sim::war::{CountryForces, ForceRow, ForcesFile, Station};
use laplace_schelling::calendar::Date;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data(rules: &str) -> GameData {
    GameData::load_with(&root(), rules).unwrap_or_else(|e| panic!("{e}"))
}

fn file(name: &str) -> ForcesFile {
    let path = root().join("data/scenario/1925").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    ron::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn index(w: &GameWorld, tag: &str) -> usize {
    let mut all = w.countries.iter();
    all.position(|(_, c)| c.tag == tag).expect("the country")
}

/// (men on land, ships) of `tag`.
fn holds(d: &GameData, w: &GameWorld, tag: &str) -> (i64, i64) {
    let mil = d.rules().war.unwrap().0;
    let (mut men, mut ships) = (0, 0);
    for f in &w.war.countries[index(w, tag)].formations {
        match mil.types[usize::from(f.unit)].domain {
            Domain::Land => men += bf_sim::war::state::men(&mil, f),
            Domain::Sea => ships += f.elements.to_int_floor(),
            _ => {}
        }
    }
    (men, ships)
}

/// The countries of both files, by name: a new one shows up here, and its rows must differ from
/// those `forces.ron` has, or the load would leave them out.
#[test]
fn the_countries_in_both_files_are_known() {
    let (main, minor) = (file("forces.ron"), file("forces_minor.ron"));
    let both: Vec<&str> = (minor.countries.iter())
        .map(|c| c.tag.as_str())
        .filter(|t| main.country(t).is_some())
        .collect();
    assert_eq!(
        both,
        ["URY"],
        "countries in forces.ron and forces_minor.ron"
    );
    for tag in both {
        let kinds = |f: &ForcesFile| -> BTreeSet<(String, u8, bool)> {
            let rows = &f.country(tag).unwrap().rows;
            (rows.iter())
                .map(|r| (r.unit.clone(), r.station as u8, r.reserve))
                .collect()
        };
        let (a, b) = (kinds(&main), kinds(&minor));
        assert!(a.is_disjoint(&b), "{tag}: the same row in both files");
    }
}

/// Uruguay opens with its three ships and, with the switch, its 8,252 men; no other country
/// changes.
#[test]
fn uruguay_opens_with_its_ships_and_its_army() {
    let (off, on) = (
        data("forces_1925_minor"),
        data("forces_1925_minor,forces_1925_join"),
    );
    let (w0, w1) = (off.new_world(), on.new_world());
    assert_eq!(holds(&off, &w0, "URY"), (0, 3), "off");
    assert_eq!(holds(&on, &w1, "URY"), (8252, 3), "on");
    for (_, c) in w0.countries.iter().filter(|(_, c)| c.tag != "URY") {
        let tag = &c.tag;
        assert_eq!(holds(&off, &w0, tag), holds(&on, &w1, tag), "{tag}");
    }
}

/// A country of both files is neither left out nor counted twice.
#[test]
fn the_join_adds_each_row_once() {
    let row = |unit: &str, count: u64| ForceRow {
        unit: unit.into(),
        count,
        station: Station::Metropole,
        tonnage: None,
        reserve: false,
        source: "test".into(),
        estimate: None,
    };
    let of = |list: Vec<(&str, Vec<ForceRow>)>| ForcesFile {
        start_date: "1925-01-01".into(),
        countries: (list.into_iter())
            .map(|(tag, rows)| CountryForces {
                tag: tag.into(),
                rows,
            })
            .collect(),
    };
    let main = of(vec![("AAA", vec![row("cruiser", 2), row("infantry", 700)])]);
    let other = of(vec![
        ("AAA", vec![row("infantry", 900), row("garrison", 50)]),
        ("BBB", vec![row("infantry", 10)]),
    ]);
    let counts = |f: &ForcesFile, tag: &str| -> Vec<(String, u64)> {
        let rows = &f.country(tag).unwrap().rows;
        rows.iter().map(|r| (r.unit.clone(), r.count)).collect()
    };
    for (both, garrison) in [(false, false), (true, true)] {
        let mut f = main.clone();
        f.join(other.clone(), both);
        assert_eq!(f.countries.len(), 2, "each country once");
        let mut want = vec![("cruiser".to_owned(), 2), ("infantry".to_owned(), 700)];
        if garrison {
            want.push(("garrison".to_owned(), 50));
        }
        assert_eq!(counts(&f, "AAA"), want, "both {both}");
        assert_eq!(counts(&f, "BBB"), [("infantry".to_owned(), 10)]);
    }
}

/// The player's game: Brazil declares on Uruguay in March 1925 and orders the advance on 1 April.
/// Prints, week by week, the men on the line and how the war ends, without and with the army.
/// Run: `bf-cargo test --release -p bf-sim --test forces_1925_join -- --ignored --nocapture`.
#[test]
#[ignore = "report: a war in the player's profile, twice"]
fn brazil_invades_uruguay() {
    let play = GameData::profile(&root().join("data"), "play").unwrap();
    let without: Vec<&str> = (play.split(','))
        .filter(|n| n.trim() != "forces_1925_join")
        .collect();
    for (what, names) in [("without", without.join(",")), ("with", play.clone())] {
        println!("== {what} the army");
        invade(&data(&names));
    }
}

fn invade(d: &GameData) {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    let (bra, ury) = (index(s.world(), "BRA"), index(s.world(), "URY"));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    s.submit(GameCommand::Demand {
        tag: "BRA".into(),
        target: "URY".into(),
        demand: Proposal {
            side_a: vec!["BRA".into()],
            side_b: vec!["URY".into()],
            clauses: vec![Clause {
                kind: ClauseKind::Union,
                giver: Side::Junior,
                receiver: Side::Senior,
                until: None,
                note: None,
            }],
            term_years: None,
            notice_years: 0,
        },
        weeks: None,
    });
    let at_war = |s: &Session| {
        let c = &s.world().war.conflicts;
        c.at_war(bra as u16, ury as u16)
    };
    for _ in 0..30 {
        if at_war(&s) {
            break;
        }
        if let Some(c) = s.world().war.conflicts.crises.first().map(|c| c.id) {
            s.submit(GameCommand::Declare {
                tag: "BRA".into(),
                crisis: c,
                war: true,
            });
        }
        s.sim.step();
    }
    assert!(at_war(&s), "no war");
    println!("war on {}", s.clock().date);
    s.sim.run_until(Date::new(1925, 4, 1));
    s.submit(GameCommand::SetPosture {
        tag: "BRA".into(),
        enemy: "URY".into(),
        attack: true,
    });
    for week in 0..156 {
        for _ in 0..7 {
            s.sim.step();
        }
        let w = s.world();
        let f = &w.war.fighting;
        let line = |c: u16| -> f64 {
            let men = f.last_week.iter().map(|g| {
                let of = |who: u16, side: usize| {
                    if who == c {
                        g.outcome.terms[side].number.to_f64_lossy() * 1000.0
                    } else {
                        0.0
                    }
                };
                of(g.a, 0) + of(g.b, 1)
            });
            men.sum()
        };
        let own: Vec<usize> = (0..w.econ.regions.len())
            .filter(|&i| usize::from(w.econ.regions[i].market) == ury)
            .collect();
        let taken = (own.iter())
            .filter(|&&i| f.controller(i as u32, ury as u16) != ury as u16)
            .count();
        let u = f.support_of(ury as u16);
        if week < 12 || week % 13 == 0 || !at_war(&s) {
            println!(
                "{} line BRA {:.0} URY {:.0} | army URY {} | taken {taken}/{} | support URY {:?} fallen {:?} | lost BRA {:?} URY {:?} | asks {}",
                s.clock().date,
                line(bra as u16),
                line(ury as u16),
                holds(d, w, "URY").0,
                own.len(),
                u.map(|x| x.value),
                u.and_then(|x| x.fallen),
                f.losses
                    .iter()
                    .find(|x| usize::from(x.0) == bra)
                    .map(|x| x.1),
                f.losses
                    .iter()
                    .find(|x| usize::from(x.0) == ury)
                    .map(|x| x.1),
                w.treaties
                    .table
                    .open
                    .iter()
                    .filter(|p| p.from == "URY")
                    .count(),
            );
        }
        if !at_war(&s) {
            println!("the war is over");
            break;
        }
    }
}
