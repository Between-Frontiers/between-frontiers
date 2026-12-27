//! `--sales-out`: how the week's sales close (`bf_sim::econ::sales`), by country and year. The
//! treasury takes whatever the week makes or destroys, so a hole in it shows only here.

use std::collections::BTreeMap;
use std::fmt::Write;

use bf_sim::game::GameWorld;
use laplace_schelling::{Date, Fixed};

#[derive(Clone, Copy, Default)]
struct Year {
    /// The largest money of a week no line explains, and the groups and plants paid that week.
    crumbs: Fixed,
    payees: i64,
    /// What the treasury took, signed.
    rounding: Fixed,
}

#[derive(Default)]
pub struct Log {
    /// The last week read: the book changes only on the day the economy runs.
    last: Vec<Fixed>,
    years: BTreeMap<(usize, i32), Year>,
}

impl Log {
    /// After the day before `d` ran.
    pub fn day(&mut self, w: &GameWorld, d: Date) {
        if w.sales.is_empty() || w.sales.rounding == self.last {
            return;
        }
        self.last.clone_from(&w.sales.rounding);
        let year = d.year - i32::from(d.month == 1 && d.day == 1);
        let mut payees = vec![0i64; w.econ.markets.len()];
        for r in &w.econ.regions {
            payees[r.market as usize] += (r.pops.len() + r.plants.len()) as i64;
        }
        for (mi, (&v, &c)) in w.sales.rounding.iter().zip(&w.sales.crumbs).enumerate() {
            let y = self.years.entry((mi, year)).or_default();
            y.rounding += v;
            if c.abs() > y.crumbs {
                y.crumbs = c.abs();
                y.payees = payees[mi];
            }
        }
    }

    pub fn write(&self, w: &GameWorld, path: &str) -> Result<(), String> {
        let tags: Vec<&str> = w.countries.iter().map(|(_, c)| c.tag.as_str()).collect();
        let mut out = String::from("country,year,unexplained_last_digits,payees,rounding\n");
        for (&(mi, year), y) in &self.years {
            let tag = tags.get(mi).copied().unwrap_or("?");
            let _ = writeln!(
                out,
                "{tag},{year},{},{},{}",
                y.crumbs.raw(),
                y.payees,
                y.rounding
            );
        }
        std::fs::write(path, out).map_err(|e| format!("{path}: {e}"))
    }
}
