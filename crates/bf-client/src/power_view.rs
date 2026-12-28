//! The power lines for the map (`bf_sim::econ::power_lines`, `docs/infrastructure.pt-BR.md`,
//! "Linhas de energia"): which states share a system, and the line of each border. Read once a
//! month; nothing with the switch off.

use bf_sim::econ::Catalogue;
use bf_sim::econ::power_lines::live;
use bf_sim::game::GameWorld;
use laplace_schelling::calendar::Date;

/// A line that took this share of what it can carry last week is drawn full.
const FULL: f64 = 0.98;

/// How a line stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Working,
    /// It carried all it can last week.
    Full,
    /// The war or a border parts its ends.
    Stopped,
    /// The first line of its border, not up yet.
    GoingUp,
}

/// The line between two neighbouring states, by index in `World::states`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapLine {
    pub states: [usize; 2],
    /// Index in `PowerLinesRules::classes`, the weakest first.
    pub class: u8,
    pub standing: Standing,
}

/// The states that working lines join.
#[derive(Clone, Debug, PartialEq)]
pub struct System {
    /// In order, two or more.
    pub states: Vec<usize>,
    /// What they asked for last week, MWh, and the share of it met.
    pub demand: f64,
    pub met: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerView {
    /// Month read in.
    pub month: (i32, u8),
    /// By their first state.
    pub systems: Vec<System>,
    /// The system of each state; `None` for one on its own.
    pub of: Vec<Option<usize>>,
    pub lines: Vec<MapLine>,
}

impl PowerView {
    /// A colour of `n` for each system, no two that touch alike where `n` allows it. It starts
    /// from the first state of the system, so that it seldom changes with the months.
    pub fn colours<'a>(&self, n: usize, neighbours: impl Fn(usize) -> &'a [u16]) -> Vec<usize> {
        let mut out: Vec<Option<usize>> = vec![None; self.systems.len()];
        for (i, s) in self.systems.iter().enumerate() {
            let mut taken = vec![false; n];
            let around = s.states.iter().flat_map(|&s| neighbours(s));
            for &id in around {
                let there = self.of.get(usize::from(id).wrapping_sub(1));
                if let Some(c) = there.copied().flatten().and_then(|j| out[j]) {
                    taken[c] = true;
                }
            }
            let first = s.states[0] % n;
            let free = (0..n).map(|k| (first + k) % n).find(|&c| !taken[c]);
            out[i] = Some(free.unwrap_or(first));
        }
        out.into_iter().flatten().collect()
    }
}

pub fn read(world: &GameWorld, cat: &Catalogue, date: Date) -> Option<PowerView> {
    let rules = cat.power_lines.as_deref()?;
    let regions = &world.econ.regions;
    let state = |region: u32| usize::from(regions[region as usize].state).checked_sub(1);
    let n = (regions.iter().map(|r| usize::from(r.state)).max()).unwrap_or(0);
    let power = &world.power_lines;
    let working = live(world, &power.lines);
    let mut lines = Vec::new();
    let mut joined = Vec::new();
    for (l, works) in power.lines.iter().zip(working) {
        let (Some(a), Some(b)) = (state(l.a), state(l.b)) else {
            continue;
        };
        let most = rules.capacity(l).to_f64_lossy() * FULL;
        lines.push(MapLine {
            states: [a, b],
            class: l.class,
            standing: match works {
                false => Standing::Stopped,
                true if l.flow.to_f64_lossy() >= most => Standing::Full,
                true => Standing::Working,
            },
        });
        if works {
            joined.push((a, b));
        }
    }
    for w in &power.works {
        let there = (power.lines.iter()).any(|l| (l.a, l.b) == (w.a, w.b));
        if let (false, Some(a), Some(b)) = (there, state(w.a), state(w.b)) {
            lines.push(MapLine {
                states: [a, b],
                class: w.class,
                standing: Standing::GoingUp,
            });
        }
    }
    let li = rules.local_index();
    let mut use_of = vec![(0.0, 0.0); n];
    for r in regions {
        if let (Some(s), Some(l)) = (usize::from(r.state).checked_sub(1), r.local.get(li)) {
            let asked = l.demand.to_f64_lossy();
            use_of[s].0 += asked;
            use_of[s].1 += asked * l.buy.to_f64_lossy();
        }
    }
    let (systems, of) = systems(n, &joined, &use_of);
    Some(PowerView {
        month: (date.year, date.month),
        systems,
        of,
        lines,
    })
}

/// The groups of the `n` states that the pairs join, and the group of each state. `use_of` is what
/// each asked for and got.
fn systems(
    n: usize,
    joined: &[(usize, usize)],
    use_of: &[(f64, f64)],
) -> (Vec<System>, Vec<Option<usize>>) {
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
        let (demand, got) = (sum(|u| u.0), sum(|u| u.1));
        out.push(System {
            states,
            demand,
            met: if demand > 0.0 { got / demand } else { 1.0 },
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
        let (systems, of) = systems(5, &[(4, 3), (1, 0), (3, 1)], &use_of);
        assert_eq!(of, [Some(0), Some(0), None, Some(0), Some(0)]);
        assert_eq!(systems[0].states, [0, 1, 3, 4]);
        assert_eq!((systems[0].demand, systems[0].met), (40.0, 0.5));
    }

    #[test]
    fn systems_that_touch_have_their_own_colours() {
        // Two states each: 0-1, 2-3 and 9-10. The first and the last would start alike among nine,
        // and touch.
        let (systems, of) = systems(11, &[(0, 1), (2, 3), (9, 10)], &[(0.0, 0.0); 11]);
        let view = PowerView {
            systems,
            of,
            ..Default::default()
        };
        // Neighbours by state id, from 1.
        let near = |s: usize| -> &'static [u16] {
            match s {
                1 => &[10],
                9 => &[2],
                _ => &[],
            }
        };
        assert_eq!(view.colours(9, near), [0, 2, 1]);
    }
}
