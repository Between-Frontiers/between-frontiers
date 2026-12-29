//! The power lines for the map (`bf_sim::econ::power_lines`, `docs/infrastructure.pt-BR.md`,
//! "Linhas de energia"): which states share a system, and the line of each border. Read once a
//! month and when a line begins, ends or is given up; nothing with the switch off.

use bf_sim::econ::Catalogue;
use bf_sim::econ::line_works::{serves, unserved};
use bf_sim::econ::power_lines::live;
use bf_sim::game::GameWorld;
use laplace_schelling::calendar::Date;

/// A line that took this share of what it can carry last week is drawn full.
pub const FULL: f64 = 0.98;
/// Below this share of its demand met, a system or a state on its own is marked short: a tenth of
/// the lights out is a thing to see from afar, and less is the wear of any network.
pub const SHORT: f64 = 0.9;

/// How a line stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Working,
    /// It carried all it can last week.
    Full,
    /// A front of the war parts its ends.
    Fought,
    /// A border between countries parts its ends.
    Parted,
    /// The first line of its border, not up yet, or only asked for.
    GoingUp,
}

impl Standing {
    /// Power goes through it.
    pub fn serves(self) -> bool {
        matches!(self, Self::Working | Self::Full)
    }
}

/// The line between two neighbouring states, by index in `World::states`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapLine {
    pub states: [usize; 2],
    /// The two regions, the lower first: the name of the border for the commands.
    pub border: (u32, u32),
    /// Index in `PowerLinesRules::classes`, the weakest first, and its kV.
    pub class: u8,
    pub kv: u16,
    pub circuits: u16,
    pub standing: Standing,
    /// What it carried last week and what it can carry, MWh.
    pub flow: f64,
    pub capacity: f64,
    /// An end is the player's.
    pub mine: bool,
    /// The work on this border, the first line or a stronger one.
    pub work: Option<Work>,
}

/// A line going up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Work {
    /// Share done; zero for one that begins the next day.
    pub done: f64,
    /// Asked for today.
    pub asked: bool,
    /// The government pays it, and may give it up.
    pub public: bool,
    /// The state it is to serve, by index in `World::states`.
    pub to: usize,
}

/// What a state or a system asked for last week, MWh, and the share of it met.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Use {
    pub demand: f64,
    pub met: f64,
}

impl Use {
    fn of(demand: f64, got: f64) -> Self {
        Self {
            demand,
            met: if demand > 0.0 { got / demand } else { 1.0 },
        }
    }

    pub fn short(&self) -> bool {
        self.demand > 0.0 && self.met < SHORT
    }
}

/// The states that working lines join.
#[derive(Clone, Debug, PartialEq)]
pub struct System {
    /// In order, two or more.
    pub states: Vec<usize>,
    /// The one with the most people, whose name the system takes.
    pub head: usize,
    pub used: Use,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerView {
    /// Month read in.
    pub month: (i32, u8),
    /// What it was read from (`signature`).
    pub seen: Signature,
    /// By their first state.
    pub systems: Vec<System>,
    /// The system of each state; `None` for one on its own.
    pub of: Vec<Option<usize>>,
    /// What each state used.
    pub used: Vec<Use>,
    /// What waits for power in each state to change method, MWh a week: no demand yet.
    pub waiting: Vec<f64>,
    /// The states of the player's country.
    pub mine: Vec<bool>,
    pub lines: Vec<MapLine>,
}

/// The player's country in the figures of the legend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Home {
    pub systems: usize,
    pub states: usize,
    /// States in a system.
    pub linked: usize,
    pub full: usize,
    pub going_up: usize,
    /// States where the lights go out (`Use::short`), in a system or not.
    pub short: usize,
}

impl PowerView {
    pub fn is_mine(&self, state: usize) -> bool {
        self.mine.get(state).copied().unwrap_or(false)
    }

    pub fn system_of(&self, state: usize) -> Option<&System> {
        self.systems.get((*self.of.get(state)?)?)
    }

    /// The line or the work between two states, in either order.
    pub fn line(&self, states: [usize; 2]) -> Option<&MapLine> {
        let [a, b] = states;
        (self.lines.iter()).find(|l| l.states == [a, b] || l.states == [b, a])
    }

    /// The figures of the player's country; `None` for who only watches.
    pub fn home(&self) -> Option<Home> {
        let states = self.mine.iter().filter(|m| **m).count();
        let lines = || self.lines.iter().filter(|l| l.mine);
        let ours = |s: &&System| s.states.iter().any(|&s| self.is_mine(s));
        (states > 0).then(|| Home {
            systems: self.systems.iter().filter(ours).count(),
            states,
            linked: (0..self.of.len())
                .filter(|&s| self.is_mine(s) && self.of[s].is_some())
                .count(),
            full: lines().filter(|l| l.standing == Standing::Full).count(),
            going_up: lines().filter(|l| l.work.is_some()).count(),
            short: self.short_at_home().count(),
        })
    }

    /// The systems and the states on their own that lack power, by the head of the system or the
    /// state, and what they use.
    pub fn shortages(&self) -> impl Iterator<Item = (usize, Use)> {
        let alone = (0..self.of.len())
            .filter(|&s| self.of[s].is_none())
            .map(|s| (s, self.used[s]));
        (alone.chain(self.systems.iter().map(|s| (s.head, s.used)))).filter(|(_, u)| u.short())
    }

    /// The player's states that lack power, on their own or with their system.
    pub fn short_at_home(&self) -> impl Iterator<Item = usize> {
        (0..self.of.len()).filter(|&s| self.is_mine(s) && self.short(s))
    }

    /// A state lacks power, on its own or with its system.
    pub fn short(&self, state: usize) -> bool {
        let system = self.system_of(state).map(|s| s.used);
        (system.or_else(|| self.used.get(state).copied())).is_some_and(|u| u.short())
    }

    /// The player's states that no working line reaches.
    pub fn alone_at_home(&self) -> impl Iterator<Item = usize> {
        (0..self.of.len()).filter(|&s| self.is_mine(s) && self.of[s].is_none())
    }

    /// The states of the system that holds the most of the player's; empty without one.
    pub fn largest_at_home(&self) -> Vec<usize> {
        let ours = |s: &System| s.states.iter().filter(|&&s| self.is_mine(s)).count();
        (self.systems.iter())
            .filter(|s| ours(s) > 0)
            .max_by_key(|s| (ours(s), std::cmp::Reverse(s.head)))
            .map_or_else(Vec::new, |s| s.states.clone())
    }

    /// A colour of `n` for each system of the player's country, `None` for the others. No two
    /// alike while there are colours left; past that, never one that a system it touches has, and
    /// of the rest the one whose systems are farthest away (`place` is where a state is). It starts
    /// from the first state of the system, so that it seldom changes with the months.
    pub fn colours<'a>(
        &self,
        n: usize,
        neighbours: impl Fn(usize) -> &'a [u16],
        place: impl Fn(usize) -> (f32, f32),
    ) -> Vec<Option<usize>> {
        // Between the two nearest states, one of each.
        let apart = |a: &System, b: &System| {
            let pairs = a
                .states
                .iter()
                .flat_map(|&s| b.states.iter().map(move |&t| (s, t)));
            pairs
                .map(|(s, t)| {
                    let ((x, y), (z, w)) = (place(s), place(t));
                    (x - z).hypot(y - w)
                })
                .fold(f32::MAX, f32::min)
        };
        let ours: Vec<usize> = (0..self.systems.len())
            .filter(|&i| (self.systems[i].states.iter()).any(|&s| self.is_mine(s)))
            .collect();
        let touch: Vec<Vec<usize>> = (ours.iter())
            .map(|&i| {
                let around = (self.systems[i].states.iter()).flat_map(|&s| neighbours(s));
                around
                    .filter_map(|&id| *self.of.get(usize::from(id).wrapping_sub(1))?)
                    .filter(|&j| j != i)
                    .collect()
            })
            .collect();
        // The colours for the system at `k`, the best first, given those before it.
        let wanted = |k: usize, out: &[Option<usize>]| -> Vec<usize> {
            let s = &self.systems[ours[k]];
            let near = |c: usize| {
                let other = |&j: &usize| out[j] == Some(c);
                // Either of the two may know that they touch.
                touch[k].iter().any(other)
                    || (0..k).any(|m| touch[m].contains(&ours[k]) && out[ours[m]] == Some(c))
            };
            let far = |c: usize| {
                (out.iter().zip(&self.systems))
                    .filter(|(of, _)| **of == Some(c))
                    .map(|(_, other)| apart(s, other))
                    .fold(f32::MAX, f32::min)
            };
            let first = s.states[0] % n;
            let mut free: Vec<(usize, f32)> = (0..n)
                .map(|j| (first + j) % n)
                .filter(|&c| !near(c))
                .map(|c| (c, far(c)))
                .collect();
            free.sort_by(|a, b| b.1.total_cmp(&a.1));
            free.into_iter().map(|c| c.0).collect()
        };
        // One system after the other; where the colours run out, an earlier one takes its second
        // choice. A knot that does not come undone soon keeps the first colour of the system.
        let mut out: Vec<Option<usize>> = vec![None; self.systems.len()];
        let mut left: Vec<Vec<usize>> = Vec::new();
        let mut patience = 500;
        while left.len() < ours.len() {
            let k = left.len();
            let mut options = wanted(k, &out);
            if options.is_empty() && patience > 0 {
                while let Some(mut before) = left.pop() {
                    patience -= 1;
                    let i = ours[left.len()];
                    out[i] = None;
                    if !before.is_empty() {
                        out[i] = Some(before.remove(0));
                        left.push(before);
                        break;
                    }
                }
                if left.is_empty() {
                    patience = 0;
                }
                continue;
            }
            if options.is_empty() {
                options.push(self.systems[ours[k]].states[0] % n);
            }
            out[ours[k]] = Some(options.remove(0));
            left.push(options);
        }
        // The first choices were made without the systems still to come: while one has a colour
        // whose nearest other is farther than that of its own, it takes it.
        let gaps: Vec<Vec<f32>> = (ours.iter())
            .map(|&i| {
                (ours.iter())
                    .map(|&j| apart(&self.systems[i], &self.systems[j]))
                    .collect()
            })
            .collect();
        for _ in 0..ours.len() {
            let mut moved = false;
            for k in 0..ours.len() {
                let clear = |c: usize| {
                    let others = (0..ours.len()).filter(|&m| m != k && out[ours[m]] == Some(c));
                    let touches =
                        |m: &usize| touch[k].contains(&ours[*m]) || touch[*m].contains(&ours[k]);
                    (others.clone().all(|m| !touches(&m)))
                        .then(|| others.map(|m| gaps[k][m]).fold(f32::MAX, f32::min))
                };
                let now = out[ours[k]].and_then(clear).unwrap_or(-1.0);
                let best = (0..n)
                    .filter_map(|c| Some((c, clear(c)?)))
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((c, _)) = best.filter(|b| b.1 > now) {
                    out[ours[k]] = Some(c);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        out
    }
}

/// The works, the lines and the requests there are, and the player's country.
pub type Signature = (usize, usize, usize, Option<usize>);

/// A change of it reads the view again within the month.
pub fn signature(world: &GameWorld, player: Option<usize>) -> Signature {
    let power = &world.power_lines;
    (
        power.works.len(),
        power.lines.len(),
        power.requests.len(),
        player,
    )
}

pub fn read(
    world: &GameWorld,
    cat: &Catalogue,
    date: Date,
    player: Option<usize>,
) -> Option<PowerView> {
    let rules = cat.power_lines.as_deref()?;
    let regions = &world.econ.regions;
    let state = |region: u32| usize::from(regions[region as usize].state).checked_sub(1);
    let market = |region: u32| usize::from(regions[region as usize].market);
    let kv = |class: u8| -> u16 {
        let key = &rules.classes[usize::from(class)].key;
        key.trim_start_matches("kv").parse().unwrap_or(0)
    };
    let n = (regions.iter().map(|r| usize::from(r.state)).max()).unwrap_or(0);
    let power = &world.power_lines;
    let mut works: Vec<((u32, u32), u8, u16, Work)> = (power.works.iter())
        .map(|w| {
            let (points, left) = (w.points.to_f64_lossy(), w.left.to_f64_lossy());
            let done = if points > 0.0 {
                1.0 - left / points
            } else {
                1.0
            };
            let work = Work {
                done,
                asked: false,
                public: w.public,
                to: state(w.to).unwrap_or(0),
            };
            ((w.a, w.b), w.class, w.circuits, work)
        })
        .collect();
    works.extend(power.requests.iter().map(|q| {
        let work = Work {
            done: 0.0,
            asked: true,
            public: true,
            to: serves(cat, world, q).and_then(state).unwrap_or(0),
        };
        ((q.a, q.b), q.class, q.circuits, work)
    }));
    let on = |border: (u32, u32)| works.iter().find(|w| w.0 == border).map(|w| w.3);
    let mine = |(a, b): (u32, u32)| player.is_some_and(|p| market(a) == p || market(b) == p);
    let mut lines = Vec::new();
    let mut joined = Vec::new();
    for (l, works) in power.lines.iter().zip(live(world, &power.lines)) {
        let (Some(a), Some(b)) = (state(l.a), state(l.b)) else {
            continue;
        };
        let (flow, capacity) = (l.flow.to_f64_lossy(), rules.capacity(l).to_f64_lossy());
        lines.push(MapLine {
            states: [a, b],
            border: (l.a, l.b),
            class: l.class,
            kv: kv(l.class),
            circuits: l.circuits,
            standing: match works {
                false if market(l.a) != market(l.b) => Standing::Parted,
                false => Standing::Fought,
                true if flow >= capacity * FULL => Standing::Full,
                true => Standing::Working,
            },
            flow: if works { flow } else { 0.0 },
            capacity,
            mine: mine((l.a, l.b)),
            work: on((l.a, l.b)),
        });
        if works {
            joined.push((a, b));
        }
    }
    for &(border, class, circuits, work) in &works {
        if lines.iter().any(|l| l.border == border) {
            continue;
        }
        if let (Some(a), Some(b)) = (state(border.0), state(border.1)) {
            lines.push(MapLine {
                states: [a, b],
                border,
                class,
                kv: kv(class),
                circuits,
                standing: Standing::GoingUp,
                flow: 0.0,
                capacity: 0.0,
                mine: mine(border),
                work: Some(work),
            });
        }
    }
    let li = rules.local_index();
    let mut use_of = vec![(0.0, 0.0); n];
    let mut people = vec![0; n];
    let mut own = vec![false; n];
    let mut waiting = vec![0.0; n];
    let asked = unserved(cat, world).map_or_else(Vec::new, |u| u.asked);
    for (i, r) in regions.iter().enumerate() {
        let Some(s) = usize::from(r.state).checked_sub(1) else {
            continue;
        };
        people[s] += r.population();
        own[s] |= Some(usize::from(r.market)) == player;
        waiting[s] += asked.get(i).map_or(0.0, |a| a.lack.to_f64_lossy());
        if let Some(l) = r.local.get(li) {
            let asked = l.demand.to_f64_lossy();
            use_of[s].0 += asked;
            use_of[s].1 += asked * l.buy.to_f64_lossy();
        }
    }
    let (systems, of) = systems(&joined, &use_of, &people);
    Some(PowerView {
        month: (date.year, date.month),
        seen: signature(world, player),
        systems,
        of,
        used: use_of.iter().map(|&(d, got)| Use::of(d, got)).collect(),
        waiting,
        mine: own,
        lines,
    })
}

/// The groups of states that the pairs join, and the group of each state. `use_of` is what each
/// asked for and got.
fn systems(
    joined: &[(usize, usize)],
    use_of: &[(f64, f64)],
    people: &[i64],
) -> (Vec<System>, Vec<Option<usize>>) {
    let n = use_of.len();
    // Each state points to a lower one of its group, down to the first.
    let mut to: Vec<usize> = (0..n).collect();
    fn first(to: &mut [usize], mut s: usize) -> usize {
        while to[s] != s {
            to[s] = to[to[s]];
            s = to[s];
        }
        s
    }
    for &(a, b) in joined {
        let (a, b) = (first(&mut to, a), first(&mut to, b));
        to[a.max(b)] = a.min(b);
    }
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); n];
    for s in 0..n {
        groups[first(&mut to, s)].push(s);
    }
    let mut out = Vec::new();
    let mut of = vec![None; n];
    for states in groups.into_iter().filter(|g| g.len() > 1) {
        for &s in &states {
            of[s] = Some(out.len());
        }
        let sum = |f: fn(&(f64, f64)) -> f64| states.iter().map(|&s| f(&use_of[s])).sum::<f64>();
        let head = states.iter().copied().max_by_key(|&s| (people[s], n - s));
        out.push(System {
            head: head.unwrap_or(states[0]),
            used: Use::of(sum(|u| u.0), sum(|u| u.1)),
            states,
        });
    }
    (out, of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn working_lines_make_the_systems() {
        let use_of = [
            (10.0, 10.0),
            (30.0, 10.0),
            (5.0, 5.0),
            (0.0, 0.0),
            (0.0, 0.0),
        ];
        let people = [5, 9, 50, 9, 1];
        let (systems, of) = systems(&[(4, 3), (1, 0), (3, 1)], &use_of, &people);
        assert_eq!(of, [Some(0), Some(0), None, Some(0), Some(0)]);
        assert_eq!(systems[0].states, [0, 1, 3, 4]);
        assert_eq!(systems[0].used, Use::of(40.0, 20.0));
        assert!(systems[0].used.short());
        // Of two as large, the first.
        assert_eq!(systems[0].head, 1);
        assert!(!Use::of(0.0, 0.0).short());
    }

    fn three(mine: [bool; 11]) -> PowerView {
        // Two states each: 0-1, 2-3 and 9-10.
        let (systems, of) = systems(&[(0, 1), (2, 3), (9, 10)], &[(0.0, 0.0); 11], &[1; 11]);
        PowerView {
            systems,
            of,
            mine: mine.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn colours_do_not_repeat_in_the_country_of_the_player() {
        let view = three([true; 11]);
        // Neighbours by state id, from 1: the first system touches the last.
        let near = |s: usize| -> &'static [u16] {
            match s {
                1 => &[10],
                9 => &[2],
                _ => &[],
            }
        };
        // The first and the last would start alike among nine, and with three colours no two are.
        let at = |s: usize| (s as f32, 0.0);
        assert_eq!(view.colours(9, near, at), [Some(0), Some(2), Some(1)]);
        let mut three_of = view.colours(3, near, at);
        three_of.sort();
        assert_eq!(three_of, [Some(0), Some(1), Some(2)]);
        // With two, those that touch still differ.
        let two = view.colours(2, near, at);
        assert_ne!(two[0], two[2]);
        // Where none touch, the third takes the colour of the one farthest away.
        let two = view.colours(2, |_| &[], at);
        assert_eq!(two[0], two[2]);
        let turned = view.colours(2, |_| &[], |s| (if s < 2 { 9.0 } else { s as f32 }, 0.0));
        assert_eq!(turned[1], turned[2]);
    }

    #[test]
    fn an_earlier_colour_gives_way_where_they_run_out() {
        // The last touches the two before it, which do not touch: with two colours they must be
        // alike, though each would rather differ.
        let view = three([true; 11]);
        let near = |s: usize| -> &'static [u16] { if s == 9 { &[1, 3] } else { &[] } };
        let two = view.colours(2, near, |s| (s as f32, 0.0));
        assert_eq!(two[0], two[1]);
        assert_ne!(two[0], two[2]);
        // Where no choice helps, each still has a colour.
        let one = view.colours(1, near, |s| (s as f32, 0.0));
        assert_eq!(one, [Some(0); 3]);
    }

    #[test]
    fn only_the_systems_of_the_player_have_a_colour() {
        let mut mine = [false; 11];
        mine[3] = true;
        mine[5] = true;
        let view = three(mine);
        let coloured: Vec<bool> = (view.colours(5, |_| &[], |_| (0.0, 0.0)).iter())
            .map(Option::is_some)
            .collect();
        assert_eq!(coloured, [false, true, false]);
        let home = view.home().expect("a country");
        assert_eq!((home.systems, home.states, home.linked), (1, 2, 1));
        assert_eq!(three([false; 11]).home(), None);
    }
}
