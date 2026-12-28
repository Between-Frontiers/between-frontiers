//! What the Government folder reads beside the laws ([`crate::laws_view`]): the sum behind the
//! legitimacy, how many people each movement mobilizes, where the weight of an interest group comes
//! from, who heads the government and which groups it rests on.
//!
//! The simulation measures the movements and the legitimacy once a year, on 1 January
//! (`bf_sim::polity`). The parts of the sum are read as they stood that day: what came later adds
//! from the next January, and is said so.

use bf_sim::characters::HEAD_LEGITIMACY;
use bf_sim::econ::prof::P;
use bf_sim::game::{GameWorld, Rules};
use bf_sim::monuments;
use bf_sim::politics::{Among, GoalRef, Politics, Scope, effect_index};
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

/// The government of the player's country. A part is `None` where its rule is off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    /// The year whose 1 January the legitimacy is of.
    pub year: i32,
    pub head_adds: Option<i32>,
    pub monuments: Option<i32>,
    /// Lost to the answer to the last strike.
    pub strike: Option<i32>,
    /// Lost to the movements without an answer.
    pub movements: i32,
    /// At or under this legitimacy a country with rebels to rise may fall into a civil war.
    pub civil_war_at: Option<i32>,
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
        let mobilized = mobilized(world, p, c);
        // Nothing to say in a country whose heads of government the game does not know.
        let known = crate::characters_view::heads_of(tag).next().is_some();
        let head_adds = (rules.characters.is_some() && known).then(|| {
            let seated = january_head(world, tag, year);
            seated.map_or(0, |_| HEAD_LEGITIMACY)
        });
        let built = (rules.monuments.is_some()).then(|| january_monuments(world, c, year));
        let strike =
            (rules.strikes.as_deref()).map(|r| january_strike(world, c, date, &r.rules.answers));
        let beside = head_adds.unwrap_or(0) + built.unwrap_or(0) - strike.unwrap_or(0);
        let legitimacy = i32::from(s.legitimacy(c));
        // The people changed since January: the sum closes on the figure of that day, except
        // where the ceiling or the floor hides it.
        let movements = if (1..WHOLE).contains(&legitimacy) {
            (WHOLE + beside - legitimacy).max(0)
        } else {
            let yearly = mobilized.iter().filter(|m| !m.weekly);
            yearly.map(|m| m.cost).sum()
        };
        let civil = (rules.fight.as_deref())
            .and_then(|f| f.colonial.as_deref())
            .and_then(|c| c.civil.as_deref());
        Some(Self {
            year,
            head_adds,
            monuments: built,
            strike,
            movements,
            civil_war_at: civil
                .filter(|s| s.rebels_of(tag).is_some())
                .map(|s| i32::from(s.rules.legitimacy_max)),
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

fn mobilized(world: &GameWorld, p: &Politics, c: usize) -> Vec<Mobilized> {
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
            cost: share * LEGITIMACY_LOSS,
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
        adds_from: appeared.filter(|d| *d >= (year, 1, 1)).map(|_| year + 1),
    })
}

fn cabinet(world: &GameWorld, p: &Politics, c: usize) -> Option<Cabinet> {
    let g = world.governing.countries.get(c)?;
    g.form?;
    Some(Cabinet {
        groups: g.groups.clone(),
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

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The figures of the folder against those the simulation keeps, a year into a campaign and
    /// half a year after the last measure.
    #[test]
    fn the_board_agrees_with_the_simulation() {
        let mut data = bf_sim::data::GameData::load(&root()).expect("game data");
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
                assert!(
                    (least - slack..=least + room + slack).contains(&b.movements),
                    "{}: {} lost, {least} by movement and {room} for a change of regime",
                    country.tag,
                    b.movements
                );
            }
            let cabinet = b.cabinet.expect("a government");
            assert_eq!(cabinet.moved.len(), p.interest_groups.len());
        }
        assert!(seen > 20 && capped < seen, "{seen} read, {capped} capped");
        s.sim.run_until(Date::new(1926, 7, 1));
        let world = s.world();
        for (c, (_, country)) in world.countries.iter().enumerate() {
            let legitimacy = i32::from(world.politics.legitimacy(c));
            if let Some(b) = Board::read(world, &rules, &country.tag, s.clock().date)
                && (1..1000).contains(&legitimacy)
            {
                let beside =
                    b.head_adds.unwrap_or(0) + b.monuments.unwrap_or(0) - b.strike.unwrap_or(0);
                assert_eq!(1000 + beside - b.movements, legitimacy, "{}", country.tag);
            }
        }
    }
}
