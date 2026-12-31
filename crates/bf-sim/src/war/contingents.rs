//! The player's land army in contingents (switch `contingents`, off; it needs `fronts`; the
//! owner's DF1 to DF12 of 2026-12-27). Design in `docs/war.pt-BR.md`, "Contingentes e teatros".
//!
//! A contingent takes the place of the division of [`super::fronts`]: it holds men of any type
//! and origin, the troops recruited in the colonies too, stands in a theatre
//! ([`super::theatres`]) in peace and in war, and the player joins, splits, regroups, names and
//! disbands it. The formations keep the men, the equipment and the training, as before: the parts
//! of the contingents always sum to them, by type and origin. The AI has none, and a world
//! without a player keeps its state empty.
//!
//! - Where the men stand at first is an estimate: the data only says metropole or colonies, and
//!   the men are spread by population, as [`super::system::place_soldiers`] spreads them.
//! - Mixing men costs cohesion, which multiplies the training of that contingent alone and comes
//!   back over [`COHESION_WEEKS`]. Replacements cost none: the formation's training already falls
//!   when recruits join it.
//! - A contingent on a front, or on its way, is not joined, split or regrouped.

use std::collections::{BTreeMap, BTreeSet};

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::calc::ArmyFire;
use super::catalogue::{Domain, Military, Mobility};
use super::fronts::{CountryFronts, FrontForce, FrontRules, Kind, Place, rail_weeks};
use super::moves::{March, MoveSetup, Net};
use super::opening::Roads;
use super::state::{CountryWar, Formation};
use super::theatres::Theatres;
use crate::demography::communities::apportion;
use crate::game::GameWorld;

/// The sizes a new contingent may have, in elements (thousands of men). DESIGN VALUE (DF3).
pub const SIZES: [u32; 4] = [5, 15, 30, 60];
/// The size a country starts with.
pub const SIZE: u32 = 15;
/// The most contingents a country makes; past it, new men join those it has.
pub const MOST: usize = 600;
/// The most equal parts of one order.
pub const MOST_PARTS: u8 = 60;
/// What a man who changes contingent counts for, per mille of one who stays: the training of a
/// reservist called up (`reserve.training`), by analogy. DESIGN VALUE (DF9).
pub const NEWCOMER: i64 = 700;
/// The same for a whole contingent that joins another: half the cost, its units stay together.
pub const JOINED: i64 = 850;
/// Weeks a newcomer takes to count in full. DESIGN VALUE.
pub const COHESION_WEEKS: i64 = 8;
/// The longest name, in characters.
pub const NAME_CHARS: usize = 40;

/// Men the formations count together: a type raised one way, in the metropole or the colonies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Stock {
    /// Recruited in the colonies. Where the men stand is the contingent's theatre.
    pub colonial: bool,
    pub kind: Kind,
}

impl Stock {
    pub fn of(f: &Formation) -> Self {
        Self {
            colonial: f.colonial,
            kind: Kind::of(f),
        }
    }
}

/// What a contingent does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stand {
    /// Stationed in its theatre; a front opened there takes it.
    Theatre,
    /// On the front of this number, or on its way there.
    Front(u32),
    /// In the reserve of the war: part of it goes each week where ground is lost (FR4).
    Reserve,
    /// Sent nowhere: it does not fight and does not reinforce.
    Idle,
}

impl From<Place> for Stand {
    fn from(p: Place) -> Self {
        match p {
            Place::Front(f) => Self::Front(f),
            Place::Reserve => Self::Reserve,
            Place::Idle => Self::Idle,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contingent {
    /// Never used twice in a campaign.
    pub id: u32,
    pub name: Option<String>,
    /// Elements of each stock, sorted by stock, none of them zero.
    pub parts: Vec<(Stock, Fixed)>,
    /// The elements replacements fill it up to.
    pub full: Fixed,
    /// The theatre it stands in; on the way to a front, the one it left.
    pub theatre: u8,
    pub stand: Stand,
    /// Weeks left on the way; `u16::MAX` until the weekly step works them out.
    pub transit: u16,
    /// Where it left from, while its weeks are not worked out.
    pub from: Option<Stand>,
    /// 1 whole; multiplies the training of its men.
    pub cohesion: Fixed,
    /// Its journey (`Switches::contingent_moves`); `None` at rest, and always with it off.
    pub march: Option<March>,
    /// Held out of the goals of the theatres (`Switches::theatre_goals`).
    pub pinned: bool,
}

impl Contingent {
    pub fn elements(&self) -> Fixed {
        self.parts.iter().map(|p| p.1).sum()
    }

    /// Whether most of its men were recruited in the colonies.
    pub fn colonial(&self) -> bool {
        let colonial: Fixed = self
            .parts
            .iter()
            .filter(|p| p.0.colonial)
            .map(|p| p.1)
            .sum();
        colonial * 2 > self.elements()
    }

    fn add(&mut self, stock: Stock, n: Fixed) {
        if !n.is_positive() {
            return;
        }
        match self.parts.binary_search_by_key(&stock, |p| p.0) {
            Ok(i) => self.parts[i].1 += n,
            Err(i) => self.parts.insert(i, (stock, n)),
        }
    }

    /// Takes `n` elements out, from every stock in proportion.
    fn take(&mut self, n: Fixed) -> Vec<(Stock, Fixed)> {
        let all = self.elements();
        let n = n.min(all);
        // Shares of `n` never pass the part they come from but by the last thousandth of a
        // rounding, which the next part gives.
        let shares = apportion(
            n.raw(),
            &self
                .parts
                .iter()
                .map(|p| i128::from(p.1.raw()))
                .collect::<Vec<_>>(),
        );
        let mut out = Vec::new();
        for (p, s) in self.parts.iter_mut().zip(shares) {
            let s = Fixed::from_raw(s).min(p.1);
            p.1 -= s;
            if s.is_positive() {
                out.push((p.0, s));
            }
        }
        self.parts.retain(|p| p.1.is_positive());
        out
    }
}

/// Why an order over contingents does nothing: what a screen says on the button it turns off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// None chosen, too few for the order, or one that no longer exists.
    Missing,
    /// One of them is on a front (or going to one): it leaves for the reserve first.
    OnFront,
    /// One of them is on its way.
    Moving,
    /// They stand in different theatres, or not all in the reserve.
    Apart,
    /// The parts would have under a thousand men each.
    TooSmall,
    /// Too many parts, or the country would pass [`MOST`].
    TooMany,
}

/// One country's contingents.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryContingents {
    pub country: u16,
    /// Elements of a new contingent (one of [`SIZES`]).
    pub size: u32,
    pub next_id: u32,
    /// By number.
    pub list: Vec<Contingent>,
    /// Where the men stand is still the estimate by population: the player sent none of them.
    pub estimated: bool,
    /// Men wanted in a theatre, by theatre (`Switches::theatre_goals`; [`super::goals`]).
    pub goals: Vec<(u8, u32)>,
}

/// Every country's contingents (only the player's); empty with the switch off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContingentsState {
    pub countries: Vec<CountryContingents>,
}

impl ContingentsState {
    pub fn is_empty(&self) -> bool {
        self.countries.is_empty()
    }

    pub fn of(&self, country: u16) -> Option<&CountryContingents> {
        self.countries.iter().find(|c| c.country == country)
    }

    pub fn of_mut(&mut self, country: u16) -> Option<&mut CountryContingents> {
        self.countries.iter_mut().find(|c| c.country == country)
    }
}

impl CountryContingents {
    /// A country with none yet.
    pub fn new(country: u16) -> Self {
        Self {
            country,
            size: SIZE,
            next_id: 0,
            list: Vec::new(),
            estimated: true,
            goals: Vec::new(),
        }
    }

    pub fn get(&self, id: u32) -> Option<&Contingent> {
        self.list.iter().find(|c| c.id == id)
    }

    pub(super) fn size(&self) -> Fixed {
        Fixed::from_int(i64::from(self.size.max(1)))
    }

    /// The elements of each stock its contingents hold.
    pub fn held(&self) -> BTreeMap<Stock, Fixed> {
        let mut out = BTreeMap::new();
        for (s, n) in self.list.iter().flat_map(|c| &c.parts) {
            *out.entry(*s).or_default() += *n;
        }
        out
    }

    /// A new contingent, whole and empty.
    fn raise(&mut self, full: Fixed, theatre: u8, stand: Stand) -> &mut Contingent {
        let id = self.next_id;
        self.next_id += 1;
        self.list.push(Contingent {
            id,
            name: None,
            parts: Vec::new(),
            full,
            theatre,
            stand,
            transit: 0,
            from: None,
            cohesion: Fixed::ONE,
            march: None,
            pinned: false,
        });
        self.list.last_mut().expect("just pushed")
    }

    /// New men at a theatre: contingents of the country's size, one after the other. A last one
    /// under a tenth of the size joins the smallest of its origin, and so does everyone past
    /// [`MOST`].
    fn cut(&mut self, men: &[(Stock, Fixed)], theatre: u8, stand: Stand) {
        let size = self.size();
        let mut left: Fixed = men.iter().map(|m| m.1).sum();
        let mut open: Option<usize> = None;
        for &(stock, mut n) in men {
            while n.is_positive() {
                let i = match open.filter(|&i| self.list[i].elements() < self.list[i].full) {
                    Some(i) => i,
                    None => {
                        let small = left < size / 10 || self.list.len() >= MOST;
                        match small
                            .then(|| self.smallest(stock.colonial, theatre))
                            .flatten()
                        {
                            Some(i) => {
                                self.list[i].add(stock, n);
                                left -= n;
                                break;
                            }
                            None => {
                                self.raise(size, theatre, stand);
                                self.list.len() - 1
                            }
                        }
                    }
                };
                let c = &mut self.list[i];
                let add = n.min(c.full - c.elements());
                c.add(stock, add);
                n -= add;
                left -= add;
                open = Some(i);
            }
        }
    }

    /// The smallest contingent new men of an origin join, one of that theatre before the others.
    fn smallest(&self, colonial: bool, theatre: u8) -> Option<usize> {
        self.list
            .iter()
            .enumerate()
            .filter(|(_, c)| c.colonial() == colonial)
            .min_by_key(|(_, c)| (c.theatre != theatre, c.elements(), c.id))
            .map(|(i, _)| i)
    }

    /// Keeps the parts equal to the formations' (`want`), stock by stock. What a stock lost comes
    /// off its contingents in proportion. What one gained fills them up to their size, those
    /// that have the stock first (so a type converted or modernized stays where it was); the rest
    /// makes new contingents of `stand`: the colonial ones where most of the colonial men are,
    /// the others in the capital's theatre, `home`.
    pub fn sync(&mut self, want: &BTreeMap<Stock, Fixed>, home: u8, stand: Stand) {
        let held = self.held();
        for (stock, &have) in &held {
            let want = want.get(stock).copied().unwrap_or(Fixed::ZERO);
            if want < have {
                self.lose(*stock, have - want, have);
            }
        }
        let mut new: [Vec<(Stock, Fixed)>; 2] = Default::default();
        for (stock, &want) in want {
            let mut left = want - held.get(stock).copied().unwrap_or(Fixed::ZERO);
            for with_stock in [true, false] {
                for c in &mut self.list {
                    let has = c.parts.binary_search_by_key(stock, |p| p.0).is_ok();
                    if has != with_stock || c.colonial() != stock.colonial {
                        continue;
                    }
                    let add = left.min(c.full - c.elements()).max(Fixed::ZERO);
                    c.add(*stock, add);
                    left -= add;
                }
            }
            if left.is_positive() {
                new[usize::from(stock.colonial)].push((*stock, left));
            }
        }
        let [metro, colonial] = new;
        self.cut(&metro, home, stand);
        let overseas = self.colonial_theatre().unwrap_or(home);
        self.cut(&colonial, overseas, stand);
        self.sweep();
    }

    /// Takes `lost` of the `have` elements of a stock, from each contingent in proportion.
    fn lose(&mut self, stock: Stock, lost: Fixed, have: Fixed) {
        let mut left = 0i128;
        for c in &mut self.list {
            for p in c.parts.iter_mut().filter(|p| p.0 == stock) {
                left += i128::from(p.1.raw()) * i128::from(lost.raw());
                let cut = left / i128::from(have.raw());
                left -= cut * i128::from(have.raw());
                p.1 -= Fixed::from_raw(cut as i64);
            }
            c.parts.retain(|p| p.1.is_positive());
        }
    }

    /// The theatre most of the colonial men stand in.
    fn colonial_theatre(&self) -> Option<u8> {
        let mut by: BTreeMap<u8, Fixed> = BTreeMap::new();
        for c in &self.list {
            for (_, n) in c.parts.iter().filter(|p| p.0.colonial) {
                *by.entry(c.theatre).or_default() += *n;
            }
        }
        by.into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
            .map(|(t, _)| t)
    }

    /// Emptied contingents go; one left with under a hundred men joins another beside it.
    fn sweep(&mut self) {
        self.list.retain(|c| !c.parts.is_empty());
        let dust = |c: &Contingent| c.elements() < Fixed::from_ratio(1, 10);
        while let Some((i, j)) = self.list.iter().enumerate().find_map(|(i, c)| {
            let beside = |o: &Contingent| {
                o.id != c.id
                    && (o.theatre, o.stand, o.transit) == (c.theatre, c.stand, c.transit)
                    && o.march == c.march
            };
            let j = self.list.iter().position(beside).filter(|_| dust(c))?;
            Some((i, j))
        }) {
            let parts = std::mem::take(&mut self.list[i].parts);
            for (s, n) in parts {
                self.list[j].add(s, n);
            }
            self.list.remove(i);
        }
    }

    /// The contingents `ids` names, if an order that mixes or cuts them may be given now.
    fn chosen(&self, ids: &[u32]) -> Result<Vec<usize>, Refusal> {
        let ids: BTreeSet<u32> = ids.iter().copied().collect();
        let at: Vec<usize> = (0..self.list.len())
            .filter(|&i| ids.contains(&self.list[i].id))
            .collect();
        if at.is_empty() || at.len() < ids.len() {
            return Err(Refusal::Missing);
        }
        let any = |f: fn(&Contingent) -> bool| at.iter().any(|&i| f(&self.list[i]));
        if any(|c| matches!(c.stand, Stand::Front(_))) {
            return Err(Refusal::OnFront);
        }
        if any(|c| c.transit > 0) {
            return Err(Refusal::Moving);
        }
        Ok(at)
    }

    /// [`Self::chosen`], all of them in one place.
    fn together(&self, ids: &[u32]) -> Result<Vec<usize>, Refusal> {
        let at = self.chosen(ids)?;
        let place = |i: usize| (self.list[i].theatre, self.list[i].stand);
        if at.iter().any(|&i| place(i) != place(at[0])) {
            return Err(Refusal::Apart);
        }
        Ok(at)
    }

    /// Whether `into` may take the others of `ids`; the cohesion it would have.
    pub fn check_merge(&self, ids: &[u32], into: u32) -> Result<Fixed, Refusal> {
        let mut ids = ids.to_vec();
        ids.push(into);
        let at = self.together(&ids)?;
        if at.len() < 2 {
            return Err(Refusal::Missing);
        }
        let chunks: Vec<(Fixed, Fixed)> = at
            .iter()
            .map(|&i| {
                let c = &self.list[i];
                let stays = c.id == into;
                let worth = if stays { 1000 } else { JOINED };
                (c.elements(), c.cohesion.mul_ratio(worth, 1000))
            })
            .collect();
        Ok(mean(&chunks))
    }

    /// Joins the contingents `ids` into `into`, which keeps its number and name.
    pub fn merge(&mut self, ids: &[u32], into: u32) -> Result<(), Refusal> {
        let cohesion = self.check_merge(ids, into)?;
        let (joining, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.list)
            .into_iter()
            .partition(|c| c.id != into && ids.contains(&c.id));
        let c = rest
            .iter_mut()
            .find(|c| c.id == into)
            .expect("checked above");
        c.cohesion = cohesion;
        for j in joining {
            c.full += j.full;
            for (s, n) in j.parts {
                c.add(s, n);
            }
        }
        self.list = rest;
        Ok(())
    }

    /// Whether each of `ids` may be cut into `parts`.
    pub fn check_split(&self, ids: &[u32], parts: u8) -> Result<(), Refusal> {
        let at = self.chosen(ids)?;
        if parts < 2 {
            return Err(Refusal::Missing);
        }
        if parts > MOST_PARTS || self.list.len() + at.len() * usize::from(parts - 1) > MOST {
            return Err(Refusal::TooMany);
        }
        let least = Fixed::from_int(i64::from(parts));
        if at.iter().any(|&i| self.list[i].elements() < least) {
            return Err(Refusal::TooSmall);
        }
        Ok(())
    }

    /// Cuts each of `ids` into `parts` equal ones, of the same mix, place and cohesion. The first
    /// keeps the number and the name.
    pub fn split(&mut self, ids: &[u32], parts: u8) -> Result<(), Refusal> {
        self.check_split(ids, parts)?;
        for i in self.chosen(ids)? {
            let all = self.list[i].elements().raw();
            let full = self.list[i].full / i64::from(parts);
            self.list[i].full = full;
            for _ in 1..parts {
                let (theatre, stand, cohesion, pinned) = {
                    let c = &self.list[i];
                    (c.theatre, c.stand, c.cohesion, c.pinned)
                };
                let taken = self.list[i].take(Fixed::from_raw(all / i64::from(parts)));
                let new = self.raise(full, theatre, stand);
                new.parts = taken;
                new.cohesion = cohesion;
                new.pinned = pinned;
            }
        }
        Ok(())
    }

    /// Cuts `n` elements off contingent `id` into a new one beside it, of the same mix and
    /// cohesion; its number. `None` with too many contingents, or too few men.
    pub(super) fn detach(&mut self, id: u32, n: Fixed) -> Option<u32> {
        let i = self.list.iter().position(|c| c.id == id)?;
        let all = self.list[i].elements();
        if self.list.len() >= MOST || !n.is_positive() || n >= all {
            return None;
        }
        let full = self.list[i].full.mul_div(n, all);
        self.list[i].full -= full;
        let parts = self.list[i].take(n);
        let c = &self.list[i];
        let (theatre, stand, cohesion) = (c.theatre, c.stand, c.cohesion);
        let new = self.raise(full, theatre, stand);
        new.parts = parts;
        new.cohesion = cohesion;
        Some(new.id)
    }

    /// Whether `ids` may be put together and cut again into `parts`; the cohesion of each part.
    pub fn check_regroup(&self, ids: &[u32], parts: u8) -> Result<Vec<Fixed>, Refusal> {
        let mut after = self.clone();
        let made = after.regroup(ids, parts)?;
        Ok(made
            .iter()
            .filter_map(|id| after.get(*id))
            .map(|c| c.cohesion)
            .collect())
    }

    /// Puts the men of `ids` together and cuts them into `parts` equal contingents: each one's
    /// largest block stays, and only the men who change contingent cost cohesion. Returns the
    /// numbers, in order.
    pub fn regroup(&mut self, ids: &[u32], parts: u8) -> Result<Vec<u32>, Refusal> {
        let at = self.together(ids)?;
        if parts < 1 || at.len() < 2 {
            return Err(Refusal::Missing);
        }
        if parts > MOST_PARTS || self.list.len() - at.len() + usize::from(parts) > MOST {
            return Err(Refusal::TooMany);
        }
        let all: Fixed = at.iter().map(|&i| self.list[i].elements()).sum();
        if all < Fixed::from_int(i64::from(parts)) {
            return Err(Refusal::TooSmall);
        }
        let full: Fixed = at.iter().map(|&i| self.list[i].full).sum();
        let (theatre, stand) = (self.list[at[0]].theatre, self.list[at[0]].stand);
        let chosen: BTreeSet<u32> = at.iter().map(|&i| self.list[i].id).collect();
        let pinned = at.iter().all(|&i| self.list[i].pinned);
        let (mut sources, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.list)
            .into_iter()
            .partition(|c| chosen.contains(&c.id));
        self.list = rest;
        let equal = apportion(all.raw(), &vec![1; usize::from(parts)]);
        let mut used: BTreeSet<u32> = BTreeSet::new();
        let mut made = Vec::new();
        for want in equal {
            let mut want = Fixed::from_raw(want);
            // (elements, cohesion, the source's number and name)
            let mut chunks: Vec<(Fixed, Fixed, u32)> = Vec::new();
            let mut mix: Vec<(Stock, Fixed)> = Vec::new();
            for s in &mut sources {
                let n = s.elements().min(want);
                if n.is_positive() {
                    mix.extend(s.take(n));
                    chunks.push((n, s.cohesion, s.id));
                    want -= n;
                }
            }
            let most = (0..chunks.len())
                .max_by_key(|&i| (chunks[i].0, std::cmp::Reverse(i)))
                .unwrap_or(0);
            let cohesion = mean(
                &chunks
                    .iter()
                    .enumerate()
                    .map(|(i, &(n, c, _))| {
                        (
                            n,
                            c.mul_ratio(if i == most { 1000 } else { NEWCOMER }, 1000),
                        )
                    })
                    .collect::<Vec<_>>(),
            );
            let keeps = chunks.get(most).map(|c| c.2).filter(|id| used.insert(*id));
            let next = self.next_id;
            let c = self.raise(full / i64::from(parts), theatre, stand);
            for (s, n) in mix {
                c.add(s, n);
            }
            c.cohesion = cohesion;
            c.pinned = pinned;
            if let Some(id) = keeps {
                c.id = id;
                c.name = sources
                    .iter_mut()
                    .find(|s| s.id == id)
                    .and_then(|s| s.name.take());
                self.next_id = next;
            }
            made.push(self.list.last().expect("just raised").id);
        }
        self.list.sort_by_key(|c| c.id);
        Ok(made)
    }

    /// Gives contingent `id` a name; none, or a blank one, takes it off.
    pub fn name(&mut self, id: u32, name: Option<&str>) {
        if let Some(c) = self.list.iter_mut().find(|c| c.id == id) {
            c.name = name
                .map(|n| n.trim().chars().take(NAME_CHARS).collect::<String>())
                .filter(|n| !n.is_empty());
        }
    }

    /// The size of the contingents made from now on; one outside [`SIZES`] does nothing.
    pub fn set_size(&mut self, elements: u32) {
        if SIZES.contains(&elements) {
            self.size = elements;
        }
    }

    /// The player sends contingents to a front, the reserve or nowhere, as
    /// [`CountryFronts::order`]: `weeks` has the weeks on the way worked out at the click, or the
    /// weekly step works them out.
    pub fn order(&mut self, ids: &[u32], to: Place, weeks: &[(u32, u16)]) {
        let to = Stand::from(to);
        for c in &mut self.list {
            let left = c.march.is_some_and(|m| m.under_way);
            if !ids.contains(&c.id) || c.stand == to || left {
                continue;
            }
            self.estimated = false;
            // Not left yet and sent back to where it stands: its order is taken back, as in
            // [`Self::send`], and it never leaves the line.
            if c.from == Some(to) {
                c.stay();
                continue;
            }
            c.march = None;
            if to == Stand::Idle {
                c.transit = 0;
                c.from = None;
            } else if let Some(&(_, w)) = weeks.iter().find(|w| w.0 == c.id) {
                c.transit = w;
                c.from = None;
            } else {
                c.from = Some(c.from.unwrap_or(c.stand));
                c.transit = u16::MAX;
            }
            c.stand = to;
        }
    }

    /// Those of a front the player deleted are sent nowhere.
    pub fn front_deleted(&mut self, front: u32) {
        for c in &mut self.list {
            if c.stand == Stand::Front(front) {
                c.stand = Stand::Idle;
                // On a journey, it goes on to the theatre.
                if c.march.is_none() {
                    c.transit = 0;
                    c.from = None;
                }
            }
        }
    }

    /// Those of a front whose line is gone go to the reserve; an expedition's stay in the theatre
    /// of its war, where they serve ([`super::expedition::serves`]).
    pub fn front_closed(&mut self, front: u32, expedition: bool) {
        for c in &mut self.list {
            if c.stand == Stand::Front(front) {
                c.stand = if expedition {
                    Stand::Theatre
                } else {
                    Stand::Reserve
                };
                // On a journey, it goes on to the theatre.
                if c.march.is_none() {
                    c.transit = 0;
                    c.from = None;
                }
            }
        }
    }

    /// Those ready on each front.
    /// Those ready on each front, for its battles.
    pub fn in_line(&self) -> BTreeMap<u32, Vec<super::battles::Unit>> {
        let unit = |c: &&Contingent| super::battles::Unit {
            id: c.id,
            size: c.elements().raw(),
            strength: (c.elements() * c.cohesion).raw(),
        };
        (self.on_line().into_iter())
            .map(|(f, list)| (f, list.iter().map(unit).collect()))
            .collect()
    }

    fn on_line(&self) -> BTreeMap<u32, Vec<&Contingent>> {
        let mut out: BTreeMap<u32, Vec<&Contingent>> = BTreeMap::new();
        for c in &self.list {
            if let Stand::Front(f) = c.stand
                && c.transit == 0
            {
                out.entry(f).or_default().push(c);
            }
        }
        out
    }
}

/// The mean of the second, weighed by the first.
fn mean(chunks: &[(Fixed, Fixed)]) -> Fixed {
    let all: Fixed = chunks.iter().map(|c| c.0).sum();
    if !all.is_positive() {
        return Fixed::ONE;
    }
    (chunks.iter().map(|c| c.0 * c.1).sum::<Fixed>() / all).clamp(Fixed::ZERO, Fixed::ONE)
}

impl HashState for ContingentsState {
    fn hash_state(&self, h: &mut StateHasher) {
        let stand = |s: Stand, h: &mut StateHasher| match s {
            Stand::Theatre => h.write_u8(0),
            Stand::Front(f) => {
                h.write_u8(1);
                h.write_u32(f);
            }
            Stand::Reserve => h.write_u8(2),
            Stand::Idle => h.write_u8(3),
        };
        h.write_len(self.countries.len());
        for c in &self.countries {
            h.write_u16(c.country);
            h.write_u32(c.size);
            h.write_u32(c.next_id);
            c.estimated.hash_state(h);
            if !c.goals.is_empty() {
                h.write_len(c.goals.len());
                for (t, men) in &c.goals {
                    h.write_u8(*t);
                    h.write_u32(*men);
                }
            }
            h.write_len(c.list.len());
            for x in &c.list {
                h.write_u32(x.id);
                h.write_str(x.name.as_deref().unwrap_or_default());
                h.write_len(x.parts.len());
                for (s, n) in &x.parts {
                    s.colonial.hash_state(h);
                    h.write_u16(s.kind.unit);
                    h.write_u8(s.kind.generation);
                    s.kind.called_up.hash_state(h);
                    s.kind.raised.hash_state(h);
                    n.hash_state(h);
                }
                x.full.hash_state(h);
                h.write_u8(x.theatre);
                stand(x.stand, h);
                h.write_u16(x.transit);
                match x.from {
                    Some(s) => stand(s, h),
                    None => h.write_u8(4),
                }
                x.cohesion.hash_state(h);
                if let Some(m) = &x.march {
                    m.hash_state(h);
                }
                if x.pinned {
                    h.write_u8(1);
                }
            }
        }
    }
}

/// The land formations of a country, by stock.
pub fn stocks(mil: &Military, cw: &CountryWar) -> BTreeMap<Stock, Fixed> {
    let mut out: BTreeMap<Stock, Fixed> = BTreeMap::new();
    for f in &cw.formations {
        if mil.types[f.unit as usize].domain == Domain::Land && f.elements.is_positive() {
            *out.entry(Stock::of(f)).or_default() += f.elements;
        }
    }
    out
}

/// What the layer reads of the rules and the map.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub theatres: &'a Theatres,
    pub rules: &'a FrontRules,
    /// The centre of each map state, km east and north.
    pub centre_km: &'a BTreeMap<u16, (i64, i64)>,
    /// The state of the country's capital.
    pub capital: Option<u16>,
    /// The journeys (`Switches::contingent_moves`); `None` counts the weeks as the divisions'.
    pub moves: Option<&'a MoveSetup>,
}

impl Ground<'_> {
    /// The capital's theatre; without a capital, the one with the most people.
    fn home(&self, bases: &BTreeMap<u8, u16>) -> u8 {
        self.capital
            .and_then(|s| self.theatres.of(s))
            .or_else(|| bases.keys().next().copied())
            .unwrap_or(0)
    }

    /// The state of `country` a journey from or to each theatre is counted at: the capital, or
    /// its most populous state there.
    pub fn bases(&self, world: &GameWorld, country: u16) -> BTreeMap<u8, u16> {
        let mut best: BTreeMap<u8, (bool, i64, u16)> = BTreeMap::new();
        for r in world.econ.regions.iter().filter(|r| r.market == country) {
            if let Some(t) = self.theatres.of(r.state) {
                let x = (Some(r.state) == self.capital, r.population(), r.state);
                let b = best.entry(t).or_insert(x);
                if (x.0, x.1) > (b.0, b.1) {
                    *b = x;
                }
            }
        }
        best.into_iter().map(|(t, (_, _, s))| (t, s)).collect()
    }

    /// Weeks by rail for `c` to go from `from` to `to`, by the distance between the two, as a
    /// division's ([`super::fronts::transit_weeks`]).
    pub fn weeks(
        &self,
        cf: &CountryFronts,
        bases: &BTreeMap<u8, u16>,
        c: &Contingent,
        from: Stand,
        to: Stand,
    ) -> u16 {
        let at = |s: Stand| -> Vec<u16> {
            match s {
                Stand::Front(id) => cf.front(id).map(|f| f.states.clone()).unwrap_or_default(),
                _ => bases.get(&c.theatre).copied().into_iter().collect(),
            }
        };
        rail_weeks(self.rules, self.centre_km, &at(from), &at(to))
    }
}

/// The end of each week of the forces: the player's layer is made if it is missing, follows the
/// formations and mends. A country the player left loses its layer; the men are in the
/// formations.
pub fn tend(mil: &Military, g: &Ground, world: &mut GameWorld, player: Option<u16>, date: &str) {
    let mut state = std::mem::take(&mut world.contingents);
    state.countries.retain(|c| Some(c.country) == player);
    if let Some(p) = player
        && let Some(cw) = world.war.countries.get(p as usize)
    {
        let bases = g.bases(world, p);
        let home = g.home(&bases);
        let want = stocks(mil, cw);
        let at_war = world.war.fronts.of(p).is_some_and(|cf| cf.started);
        let mut cc = match state.countries.pop() {
            Some(cc) => cc,
            None => found(g, world, p, &want, home),
        };
        if let Some(cf) = world.war.fronts.of_mut(p) {
            cf.divisions.clear();
        } else {
            // Out of the war, back to the theatre each one stands in.
            for c in &mut cc.list {
                c.stand = Stand::Theatre;
                if c.march.is_none() || g.moves.is_none() {
                    c.transit = 0;
                    c.from = None;
                }
            }
        }
        let new = if at_war {
            Stand::Reserve
        } else {
            Stand::Theatre
        };
        cc.sync(&want, home, new);
        if let Some(moves) = g.moves {
            let net = Net::of(moves, g.theatres, world, p, g.capital, date);
            net.week(world.war.fronts.of(p), &mut cc, home);
            if moves.expedition {
                // The expeditions' orders go with the player's goals, which stay as given.
                let goals = super::expedition::goals(g.theatres, g.capital, mil, world, &cc);
                let own = std::mem::replace(&mut cc.goals, goals);
                super::goals::serve(&net, &mut cc, home);
                cc.goals = own;
            } else if moves.goals {
                super::goals::serve(&net, &mut cc, home);
            }
        } else {
            // The switch went off in a campaign: the journeys under way end where they were
            // going, and an order nobody will carry out is taken back.
            for c in &mut cc.list {
                match c.march {
                    Some(m) if m.asked => c.stay(),
                    Some(m) => c.arrive(m.to),
                    None => {}
                }
            }
        }
        for c in &mut cc.list {
            let step = Fixed::from_ratio(1000 - NEWCOMER, 1000 * COHESION_WEEKS);
            c.cohesion = (c.cohesion + step).min(Fixed::ONE);
        }
        state.countries.push(cc);
    }
    world.contingents = state;
}

/// The first contingents of a country: the divisions it already had on its fronts, each as it
/// stands, and everyone else spread over its theatres by population, the colonial troops over
/// its colonies.
fn found(
    g: &Ground,
    world: &GameWorld,
    country: u16,
    want: &BTreeMap<Stock, Fixed>,
    home: u8,
) -> CountryContingents {
    let mut cc = CountryContingents::new(country);
    if let Some(cf) = world.war.fronts.of(country) {
        for d in &cf.divisions {
            let theatre = match d.place {
                Place::Front(id) => front_theatre(g.theatres, cf, id).unwrap_or(home),
                _ => home,
            };
            let size = cc.size();
            let c = cc.raise(size, theatre, d.place.into());
            c.parts = vec![(
                Stock {
                    colonial: false,
                    kind: d.kind,
                },
                d.elements,
            )];
            c.transit = d.transit;
            c.from = d.from.map(Stand::from);
        }
        cc.next_id = cc.next_id.max(cf.next_id);
    }
    let held = cc.held();
    for colonial in [false, true] {
        let left: Vec<(Stock, Fixed)> = want
            .iter()
            .filter(|(s, _)| s.colonial == colonial)
            .map(|(s, n)| (*s, *n - held.get(s).copied().unwrap_or(Fixed::ZERO)))
            .filter(|(_, n)| n.is_positive())
            .collect();
        let all: Fixed = left.iter().map(|x| x.1).sum();
        if !all.is_positive() {
            continue;
        }
        let people = |colony: Option<bool>| {
            let mut by: BTreeMap<u8, i128> = BTreeMap::new();
            for r in &world.econ.regions {
                if r.market == country
                    && colony.is_none_or(|c| c == r.colony)
                    && let Some(t) = g.theatres.of(r.state)
                {
                    *by.entry(t).or_default() += i128::from(r.population().max(0));
                }
            }
            by
        };
        let mut by = people(Some(colonial));
        if by.is_empty() {
            by = people(None);
        }
        // A theatre that would hold a handful of men holds none.
        let total: i128 = by.values().sum();
        let least = i128::from((cc.size() / 10).raw());
        by.retain(|_, w| *w * i128::from(all.raw()) >= least * total.max(1));
        if by.is_empty() {
            by.insert(home, 1);
        }
        let weights: Vec<i128> = by.values().copied().collect();
        let mut shares: Vec<Vec<(Stock, Fixed)>> = vec![Vec::new(); by.len()];
        for (stock, n) in left {
            for (share, m) in shares.iter_mut().zip(apportion(n.raw(), &weights)) {
                share.push((stock, Fixed::from_raw(m)));
            }
        }
        for (&t, share) in by.keys().zip(&shares) {
            cc.cut(share, t, Stand::Theatre);
        }
    }
    cc
}

/// The theatre of front `id`: its first state's.
fn front_theatre(theatres: &Theatres, cf: &CountryFronts, id: u32) -> Option<u8> {
    cf.front(id)?.states.iter().find_map(|s| theatres.of(*s))
}

impl CountryContingents {
    /// Who a front that opens calls, of those at the places `mine`, and when each arrives
    /// (`war::opening`): the army of peace by the road from where it is raised, those of the
    /// reserve from their base. The guard of the border is a contingent of its own, detached from
    /// the one it was part of. (contingent, where it stood, front, weeks).
    fn call(
        &mut self,
        g: &Ground,
        bases: &BTreeMap<u8, u16>,
        cf: &CountryFronts,
        roads: &Roads,
        (front, theatre): (u32, u8),
        mine: &[usize],
    ) -> Vec<(u32, Stand, u32, u16)> {
        let Some(enemy) = cf.front(front).map(|f| f.enemy) else {
            return Vec::new();
        };
        let (reserve, peace): (Vec<usize>, Vec<usize>) = mine
            .iter()
            .partition(|&&i| self.list[i].stand == Stand::Reserve);
        let mut out: Vec<(u32, Stand, u32, u16)> = (reserve.into_iter())
            .map(|i| {
                let c = &self.list[i];
                let w = g.weeks(cf, bases, c, Stand::Reserve, Stand::Front(front));
                (c.id, Stand::Reserve, front, w)
            })
            .collect();
        let gone = roads.at_war(self.country, enemy).unwrap_or(0);
        let curve = roads.theatre(g.theatres, self.country, enemy, theatre, gone);
        let mut ids: Vec<u32> = peace.into_iter().map(|i| self.list[i].id).collect();
        ids.sort_unstable();
        let (weeks, cut) = super::opening::plan(self, &ids, &curve);
        if let Some((id, n)) = cut
            && self.list.len() < MOST
            && let Some(i) = self.list.iter().position(|c| c.id == id)
        {
            let (cohesion, pinned) = (self.list[i].cohesion, self.list[i].pinned);
            let parts = self.list[i].take(n);
            self.list[i].full = (self.list[i].full - n).max(self.list[i].elements());
            let guard = self.raise(n, theatre, Stand::Theatre);
            guard.parts = parts;
            guard.cohesion = cohesion;
            guard.pinned = pinned;
            out.push((guard.id, Stand::Theatre, front, 0));
        }
        out.extend(
            weeks
                .into_iter()
                .map(|(id, w)| (id, Stand::Theatre, front, w)),
        );
        out
    }
}

/// The week of a war, once the fronts followed the line: `before` had the fronts of last week
/// and `lost` those that lost ground. A front just opened takes the contingents standing in its
/// theatre and the reserve there (at the start of the war, shared among the fronts by their
/// states), at once or, with `roads`, each when it arrives. Then a week of the journeys, and the reserve's part to the front that lost most.
pub fn week(
    g: &Ground,
    bases: &BTreeMap<u8, u16>,
    cc: &mut CountryContingents,
    cf: &mut CountryFronts,
    before: &BTreeSet<u32>,
    lost: &BTreeSet<u32>,
    roads: Option<&Roads>,
) {
    // Those a front that opens calls from far: where they stood and the weeks they take.
    let mut called: Vec<(u32, Stand, u32, u16)> = Vec::new();
    let mut opened: BTreeMap<u8, Vec<(u32, usize)>> = BTreeMap::new();
    for f in cf.fronts.iter().filter(|f| !before.contains(&f.id)) {
        if let Some(t) = front_theatre(g.theatres, cf, f.id) {
            let list = opened.entry(t).or_default();
            list.push((f.id, f.states.len().max(1)));
        }
    }
    for (t, fronts) in &opened {
        let here: Vec<usize> = (0..cc.list.len())
            .filter(|&i| {
                let c = &cc.list[i];
                c.theatre == *t
                    && c.transit == 0
                    && matches!(c.stand, Stand::Theatre | Stand::Reserve)
            })
            .collect();
        let weights: Vec<i128> = fronts.iter().map(|f| f.1 as i128).collect();
        let shares = apportion(here.len() as i64, &weights);
        let mut here = here.into_iter();
        for (&(id, _), n) in fronts.iter().zip(shares) {
            let mine: Vec<usize> = here.by_ref().take(n as usize).collect();
            match roads {
                None => {
                    for i in mine {
                        cc.list[i].stand = Stand::Front(id);
                    }
                }
                Some(roads) => called.extend(cc.call(g, bases, cf, roads, (id, *t), &mine)),
            }
        }
    }
    for c in &mut cc.list {
        if g.moves.is_none() && c.transit != u16::MAX && c.transit > 0 {
            c.transit -= 1;
        }
        if c.transit == 0
            && let Stand::Front(id) = c.stand
            && let Some(t) = front_theatre(g.theatres, cf, id)
        {
            c.theatre = t;
        }
    }
    let mut order = cc.next_order();
    for (id, from, front, weeks) in called {
        let Some(c) = cc.list.iter_mut().find(|c| c.id == id) else {
            continue;
        };
        c.stand = Stand::Front(front);
        c.transit = weeks;
        if weeks > 0 && g.moves.is_some() {
            c.from = Some(from);
            c.march = Some(March::by_rail(c.theatre, order, weeks));
            order += 1;
        }
    }
    cf.reinforced = None;
    if let Some(&target) = lost.iter().next() {
        let near = front_theatre(g.theatres, cf, target);
        let mut reserve: Vec<usize> = (0..cc.list.len())
            .filter(|&i| cc.list[i].stand == Stand::Reserve && cc.list[i].transit == 0)
            .collect();
        reserve.sort_by_key(|&i| (Some(cc.list[i].theatre) != near, cc.list[i].id));
        let n = (reserve.len() as u64 * u64::from(g.rules.reserve_step.min(1000))).div_ceil(1000);
        for &i in &reserve[..n as usize] {
            let c = &mut cc.list[i];
            c.transit = if g.moves.is_some() {
                c.from = Some(Stand::Reserve);
                u16::MAX
            } else {
                g.weeks(cf, bases, c, Stand::Reserve, Stand::Front(target))
            };
            c.stand = Stand::Front(target);
        }
        if n > 0 {
            cf.reinforced = Some(target);
        }
    }
    // Those just sent (by a command) get their weeks, from next week on; the journeys find their
    // own in [`tend`].
    if g.moves.is_some() {
        return;
    }
    for c in &mut cc.list {
        if c.transit == u16::MAX {
            let from = c.from.take().unwrap_or(Stand::Reserve);
            c.transit = g.weeks(cf, bases, c, from, c.stand);
        }
    }
}

/// The force of each front: its contingents' share of their formations' men and fire, and the
/// training of those men with the cohesion they have. A contingent's share is what its elements
/// add to the running total of the stock, so the fronts together never hold more than the stock.
pub fn forces(
    mil: &Military,
    cw: &CountryWar,
    cc: &CountryContingents,
) -> BTreeMap<u32, FrontForce> {
    // Fire, men, elements, and elements times training of each stock.
    let mut of: BTreeMap<Stock, (Fixed, i64, Fixed, Fixed)> = BTreeMap::new();
    // The part of that fire that needs cover (`ArmyFire`).
    let mut behind: BTreeMap<Stock, ArmyFire> = BTreeMap::new();
    for f in &cw.formations {
        if mil.types[f.unit as usize].domain != Domain::Land {
            continue;
        }
        let e = of.entry(Stock::of(f)).or_default();
        e.0 += mil.land_fire(&f.equipment);
        let own = behind.entry(Stock::of(f)).or_default();
        own.add(mil, f.unit, super::state::men(mil, f), &f.equipment);
        e.1 += super::state::men(mil, f);
        e.2 += f.elements;
        e.3 += f.training * f.elements;
    }
    // Elements of each stock already counted on a front.
    let mut used: BTreeMap<Stock, Fixed> = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (front, list) in cc.on_line() {
        let (mut men, mut fire) = (0i64, ArmyFire::default());
        let (mut elements, mut trained) = (Fixed::ZERO, Fixed::ZERO);
        let mut by_class: BTreeMap<Mobility, i64> = BTreeMap::new();
        for c in list {
            for (s, n) in &c.parts {
                let Some(&(sf, sm, se, st)) = of.get(s).filter(|x| x.2.is_positive()) else {
                    continue;
                };
                let used = used.entry(*s).or_default();
                let from = *used;
                *used = (from + *n).min(se);
                let to = *used;
                // Thousandths of a share are too few: 5 elements of 20 thousand would be none.
                let share = |all: i64| {
                    let upto =
                        |n: Fixed| i128::from(all) * i128::from(n.raw()) / i128::from(se.raw());
                    (upto(to) - upto(from)) as i64
                };
                let m = share(sm);
                men += m;
                let sb = behind.get(s).map_or(Fixed::ZERO, ArmyFire::behind);
                fire.add_fire(
                    mil,
                    s.kind.unit,
                    Fixed::from_int(m),
                    Fixed::from_raw(share(sf.raw())),
                    Fixed::from_raw(share(sb.raw())),
                );
                elements += to - from;
                trained += Fixed::from_raw(share(st.raw())) * c.cohesion;
                *by_class
                    .entry(mil.spec(s.kind.unit, s.kind.generation as usize).mobility)
                    .or_default() += m;
            }
        }
        let mobility = by_class
            .into_iter()
            .max_by(|x, y| x.1.cmp(&y.1).then(y.0.cmp(&x.0)))
            .map_or(Mobility::Foot, |(m, _)| m);
        out.insert(
            front,
            FrontForce {
                men: men.max(0) as u64,
                fire: fire.total(mil),
                mobility,
                training: elements.is_positive().then(|| trained / elements),
            },
        );
    }
    out
}

/// A week's losses on the fronts (front → (men lost, men it had)): each contingent ready on a
/// front loses the front's share, and the formations lose the same elements of each stock, with
/// their equipment in proportion. Those elsewhere lose nothing. `cuts` (`Switches::battles`): what
/// each loses, by number, in place of the front's share.
pub fn take_losses(
    mil: &Military,
    cw: &mut CountryWar,
    cc: &mut CountryContingents,
    losses: &BTreeMap<u32, (u64, u64)>,
    cuts: Option<&BTreeMap<u32, i64>>,
) {
    let mut cut: BTreeMap<Stock, Fixed> = BTreeMap::new();
    // What the rounding of a front's parts leaves for the next of them.
    let mut left: BTreeMap<u32, i128> = BTreeMap::new();
    for c in &mut cc.list {
        let Stand::Front(f) = c.stand else { continue };
        let Some(&(lost, men)) = losses.get(&f).filter(|l| l.0 > 0 && l.1 > 0) else {
            continue;
        };
        if c.transit > 0 {
            continue;
        }
        // Its own loss of its own elements, or the front's of the front's men.
        let mut own = 0;
        let (left, lost, men) = match cuts {
            Some(cuts) => {
                let n = cuts.get(&c.id).copied().unwrap_or(0);
                (&mut own, n, c.elements().raw().max(1))
            }
            None => (left.entry(f).or_default(), lost.min(men) as i64, men as i64),
        };
        for (s, n) in &mut c.parts {
            *left += i128::from(n.raw()) * i128::from(lost);
            let take = (*left / i128::from(men)).clamp(0, i128::from(n.raw().max(0)));
            *left -= take * i128::from(men);
            let take = Fixed::from_raw(take as i64);
            *n -= take;
            *cut.entry(*s).or_default() += take;
        }
        c.parts.retain(|p| p.1.is_positive());
    }
    let have = stocks(mil, cw);
    for (s, n) in cut {
        let of = cw.formations.iter_mut().filter(|f| Stock::of(f) == s);
        let all = have.get(&s).copied().unwrap_or(Fixed::ZERO);
        super::fight::take_part(of, n.raw(), all.raw());
    }
    cw.formations.retain(|f| f.elements.is_positive());
    cc.list.retain(|c| !c.parts.is_empty());
}

/// Disbands contingents, wherever they stand: the equipment goes to the depot and the men of the
/// orders to the reserve, as [`super::state::disband`]. Reservists called up stay, sent home by
/// `Mobilize` alone. The peace army comes back to its size the next January.
///
/// Returns the men who joined the reserve, with their training.
pub fn disband(cw: &mut CountryWar, cc: &mut CountryContingents, ids: &[u32]) -> Vec<(u64, Fixed)> {
    let mut home = Vec::new();
    for c in cc.list.iter_mut().filter(|c| ids.contains(&c.id)) {
        for (s, n) in &mut c.parts {
            while n.is_positive()
                && let Some(i) = cw
                    .formations
                    .iter()
                    .position(|f| Stock::of(f) == *s && f.elements.is_positive())
            {
                let gone = super::state::disband_elements(cw, i, *n, &mut home);
                if !gone.is_positive() {
                    break;
                }
                *n -= gone;
            }
        }
        c.parts.retain(|p| p.1.is_positive());
    }
    cc.list.retain(|c| !c.parts.is_empty());
    home
}

/// Of `conscripts` who serve `months`, those still learning a type that takes `weeks` to train,
/// with the class joining evenly over the year. Only shown (DF10): the rules count them as
/// trained, and the men of career are the rest of the army.
pub fn in_instruction(conscripts: i64, months: u16, weeks: u32) -> i64 {
    let months = if months > 0 { i64::from(months) } else { 12 };
    (conscripts.max(0) * i64::from(weeks) * 12 / (months * 52)).min(conscripts.max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stock(unit: u16, colonial: bool) -> Stock {
        Stock {
            colonial,
            kind: Kind {
                unit,
                generation: 0,
                called_up: false,
                raised: false,
            },
        }
    }

    fn int(n: i64) -> Fixed {
        Fixed::from_int(n)
    }

    /// 40 of a type, 7 of another and 20 colonial ones, in theatre 0 (the colonial in 0 too, as
    /// nothing says where they are).
    fn army() -> (CountryContingents, BTreeMap<Stock, Fixed>) {
        let mut cc = CountryContingents::new(3);
        let want = BTreeMap::from([
            (stock(1, false), int(40)),
            (stock(2, false), int(7)),
            (stock(1, true), int(20)),
        ]);
        cc.sync(&want, 0, Stand::Theatre);
        (cc, want)
    }

    fn ids(cc: &CountryContingents) -> Vec<u32> {
        cc.list.iter().map(|c| c.id).collect()
    }

    #[test]
    fn the_parts_always_sum_to_the_formations() {
        let (mut cc, mut want) = army();
        assert_eq!(cc.held(), want);
        for (metro, other, colonial) in [(33, 9, 20), (61, 0, 3), (61, 2, 0), (5, 200, 77)] {
            want = BTreeMap::from([
                (stock(1, false), int(metro) / 7),
                (stock(2, false), int(other) / 3),
                (stock(1, true), int(colonial) / 11),
            ]);
            want.retain(|_, n| n.is_positive());
            cc.sync(&want, 0, Stand::Theatre);
            assert_eq!(cc.held(), want);
        }
    }

    #[test]
    fn colonial_troops_have_contingents_of_their_own() {
        let (cc, _) = army();
        for c in &cc.list {
            assert!(c.parts.iter().all(|p| p.0.colonial == c.colonial()));
        }
        // 47 of the metropole in four of 15, 20 colonial in two.
        assert_eq!(cc.list.len(), 6);
    }

    /// A type modernized stays in the contingents that had it.
    #[test]
    fn a_conversion_moves_nobody() {
        let (mut cc, mut want) = army();
        cc.list[0].theatre = 5;
        let before = ids(&cc);
        *want.get_mut(&stock(1, false)).unwrap() = int(30);
        want.insert(stock(9, false), int(10));
        cc.sync(&want, 0, Stand::Theatre);
        assert_eq!(ids(&cc), before);
        assert_eq!(cc.held(), want);
        assert!(cc.list[0].parts.iter().any(|p| p.0 == stock(9, false)));
    }

    #[test]
    fn a_number_is_never_used_twice() {
        let (mut cc, want) = army();
        let mut seen: BTreeSet<u32> = ids(&cc).into_iter().collect();
        let all = ids(&cc);
        cc.regroup(&all, 2).unwrap();
        let two = ids(&cc);
        cc.split(&two, 5).unwrap();
        for id in ids(&cc) {
            assert!(two.contains(&id) || seen.insert(id), "{id} again");
        }
        cc.sync(&BTreeMap::new(), 0, Stand::Theatre);
        assert!(cc.list.is_empty());
        cc.sync(&want, 0, Stand::Theatre);
        assert!(ids(&cc).iter().all(|id| seen.insert(*id)));
    }

    #[test]
    fn the_orders_keep_the_men() {
        let (mut cc, want) = army();
        let all = ids(&cc);
        cc.regroup(&all, 7).unwrap();
        assert_eq!(cc.held(), want);
        let sizes: Vec<i64> = cc.list.iter().map(|c| c.elements().raw()).collect();
        assert!(sizes.iter().max().unwrap() - sizes.iter().min().unwrap() <= 1);
        let some = ids(&cc);
        cc.split(&some[..3], 3).unwrap();
        assert_eq!((cc.held(), cc.list.len()), (want.clone(), 13));
        let some = ids(&cc);
        cc.merge(&some, some[4]).unwrap();
        assert_eq!((cc.held(), ids(&cc)), (want, vec![some[4]]));
    }

    /// 15 thousand men taking in 5 thousand who changed contingent: 0.925. Whole contingents
    /// that join cost half, and equal parts nothing.
    #[test]
    fn mixing_costs_cohesion() {
        let close = |a: Fixed, mille: i64| {
            assert!((a - Fixed::from_ratio(mille, 1000)).abs() < Fixed::from_ratio(1, 1000));
        };
        close(
            mean(&[
                (int(15), Fixed::ONE),
                (int(5), Fixed::from_ratio(700, 1000)),
            ]),
            925,
        );
        let (mut cc, _) = army();
        close(cc.check_merge(&[1], 0).unwrap(), 925);
        cc.split(&[0], 3).unwrap();
        assert!(cc.list.iter().all(|c| c.cohesion == Fixed::ONE));
        // Three of 15 into three of 15: nobody changes.
        let (mut cc, _) = army();
        cc.regroup(&[0, 1], 2).unwrap();
        assert_eq!(cc.list[0].cohesion, Fixed::ONE);
        // Into three of 10: the second takes 5 from each.
        let (cc, _) = army();
        let after = cc.check_regroup(&[0, 1], 3).unwrap();
        assert_eq!((after[0], after[2]), (Fixed::ONE, Fixed::ONE));
        close(after[1], 850);
    }

    #[test]
    fn a_contingent_on_a_front_is_not_mixed() {
        let (mut cc, _) = army();
        cc.list[1].stand = Stand::Front(4);
        let before = cc.clone();
        assert_eq!(cc.merge(&[1], 0), Err(Refusal::OnFront));
        assert_eq!(cc.split(&[1], 2), Err(Refusal::OnFront));
        assert_eq!(cc.regroup(&[0, 1], 3), Err(Refusal::OnFront));
        cc.list[1].stand = Stand::Theatre;
        cc.list[1].theatre = 6;
        assert_eq!(cc.regroup(&[0, 1], 3), Err(Refusal::Apart));
        assert_eq!(cc.split(&[0, 99], 2), Err(Refusal::Missing));
        assert_eq!(cc.split(&[0], 16), Err(Refusal::TooSmall));
        assert_eq!(cc.list[0], before.list[0]);
        assert_eq!(cc.list.len(), before.list.len());
    }

    #[test]
    fn past_the_ceiling_new_men_join_those_there() {
        let mut cc = CountryContingents::new(0);
        let want = BTreeMap::from([(stock(1, false), int(20_000))]);
        cc.sync(&want, 0, Stand::Theatre);
        assert_eq!((cc.list.len(), cc.held()), (MOST, want));
    }

    #[test]
    fn the_share_in_instruction() {
        // 16 weeks of a year, of two, of seven.
        assert_eq!(in_instruction(1000, 12, 16), 307);
        assert_eq!(in_instruction(1000, 24, 16), 153);
        assert_eq!(in_instruction(1000, 84, 16), 43);
        assert_eq!(in_instruction(1000, 2, 16), 1000);
    }
}
