//! The economic crisis of each country (`docs/confidence.pt-BR.md`, "Crise econômica"): what is
//! lit, since when, and what closes it. Read from what the simulation measures, never from a date.
//! Not the diplomatic crisis (`crate::crisis`).

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::{Date, Fixed};
use serde::{Deserialize, Serialize};

/// DESIGN VALUE: the plants' profit this far under its trend, per mille, is a fall.
pub const PROFIT_FALL: i32 = 200;
/// DESIGN VALUE: months of such a fall in a row that light the sign.
pub const PROFIT_MONTHS: u8 = 3;
/// DESIGN VALUE: the jobless this far over their trend, per mille of the workforce.
pub const JOBLESS_RISE: i32 = 50;
/// DESIGN VALUE: weeks in a row with the gold cover under the legal one.
pub const GOLD_WEEKS: u16 = 13;
/// DESIGN VALUE: months in a row with nothing lit before the crisis may close.
pub const CALM_MONTHS: u8 = 12;

/// The signs, in the order of the masks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// A run on the banks: opens the crisis alone.
    Run,
    Profit,
    Jobless,
    Gold,
}

impl Sign {
    pub const ALL: [Sign; 4] = [Sign::Run, Sign::Profit, Sign::Jobless, Sign::Gold];
}

/// An open crisis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crisis {
    pub since: Date,
    /// What was lit the day it opened, by [`Sign::ALL`].
    pub opened_by: [bool; 4],
    /// The levels of before the fall, that the exit compares with: the trend goes down with a
    /// long depression, and would call its bottom normal.
    pub profit: Fixed,
    pub jobless: Fixed,
    /// Months in a row with nothing lit.
    pub calm: u8,
}

impl Crisis {
    /// The profit from which the exit counts it as back.
    pub fn profit_back(&self) -> Fixed {
        self.profit - self.profit.abs().mul_ratio(i64::from(PROFIT_FALL), 1000)
    }

    /// The jobless up to which the exit counts them as back.
    pub fn jobless_back(&self) -> Fixed {
        self.jobless + Fixed::from_raw(i64::from(JOBLESS_RISE))
    }
}

/// The month's reading of one country.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slump {
    pub profit: Fixed,
    /// The profit's fall under its trend, per mille of the trend (a gain negative).
    pub fall: i32,
    /// Months in a row with the fall past [`PROFIT_FALL`].
    pub weak: u8,
    /// Who has no job (`polity::measure::jobless`), and its trend.
    pub jobless: Fixed,
    pub trend: Option<Fixed>,
    /// By [`Sign::ALL`].
    pub lit: [bool; 4],
    pub open: Option<Crisis>,
}

/// `GameWorld::slump`: by country; empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlumpState {
    pub countries: Vec<Slump>,
}

impl SlumpState {
    pub fn is_empty(&self) -> bool {
        self.countries.is_empty()
    }

    /// `country` begins again under another owner: what was read of it is gone.
    pub fn forget(&mut self, country: usize) {
        if let Some(s) = self.countries.get_mut(country) {
            *s = Slump::default();
        }
    }
}

impl HashState for SlumpState {
    fn hash_state(&self, h: &mut StateHasher) {
        let mask = |v: &[bool; 4]| {
            v.iter()
                .enumerate()
                .fold(0, |m, (i, &on)| m | u8::from(on) << i)
        };
        h.write_len(self.countries.len());
        for s in &self.countries {
            s.profit.hash_state(h);
            h.write_i64(i64::from(s.fall));
            h.write_u8(s.weak);
            s.jobless.hash_state(h);
            h.write_u8(u8::from(s.trend.is_some()));
            s.trend.unwrap_or(Fixed::ZERO).hash_state(h);
            h.write_u8(mask(&s.lit));
            h.write_u8(u8::from(s.open.is_some()));
            if let Some(c) = &s.open {
                c.since.hash_state(h);
                h.write_u8(mask(&c.opened_by));
                c.profit.hash_state(h);
                c.jobless.hash_state(h);
                h.write_u8(c.calm);
            }
        }
    }
}
