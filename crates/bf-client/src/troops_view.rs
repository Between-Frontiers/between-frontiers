//! What the troops' screen shows, worked out from the player's fronts and contingents
//! ([`FrontsView`]) and the war's week ([`WarView`]): the places men stand in, the one that needs
//! the player first; the contingents of a place in groups alike; and what an order does to each
//! place it touches, before it is given. Nothing here decides anything: the men are the
//! simulation's, and the journeys are asked of it (`crate::troops_plan`).

use std::collections::{BTreeMap, BTreeSet};

use bf_sim::war::contingents::{Contingent, Stand};
use bf_sim::war::fronts::Place;

use crate::fronts_view::{Arrival, DivisionRow, FrontRow, FrontsView};
use crate::war_view::WarView;

/// Where men stand, or are wanted.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Spot {
    /// The line against this enemy that no front covers.
    Gap(String),
    Front(u32),
    /// Stationed in the theatre of this number.
    Theatre(u8),
    Reserve,
    Idle,
}

impl Spot {
    /// The place an order names; `None` for a theatre, which takes another order, and for a line
    /// with no front, which takes none.
    pub fn place(&self) -> Option<Place> {
        match self {
            Self::Front(f) => Some(Place::Front(*f)),
            Self::Reserve => Some(Place::Reserve),
            Self::Idle => Some(Place::Idle),
            Self::Gap(_) | Self::Theatre(_) => None,
        }
    }

    pub fn of(stand: Stand, theatre: u8) -> Self {
        match stand {
            Stand::Front(f) => Self::Front(f),
            Stand::Theatre => Self::Theatre(theatre),
            Stand::Reserve => Self::Reserve,
            Stand::Idle => Self::Idle,
        }
    }
}

/// How the men on a line stand to its length, by the simulation's own rule
/// (`war::calc::density_speed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Density {
    /// Under a full line: an enemy that breaks in runs faster.
    Thin,
    Enough,
    /// Past what holds an enemy back: more men no longer slow it.
    Crowded,
}

/// What a place asks of the player, the most pressing first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sign {
    Uncovered,
    Empty,
    /// The front has no line left: what it had to take is taken.
    Over,
    LostGround {
        /// The reserve sent men there.
        reinforced: bool,
    },
    Fewer,
    Crowded,
    BelowGoal,
}

/// A contingent, or a division.
#[derive(Clone, Debug)]
pub struct Unit<'a> {
    pub row: &'a DivisionRow,
    /// Where it stands; on its way, where to.
    pub at: Spot,
    /// Where it was sent from, while its men have not left.
    pub from: Option<Spot>,
    /// 0 to 1.
    pub cohesion: f64,
    pub pinned: bool,
}

impl Unit<'_> {
    /// Whether it takes an order now.
    pub fn free(&self) -> bool {
        !self.row.under_way
    }
}

/// A place and what is known of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub at: Spot,
    /// Men there, and how many contingents.
    pub men: u64,
    pub n: usize,
    pub coming: u64,
    /// When the first of those on their way arrives.
    pub next: Option<Arrival>,
    /// The enemy's men across the line, as the war's week read them.
    pub enemy: Option<u64>,
    pub km: f64,
    pub density: Option<Density>,
    pub sign: Option<Sign>,
    pub goal: Option<Goal>,
}

/// The goal of a theatre, in men.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Goal {
    pub asked: u32,
    pub missing: u32,
}

/// Contingents alike.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Alike {
    Kind {
        unit: String,
        generation: u8,
        size: Size,
    },
    Mixed(Size),
    /// The player named it: it stands alone.
    Named(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Size {
    /// 20 thousand men or more.
    Large,
    /// 10 to 19 thousand.
    Middle,
    /// Up to 9 thousand.
    Small,
}

impl Size {
    /// By the thousands the screen shows.
    fn of(men: u64) -> Self {
        match (men + 500) / 1000 {
            20.. => Self::Large,
            10..20 => Self::Middle,
            _ => Self::Small,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub alike: Alike,
    /// In the order they are chosen: the most cohesion first.
    pub ids: Vec<u32>,
    pub men: u64,
    /// The mean and the least, 0 to 1.
    pub cohesion: (f64, f64),
}

/// What an order does to a place it touches.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub at: Spot,
    pub now: u64,
    /// With those already on their way.
    pub coming: u64,
    /// After the order.
    pub after: u64,
    pub enemy: Option<u64>,
}

impl Change {
    /// Whether the order leaves a front with nobody, or with fewer men than the enemy where it
    /// had more.
    pub fn alarm(&self) -> bool {
        let front = matches!(self.at, Spot::Front(_));
        let fewer = |men: u64| self.enemy.is_some_and(|e| men < e);
        front && self.after < self.coming && (self.after == 0 || fewer(self.after))
    }

    pub fn empties(&self) -> bool {
        matches!(self.at, Spot::Front(_)) && self.after == 0 && self.coming > 0
    }
}

/// The contingent of each row, in the same order.
fn contingents(v: &FrontsView) -> impl Iterator<Item = (&DivisionRow, Option<&Contingent>)> {
    let of = |i: usize| v.contingents.as_ref()?.list.get(i);
    v.divisions
        .iter()
        .enumerate()
        .map(move |(i, d)| (d, of(i).filter(|c| c.id == d.id)))
}

pub fn units(v: &FrontsView) -> Vec<Unit<'_>> {
    contingents(v)
        .map(|(row, c)| {
            let theatre = c.map_or(0, |c| c.march.map_or(c.theatre, |m| m.to));
            Unit {
                row,
                at: Spot::of(row.place, theatre),
                from: (row.moving() && !row.under_way).then(|| row.came_from()),
                cohesion: c.map_or(1.0, |c| c.cohesion.to_f64_lossy()),
                pinned: c.is_some_and(|c| c.pinned),
            }
        })
        .collect()
}

/// The enemy's men across the states of `f`; `None` until a week was fought there.
pub fn enemy_men(war: Option<&WarView>, f: &FrontRow) -> Option<u64> {
    let segments = war?.wars.iter().flat_map(|w| &w.fronts);
    let mut men = None;
    for s in segments.flat_map(|x| &x.segments) {
        if f.states.contains(&s.ours) {
            *men.get_or_insert(0.0) += s.men[1];
        }
    }
    men.map(|m: f64| m.round().max(0.0) as u64)
        .filter(|m| *m > 0)
}

/// The km the line of `f` moved in the last week, back when below zero.
fn moved(war: Option<&WarView>, f: &FrontRow) -> f64 {
    let segments = war.into_iter().flat_map(|w| &w.wars);
    let segments = segments.flat_map(|w| &w.fronts).flat_map(|x| &x.segments);
    segments
        .filter(|s| f.states.contains(&s.ours))
        .map(|s| s.advance_km)
        .sum()
}

pub fn density(per_km: f64, full: f64, dense: f64) -> Option<Density> {
    (full > 0.0).then_some(if per_km < full {
        Density::Thin
    } else if dense > 0.0 && per_km > dense {
        Density::Crowded
    } else {
        Density::Enough
    })
}

/// Every place: those that ask something of the player first, then the fronts, the theatres, the
/// reserve and those sent nowhere.
pub fn cards(v: &FrontsView, war: Option<&WarView>) -> Vec<Card> {
    let units = units(v);
    let mut spots: BTreeSet<Spot> = units.iter().map(|u| u.at.clone()).collect();
    // One under way still leaves its theatre behind it.
    spots.extend(v.fronts.iter().map(|f| Spot::Front(f.id)));
    if !v.fronts.is_empty() {
        spots.insert(Spot::Reserve);
    }
    let mut open: BTreeMap<&str, f64> = BTreeMap::new();
    for l in v.line.iter().filter(|l| l.front.is_none()) {
        if let Some(e) = l.enemies.first() {
            *open.entry(e).or_default() += l.km;
        }
    }
    spots.extend(open.keys().map(|e| Spot::Gap((*e).to_owned())));
    let goals = (v.contingents.as_ref()).map_or_else(Vec::new, |cc| cc.goals());
    spots.extend(goals.iter().map(|g| Spot::Theatre(g.theatre)));
    let mut out: Vec<Card> = (spots.into_iter())
        .map(|at| {
            let here = || units.iter().filter(|u| u.at == at);
            let men = |moving: bool| -> u64 {
                let of = here().filter(|u| u.row.moving() == moving);
                of.map(|u| u.row.men).sum()
            };
            let front = match &at {
                Spot::Front(id) => v.front(*id),
                _ => None,
            };
            let km = match &at {
                Spot::Gap(e) => open.get(e.as_str()).copied().unwrap_or_default(),
                _ => front.map_or(0.0, |f| f.km),
            };
            let goal = goals.iter().find(|g| at == Spot::Theatre(g.theatre));
            let goal = goal.map(|g| {
                let thousands = |x: laplace_schelling::Fixed| (x.to_f64_lossy() * 1000.0).round();
                Goal {
                    asked: thousands(g.asked).max(0.0) as u32,
                    missing: thousands(g.want - g.there - g.coming).max(0.0) as u32,
                }
            });
            let mut card = Card {
                men: men(false),
                n: here().filter(|u| !u.row.moving()).count(),
                coming: men(true),
                next: first(here().map(|u| u.row.arrival)),
                enemy: front.and_then(|f| enemy_men(war, f)),
                km,
                density: None,
                sign: None,
                goal,
                at,
            };
            if card.km > 0.0 && card.men > 0 && front.is_some() {
                let [full, dense] = war.map_or([0.0; 2], |w| [w.full_line_men_km, w.dense_men_km]);
                card.density = density(card.men as f64 / card.km, full, dense);
            }
            card.sign = sign(v, war, &card, front);
            card
        })
        .collect();
    out.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.at.cmp(&b.at)));
    out
}

fn rank(c: &Card) -> (bool, Option<Sign>) {
    (c.sign.is_none(), c.sign)
}

/// The earliest of those on their way; the ones with no date come after all that have one.
fn first(all: impl Iterator<Item = Arrival>) -> Option<Arrival> {
    all.filter(|a| *a != Arrival::There)
        .min_by_key(|a| match a {
            Arrival::In { weeks, .. } => (0, *weeks),
            Arrival::Undated => (1, 0),
            _ => (2, 0),
        })
}

fn sign(v: &FrontsView, war: Option<&WarView>, c: &Card, front: Option<&FrontRow>) -> Option<Sign> {
    if matches!(c.at, Spot::Gap(_)) {
        return Some(Sign::Uncovered);
    }
    let Some(f) = front else {
        // A whole contingent short, or all of a small goal: less than that comes and goes.
        let step = v.contingents.as_ref().map_or(0, |cc| cc.size * 1000);
        let short = c.goal.filter(|g| g.missing > 0)?;
        return (short.missing >= step.min(short.asked)).then_some(Sign::BelowGoal);
    };
    if f.states.is_empty() {
        return Some(Sign::Over);
    }
    if c.men == 0 {
        return Some(Sign::Empty);
    }
    let reinforced = v.reinforced == Some(f.id);
    if reinforced || moved(war, f) < -0.5 {
        return Some(Sign::LostGround { reinforced });
    }
    if c.enemy.is_some_and(|e| c.men < e) {
        return Some(Sign::Fewer);
    }
    (c.density == Some(Density::Crowded)).then_some(Sign::Crowded)
}

/// Those that stand at `at` in groups alike, the largest first; those named come before.
pub fn groups(units: &[Unit<'_>], at: &Spot) -> Vec<Group> {
    let mut by: BTreeMap<Alike, Vec<&Unit<'_>>> = BTreeMap::new();
    for u in units.iter().filter(|u| u.at == *at && !u.row.moving()) {
        let size = Size::of(u.row.men);
        let alike = if u.row.name.is_some() {
            Alike::Named(u.row.id)
        } else if u.row.mixed {
            Alike::Mixed(size)
        } else {
            Alike::Kind {
                unit: u.row.unit.clone(),
                generation: u.row.generation,
                size,
            }
        };
        by.entry(alike).or_default().push(u);
    }
    let mut out: Vec<Group> = (by.into_iter())
        .map(|(alike, mut list)| {
            list.sort_by(|a, b| {
                (b.cohesion.total_cmp(&a.cohesion))
                    .then(b.row.men.cmp(&a.row.men))
                    .then(a.row.id.cmp(&b.row.id))
            });
            let men: u64 = list.iter().map(|u| u.row.men).sum();
            let sum: f64 = list.iter().map(|u| u.cohesion).sum();
            Group {
                alike,
                men,
                cohesion: (
                    sum / list.len() as f64,
                    list.last().map_or(1.0, |u| u.cohesion),
                ),
                ids: list.iter().map(|u| u.row.id).collect(),
            }
        })
        .collect();
    let named = |g: &Group| matches!(g.alike, Alike::Named(_));
    out.sort_by(|a, b| {
        (named(b).cmp(&named(a)))
            .then(b.men.cmp(&a.men))
            .then(a.alike.cmp(&b.alike))
    });
    out
}

/// What sending `ids` to `to` does: the place they go to first, then each they leave.
pub fn changes(
    v: &FrontsView,
    war: Option<&WarView>,
    ids: &BTreeSet<u32>,
    to: &Spot,
) -> Vec<Change> {
    let units = units(v);
    let going = |u: &&Unit<'_>| ids.contains(&u.row.id) && u.free() && u.at != *to;
    let sent: u64 = units.iter().filter(going).map(|u| u.row.men).sum();
    let left: BTreeSet<&Spot> = units.iter().filter(going).map(|u| &u.at).collect();
    let change = |at: &Spot| {
        let here = |u: &&Unit<'_>| u.at == *at;
        let men = |ready: bool| -> u64 {
            let of = units
                .iter()
                .filter(here)
                .filter(|u| !ready || !u.row.moving());
            of.map(|u| u.row.men).sum()
        };
        let gone: u64 = (units.iter().filter(here).filter(going))
            .map(|u| u.row.men)
            .sum();
        let coming = men(false);
        let front = match at {
            Spot::Front(id) => v.front(*id),
            _ => None,
        };
        Change {
            at: at.clone(),
            now: men(true),
            coming,
            after: if at == to {
                coming + sent
            } else {
                coming - gone
            },
            enemy: front.and_then(|f| enemy_men(war, f)),
        }
    };
    std::iter::once(to).chain(left).map(change).collect()
}

/// How many contingents of the reserve go each week to where ground is lost: today, and with the
/// order given. `None` where the order does not touch it.
pub fn reserve_a_week(v: &FrontsView, ids: &BTreeSet<u32>, to: &Spot) -> Option<[usize; 2]> {
    let units = units(v);
    let ready = |u: &&Unit<'_>| u.at == Spot::Reserve && !u.row.moving();
    let now = units.iter().filter(ready).count();
    let going = units
        .iter()
        .filter(|u| ids.contains(&u.row.id) && u.free() && u.at != *to);
    let (mut after, mut touched) = (now, false);
    for u in going {
        if ready(&u) {
            after -= 1;
            touched = true;
        } else if *to == Spot::Reserve {
            after += 1;
            touched = true;
        }
    }
    let step = |n: usize| (n * v.reserve_step as usize).div_ceil(1000);
    touched.then(|| [step(now), step(after)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u32, men: u64, place: Stand) -> DivisionRow {
        DivisionRow::sample(id, men, place)
    }

    fn view(rows: Vec<DivisionRow>, fronts: &[(u32, f64)]) -> FrontsView {
        let mut v = FrontsView::sample(rows);
        v.fronts = fronts
            .iter()
            .map(|(id, km)| FrontRow::sample(*id, "URY", *km))
            .collect();
        v
    }

    #[test]
    fn what_asks_most_comes_first() {
        let rows = vec![
            row(0, 9000, Stand::Front(1)),
            row(1, 9000, Stand::Reserve),
            row(2, 9000, Stand::Reserve),
        ];
        let mut v = view(rows, &[(1, 100.0), (2, 50.0)]);
        v.line = vec![crate::fronts_view::LineState {
            state: 9,
            enemies: vec!["URY".into()],
            front: None,
            km: 64.0,
        }];
        let list = cards(&v, None);
        let at: Vec<&Spot> = list.iter().map(|c| &c.at).collect();
        let gap = Spot::Gap("URY".into());
        assert_eq!(at, [&gap, &Spot::Front(2), &Spot::Front(1), &Spot::Reserve]);
        assert_eq!(list[0].km, 64.0);
        assert_eq!(list[1].sign, Some(Sign::Empty));
        assert_eq!((list[3].men, list[3].n), (18_000, 2));
    }

    #[test]
    fn alike_stand_together_and_the_named_alone() {
        let mut rows: Vec<DivisionRow> = (0..6).map(|i| row(i, 15_000, Stand::Reserve)).collect();
        rows[4].men = 4_000;
        rows[5].name = Some("Os Pracinhas".into());
        let v = view(rows, &[]);
        let list = groups(&units(&v), &Spot::Reserve);
        let shape: Vec<(bool, usize)> = (list.iter())
            .map(|g| (matches!(g.alike, Alike::Named(_)), g.ids.len()))
            .collect();
        assert_eq!(shape, [(true, 1), (false, 4), (false, 1)]);
    }

    #[test]
    fn an_order_says_what_it_leaves() {
        let mut rows = vec![
            row(0, 10_000, Stand::Front(1)),
            row(1, 10_000, Stand::Front(1)),
            row(2, 10_000, Stand::Reserve),
        ];
        rows[1].arrival = Arrival::In {
            weeks: 2,
            by_sea: false,
        };
        let v = view(rows, &[(1, 10.0), (2, 10.0)]);
        let ids = BTreeSet::from([0, 1]);
        let to = Spot::Front(2);
        let list = changes(&v, None, &ids, &to);
        assert_eq!(list[0].after, 20_000);
        assert_eq!(
            (list[1].now, list[1].coming, list[1].after),
            (10_000, 20_000, 0)
        );
        assert!(list[1].alarm() && list[1].empties() && !list[0].alarm());
        // Sent where it already is, nothing changes.
        let same = changes(&v, None, &BTreeSet::from([0]), &Spot::Front(1));
        assert_eq!(same.len(), 1);
        assert_eq!(same[0].coming, same[0].after);
    }

    #[test]
    fn half_of_the_reserve_goes_each_week() {
        let rows: Vec<DivisionRow> = (0..5).map(|i| row(i, 9000, Stand::Reserve)).collect();
        let v = view(rows, &[(1, 10.0)]);
        let to = Spot::Front(1);
        let two = BTreeSet::from([0, 1]);
        assert_eq!(reserve_a_week(&v, &two, &to), Some([3, 2]));
        assert_eq!(reserve_a_week(&v, &two, &Spot::Reserve), None);
    }

    #[test]
    fn the_density_follows_the_rule() {
        let of = |x| density(x, 600.0, 1897.0);
        assert_eq!(of(300.0), Some(Density::Thin));
        assert_eq!(of(600.0), Some(Density::Enough));
        assert_eq!(of(2000.0), Some(Density::Crowded));
        assert_eq!(density(300.0, 0.0, 0.0), None);
    }
}
