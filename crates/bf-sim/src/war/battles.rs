//! The battles of a front (switch `battles`, off). Design in `docs/war.pt-BR.md`, "Batalhas".
//!
//! A stretch someone attacks opens one to four battles. The week of the stretch is worked out as
//! before, once ([`super::calc::land_step`]), and its men, losses and kilometres are shared out
//! among its battles: the losses and the pace of the war are the same with the switch on or off.
//! What changes is who loses: the player's divisions in the line of each battle, and no longer
//! every division of the front by the same share.
//!
//! - [`week`] is the one entry: it opens, feeds and ends the battles of the week and says what
//!   each division of the player loses.
//! - The AI has no divisions: its losses come off its whole army, as before.
//! - A battle of a landing ([`BattleKind::Landing`]) lies inside one state, on no stretch; the week
//!   leaves it alone, for the landings to feed.
//! - The end of a battle is only recorded: an exhausted attack goes on in a new battle.
//! - Nothing is drawn by lot. Stretches come sorted, battles by slot, divisions by strength and
//!   then number.

use std::collections::{BTreeMap, BTreeSet};

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::calc::{LandOutcome, TerrainMix};
use super::catalogue::Terrain;
use crate::demography::communities::apportion;

/// Kilometres of a stretch to each battle. DESIGN VALUE, as the others without a source here.
pub const SLOT_KM: i64 = 50;
pub const MOST_SLOTS: usize = 4;
/// The most battles where most of the ground is mountain, jungle or arctic: few roads.
pub const ROUGH_SLOTS: usize = 2;
/// Attackers each battle takes: a division.
pub const SLOT_MEN: u64 = 15_000;
/// Under this supply of the attacker, per mille, one battle only.
pub const LOW_SUPPLY: i64 = 500;
/// The most a division loses in a week, per mille, while another can take its place.
pub const WEEK_CAP: i128 = 150;
/// Weeks in a row without ground after which a battle has run down.
pub const STALLED_WEEKS: u16 = 6;
/// Ended battles kept, of the player's wars.
pub const KEPT: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleKind {
    Assault,
    /// The defender gave way and is followed; the same battle, with the same number.
    Pursuit,
    /// Inside one state (`from` is `into`), for the landing of this number.
    Landing(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BattleEnd {
    /// The state was taken.
    Taken,
    /// The defender fell back.
    Retreat,
    Breakthrough,
    /// No ground for [`STALLED_WEEKS`], or a quarter of the attackers lost.
    Exhausted,
    /// No one attacks here any more, or the war is over.
    BrokenOff,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battle {
    /// Never used twice in a campaign.
    pub id: u32,
    pub kind: BattleKind,
    /// The stretch: the region of each side and who holds it, as `SegmentWeek`.
    pub from: u32,
    pub into: u32,
    pub a: u16,
    pub b: u16,
    pub slot: u8,
    /// Who attacked when it opened.
    pub attacker: u16,
    /// The state it is named after (the defender's), and which battle there it is in this war,
    /// from 1.
    pub place: u16,
    pub nth: u16,
    /// The day it opened (`Date::to_days`) and the weeks fought.
    pub since: i64,
    pub weeks: u16,
    /// Weeks in a row without ground.
    pub stalled: u16,
    /// Men of sides A and B: the first week, and the last.
    pub entered: [u64; 2],
    pub men: [u64; 2],
    /// Casualties of sides A and B so far, and in the last week.
    pub lost: [u64; 2],
    pub lost_week: [u64; 2],
    /// Kilometres so far, and in the last week; positive when A advances.
    pub km: Fixed,
    pub km_week: Fixed,
    /// The player's divisions that fought in it, in the order they came.
    pub divisions: Vec<u32>,
    /// Who prevailed, once someone did.
    pub winner: Option<u16>,
    pub end: Option<BattleEnd>,
}

/// How many battles were fought at a place, between two countries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleName {
    pub place: u16,
    pub slot: u8,
    pub a: u16,
    pub b: u16,
    pub times: u16,
}

/// The battles, saved and hashed only once there was one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battles {
    /// The number of the last battle opened.
    pub last_id: u32,
    pub open: Vec<Battle>,
    /// The last [`KEPT`] of the player's, oldest first.
    pub past: Vec<Battle>,
    pub names: Vec<BattleName>,
}

/// A stretch and its week, already fought.
#[derive(Clone, Debug)]
pub struct Stretch {
    pub from: u32,
    pub into: u32,
    pub a: u16,
    pub b: u16,
    pub width_km: Fixed,
    pub rough: bool,
    pub men: [u64; 2],
    pub attack: [bool; 2],
    pub supply: [Fixed; 2],
    /// The player's front on each side.
    pub front: [Option<u32>; 2],
    pub outcome: LandOutcome,
    /// The side that broke through.
    pub broke: Option<usize>,
}

/// A division of the player ready on a front.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    pub id: u32,
    /// Its elements, in thousandths.
    pub size: i64,
    /// Cohesion times size: the most whole go first.
    pub strength: i64,
}

/// What the week needs to know.
pub struct Week<'a> {
    pub today: i64,
    pub player: Option<u16>,
    pub still_km: Fixed,
    pub retreat_ratio: Fixed,
    pub full_line_men_km: Fixed,
    pub stretches: &'a [Stretch],
    /// Who holds a region after the week, and its state.
    pub holder: &'a dyn Fn(u32) -> u16,
    pub state: &'a dyn Fn(u32) -> u16,
    pub at_war: &'a dyn Fn(u16, u16) -> bool,
    /// The player's divisions by front, and (men lost, men it had) of each front.
    pub units: &'a BTreeMap<u32, Vec<Unit>>,
    pub fronts: &'a BTreeMap<u32, (u64, u64)>,
}

/// Mostly mountain, jungle or arctic.
pub fn rough(t: &TerrainMix) -> bool {
    t.weighted(|t| match t {
        Terrain::Mountain | Terrain::Jungle | Terrain::Arctic => Fixed::ONE,
        _ => Fixed::ZERO,
    }) * 2
        > Fixed::ONE
}

impl Stretch {
    fn width(&self) -> i64 {
        self.width_km.raw().max(0) / Fixed::ONE.raw()
    }

    /// The battles the stretch has room for: by width, ground, attackers and supply. None
    /// without ammunition.
    pub fn slots(&self) -> usize {
        let ground = if self.rough { ROUGH_SLOTS } else { MOST_SLOTS };
        let wide = ((self.width() / SLOT_KM) as usize).clamp(1, ground);
        (0..2)
            .filter(|&i| self.attack[i] && self.supply[i].is_positive())
            .map(|i| {
                if self.supply[i] < Fixed::from_ratio(LOW_SUPPLY, 1000) {
                    1
                } else {
                    wide.min(((self.men[i] / SLOT_MEN) as usize).max(1))
                }
            })
            .max()
            .unwrap_or(0)
    }
}

impl Battles {
    pub fn is_empty(&self) -> bool {
        self.last_id == 0
    }

    fn name(&mut self, place: u16, slot: u8, a: u16, b: u16) -> u16 {
        let same = |n: &&mut BattleName| (n.place, n.slot, n.a, n.b) == (place, slot, a, b);
        if let Some(n) = self.names.iter_mut().find(same) {
            n.times = n.times.saturating_add(1);
            return n.times;
        }
        self.names.push(BattleName {
            place,
            slot,
            a,
            b,
            times: 1,
        });
        1
    }

    fn close(&mut self, mut x: Battle, end: BattleEnd, player: Option<u16>) {
        x.end = Some(end);
        if player.is_some_and(|p| x.a == p || x.b == p) {
            self.past.push(x);
            let over = self.past.len().saturating_sub(KEPT);
            self.past.drain(..over);
        }
    }

    /// Every war is over.
    pub fn close_all(&mut self, player: Option<u16>) {
        for x in std::mem::take(&mut self.open) {
            self.close(x, BattleEnd::BrokenOff, player);
        }
        self.names.clear();
    }
}

/// The week of the battles, after the stretches fought and the ground changed hands. Returns
/// what each of the player's divisions loses, in thousandths of an element; together, what the
/// front lost.
pub fn week(all: &mut Battles, w: &Week) -> BTreeMap<u32, i64> {
    let mut before: BTreeMap<(u32, u32, u16, u16), Vec<Battle>> = BTreeMap::new();
    let mut now: Vec<Battle> = Vec::new();
    for x in std::mem::take(&mut all.open) {
        if matches!(x.kind, BattleKind::Landing(_)) {
            now.push(x);
        } else {
            before
                .entry((x.from, x.into, x.a, x.b))
                .or_default()
                .push(x);
        }
    }
    all.names.retain(|n| (w.at_war)(n.a, n.b));
    // By front of the player: its battles of the week, (place in `now`, losses, men in line),
    // and the losses of the stretches without a battle.
    let mut fought: BTreeMap<u32, Vec<(usize, u64, u64)>> = BTreeMap::new();
    let mut stray: BTreeMap<u32, u64> = BTreeMap::new();
    let first = now.len();
    let mut of: Vec<usize> = Vec::new();
    for (k, s) in w.stretches.iter().enumerate() {
        if !s.outcome.engaged {
            continue;
        }
        let mut here = before
            .remove(&(s.from, s.into, s.a, s.b))
            .unwrap_or_default();
        // Those open run on; the limits only say how many more open.
        let used: BTreeSet<u8> = here.iter().map(|x| x.slot).collect();
        let more = s.slots().saturating_sub(here.len());
        // Side A when both attack, as the terrain of the stretch is read.
        let (attacker, ground) = if s.attack[0] {
            (s.a, s.into)
        } else {
            (s.b, s.from)
        };
        let place = (w.state)(ground);
        for slot in (0..MOST_SLOTS as u8)
            .filter(|i| !used.contains(i))
            .take(more)
        {
            all.last_id += 1;
            here.push(Battle {
                id: all.last_id,
                kind: BattleKind::Assault,
                from: s.from,
                into: s.into,
                a: s.a,
                b: s.b,
                slot,
                attacker,
                place,
                nth: all.name(place, slot, s.a, s.b),
                since: w.today,
                weeks: 0,
                stalled: 0,
                entered: [0; 2],
                men: [0; 2],
                lost: [0; 2],
                lost_week: [0; 2],
                km: Fixed::ZERO,
                km_week: Fixed::ZERO,
                divisions: Vec::new(),
                winner: None,
                end: None,
            });
        }
        here.sort_by_key(|x| x.slot);
        let n = here.len();
        if n == 0 {
            for (f, l) in s.front.iter().zip(s.outcome.losses) {
                if let Some(f) = f {
                    *stray.entry(*f).or_default() += l;
                }
            }
            continue;
        }
        let even = vec![1i128; n];
        let share = |x: u64| apportion(x.min(i64::MAX as u64) as i64, &even);
        let (men, lost) = (s.men.map(share), s.outcome.losses.map(share));
        // A stretch of unknown width has no full line: all its men are in it.
        let line = match s.width() {
            0 => u64::MAX,
            km => {
                (w.full_line_men_km * km).raw().max(0) as u64 / Fixed::ONE.raw() as u64 / n as u64
            }
        };
        for (j, mut x) in here.into_iter().enumerate() {
            x.men = [men[0][j] as u64, men[1][j] as u64];
            x.lost_week = [lost[0][j] as u64, lost[1][j] as u64];
            if x.weeks == 0 {
                x.entered = x.men;
            }
            x.weeks = x.weeks.saturating_add(1);
            for i in 0..2 {
                x.lost[i] += x.lost_week[i];
            }
            // Slots of the same width: the mean of their kilometres is the stretch's.
            x.km_week = s.outcome.advance_km;
            x.km += x.km_week;
            x.stalled = if x.km_week.abs() < w.still_km {
                x.stalled.saturating_add(1)
            } else {
                0
            };
            for i in 0..2 {
                if let Some(f) = s.front[i] {
                    let e = fought.entry(f).or_default();
                    e.push((now.len(), x.lost_week[i], x.men[i].min(line)));
                }
            }
            now.push(x);
            of.push(k);
        }
    }
    // Who was in the line pays.
    let mut cuts: BTreeMap<u32, i64> = BTreeMap::new();
    for (f, &(lost, men)) in w.fronts {
        let Some(units) = w.units.get(f).filter(|_| men > 0) else {
            continue;
        };
        let size: i64 = units.iter().map(|u| u.size).sum();
        let part = |m: u64| (i128::from(size) * i128::from(m.min(men)) / i128::from(men)) as i64;
        let list = fought.remove(f).unwrap_or_default();
        let mut lines: Vec<Line> = (list.iter())
            .map(|&(i, l, m)| Line {
                loss: l,
                need: part(m),
                who: now[i].divisions.clone(),
            })
            .collect();
        let rest = stray.get(f).copied().unwrap_or(0);
        for (id, n) in take(units, &mut lines, rest, part(lost)) {
            *cuts.entry(id).or_default() += n;
        }
        for (&(i, ..), line) in list.iter().zip(lines) {
            now[i].divisions = line.who;
        }
    }
    // How each stands after the week.
    for x in before.into_values().flatten() {
        all.close(x, BattleEnd::BrokenOff, w.player);
    }
    for (i, mut x) in now.into_iter().enumerate() {
        let Some(s) = i.checked_sub(first).map(|i| &w.stretches[of[i]]) else {
            all.open.push(x);
            continue;
        };
        match verdict(&mut x, s, w) {
            Some(end) => all.close(x, end, w.player),
            None => all.open.push(x),
        }
    }
    cuts
}

/// Whether the battle ended this week, and who prevailed.
fn verdict(x: &mut Battle, s: &Stretch, w: &Week) -> Option<BattleEnd> {
    let sides = [x.a, x.b];
    if (w.holder)(x.into) == x.a {
        x.winner = Some(x.a);
        return Some(BattleEnd::Taken);
    }
    if (w.holder)(x.from) == x.b {
        x.winner = Some(x.b);
        return Some(BattleEnd::Taken);
    }
    if let Some(i) = s.broke {
        x.winner = Some(sides[i]);
        return Some(BattleEnd::Breakthrough);
    }
    let ahead = usize::from(!x.km_week.is_positive());
    let power = s.outcome.power;
    if x.km_week.abs() > w.still_km && power[ahead] >= power[1 - ahead] * w.retreat_ratio {
        x.winner = Some(sides[ahead]);
        x.kind = BattleKind::Pursuit;
        return None;
    }
    if x.kind == BattleKind::Pursuit {
        return Some(BattleEnd::Retreat);
    }
    let i = usize::from(x.attacker == x.b);
    let spent = x.entered[i] > 0 && x.lost[i] * 4 >= x.entered[i];
    (spent || x.stalled >= STALLED_WEEKS).then_some(BattleEnd::Exhausted)
}

/// The line of one battle, on the player's side.
struct Line {
    /// Men lost, the weight of the battle in what the front loses.
    loss: u64,
    /// Thousandths of an element the line takes.
    need: i64,
    who: Vec<u32>,
}

/// Shares `total` (thousandths of an element, at most what the units have) among the units of a
/// front: each battle's part among those in its line, up to [`WEEK_CAP`] each, then to the next
/// that enters; what no one has room for goes to all by size. `stray` is lost on no battle, by
/// all the front. Nothing is dropped.
fn take(units: &[Unit], lines: &mut [Line], stray: u64, total: i64) -> BTreeMap<u32, i64> {
    let mut queue: Vec<&Unit> = units.iter().filter(|u| u.size > 0).collect();
    queue.sort_by_key(|u| (std::cmp::Reverse(u.strength), u.id));
    if queue.is_empty() || total <= 0 {
        return BTreeMap::new();
    }
    let at: BTreeMap<u32, usize> = queue.iter().enumerate().map(|(i, u)| (u.id, i)).collect();
    let mut free = vec![true; queue.len()];
    // Who is still here of last week's line, then one for each battle, then up to a full line.
    let mut inside: Vec<Vec<usize>> = (lines.iter())
        .map(|l| l.who.iter().filter_map(|id| at.get(id).copied()).collect())
        .collect();
    for &i in inside.iter().flatten() {
        free[i] = false;
    }
    let next = |free: &mut Vec<bool>| -> Option<usize> {
        let i = free.iter().position(|f| *f)?;
        free[i] = false;
        Some(i)
    };
    for (k, v) in inside.iter_mut().enumerate() {
        if v.is_empty() {
            // More battles than divisions: one stands in two.
            v.push(next(&mut free).unwrap_or(k % queue.len()));
        }
    }
    for (l, v) in lines.iter().zip(&mut inside) {
        while v.iter().map(|&i| queue[i].size).sum::<i64>() < l.need
            && let Some(i) = next(&mut free)
        {
            v.push(i);
        }
    }
    let mut lost = vec![0i64; queue.len()];
    let cap = |i: usize| (i128::from(queue[i].size) * WEEK_CAP / 1000) as i64;
    // `n` among `who` by size, none past its room; returns what is left.
    let spread = |lost: &mut Vec<i64>, who: &[usize], mut n: i64, room: &dyn Fn(usize) -> i64| {
        while n > 0 {
            let open: Vec<usize> = (who.iter().copied())
                .filter(|&i| room(i) > lost[i])
                .collect();
            if open.is_empty() {
                break;
            }
            let sizes: Vec<i128> = open.iter().map(|&i| i128::from(queue[i].size)).collect();
            for (&i, part) in open.iter().zip(apportion(n, &sizes)) {
                let part = part.min(room(i) - lost[i]);
                lost[i] += part;
                n -= part;
            }
        }
        n
    };
    let weights: Vec<i128> = (lines.iter().map(|l| l.loss))
        .chain([stray])
        .map(i128::from)
        .collect();
    let parts = apportion(total, &weights);
    let mut over = parts[lines.len()];
    for (v, &part) in inside.iter_mut().zip(&parts) {
        let mut left = spread(&mut lost, v, part, &cap);
        while left > 0
            && let Some(i) = next(&mut free)
        {
            v.push(i);
            left = spread(&mut lost, &[i], left, &cap);
        }
        over += left;
    }
    let everyone: Vec<usize> = (0..queue.len()).collect();
    spread(&mut lost, &everyone, over, &|i| queue[i].size);
    for (l, v) in lines.iter_mut().zip(inside) {
        for i in v {
            if !l.who.contains(&queue[i].id) {
                l.who.push(queue[i].id);
            }
        }
    }
    (queue.iter().zip(lost))
        .filter(|(_, n)| *n > 0)
        .map(|(u, n)| (u.id, n))
        .collect()
}

impl HashState for Battles {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u32(self.last_id);
        for list in [&self.open, &self.past] {
            h.write_len(list.len());
            for x in list {
                x.hash_state(h);
            }
        }
        h.write_len(self.names.len());
        for n in &self.names {
            h.write_u16(n.place);
            h.write_u8(n.slot);
            h.write_u16(n.a);
            h.write_u16(n.b);
            h.write_u16(n.times);
        }
    }
}

impl HashState for Battle {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u32(self.id);
        let (kind, landing) = match self.kind {
            BattleKind::Assault => (0, 0),
            BattleKind::Pursuit => (1, 0),
            BattleKind::Landing(n) => (2, n),
        };
        h.write_u8(kind);
        h.write_u32(landing);
        h.write_u32(self.from);
        h.write_u32(self.into);
        for x in [self.a, self.b, self.attacker, self.place, self.nth] {
            h.write_u16(x);
        }
        h.write_u8(self.slot);
        h.write_i64(self.since);
        h.write_u16(self.weeks);
        h.write_u16(self.stalled);
        for x in [self.entered, self.men, self.lost, self.lost_week] {
            h.write_u64(x[0]);
            h.write_u64(x[1]);
        }
        self.km.hash_state(h);
        self.km_week.hash_state(h);
        h.write_len(self.divisions.len());
        for d in &self.divisions {
            h.write_u32(*d);
        }
        h.write_u16(self.winner.unwrap_or(u16::MAX));
        h.write_u8(self.end.map_or(u8::MAX, |e| e as u8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: u32, size: i64) -> Unit {
        Unit {
            id,
            size,
            strength: size,
        }
    }

    fn line(loss: u64, need: i64) -> Line {
        Line {
            loss,
            need,
            who: Vec::new(),
        }
    }

    fn sum(m: &BTreeMap<u32, i64>) -> i64 {
        m.values().sum()
    }

    #[test]
    fn who_is_out_of_the_line_loses_nothing() {
        let units: Vec<Unit> = (1..=6).map(|i| unit(i, 15_000)).collect();
        let mut lines = [line(700, 30_000), line(301, 15_000)];
        let m = take(&units, &mut lines, 0, 1001);
        assert_eq!(sum(&m), 1001);
        // One each first, then the first line fills up.
        assert_eq!(lines[0].who, [1, 3]);
        assert_eq!(lines[1].who, [2]);
        assert_eq!(m, BTreeMap::from([(1, 350), (2, 301), (3, 350)]));
    }

    #[test]
    fn the_most_whole_go_first_and_stay() {
        let mut units: Vec<Unit> = (1..=3).map(|i| unit(i, 15_000)).collect();
        units[2].size = 15_500;
        units[2].strength = 15_500;
        units[0].strength = 9_000;
        let mut lines = [line(100, 15_000)];
        take(&units, &mut lines, 0, 100);
        assert_eq!(lines[0].who, [3]);
        // Worn below the others, it is still the one in the battle.
        units[2].strength = 1_000;
        let m = take(&units, &mut lines, 0, 100);
        assert_eq!(m, BTreeMap::from([(3, 100)]));
    }

    #[test]
    fn past_the_cap_the_next_one_enters() {
        let units: Vec<Unit> = (1..=3).map(|i| unit(i, 10_000)).collect();
        let mut lines = [line(2_000, 10_000)];
        let m = take(&units, &mut lines, 0, 2_000);
        assert_eq!(m, BTreeMap::from([(1, 1_500), (2, 500)]));
        assert_eq!(lines[0].who, [1, 2]);
    }

    /// With every division at the cap the rest is still taken, to the last man.
    #[test]
    fn every_division_at_the_cap_still_adds_up() {
        let units: Vec<Unit> = [15_000, 7_001, 333, 15_000]
            .iter()
            .zip(1..)
            .map(|(&n, i)| unit(i, n))
            .collect();
        let all: i64 = units.iter().map(|u| u.size).sum();
        for total in [1, 3, 5_599, 5_600, 5_601, 20_000, all - 1, all] {
            let mut lines = [line(7, 15_000), line(5, 15_000), line(1, 15_000)];
            let m = take(&units, &mut lines, 2, total);
            assert_eq!(sum(&m), total);
            for u in &units {
                assert!(m.get(&u.id).copied().unwrap_or(0) <= u.size);
            }
        }
    }

    #[test]
    fn one_small_division_holds_every_battle() {
        let units = [unit(9, 800)];
        for total in [1, 13, 120, 121, 800] {
            let mut lines = [line(3, 500), line(3, 500), line(2, 500), line(2, 500)];
            let m = take(&units, &mut lines, 0, total);
            assert_eq!(m, BTreeMap::from([(9, total)]));
            assert!(lines.iter().all(|l| l.who == [9]));
        }
    }

    #[test]
    fn a_loss_on_no_battle_falls_on_all() {
        let units = [unit(1, 10_000), unit(2, 20_000)];
        let m = take(&units, &mut [], 90, 90);
        assert_eq!(m, BTreeMap::from([(1, 30), (2, 60)]));
        assert!(take(&[], &mut [line(5, 5)], 0, 5).is_empty());
    }
}
