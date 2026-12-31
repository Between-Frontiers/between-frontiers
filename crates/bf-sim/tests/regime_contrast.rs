//! The advantage of the other regime (switch `regime_contrast`, `polity::contrast`) on the real
//! scenario: the same years of crisis in the market economies, with the planned one growing or
//! falling with them.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::state::YearRecord;
use bf_sim::game::Session;
use laplace_schelling::{Date, Fixed};

fn data(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

/// Pressure of the movement for a planned economy in every country after a month, with the GDP of
/// the market economies falling a tenth in 1924 and that of the Soviet Union changing by
/// `soviet` per mille.
fn pressures(soviet: i64) -> Vec<(String, u16)> {
    let d = data("regime_contrast");
    let mut w = d.new_world();
    w.econ.history.clear();
    for (year, crisis) in [(1923, false), (1924, true)] {
        for (i, (_, c)) in w.countries.iter().enumerate() {
            let change = match (crisis, c.tag == "SOV") {
                (false, _) => 0,
                (true, true) => soviet,
                (true, false) => -100,
            };
            w.econ.history.push(YearRecord {
                year,
                market: i as u16,
                population: 1_000_000,
                gdp: Fixed::from_int(1000 + change),
                literacy: Fixed::ZERO,
                urban: Fixed::ZERO,
                basic_needs: Fixed::ZERO,
            });
        }
    }
    let mut s = Session::new(w, 1925, Date::new(1925, 1, 1), 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 2, 2));
    let w = s.sim.world();
    let k = (d.politics.as_ref().unwrap())
        .movement("planned_economy")
        .unwrap();
    (w.countries.iter().zip(&w.politics.movements))
        .map(|((_, c), m)| (c.tag.clone(), m[k].pressure))
        .collect()
}

#[test]
fn off_the_movement_is_not_in_the_catalogue() {
    let has = |rules: &str| {
        (data(rules).politics.as_ref().unwrap())
            .movement("planned_economy")
            .is_some()
    };
    assert!(!has(""));
    assert!(has("regime_contrast"));
}

/// The crisis alone does not make the movement: it takes a planned economy that does better.
#[test]
fn it_takes_the_crisis_here_and_the_growth_there() {
    let pushed = |soviet| {
        let all = pressures(soviet);
        assert!(all.iter().all(|(t, p)| t != "SOV" || *p == 0));
        all.iter().map(|(_, p)| u32::from(*p)).sum::<u32>()
    };
    let (growing, falling) = (pushed(200), pushed(-100));
    println!("sum of the pressures: growing {growing}, falling {falling}");
    assert!(growing > 2 * falling, "{growing} against {falling}");
}
