//! The men in basic instruction (switch `basic_training`, off; the owner's DF10-A). Design in
//! `docs/war.pt-BR.md`, "Os recrutas em instrução".
//!
//! A recruit learns for the weeks his type takes to train and only then stands in the line. He
//! stays in his formation all the while: what the army eats, is paid, wears and takes from the
//! trades does not read this module. The country keeps only how many are learning and the weeks
//! they lack; the fronts, the garrisons and the weighing of forces read the army without them
//! ([`line`]).
//!
//! - **In peace** the army changes its men by the term they serve ([`InstructionRule::entrants`]):
//!   one comes in untrained, one who served goes home, and the size stays.
//! - **The growth of January** counts in the army at once, as the size in peace does, and comes
//!   in over the year; until each is trained he is out of the line.
//! - **A called-up reservist** was trained already, and the colonial troops are outside the rule.
//! - One penalty only: with the switch on, a recruit does not lower his formation's training.

use std::borrow::Cow;

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::calc::apportion;
use super::catalogue::{Domain, Military};
use super::state::{CountryWar, Formation, men};
use super::system::conscripts_of;
use crate::game::GameWorld;

/// `data/military/peace.ron`, `instruction`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionRule {
    /// Officers and long-service sergeants of an army of conscripts, per mille of it.
    pub career_mille: u32,
    /// Months a volunteer and the career men serve.
    pub volunteer_months: u32,
    /// Months a conscript serves, by the `conscription` effect in force: (least effect, months),
    /// where the reserve by cohort does not say.
    pub months: Vec<(i32, u16)>,
}

impl InstructionRule {
    pub fn validate(&self) -> Result<(), String> {
        if self.career_mille > 1000 {
            return Err("instruction.career_mille is per mille of the army".into());
        }
        if self.volunteer_months == 0 {
            return Err("instruction.volunteer_months must be positive".into());
        }
        if !self.months.windows(2).all(|w| w[0].0 < w[1].0)
            || self.months.first().is_none_or(|m| m.0 != 0)
        {
            return Err("instruction.months must start at 0 and ascend".into());
        }
        Ok(())
    }

    /// The months of service under `law` where nothing else says.
    pub fn months(&self, law: i32) -> u16 {
        self.months
            .iter()
            .rev()
            .find(|(least, _)| law >= *least)
            .map_or(0, |m| m.1)
    }

    /// The men who come in a week to keep an army of `army`, of which the law takes `drafted` a
    /// year for `months`: each kind over the weeks of its term.
    pub fn entrants(&self, army: i64, drafted: i64, months: u16) -> i64 {
        let army = army.max(0);
        let most = army * i64::from(1000 - self.career_mille.min(1000)) / 1000;
        let conscripts = if months == 0 {
            0
        } else {
            conscripts_of(army, drafted, months).min(most)
        };
        let of = |n: i64, months: i64| n * 12 / (52 * months.max(1));
        of(conscripts, i64::from(months)) + of(army - conscripts, i64::from(self.volunteer_months))
    }
}

/// The men of a country in instruction.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryInstruction {
    pub country: u16,
    /// Counted in the army since January and still to come in.
    pub waiting: i64,
    /// Those learning, by the weeks they lack: the first join the line next week.
    pub left: Vec<i64>,
}

impl CountryInstruction {
    pub fn men(&self) -> i64 {
        self.waiting + self.left.iter().sum::<i64>()
    }

    /// `n` men come in for `weeks` of instruction.
    pub fn enter(&mut self, n: i64, weeks: u32) {
        let at = weeks.max(1) as usize;
        if n <= 0 {
            return;
        }
        if self.left.len() < at {
            self.left.resize(at, 0);
        }
        self.left[at - 1] += n;
    }

    /// `n` men spread over the formations by their men, each for the weeks of its type.
    pub fn enter_army(&mut self, mil: &Military, formations: &[Formation], n: i64) {
        let list: Vec<&Formation> = formations.iter().filter(|f| standing(mil, f)).collect();
        let weights: Vec<Fixed> = list.iter().map(|f| Fixed::from_int(men(mil, f))).collect();
        for (f, n) in list.iter().zip(apportion(n.max(0) as u64, &weights)) {
            self.enter(n as i64, weeks_of(mil, f));
        }
    }

    /// A week goes by: who lacked one joins the line.
    pub fn pass(&mut self) {
        if !self.left.is_empty() {
            self.left.remove(0);
        }
    }

    /// The classes of a year like this one: `n` men came in each week.
    pub fn steady(&mut self, mil: &Military, formations: &[Formation], n: i64) {
        let mut week = Self::default();
        week.enter_army(mil, formations, n);
        for (i, n) in week.left.iter().enumerate() {
            for w in 1..=i as u32 + 1 {
                self.enter(*n, w);
            }
        }
    }

    /// The men who come in this week: the `entrants` who replace those going home, and the
    /// growth of January at their pace, or faster so as to be over in `weeks_left`. The growth
    /// takes the places first: nobody goes home while the army is short of its new size.
    /// `replace` is false while a mobilization keeps everyone under arms.
    pub fn intake(&mut self, entrants: i64, weeks_left: i64, replace: bool) -> i64 {
        let pace = (self.waiting + weeks_left.max(1) - 1) / weeks_left.max(1);
        let grown = self.waiting.min(entrants.max(pace)).max(0);
        self.waiting -= grown;
        grown
            + if replace {
                (entrants - grown).max(0)
            } else {
                0
            }
    }

    /// No more men than the `army` has: what it lost by other ways (a disbanding, a division, a
    /// defeat) comes off the last to come in.
    pub fn fit(&mut self, army: i64) {
        let mut over = (self.men() - army.max(0)).max(0);
        let cut = over.min(self.waiting);
        self.waiting -= cut;
        over -= cut;
        for n in self.left.iter_mut().rev() {
            let cut = over.min(*n);
            *n -= cut;
            over -= cut;
        }
        while self.left.last() == Some(&0) {
            self.left.pop();
        }
    }
}

/// The men in instruction, by country; empty with the switch off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstructionState {
    /// Sorted by country.
    pub countries: Vec<CountryInstruction>,
}

impl InstructionState {
    pub fn is_empty(&self) -> bool {
        self.countries.is_empty()
    }

    pub fn of(&self, country: usize) -> Option<&CountryInstruction> {
        self.countries
            .binary_search_by_key(&country, |c| usize::from(c.country))
            .ok()
            .map(|i| &self.countries[i])
    }
}

impl HashState for InstructionState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.countries.len());
        for c in &self.countries {
            h.write_u16(c.country);
            h.write_i64(c.waiting);
            h.write_i64_slice(&c.left);
        }
    }
}

/// The formations that hold recruits: the land ones of the metropole, the called-up out.
pub fn standing(mil: &Military, f: &Formation) -> bool {
    mil.types[f.unit as usize].domain == Domain::Land && !f.called_up && !f.colonial
}

/// The men of those formations.
pub fn standing_men(mil: &Military, c: &CountryWar) -> i64 {
    c.formations
        .iter()
        .filter(|f| standing(mil, f))
        .map(|f| men(mil, f))
        .sum()
}

/// The weeks a formation's type takes to train.
pub fn weeks_of(mil: &Military, f: &Formation) -> u32 {
    mil.spec(f.unit, f.generation as usize)
        .training_weeks
        .max(1)
}

/// The part of the standing formations that is in the line: all but the men in instruction, from
/// each formation in proportion.
#[derive(Clone, Copy, Debug)]
pub struct InLine {
    keep: i64,
    army: i64,
}

impl InLine {
    /// `None` when nobody of `country` learns, as with the switch off.
    pub fn of(mil: &Military, world: &GameWorld, country: usize, c: &CountryWar) -> Option<Self> {
        let learning = world.instruction.of(country).map_or(0, |i| i.men());
        if learning <= 0 {
            return None;
        }
        let army = standing_men(mil, c);
        (army > 0).then(|| Self {
            keep: (army - learning).max(0),
            army,
        })
    }

    /// What the line has of `x`, which formation `f` holds.
    pub fn part(&self, mil: &Military, f: &Formation, x: Fixed) -> Fixed {
        if standing(mil, f) {
            x.mul_ratio(self.keep, self.army)
        } else {
            x
        }
    }
}

/// `c` as it fights and garrisons: without the men in instruction and the equipment they hold
/// ([`InLine`]). With the switch off, `c` itself.
pub fn line<'a>(
    mil: &Military,
    world: &GameWorld,
    country: usize,
    c: &'a CountryWar,
) -> Cow<'a, CountryWar> {
    let Some(of) = InLine::of(mil, world, country, c) else {
        return Cow::Borrowed(c);
    };
    let mut out = c.clone();
    for f in &mut out.formations {
        for i in 0..f.equipment.len() {
            f.equipment[i].1 = of.part(mil, f, f.equipment[i].1);
        }
        f.elements = of.part(mil, f, f.elements);
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule() -> InstructionRule {
        InstructionRule {
            career_mille: 150,
            volunteer_months: 84,
            months: vec![(0, 0), (300, 12), (800, 24)],
        }
    }

    /// The share of an army of a million in instruction with 16 weeks, in tenths of a per cent.
    fn share(drafted: i64, months: u16) -> i64 {
        rule().entrants(1_000_000, drafted, months) * 16 / 1000
    }

    /// The table of the design: 26, 17 and 13 % with 12, 18 and 24 months, 4 % of volunteers;
    /// the career men, who change too, add under one.
    #[test]
    fn the_shares_of_the_design() {
        assert_eq!(share(10_000_000, 12), 268);
        assert_eq!(share(10_000_000, 18), 180);
        assert_eq!(share(10_000_000, 24), 137);
        assert_eq!(share(0, 0), 43);
    }

    /// A man learns the weeks he was told, and the same number comes in and joins the line.
    #[test]
    fn a_class_takes_its_weeks() {
        let mut c = CountryInstruction::default();
        c.enter(100, 3);
        for left in [100, 100, 0] {
            c.pass();
            assert_eq!(c.men(), left);
        }
    }

    /// The growth of January is over in the year and takes the places before anyone goes home.
    #[test]
    fn the_growth_comes_in_over_the_year() {
        let mut c = CountryInstruction {
            waiting: 5200,
            ..Default::default()
        };
        let mut came = 0;
        for w in 0..52 {
            let n = c.intake(10, 52 - w, true);
            assert!((99..=101).contains(&n), "{n}");
            came += n;
        }
        assert_eq!((came, c.waiting), (5200, 0));
        assert_eq!(c.intake(10, 52, true), 10, "then the replacements");
        assert_eq!(c.intake(10, 52, false), 0, "nobody goes home in a war");
        c.waiting = 30;
        assert_eq!(c.intake(40, 52, true), 40, "within the pace of the class");
        assert_eq!(c.waiting, 0);
    }

    /// An army cut below the men in instruction keeps none it does not have.
    #[test]
    fn never_more_than_the_army() {
        let mut c = CountryInstruction {
            waiting: 10,
            left: vec![5, 5, 5],
            ..Default::default()
        };
        c.fit(100);
        assert_eq!(c.men(), 25);
        c.fit(12);
        assert_eq!((c.waiting, c.left.clone()), (0, vec![5, 5, 2]));
        c.fit(0);
        assert_eq!((c.men(), c.left.len()), (0, 0));
    }
}
