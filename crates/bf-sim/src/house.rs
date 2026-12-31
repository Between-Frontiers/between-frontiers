//! Laws that need votes (`Switches::laws_need_votes`, off; docs/politics.pt-BR.md, "Votos,
//! coalizão e negociação"). Where there is a vote, the player's bills are voted by a house: each
//! interest group splits its clout between the government's bench and the others, a bench follows
//! its government in part, and a law needs a share of the votes cast and of the whole house.
//!
//! A government short of half the house may take in partners, and a group that votes against a bill
//! may be won with a promise, which binds the government for two years.
//!
//! Only the player's country has a house, and only while it votes: without one, and with a player
//! whose laws nobody votes, nothing changes. The values are in `data/politics/house.ron`; the
//! countries whose share of the seats of 1925 comes from a source, in
//! `data/scenario/1925/house.ron`.

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::{Date, Fixed};
use serde::{Deserialize, Serialize};

use crate::bills::{Bill, BillsSetup, BillsState};
use crate::decrees::first_after;
use crate::econ::public;
use crate::econ::state::Market;
use crate::game::GameWorld;
use crate::governing::GoverningSetup;
use crate::politics::Politics;
use crate::polity::{STANCE_UNIT, stances};

/// Full scale of a stance, a share and a likeness.
const FULL: i64 = 1000;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BenchesDef {
    pub inside: u16,
    pub outside: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartnersDef {
    pub target: u16,
    pub least: u16,
    pub kinship: u16,
    pub most: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VotesDef {
    pub yes: i32,
    pub no: i32,
}

/// What a law needs in favour, per mille of the votes cast and of the house.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub cast: u16,
    pub house: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConcessionDef {
    pub worth: i32,
    pub principle: i32,
    pub by_law: u8,
    pub by_country: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonthsDef {
    pub kept: u8,
    pub law: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrokenDef {
    pub legitimacy: u16,
    pub years: u8,
}

/// The categories of `Budget::priority`, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Works {
    Infrastructure,
    Education,
    Health,
    Housing,
    Research,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorksDef {
    pub group: String,
    pub works: Works,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxDef {
    pub group: String,
    pub class: u8,
}

/// `data/politics/house.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseFile {
    pub benches: BenchesDef,
    pub discipline: u16,
    pub partners: PartnersDef,
    pub votes: VotesDef,
    pub common: Mark,
    pub deep: Mark,
    pub deep_steps: u8,
    pub street: u16,
    pub concession: ConcessionDef,
    pub months: MonthsDef,
    pub broken: BrokenDef,
    pub works: Vec<WorksDef>,
    pub taxes: Vec<TaxDef>,
}

/// The seats the government of one country held on the start date.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatsDef {
    pub tag: String,
    /// Seats of the parties in office, and of the whole chamber. They governed with no partner.
    pub seats: (u16, u16),
    /// The page and the fact read there.
    pub source: String,
}

/// `data/scenario/1925/house.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatsFile {
    pub countries: Vec<SeatsDef>,
}

/// The two files resolved against the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HouseSetup {
    /// By interest group.
    works: Vec<Option<Works>>,
    taxes: Vec<Option<u8>>,
    /// Per mille of the house, by tag.
    seats: Vec<(String, u16)>,
    /// A group whose satisfaction is this or less goes along with nobody.
    discontent: i32,
    pub file: HouseFile,
}

impl HouseFile {
    /// `discontent`: `GoverningFile::discontent`.
    pub fn resolve(
        &self,
        seats: &SeatsFile,
        discontent: i32,
        p: &Politics,
    ) -> Result<HouseSetup, String> {
        let group =
            |k: &String| (p.interest_group(k)).ok_or_else(|| format!("no interest group {k}"));
        let shares = [
            self.benches.inside,
            self.benches.outside,
            self.discipline,
            self.partners.target,
            self.common.cast,
            self.common.house,
            self.deep.cast,
            self.deep.house,
            self.street,
        ];
        if shares.iter().any(|x| i64::from(*x) > FULL) {
            return Err("a share over 1000".into());
        }
        if self.votes.no >= self.votes.yes || self.deep_steps == 0 || self.broken.years == 0 {
            return Err("no room between the votes, or a step or a time of zero".into());
        }
        let n = p.interest_groups.len();
        let (mut works, mut taxes) = (vec![None; n], vec![None; n]);
        for r in &self.works {
            if works[group(&r.group)?].replace(r.works).is_some() {
                return Err(format!("{}: two rows of works", r.group));
            }
        }
        for r in &self.taxes {
            if usize::from(r.class) >= crate::econ::state::TAX_CLASSES {
                return Err(format!("{}: no tax class {}", r.group, r.class));
            }
            if taxes[group(&r.group)?].replace(r.class).is_some() {
                return Err(format!("{}: two rows of taxes", r.group));
            }
        }
        let mut held: Vec<(String, u16)> = Vec::new();
        for d in &seats.countries {
            let (own, all) = d.seats;
            if own > all || all == 0 || d.source.trim().is_empty() {
                return Err(format!("{}: no such seats, or no source", d.tag));
            }
            if held.iter().any(|(t, _)| *t == d.tag) {
                return Err(format!("{}: two rows", d.tag));
            }
            let share = (i64::from(own) * FULL + i64::from(all) / 2) / i64::from(all);
            held.push((d.tag.clone(), share as u16));
        }
        Ok(HouseSetup {
            works,
            taxes,
            seats: held,
            discontent,
            file: self.clone(),
        })
    }
}

/// What a government gives a group for its votes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Concession {
    /// The weight of a category of public works goes up one step and does not come down.
    Works(Works),
    /// The tax rate of a class does not go up.
    Tax(u8),
    /// A law the group wants is proposed and kept until its vote.
    Law(u16),
    /// The group enters the government.
    Seat,
}

/// A promise of the government of a country to an interest group.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Promise {
    pub country: u16,
    pub group: u16,
    pub offer: Concession,
    /// The bill it buys votes for; `None` once it binds.
    pub bill: Option<u16>,
    /// The day it was made, then the day it began to bind.
    pub since: Date,
    /// The last day it binds; of a law, the day it must be proposed by.
    pub until: Date,
    /// The weight or the rate it holds.
    pub level: u32,
    /// The bill of the law promised is on its way.
    pub proposed: bool,
    /// A concession was offered for that bill.
    pub fought: bool,
}

/// A group whose promise was broken: it gives the government nothing until the end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grudge {
    pub country: u16,
    pub group: u16,
    pub since: Date,
    pub until: Date,
}

/// Who sits with the government of a country besides the groups it was formed with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    pub country: u16,
    /// The day its government was formed (`Government::since`).
    pub since: Date,
    pub partners: Vec<u16>,
    /// Groups of the government that left it.
    pub left: Vec<u16>,
    /// The share of the house, per mille, a source gives it; until it takes a partner.
    pub seats: Option<u16>,
}

/// What the player asked for today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ask {
    /// This concession to a group for the bill on its way.
    Offer(u16, Concession),
    /// The concession for the bill on its way is taken back.
    Retract(u16),
    /// A group enters the government at its price.
    Invite(u16),
    /// A partner leaves it.
    Dismiss(u16),
}

/// `GameWorld::house`; empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseState {
    pub houses: Vec<House>,
    pub promises: Vec<Promise>,
    pub grudges: Vec<Grudge>,
    /// Read and emptied the same day.
    pub asked: Vec<(u16, Ask)>,
}

fn hash_offer(o: Concession, h: &mut StateHasher) {
    let (kind, what) = match o {
        Concession::Works(w) => (0, w as u16),
        Concession::Tax(c) => (1, u16::from(c)),
        Concession::Law(l) => (2, l),
        Concession::Seat => (3, 0),
    };
    h.write_u8(kind);
    h.write_u16(what);
}

impl HashState for HouseState {
    fn hash_state(&self, h: &mut StateHasher) {
        let option = |h: &mut StateHasher, x: Option<u16>| {
            h.write_u32(x.map_or(0, |x| u32::from(x) + 1));
        };
        h.write_len(self.houses.len());
        for x in &self.houses {
            h.write_u16(x.country);
            x.since.hash_state(h);
            for list in [&x.partners, &x.left] {
                h.write_len(list.len());
                for &g in list {
                    h.write_u16(g);
                }
            }
            option(h, x.seats);
        }
        h.write_len(self.promises.len());
        for x in &self.promises {
            h.write_u16(x.country);
            h.write_u16(x.group);
            hash_offer(x.offer, h);
            option(h, x.bill);
            x.since.hash_state(h);
            x.until.hash_state(h);
            h.write_u32(x.level);
            h.write_u8(u8::from(x.proposed) + 2 * u8::from(x.fought));
        }
        h.write_len(self.grudges.len());
        for x in &self.grudges {
            h.write_u16(x.country);
            h.write_u16(x.group);
            x.since.hash_state(h);
            x.until.hash_state(h);
        }
        h.write_len(self.asked.len());
        for &(c, ask) in &self.asked {
            h.write_u16(c);
            let (kind, g) = match ask {
                Ask::Offer(g, _) => (0, g),
                Ask::Retract(g) => (1, g),
                Ask::Invite(g) => (2, g),
                Ask::Dismiss(g) => (3, g),
            };
            h.write_u8(kind);
            h.write_u16(g);
            if let Ask::Offer(_, o) = ask {
                hash_offer(o, h);
            }
        }
    }
}

impl HouseState {
    pub fn is_empty(&self) -> bool {
        self.houses.is_empty()
            && self.promises.is_empty()
            && self.grudges.is_empty()
            && self.asked.is_empty()
    }

    pub fn of(&self, country: usize) -> Option<&House> {
        (self.houses.iter()).find(|x| usize::from(x.country) == country)
    }

    /// `country` begins again under another owner's laws.
    pub fn forget(&mut self, country: usize) {
        let other = |c: u16| usize::from(c) != country;
        self.houses.retain(|x| other(x.country));
        self.promises.retain(|x| other(x.country));
        self.grudges.retain(|x| other(x.country));
        self.asked.retain(|x| other(x.0));
    }

    /// The promises of `country`, made and offered.
    pub fn promises(&self, country: usize) -> impl Iterator<Item = &Promise> {
        (self.promises.iter()).filter(move |x| usize::from(x.country) == country)
    }

    pub fn grudge(&self, country: usize, group: usize) -> Option<&Grudge> {
        (self.grudges.iter())
            .find(|x| usize::from(x.country) == country && usize::from(x.group) == group)
    }

    /// The legitimacy the broken promises take from `country` on `date`, per mille.
    pub fn dent(&self, setup: &HouseSetup, country: usize, date: Date) -> i32 {
        let months =
            |a: Date, b: Date| (b.year - a.year) * 12 + i32::from(b.month) - i32::from(a.month);
        (self.grudges.iter())
            .filter(|x| usize::from(x.country) == country)
            .map(|x| {
                let whole = months(x.since, x.until).max(1);
                let left = months(date, x.until).clamp(0, whole);
                i32::from(setup.file.broken.legitimacy) * left / whole
            })
            .sum()
    }
}

/// The interest groups that govern `country`, with the partners and without those that left.
pub fn seated(world: &GameWorld, state: &HouseState, country: usize) -> Vec<u16> {
    let mut out = world.governing.groups(country).to_vec();
    if let Some(x) = state.of(country) {
        out.retain(|g| !x.left.contains(g));
        out.extend(
            x.partners
                .iter()
                .filter(|g| !out.contains(g))
                .copied()
                .collect::<Vec<_>>(),
        );
        out.sort_unstable();
    }
    out
}

/// How one interest group votes, per mille of the house.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub yes: i32,
    pub no: i32,
    pub abstain: i32,
    /// How it stands with what it was promised, from −1000 to 1000.
    pub stance: i32,
}

/// A vote as it would be today, per mille of the house.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vote {
    pub yes: i32,
    pub no: i32,
    /// What the street adds to those in favour, already in `yes`.
    pub street: i32,
    /// Whether the law asks for the higher mark for being deep, emergency or not.
    pub deep: bool,
    /// What it needs today.
    pub mark: Mark,
}

impl Vote {
    /// The votes in favour the law needs with today's votes against.
    pub fn needed(&self) -> i32 {
        // yes ≥ cast × (yes + no), rounded up.
        let (cast, no) = (i64::from(self.mark.cast), i64::from(self.no));
        let rest = (FULL - cast).max(1);
        let by_cast = (cast * no + rest - 1) / rest;
        by_cast.max(self.mark.house.into()).max(1) as i32
    }

    pub fn passes(&self) -> bool {
        self.yes >= self.needed()
    }
}

/// A house on one day: who governs, and how much of each group sits with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Benches {
    pub seated: Vec<u16>,
    pub clout: Vec<i64>,
    /// By group, per mille of its clout with the government.
    pub inside: Vec<i64>,
}

impl Benches {
    fn whole(&self) -> i64 {
        self.clout.iter().sum::<i64>().max(1)
    }

    /// Per mille of the house with the government.
    pub fn share(&self) -> i32 {
        let sum: i64 = (self.clout.iter().zip(&self.inside))
            .map(|(w, i)| w * i)
            .sum();
        (sum / self.whole()) as i32
    }

    /// The stance of those who govern, each by its clout.
    fn government(&self, stands: &[i64]) -> i64 {
        let of = |g: &u16| self.clout.get(usize::from(*g)).copied().unwrap_or(0);
        let whole: i64 = self.seated.iter().map(of).sum();
        let sum: i64 = (self.seated.iter())
            .map(|g| of(g) * stands.get(usize::from(*g)).copied().unwrap_or(0))
            .sum();
        if whole > 0 { sum / whole } else { 0 }
    }
}

/// Each group on `law` in `country`, −1000 to 1000.
fn stands(p: &Politics, world: &GameWorld, country: usize, law: usize) -> Vec<i64> {
    (stances(p, &world.politics, country, law).iter())
        .map(|st| (st.total * FULL / STANCE_UNIT).clamp(-FULL, FULL))
        .collect()
}

/// Why a concession or a partner is not to be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// It holds a broken promise against the government until this day.
    Grudge(Date),
    /// It votes for the law already.
    InFavour,
    /// The law is a matter of principle to it.
    Principle,
    /// The bill, or the country, has all the promises it may have.
    TooMany,
    /// The group was offered something for this bill already.
    Offered,
    /// It has too little weight in the house.
    Small,
    /// What it wants of the laws is too far from what the government wants.
    Apart,
    /// The government has all the partners it may have.
    Full,
}

impl HouseSetup {
    /// Whether the bills of `country` are voted by a house: the player's, where there is a vote.
    pub fn holds(governing: &GoverningSetup, world: &GameWorld, country: usize) -> bool {
        let player = world
            .player
            .and_then(|id| world.countries.iter().position(|(i, _)| i == id));
        player == Some(country)
            && governing.votes(&world.politics, country)
            && !world.governing.groups(country).is_empty()
    }

    /// The benches of `country` with `seated` in the government.
    fn benches_with(
        &self,
        world: &GameWorld,
        c: usize,
        seated: Vec<u16>,
        share: Option<u16>,
    ) -> Benches {
        let clout: Vec<i64> = (world.politics.clout.get(c))
            .map_or_else(Vec::new, |v| v.iter().map(|&w| i64::from(w)).collect());
        let b = &self.file.benches;
        let inside = (0..clout.len())
            .map(|g| {
                i64::from(if seated.contains(&(g as u16)) {
                    b.inside
                } else {
                    b.outside
                })
            })
            .collect();
        let mut out = Benches {
            seated,
            clout,
            inside,
        };
        if let Some(want) = share.map(i64::from) {
            let have = i64::from(out.share());
            for i in &mut out.inside {
                *i = if want <= have {
                    *i * want / have.max(1)
                } else {
                    *i + (FULL - *i) * (want - have) / (FULL - have).max(1)
                };
            }
        }
        out
    }

    /// The house of `country` today.
    pub fn benches(&self, world: &GameWorld, state: &HouseState, country: usize) -> Benches {
        let seats = state.of(country).and_then(|x| x.seats);
        self.benches_with(world, country, seated(world, state, country), seats)
    }

    /// Whether `law` changes much: on the list of the heavy ones, or steps away.
    pub fn deep(
        &self,
        bills: &BillsSetup,
        p: &Politics,
        world: &GameWorld,
        c: usize,
        law: usize,
    ) -> bool {
        let group = usize::from(p.laws[law].group);
        let at = |x: usize| {
            p.groups[group]
                .laws
                .iter()
                .position(|&y| usize::from(y) == x)
        };
        let now = (world.politics.law_in_force(c, group)).and_then(|l| at(l.into()));
        bills.is_heavy(law)
            || (now.zip(at(law))).is_some_and(|(a, b)| a.abs_diff(b) >= self.file.deep_steps.into())
    }

    /// The vote of `law` today, and how each group votes. `given`: groups with a concession for it.
    #[allow(clippy::too_many_arguments)]
    pub fn vote(
        &self,
        bills: &BillsSetup,
        p: &Politics,
        world: &GameWorld,
        state: &HouseState,
        c: usize,
        law: usize,
        (emergency, street): (bool, i32),
        given: &[u16],
    ) -> (Vote, Vec<Side>) {
        let f = &self.file;
        let b = self.benches(world, state, c);
        let mut stand = stands(p, world, c, law);
        for &g in given {
            if let Some(x) = stand.get_mut(usize::from(g))
                && *x > f.concession.principle.into()
            {
                *x += i64::from(f.concession.worth);
            }
        }
        let lead = b.government(&stand);
        let (aye, nay) = (i64::from(f.votes.yes), i64::from(f.votes.no));
        let discipline = i64::from(f.discipline);
        let legitimacy = i64::from(world.politics.legitimacy(c));
        // Millionths of the clout, by group: for and against.
        let mut cast = Vec::with_capacity(b.clout.len());
        for (g, &w) in b.clout.iter().enumerate() {
            let s = stand.get(g).copied().unwrap_or(0);
            let bench = ((FULL - discipline) * s + discipline * lead) / FULL;
            let (mut yes, mut no) = (0, 0);
            for (part, x, governs) in [
                (w * b.inside[g], bench, true),
                (w * (FULL - b.inside[g]), s, false),
            ] {
                if x >= aye {
                    yes += part;
                } else if x <= nay {
                    no += part;
                } else if governs
                    && state.grudge(c, g).is_none()
                    && world.governing.satisfaction(p, &world.politics, c, g) > self.discontent
                {
                    // One with no view of its own goes along, as far as the government is heeded.
                    if lead >= aye {
                        yes += part * legitimacy / FULL;
                    } else if lead <= nay {
                        no += part * legitimacy / FULL;
                    }
                }
            }
            cast.push((yes, no));
        }
        let whole = b.whole();
        let share = |x: i64| (x / whole) as i32;
        let sides: Vec<Side> = (cast.iter().zip(&b.clout).enumerate())
            .map(|(g, (&(yes, no), &w))| Side {
                yes: share(yes),
                no: share(no),
                abstain: share(w * FULL - yes - no),
                stance: stand.get(g).copied().unwrap_or(0) as i32,
            })
            .collect();
        let street = street.clamp(0, f.street.into());
        let deep = self.deep(bills, p, world, c, law);
        let mut mark = if deep && !emergency { f.deep } else { f.common };
        if emergency {
            mark.house = 0;
        }
        let vote = Vote {
            yes: share(cast.iter().map(|x| x.0).sum()) + street,
            no: share(cast.iter().map(|x| x.1).sum()),
            street,
            deep,
            mark,
        };
        (vote, sides)
    }

    /// The likeness, −1000 to 1000, of what each group and those who govern want of every law `c`
    /// could change to.
    pub fn kinship(
        &self,
        bills: &BillsSetup,
        p: &Politics,
        world: &GameWorld,
        state: &HouseState,
        c: usize,
    ) -> Vec<i32> {
        let b = self.benches(world, state, c);
        // By group: its stance times the government's, and its own squared.
        let mut sums = vec![(0i64, 0i64); b.clout.len()];
        let mut theirs = 0i64;
        for law in 0..p.laws.len() {
            let now = world.politics.law_in_force(c, p.laws[law].group.into());
            if now.is_none_or(|x| usize::from(x) == law)
                || !bills.takes_time(p, &world.politics, &world.governing, c, law)
            {
                continue;
            }
            let s = stands(p, world, c, law);
            let y = b.government(&s);
            theirs += y * y;
            for (sum, x) in sums.iter_mut().zip(s) {
                sum.0 += x * y;
                sum.1 += x * x;
            }
        }
        let like = |(both, own): (i64, i64)| {
            let size = own.isqrt() * theirs.isqrt();
            if size > 0 {
                (both * FULL / size).clamp(-FULL, FULL) as i32
            } else {
                0
            }
        };
        sums.into_iter().map(like).collect()
    }

    /// Whether `group` would enter the government of `country`; `kin`: [`Self::kinship`].
    pub fn may_join(
        &self,
        world: &GameWorld,
        state: &HouseState,
        kin: &[i32],
        country: usize,
        group: usize,
    ) -> Result<(), No> {
        let f = &self.file.partners;
        if let Some(g) = state.grudge(country, group) {
            return Err(No::Grudge(g.until));
        }
        if state
            .of(country)
            .is_some_and(|x| x.partners.len() >= f.most.into())
        {
            return Err(No::Full);
        }
        let clout = world.politics.clout(country);
        if clout.get(group).is_none_or(|&w| w < f.least) {
            return Err(No::Small);
        }
        if kin.get(group).is_none_or(|&k| k < f.kinship.into()) {
            return Err(No::Apart);
        }
        Ok(())
    }

    /// The government of `country` formed on `since`: on the first day of the campaign it already
    /// has the partners it finds, or the seats the scenario gives it; later the player looks for
    /// them.
    fn form(
        &self,
        bills: &BillsSetup,
        p: &Politics,
        world: &GameWorld,
        country: usize,
        since: Date,
    ) -> House {
        let mut house = House {
            country: country as u16,
            since,
            partners: Vec::new(),
            left: Vec::new(),
            seats: None,
        };
        let first = (world.governing.countries.iter())
            .filter(|g| g.form.is_some())
            .map(|g| g.since)
            .min();
        if first != Some(since) {
            return house;
        }
        let tag = world.countries.iter().nth(country).map(|(_, c)| &c.tag);
        house.seats = (self.seats.iter())
            .find(|(t, _)| Some(t) == tag)
            .map(|(_, s)| *s);
        if house.seats.is_some() {
            return house;
        }
        let f = &self.file.partners;
        loop {
            let state = HouseState {
                houses: vec![house.clone()],
                ..HouseState::default()
            };
            let b = self.benches(world, &state, country);
            if b.share() >= f.target.into() {
                return house;
            }
            let kin = self.kinship(bills, p, world, &state, country);
            let best = (0..b.clout.len())
                .filter(|&g| !b.seated.contains(&(g as u16)))
                .filter(|&g| self.may_join(world, &state, &kin, country, g).is_ok())
                .max_by_key(|&g| (kin[g], g));
            let Some(g) = best else {
                return house;
            };
            house.partners.push(g as u16);
        }
    }

    /// What may be promised to `group` of `country` on `date`, the law it wants most first. `bill`:
    /// the law whose votes it buys, whose subject no promise may touch. `kin`: [`Self::kinship`].
    #[allow(clippy::too_many_arguments)]
    pub fn offers(
        &self,
        bills: &BillsSetup,
        p: &Politics,
        world: &GameWorld,
        state: &HouseState,
        kin: &[i32],
        (country, group, bill): (usize, usize, Option<usize>),
        date: Date,
    ) -> Vec<Concession> {
        let mut out = Vec::new();
        let promised = |o: Concession| {
            (state.promises(country)).any(|x| usize::from(x.group) == group && x.offer == o)
        };
        let wanted = (0..p.laws.len())
            .filter(|&l| {
                let g = usize::from(p.laws[l].group);
                bill.is_none_or(|b| usize::from(p.laws[b].group) != g)
                    && (world.politics.law_in_force(country, g))
                        .is_some_and(|now| usize::from(now) != l)
                    && bills.takes_time(p, &world.politics, &world.governing, country, l)
                    && p.law_open(&world.research, country, l)
                    && world.bills.resting(p, country, g, date).is_none()
                    && world.decrees.resting(p, country, g, date).is_none()
            })
            .map(|l| {
                (
                    stands(p, world, country, l)
                        .get(group)
                        .copied()
                        .unwrap_or(0),
                    l,
                )
            })
            .filter(|(s, _)| *s >= self.file.votes.yes.into())
            // The first of the catalogue among equals.
            .max_by_key(|&(s, l)| (s, std::cmp::Reverse(l)));
        out.extend(wanted.map(|(_, l)| Concession::Law(l as u16)));
        if let Some(m) = world.econ.markets.get(country) {
            let works = self.works.get(group).copied().flatten();
            out.extend(
                works
                    .filter(|&w| m.budget.priority[w as usize] < public::MAX_PRIORITY)
                    .map(Concession::Works),
            );
            let class = self.taxes.get(group).copied().flatten();
            out.extend(
                class
                    .filter(|&k| may_rise(m, k.into()))
                    .map(Concession::Tax),
            );
        }
        if !seated(world, state, country).contains(&(group as u16))
            && self.may_join(world, state, kin, country, group).is_ok()
        {
            out.push(Concession::Seat);
        }
        out.retain(|o| !promised(*o));
        out
    }

    /// Whether `group` can be won for the bill `law` of `country` with a promise.
    pub fn may_offer(
        &self,
        p: &Politics,
        world: &GameWorld,
        state: &HouseState,
        country: usize,
        group: usize,
        law: usize,
    ) -> Result<(), No> {
        let f = &self.file.concession;
        if let Some(g) = state.grudge(country, group) {
            return Err(No::Grudge(g.until));
        }
        let on_it = |x: &&Promise| x.bill == Some(law as u16);
        if (state.promises(country).filter(on_it)).any(|x| usize::from(x.group) == group) {
            return Err(No::Offered);
        }
        let s = stands(p, world, country, law)
            .get(group)
            .copied()
            .unwrap_or(0);
        if s >= self.file.votes.yes.into() {
            return Err(No::InFavour);
        }
        if s <= f.principle.into() {
            return Err(No::Principle);
        }
        if state.promises(country).filter(on_it).count() >= f.by_law.into()
            || state.promises(country).count() >= f.by_country.into()
        {
            return Err(No::TooMany);
        }
        Ok(())
    }

    /// The groups with a concession for the bill `law` of `country`.
    pub fn given(state: &HouseState, country: usize, law: usize) -> Vec<u16> {
        (state.promises(country))
            .filter(|x| x.bill == Some(law as u16))
            .map(|x| x.group)
            .collect()
    }

    /// `promise` begins to bind on `date`.
    fn bind(
        &self,
        state: &mut HouseState,
        mut x: Promise,
        date: Date,
        markets: &mut Vec<(usize, Works)>,
        world: &GameWorld,
    ) {
        let country = usize::from(x.country);
        let months = &self.file.months;
        x.bill = None;
        x.since = date;
        let law = matches!(x.offer, Concession::Law(_));
        x.until = first_after(date, if law { months.law } else { months.kept });
        let m = world.econ.markets.get(country);
        match x.offer {
            Concession::Works(w) => {
                let raised = markets.iter().filter(|y| **y == (country, w)).count() as u32;
                let now = m.map_or(0, |m| u32::from(m.budget.priority[w as usize]));
                x.level = (now + raised + 1).min(public::MAX_PRIORITY.into());
                markets.push((country, w));
            }
            Concession::Tax(k) => x.level = m.map_or(0, |m| rate(m, k.into())),
            Concession::Law(_) => {}
            Concession::Seat => join(state, country, x.group),
        }
        state.promises.push(x);
    }

    /// The promise to `group` of `country` is broken on `date`.
    fn break_word(&self, state: &mut HouseState, country: u16, group: u16, date: Date) {
        let same = |c: u16, g: u16| c == country && g == group;
        state.promises.retain(|x| !same(x.country, x.group));
        state.grudges.retain(|x| !same(x.country, x.group));
        state.grudges.push(Grudge {
            country,
            group,
            since: date,
            until: Date::new(date.year + i32::from(self.file.broken.years), date.month, 1),
        });
        if let Some(x) = state.houses.iter_mut().find(|x| x.country == country) {
            if x.partners.contains(&group) {
                x.partners.retain(|g| *g != group);
            } else if !x.left.contains(&group) {
                x.left.push(group);
            }
        }
    }

    /// The house on `date`, after the bills of the day (`bills`, `passed`), and the categories of
    /// public works that go up a step; `None` when nothing changed.
    #[allow(clippy::too_many_arguments)]
    pub fn day(
        &self,
        setup: &BillsSetup,
        governing: &GoverningSetup,
        p: &Politics,
        world: &GameWorld,
        bills: &BillsState,
        passed: &[(u16, u16)],
        date: Date,
    ) -> Option<(HouseState, Vec<(usize, Works)>)> {
        let mut state = world.house.clone();
        let mut works = Vec::new();
        state.grudges.retain(|x| date < x.until);
        let player =
            (world.player).and_then(|id| world.countries.iter().position(|(i, _)| i == id));
        state.houses.retain(|x| player == Some(x.country.into()));
        if let Some(c) = player.filter(|&c| Self::holds(governing, world, c)) {
            let since = world.governing.countries[c].since;
            let known = world
                .politics
                .clout
                .get(c)
                .is_some_and(|v| v.iter().any(|&w| w > 0));
            if known && state.of(c).is_none_or(|x| x.since != since) {
                // A new government is not bound by the word of the one before.
                state.houses.clear();
                state.promises.retain(|x| usize::from(x.country) != c);
                state.houses.push(self.form(setup, p, world, c, since));
            }
        } else {
            state.houses.clear();
        }
        self.settle(p, world, bills, passed, date, &mut state, &mut works);
        for (c, ask) in std::mem::take(&mut state.asked) {
            let c = usize::from(c);
            if state.of(c).is_some() {
                self.ask(
                    setup,
                    p,
                    world,
                    bills,
                    (c, ask),
                    date,
                    &mut state,
                    &mut works,
                );
            }
        }
        (state != world.house).then_some((state, works))
    }

    /// The promises on `date`: those for a bill voted bind or fall with it, and those that bind are
    /// held to.
    #[allow(clippy::too_many_arguments)]
    fn settle(
        &self,
        p: &Politics,
        world: &GameWorld,
        bills: &BillsState,
        passed: &[(u16, u16)],
        date: Date,
        state: &mut HouseState,
        works: &mut Vec<(usize, Works)>,
    ) {
        for mut x in std::mem::take(&mut state.promises) {
            let c = usize::from(x.country);
            let open = |l: u16| bills.of(c).is_some_and(|b: &Bill| b.law == l);
            if state.of(c).is_none() {
                continue;
            }
            if let Some(l) = x.bill {
                if passed.contains(&(x.country, l)) {
                    self.bind(state, x, date, works, world);
                } else if open(l) {
                    state.promises.push(x);
                }
                continue;
            }
            let m = world.econ.markets.get(c);
            let over = x.until <= date;
            let kept = match x.offer {
                Concession::Works(w) => {
                    // The step up of the same day is applied with this state.
                    m.is_none_or(|m| u32::from(m.budget.priority[w as usize]) >= x.level)
                }
                Concession::Tax(k) => m.is_none_or(|m| rate(m, k.into()) <= x.level),
                Concession::Seat => true,
                Concession::Law(l) => {
                    let group = usize::from(p.laws[usize::from(l)].group);
                    let now = world.politics.law_in_force(c, group);
                    if now.is_none_or(|n| n == l)
                        || passed.contains(&(x.country, l))
                        || !p.law_open(&world.research, c, l.into())
                    {
                        // Done, or no longer in the government's hands.
                        continue;
                    }
                    if open(l) {
                        x.proposed = true;
                        x.fought |= !Self::given(&world.house, c, l.into()).is_empty();
                        state.promises.push(x);
                        continue;
                    }
                    let fell = (bills.rests.iter())
                        .any(|r| (r.country, r.law) == (x.country, l) && r.fell >= x.since);
                    if fell && x.fought {
                        continue;
                    }
                    !fell && !x.proposed && !over
                }
            };
            if !kept {
                self.break_word(state, x.country, x.group, date);
            } else if !over {
                state.promises.push(x);
            }
        }
        // One broken word undoes the others to the same group.
        let grudges = std::mem::take(&mut state.grudges);
        let against =
            |x: &Promise| (grudges.iter()).any(|g| (g.country, g.group) == (x.country, x.group));
        state.promises.retain(|x| !against(x));
        state.grudges = grudges;
    }

    #[allow(clippy::too_many_arguments)]
    fn ask(
        &self,
        setup: &BillsSetup,
        p: &Politics,
        world: &GameWorld,
        bills: &BillsState,
        (c, ask): (usize, Ask),
        date: Date,
        state: &mut HouseState,
        works: &mut Vec<(usize, Works)>,
    ) {
        let bill = bills.of(c).map(|b| b.law);
        let kin = self.kinship(setup, p, world, state, c);
        let new = |group: u16, offer: Concession, bill: Option<u16>| Promise {
            country: c as u16,
            group,
            offer,
            bill,
            since: date,
            until: date,
            level: 0,
            proposed: false,
            fought: false,
        };
        match ask {
            Ask::Offer(g, offer) => {
                let (Some(l), group) = (bill, usize::from(g)) else {
                    return;
                };
                let about = (c, group, Some(usize::from(l)));
                if self.may_offer(p, world, state, c, group, l.into()).is_ok()
                    && self
                        .offers(setup, p, world, state, &kin, about, date)
                        .contains(&offer)
                {
                    state.promises.push(new(g, offer, Some(l)));
                }
            }
            Ask::Retract(g) => state
                .promises
                .retain(|x| usize::from(x.country) != c || x.group != g || x.bill.is_none()),
            Ask::Invite(g) => {
                let group = usize::from(g);
                if seated(world, state, c).contains(&g)
                    || self.may_join(world, state, &kin, c, group).is_err()
                {
                    return;
                }
                if let Some(price) = self.price(setup, p, world, state, &kin, (c, group), date) {
                    if state.promises(c).count() >= self.file.concession.by_country.into() {
                        return;
                    }
                    self.bind(state, new(g, price, None), date, works, world);
                }
                join(state, c, g);
            }
            Ask::Dismiss(g) => {
                let country = c as u16;
                if !state.of(c).is_some_and(|x| x.partners.contains(&g)) {
                    return;
                }
                let owed = (state.promises(c)).any(|x| x.group == g && x.bill.is_none());
                if owed {
                    self.break_word(state, country, g, date);
                    return;
                }
                state
                    .promises
                    .retain(|x| (x.country, x.group) != (country, g));
                for x in state.houses.iter_mut().filter(|x| x.country == country) {
                    x.partners.retain(|y| *y != g);
                }
            }
        }
    }

    /// What `group` asks for to enter the government of `country`; `None` for nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn price(
        &self,
        setup: &BillsSetup,
        p: &Politics,
        world: &GameWorld,
        state: &HouseState,
        kin: &[i32],
        (country, group): (usize, usize),
        date: Date,
    ) -> Option<Concession> {
        (self
            .offers(setup, p, world, state, kin, (country, group, None), date)
            .into_iter())
        .find(|o| *o != Concession::Seat)
    }
}

/// `group` enters the government of `country`.
fn join(state: &mut HouseState, country: usize, group: u16) {
    let house = (state.houses.iter_mut()).find(|x| usize::from(x.country) == country);
    if let Some(x) = house {
        // The seats of the source were those of the government without it.
        x.seats = None;
        if x.left.contains(&group) {
            x.left.retain(|g| *g != group);
        } else if !x.partners.contains(&group) {
            x.partners.push(group);
        }
    }
}

/// The tax rate of a class, raw.
fn rate(m: &Market, class: usize) -> u32 {
    m.budget.tax_rates[class].raw().clamp(0, u32::MAX.into()) as u32
}

/// Whether the player sets the rate of a class and could set a higher one.
fn may_rise(m: &Market, class: usize) -> bool {
    let cap: Fixed = m.laws.effects[0].tax_caps[class].min(public::MAX_TAX);
    !m.budget.tax_auto && m.budget.tax_rates[class] < cap
}
