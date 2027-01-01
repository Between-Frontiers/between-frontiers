//! Who was a market of its own keeps its trade when it leaves (`Switches::own_market_keeps_trade`,
//! docs/borders.pt-BR.md, "Quem já era mercado próprio").

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::borders::independence::{How, Record};
use bf_sim::borders::op::{self, Operation, Terms};
use bf_sim::data::GameData;
use bf_sim::econ::trade::secession_pairs;
use bf_sim::game::GameWorld;
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn ix(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// `op` runs on `date`, and the independence of `unit` from Britain goes into the history.
fn leaves(w: &mut GameWorld, unit: &str, date: Date, op: Operation) {
    w.borders.pending = vec![op];
    op::run_pending(w, &data().border_rules, date);
    assert!(w.borders.refused.is_empty(), "{:?}", w.borders.refused);
    let owner = ix(w, "GBR") as u16;
    w.independence.history.push(Record {
        date,
        unit: unit.into(),
        owner,
        how: How::Agreement,
    });
}

fn nigeria(overlord: Option<&str>) -> Operation {
    let states = [
        "NGA-BENUE-NIGER",
        "NGA-BORNU-ADAMAWA",
        "NGA-EASTERN",
        "NGA-KANO-SOKOTO",
        "NGA-WESTERN",
    ];
    Operation::Secede {
        from: "GBR".into(),
        states: states.iter().map(|s| s.to_string()).collect(),
        tag: "NGA".into(),
        overlord: overlord.map(str::to_owned),
        signatories: vec!["GBR".into()],
        terms: Terms::default(),
    }
}

fn free(tag: &str) -> Operation {
    Operation::Status {
        tag: tag.into(),
        overlord: None,
    }
}

const DAY: Date = Date {
    year: 1925,
    month: 1,
    day: 2,
};

#[test]
fn the_raj_gets_no_preference_it_never_had() {
    let mut w = data().new_world();
    leaves(&mut w, "RAJ", DAY, free("RAJ"));
    let raj = (ix(&w, "GBR"), ix(&w, "RAJ"), Fixed::ONE);
    assert_eq!(secession_pairs(&w, &DAY, false), [raj]);
    assert_eq!(secession_pairs(&w, &DAY, true), []);
}

#[test]
fn a_colony_is_the_same_with_and_without_the_switch() {
    let mut w = data().new_world();
    leaves(&mut w, "NGA", DAY, nigeria(None));
    for months in [0, 12, 290, 300] {
        let date = Date::new(1925 + months / 12, 1 + (months % 12) as u8, 2);
        let off = secession_pairs(&w, &date, false);
        assert_eq!(off.len(), usize::from(months < 300));
        assert_eq!(secession_pairs(&w, &date, true), off);
    }
}

/// A colony that leaves as a dominion and ends the bond later: its preference counts from the day
/// it left the market, and the end of the bond does not start it again.
#[test]
fn the_end_of_a_bond_does_not_start_the_preference_again() {
    let mut w = data().new_world();
    leaves(&mut w, "NGA", DAY, nigeria(Some("GBR")));
    let later = Date::new(1935, 1, 2);
    leaves(&mut w, "NGA", later, free("NGA"));
    let (off, on) = (
        secession_pairs(&w, &later, false),
        secession_pairs(&w, &later, true),
    );
    assert_eq!(off.len(), 2);
    assert_eq!(on, off[..1]);
    assert!(on[0].2 < Fixed::ONE);
}
