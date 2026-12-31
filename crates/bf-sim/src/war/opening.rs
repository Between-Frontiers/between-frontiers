//! The road to the line (switch `march_to_the_line`, docs/war.pt-BR.md, "A viagem até a frente").
//!
//! An army in peace lives where its people do. On the day of the declaration only the part raised
//! in the states that touch the enemy stands on the line; the others come by rail, each state in
//! the weeks of its distance, as the reserve does ([`super::fronts::rail_weeks`]). The same curve
//! holds for the AI, whose men it delays, and for the player, whose contingents each get a week.

use std::collections::{BTreeMap, BTreeSet};

use super::contingents::{CountryContingents, Stand};
use super::crisis::War;
use super::fight::{FightSetup, Fighting};
use super::fronts::{FrontRules, rail_weeks};
use super::theatres::Theatres;
use crate::game::GameWorld;
use laplace_schelling::{Date, Fixed};

/// Weeks after which everyone is there: the longest road of the map takes some fifteen, and one
/// that starts on another front, twice that.
const EVERYONE: u32 = 40;

/// Who arrives when: (weeks still to go, people), one entry a week, in order. Empty where the two
/// countries touch nowhere.
pub type Curve = Vec<(u16, u64)>;

/// The contingent with men on both sides of a cut, and its elements already on the line.
pub type Cut = (u32, Fixed);

/// `men` of a curve that are there already.
pub fn there(curve: &Curve, men: u64) -> u64 {
    let all: u64 = curve.iter().map(|c| c.1).sum();
    if all == 0 {
        return men;
    }
    let here: u64 = curve.iter().filter(|c| c.0 == 0).map(|c| c.1).sum();
    (u128::from(men) * u128::from(here) / u128::from(all)) as u64
}

/// Reads the roads of a week of war.
pub struct Roads<'a> {
    rules: &'a FrontRules,
    setup: &'a FightSetup,
    world: &'a GameWorld,
    fighting: &'a Fighting,
    wars: Vec<&'a War>,
    today: i64,
    by_state: BTreeMap<u16, u32>,
}

impl<'a> Roads<'a> {
    /// `None` with the switch off. `ended` are the wars that no longer count.
    pub fn of(
        setup: &'a FightSetup,
        world: &'a GameWorld,
        fighting: &'a Fighting,
        ended: &[u32],
        today: i64,
    ) -> Option<Self> {
        let rules = setup.opening.as_deref()?;
        let regions = world.econ.regions.iter().enumerate();
        Some(Self {
            rules,
            setup,
            world,
            fighting,
            wars: (world.war.conflicts.wars.iter())
                .filter(|w| !ended.contains(&w.id))
                .collect(),
            today,
            by_state: regions.map(|(i, r)| (r.state, i as u32)).collect(),
        })
    }

    fn owner(&self, s: u16) -> Option<u16> {
        let r = *self.by_state.get(&s)?;
        Some(self.world.econ.regions[r as usize].market)
    }

    fn holder(&self, s: u16) -> Option<u16> {
        let r = *self.by_state.get(&s)?;
        Some((self.fighting).controller(r, self.world.econ.regions[r as usize].market))
    }

    /// The states of `c` that touch `e`: by the border of peace, or by the line where the two
    /// only met in the war.
    pub fn line(&self, c: u16, e: u16) -> Vec<u16> {
        let touching = |of: &dyn Fn(u16) -> Option<u16>| -> Vec<u16> {
            (self.setup.neighbours.iter())
                .filter(|(s, near)| of(**s) == Some(c) && near.iter().any(|n| of(*n) == Some(e)))
                .map(|(s, _)| *s)
                .collect()
        };
        let border = touching(&|s| self.owner(s));
        if border.is_empty() {
            return touching(&|s| self.holder(s));
        }
        border
    }

    /// The enemies of `c`.
    fn enemies(&self, c: u16) -> BTreeSet<u16> {
        (self.wars.iter())
            .flat_map(|w| {
                if w.side_a.contains(&c) {
                    w.side_b.as_slice()
                } else if w.side_b.contains(&c) {
                    w.side_a.as_slice()
                } else {
                    &[]
                }
            })
            .copied()
            .collect()
    }

    /// Weeks `c` and `e` have been at war: since the declaration, or since the later of the two
    /// entered. `None` at peace.
    pub fn at_war(&self, c: u16, e: u16) -> Option<u32> {
        let days = (self.wars.iter())
            .filter(|w| {
                (w.side_a.contains(&c) && w.side_b.contains(&e))
                    || (w.side_a.contains(&e) && w.side_b.contains(&c))
            })
            .map(|w| self.today - Date::new(w.since.0, w.since.1, w.since.2).to_days())
            .max()?;
        let age = (days.max(0) / 7) as u32;
        if self.setup.conduct.is_none() {
            return Some(age);
        }
        let of = |x| self.fighting.support_of(x).map_or(0, |s| s.weeks);
        Some(age.min(of(c)).min(of(e)))
    }

    /// The people of `c` the army of its line with `e` is raised from, by state: the metropole's,
    /// and those on the line itself. Where there are none, every state it has. `of` narrows them.
    fn people(&self, c: u16, line: &[u16], of: &dyn Fn(u16) -> bool) -> Vec<(u16, u64)> {
        let mine = |every: bool| -> Vec<(u16, u64)> {
            (self.world.econ.regions.iter())
                .filter(|r| r.market == c && of(r.state))
                .filter(|r| every || !r.colony || line.contains(&r.state))
                .map(|r| (r.state, r.population().max(0) as u64))
                .collect()
        };
        let home =
            (self.world.econ.regions.iter()).any(|r| r.market == c && !r.colony && of(r.state));
        mine(!home)
    }

    fn weeks(&self, from: &[u16], to: &[u16]) -> u32 {
        u32::from(rail_weeks(self.rules, &self.setup.centre_km, from, to))
    }

    fn curve_of(&self, people: &[(u16, u64)], gone: u32, week: &dyn Fn(u16) -> u32) -> Curve {
        let mut by: BTreeMap<u16, u64> = BTreeMap::new();
        for &(s, n) in people {
            let left = week(s).saturating_sub(gone).min(u32::from(u16::MAX - 1));
            *by.entry(left as u16).or_default() += n;
        }
        by.into_iter().collect()
    }

    /// The whole army of `c` on its way to the line with `e`, `gone` weeks into their war. Those
    /// who had reached the line of an older war leave from there.
    pub fn army(&self, c: u16, e: u16, gone: u32) -> Curve {
        let to = self.line(c, e);
        if to.is_empty() {
            return Curve::new();
        }
        let older = (self.enemies(c).into_iter())
            .filter(|x| *x != e)
            .filter_map(|x| Some((self.at_war(c, x)?, x)))
            .filter(|(w, _)| *w > gone)
            .max_by_key(|(w, x)| (*w, std::cmp::Reverse(*x)))
            .map(|(w, x)| (w - gone, self.line(c, x)))
            .filter(|(_, line)| !line.is_empty())
            .map(|(w, line)| (w, self.weeks(&line, &to), line));
        let week = |s: u16| match &older {
            Some((w, across, line)) if line.contains(&s) || self.weeks(&[s], line) <= *w => *across,
            _ if to.contains(&s) => 0,
            _ => self.weeks(&[s], &to),
        };
        self.curve_of(&self.people(c, &to, &|_| true), gone, &week)
    }

    /// The army of `c` in theatre `t` on its way to the line with `e`: the player's, whose
    /// contingents say by themselves which are on another front.
    pub fn theatre(&self, theatres: &Theatres, c: u16, e: u16, t: u8, gone: u32) -> Curve {
        let to: Vec<u16> = (self.line(c, e).into_iter())
            .filter(|s| theatres.of(*s) == Some(t))
            .collect();
        if to.is_empty() {
            return Curve::new();
        }
        let week = |s: u16| {
            if to.contains(&s) {
                0
            } else {
                self.weeks(&[s], &to)
            }
        };
        let people = self.people(c, &to, &|s| theatres.of(s) == Some(t));
        self.curve_of(&people, gone, &week)
    }

    /// Those of `c` still on their way to the line with `e`; `None` once the war is old, and in
    /// the war of a colony, whose men live where they fight.
    pub fn on_the_way(&self, c: u16, e: u16) -> Option<Curve> {
        let colonial = (self.world.war.colonial.iter())
            .any(|k| !k.peace && ((k.owner, k.colony) == (c, e) || (k.owner, k.colony) == (e, c)));
        (self.at_war(c, e))
            .filter(|gone| !colonial && *gone < EVERYONE)
            .map(|gone| self.army(c, e, gone))
    }
}

/// The week each contingent of `ids` reaches a front that opens, by `curve`: in the order of
/// their numbers, each comes with the men of the middle of its place in the army. The first cut
/// falls where the guard of the border ends: `(id, elements)` is the contingent that has men on
/// both sides of it, and how many are on the line already.
pub fn plan(cc: &CountryContingents, ids: &[u32], curve: &Curve) -> (Vec<(u32, u16)>, Option<Cut>) {
    let people: i128 = curve.iter().map(|c| i128::from(c.1)).sum();
    let size = |id: u32| cc.get(id).map_or(0, |c| i128::from(c.elements().raw()));
    let all: i128 = ids.iter().map(|id| size(*id)).sum();
    if people == 0 || all == 0 {
        return (ids.iter().map(|id| (*id, 0)).collect(), None);
    }
    let guard: i128 = (curve.iter().filter(|c| c.0 == 0))
        .map(|c| i128::from(c.1))
        .sum::<i128>()
        * all
        / people;
    let mut cut = None;
    let mut at = 0i128;
    let mut out = Vec::with_capacity(ids.len());
    // One the cut splits goes on as the rest of it: past the guard.
    let least = i128::from(Fixed::from_ratio(1, 10).raw());
    let later = curve.iter().find(|c| c.0 > 0).map_or(0, |c| c.0);
    for &id in ids {
        let n = size(id);
        let (from, to) = (at, at + n);
        at = to;
        let mut middle = from + n / 2;
        let mut guards = to <= guard;
        if from < guard && guard < to {
            if guard - from < least {
                middle = (guard + to) / 2;
            } else if to - guard < least {
                guards = true;
            } else {
                cut = Some((id, Fixed::from_raw((guard - from) as i64)));
                middle = (guard + to) / 2;
            }
        }
        if guards {
            out.push((id, 0));
            continue;
        }
        let mut sum = 0i128;
        let week = (curve.iter())
            .find(|c| {
                sum += i128::from(c.1);
                sum * all >= middle * people
            })
            .map_or(later, |c| c.0.max(later));
        out.push((id, week));
    }
    (out, cut)
}

/// What a declaration finds on the border and what is on its way, told before it is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forecast {
    /// Men on the line on the first day.
    pub here: u64,
    /// (weeks, men) of those on their way, in order.
    pub coming: Vec<(u16, u64)>,
    /// The player's men on other fronts, whom nobody sends.
    pub elsewhere: u64,
    /// The enemy's men on the line on the first day.
    pub enemy: u64,
}

impl Forecast {
    pub fn on_the_way(&self) -> u64 {
        self.coming.iter().map(|c| c.1).sum()
    }

    /// Weeks until the last of them.
    pub fn last(&self) -> u16 {
        self.coming.last().map_or(0, |c| c.0)
    }
}

/// What `me` would have on the line with `enemy` if the war began today, `men` being what each
/// side has under arms on land. `None` with the switch off or where the two do not touch.
pub fn forecast(
    setup: &FightSetup,
    world: &GameWorld,
    today: i64,
    (me, men): (u16, u64),
    (enemy, theirs): (u16, u64),
) -> Option<Forecast> {
    let roads = Roads::of(setup, world, &world.war.fighting, &[], today)?;
    if roads.line(me, enemy).is_empty() {
        return None;
    }
    let spread = |c: u16, e: u16, men: u64| -> Vec<(u16, u64)> {
        let curve = roads.army(c, e, 0);
        let all: u64 = curve.iter().map(|x| x.1).sum::<u64>().max(1);
        let here = |n: u64| (u128::from(men) * u128::from(n) / u128::from(all)) as u64;
        let mut before = 0u64;
        (curve.iter())
            .map(|(w, n)| {
                let from = here(before);
                before += n;
                (*w, here(before) - from)
            })
            .collect()
    };
    let mut elsewhere = 0u64;
    let mine: Vec<(u16, u64)> = match world.contingents.of(me).zip(setup.theatres.as_deref()) {
        None => {
            // The army is shared by the stretches of its lines, one war with the other.
            let men = share_of_line(&roads, me, enemy, men);
            spread(me, enemy, men)
        }
        Some((cc, theatres)) => {
            let all = cc.list.iter().map(|c| c.elements()).sum::<Fixed>();
            let men_of = |n: Fixed| -> u64 {
                (i128::from(men) * i128::from(n.raw()) / i128::from(all.raw().max(1))) as u64
            };
            let mut by: BTreeMap<u16, u64> = BTreeMap::new();
            let line: BTreeSet<u8> = (roads.line(me, enemy).iter())
                .filter_map(|s| theatres.of(*s))
                .collect();
            for t in line {
                let ids: Vec<u32> = (cc.list.iter())
                    .filter(|c| c.theatre == t && c.transit == 0 && c.stand == Stand::Theatre)
                    .map(|c| c.id)
                    .collect();
                let (weeks, cut) = plan(cc, &ids, &roads.theatre(theatres, me, enemy, t, 0));
                for (id, w) in weeks {
                    let n = cc.get(id).map_or(Fixed::ZERO, |c| c.elements());
                    let guard = cut.filter(|c| c.0 == id).map_or(Fixed::ZERO, |c| c.1);
                    *by.entry(0).or_default() += men_of(guard);
                    *by.entry(w).or_default() += men_of(n - guard);
                }
                elsewhere += (cc.list.iter())
                    .filter(|c| c.theatre == t && matches!(c.stand, Stand::Front(_)))
                    .map(|c| men_of(c.elements()))
                    .sum::<u64>();
            }
            by.into_iter().collect()
        }
    };
    let theirs = share_of_line(&roads, enemy, me, theirs);
    let of = |v: &[(u16, u64)]| v.iter().filter(|c| c.0 == 0).map(|c| c.1).sum();
    Some(Forecast {
        here: of(&mine),
        coming: mine.into_iter().filter(|c| c.0 > 0 && c.1 > 0).collect(),
        elsewhere,
        enemy: of(&spread(enemy, me, theirs)),
    })
}

/// The part of `men` of `c` that goes to the line with `e` once they fight: by the stretches of
/// that line among all of its lines, as the week of war shares them.
fn share_of_line(roads: &Roads, c: u16, e: u16, men: u64) -> u64 {
    let stretches = |x: u16| -> u64 {
        (roads.setup.neighbours.iter())
            .filter(|(s, _)| roads.holder(**s) == Some(c))
            .flat_map(|(_, near)| near)
            .filter(|n| roads.holder(**n) == Some(x))
            .count() as u64
    };
    let here = stretches(e);
    let others: u64 = (roads.enemies(c).into_iter())
        .filter(|x| *x != e)
        .map(stretches)
        .sum();
    if here == 0 {
        return men;
    }
    (u128::from(men) * u128::from(here) / u128::from(here + others)) as u64
}
