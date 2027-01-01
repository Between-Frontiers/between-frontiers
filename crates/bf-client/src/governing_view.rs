//! What the Government folder reads beside the laws ([`crate::laws_view`]): the sum behind the
//! legitimacy, how many people each movement mobilizes, where the weight of an interest group comes
//! from, who heads the government and which groups it rests on.
//!
//! The simulation measures the movements and the legitimacy once a year, on 1 January
//! (`bf_sim::polity`). The parts of the sum are read as they stood that day where the game keeps
//! them. The movements are counted with today's people and laws: what that changed since the measure
//! is a part of its own, so that the rows, their total and the legitimacy always close.

use bf_sim::characters::HEAD_LEGITIMACY;
use bf_sim::decrees::DecreesSetup;
use bf_sim::econ::prof::P;
use bf_sim::game::{GameWorld, Rules};
use bf_sim::house::HouseSetup;
use bf_sim::monuments;
use bf_sim::politics::{Among, Bound, GoalRef, INDICATORS, Measure, Politics, Scope, effect_index};
use laplace_schelling::calendar::Date;

type Day = (i32, u8, u8);

/// What each per mille mobilized takes from the legitimacy: the simulation's `LEGITIMACY_LOSS`,
/// which it keeps to itself. The test below holds the two together.
const LEGITIMACY_LOSS: i32 = 3;

/// Consent with nothing against it, per mille.
const WHOLE: i32 = 1000;

/// The people a movement brings to the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mobilized {
    pub kind: u16,
    /// Per mille of the people it could draw from: the metropole, or the colonies.
    pub share: i32,
    /// What it takes from the legitimacy, per mille.
    pub cost: i32,
    /// The movement against the war moves by the week: it costs this only on the next 1 January.
    pub weekly: bool,
}

/// Who heads the government.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub name: String,
    pub since: Option<Day>,
    /// The day the office began in history.
    pub history: Option<Date>,
    /// The year from whose January the office adds to the legitimacy, when it does not yet.
    pub adds_from: Option<i32>,
}

/// The groups the government rests on (`who_governs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cabinet {
    pub groups: Vec<u16>,
    pub since: Date,
    /// What the laws changed since then gave each interest group, from −1000 to 1000.
    pub moved: Vec<i32>,
}

/// Where the weight of an interest group comes from, per mille of the metropole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weight {
    pub people: i32,
    pub income: i32,
}

/// The rule of the civil war (`war::civil`) in a country with rebels to rise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Civil {
    /// At or under this legitimacy, per mille, it may start.
    pub at: i32,
    /// The support it asks of its movement, per mille.
    pub mark: i32,
    pub movement: usize,
    /// The form of government the rebels want: a country that has it does not fight for it.
    pub regime: u16,
    /// The support of the movement now, per mille.
    pub support: i32,
}

impl Civil {
    /// Whether the movement has the support the war asks for.
    pub fn backed(&self) -> bool {
        self.support >= self.mark
    }
}

/// What a low legitimacy feeds: the movement for another form of government grows while the
/// legitimacy is at most `legitimacy` and the unemployment among those it draws at least
/// `unemployment`, per mille, as its cause in the catalogue says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unrest {
    pub legitimacy: i32,
    pub unemployment: i32,
}

/// The government of the player's country. A part is `None` where its rule is off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    /// The year whose 1 January the legitimacy is of.
    pub year: i32,
    pub legitimacy: i32,
    pub head_adds: Option<i32>,
    pub monuments: Option<i32>,
    /// What the interest groups made of the state's levels sold in the year before.
    pub sales: i32,
    /// Lost to the answer to the last strike.
    pub strike: Option<i32>,
    /// Taken by the decree in force and by those overturned (`rule_by_decree`): it counts from the
    /// day of the decree, not from the next measure.
    pub decree: Option<i32>,
    /// The part of `decree` the measure already counted.
    pub decree_then: i32,
    /// Taken by the promises the government broke (`laws_need_votes`), from the day each broke.
    pub broken: i32,
    /// The part of `broken` the measure already counted.
    pub broken_then: i32,
    /// Taken by the movements without an answer: the sum of their rows.
    pub movements: i32,
    pub civil: Option<Civil>,
    pub unrest: Option<Unrest>,
    /// Whether the game has heads of government: a country may still have none it knows.
    pub heads: bool,
    pub mobilized: Vec<Mobilized>,
    pub head: Option<Head>,
    pub cabinet: Option<Cabinet>,
    pub weights: Vec<Weight>,
    /// Adults with a vote, per mille.
    pub franchise: i32,
    /// The leader of each interest group.
    pub leaders: Vec<Option<String>>,
}

impl Board {
    /// `None` before the first measure, or without the politics data.
    pub fn read(world: &GameWorld, rules: &Rules, tag: &str, date: Date) -> Option<Self> {
        let p = rules.politics.as_deref()?;
        let c = world.countries.iter().position(|(_, c)| c.tag == tag)?;
        let s = &world.politics;
        if s.clout(c).iter().all(|&v| v == 0) {
            return None;
        }
        let year = date.year;
        let mobilized = mobilized(world, p, c, rules.switches.legitimacy_at_home);
        // Nothing to say in a country whose heads of government the game does not know.
        let known = crate::characters_view::heads_of(tag).next().is_some();
        let head_adds = (rules.characters.is_some() && known).then(|| {
            let seated = january_head(world, tag, year);
            seated.map_or(0, |_| HEAD_LEGITIMACY)
        });
        let built = (rules.monuments.is_some()).then(|| january_monuments(world, c, year));
        let strike =
            (rules.strikes.as_deref()).map(|r| january_strike(world, c, date, &r.rules.answers));
        let decrees = rules.decrees.as_deref();
        let house = rules.bills.as_deref().and_then(|b| b.house.as_ref());
        let (broken, broken_then) = house.map_or((0, 0), |h| broken(world, h, c, date));
        let yearly = mobilized.iter().filter(|m| !m.weekly);
        let movements = yearly.map(|m| m.cost).sum();
        let civil = (rules.fight.as_deref())
            .and_then(|f| f.colonial.as_deref())
            .and_then(|c| c.civil.as_deref());
        Some(Self {
            year,
            legitimacy: i32::from(s.legitimacy(c)),
            head_adds,
            monuments: built,
            sales: bf_sim::econ::state_sales::reaction(p, world, c, year - 1),
            strike,
            decree: decrees.map(|d| d.dent(&world.decrees, c)),
            decree_then: decrees.map_or(0, |d| january_decree(world, d, c, date)),
            broken,
            broken_then,
            movements,
            civil: civil
                .filter(|s| s.any.is_some() || s.rebels_of(tag).is_some())
                .map(|s| Civil {
                    at: i32::from(s.rules.legitimacy_max),
                    mark: i32::from(s.rules.mark),
                    movement: s.movement,
                    regime: s.regime,
                    support: i32::from(bf_sim::war::civil::support(s, world, c as u16)),
                }),
            unrest: unrest(world, p, c),
            heads: rules.characters.is_some(),
            mobilized,
            head: head(world, rules, c, year),
            cabinet: cabinet(world, p, c),
            weights: weights(world, p, c),
            franchise: effect_index("franchise")
                .map_or(0, |e| p.effects(s.laws_in_force(c), Scope::Metropole)[e]),
            leaders: (0..p.interest_groups.len())
                .map(|g| {
                    let leader = s.leaders.get(c)?.get(g).copied().flatten()?;
                    crate::characters_view::name_of(leader)
                })
                .collect(),
        })
    }

    pub fn mobilized(&self, kind: usize) -> Option<&Mobilized> {
        self.mobilized.iter().find(|m| usize::from(m.kind) == kind)
    }

    /// Whether the interest group governs.
    pub fn governs(&self, group: usize) -> bool {
        (self.cabinet.as_ref()).is_some_and(|c| c.groups.iter().any(|&g| usize::from(g) == group))
    }
}

impl Board {
    /// What the parts of the legitimacy come to before its ceiling and its floor. What the decrees
    /// took or gave back since the measure moves the figure already cut that day.
    pub fn sum(&self) -> i32 {
        let moved = self.decree.unwrap_or(0) - self.decree_then + self.broken - self.broken_then;
        let measured = self.rows() + moved;
        match moved {
            0 => measured,
            moved => measured.clamp(0, WHOLE) - moved,
        }
    }

    /// The parts, one by one, with nothing cut.
    fn rows(&self) -> i32 {
        WHOLE + self.head_adds.unwrap_or(0) + self.monuments.unwrap_or(0) + self.sales
            - self.strike.unwrap_or(0)
            - self.decree.unwrap_or(0)
            - self.broken
            - self.movements
    }

    /// What the ceiling took from the parts (negative) or the floor gave them.
    pub fn cut(&self) -> i32 {
        self.sum().clamp(0, WHOLE) - self.rows()
    }

    /// What people and laws changed since the measure: the legitimacy less what the parts come to
    /// within its ceiling and its floor.
    pub fn since(&self) -> i32 {
        self.legitimacy - self.sum().clamp(0, WHOLE)
    }

    /// What the head of government is worth once the ceiling has cut the sum.
    pub fn head_worth(&self) -> i32 {
        let within = |v: i32| v.clamp(0, WHOLE);
        within(self.sum()) - within(self.sum() - self.head_adds.unwrap_or(0))
    }
}

/// `shares` as parts of a whole that add up to 1000. The simulation cuts each to the per mille, so
/// they come a few short of it; what is missing goes to those that lost the most. Nothing else is
/// missing: every profession is shared out whole among the groups (`interest_groups.ron`).
pub fn whole(shares: &[u16]) -> Vec<u16> {
    let sum: u32 = shares.iter().map(|&v| u32::from(v)).sum();
    if sum == 0 {
        return shares.to_vec();
    }
    let parts = shares.iter().map(|&v| u32::from(v) * WHOLE as u32);
    let mut out: Vec<u16> = parts.clone().map(|v| (v / sum) as u16).collect();
    let given: u32 = out.iter().map(|&v| u32::from(v)).sum();
    let mut lost: Vec<(u32, usize)> = parts.map(|v| v % sum).zip(0..).collect();
    lost.sort_by_key(|&(v, k)| (std::cmp::Reverse(v), k));
    for &(_, k) in lost.iter().take(WHOLE as usize - given as usize) {
        out[k] += 1;
    }
    out
}

/// The character who headed the government when the legitimacy of `year` was measured.
pub(crate) fn january_head(world: &GameWorld, tag: &str, year: i32) -> Option<usize> {
    let first = (year, 1, 1);
    crate::characters_view::heads_of(tag).find(|&i| {
        world.characters.characters.get(i).is_some_and(|c| {
            c.appeared.is_some_and(|d| d < first) && c.died.is_none_or(|d| d >= first)
        })
    })
}

/// What the monuments added when the legitimacy of `year` was measured: those finished since are
/// out, though `monuments::legitimacy` alone would count them whole.
pub(crate) fn january_monuments(world: &GameWorld, c: usize, year: i32) -> i32 {
    let first = (year, 1, 1);
    let months: i32 = (world.monuments.started.iter())
        .filter_map(|s| {
            let (day, by) = s.finished.filter(|(day, _)| *day < first)?;
            let owner = world.econ.regions.get(s.region as usize)?.market;
            let since = (year - day.0) * 12 + 1 - i32::from(day.1);
            (usize::from(by) == c && owner == by)
                .then(|| (monuments::FADES - since).clamp(0, monuments::FADES))
        })
        .sum();
    (months * monuments::LEGITIMACY / monuments::FADES).min(monuments::MOST)
}

/// What the answer to the last strike cost on 1 January: it wears off by the week, so the weeks
/// since then go back on; an answer given after that day cost nothing yet.
fn january_strike(
    world: &GameWorld,
    c: usize,
    date: Date,
    rules: &bf_sim::strikes::AnswerRules,
) -> i32 {
    let Some((lost, left)) = world.strikes.of(c).map(|u| u.dent) else {
        return 0;
    };
    let whole = i64::from(rules.dent_weeks.max(1));
    let days: i64 = (1..date.month)
        .map(|m| i64::from(Date::days_in_month(date.year, m)))
        .sum::<i64>()
        + i64::from(date.day - 1);
    let then = i64::from(left) + days / 7;
    if left == 0 || then > whole {
        return 0;
    }
    (i64::from(lost) * then / whole) as i32
}

/// What the broken promises take from `c` since the measure of the year, and what that measure
/// counted: one broken later is charged whole on its day.
fn broken(world: &GameWorld, setup: &HouseSetup, c: usize, date: Date) -> (i32, i32) {
    // The last day played: on 1 January the measure is still to come.
    let last = Date::from_days(date.to_days() - 1);
    let first = Date::new(last.year, 1, 1);
    let mut before = world.house.clone();
    before.grudges.retain(|x| x.since <= first);
    let then = before.dent(setup, c, first);
    let later = (world.house.grudges.iter())
        .filter(|x| usize::from(x.country) == c && x.since > first)
        .count() as i32;
    (then + later * i32::from(setup.file.broken.legitimacy), then)
}

/// What the decrees took on the last 1 January: the one that stands if it did that day, and those
/// overturned as they were before the months since faded them. One overturned since then stood that
/// day at half of what it costs now, charged again as it was.
fn january_decree(world: &GameWorld, setup: &DecreesSetup, c: usize, date: Date) -> i32 {
    // The last day played: on 1 January the measure is still to come.
    let last = Date::from_days(date.to_days() - 1);
    let first = Date::new(last.year, 1, 1);
    let state = &world.decrees;
    let standing = state.of(c).filter(|d| d.since <= first);
    let fade = i32::from(setup.file.fade);
    let scars = (state.scars.iter()).filter(|s| usize::from(s.country) == c);
    let faded = scars.map(|s| {
        let (price, left) = (i32::from(s.price), i32::from(s.left));
        let then = left + i32::from(last.month) - 1;
        if then <= fade {
            return price * then / fade;
        }
        let month = i32::from(last.month) - (fade - left);
        let stood = state.rests.iter().any(|r| {
            let since = (world.politics.law_changes(c))
                .filter(|x| x.to == r.law && x.date < r.fell)
                .map(|x| x.date)
                .max();
            usize::from(r.country) == c
                && (r.fell.year, i32::from(r.fell.month)) == (last.year, month)
                && since.is_some_and(|d| d <= first)
        });
        if stood { price / 2 } else { 0 }
    });
    standing.map_or(0, |d| i32::from(d.price)) + faded.sum::<i32>()
}

/// The movement whose cause is a low legitimacy with unemployment, as the catalogue has it. `None`
/// where it cannot grow: the country has the law it asks for, or may not give it yet.
fn unrest(world: &GameWorld, p: &Politics, c: usize) -> Option<Unrest> {
    let laws = world.politics.laws_in_force(c);
    let bound = |cause: &[(Measure, Bound)], of: &str| {
        let mut all = cause.iter();
        let found = all.find(
            |(m, _)| matches!(m, Measure::Indicator(i) if INDICATORS[usize::from(*i)].key == of),
        );
        found.map(|(_, b)| *b)
    };
    p.movements.iter().find_map(|m| {
        let GoalRef::Law(goal) = m.goal else {
            return None;
        };
        if laws.contains(&Some(goal)) || !p.law_open(&world.research, c, usize::from(goal)) {
            return None;
        }
        match (
            bound(&m.cause, "legitimacy")?,
            bound(&m.cause, "unemployment")?,
        ) {
            (Bound::AtMost(legitimacy), Bound::AtLeast(unemployment)) if m.cause.len() == 2 => {
                Some(Unrest {
                    legitimacy,
                    unemployment,
                })
            }
            _ => None,
        }
    })
}

/// `at_home`: the movements of the colonies cost the metropole's legitimacy nothing
/// (`Switches::legitimacy_at_home`).
fn mobilized(world: &GameWorld, p: &Politics, c: usize, at_home: bool) -> Vec<Mobilized> {
    let s = &world.politics;
    let laws = s.laws_in_force(c);
    let mut size = [[0i64; P]; 2];
    for r in world.econ.regions.iter() {
        if usize::from(r.market) == c {
            for (sum, pop) in size[usize::from(r.colony)].iter_mut().zip(&r.pops) {
                *sum += pop.size.max(0);
            }
        }
    }
    s.active_movements(c)
        .filter_map(|(k, m)| {
            let kind = &p.movements[usize::from(k)];
            if kind.goal == GoalRef::Peace {
                let share = i32::from(world.war.antiwar.of(c as u16)?.mobilized);
                return Some((k, share, true));
            }
            let size = match kind.among {
                Among::Everyone => &size[0],
                Among::Colonies => &size[1],
                Among::Targeted => return None,
            };
            if let GoalRef::Law(l) = kind.goal
                && (laws.contains(&Some(l)) || shut(world, p, c, l))
            {
                return None;
            }
            let people: i64 = size.iter().sum();
            let of = |q: usize| match kind.professions.iter().find(|x| usize::from(x.0) == q) {
                Some((_, share)) => i64::from(*share),
                None if kind.professions.is_empty() => 1000,
                None => 0,
            };
            let recruits: i64 = (0..P)
                .map(|q| (i128::from(size[q]) * i128::from(of(q)) / 1000) as i64)
                .sum();
            let share = (i64::from(m.support) * recruits / people.max(1)).clamp(0, 1000);
            Some((k, share as i32, false))
        })
        .map(|(kind, share, weekly)| Mobilized {
            kind,
            share,
            cost: if at_home && p.movements[usize::from(kind)].among == Among::Colonies {
                0
            } else {
                share * LEGITIMACY_LOSS
            },
            weekly,
        })
        .collect()
}

/// Whether the next law on the way to `goal` waits for a technology: nobody can give it yet, and
/// the movement costs nothing. The way is the simulation's: law by law, those aimed at communities
/// left out, and a form of government at once.
fn shut(world: &GameWorld, p: &Politics, c: usize, goal: u16) -> bool {
    let g = usize::from(p.laws[usize::from(goal)].group);
    let group = &p.groups[g];
    let at = |law: Option<u16>| group.laws.iter().position(|&x| Some(x) == law);
    let (Some(from), Some(to)) = (at(world.politics.law_in_force(c, g)), at(Some(goal))) else {
        return false;
    };
    if from == to {
        return false;
    }
    let mut i = to;
    if group.key != bf_sim::politics::GOVERNMENT_GROUP {
        let step = |i: usize| if to > from { i + 1 } else { i - 1 };
        i = step(from);
        while i != to && p.laws[usize::from(group.laws[i])].targeted {
            i = step(i);
        }
    }
    !p.law_open(&world.research, c, usize::from(group.laws[i]))
}

fn head(world: &GameWorld, rules: &Rules, c: usize, year: i32) -> Option<Head> {
    let setup = rules.characters.as_deref()?;
    let i = world.characters.head(c)?;
    let appeared = world.characters.characters.get(i)?.appeared;
    Some(Head {
        name: crate::characters_view::name_of(i as u32)?,
        since: setup.in_office_since(world, i),
        history: crate::characters_view::office_of(i),
        adds_from: appeared.filter(|d| *d >= (year, 1, 1)).map(|_| year + 1),
    })
}

fn cabinet(world: &GameWorld, p: &Politics, c: usize) -> Option<Cabinet> {
    let g = world.governing.countries.get(c)?;
    g.form?;
    Some(Cabinet {
        // The partners of the player's house govern with them.
        groups: bf_sim::house::seated(world, &world.house, c),
        since: g.since,
        moved: (0..p.interest_groups.len())
            .map(|k| world.governing.satisfaction(p, &world.politics, c, k))
            .collect(),
    })
}

fn weights(world: &GameWorld, p: &Politics, c: usize) -> Vec<Weight> {
    let mut size = [0i128; P];
    let mut income = [0i128; P];
    let home = |r: &&bf_sim::econ::state::Region| usize::from(r.market) == c && !r.colony;
    for r in world.econ.regions.iter().filter(home) {
        for (q, pop) in r.pops.iter().enumerate().take(P) {
            size[q] += i128::from(pop.size.max(0));
            income[q] += i128::from(pop.income.raw().max(0));
        }
    }
    let part = |shares: &[(u8, u16)], of: &[i128; P]| -> i32 {
        let whole: i128 = of.iter().sum();
        if whole <= 0 {
            return 0;
        }
        let sum: i128 = (shares.iter())
            .map(|&(q, share)| i128::from(share) * of[usize::from(q)])
            .sum();
        (sum / whole) as i32
    };
    (p.interest_groups.iter())
        .map(|g| Weight {
            people: part(&g.professions, &size),
            income: part(&g.professions, &income),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bf_sim::game::{GameCommand, Session};

    #[test]
    fn the_shares_of_the_groups_add_up() {
        assert_eq!(whole(&[0, 0]), [0, 0]);
        assert_eq!(whole(&[1000]), [1000]);
        for of in [&[333, 333, 333][..], &[504, 489, 0], &[7, 11, 13, 900, 60]] {
            let out = whole(of);
            assert_eq!(out.iter().sum::<u16>(), 1000, "{of:?} gives {out:?}");
            assert!((of.iter().zip(&out)).all(|(a, b)| b.abs_diff(*a) <= 9));
        }
    }

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The figures of the folder against those the simulation keeps, a year into a campaign and
    /// half a year after the last measure.
    #[test]
    fn the_board_agrees_with_the_simulation() {
        agrees(false);
    }

    /// The same with the legitimacy of the metropole's own people.
    #[test]
    fn the_board_agrees_with_the_legitimacy_at_home() {
        agrees(true);
    }

    fn agrees(at_home: bool) {
        let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
        data.switches.legitimacy_at_home = at_home;
        data.switches.who_governs = true;
        data.switches.characters = true;
        let rules = data.rules();
        let mut s = Session::new(
            data.new_world(),
            1925,
            Date::new(1925, 1, 1),
            2,
            Some(rules.clone()),
        );
        s.submit(GameCommand::ChoosePlayer { tag: "ITA".into() });
        // On the day of the measure: people and movements are those it saw.
        s.sim.run_until(Date::new(1926, 1, 2));
        let p = rules.politics.as_deref().expect("politics");
        let world = s.world();
        let mut capped = 0;
        let mut one_party_states = 0;
        let mut seen = 0;
        for (c, (_, country)) in world.countries.iter().enumerate() {
            let date = s.clock().date;
            let Some(b) = Board::read(world, &rules, &country.tag, date) else {
                continue;
            };
            seen += 1;
            let clout = world.politics.clout(c);
            for (g, w) in b.weights.iter().enumerate() {
                let f = b.franchise.clamp(0, 1000);
                let sum = (f * w.people + (2000 - f) * w.income) / 2000;
                assert!(
                    (sum - i32::from(clout[g])).abs() <= 2,
                    "{} group {g}: {sum}, kept {}",
                    country.tag,
                    clout[g]
                );
            }
            let one_party = p.laws.iter().position(|l| l.key == "one_party_state");
            let has = (world.politics.laws_in_force(c)).contains(&one_party.map(|l| l as u16));
            assert_eq!(b.unrest.is_none(), has, "{}", country.tag);
            one_party_states += usize::from(has);
            let legitimacy = i32::from(world.politics.legitimacy(c));
            // A law given that day already took its movement off the street, and what the state's
            // media hold back joins the movement for a change of regime after the count.
            let answered = (world.politics.law_changes(c)).any(|r| r.date.year == date.year);
            if !(1..1000).contains(&legitimacy) {
                capped += 1;
            } else if !answered {
                let (regime, others): (Vec<_>, Vec<_>) = (b.mobilized.iter())
                    .partition(|m| p.movements[usize::from(m.kind)].key == "regime_change");
                let sum = |all: &[&Mobilized]| all.iter().map(|m| m.cost).sum::<i32>();
                let (least, room) = (sum(&others), sum(&regime));
                let slack = 3 * b.mobilized.len().max(1) as i32;
                // What the simulation took that day, against the rows of the folder.
                let lost = b.movements - b.since();
                assert!(
                    (least - slack..=least + room + slack).contains(&lost),
                    "{}: {lost} lost, {least} by movement and {room} for a change of regime",
                    country.tag
                );
            }
            let cabinet = b.cabinet.expect("a government");
            assert_eq!(cabinet.moved.len(), p.interest_groups.len());
        }
        assert!(seen > 20 && capped < seen, "{seen} read, {capped} capped");
        assert!(
            one_party_states > 0,
            "no country tests where the movement cannot grow"
        );
        s.sim.run_until(Date::new(1926, 7, 1));
        // More people in the street than on the day of the measure: a part of its own closes the sum.
        let italy = (s.world().countries.iter())
            .position(|(_, c)| c.tag == "ITA")
            .expect("Italy");
        let read = |s: &Session| Board::read(s.world(), &rules, "ITA", s.clock().date);
        let before = read(&s).expect("a government");
        let regime = |m: &Mobilized| p.movements[usize::from(m.kind)].key == "regime_change";
        let k = (before.mobilized.iter())
            .find(|m| !m.weekly && m.share > 0 && !regime(m))
            .expect("a movement")
            .kind;
        s.sim.world_mut().politics.movements[italy][usize::from(k)].support = 1000;
        let after = read(&s).expect("a government");
        assert!(after.movements > before.movements && after.since() != 0);
        let world = s.world();
        for (c, (_, country)) in world.countries.iter().enumerate() {
            let legitimacy = i32::from(world.politics.legitimacy(c));
            if let Some(b) = Board::read(world, &rules, &country.tag, s.clock().date) {
                // The total is the sum of its rows, and the parts close on the legitimacy.
                let rows = b.mobilized.iter().filter(|m| !m.weekly);
                assert_eq!(rows.map(|m| m.cost).sum::<i32>(), b.movements);
                let closed = b.sum().clamp(0, 1000) + b.since();
                assert_eq!(closed, legitimacy, "{}", country.tag);
            }
        }
    }

    /// A decree has a part of its own from the day it is taken, and again once overturned: what is
    /// left as changed since the measure is what it would be without the decree.
    #[test]
    fn a_decree_is_a_part_of_its_own() {
        let switches = "banking_law,who_governs,characters,law_takes_time,rule_by_decree";
        let data = bf_sim::data::GameData::load_with(&root(), switches).expect("game data");
        let rules = data.rules();
        let p = rules.politics.as_deref().expect("politics");
        let mut s = Session::new(
            data.new_world(),
            1925,
            Date::new(1925, 1, 1),
            2,
            Some(rules.clone()),
        );
        s.submit(GameCommand::ChoosePlayer { tag: "USA".into() });
        s.sim.run_until(Date::new(1925, 1, 3));
        let c = (s.world().countries.iter())
            .position(|(_, c)| c.tag == "USA")
            .expect("the country");
        let policing = p.group("policing").expect("the group");
        let powers = p.law("emergency_powers").expect("the law") as u16;
        s.sim.world_mut().politics.laws[c][policing] = Some(powers);
        let (d, b, g) = (
            rules.decrees.as_deref().expect("decrees"),
            rules.bills.as_deref().expect("bills"),
            rules.governing.as_deref().expect("who governs"),
        );
        // A law one group wants and another does not: the first governs, the second is stronger.
        let split = |s: &mut Session, (yes, no): (usize, usize)| {
            let w = s.sim.world_mut();
            w.politics.clout[c].fill(0);
            (w.politics.clout[c][yes], w.politics.clout[c][no]) = (400, 600);
            w.governing.countries[c].groups = vec![yes as u16];
        };
        let today = s.clock().date;
        let (law, sides) = (0..p.laws.len())
            .find_map(|l| {
                let open = d.read(b, g, p, s.world(), c, l, today)?.is_ok();
                let stand = bf_sim::polity::stances(p, &s.world().politics, c, l);
                let yes = stand.iter().position(|x| x.total > 0)?;
                let no = stand.iter().position(|x| x.total < 0)?;
                open.then_some((l as u16, (yes, no)))
            })
            .expect("a law that divides");
        split(&mut s, sides);
        let before = s.world().politics.legitimacy(c);
        s.submit(GameCommand::DecreeLaw {
            tag: "USA".into(),
            law,
        });
        let check = |s: &Session, times: i32, price: i32| {
            let read = |w: &GameWorld| Board::read(w, &rules, "USA", s.clock().date).expect("one");
            let with = read(s.world());
            assert_eq!(with.decree, Some(times * price));
            assert_eq!(with.legitimacy, i32::from(before) - times * price);
            assert_eq!(with.rows() + with.cut() + with.since(), with.legitimacy);
            let mut plain = s.world().clone();
            plain.decrees.forget(c);
            plain.politics.legitimacy[c] = before;
            assert_eq!(with.since(), read(&plain).since());
        };
        s.sim.run_until(Date::new(1925, 1, 5));
        let price = i32::from(s.world().decrees.of(c).expect("a decree").price);
        assert!(price > 0);
        check(&s, 1, price);
        s.sim.run_until(Date::new(1925, 2, 28));
        split(&mut s, sides);
        s.sim.run_until(Date::new(1925, 3, 2));
        assert!(s.world().decrees.of(c).is_none());
        check(&s, 2, price);

        // The day it was taken, the day it fell and what is left of it, against 1 January.
        let day = |y, m| Date::new(y, m, 2);
        let mut w = s.world().clone();
        let then = |w: &GameWorld, date| january_decree(w, d, c, date);
        assert_eq!(then(&w, day(1925, 3)), 0);
        for x in &mut w.politics.changes {
            x.date = x.date.min(Date::new(1925, 1, 1));
        }
        assert_eq!(then(&w, day(1925, 3)), price);
        w.decrees.scars[0].left = 1;
        assert_eq!(then(&w, day(1926, 2)), 2 * price * 2 / 12);

        // Where the parts pass the ceiling, the decree comes off the figure already cut.
        let mut b = Board::read(&w, &rules, "USA", day(1925, 3)).expect("one");
        (b.head_adds, b.monuments, b.strike) = (Some(50), Some(30), None);
        b.movements = 0;
        for (now, then, legitimacy, cut) in [
            (100, 100, 980, 0),
            (50, 50, 1000, -30),
            (100, 0, 900, -80),
            (0, 100, 1000, -80),
            (200, 100, 880, 0),
            (0, 0, 1000, -80),
        ] {
            (b.decree, b.decree_then, b.legitimacy) = (Some(now), then, legitimacy);
            assert_eq!((b.since(), b.cut()), (0, cut), "{now} now, {then} then");
        }
    }
}
