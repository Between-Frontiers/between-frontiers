//! Laws that take hold little by little (`Switches::laws_take_hold`, off; docs/politics.pt-BR.md,
//! "Lei que entra aos poucos"). For land tenure, the ownership of industry and the civil service a
//! country keeps how much of it already lives under each law. The law in force draws the rest to
//! it every month, and the economy reads the mean of the laws, weighted by those parts. A law
//! repealed half way only has what it had changed to undo.
//!
//! The parts are by country, a simplification for cost: in history they moved region by region.

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::{Date, Fixed};
use serde::{Deserialize, Serialize};

use crate::econ::{Economy, levers, public};
use crate::game::GameWorld;
use crate::politics::{Combine, Politics, Scope, effect_index, effect_kind};
use crate::polity::backing;

/// The whole country: the parts of a subject add up to this.
pub const WHOLE: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawPace {
    pub law: String,
    pub enter: u16,
    pub leave: u16,
}

/// A subject that changes with its people: those who are in stay as they came, and a post that falls
/// vacant is filled by the law in force. New posts come in the proportion the service has, so its
/// size is not kept. Going back is the same rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vacancies {
    /// One post in so many falls vacant each month.
    pub months: u16,
    /// With so many per mille left or less, they go at an even step, that of the last month of the
    /// curve: the curve alone never ends, and to take them all at once would be a jump.
    pub tail: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupPace {
    pub group: String,
    /// The effects that follow the parts; the others of the law are in force at once.
    pub effects: Vec<String>,
    /// Months for the whole country; none in a subject that goes by `vacancies`.
    #[serde(default)]
    pub enter: u16,
    #[serde(default)]
    pub leave: u16,
    #[serde(default)]
    pub vacancies: Option<Vacancies>,
    /// The laws of the group with a pace of their own.
    #[serde(default)]
    pub laws: Vec<LawPace>,
}

/// `data/politics/rollout.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RolloutFile {
    pub groups: Vec<GroupPace>,
    pub opposed: u16,
}

#[derive(Clone, Debug)]
struct Subject {
    group: u16,
    effects: Vec<usize>,
    /// With [`Vacancies`], the part that goes at an even step.
    tail: Option<u32>,
}

/// [`RolloutFile`] with its laws found.
#[derive(Clone, Debug)]
pub struct RolloutSetup {
    subjects: Vec<Subject>,
    /// By law: the months to enter and to leave it; zeros outside the subjects.
    months: Vec<(u16, u16)>,
    opposed: Fixed,
    ownership: usize,
    to_treasury: usize,
}

impl RolloutFile {
    pub fn resolve(&self, p: &Politics) -> Result<RolloutSetup, String> {
        let effect = |k: &str| effect_index(k).ok_or_else(|| format!("unknown effect {k}"));
        let mut months = vec![(0, 0); p.laws.len()];
        let mut subjects = Vec::new();
        for g in &self.groups {
            let group = (p.group(&g.group)).ok_or_else(|| format!("unknown group {}", g.group))?;
            let effects = (g.effects.iter().map(|e| effect(e))).collect::<Result<Vec<_>, _>>()?;
            if (effects.iter()).any(|&e| effect_kind(e).combine == Combine::Cap) {
                return Err(format!("{}: a ceiling has no mean", g.group));
            }
            let (enter, leave) = match g.vacancies {
                None => (g.enter, g.leave),
                Some(v) if (g.enter, g.leave) != (0, 0) || !g.laws.is_empty() => {
                    return Err(format!("{}: {v:?} and a term", g.group));
                }
                Some(v) if !(1..=500).contains(&v.tail) => {
                    return Err(format!("{}: a tail of {}", g.group, v.tail));
                }
                Some(v) => (v.months, v.months),
            };
            for &l in &p.groups[group].laws {
                months[usize::from(l)] = (enter, leave);
            }
            for l in &g.laws {
                let law = p
                    .law(&l.law)
                    .ok_or_else(|| format!("unknown law {}", l.law))?;
                if usize::from(p.laws[law].group) != group {
                    return Err(format!("{} is not of {}", l.law, g.group));
                }
                months[law] = (l.enter, l.leave);
            }
            if (p.groups[group].laws.iter()).any(|&l| {
                let (enter, leave) = months[usize::from(l)];
                enter == 0 || leave == 0
            }) {
                return Err(format!("{}: a term of no months", g.group));
            }
            subjects.push(Subject {
                group: group as u16,
                effects,
                tail: (g.vacancies).map(|v| u32::from(v.tail) * (WHOLE / 1000)),
            });
        }
        if self.opposed > 1000 {
            return Err("opposition does not hurry a law".into());
        }
        Ok(RolloutSetup {
            subjects,
            months,
            opposed: crate::econ::milli(self.opposed.into()),
            ownership: effect("state_ownership")?,
            to_treasury: effect("state_profit_to_treasury")?,
        })
    }
}

/// How much of a country lives under each law of one subject.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rollout {
    pub country: u16,
    pub group: u16,
    /// (law, part of the country under it), by law, none of them empty; they add up to [`WHOLE`].
    pub parts: Vec<(u16, u32)>,
    /// The day the law in force came, or the country was born, and the parts on that day.
    pub since: Date,
    pub start: Vec<(u16, u32)>,
    /// For the screen: a point on each of those days and on the first day of each quarter, the
    /// oldest first and at most [`POINTS`]. A new law goes on with the same curve.
    pub curve: Vec<Point>,
}

/// The most points of a curve: 61 years, what the civil service takes.
pub const POINTS: usize = 244;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub date: Date,
    /// The law in force from then on.
    pub law: u16,
    /// (law, per mille), as [`Rollout::parts`]; they add up to 1000.
    pub parts: Vec<(u16, u16)>,
}

/// `parts` per mille; what the rounding leaves goes to the largest.
fn per_mille(parts: &[(u16, u32)]) -> Vec<(u16, u16)> {
    let mut out: Vec<(u16, u16)> = (parts.iter())
        .map(|&(l, q)| (l, (q / (WHOLE / 1000)) as u16))
        .collect();
    let left = 1000 - out.iter().map(|q| q.1).sum::<u16>();
    if let Some(q) = out.iter_mut().max_by_key(|q| q.1) {
        q.1 += left;
    }
    out
}

impl Rollout {
    /// `parts` of a country, under `law` from `date`.
    pub fn new(country: u16, group: u16, law: u16, parts: Vec<(u16, u32)>, date: Date) -> Self {
        let mut r = Rollout {
            country,
            group,
            start: parts.clone(),
            parts,
            since: date,
            curve: Vec::new(),
        };
        r.mark(date, law);
        r
    }

    /// A point of the curve, in the place of another of the same day.
    fn mark(&mut self, date: Date, law: u16) {
        self.curve.pop_if(|q| q.date == date);
        if self.curve.len() >= POINTS {
            self.curve.remove(0);
        }
        self.curve.push(Point {
            date,
            law,
            parts: per_mille(&self.parts),
        });
    }

    pub fn part(&self, law: u16) -> u32 {
        (self.parts.iter()).find(|p| p.0 == law).map_or(0, |p| p.1)
    }

    /// The largest part not under `law`.
    fn undone(&self, law: u16) -> Option<u16> {
        (self.parts.iter())
            .filter(|p| p.0 != law)
            .max_by_key(|p| (p.1, std::cmp::Reverse(p.0)))
            .map(|p| p.0)
    }
}

/// `GameWorld::rollouts`: only what is on its way, by country and group. A subject not here is
/// whole under its law in force.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RolloutState {
    pub running: Vec<Rollout>,
}

impl HashState for RolloutState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.running.len());
        for r in &self.running {
            h.write_u16(r.country);
            h.write_u16(r.group);
            for parts in [&r.parts, &r.start] {
                h.write_len(parts.len());
                for &(l, part) in parts {
                    h.write_u16(l);
                    h.write_u32(part);
                }
            }
            r.since.hash_state(h);
            h.write_len(r.curve.len());
            for q in &r.curve {
                q.date.hash_state(h);
                h.write_u16(q.law);
                h.write_len(q.parts.len());
                for &(l, part) in &q.parts {
                    h.write_u16(l);
                    h.write_u16(part);
                }
            }
        }
    }
}

impl RolloutState {
    pub fn is_empty(&self) -> bool {
        self.running.is_empty()
    }

    fn at(&self, country: u16, group: u16) -> Result<usize, usize> {
        (self.running).binary_search_by_key(&(country, group), |r| (r.country, r.group))
    }

    pub fn of(&self, country: usize, group: usize) -> Option<&Rollout> {
        let i = self.at(country as u16, group as u16).ok()?;
        Some(&self.running[i])
    }

    /// `country` is born on `date` under the laws of `parent`, as far as they hold there. Its curve
    /// begins that day.
    pub fn copy(&mut self, parent: usize, country: usize, date: Date) {
        if parent == country {
            return;
        }
        self.running.retain(|r| usize::from(r.country) != country);
        let born: Vec<Rollout> = (self.running.iter())
            .filter(|r| usize::from(r.country) == parent)
            .filter_map(|r| {
                let law = r.curve.last()?.law;
                Some(Rollout::new(
                    country as u16,
                    r.group,
                    law,
                    r.parts.clone(),
                    date,
                ))
            })
            .collect();
        self.running.extend(born);
        self.running.sort_by_key(|r| (r.country, r.group));
    }
}

impl RolloutSetup {
    fn subject(&self, group: u16) -> Option<&Subject> {
        self.subjects.iter().find(|s| s.group == group)
    }

    /// Months for the whole country to go from `from` to `to`, two laws of a subject; with
    /// [`Vacancies`], for as many posts as there are to fall vacant.
    pub fn months(&self, from: u16, to: u16) -> u16 {
        if to > from {
            self.months[usize::from(to)].0
        } else {
            self.months[usize::from(from)].1
        }
    }

    /// The law of `group` in `country` went from `from` to `to` on `date`.
    pub fn enacted(
        &self,
        state: &mut RolloutState,
        country: u16,
        group: u16,
        (from, to): (u16, u16),
        date: Date,
    ) {
        if from == to || self.subject(group).is_none() {
            return;
        }
        match state.at(country, group) {
            Err(i) => state.running.insert(
                i,
                Rollout::new(country, group, to, vec![(from, WHOLE)], date),
            ),
            // Back before the first month: nothing had changed.
            Ok(i) if state.running[i].part(to) == WHOLE => {
                state.running.remove(i);
            }
            Ok(i) => {
                let r = &mut state.running[i];
                r.since = date;
                r.start = r.parts.clone();
                r.mark(date, to);
            }
        }
    }

    /// What `r` meets today on its way to `law`.
    pub fn brakes(&self, p: &Politics, world: &GameWorld, r: &Rollout, law: u16) -> Brakes {
        let c = usize::from(r.country);
        let back = (r.undone(law)).map(|l| (l, backing(p, &world.politics, c, l.into())));
        let against = back.is_some_and(|(_, b)| b > 0);
        Brakes {
            servants: servants(&world.econ, c),
            pay: (world.econ.markets.get(c)).map_or(Fixed::ZERO, public::pay_share),
            will: if against { self.opposed } else { Fixed::ONE },
            back,
        }
    }

    /// The pace of `r` today, at most one.
    pub fn pace(&self, p: &Politics, world: &GameWorld, r: &Rollout) -> Fixed {
        (world
            .politics
            .law_in_force(r.country.into(), r.group.into()))
        .map_or(Fixed::ZERO, |law| self.brakes(p, world, r, law).pace())
    }

    /// The months ahead at `pace`, until `law` has it all, at most [`HORIZON`] of them.
    fn ahead(&self, r: &Rollout, law: u16, pace: Fixed) -> Vec<Vec<(u16, u32)>> {
        let mut r = r.clone();
        let mut months = Vec::new();
        while months.len() < HORIZON && r.part(law) < WHOLE {
            let before = r.part(law);
            self.step(&mut r, law, pace);
            if r.part(law) == before {
                break;
            }
            months.push(r.parts.clone());
        }
        months
    }

    /// How `law` holds in `country`, for the screen: the law in force, or one not yet asked for as
    /// if it came into force today. `None` where a law holds at once. Changes nothing.
    pub fn read(
        &self,
        p: &Politics,
        world: &GameWorld,
        country: usize,
        law: u16,
        scope: Scope,
    ) -> Option<Reading> {
        let group = p.laws.get(usize::from(law))?.group;
        let subject = self.subject(group)?;
        let held = world.politics.law_in_force(country, group.into())?;
        let running = world.rollouts.of(country, group.into());
        let day = running.filter(|_| held == law);
        let day = day.map(|r| (r.since, r.start.clone()));
        let r = running.cloned().unwrap_or_else(|| Rollout {
            country: country as u16,
            group,
            parts: vec![(held, WHOLE)],
            // Of no use to the reading.
            since: Date::new(1, 1, 1),
            start: Vec::new(),
            curve: Vec::new(),
        });
        let brakes = self.brakes(p, world, &r, law);
        let forecast = self.ahead(&r, law, brakes.pace());
        let reach = |months: &[Vec<(u16, u32)>], part: u32| {
            if r.part(law) >= part {
                return Reach::Done;
            }
            let has = |q: &Vec<(u16, u32)>| q.iter().any(|q| q.0 == law && q.1 >= part);
            (months.iter().position(has)).map_or(Reach::Never, |i| Reach::In(i as u32 + 1))
        };
        // Without one brake, the others as they are.
        let delays = brakes.each().map(|(brake, pace)| {
            let free = Brakes {
                servants: if brake == Brake::Servants {
                    Fixed::ONE
                } else {
                    brakes.servants
                },
                pay: if brake == Brake::Pay {
                    Fixed::ONE
                } else {
                    brakes.pay
                },
                will: if brake == Brake::Opposition {
                    Fixed::ONE
                } else {
                    brakes.will
                },
                ..brakes
            };
            let without = if pace == Fixed::ONE {
                forecast.clone()
            } else {
                self.ahead(&r, law, free.pace())
            };
            Delay {
                brake,
                pace,
                half: reach(&without, WHOLE / 2),
                end: reach(&without, WHOLE),
            }
        });
        let laws = &world.politics.laws[country];
        let under = |parts: &[(u16, u32)], effect: usize| {
            let mut state = world.rollouts.clone();
            let with = Rollout {
                parts: parts.to_vec(),
                ..r.clone()
            };
            match state.at(country as u16, group) {
                Ok(i) => state.running[i] = with,
                Err(i) => state.running.insert(i, with),
            }
            (self.effect(p, &state, country, laws, scope, effect))
                .unwrap_or(crate::econ::milli(effect_kind(effect).neutral().into()))
        };
        let effects = (subject.effects.iter())
            .map(|&effect| EffectReading {
                effect,
                on_day: day.as_ref().map(|(_, parts)| under(parts, effect)),
                today: under(&r.parts, effect),
                end: under(&[(law, WHOLE)], effect),
            })
            .collect();
        Some(Reading {
            law,
            in_force: held == law,
            since: day.as_ref().map(|d| d.0),
            effects,
            half: reach(&forecast, WHOLE / 2),
            end: reach(&forecast, WHOLE),
            parts: r.parts,
            forecast,
            brakes,
            delays,
        })
    }

    /// One month, on `date`: the law in force of each subject on its way draws a part of what is
    /// left.
    pub fn month(&self, p: &Politics, world: &GameWorld, state: &mut RolloutState, date: Date) {
        for r in &mut state.running {
            let country = usize::from(r.country);
            let Some(law) = world.politics.law_in_force(country, r.group.into()) else {
                r.parts.clear();
                continue;
            };
            let pace = self.pace(p, world, r);
            self.step(r, law, pace);
            if date.month % 3 == 1 {
                r.mark(date, law);
            }
        }
        // Whole under one law, it is the law in force: nothing on its way.
        state.running.retain(|r| {
            r.parts.len() > 1
                || r.parts.first().is_some_and(|q| {
                    world
                        .politics
                        .law_in_force(r.country.into(), r.group.into())
                        != Some(q.0)
                })
        });
    }

    /// Moves to `law` a month's part of what lives under the others, each in proportion to what
    /// it has and at its own term: of the whole country, or with [`Vacancies`] of what is left.
    pub fn step(&self, r: &mut Rollout, law: u16, pace: Fixed) {
        let others = u64::from(WHOLE - r.part(law));
        if others == 0 {
            return;
        }
        let amount = match self.subject(r.group).and_then(|s| s.tail) {
            Some(tail) => others.max(tail.into()),
            None => WHOLE.into(),
        };
        let one = Fixed::ONE.raw() as u128;
        let pace = pace.clamp(Fixed::ZERO, Fixed::ONE).raw() as u128;
        let mut moved = 0;
        for (from, part) in r.parts.iter_mut().filter(|q| q.0 != law) {
            let months = u128::from(self.months(*from, law));
            // Rounded up, so that the last month of the term leaves nothing behind.
            let share = (u128::from(amount) * u128::from(*part) * pace)
                .div_ceil(u128::from(others) * months * one)
                .min(u128::from(*part)) as u32;
            *part -= share;
            moved += share;
        }
        match r.parts.iter_mut().find(|q| q.0 == law) {
            Some(q) => q.1 += moved,
            None => r.parts.push((law, moved)),
        }
        r.parts.retain(|q| q.1 > 0);
        r.parts.sort_unstable();
    }

    /// The value of `effect` on the people of `scope` in `country` under `laws`, with the subjects
    /// on their way at the mean of their parts; `None` when none of them touches it.
    pub fn effect(
        &self,
        p: &Politics,
        state: &RolloutState,
        country: usize,
        laws: &[Option<u16>],
        scope: Scope,
        effect: usize,
    ) -> Option<Fixed> {
        let running = |g: usize| {
            state.of(country, g).filter(|r| {
                self.subject(r.group)
                    .is_some_and(|s| s.effects.contains(&effect))
            })
        };
        (0..laws.len()).find(|&g| running(g).is_some())?;
        let value = |l: u16, e: usize| {
            let v = if p.applies(l.into(), scope) {
                p.law_effect(l.into(), e)
            } else {
                effect_kind(e).neutral()
            };
            i128::from(v)
        };
        let kind = effect_kind(effect);
        let each = laws.iter().enumerate().filter_map(|(g, l)| {
            let Some(r) = running(g) else {
                return l.map(|l| crate::econ::milli(value(l, effect) as i64));
            };
            // What the treasury gets of the state's take is weighed by that take.
            let weight = |l: u16, part: u32| {
                let take = if effect == self.to_treasury {
                    value(l, self.ownership)
                } else {
                    1
                };
                i128::from(part) * take
            };
            let total: i128 = r.parts.iter().map(|&(l, q)| weight(l, q)).sum();
            let sum: i128 = (r.parts.iter())
                .map(|&(l, q)| weight(l, q) * value(l, effect))
                .sum();
            Some(if total == 0 {
                crate::econ::milli(kind.neutral().into())
            } else {
                Fixed::from_raw((sum * i128::from(Fixed::ONE.raw()) / (total * 1000)) as _)
            })
        });
        let neutral = crate::econ::milli(kind.neutral().into());
        let v = each.fold(neutral, |acc, v| match kind.combine {
            Combine::Multiply => acc * v,
            Combine::Add | Combine::Cap => acc + v,
        });
        let (lo, hi) = kind.range();
        Some(v.clamp(crate::econ::milli(lo.into()), crate::econ::milli(hi.into())))
    }
}

/// The most months a forecast looks ahead: the hundred years of a campaign.
pub const HORIZON: usize = 1200;

/// What slows a law on its way, each at most one; they multiply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brakes {
    /// The servants the state has, of those the rule asks for.
    pub servants: Fixed,
    /// The part of their pay the treasury meets.
    pub pay: Fixed,
    /// Below one while the interest groups back going back.
    pub will: Fixed,
    /// The law most of what is left lives under, and how the groups back it, −1000 to 1000.
    pub back: Option<(u16, i32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brake {
    Servants,
    Pay,
    Opposition,
}

impl Brakes {
    pub fn pace(&self) -> Fixed {
        self.servants * self.pay * self.will
    }

    pub fn each(&self) -> [(Brake, Fixed); 3] {
        [
            (Brake::Servants, self.servants),
            (Brake::Pay, self.pay),
            (Brake::Opposition, self.will),
        ]
    }
}

/// When a law comes to a part of the country.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Done,
    /// In so many firsts of the month from today ([`first_in`]).
    In(u32),
    /// Not within [`HORIZON`] at today's pace.
    Never,
}

/// One brake: its pace, and when the law would hold with this one alone let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delay {
    pub brake: Brake,
    pub pace: Fixed,
    pub half: Reach,
    pub end: Reach,
}

/// An effect of the subject, the other subjects and laws as they are today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectReading {
    pub effect: usize,
    /// On the day the law came; `None` for a law not in force, or whole.
    pub on_day: Option<Fixed>,
    pub today: Fixed,
    pub end: Fixed,
}

/// How a law holds, with today's brakes ([`RolloutSetup::read`]). Never kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub law: u16,
    /// Whether it is the law in force, or one looked at before it is asked for.
    pub in_force: bool,
    /// The day it came; `None` for a law not in force, or whole. The past is [`Rollout::curve`].
    pub since: Option<Date>,
    /// Today, as [`Rollout::parts`].
    pub parts: Vec<(u16, u32)>,
    pub effects: Vec<EffectReading>,
    /// The parts on each first of the month to come, until the end or [`HORIZON`].
    pub forecast: Vec<Vec<(u16, u32)>>,
    pub half: Reach,
    pub end: Reach,
    pub brakes: Brakes,
    pub delays: [Delay; 3],
}

/// The `n`th first of the month after `today`.
pub fn first_in(today: Date, n: u32) -> Date {
    let month = today.year * 12 + i32::from(today.month) - 1 + n as i32;
    Date::new(month.div_euclid(12), month.rem_euclid(12) as u8 + 1, 1)
}

/// The servants `country` has of those the rule asks for, at most one: the mean of its own
/// regions, by people.
fn servants(econ: &Economy, country: usize) -> Fixed {
    let (mut sum, mut people) = (0i128, 0i128);
    for r in &econ.regions {
        if usize::from(r.market) != country || r.colony {
            continue;
        }
        let n: i128 = r.pops.iter().map(|q| i128::from(q.size)).sum();
        sum += n * i128::from(levers::collection(r).raw());
        people += n;
    }
    if people == 0 {
        return Fixed::ONE;
    }
    Fixed::from_raw((sum / people) as _)
}
