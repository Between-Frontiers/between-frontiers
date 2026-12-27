//! Historical entries that only measure (`Switches::history_entries`; fatia H2 of
//! `docs/history-rails.pt-BR.md`, "Entradas históricas"). An entry is a storyline of one
//! country with a window, a condition to open, milestones and an exit, read from
//! `data/history/entries.ron`:
//!
//! - it opens on the first month inside its window when its condition holds;
//! - each milestone is reached on the first month, once open, its condition holds;
//! - it closes with success when every milestone is reached, and with failure when its condition
//!   has been false for `exit_years` in a row or two years have passed since the window's end.
//!
//! It never writes the rest of the world: the milestones are the scorecard's (`bf-bench
//! --events-out`), and the pressure that an open entry adds comes with H3. Every milestone has a
//! reference date with a page source (HR12); a milestone without one is not in the data.
//!
//! The entries of `data/history/entries_interwar.ron` follow the others with
//! `Switches::history_entries_interwar`. Their conditions also read the world outside the
//! politics: the agreements, who holds a state, the currency, the wars and the bonds.

use std::sync::Arc;

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Date, Fixed};
use serde::{Deserialize, Serialize};

use crate::game::GameWorld;
use crate::politics::Politics;

/// Years after the window's end before an entry that never finished closes.
pub const AFTER_WINDOW_YEARS: i32 = 2;

/// One condition over the measured state of the entry's country.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub enum Condition {
    /// The law (catalogue key) is in force.
    Law(String),
    /// One of these laws (catalogue keys) is in force: the one of the time, or one that goes
    /// further. Pushes no movement (`history_pressure`).
    AnyLaw(Vec<String>),
    /// The law is not in force.
    NotLaw(String),
    /// The movement (catalogue key) has at least this support, per mille.
    Movement(String, u16),
    /// Unemployment (`econ::gold::unemployment`) at least this, per mille.
    Unemployment(u16),
    /// Legitimacy at most this, per mille.
    LegitimacyAtMost(u16),
    /// The agreement of 1925 with this key (`diplomacy.ron`) has ended.
    AgreementEnded(String),
    /// An agreement in force has a clause of this kind (catalogue key) that the country gives
    /// to the other (tag of 1925) or receives from it.
    AgreementWith(String, String),
    /// The state (key of the map) is held by the country or by a subject of it.
    Holds(String),
    /// The currency is on gold; off it. Neither without `Switches::gold_standard`.
    OnGold,
    OffGold,
    /// At war with this country (tag of 1925).
    AtWarWith(String),
    /// Holds land and answers to no overlord.
    Sovereign,
}

/// `data/history/entries.ron`: one milestone.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MilestoneDef {
    pub key: String,
    /// All must hold.
    pub when: Vec<Condition>,
    /// The reference date, `YYYY-MM-DD`, and its page source (HR12).
    pub reference_date: String,
    pub source: String,
    /// H4 (`casus_belli`): a war milestone, with the tag of 1925 it is against. While the
    /// entry is open and the milestone not reached, the country holds a casus belli against it.
    #[serde(default)]
    pub casus_belli: Option<String>,
}

/// `data/history/entries.ron`: one entry.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryDef {
    pub key: String,
    /// Tag of 1925.
    pub country: String,
    /// First and last year of the window.
    pub window: (i32, i32),
    /// All must hold to open, and to stay open (the exit by failure counts the years they do
    /// not). Empty: always.
    pub enter: Vec<Condition>,
    pub exit_years: u8,
    pub milestones: Vec<MilestoneDef>,
    /// Movements (catalogue keys) the entry pushes while open, besides those whose goal is the
    /// law of a milestone still to come (H3, `history_pressure`).
    #[serde(default)]
    pub movements: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntriesFile {
    pub entries: Vec<EntryDef>,
}

/// What the keys of the conditions name, besides the laws and the movements.
#[derive(Clone, Copy)]
pub struct Names<'a> {
    pub politics: &'a Politics,
    /// The countries' tags, in scenario order.
    pub tags: &'a [&'a str],
    /// The state with this key.
    pub state: &'a dyn Fn(&str) -> Option<u16>,
    /// The keys of the treaties of the scenario.
    pub treaties: &'a [&'a str],
    /// Whether each country starts as a subject of another.
    pub subjects: &'a [bool],
}

/// A condition with its catalogue keys resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Resolved {
    Law(u16),
    AnyLaw(Vec<u16>),
    NotLaw(u16),
    Movement(u16, u16),
    Unemployment(u16),
    LegitimacyAtMost(u16),
    AgreementEnded(Arc<str>),
    /// The clause's key and the other's tag.
    AgreementWith(Arc<str>, Arc<str>),
    Holds(u16),
    OnGold,
    OffGold,
    AtWarWith(u16),
    /// Whether the country starts as a subject: the bond while no border operation has run.
    Sovereign(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) country: usize,
    pub(crate) window: (i32, i32),
    pub(crate) enter: Vec<Resolved>,
    exit_years: u8,
    pub(crate) milestones: Vec<Vec<Resolved>>,
    /// The movements it pushes while open (H3): the listed ones.
    pub(crate) movements: Vec<u16>,
    /// The target of each milestone that is a war milestone (H4).
    pub(crate) casus_belli: Vec<Option<u16>>,
}

/// The entries resolved against the catalogue and the countries, for the system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntriesSetup {
    pub(crate) entries: Vec<Entry>,
}

pub(crate) fn resolve_condition(p: &Politics, c: &Condition) -> Result<Resolved, String> {
    let law = |k: &str| {
        p.law(k)
            .map(|l| l as u16)
            .ok_or_else(|| format!("unknown law {k}"))
    };
    Ok(match c {
        Condition::Law(k) => Resolved::Law(law(k)?),
        Condition::AnyLaw(ks) if ks.is_empty() => return Err("AnyLaw lists no law".into()),
        Condition::AnyLaw(ks) => {
            Resolved::AnyLaw(ks.iter().map(|k| law(k)).collect::<Result<_, _>>()?)
        }
        Condition::NotLaw(k) => Resolved::NotLaw(law(k)?),
        Condition::Movement(k, at) => Resolved::Movement(
            p.movement(k)
                .ok_or_else(|| format!("unknown movement {k}"))? as u16,
            *at,
        ),
        Condition::Unemployment(at) => Resolved::Unemployment(*at),
        Condition::LegitimacyAtMost(at) => Resolved::LegitimacyAtMost(*at),
        Condition::AgreementEnded(_)
        | Condition::AgreementWith(..)
        | Condition::Holds(_)
        | Condition::OnGold
        | Condition::OffGold
        | Condition::AtWarWith(_)
        | Condition::Sovereign => return Err(format!("{c:?} is read only in an entry")),
    })
}

/// [`resolve_condition`] for an entry of country `country`, with the readings of the world.
fn resolve_in(n: &Names, country: usize, c: &Condition) -> Result<Resolved, String> {
    Ok(match c {
        Condition::AgreementEnded(k) => {
            if !n.treaties.contains(&k.as_str()) {
                return Err(format!("unknown treaty {k}"));
            }
            Resolved::AgreementEnded(k.as_str().into())
        }
        Condition::AgreementWith(clause, t) => {
            if !crate::treaty::ClauseKind::KEYS.contains(&clause.as_str()) {
                return Err(format!("unknown clause {clause}"));
            }
            if !n.tags.contains(&t.as_str()) {
                return Err(format!("unknown country {t}"));
            }
            Resolved::AgreementWith(clause.as_str().into(), t.as_str().into())
        }
        Condition::Holds(k) => {
            Resolved::Holds((n.state)(k).ok_or_else(|| format!("unknown state {k}"))?)
        }
        Condition::OnGold => Resolved::OnGold,
        Condition::OffGold => Resolved::OffGold,
        Condition::AtWarWith(t) => Resolved::AtWarWith(
            n.tags
                .iter()
                .position(|x| x == t)
                .ok_or_else(|| format!("unknown country {t}"))? as u16,
        ),
        Condition::Sovereign => {
            Resolved::Sovereign(n.subjects.get(country).copied().unwrap_or(false))
        }
        _ => resolve_condition(n.politics, c)?,
    })
}

/// Parses `YYYY-MM-DD`.
pub fn parse_date(d: &str) -> Option<Date> {
    let mut it = d.split('-').map(str::parse::<i32>);
    let (y, m, day) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
    ((1..=12).contains(&m) && (1..=31).contains(&day)).then(|| Date::new(y, m as u8, day as u8))
}

impl EntriesFile {
    /// The entries of the folder `data/history`: those of `entries.ron`, then those of
    /// `entries_interwar.ron`. The state of a run has the first ones alone without
    /// `Switches::history_entries_interwar`. `None` without the first file.
    pub fn read(history: &std::path::Path) -> Option<Self> {
        let file = |name: &str| -> Option<Self> {
            ron::from_str(&std::fs::read_to_string(history.join(name)).ok()?).ok()
        };
        let mut all = file("entries.ron")?;
        if let Some(more) = file("entries_interwar.ron") {
            all.entries.extend(more.entries);
        }
        Some(all)
    }

    /// [`EntriesFile::resolve_with`] for entries that name no state nor treaty.
    pub fn resolve(&self, p: &Politics, tags: &[&str]) -> Result<EntriesSetup, String> {
        self.resolve_with(&Names {
            politics: p,
            tags,
            state: &|_| None,
            treaties: &[],
            subjects: &[],
        })
    }

    /// Checks every key and date, and resolves them against the catalogue, the countries, the
    /// map and the treaties.
    pub fn resolve_with(&self, n: &Names) -> Result<EntriesSetup, String> {
        let (p, tags) = (n.politics, n.tags);
        let mut entries = Vec::new();
        for e in &self.entries {
            let at = |m: &str| format!("historical entry {}: {m}", e.key);
            let country = tags
                .iter()
                .position(|t| *t == e.country)
                .ok_or_else(|| at(&format!("unknown country {}", e.country)))?;
            if e.window.0 > e.window.1 || e.milestones.is_empty() {
                return Err(at("an empty window or no milestone"));
            }
            let all = |cs: &[Condition]| {
                cs.iter()
                    .map(|c| resolve_in(n, country, c).map_err(|m| at(&m)))
                    .collect::<Result<Vec<_>, _>>()
            };
            let mut milestones = Vec::new();
            let mut casus_belli = Vec::new();
            for m in &e.milestones {
                casus_belli.push(match &m.casus_belli {
                    Some(t) => Some(
                        tags.iter()
                            .position(|x| x == t)
                            .ok_or_else(|| at(&format!("{}: unknown country {t}", m.key)))?
                            as u16,
                    ),
                    None => None,
                });
                if parse_date(&m.reference_date).is_none() || m.source.trim().is_empty() {
                    return Err(at(&format!("{}: no reference date or no source", m.key)));
                }
                milestones.push(all(&m.when)?);
            }
            let movements = e
                .movements
                .iter()
                .map(|k| {
                    p.movement(k)
                        .map(|m| m as u16)
                        .ok_or_else(|| at(&format!("unknown movement {k}")))
                })
                .collect::<Result<_, _>>()?;
            entries.push(Entry {
                country,
                window: e.window,
                enter: all(&e.enter)?,
                exit_years: e.exit_years,
                milestones,
                movements,
                casus_belli,
            });
        }
        Ok(EntriesSetup { entries })
    }
}

/// `(year, month, day)`, as the save keeps dates.
pub type Day = (i32, u8, u8);

fn day(d: Date) -> Day {
    (d.year, d.month, d.day)
}

/// One entry in the run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryState {
    pub opened: Option<Day>,
    /// The day it closed and whether every milestone was reached.
    pub closed: Option<(Day, bool)>,
    /// The first month, while open, of the current run of months with the condition false.
    pub failing_since: Option<Day>,
    /// The day each milestone was reached.
    pub milestones: Vec<Option<Day>>,
}

/// Every entry of `data/history/entries.ron`, in its order; empty with the switch off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntriesState {
    pub entries: Vec<EntryState>,
}

impl EntriesState {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl HashState for EntriesState {
    fn hash_state(&self, h: &mut StateHasher) {
        let opt = |h: &mut StateHasher, d: &Option<Day>| match d {
            Some((y, m, dd)) => {
                h.write_u8(1);
                h.write_i64(i64::from(*y));
                h.write_u8(*m);
                h.write_u8(*dd);
            }
            None => h.write_u8(0),
        };
        for e in &self.entries {
            opt(h, &e.opened);
            opt(h, &e.closed.map(|c| c.0));
            h.write_u8(e.closed.map_or(2, |c| u8::from(c.1)));
            opt(h, &e.failing_since);
            for m in &e.milestones {
                opt(h, m);
            }
        }
    }
}

/// Whether an agreement in force has a clause `kind` between country `c` and tag `other`, given by
/// either to the other.
fn bound(world: &GameWorld, c: usize, kind: &str, other: &str) -> bool {
    let Some((_, me)) = world.countries.iter().nth(c) else {
        return false;
    };
    let me = me.tag.as_str();
    world.treaties.agreements.iter().any(|a| {
        a.kept.iter().filter(|k| k.kind.key() == kind).any(|k| {
            let (gives, takes) = (a.side(&k.giver), a.side(&k.receiver));
            (gives.contains(&me) && takes.contains(&other))
                || (gives.contains(&other) && takes.contains(&me))
        })
    })
}

/// Whether country `c`, or a subject of it, holds `state`.
fn holds_state(world: &GameWorld, c: usize, state: u16) -> bool {
    world
        .econ
        .regions
        .iter()
        .find(|r| r.state == state)
        .is_some_and(|r| {
            let owner = usize::from(r.market);
            owner == c
                || (world.borders.subjects.get(owner))
                    .and_then(Option::as_ref)
                    .is_some_and(|s| usize::from(s.overlord) == c)
        })
}

pub(crate) fn holds(c: &Resolved, world: &GameWorld, country: usize, unemployment: Fixed) -> bool {
    let s = &world.politics;
    let gold = || world.gold.countries.get(country).map(|g| g.regime);
    match *c {
        Resolved::Law(l) => s.laws_in_force(country).contains(&Some(l)),
        Resolved::AnyLaw(ref ls) => {
            let laws = s.laws_in_force(country);
            ls.iter().any(|&l| laws.contains(&Some(l)))
        }
        Resolved::NotLaw(l) => !s.laws_in_force(country).contains(&Some(l)),
        Resolved::Movement(k, at) => s
            .movements
            .get(country)
            .and_then(|m| m.get(usize::from(k)))
            .is_some_and(|m| m.support >= at),
        Resolved::Unemployment(at) => unemployment >= Fixed::from_raw(i64::from(at)),
        Resolved::LegitimacyAtMost(at) => s.legitimacy(country) <= at,
        Resolved::AgreementEnded(ref k) => world.treaties.ended.iter().any(|a| a.key == **k),
        Resolved::AgreementWith(ref k, ref t) => bound(world, country, k, t),
        Resolved::Holds(state) => holds_state(world, country, state),
        Resolved::OnGold => gold() == Some(crate::econ::gold::Regime::Gold),
        Resolved::OffGold => gold().is_some_and(|g| g != crate::econ::gold::Regime::Gold),
        Resolved::AtWarWith(t) => world.war.conflicts.at_war(country as u16, t),
        Resolved::Sovereign(starts_subject) => {
            let subject = match world.borders.subjects.get(country) {
                Some(s) => s.is_some(),
                None => starts_subject,
            };
            !subject && (world.econ.regions.iter()).any(|r| usize::from(r.market) == country)
        }
    }
}

/// One condition measured now, for a screen: whether it holds, and the value set against its
/// threshold, per mille (`None` for what is met or not, as a law in force).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub holds: bool,
    pub now: Option<i64>,
}

pub(crate) fn read_resolved(c: &Resolved, world: &GameWorld, country: usize) -> Reading {
    let idle = match c {
        Resolved::Unemployment(_) => crate::agendas::unemployment_of(world, country),
        _ => Fixed::ZERO,
    };
    let s = &world.politics;
    Reading {
        holds: holds(c, world, country, idle),
        now: match *c {
            Resolved::Movement(k, _) => Some(
                s.movements
                    .get(country)
                    .and_then(|m| m.get(usize::from(k)))
                    .map_or(0, |m| i64::from(m.support)),
            ),
            Resolved::Unemployment(_) => Some(idle.raw()),
            Resolved::LegitimacyAtMost(_) => Some(i64::from(s.legitimacy(country))),
            _ => None,
        },
    }
}

impl EntriesSetup {
    /// The conditions to open entry `entry`, or those of its milestone `milestone`, measured now
    /// in its country, in the order of the file. Empty for an entry the setup does not have.
    pub fn readings(&self, entry: usize, milestone: Option<usize>, w: &GameWorld) -> Vec<Reading> {
        let Some(e) = self.entries.get(entry) else {
            return Vec::new();
        };
        let conditions = match milestone {
            None => Some(&e.enter),
            Some(m) => e.milestones.get(m),
        };
        conditions
            .into_iter()
            .flatten()
            .map(|c| read_resolved(c, w, e.country))
            .collect()
    }
}

/// Condition `c` of an entry measured now in `country`, as [`month`] measures it; `None` when
/// the catalogue lacks its key, or when it reads the world outside the politics
/// ([`EntriesSetup::readings`] measures those).
pub fn reading(p: &Politics, c: &Condition, world: &GameWorld, country: usize) -> Option<Reading> {
    let c = resolve_condition(p, c).ok()?;
    Some(read_resolved(&c, world, country))
}

/// One month of every entry: what opened, which milestones came, what closed.
pub fn month(setup: &EntriesSetup, world: &GameWorld, date: Date) -> EntriesState {
    let mut next = world.history_entries.clone();
    next.entries
        .resize(setup.entries.len(), EntryState::default());
    let idle = crate::econ::gold::unemployment(&world.econ.regions, world.econ.markets.len());
    for (e, st) in setup.entries.iter().zip(&mut next.entries) {
        st.milestones.resize(e.milestones.len(), None);
        if st.closed.is_some() {
            continue;
        }
        let u = idle.get(e.country).copied().unwrap_or(Fixed::ZERO);
        let all = |cs: &[Resolved]| cs.iter().all(|c| holds(c, world, e.country, u));
        let entering = all(&e.enter);
        let Some(_) = st.opened else {
            let inside = (e.window.0..=e.window.1).contains(&date.year);
            if inside && entering {
                st.opened = Some(day(date));
            } else {
                continue;
            }
            mark(e, st, date, &all);
            continue;
        };
        mark(e, st, date, &all);
        if st.closed.is_some() {
            continue;
        }
        st.failing_since = if entering {
            None
        } else {
            st.failing_since.or(Some(day(date)))
        };
        let failed = st.failing_since.is_some_and(|(y, m, _)| {
            (date.year - y) * 12 + i32::from(date.month) - i32::from(m)
                >= 12 * i32::from(e.exit_years)
        });
        if failed || date.year > e.window.1 + AFTER_WINDOW_YEARS {
            st.closed = Some((day(date), false));
        }
    }
    next
}

fn mark(e: &Entry, st: &mut EntryState, date: Date, all: &dyn Fn(&[Resolved]) -> bool) {
    for (m, reached) in e.milestones.iter().zip(&mut st.milestones) {
        if reached.is_none() && all(m) {
            *reached = Some(day(date));
        }
    }
    if st.milestones.iter().all(Option::is_some) {
        st.closed = Some((day(date), true));
    }
}

/// The monthly system.
pub struct EntriesMonth {
    pub setup: Arc<EntriesSetup>,
}

impl System<GameWorld> for EntriesMonth {
    type Changes = Option<EntriesState>;

    fn name(&self) -> &'static str {
        "history_entries"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 8 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .write(crate::polity::POLITY)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        let next = month(&self.setup, world, ctx.date);
        (next != world.history_entries).then_some(next)
    }

    fn apply(&self, _ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        if let Some(n) = changes {
            world.history_entries = n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_parse_and_bad_ones_do_not() {
        assert_eq!(parse_date("1933-07-14"), Some(Date::new(1933, 7, 14)));
        assert_eq!(parse_date("1933-13-01"), None);
        assert_eq!(parse_date("1933"), None);
    }
}
