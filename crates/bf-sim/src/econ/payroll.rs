//! The state's payroll ahead (docs/state.pt-BR.md, "D1. Folha do Estado"): how many servants and
//! clergy a country will have and what they will cost, for the budget screen. A reading: nothing
//! here changes the world. The month's hiring and lay-offs ([`month_step`], [`hired_from`]) and
//! the week's pay ([`week_pay`]) are the functions the simulation itself runs, so the reading
//! cannot drift from the rule.

use laplace_schelling::Fixed;

use super::levers::{Levers, PAYROLL_CUT_PER_MONTH, collection_of};
use super::monthly::STATE_SHARE;
use super::{Economy, WAGE_WEIGHT, prof, public, workers};

/// Servants or clergy who enter (positive) or leave (negative) in a month, `gap` short of the
/// target: a tenth of what is missing is hired; the excess leaves only over a payroll the
/// government `fixed`, a [`PAYROLL_CUT_PER_MONTH`]th of it.
pub(crate) fn month_step(gap: i64, fixed: bool) -> i64 {
    match gap {
        1.. => (gap / 10).max(1),
        0 => 0,
        ..0 if fixed => -(-gap / PAYROLL_CUT_PER_MONTH).max(1),
        ..0 => 0,
    }
}

/// The trade the state hires from: the peasants while there are more of them than missing posts,
/// then the labourers.
pub(crate) fn hired_from(peasants: i64, gap: i64) -> usize {
    if peasants > gap {
        prof::PEASANT
    } else {
        prof::LABORER
    }
}

/// A week's pay of `size` people of profession `pi` on the state's payroll: the country's going
/// `wage` by the profession's weight, at `public_pay` over the private wage, of which the treasury
/// meets the share `paid` (`public::pay_share`).
pub(crate) fn week_pay(wage: Fixed, pi: usize, public_pay: Fixed, size: i64, paid: Fixed) -> Fixed {
    wage * WAGE_WEIGHT[pi] * public_pay * workers(size) * paid
}

/// The payroll of a country some months ahead. The soldiers are not in it: their number follows
/// the forces, not this lever.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ahead {
    pub months: u16,
    /// Civil servants and clergy, in people (posts are the workers among them).
    pub servants: i64,
    pub clergy: i64,
    /// Servants missing where there are too few to collect every tax; those to spare elsewhere do
    /// not make up for them.
    pub missing: i64,
    /// What the servants and the clergy cost in a week paid in full, in real units.
    pub full: Fixed,
    /// What the treasury pays of it with the cash it has today.
    pub paid: Fixed,
    /// Share of the taxes due that the servants can collect, 0–1, over the population. The rule
    /// reads it only with `Switches::fiscal_capacity`.
    pub collects: Fixed,
}

/// A country's payroll as it stands, with all the months ahead need: the screen keeps it and asks
/// what a payroll only considered would do, without the world.
#[derive(Clone, Debug, PartialEq)]
pub struct Payroll {
    regions: Vec<Region>,
    wage: Fixed,
    worth: Fixed,
    /// Share of the pay the treasury meets with the cash it has (`public::pay_share`).
    pub paid: Fixed,
    /// In the metropole and in the colonies.
    pub soldiers: [i64; 2],
    /// The pay of those in the metropole over the soldier's wage (`war::conscript::soldier_pay`).
    /// Whoever reads the payroll fills it; 1 without the rule of the conscripts' pay.
    pub soldier_pay: Fixed,
}

/// A region's people, its servants and clergy, and the peasants and labourers to hire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    people: i64,
    have: [i64; 2],
    hands: [i64; 2],
}

const POSTS: [usize; 2] = [prof::CIVIL_SERVANT, prof::CLERGY];

fn share(pi: usize) -> i64 {
    STATE_SHARE.iter().find(|s| s.0 == pi).map_or(0, |s| s.1)
}

/// Country `ci`'s payroll at each of `months` (ascending; 0 is today) were its levers `levers`
/// ([`Payroll::ahead`]).
pub fn ahead(
    econ: &Economy,
    ci: usize,
    levers: &Levers,
    wage: Fixed,
    worth: Fixed,
    months: &[u16],
) -> Vec<Ahead> {
    Payroll::read(econ, ci, wage, worth).map_or_else(Vec::new, |p| p.ahead(levers, months))
}

impl Payroll {
    /// `wage` is the country's entry of `monthly::market_wages`; `worth`, what a servant is worth
    /// with the offices' computers (`admin::efficiency`, 1 without them).
    pub fn read(econ: &Economy, ci: usize, wage: Fixed, worth: Fixed) -> Option<Self> {
        let paid = public::pay_share(econ.markets.get(ci)?);
        let here = || (econ.regions.iter()).filter(|r| usize::from(r.market) == ci);
        let regions = here().map(|r| {
            let size = |p: usize| r.pops[p].size;
            Region {
                people: r.population(),
                have: POSTS.map(size),
                hands: [size(prof::PEASANT), size(prof::LABORER)],
            }
        });
        Some(Self {
            regions: regions.collect(),
            wage,
            worth,
            paid,
            soldiers: [false, true].map(|colony| {
                let there = here().filter(|r| r.colony == colony);
                there.map(|r| r.pops[prof::SOLDIER].size).sum()
            }),
            soldier_pay: Fixed::ONE,
        })
    }

    pub fn people(&self) -> i64 {
        self.regions.iter().map(|r| r.people).sum()
    }

    /// The servants that collect every tax, with the worth of each.
    pub fn needed(&self) -> i64 {
        self.regions.iter().map(|r| self.needed_in(r)).sum()
    }

    fn needed_in(&self, r: &Region) -> i64 {
        let needed = r.people * share(prof::CIVIL_SERVANT) / 1000;
        let worth = self.worth.max(Fixed::ONE).raw();
        // Rounded up: with one servant fewer some tax is lost.
        (needed * Fixed::ONE.raw() + worth - 1) / worth
    }

    /// The people of `per_mille` servants or clergy per thousand.
    pub fn target(&self, per_mille: u16) -> i64 {
        let of = |r: &Region| r.people * i64::from(per_mille) / 1000;
        self.regions.iter().map(of).sum()
    }

    /// A week's pay in full of `size` people of profession `pi` at the pay of `levers`.
    pub fn pay(&self, pi: usize, size: i64, levers: &Levers) -> Fixed {
        week_pay(self.wage, pi, levers.public_pay(), size, Fixed::ONE)
    }

    /// A week's pay in full of the soldiers at the pay of `levers`.
    pub fn soldiers_pay(&self, levers: &Levers) -> Fixed {
        let [home, colonies] = self.soldiers.map(|n| self.pay(prof::SOLDIER, n, levers));
        home * self.soldier_pay + colonies
    }

    /// The payroll at each of `months` (ascending; 0 is today) were the levers `levers`.
    ///
    /// It holds the population, the wage and the treasury's cash as they are today: births,
    /// migration, and what the payroll itself does to the cash are not forecast, and the screen
    /// says so. Men called up from the state's posts (`econ::called`) are counted as gone for good.
    pub fn ahead(&self, levers: &Levers, months: &[u16]) -> Vec<Ahead> {
        let mut regions = self.regions.clone();
        let mut out = Vec::with_capacity(months.len());
        let mut now = 0;
        for &at in months {
            while now < at {
                for r in &mut regions {
                    r.month(levers.payroll());
                }
                now += 1;
            }
            out.push(self.reading(at, &regions, levers));
        }
        out
    }

    fn reading(&self, months: u16, regions: &[Region], levers: &Levers) -> Ahead {
        let mut a = Ahead {
            months,
            servants: 0,
            clergy: 0,
            missing: 0,
            full: Fixed::ZERO,
            paid: Fixed::ZERO,
            collects: Fixed::ONE,
        };
        let public_pay = levers.public_pay();
        let (mut met, mut all) = (0i128, 0i128);
        for r in regions {
            a.servants += r.have[0];
            a.clergy += r.have[1];
            a.missing += (self.needed_in(r) - r.have[0]).max(0);
            for (pi, n) in POSTS.into_iter().zip(r.have) {
                a.full += week_pay(self.wage, pi, public_pay, n, Fixed::ONE);
                a.paid += week_pay(self.wage, pi, public_pay, n, self.paid);
            }
            let needed = r.people * share(prof::CIVIL_SERVANT) / 1000;
            let collected = collection_of(needed, r.have[0], self.worth);
            met += i128::from(collected.raw()) * i128::from(r.people);
            all += i128::from(r.people);
        }
        if all > 0 {
            a.collects = Fixed::from_raw((met / all) as i64);
        }
        a
    }
}

impl Region {
    /// A month's hiring and lay-offs, with the payroll `fixed` or the rule's.
    fn month(&mut self, fixed: Option<[i64; 2]>) {
        for (i, pi) in POSTS.into_iter().enumerate() {
            let target = self.people * fixed.map_or(share(pi), |f| f[i]) / 1000;
            let gap = target - self.have[i];
            let step = month_step(gap, fixed.is_some());
            if step < 0 {
                let n = (-step).min(self.have[i]);
                self.have[i] -= n;
                self.hands[1] += n;
            } else if step > 0 {
                let from = usize::from(hired_from(self.hands[0], gap) != prof::PEASANT);
                let n = step.min(self.hands[from]);
                self.hands[from] -= n;
                self.have[i] += n;
            }
        }
    }
}
