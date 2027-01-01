//! Ruling by decree (`Switches::rule_by_decree`, off; docs/politics.pt-BR.md, "Decreto"): in an
//! emergency, or under the law of emergency powers, the player's country puts a law in force
//! before any vote. It costs legitimacy while it stands. Where there are elections it has to be
//! confirmed two months later, and after a year it is voted like any bill
//! ([`crate::bills`]). Overturned, the law before it comes back, the subject rests, and the loss
//! is charged again and fades in a year.

use laplace_schelling::Date;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use crate::bills::{BillsSetup, Emergency, Rest};
use crate::game::GameWorld;
use crate::governing::GoverningSetup;
use crate::politics::Politics;
use crate::polity::stances;

/// `data/politics/decrees.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecreesFile {
    pub from: u16,
    pub powers: String,
    pub price: u16,
    pub low: (u16, u16),
    pub confirm: u8,
    pub ends: u8,
    pub movements: u16,
    pub rest_years: u8,
    pub fade: u8,
}

/// [`DecreesFile`] with its law found.
#[derive(Clone, Debug)]
pub struct DecreesSetup {
    pub file: DecreesFile,
    /// The law that opens every subject, and its group.
    powers: (u16, usize),
}

impl DecreesFile {
    pub fn resolve(&self, p: &Politics) -> Result<DecreesSetup, String> {
        let law = (p.laws.iter().position(|l| l.key == self.powers))
            .ok_or_else(|| format!("unknown law {}", self.powers))?;
        if self.fade == 0 || self.confirm == 0 || self.confirm >= self.ends {
            return Err("the terms do not follow one another".into());
        }
        Ok(DecreesSetup {
            file: self.clone(),
            powers: (law as u16, p.laws[law].group.into()),
        })
    }
}

/// A law in force by decree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decree {
    pub country: u16,
    pub law: u16,
    /// The law it replaced.
    pub before: u16,
    pub since: Date,
    /// Whether nobody can overturn it before its end: confirmed, or decreed without elections.
    pub confirmed: bool,
    /// The legitimacy it costs, per mille.
    pub price: u16,
}

/// What a decree overturned still costs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scar {
    pub country: u16,
    pub price: u16,
    /// Months until it is gone.
    pub left: u8,
}

/// `GameWorld::decrees`; empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecreesState {
    /// (country, law) asked for and not yet read by the politics.
    pub asked: Vec<(u16, u16)>,
    /// One per country at most.
    pub standing: Vec<Decree>,
    /// The subjects of the decrees overturned.
    pub rests: Vec<Rest>,
    pub scars: Vec<Scar>,
}

impl HashState for DecreesState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_len(self.asked.len());
        for &(c, l) in &self.asked {
            h.write_u16(c);
            h.write_u16(l);
        }
        h.write_len(self.standing.len());
        for d in &self.standing {
            for v in [d.country, d.law, d.before, d.price] {
                h.write_u16(v);
            }
            d.since.hash_state(h);
            h.write_u8(d.confirmed.into());
        }
        h.write_len(self.rests.len());
        for r in &self.rests {
            h.write_u16(r.country);
            h.write_u16(r.law);
            r.fell.hash_state(h);
            r.until.hash_state(h);
        }
        h.write_len(self.scars.len());
        for s in &self.scars {
            h.write_u16(s.country);
            h.write_u16(s.price);
            h.write_u8(s.left);
        }
    }
}

impl DecreesState {
    pub fn is_empty(&self) -> bool {
        self.asked.is_empty()
            && self.standing.is_empty()
            && self.rests.is_empty()
            && self.scars.is_empty()
    }

    pub fn of(&self, country: usize) -> Option<&Decree> {
        (self.standing.iter()).find(|d| usize::from(d.country) == country)
    }

    /// `country` begins again under another owner's laws.
    pub fn forget(&mut self, country: usize) {
        self.asked.retain(|a| usize::from(a.0) != country);
        self.standing.retain(|d| usize::from(d.country) != country);
        self.rests.retain(|r| usize::from(r.country) != country);
        self.scars.retain(|s| usize::from(s.country) != country);
    }

    /// The decree overturned that keeps law group `group` of `country` at rest.
    pub fn resting(&self, p: &Politics, country: usize, group: usize, date: Date) -> Option<&Rest> {
        self.rests.iter().find(|r| {
            usize::from(r.country) == country
                && usize::from(p.laws[usize::from(r.law)].group) == group
                && date < r.until
        })
    }
}

/// Why no law of the subject can be decreed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shut {
    /// Neither an emergency about the subject nor the law of emergency powers.
    NoGrounds,
    /// This law already stands by decree: one at a time.
    Standing(u16),
    /// A decree on the subject was overturned; closed until this day.
    Resting(Date),
}

/// What a decree would meet today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    /// What opens it; `None` for the law of emergency powers.
    pub emergency: Option<Emergency>,
    /// The legitimacy it costs, per mille.
    pub price: u16,
    /// The strength of the groups that pay for the price, per mille.
    pub against: u16,
    /// Where there are elections: the confirmation, if it were today.
    pub confirmation: Option<Confirmation>,
}

/// The two sides of a confirmation, per mille of the political strength.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Confirmation {
    /// Outside the government and against the decree.
    pub against: u16,
    /// In the government and not against it.
    pub for_: u16,
}

impl Confirmation {
    pub fn stands(&self) -> bool {
        self.against <= self.for_
    }
}

/// The first of the month `months` after the month of `d`.
pub fn first_after(d: Date, months: u8) -> Date {
    let at = u32::from(d.month) - 1 + u32::from(months);
    Date::new(d.year + (at / 12) as i32, (at % 12) as u8 + 1, 1)
}

impl DecreesSetup {
    /// The day a standing decree is voted next: the confirmation or its end.
    pub fn due(&self, d: &Decree) -> Date {
        let f = &self.file;
        first_after(d.since, if d.confirmed { f.ends } else { f.confirm })
    }

    /// The legitimacy the decrees take from `country`, per mille.
    pub fn dent(&self, state: &DecreesState, country: usize) -> i32 {
        let standing = state.of(country).map_or(0, |d| i32::from(d.price));
        let scars = (state.scars.iter()).filter(|s| usize::from(s.country) == country);
        let fade = i32::from(self.file.fade);
        standing
            + scars
                .map(|s| i32::from(s.price) * i32::from(s.left) / fade)
                .sum::<i32>()
    }

    /// How fast a movement for law `goal` grows in `country`, per mille of its own pace.
    pub fn growth(&self, p: &Politics, state: &DecreesState, country: usize, goal: u16) -> i32 {
        let group = |l: u16| p.laws[usize::from(l)].group;
        let pushed =
            (state.of(country)).is_some_and(|d| d.law != goal && group(d.law) == group(goal));
        if pushed {
            self.file.movements.into()
        } else {
            1000
        }
    }

    /// The strength outside the government of those `against`, the strength inside of the others,
    /// and the strength inside of those against.
    fn sides(
        world: &GameWorld,
        seated: &[u16],
        country: usize,
        against: impl Fn(usize) -> bool,
    ) -> (u16, u16, u16) {
        let clout = world
            .politics
            .clout
            .get(country)
            .map_or(&[][..], Vec::as_slice);
        let mut out = (0u16, 0u16, 0u16);
        for (g, &w) in clout.iter().enumerate() {
            let slot = match (seated.contains(&(g as u16)), against(g)) {
                (false, true) => &mut out.0,
                (true, false) => &mut out.1,
                (true, true) => &mut out.2,
                (false, false) => continue,
            };
            *slot = slot.saturating_add(w);
        }
        out
    }

    /// What decreeing `law` in `country` meets on `date`; `None` for a law that waits for no vote,
    /// is in force or asks for a technology the country lacks.
    #[allow(clippy::too_many_arguments)]
    pub fn read(
        &self,
        bills: &BillsSetup,
        governing: &GoverningSetup,
        p: &Politics,
        world: &GameWorld,
        country: usize,
        law: usize,
        date: Date,
    ) -> Option<Result<Terms, Shut>> {
        let s = &world.politics;
        let group = usize::from(p.laws[law].group);
        let now = s.law_in_force(country, group)?;
        if usize::from(now) == law
            || !bills.takes_time(p, s, &world.governing, country, law)
            || !p.law_open(&world.research, country, law)
        {
            return None;
        }
        if let Some(d) = world.decrees.of(country) {
            return Some(Err(Shut::Standing(d.law)));
        }
        if let Some(r) = world.decrees.resting(p, country, group, date) {
            return Some(Err(Shut::Resting(r.until)));
        }
        let emergency = (bills.emergency(p, world, country, group, date))
            .filter(|&(_, grave)| grave >= i64::from(self.file.from))
            .map(|(e, _)| e);
        let powers = s.law_in_force(country, self.powers.1) == Some(self.powers.0);
        if emergency.is_none() && !powers {
            return Some(Err(Shut::NoGrounds));
        }
        let stand = stances(p, s, country, law);
        let against = |g: usize| stand.get(g).is_some_and(|x| x.total < 0);
        let seated = &crate::house::seated(world, &world.house, country);
        let (outside, inside, rulers) = Self::sides(world, seated, country, against);
        let votes = governing.votes(s, country);
        let payers = if votes { outside } else { rulers };
        let legitimacy = i64::from(s.legitimacy(country));
        let (full, none) = self.file.low;
        let times = i64::from(none) + (i64::from(full) - i64::from(none)) * legitimacy / 1000;
        let price = i64::from(payers) * i64::from(self.file.price) * times / 1_000_000;
        Some(Ok(Terms {
            emergency,
            price: price.clamp(0, legitimacy) as u16,
            against: payers,
            confirmation: votes.then_some(Confirmation {
                against: outside,
                for_: inside,
            }),
        }))
    }

    /// The two sides of a decree that stands, if it were confirmed today. Those against it are the
    /// ones that gain with the law before it; `None` where nobody governs.
    pub fn confirmation(
        &self,
        p: &Politics,
        world: &GameWorld,
        d: &Decree,
    ) -> Option<Confirmation> {
        let c = usize::from(d.country);
        let seated = &crate::house::seated(world, &world.house, c);
        if seated.is_empty() {
            return None;
        }
        let back = stances(p, &world.politics, c, d.before.into());
        let against = |g: usize| back.get(g).is_some_and(|x| x.total > 0);
        let (outside, inside, _) = Self::sides(world, seated, c, against);
        Some(Confirmation {
            against: outside,
            for_: inside,
        })
    }

    /// Whether the decree stays as a law if it ended today: going back would not win the vote.
    pub fn stays(
        &self,
        bills: &BillsSetup,
        governing: &GoverningSetup,
        p: &Politics,
        world: &GameWorld,
        d: &Decree,
        date: Date,
    ) -> bool {
        (bills.read(governing, p, world, d.country.into(), d.before.into(), date)).is_none_or(
            |back| match back.vote {
                Some(_) => !back.passes(),
                None => back.support + back.street <= 0,
            },
        )
    }

    /// The decrees on `date`: those whose law changed by another way end at no cost, and on the
    /// first of the month the scars fade and what is due is voted. Returns the laws that come
    /// back: (country, law).
    pub fn day(
        &self,
        bills: &BillsSetup,
        governing: &GoverningSetup,
        p: &Politics,
        world: &GameWorld,
        date: Date,
        state: &mut DecreesState,
    ) -> Vec<(u16, u16)> {
        let mut back = Vec::new();
        state.standing.retain(|d| {
            let group = usize::from(p.laws[usize::from(d.law)].group);
            world.politics.law_in_force(d.country.into(), group) == Some(d.law)
        });
        if date.day != 1 {
            return back;
        }
        state.rests.retain(|r| date < r.until);
        for s in &mut state.scars {
            s.left -= 1;
        }
        state.scars.retain(|s| s.left > 0);
        for mut d in std::mem::take(&mut state.standing) {
            if date < self.due(&d) {
                state.standing.push(d);
                continue;
            }
            let stands = if d.confirmed {
                self.stays(bills, governing, p, world, &d, date)
            } else {
                self.confirmation(p, world, &d).is_none_or(|c| c.stands())
            };
            if !stands {
                back.push((d.country, d.before));
                state.rests.push(Rest {
                    country: d.country,
                    law: d.law,
                    fell: date,
                    until: Date::new(date.year + i32::from(self.file.rest_years), date.month, 1),
                });
                // What it cost and as much again.
                state.scars.push(Scar {
                    country: d.country,
                    price: d.price.saturating_mul(2).min(1000),
                    left: self.file.fade,
                });
            } else if !d.confirmed {
                d.confirmed = true;
                state.standing.push(d);
            }
        }
        back
    }
}
