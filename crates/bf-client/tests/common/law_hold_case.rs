//! Land laws that take hold little by little (switch `laws_take_hold`; `tests/law_hold_layout.rs`,
//! `tests/shots_bills.rs`), put in by hand in Brazil in January 1928 with the treasury short.
#![allow(dead_code)]

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use bf_sim::rollout::{Rollout, WHOLE};
use laplace_schelling::calendar::Date;

/// The rules the case needs, for `BF_RULES`.
pub const RULES: &str = "banking_law,who_governs,law_takes_time,laws_take_hold";

/// The game data with [`RULES`] on.
pub fn data(root: &std::path::Path) -> GameData {
    let mut d = GameData::load(root).expect("game data");
    d.switches = d.switches.with(RULES).expect("switches");
    d
}

/// Brazil, played, with the last of `parts` (land laws, percentages of the country) in force.
pub fn brazil(d: &GameData, parts: &[(&str, u32)]) -> Session {
    let from = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, from, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    let start = Date::new(1928, 1, 3);
    s.sim.run_until(start);
    let w = s.sim.world_mut();
    let p = d.politics.as_deref().expect("politics");
    let c = w.countries.iter().position(|(_, c)| c.tag == "BRA");
    let c = c.expect("BRA");
    let g = p.group("land_tenure").expect("the subject");
    let mut parts: Vec<(u16, u32)> = (parts.iter())
        .map(|(law, pct)| (p.law(law).expect("the law") as u16, WHOLE / 100 * pct))
        .collect();
    let law = parts.last().expect("a law").0;
    parts.sort_unstable();
    w.politics.laws[c][g] = Some(law);
    let since = Date::new(1926, 3, 10);
    w.rollouts.running = vec![Rollout::new(c as u16, g as u16, law, parts, since)];
    let m = &mut w.econ.markets[c];
    m.treasury = m.budget.revenue_avg * 6;
    s
}
