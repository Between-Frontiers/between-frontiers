//! Government programmes (`Switches::government_programmes`, off; docs/politics.pt-BR.md,
//! "Programa de governo"). A government without a player may have a programme: a list of laws it
//! enacts in order, one at a time, by its own decision and with no steps in between. The
//! programme comes from who heads the government, from a form of government adopted a few years
//! ago or from the measured state of the country, never from a date.
//!
//! The lists, the pace and the consolidation are in `data/politics/programmes.ron`; the choice is
//! made each January by `polity::PoliticsSystem`, and the law is recorded with
//! [`Enactor::Programme`].

use std::sync::Arc;

use laplace_schelling::{Date, Fixed};
use serde::Deserialize;

use crate::characters::CharactersSetup;
use crate::game::GameWorld;
use crate::history_entries::{Condition, Resolved, holds, resolve_condition};
use crate::politics::{GOVERNMENT_GROUP, Politics};
use crate::polity::{COOLDOWN_YEARS, Enactor, REGIME_YEARS};

/// `data/politics/programmes.ron`: one law of a programme.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepDef {
    pub law: String,
    /// The laws of the same group it replaces; with any other in force the step is passed over,
    /// so a programme never undoes what already goes further.
    pub from: Vec<String>,
}

/// `data/politics/programmes.ron`: one programme.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgrammeDef {
    pub key: String,
    /// The heads of government (keys of `characters.ron`) who bring it.
    #[serde(default)]
    pub heads: Vec<String>,
    /// The forms of government that bring it, for [`REGIME_YEARS`] after being adopted. With
    /// neither heads nor forms, the conditions alone bring it.
    #[serde(default)]
    pub after: Vec<String>,
    /// All must hold.
    #[serde(default)]
    pub when: Vec<Condition>,
    /// Of each list, at least one law must be in force.
    #[serde(default)]
    pub one_of: Vec<Vec<String>>,
    /// Years between two laws of a programme.
    pub every_years: u8,
    pub laws: Vec<StepDef>,
    /// Where the list comes from: acts of `scenario/1925/laws.ron`, or "design".
    pub source: String,
}

/// What a government needs before a law that changes the economic system.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsolidationDef {
    /// Full years of the head of government in office; with nobody named in office, of the form
    /// of government adopted in the campaign.
    pub years: u8,
    /// Legitimacy of at least this, per mille.
    pub legitimacy: u16,
    pub laws: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgrammesFile {
    pub consolidation: ConsolidationDef,
    /// The first one that applies to a country is its programme.
    pub programmes: Vec<ProgrammeDef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    law: u16,
    group: usize,
    from: Vec<u16>,
    /// It waits for the consolidation.
    waits: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Programme {
    /// Indices into the characters.
    heads: Vec<usize>,
    after: Vec<u16>,
    when: Vec<Resolved>,
    one_of: Vec<Vec<u16>>,
    every_years: i32,
    steps: Vec<Step>,
}

/// The programmes resolved against the catalogue and the characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgrammesSetup {
    programmes: Vec<Programme>,
    years: i32,
    legitimacy: i32,
    /// The first day of the campaign.
    start: Date,
    government: usize,
    /// The group of each law.
    groups: Vec<usize>,
    characters: Option<Arc<CharactersSetup>>,
    /// `Switches::street_regime_at_once`.
    at_once: bool,
}

impl ProgrammesFile {
    /// Checks every key and resolves it. `start` is the campaign's first day. Without the characters no head is looked up, and a
    /// programme only a head brings applies to nobody.
    pub fn resolve(
        &self,
        p: &Politics,
        characters: Option<Arc<CharactersSetup>>,
        start: Date,
    ) -> Result<ProgrammesSetup, String> {
        let government = p
            .group(GOVERNMENT_GROUP)
            .ok_or("politics/programmes.ron: no group of forms of government")?;
        let groups: Vec<usize> = p.laws.iter().map(|l| usize::from(l.group)).collect();
        let law = |k: &String| {
            p.law(k)
                .map(|l| l as u16)
                .ok_or_else(|| format!("politics/programmes.ron: unknown law {k}"))
        };
        let all = |ks: &[String]| ks.iter().map(law).collect::<Result<Vec<_>, _>>();
        let waiting = all(&self.consolidation.laws)?;
        let mut keys = std::collections::BTreeSet::new();
        let mut programmes = Vec::new();
        for d in &self.programmes {
            let at = |m: &str| format!("politics/programmes.ron, {}: {m}", d.key);
            if !keys.insert(d.key.as_str()) {
                return Err(at("repeated key"));
            }
            if d.every_years == 0 || d.laws.is_empty() || d.source.trim().is_empty() {
                return Err(at("no pace, no law or no source"));
            }
            let heads = match characters.as_deref() {
                Some(c) => (d.heads.iter())
                    .map(|k| {
                        c.head_by_key(k)
                            .ok_or_else(|| at(&format!("no head of government {k}")))
                    })
                    .collect::<Result<_, _>>()?,
                None => Vec::new(),
            };
            let after = all(&d.after)?;
            if after.iter().any(|&l| groups[usize::from(l)] != government) {
                return Err(at("`after` lists a law that is no form of government"));
            }
            let mut steps = Vec::new();
            for s in &d.laws {
                let l = law(&s.law)?;
                let group = groups[usize::from(l)];
                let from = all(&s.from)?;
                if from.is_empty() || from.contains(&l) {
                    return Err(at(&format!("{}: replaces nothing or itself", s.law)));
                }
                if from.iter().any(|&f| groups[usize::from(f)] != group) {
                    return Err(at(&format!("{}: replaces a law of another group", s.law)));
                }
                steps.push(Step {
                    law: l,
                    group,
                    from,
                    waits: waiting.contains(&l),
                });
            }
            // A programme of a head whose key is not looked up must not read as one that the
            // conditions alone bring.
            if characters.is_none() && !d.heads.is_empty() && after.is_empty() {
                continue;
            }
            programmes.push(Programme {
                heads,
                after,
                when: (d.when.iter())
                    .map(|c| resolve_condition(p, c).map_err(|m| at(&m)))
                    .collect::<Result<_, _>>()?,
                one_of: d.one_of.iter().map(|l| all(l)).collect::<Result<_, _>>()?,
                every_years: i32::from(d.every_years),
                steps,
            });
        }
        Ok(ProgrammesSetup {
            programmes,
            years: i32::from(self.consolidation.years),
            legitimacy: i32::from(self.consolidation.legitimacy),
            start,
            government,
            groups,
            characters,
            at_once: false,
        })
    }
}

/// Full years from `since` to `date`.
fn full_years(since: (i32, u8, u8), date: Date) -> i32 {
    date.year - since.0 - i32::from((date.month, date.day) < (since.1, since.2))
}

impl ProgrammesSetup {
    /// The same programmes, with a regime the street brought enacting its own in one January
    /// (`Switches::street_regime_at_once`).
    pub fn at_once(mut self, on: bool) -> Self {
        self.at_once = on;
        self
    }

    /// Whether `d` comes with a form of government that a movement brought in the year before
    /// `date`, and no law of a programme has followed it yet.
    fn fresh_from_the_street(
        &self,
        d: &Programme,
        world: &GameWorld,
        country: usize,
        date: Date,
    ) -> bool {
        (world.politics.changes.iter().rev())
            .filter(|r| usize::from(r.country) == country)
            .take_while(|r| !matches!(r.by, Enactor::Programme(_)))
            .find(|r| self.groups[usize::from(r.to)] == self.government)
            .is_some_and(|r| {
                matches!(r.by, Enactor::Movement(_) | Enactor::Led(..))
                    && d.after.contains(&r.to)
                    && date.year - r.date.year <= 1
            })
    }

    /// The date `country` last changed a law of `group` in the campaign.
    fn last_change(&self, world: &GameWorld, country: usize, group: usize) -> Option<Date> {
        (world.politics.changes.iter().rev())
            .find(|r| usize::from(r.country) == country && self.groups[usize::from(r.to)] == group)
            .map(|r| r.date)
    }

    fn applies(
        &self,
        d: &Programme,
        world: &GameWorld,
        country: usize,
        date: Date,
        unemployment: Fixed,
    ) -> bool {
        let laws = world.politics.laws_in_force(country);
        let brought = (d.heads.is_empty() && d.after.is_empty())
            || (world.characters.head(country)).is_some_and(|h| d.heads.contains(&h))
            || (laws.get(self.government).copied().flatten())
                .is_some_and(|form| d.after.contains(&form))
                && self
                    .last_change(world, country, self.government)
                    .is_some_and(|since| date.year - since.year <= REGIME_YEARS);
        brought
            && (d.one_of.iter()).all(|list| list.iter().any(|&l| laws.contains(&Some(l))))
            && (d.when.iter()).all(|c| holds(c, world, country, unemployment))
    }

    /// Whether the government of `country` is settled enough to change the economic system.
    fn consolidated(&self, world: &GameWorld, country: usize, date: Date, legitimacy: i32) -> bool {
        let head = world.characters.head(country);
        let since = match (head, self.characters.as_deref()) {
            (Some(h), Some(c)) => c.in_office_since(world, h),
            _ => self
                .last_change(world, country, self.government)
                .map(|d| (d.year, d.month, d.day)),
        };
        legitimacy > self.legitimacy && since.is_some_and(|s| full_years(s, date) >= self.years)
    }

    /// The laws the programme of `country` enacts now and the programme's index: one at most, or
    /// with [`Self::at_once`] all that are open to a regime fresh from the street, the first of
    /// each group.
    /// `legitimacy` is the one just measured.
    ///
    /// Laws in force, laws that would undo more than they do, laws of a group changed less than
    /// [`COOLDOWN_YEARS`] ago and laws whose technology is missing are passed over; a law waiting for the consolidation holds the
    /// ones after it.
    pub(crate) fn next(
        &self,
        world: &GameWorld,
        politics: &Politics,
        country: usize,
        date: Date,
        legitimacy: i32,
        unemployment: Fixed,
    ) -> Vec<(u16, u16)> {
        // On the first day nobody holds a post yet and no job is filled: every country would read
        // as headless and idle.
        if date.year <= self.start.year {
            return Vec::new();
        }
        let Some((i, d)) = (self.programmes.iter().enumerate())
            .find(|(_, d)| self.applies(d, world, country, date, unemployment))
        else {
            return Vec::new();
        };
        let fresh = self.at_once && self.fresh_from_the_street(d, world, country, date);
        let paced = (world.politics.changes.iter().rev())
            .find(|r| usize::from(r.country) == country && matches!(r.by, Enactor::Programme(_)))
            .is_none_or(|r| date.year - r.date.year >= d.every_years);
        if !paced && !fresh {
            return Vec::new();
        }
        let laws = world.politics.laws_in_force(country);
        let mut groups = std::collections::BTreeSet::new();
        let open = d.steps.iter().filter(|s| {
            (laws.get(s.group).copied().flatten()).is_some_and(|l| s.from.contains(&l))
                && politics.law_open(&world.research, country, usize::from(s.law))
                && self
                    .last_change(world, country, s.group)
                    .is_none_or(|c| date.year - c.year >= COOLDOWN_YEARS)
                && groups.insert(s.group)
        });
        open.take(if fresh { usize::MAX } else { 1 })
            .take_while(|s| !s.waits || self.consolidated(world, country, date, legitimacy))
            .map(|s| (s.law, i as u16))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_years_count_from_the_day() {
        let since = (1922, 4, 3);
        assert_eq!(full_years(since, Date::new(1927, 1, 1)), 4);
        assert_eq!(full_years(since, Date::new(1927, 4, 3)), 5);
        assert_eq!(full_years(since, Date::new(1928, 1, 1)), 5);
    }
}
