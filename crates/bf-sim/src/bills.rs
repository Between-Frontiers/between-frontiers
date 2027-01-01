//! Laws that take time (`Switches::law_takes_time`, off; docs/politics.pt-BR.md, "Prazo e votação
//! das leis"). A law asked for by command becomes a bill, one per country. On the first of each
//! month it moves by a share of its term, read again that day: the form of government sets the
//! base, legitimacy and the division inside the government stretch or shorten it, and an emergency
//! about its subject hurries it if the law has support. At the end it is voted: with support of
//! zero or more it is in force, with less it falls and its subject rests.
//!
//! The form of government, and a country nobody governs yet, stay out: their laws are enacted the
//! next day, as without the switch. Only the player's laws pass here (GO4).

use laplace_schelling::Date;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use crate::game::GameWorld;
use crate::governing::{GoverningSetup, GoverningState};
use crate::house::{self, HouseSetup, Vote};
use crate::politics::{BANKING_GROUP, GOVERNMENT_GROUP, Politics};
use crate::polity::{PUSH_WEIGHT, PoliticsState, STANCE_UNIT, stances};

/// A bill is done at this: millionths of its term.
pub const WHOLE: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseDef {
    pub laws: Vec<String>,
    pub months: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeavyDef {
    pub laws: Vec<String>,
    pub factor: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmergencyDef {
    /// Per mille.
    pub weight: u16,
    /// The law groups it hurries; none for every one.
    pub groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmergenciesDef {
    pub war: EmergencyDef,
    pub bank_run: EmergencyDef,
    pub slump: EmergencyDef,
    pub new_regime: EmergencyDef,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HopelessDef {
    pub support: i32,
    pub months: u8,
}

/// `data/politics/bills.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BillsFile {
    pub base: Vec<BaseDef>,
    /// Per mille of the term, at no legitimacy and at full.
    pub legitimacy: (u16, u16),
    /// Per mille of the term, with the government whole and split in half.
    pub division: (u16, u16),
    /// Per mille of the term, with those who govern for the law, even and against it.
    pub alignment: (u16, u16, u16),
    pub heavy: HeavyDef,
    pub emergencies: EmergenciesDef,
    pub hurry: u16,
    pub hopeless: HopelessDef,
    pub rest_years: u8,
}

/// What hurries a bill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emergency {
    War,
    BankRun,
    Slump,
    NewRegime,
}

const EMERGENCIES: [Emergency; 4] = [
    Emergency::War,
    Emergency::BankRun,
    Emergency::Slump,
    Emergency::NewRegime,
];

/// The file resolved against the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillsSetup {
    government: usize,
    /// Months, by law; `None` for a law that is no form of government.
    base: Vec<Option<u16>>,
    heavy: Vec<u16>,
    /// By [`EMERGENCIES`]: the weight and the law groups.
    emergencies: [(i64, Vec<usize>); 4],
    /// Who votes the bills (`Switches::laws_need_votes`); `None`: the support is weighed.
    pub house: Option<HouseSetup>,
    pub file: BillsFile,
}

impl BillsFile {
    pub fn resolve(&self, p: &Politics) -> Result<BillsSetup, String> {
        let group = |k: &str| p.group(k).ok_or_else(|| format!("no law group {k}"));
        let law = |k: &String| p.law(k).ok_or_else(|| format!("no law {k}"));
        let government = group(GOVERNMENT_GROUP)?;
        let mut base = vec![None; p.laws.len()];
        for row in &self.base {
            for k in &row.laws {
                let l = law(k)?;
                if usize::from(p.laws[l].group) != government || row.months == 0 {
                    return Err(format!("{k}: no form of government, or no months"));
                }
                if base[l].replace(row.months).is_some() {
                    return Err(format!("{k}: two rows"));
                }
            }
        }
        for &l in &p.groups[government].laws {
            if base[usize::from(l)].is_none() {
                return Err(format!("{}: no row", p.laws[usize::from(l)].key));
            }
        }
        let e = &self.emergencies;
        let read = |d: &EmergencyDef| -> Result<(i64, Vec<usize>), String> {
            if d.weight > 1000 {
                return Err("an emergency over 1000".into());
            }
            let groups = d
                .groups
                .iter()
                // Out of the catalogue without `Switches::banking_law`.
                .filter(|k| *k != BANKING_GROUP || p.group(k).is_some())
                .map(|k| group(k))
                .collect::<Result<_, _>>()?;
            Ok((i64::from(d.weight), groups))
        };
        let (l, d, a) = (self.legitimacy, self.division, self.alignment);
        if self.hurry == 0 || [l.0, l.1, d.0, d.1, a.0, a.1, a.2].contains(&0) {
            return Err("a factor of zero".into());
        }
        Ok(BillsSetup {
            government,
            base,
            heavy: (self.heavy.laws.iter())
                .map(|k| law(k).map(|l| l as u16))
                .collect::<Result<_, _>>()?,
            emergencies: [
                read(&e.war)?,
                read(&e.bank_run)?,
                read(&e.slump)?,
                read(&e.new_regime)?,
            ],
            house: None,
            file: self.clone(),
        })
    }
}

/// A law on its way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bill {
    pub country: u16,
    pub law: u16,
    pub since: Date,
    /// Millionths of the term gone.
    pub done: u32,
    /// Months in a row with too little support to go on.
    pub hopeless: u8,
}

/// The subject of a bill that fell, which nobody may bring back before `until`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rest {
    pub country: u16,
    pub law: u16,
    pub fell: Date,
    pub until: Date,
}

/// `GameWorld::bills`; empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BillsState {
    /// One per country at most.
    pub bills: Vec<Bill>,
    pub rests: Vec<Rest>,
    /// (country, law, per mille of the people): who is in the street for each law, measured on the
    /// first of the month for the player's country and those with a bill.
    pub street: Vec<(u16, u16, u16)>,
}

impl HashState for BillsState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.bills.len());
        for b in &self.bills {
            h.write_u16(b.country);
            h.write_u16(b.law);
            b.since.hash_state(h);
            h.write_u32(b.done);
            h.write_u8(b.hopeless);
        }
        h.write_len(self.rests.len());
        for r in &self.rests {
            h.write_u16(r.country);
            h.write_u16(r.law);
            r.fell.hash_state(h);
            r.until.hash_state(h);
        }
        h.write_len(self.street.len());
        for &(c, l, v) in &self.street {
            h.write_u16(c);
            h.write_u16(l);
            h.write_u16(v);
        }
    }
}

impl BillsState {
    pub fn is_empty(&self) -> bool {
        self.bills.is_empty() && self.rests.is_empty() && self.street.is_empty()
    }

    pub fn of(&self, country: usize) -> Option<&Bill> {
        (self.bills.iter()).find(|b| usize::from(b.country) == country)
    }

    /// The bill of `country` is taken back: nothing fell, so nothing rests.
    pub fn withdraw(&mut self, country: usize) {
        self.bills.retain(|b| usize::from(b.country) != country);
    }

    /// `country` begins again under another owner's laws.
    pub fn forget(&mut self, country: usize) {
        self.withdraw(country);
        self.rests.retain(|r| usize::from(r.country) != country);
        self.street.retain(|s| usize::from(s.0) != country);
    }

    /// The bill that fell and keeps law group `group` of `country` at rest.
    pub fn resting(&self, p: &Politics, country: usize, group: usize, date: Date) -> Option<&Rest> {
        self.rests.iter().find(|r| {
            usize::from(r.country) == country
                && usize::from(p.laws[usize::from(r.law)].group) == group
                && date < r.until
        })
    }

    fn street(&self, country: usize, law: usize) -> i32 {
        (self.street.iter())
            .find(|s| usize::from(s.0) == country && usize::from(s.1) == law)
            .map_or(0, |s| i32::from(s.2))
    }
}

/// What a bill meets today: each factor of its term, per mille, and the vote it would get.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    /// Thousandths of a month, from the first day to the vote, as things stand.
    pub term: i64,
    pub base: u16,
    pub legitimacy: i64,
    /// The division of the government with a vote, or how those who govern stand without one.
    pub union: i64,
    /// Whether there is a vote.
    pub votes: bool,
    pub emergency: Option<Emergency>,
    /// What the emergency divides the term by, per mille.
    pub hurry: i64,
    /// From −1000 to 1000, and what the street adds.
    pub support: i32,
    pub street: i32,
    /// The vote of the house, where there is one.
    pub vote: Option<Vote>,
}

impl Reading {
    /// Whether it would pass if it were voted today.
    pub fn passes(&self) -> bool {
        (self.vote).map_or(self.support + self.street >= 0, |v| v.passes())
    }

    /// Whether going on is hopeless: the support is under `floor`, or a house gives the bill less
    /// than half of what it needs.
    fn hopeless(&self, floor: i32) -> bool {
        self.vote.map_or(self.support + self.street < floor, |v| {
            v.yes * 2 < v.needed()
        })
    }

    /// Millionths of the term a month is.
    pub fn step(&self) -> u32 {
        (i64::from(WHOLE) * 1000 / self.term.max(1)).clamp(1, i64::from(WHOLE)) as u32
    }

    /// Months until the vote of a bill that is at `done`, the next first of the month being one.
    pub fn months_left(&self, done: u32) -> u32 {
        WHOLE.saturating_sub(done).div_ceil(self.step()).max(1)
    }
}

/// From `a` at 0 to `b` at 1000.
fn between(a: i64, b: i64, at: i64) -> i64 {
    a + (b - a) * at.clamp(0, 1000) / 1000
}

impl BillsSetup {
    /// Whether `law` waits for a term in `country`; the form of government never does.
    pub fn takes_time(
        &self,
        p: &Politics,
        s: &PoliticsState,
        governing: &GoverningState,
        country: usize,
        law: usize,
    ) -> bool {
        usize::from(p.laws[law].group) != self.government
            && self.base(s, country).is_some()
            && !governing.groups(country).is_empty()
    }

    pub fn is_heavy(&self, law: usize) -> bool {
        self.heavy.contains(&(law as u16))
    }

    fn base(&self, s: &PoliticsState, country: usize) -> Option<u16> {
        let form = s.law_in_force(country, self.government)?;
        self.base[usize::from(form)]
    }

    /// The gravest emergency about law group `group`.
    pub fn emergency(
        &self,
        p: &Politics,
        world: &GameWorld,
        country: usize,
        group: usize,
        date: Date,
    ) -> Option<(Emergency, i64)> {
        let there = |e: Emergency| match e {
            Emergency::War => crate::war::budget::at_war(world, country),
            Emergency::BankRun => (world.confidence.markets.get(country)).is_some_and(|m| m.run),
            Emergency::Slump => {
                (world.slump.countries.get(country)).is_some_and(|s| s.open.is_some())
            }
            Emergency::NewRegime => world.politics.changes.iter().rev().any(|r| {
                usize::from(r.country) == country
                    && usize::from(p.laws[usize::from(r.to)].group) == self.government
                    && date.to_days() - r.date.to_days() < 365
            }),
        };
        let mut worst: Option<(Emergency, i64)> = None;
        for (e, (weight, groups)) in EMERGENCIES.into_iter().zip(&self.emergencies) {
            if (groups.is_empty() || groups.contains(&group))
                && worst.is_none_or(|(_, w)| *weight > w)
                && there(e)
            {
                worst = Some((e, *weight));
            }
        }
        worst
    }

    /// `law` in `country` today; `None` where nobody governs or the law waits for nothing.
    pub fn read(
        &self,
        governing: &GoverningSetup,
        p: &Politics,
        world: &GameWorld,
        country: usize,
        law: usize,
        date: Date,
    ) -> Option<Reading> {
        let s = &world.politics;
        // Before the first day the governments are those it is about to form.
        let formed;
        let who = if world.governing.is_empty() {
            formed = governing.step(p, world, date)?;
            &formed
        } else {
            &world.governing
        };
        if !self.takes_time(p, s, who, country, law) {
            return None;
        }
        let base = self.base(s, country)?;
        let votes = governing.votes(s, country);
        let clout = s.clout.get(country).map_or(&[][..], Vec::as_slice);
        // How each group stands, −1000 to 1000, and the weight of those who govern.
        let stand: Vec<i64> = (stances(p, s, country, law).iter())
            .map(|st| (st.total * 1000 / STANCE_UNIT).clamp(-1000, 1000))
            .collect();
        let house = (self.house.as_ref()).filter(|_| HouseSetup::holds(governing, world, country));
        let seated = match house {
            Some(_) => house::seated(world, &world.house, country),
            None => who.groups(country).to_vec(),
        };
        let inside = || {
            seated.iter().map(|&g| {
                let g = usize::from(g);
                let w = clout.get(g).copied().unwrap_or(0);
                (i64::from(w), stand.get(g).copied().unwrap_or(0))
            })
        };
        let whole: i64 = inside().map(|(w, _)| w).sum::<i64>().max(1);
        let sum = |of: &dyn Fn(i64) -> i64| inside().map(|(w, x)| w * of(x)).sum::<i64>() / whole;
        let (yes, no) = (sum(&|x| x.max(0)), sum(&|x| (-x).max(0)));
        let f = &self.file;
        let mut union = if votes {
            let split = 2 * yes.min(no);
            between(f.division.0.into(), f.division.1.into(), split)
        } else {
            let (all, even, none) = f.alignment;
            let at = yes - no;
            let end = if at >= 0 { all } else { none };
            between(even.into(), end.into(), at.abs())
        };
        if union > 1000 && self.heavy.contains(&(law as u16)) {
            union = 1000 + (union - 1000) * i64::from(f.heavy.factor) / 1000;
        }
        let support = if votes {
            let clout = governing.weigh(p, s, who, country, clout);
            let of = |g: usize| stand.get(g).copied().unwrap_or(0);
            let sum: i64 = (clout.iter().enumerate())
                .map(|(g, &w)| i64::from(w) * of(g) / 1000)
                .sum();
            sum as i32
        } else {
            (yes - no) as i32
        };
        let street = world.bills.street(country, law) * PUSH_WEIGHT;
        let legitimacy = i64::from(s.legitimacy(country));
        let legitimacy = between(f.legitimacy.0.into(), f.legitimacy.1.into(), legitimacy);
        // Without a majority a crisis hurries nothing.
        let emergency = Some(())
            .filter(|()| support + street >= 0)
            .and_then(|()| self.emergency(p, world, country, p.laws[law].group.into(), date));
        let vote = house.map(|h| {
            let given = HouseSetup::given(&world.house, country, law);
            let crisis = (emergency.is_some(), street);
            h.vote(self, p, world, &world.house, country, law, crisis, &given)
                .0
        });
        let emergency = emergency.filter(|_| vote.is_none_or(|v| v.passes()));
        let hurry = emergency.map_or(1000, |(_, e)| 1000 + (i64::from(f.hurry) - 1) * e);
        let term = i64::from(base) * legitimacy * union / hurry;
        Some(Reading {
            term: term.max(1),
            base,
            legitimacy,
            union,
            votes,
            emergency: emergency.map(|(e, _)| e),
            hurry,
            support,
            street,
            vote,
        })
    }

    /// The bills after the first of a month, and the laws that passed: (country, law).
    /// `world.bills.street` is of the month before; `street` is today's.
    pub fn month(
        &self,
        governing: &GoverningSetup,
        p: &Politics,
        world: &GameWorld,
        date: Date,
        state: &mut BillsState,
    ) -> Vec<(u16, u16)> {
        let mut passed = Vec::new();
        state.rests.retain(|r| date < r.until);
        let f = &self.file;
        let mut kept = Vec::new();
        for mut b in std::mem::take(&mut state.bills) {
            let (c, l) = (usize::from(b.country), usize::from(b.law));
            let group = usize::from(p.laws[l].group);
            let in_force = world.politics.law_in_force(c, group);
            // Enacted by another way, or the country lost the subject or the technology.
            if in_force.is_none_or(|x| x == b.law) || !p.law_open(&world.research, c, l) {
                continue;
            }
            let Some(r) = self.read(governing, p, world, c, l, date) else {
                continue;
            };
            b.done = b.done.saturating_add(r.step()).min(WHOLE);
            b.hopeless = if r.hopeless(f.hopeless.support) {
                b.hopeless + 1
            } else {
                0
            };
            if b.done >= WHOLE && r.passes() {
                passed.push((b.country, b.law));
            } else if b.done >= WHOLE || b.hopeless >= f.hopeless.months {
                state.rests.push(Rest {
                    country: b.country,
                    law: b.law,
                    fell: date,
                    until: Date::new(date.year + i32::from(f.rest_years), date.month, 1),
                });
            } else {
                kept.push(b);
            }
        }
        state.bills = kept;
        passed
    }

    /// Law `law` asked for in `country` on `date`: a bill, unless one is open or its subject rests.
    pub fn propose(
        &self,
        p: &Politics,
        state: &mut BillsState,
        country: u16,
        law: u16,
        date: Date,
    ) {
        let c = usize::from(country);
        let group = usize::from(p.laws[usize::from(law)].group);
        if state.of(c).is_some() || state.resting(p, c, group, date).is_some() {
            return;
        }
        state.bills.push(Bill {
            country,
            law,
            since: date,
            done: 0,
            hopeless: 0,
        });
    }
}
