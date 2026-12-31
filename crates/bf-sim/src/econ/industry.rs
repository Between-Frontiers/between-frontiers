//! What a government fixes over the market in industry (`docs/wiki/o-que-o-jogador-decide.md`,
//! owner's decisions M1, M2 and E0 to E4 of 2026-11-28), behind `Switches::fixed_methods`.
//!
//! - **The method of a building kind (M1, M2):** the government may fix the method every plant
//!   of a kind in the country runs, private or the state's. At the yearly switch the plants
//!   move to it, paid by the investment pool as any switch, ahead of the switches the market
//!   wants; new plants of the kind are built with it. The owners lose the profit of the
//!   difference and nothing more (M2). Under the `laissez_faire` ownership law
//!   (`state_ownership` zero) the government may fix nothing, and what was fixed rests until a
//!   law with state ownership is back.
//! - **The state's levels (E0 to E4), behind `Switches::state_industry`:** the government asks
//!   for a productive building in a state (`GameCommand::AddWork`, an open order in `orders`);
//!   the treasury pays the work, and the level it adds to the state's common plant is the
//!   state's (`state_levels`). The rule's own public works (railways, roads, housing) stay
//!   private levels, as before. The
//!   plant runs one method, so a new state level runs what the plant runs (E1); a new plant
//!   starts on the method fixed for the kind, or else the one most of the country's plants of
//!   the kind run, or else the market's best. The state's share of the plant's profit or loss
//!   is the treasury's (E2); its levels do not close for losses (only the player closes them,
//!   `GameCommand::CloseStateLevels`), and they wear out as any, the treasury asking for the
//!   worn ones again as public works. The only limit is the treasury's cash
//!   (E4): the public work waits while the treasury pays late.
//!
//! - **State by state:** the government may also fix the method of a kind in one state
//!   ([`StateMethods`], `GameCommand::FixMethod`). The order is: what is fixed in the state, then
//!   what is fixed in the country, then the owners' choice. Fixing a kind in the country, or
//!   handing it back, clears what was fixed for it state by state; a state that changes hands
//!   leaves its own behind. The limits, who pays and the pace are those of the country's order.
//! - **Public buildings** (`Building::public`: schools, hospitals, universities) are the
//!   government's own: it fixes their method under any ownership law ([`allows`]).
//!
//! With nothing fixed anywhere the state stays out of the hash and the save holds two empty
//! lists.

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::state::LawEffects;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndustryState {
    /// M1: by market, the method each building kind must run (kind, method), sorted by kind.
    pub methods: Vec<Vec<(u16, u8)>>,
    /// E0: by region, the levels of each plant the state owns (kind, levels), sorted by kind.
    pub state_levels: Vec<Vec<(u16, i64)>>,
    /// The productive works the government ordered and that are not done yet (region, kind,
    /// works), sorted: a public work of the kind done in the region is the state's while one
    /// is open. The rule's own public works (railways, roads, housing) stay out.
    pub orders: Vec<(u32, u16, i64)>,
}

/// Whether the ownership law lets the government fix methods: every law but `laissez_faire`,
/// the only one with no state ownership (`data/politics/laws.ron`).
pub fn may_fix(laws: &LawEffects) -> bool {
    laws.state_ownership > Fixed::ZERO
}

/// Whether the government of `laws` may fix the method of `b`: its own public buildings always,
/// the owners' as [`may_fix`] says.
pub fn allows(laws: &LawEffects, b: &super::catalogue::Building) -> bool {
    b.public || may_fix(laws)
}

/// The method the government ordered for the plants of `kind` in region `ri`, where the ownership
/// law lets the order count: the state's own, or else the country's. Without asking the switch
/// (`Switches::fixed_methods`) or whether the plant can run it (`monthly::fixed_method` does).
pub fn ordered_method(
    cat: &super::Catalogue,
    world: &crate::game::GameWorld,
    ri: usize,
    kind: u16,
) -> Option<u8> {
    if world.industry.methods.is_empty() && world.state_methods.is_empty() {
        return None;
    }
    let mi = usize::from(world.econ.regions.get(ri)?.market);
    let b = cat.buildings.get(usize::from(kind))?;
    if !allows(&world.econ.markets.get(mi)?.laws.effects[0], b) {
        return None;
    }
    standing_order(world, ri, kind)
}

/// The order that stands for `kind` in region `ri`, whoever has to obey it.
pub fn standing_order(world: &crate::game::GameWorld, ri: usize, kind: u16) -> Option<u8> {
    let mi = usize::from(world.econ.regions.get(ri)?.market);
    (world.state_methods.of(ri as u32, kind)).or_else(|| world.industry.fixed(mi, kind))
}

/// The method the government ordered for its own levels of `kind` in region `ri`: under any
/// ownership law, for they are the state's (`Switches::state_levels_obey`, which the callers ask).
/// `None` where it owns none.
pub fn state_order(world: &crate::game::GameWorld, ri: usize, kind: u16) -> Option<u8> {
    let r = world.econ.regions.get(ri)?;
    state_order_in(&world.industry, &world.state_methods, r, ri, kind)
}

/// [`state_order`] with the parts of the world it reads, for a system that is writing the rest.
pub fn state_order_in(
    industry: &IndustryState,
    states: &StateMethods,
    r: &super::Region,
    ri: usize,
    kind: u16,
) -> Option<u8> {
    if industry.state_level(ri, kind) == 0 {
        return None;
    }
    (states.of(ri as u32, kind)).or_else(|| industry.fixed(usize::from(r.market), kind))
}

/// Where the state's `own` levels of `kind` are, under an order for the method `to`: no level has
/// an owner written on it, so the state's are those that already run the method, as many as it
/// owns, and the rest in the other plants, the first ones first. (plant, levels), of the levels
/// `free` counts in each plant.
pub fn state_split(
    plants: &[super::Plant],
    kind: u16,
    own: i64,
    to: u8,
    free: impl Fn(&super::Plant) -> i64,
) -> Vec<(usize, i64)> {
    let of_kind = || plants.iter().enumerate().filter(|(_, p)| p.kind == kind);
    let on_it = of_kind().filter(|(_, p)| p.method == to);
    let others = of_kind().filter(|(_, p)| p.method != to);
    let mut left = own;
    let mut out = Vec::new();
    for (i, p) in on_it.chain(others) {
        let n = free(p).min(left);
        if n > 0 {
            out.push((i, n));
            left -= n;
        }
    }
    out
}

/// The state's levels of a kind in a region: (kind, levels, the method ordered for them).
pub type Owned = (u16, i64, Option<u8>);

/// The part of plant `i`'s profit, or loss, that is the state's, as a ratio: of the levels of its
/// kind in the region, whatever their method, the `owned` ones (kind, levels) belong to it.
/// Plants of one kind side by side (`econ::switching`) share them in proportion to their levels,
/// so that together they never pay the treasury for more levels than it owns.
///
/// With an order for them (the third of `owned`, `Switches::state_levels_obey`) they are where
/// [`state_split`] says.
pub fn state_part(plants: &[super::Plant], i: usize, owned: &[Owned]) -> Option<(i64, i64)> {
    let kind = plants[i].kind;
    let &(_, own, order) = owned.iter().find(|e| e.0 == kind)?;
    if let Some(to) = order {
        let split = state_split(plants, kind, own, to, |p| p.levels);
        let n = split.iter().find(|e| e.0 == i)?.1;
        return Some((n, plants[i].levels));
    }
    let all: i64 = (plants.iter().filter(|p| p.kind == kind))
        .map(|p| p.levels)
        .sum();
    (own > 0 && plants[i].levels > 0).then_some((own.min(all), all))
}

/// The methods fixed state by state, ahead of the country's (`IndustryState::methods`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMethods {
    /// (region, kind, method), sorted by region and kind, one line for each pair.
    pub rows: Vec<(u32, u16, u8)>,
}

impl StateMethods {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The method fixed for `kind` in region `r` itself.
    pub fn of(&self, r: u32, kind: u16) -> Option<u8> {
        self.rows
            .binary_search_by_key(&(r, kind), |e| (e.0, e.1))
            .ok()
            .map(|i| self.rows[i].2)
    }

    /// Fixes the method of `kind` in region `r`, or with `None` leaves it to the country's order.
    pub fn set(&mut self, r: u32, kind: u16, method: Option<u8>) {
        match (
            self.rows.binary_search_by_key(&(r, kind), |e| (e.0, e.1)),
            method,
        ) {
            (Ok(i), Some(m)) => self.rows[i].2 = m,
            (Ok(i), None) => {
                self.rows.remove(i);
            }
            (Err(i), Some(m)) => self.rows.insert(i, (r, kind, m)),
            (Err(_), None) => {}
        }
    }
}

impl HashState for StateMethods {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u64(self.rows.len() as u64);
        for &(r, k, m) in &self.rows {
            h.write_u32(r);
            h.write_u16(k);
            h.write_u8(m);
        }
    }
}

/// Whether the state may own levels of `b` (a productive building that is not a public service,
/// the informal sector, a traditional craft or a state firm already).
pub fn state_builds(b: &super::catalogue::Building) -> bool {
    !b.public && !b.informal && !b.traditional && !b.state_firm
}

impl IndustryState {
    /// Records a productive work the government ordered in region `r`.
    pub fn add_order(&mut self, r: u32, kind: u16) {
        match self.orders.binary_search_by_key(&(r, kind), |e| (e.0, e.1)) {
            Ok(i) => self.orders[i].2 += 1,
            Err(i) => self.orders.insert(i, (r, kind, 1)),
        }
    }

    /// Takes one open order of `kind` in region `r`: true when there was one (the work done or
    /// cancelled was the government's).
    pub fn take_order(&mut self, r: u32, kind: u16) -> bool {
        let Ok(i) = self.orders.binary_search_by_key(&(r, kind), |e| (e.0, e.1)) else {
            return false;
        };
        self.orders[i].2 -= 1;
        if self.orders[i].2 <= 0 {
            self.orders.remove(i);
        }
        true
    }

    /// Levels of `kind` the state owns in region `ri`.
    pub fn state_level(&self, ri: usize, kind: u16) -> i64 {
        self.state_levels
            .get(ri)
            .and_then(|l| l.iter().find(|e| e.0 == kind))
            .map_or(0, |e| e.1)
    }

    /// Adds `n` (negative: removes) state levels of `kind` in region `ri`, never below zero.
    pub fn add_state_level(&mut self, ri: usize, kind: u16, n: i64) {
        if self.state_levels.len() <= ri {
            if n <= 0 {
                return;
            }
            self.state_levels.resize(ri + 1, Vec::new());
        }
        let list = &mut self.state_levels[ri];
        match list.binary_search_by_key(&kind, |e| e.0) {
            Ok(i) => {
                list[i].1 = (list[i].1 + n).max(0);
                if list[i].1 == 0 {
                    list.remove(i);
                }
            }
            Err(i) if n > 0 => list.insert(i, (kind, n)),
            Err(_) => {}
        }
        while self.state_levels.last().is_some_and(Vec::is_empty) {
            self.state_levels.pop();
        }
    }

    /// Cuts the state's levels of each plant to the plant's levels (after a plant shrank or a
    /// region changed hands).
    pub fn clamp_to(&mut self, levels: impl Fn(usize, u16) -> i64) {
        for (ri, list) in self.state_levels.iter_mut().enumerate() {
            for e in list.iter_mut() {
                e.1 = e.1.min(levels(ri, e.0)).max(0);
            }
            list.retain(|e| e.1 > 0);
        }
        while self.state_levels.last().is_some_and(Vec::is_empty) {
            self.state_levels.pop();
        }
    }

    /// Nothing fixed and nothing owned anywhere: out of the hash.
    pub fn is_empty(&self) -> bool {
        self.methods.iter().all(Vec::is_empty)
            && self.state_levels.iter().all(Vec::is_empty)
            && self.orders.is_empty()
    }

    /// The method market `mi` fixed for building `kind`, if any.
    pub fn fixed(&self, mi: usize, kind: u16) -> Option<u8> {
        let list = self.methods.get(mi)?;
        list.binary_search_by_key(&kind, |e| e.0)
            .ok()
            .map(|i| list[i].1)
    }

    /// Fixes (or, with `None`, hands back to the market) the method of `kind` in market `mi`.
    pub fn set_method(&mut self, mi: usize, kind: u16, method: Option<u8>) {
        if self.methods.len() <= mi {
            if method.is_none() {
                return;
            }
            self.methods.resize(mi + 1, Vec::new());
        }
        let list = &mut self.methods[mi];
        match (list.binary_search_by_key(&kind, |e| e.0), method) {
            (Ok(i), Some(m)) => list[i].1 = m,
            (Ok(i), None) => {
                list.remove(i);
            }
            (Err(i), Some(m)) => list.insert(i, (kind, m)),
            (Err(_), None) => {}
        }
        // An empty tail leaves the world as if nothing had been fixed.
        while self.methods.last().is_some_and(Vec::is_empty) {
            self.methods.pop();
        }
    }
}

impl HashState for IndustryState {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u64(self.methods.len() as u64);
        for list in &self.methods {
            h.write_u64(list.len() as u64);
            for &(k, m) in list {
                h.write_u16(k);
                h.write_u8(m);
            }
        }
        h.write_u64(self.orders.len() as u64);
        for &(r, k, n) in &self.orders {
            h.write_u32(r);
            h.write_u16(k);
            h.write_i64(n);
        }
        h.write_u64(self.state_levels.len() as u64);
        for list in &self.state_levels {
            h.write_u64(list.len() as u64);
            for &(k, l) in list {
                h.write_u16(k);
                h.write_i64(l);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixing_and_handing_back_leaves_it_empty() {
        let mut s = IndustryState::default();
        s.set_method(2, 7, Some(1));
        s.set_method(2, 3, Some(0));
        assert_eq!(s.fixed(2, 7), Some(1));
        assert_eq!(s.fixed(2, 3), Some(0));
        assert_eq!(s.fixed(1, 7), None);
        assert!(!s.is_empty());
        s.set_method(2, 7, None);
        s.set_method(2, 3, None);
        assert!(s.is_empty());
        assert!(s.methods.is_empty());
        s.set_method(9, 1, None);
        assert!(s.methods.is_empty());
    }

    #[test]
    fn a_state_has_its_own_method() {
        let mut s = StateMethods::default();
        s.set(9, 4, Some(2));
        s.set(3, 7, Some(1));
        s.set(3, 4, Some(0));
        assert_eq!(s.rows, [(3, 4, 0), (3, 7, 1), (9, 4, 2)]);
        s.set(3, 7, Some(5));
        assert_eq!((s.of(3, 7), s.of(9, 7)), (Some(5), None));
        for (r, k) in [(9, 4), (3, 7), (3, 4), (1, 1)] {
            s.set(r, k, None);
        }
        assert!(s.is_empty());
    }

    #[test]
    fn state_levels_add_and_go() {
        let mut s = IndustryState::default();
        s.add_state_level(4, 9, 2);
        s.add_state_level(4, 3, 1);
        assert_eq!(s.state_level(4, 9), 2);
        s.add_state_level(4, 9, -5);
        assert_eq!(s.state_level(4, 9), 0);
        s.clamp_to(|_, _| 0);
        assert!(s.is_empty());
        assert!(s.state_levels.is_empty());
    }

    #[test]
    fn plants_side_by_side_share_the_states_levels() {
        let plant = |kind, method, levels| super::super::Plant {
            method,
            levels,
            ..super::super::Plant::empty(kind)
        };
        let plants = [
            plant(2, 0, 7),
            plant(3, 0, 6),
            plant(3, 1, 4),
            plant(3, 2, 0),
        ];
        let owned = [(3, 5, None)];
        let part = |i| state_part(&plants, i, &owned);
        assert_eq!([part(0), part(3)], [None, None]);
        assert_eq!([part(1), part(2)], [Some((5, 10)); 2]);
        // Six levels and four, half of each: five levels in all.
        assert_eq!(state_part(&plants, 1, &[(3, 99, None)]), Some((10, 10)));
        assert_eq!(state_part(&plants[..1], 0, &[(2, 3, None)]), Some((3, 7)));
        // Ordered to the second method: its four levels are the state's, and one of the others.
        let owned = [(3, 5, Some(1))];
        let part = |i| state_part(&plants, i, &owned);
        assert_eq!([part(1), part(2)], [Some((1, 6)), Some((4, 4))]);
        assert_eq!(state_part(&plants, 1, &[(3, 4, Some(1))]), None);
    }
}
