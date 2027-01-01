//! The advantage of the other regime (switch `regime_contrast`, `polity::contrast`) on the real
//! scenario: the same years of crisis in the market economies, with the planned one growing or
//! falling with them.

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::state::YearRecord;
use bf_sim::foreign_stakes::PLANNED_OWNERSHIP;
use bf_sim::game::Session;
use bf_sim::polity::contrast;
use laplace_schelling::{Date, Fixed};

fn data(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

/// Pressure of the movement for a planned economy in every country after the January politics of
/// 1926, with the GDP of the market economies a tenth lower than the year before and that of the
/// planned ones changed by `planned` per mille.
fn pressures(planned: i64) -> Vec<(bool, u16)> {
    let d = data("regime_contrast");
    let mut s = Session::new(
        d.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(d.rules()),
    );
    s.sim.run_until(Date::new(1925, 12, 30));
    let w = s.sim.world_mut();
    // No economy is planned yet in 1925: the Soviet Union's plan comes early.
    let sov = (w.countries.iter().position(|(_, c)| c.tag == "SOV")).unwrap();
    let p = d.politics.as_ref().unwrap();
    let plan = (p.laws.iter().position(|l| l.key == "planned_economy")).unwrap();
    w.politics.laws[sov][usize::from(p.laws[plan].group)] = Some(plan as u16);
    w.econ.markets[sov].laws.effects[0].state_ownership = PLANNED_OWNERSHIP;
    let sides = contrast::sides(&d.catalogue, w);
    let mut people = vec![0i64; sides.len()];
    for r in &w.econ.regions {
        people[usize::from(r.market)] += r.pops.iter().map(|p| p.size).sum::<i64>();
    }
    w.econ.history.clear();
    for (i, side) in sides.iter().enumerate() {
        let change = if side.planned { planned } else { -100 };
        w.econ.history.push(YearRecord {
            year: 1924,
            market: i as u16,
            population: people[i],
            gdp: w.econ.markets[i]
                .gdp_running
                .mul_div(Fixed::from_int(1000), Fixed::from_int(1000 + change)),
            literacy: Fixed::ZERO,
            urban: Fixed::ZERO,
            basic_needs: Fixed::ZERO,
        });
    }
    for (i, _) in sides.iter().enumerate() {
        let gdp = w.econ.markets[i].gdp_running;
        let old = w.econ.history[i].clone();
        w.econ.history.push(YearRecord {
            year: 1925,
            gdp,
            ..old
        });
    }
    s.sim.run_until(Date::new(1926, 1, 3));
    let w = s.world();
    let k = (d.politics.as_ref().unwrap())
        .movement("planned_economy")
        .unwrap();
    (sides.iter().zip(&w.politics.movements))
        .map(|(s, m)| (s.planned, m[k].pressure))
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
        assert!(all.iter().all(|(planned, p)| !planned || *p == 0));
        all.iter().map(|(_, p)| u32::from(*p)).sum::<u32>()
    };
    let (growing, falling) = (pushed(200), pushed(-100));
    println!("sum of the pressures: growing {growing}, falling {falling}");
    assert!(growing > 2 * falling, "{growing} against {falling}");
}
