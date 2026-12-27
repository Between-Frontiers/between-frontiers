//! H2 (switch `history_entries`): the historical entries of `data/history/entries.ron` open in
//! their window, record their milestones and close; they write nothing else.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::game::GameWorld;
use bf_sim::history_entries::month;
use laplace_schelling::Date;

fn data(rules: &str) -> GameData {
    GameData::load_with(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        rules,
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// Puts `law` in force in `tag`, as the politics would.
fn enact(d: &GameData, w: &mut GameWorld, tag: &str, law: &str) {
    let p = d.politics.as_ref().unwrap();
    let l = p.law(law).unwrap();
    let g = usize::from(p.laws[l].group);
    let c = index(w, tag);
    w.politics.laws[c][g] = Some(l as u16);
}

#[test]
fn off_nothing_is_followed() {
    assert!(data("").rules().history_entries.is_none());
    assert!(data("history_entries").rules().history_entries.is_some());
}

/// Italy's fascist regime (window 1925–1930, no condition): open from the first month, a
/// milestone the month its law is in force, closed with failure two years after the window if
/// a milestone never came. Germany's entry does not open before its window.
#[test]
fn an_entry_opens_marks_and_closes() {
    let d = data("history_entries");
    let setup = d.rules().history_entries.unwrap();
    let mut w = d.new_world();
    let file: bf_sim::history_entries::EntriesFile = ron::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/history/entries.ron"),
        )
        .unwrap(),
    )
    .unwrap();
    let at = |key: &str| file.entries.iter().position(|e| e.key == key).unwrap();
    let (ita, ger) = (at("fascist_regime"), at("revisionist_rise"));

    w.history_entries = month(&setup, &w, Date::new(1925, 1, 8));
    let e = &w.history_entries.entries[ita];
    assert_eq!(e.opened, Some((1925, 1, 8)));
    assert_eq!(e.closed, None);
    assert!(w.history_entries.entries[ger].opened.is_none());

    enact(&d, &mut w, "ITA", "state_unions");
    w.history_entries = month(&setup, &w, Date::new(1925, 11, 8));
    let e = &w.history_entries.entries[ita];
    assert_eq!(e.milestones[0], Some((1925, 11, 8)));
    assert!(e.milestones[1..].iter().all(Option::is_none), "{e:?}");

    w.history_entries = month(&setup, &w, Date::new(1933, 1, 8));
    assert_eq!(
        w.history_entries.entries[ita].closed,
        Some(((1933, 1, 8), false))
    );
    // A closed entry keeps its record.
    enact(&d, &mut w, "ITA", "no_free_elections");
    w.history_entries = month(&setup, &w, Date::new(1933, 2, 8));
    assert_eq!(w.history_entries.entries[ita].milestones[3], None);
}

/// Every milestone has a reference date and a page source (HR12), checked at load; the file
/// loads without the switch as well.
#[test]
fn every_milestone_has_a_source() {
    let file: bf_sim::history_entries::EntriesFile = ron::from_str(
        &std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/history/entries.ron"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(file.entries.len() >= 8);
    for e in &file.entries {
        for m in &e.milestones {
            assert!(!m.source.is_empty(), "{} {}", e.key, m.key);
            assert!(bf_sim::history_entries::parse_date(&m.reference_date).is_some());
        }
    }
    assert!(data("").history_entries.is_some());
}

const INTERWAR: &str = "history_entries,history_entries_interwar";

fn folder() -> bf_sim::history_entries::EntriesFile {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/history");
    bf_sim::history_entries::EntriesFile::read(&dir).unwrap()
}

/// Off, the entries are those of `entries.ron` alone; on, the interwar ones follow them, and no
/// entry of 1925 changes its place.
#[test]
fn the_interwar_entries_follow_the_others() {
    let count = |rules: &str| {
        let d = data(rules);
        let w = d.new_world();
        let setup = d.rules().history_entries.unwrap();
        month(&setup, &w, Date::new(1925, 1, 8)).entries.len()
    };
    let (off, on) = (count("history_entries"), count(INTERWAR));
    let all = folder();
    assert_eq!(on, all.entries.len());
    assert!(off < on);
    assert_eq!(all.entries[0].key, "revisionist_rise");
    assert_eq!(all.entries[off].key, "equal_franchise");
    assert!(
        data("history_entries_interwar")
            .rules()
            .history_entries
            .is_none()
    );
}

/// Nothing the interwar milestones ask for is there when the game opens: what they record
/// happened in the run.
#[test]
fn no_interwar_milestone_is_met_at_the_start() {
    let d = data(INTERWAR);
    let (w, setup) = (d.new_world(), d.rules().history_entries.unwrap());
    let all = folder();
    let base = data("history_entries").rules().history_entries.unwrap();
    let base = month(&base, &w, Date::new(1925, 1, 8)).entries.len();
    for (i, e) in all.entries.iter().enumerate().skip(base) {
        for (m, def) in e.milestones.iter().enumerate() {
            let now = setup.readings(i, Some(m), &w);
            assert_eq!(now.len(), def.when.len());
            assert!(now.iter().any(|r| !r.holds), "{} {}", e.key, def.key);
        }
    }
}

/// A file with one entry of `country` whose milestone asks for `when`, read in `w`.
fn holds(d: &GameData, w: &GameWorld, country: &str, when: &str) -> bool {
    let file: bf_sim::history_entries::EntriesFile = ron::from_str(&format!(
        r#"(entries: [(key: "x", country: "{country}", window: (1925, 1930), enter: [], exit_years: 3,
            milestones: [(key: "m", when: [{when}], reference_date: "1925-01-01", source: "test")])])"#
    ))
    .unwrap();
    let tags: Vec<String> = w.countries.iter().map(|(_, c)| c.tag.clone()).collect();
    let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
    let subjects: Vec<bool> = tags.iter().map(|t| ["CAN", "IRQ"].contains(t)).collect();
    let setup = file
        .resolve_with(&bf_sim::history_entries::Names {
            politics: d.politics.as_ref().unwrap(),
            tags: &tags,
            state: &|k| d.map.states.iter().find(|s| s.key == k).map(|s| s.id),
            treaties: &["ruhr_occupation"],
            subjects: &subjects,
        })
        .unwrap();
    setup.readings(0, Some(0), w)[0].holds
}

/// The law of the time or one that goes further; the exact law, only itself.
#[test]
fn a_law_that_goes_further_is_read() {
    let d = data("");
    let mut w = d.new_world();
    let p = d.politics.as_ref().unwrap();
    let jap = index(&w, "JAP");
    let any = r#"AnyLaw(["male_suffrage", "universal_suffrage"])"#;
    assert!(!holds(&d, &w, "JAP", any));
    for (law, exact) in [("male_suffrage", true), ("universal_suffrage", false)] {
        let l = p.law(law).unwrap();
        w.politics.laws[jap][usize::from(p.laws[l].group)] = Some(l as u16);
        assert!(holds(&d, &w, "JAP", any), "{law}");
        assert_eq!(holds(&d, &w, "JAP", r#"Law("male_suffrage")"#), exact);
    }
}

/// The agreements: the occupation of the Ruhr is in force and then ended; the alliance of France
/// and Poland binds either to the other, by its clause and no other.
#[test]
fn the_agreements_are_read() {
    let d = data("");
    let mut w = d.new_world();
    let ended = r#"AgreementEnded("ruhr_occupation")"#;
    assert!(!holds(&d, &w, "GER", ended));
    let a = (w.treaties.agreements.iter())
        .find(|a| a.key == "ruhr_occupation")
        .expect("in force in 1925");
    let id = a.id;
    w.treaties.end(id, 1925);
    assert!(holds(&d, &w, "GER", ended));
    assert!(holds(&d, &w, "FRA", r#"AgreementWith("defence", "POL")"#));
    assert!(holds(&d, &w, "POL", r#"AgreementWith("defence", "FRA")"#));
    assert!(!holds(
        &d,
        &w,
        "FRA",
        r#"AgreementWith("border_guarantee", "POL")"#
    ));
    assert!(!holds(&d, &w, "GER", r#"AgreementWith("defence", "POL")"#));
}

/// Who holds a state: the country, or a subject of it.
#[test]
fn the_holder_of_a_state_is_read() {
    let d = data("");
    let mut w = d.new_world();
    let state = r#"Holds("CHN-LN")"#;
    assert!(holds(&d, &w, "CHN", state));
    assert!(!holds(&d, &w, "JAP", state));
    let (chn, jap) = (index(&w, "CHN"), index(&w, "JAP"));
    w.borders.subjects = vec![None; w.countries.len()];
    w.borders.subjects[chn] = Some(bf_sim::borders::op::Subject {
        overlord: jap as u16,
        kind: bf_sim::scenario::SubjectKind::Protectorate,
        since: Date::new(1932, 3, 1),
    });
    assert!(holds(&d, &w, "JAP", state));
}

/// The bond: a subject of 1925 is sovereign once the borders say so, not before.
#[test]
fn sovereignty_is_read() {
    let d = data("");
    let mut w = d.new_world();
    assert!(!holds(&d, &w, "CAN", "Sovereign"));
    assert!(holds(&d, &w, "GBR", "Sovereign"));
    w.borders.subjects = vec![None; w.countries.len()];
    assert!(holds(&d, &w, "CAN", "Sovereign"));
    let can = index(&w, "CAN");
    w.econ.regions.retain(|r| usize::from(r.market) != can);
    assert!(!holds(&d, &w, "CAN", "Sovereign"), "it holds no land");
}

/// The currency: neither on nor off gold without the rule; with it Britain opens on gold.
#[test]
fn the_currency_is_read() {
    let d = data("");
    let w = d.new_world();
    assert!(!holds(&d, &w, "GBR", "OnGold") && !holds(&d, &w, "GBR", "OffGold"));
    let mut w = d.new_world();
    w.gold.countries = vec![Default::default(); w.countries.len()];
    let gbr = index(&w, "GBR");
    w.gold.countries[gbr].regime = bf_sim::econ::gold::Regime::Gold;
    assert!(holds(&d, &w, "GBR", "OnGold") && !holds(&d, &w, "GBR", "OffGold"));
    w.gold.countries[gbr].regime = bf_sim::econ::gold::Regime::Control;
    assert!(!holds(&d, &w, "GBR", "OnGold") && holds(&d, &w, "GBR", "OffGold"));
}

/// The war: between the two, whoever declared it. No entry of the data asks for it yet.
#[test]
fn a_war_is_read() {
    let d = data("");
    let mut w = d.new_world();
    let war = r#"AtWarWith("CHN")"#;
    assert!(!holds(&d, &w, "JAP", war));
    let (chn, jap) = (index(&w, "CHN") as u16, index(&w, "JAP") as u16);
    w.war.conflicts.wars.push(bf_sim::war::crisis::War {
        id: 1,
        side_a: vec![jap],
        side_b: vec![chn],
        crisis: 1,
        demand: bf_sim::treaty::Proposal {
            side_a: vec!["JAP".into()],
            side_b: vec!["CHN".into()],
            clauses: Vec::new(),
            term_years: None,
            notice_years: 0,
        },
        since: (1931, 9, 18),
    });
    assert!(holds(&d, &w, "JAP", war));
    assert!(holds(&d, &w, "CHN", r#"AtWarWith("JAP")"#));
    assert!(!holds(&d, &w, "GBR", war));
}
