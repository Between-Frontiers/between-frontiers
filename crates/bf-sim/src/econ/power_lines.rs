//! Power lines between states (`game::Switches::power_lines`, off; docs/infrastructure.pt-BR.md,
//! "Linhas de energia"). Off, half of a state's spare power reaches its neighbours for free, and
//! the technology of the national grid makes it flow across the whole country. On, power crosses a
//! border only by a line: it carries so much a week, loses a part on the way and reaches a few
//! lines in a row. The states joined by lines form a system; a country may have several.
//!
//! The rules live in the catalogue (`Catalogue::power_lines`), set at load with the switch, which
//! also takes `national_with` from the electricity: `local::national` then answers no for it.

use std::collections::BTreeMap;

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use super::catalogue::Catalogue;
use super::line_works::Asked;
use super::local::{Move, neighbour_moves};
use super::milli;
use super::state::Economy;
use crate::game::GameWorld;
use crate::research::{Stage, TechTree};

/// The good the lines carry.
const GOOD: &str = "electricity";
/// The whole reach of a path: a line spends `REACH / its reach` of it. Divisible by 1 to 8.
const REACH: i64 = 840;
/// The most a line loses, however long.
const WORST_LOSS: i64 = 900;
/// Rounds of offers at each distance: past the first, what full lines cut is asked of the others.
const PASSES: usize = 3;

/// `q` cut in the proportion of `asked` that `have` covers.
fn part(q: Fixed, have: Fixed, asked: Fixed) -> Fixed {
    if asked <= have { q } else { q * have / asked }
}

/// Format of `data/economy/power_lines.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerLinesFile {
    pub grid_tech: String,
    opening_km: i64,
    load_factor: i64,
    plant_dollars_per_kw: f64,
    plant_growth: i64,
    wired: Vec<WiredDef>,
    classes: Vec<LineClassDef>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WiredDef {
    building: String,
    method: String,
    dollars_per_kw: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LineClassDef {
    key: String,
    tech: String,
    megawatts: i64,
    loss: i64,
    reach: i64,
    dollars_per_km: i64,
}

/// A voltage a line can be strung at.
#[derive(Clone, Debug)]
pub struct LineClass {
    pub key: String,
    /// The technology that opens it.
    pub tech: String,
    /// What one circuit carries in a week, MWh.
    pub capacity: Fixed,
    /// Lost each 100 km, per mille.
    pub loss: i64,
    /// Lines of this class in a row power crosses in a week.
    pub reach: i64,
    /// What a kilometre costs, in the dollars of `PowerLinesRules::plant_dollars_per_kw`.
    pub dollars_per_km: i64,
}

#[derive(Clone, Debug)]
pub struct PowerLinesRules {
    pub grid_tech: String,
    pub opening_km: i64,
    pub plant_dollars_per_kw: Fixed,
    /// What new lines bring and the plants for the switches of method that wait make: per mille a
    /// year of what the country's plants make.
    pub plant_growth: i64,
    /// The methods that need a network of their own to use the power: (building, method, dollars of
    /// it per kilowatt it draws).
    wired: Vec<(usize, u8, Fixed)>,
    /// Weakest first.
    pub classes: Vec<LineClass>,
    /// Between the centres of the map states that touch by land, by (lower, higher) id.
    km: BTreeMap<(u16, u16), i64>,
    /// The electricity's place among the local goods (`Catalogue::local`).
    li: usize,
}

impl PowerLinesFile {
    /// `km`: between the centres of the map states that touch by land, by (lower, higher) id.
    pub fn resolve(
        self,
        cat: &Catalogue,
        km: BTreeMap<(u16, u16), i64>,
    ) -> Result<PowerLinesRules, String> {
        let li = cat
            .good(GOOD)
            .and_then(|g| super::local::local_index(cat, g as _))
            .ok_or("electricity is not a local good")?;
        for c in &self.classes {
            if !(1..=8).contains(&c.reach) || c.megawatts <= 0 || c.loss < 0 {
                return Err(format!("line {}: reach 1 to 8, power above zero", c.key));
            }
        }
        if !self.classes.iter().any(|c| c.tech == self.grid_tech) {
            return Err(format!("no line opens with {}", self.grid_tech));
        }
        let wired = (self.wired.iter())
            .map(|w| {
                let kind = cat.building(&w.building)?;
                let method =
                    (cat.buildings[kind].methods.iter()).position(|m| m.key == w.method)?;
                let dollars = Fixed::from_f64_lossy(w.dollars_per_kw);
                Some((kind, method as u8, dollars))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or("wired: unknown building or method")?;
        Ok(PowerLinesRules {
            grid_tech: self.grid_tech,
            opening_km: self.opening_km,
            plant_dollars_per_kw: Fixed::from_f64_lossy(self.plant_dollars_per_kw),
            plant_growth: self.plant_growth,
            wired,
            classes: self
                .classes
                .into_iter()
                .map(|c| LineClass {
                    key: c.key,
                    tech: c.tech,
                    capacity: Fixed::from_ratio(c.megawatts * 168 * self.load_factor, 1000),
                    loss: c.loss,
                    reach: c.reach,
                    dollars_per_km: c.dollars_per_km,
                })
                .collect(),
            km,
            li,
        })
    }
}

impl PowerLinesRules {
    /// What the wires, substations and engines of `method` cost a level of `kind` at productivity
    /// `tfp`, over the building itself: the power it draws, at what the same power of steam plant
    /// costs times their dollars per kilowatt over the plant's. Zero for the methods not `wired`.
    pub fn wires(&self, cat: &Catalogue, kind: usize, method: u8, tfp: Fixed) -> Fixed {
        let Some(&(.., dollars)) = self.wired.iter().find(|w| (w.0, w.1) == (kind, method)) else {
            return Fixed::ZERO;
        };
        let Some(plant) = cat.building(super::line_works::PLANT) else {
            return Fixed::ZERO;
        };
        let good = cat.local[self.li];
        let draws: Fixed = (cat.buildings[kind].methods[usize::from(method)]
            .inputs
            .iter())
        .filter(|(g, _)| *g == good)
        .map(|(_, q)| *q)
        .sum();
        let makes = cat.buildings[plant].methods[0].outputs[0].1;
        super::monthly::level_capital(cat, plant, 0, Fixed::ONE)
            .mul_ratio(draws.raw(), makes.raw())
            .mul_ratio(dollars.raw(), self.plant_dollars_per_kw.raw())
            * tfp
    }

    /// The electricity's place among the local goods.
    pub fn local_index(&self) -> usize {
        self.li
    }

    /// Between the centres of map states `a` and `b`, if they touch by land.
    pub fn km(&self, a: u16, b: u16) -> Option<i64> {
        self.km.get(&(a.min(b), a.max(b))).copied()
    }

    /// The share of the power that comes out of a line of class `class` and `km` long.
    pub fn kept(&self, class: u8, km: i64) -> Fixed {
        let loss = self.classes[usize::from(class)].loss * km / 100;
        milli(1000 - loss.min(WORST_LOSS))
    }

    pub fn capacity(&self, line: &Line) -> Fixed {
        self.classes[usize::from(line.class)].capacity * i64::from(line.circuits)
    }

    /// The circuits of class `class` that carry `load` a week, at least one.
    pub(super) fn circuits(&self, class: u8, load: Fixed) -> u16 {
        let one = self.classes[usize::from(class)].capacity;
        let n = (load / one).to_int_floor();
        let n = if one * n < load { n + 1 } else { n };
        n.clamp(1, i64::from(u16::MAX)) as u16
    }
}

/// The line between two neighbouring states: one at most by border.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// Its two regions (`Economy::regions`), the lower index first.
    pub a: u32,
    pub b: u32,
    /// Index in `PowerLinesRules::classes`.
    pub class: u8,
    pub circuits: u16,
    /// What went in last week, both ways, MWh.
    pub flow: Fixed,
}

/// A line going up, or circuits added to one, or one of a stronger class in its place
/// (`econ::line_works`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineWork {
    /// Its two regions, the lower index first.
    pub a: u32,
    pub b: u32,
    pub class: u8,
    pub circuits: u16,
    /// The end it is strung for, and the power it is to bring there, MWh a week.
    pub to: u32,
    pub load: Fixed,
    /// Paid by the treasury (true) or by the investment fund.
    pub public: bool,
    /// Construction points it costs, and those still missing.
    pub points: Fixed,
    pub left: Fixed,
}

impl LineWork {
    /// Points it can take this week.
    pub(super) fn want(&self) -> Fixed {
        self.left.min(
            self.points
                .mul_ratio(1, super::construction::MIN_WEEKS)
                .max(Fixed::EPSILON),
        )
    }
}

/// A line the player asks the government for (`GameCommand::BuildLine`), checked the day after
/// (`econ::line_works::LineRequests`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRequest {
    pub market: u16,
    /// Its two regions, the lower index first.
    pub a: u32,
    pub b: u32,
    pub class: u8,
    pub circuits: u16,
}

/// The lines of the world; empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerLinesState {
    /// The lines the world starts with are up.
    pub opened: bool,
    /// Sorted by their two regions. One whose ends are in different hands carries nothing, and
    /// stays.
    pub lines: Vec<Line>,
    /// What each region sent by line last week, MWh.
    pub sent: Vec<Fixed>,
    /// The lines going up, in the order they began.
    pub works: Vec<LineWork>,
    /// By region, what its switches of method that wait for power ask, as of its plants' last
    /// look (`yearly::MethodSwitches`); empty before the first.
    pub asked: Vec<Asked>,
    /// By market, the power a week of the lines and of the plants for the switches that wait it
    /// may still start
    /// (`PowerLinesRules::plant_growth`).
    pub due: Vec<Fixed>,
    /// The lines the player asked for that the day did not take yet.
    pub requests: Vec<LineRequest>,
}

impl PowerLinesState {
    pub fn is_empty(&self) -> bool {
        !self.opened && self.lines.is_empty()
    }

    /// Points still missing from the lines the fund (or, `public`, the government) of market `mi`
    /// strings.
    pub fn promised(&self, econ: &Economy, mi: usize, public: bool) -> Fixed {
        self.works
            .iter()
            .filter(|w| w.public == public && usize::from(econ.regions[w.a as usize].market) == mi)
            .map(|w| w.left)
            .sum()
    }

    pub fn due_of(&self, mi: usize) -> Fixed {
        self.due.get(mi).copied().unwrap_or(Fixed::ZERO)
    }

    /// A month more of the pace at which each market, which makes `made` a week at full use, may
    /// start plants for the switches that wait. No more than a year of it is kept, or one plant's
    /// `block` where a year does not reach it.
    pub fn accrue(&mut self, made: &[Fixed], growth: i64, block: Fixed) {
        self.due.resize(made.len(), Fixed::ZERO);
        for (due, made) in self.due.iter_mut().zip(made) {
            let year = made.mul_ratio(growth, 1000);
            *due = (*due + year / 12).min(year.max(block));
        }
    }

    /// What the fund of market `mi` still has to pay for them.
    pub fn owed(&self, cat: &Catalogue, econ: &Economy, mi: usize) -> Fixed {
        cat.construction.map_or(Fixed::ZERO, |cg| {
            self.promised(econ, mi, false) * econ.markets[mi].price[usize::from(cg)]
        })
    }

    /// Points the works ask for this week, by market. One whose ends are in different hands
    /// waits and asks for none.
    pub fn wants(&self, world: &GameWorld) -> Vec<Fixed> {
        let mut out = vec![Fixed::ZERO; world.econ.markets.len()];
        for w in &self.works {
            if let Some(mi) = one_hand(world, w.a, w.b) {
                out[mi] += w.want();
            }
        }
        out
    }

    /// Hands the works of market `mi` (`hands`: that of each work) their part of the points bought
    /// this week, `share` of what each asked. The points paid by its fund and by its government.
    pub fn deliver(&mut self, hands: &[Option<usize>], mi: usize, share: Fixed) -> (Fixed, Fixed) {
        let mut paid = (Fixed::ZERO, Fixed::ZERO);
        for (w, _) in (self.works.iter_mut().zip(hands)).filter(|(_, h)| **h == Some(mi)) {
            let got = w.want() * share;
            w.left -= got;
            if w.public {
                paid.1 += got;
            } else {
                paid.0 += got;
            }
        }
        paid
    }

    /// Puts up the lines whose points are all delivered. `unmet`: the demand for power a region
    /// left unmet this week.
    pub fn finish(&mut self, unmet: impl Fn(usize) -> Fixed) {
        let (done, going): (Vec<LineWork>, Vec<LineWork>) = std::mem::take(&mut self.works)
            .into_iter()
            .partition(|w| w.left <= Fixed::ZERO);
        self.works = going;
        let mut left = BTreeMap::new();
        for w in done {
            // What it was strung for is no longer asked of the next ones: the demand unmet comes
            // first, as when it was offered, and the switches lose only the rest.
            let to = w.to as usize;
            if let Some(asked) = self.asked.get_mut(to) {
                let unmet = left.entry(to).or_insert_with(|| unmet(to));
                super::line_works::serve(asked, unmet, w.load);
            }
            self.raise(&w);
        }
    }

    /// Puts up the finished `w`: circuits added to a line of its class, or a line in the place of
    /// the one there.
    fn raise(&mut self, w: &LineWork) {
        match self.lines.binary_search_by_key(&(w.a, w.b), |l| (l.a, l.b)) {
            Ok(i) => {
                let l = &mut self.lines[i];
                if l.class == w.class {
                    l.circuits = l.circuits.saturating_add(w.circuits);
                } else {
                    l.class = w.class;
                    l.circuits = w.circuits;
                }
            }
            Err(i) => self.lines.insert(
                i,
                Line {
                    a: w.a,
                    b: w.b,
                    class: w.class,
                    circuits: w.circuits,
                    flow: Fixed::ZERO,
                },
            ),
        }
    }
}

impl HashState for PowerLinesState {
    fn hash_state(&self, h: &mut StateHasher) {
        self.opened.hash_state(h);
        h.write_len(self.lines.len());
        for l in &self.lines {
            l.a.hash_state(h);
            l.b.hash_state(h);
            l.class.hash_state(h);
            l.circuits.hash_state(h);
            l.flow.hash_state(h);
        }
        self.sent.hash_state(h);
        // A world saved before anyone put up lines (versions 113 to 117) keeps the hash it was
        // saved with.
        if self.works.is_empty()
            && self.asked.is_empty()
            && self.due.is_empty()
            && self.requests.is_empty()
        {
            return;
        }
        h.write_len(self.works.len());
        for w in &self.works {
            w.a.hash_state(h);
            w.b.hash_state(h);
            w.class.hash_state(h);
            w.circuits.hash_state(h);
            w.to.hash_state(h);
            w.load.hash_state(h);
            w.public.hash_state(h);
            w.points.hash_state(h);
            w.left.hash_state(h);
        }
        h.write_len(self.asked.len());
        for a in &self.asked {
            a.lack.hash_state(h);
            a.worth.hash_state(h);
        }
        self.due.hash_state(h);
        h.write_len(self.requests.len());
        for q in &self.requests {
            q.market.hash_state(h);
            q.a.hash_state(h);
            q.b.hash_state(h);
            q.class.hash_state(h);
            q.circuits.hash_state(h);
        }
    }
}

/// The market that owns both regions, when one country holds them; what is between them works.
pub(super) fn one_hand(world: &GameWorld, a: u32, b: u32) -> Option<usize> {
    let regions = &world.econ.regions;
    let fighting = &world.war.fighting;
    let (ma, mb) = (regions[a as usize].market, regions[b as usize].market);
    (ma == mb && fighting.controller(a, ma) == fighting.controller(b, mb)).then(|| usize::from(ma))
}

/// The market of each work of `works`; `None` for one that waits.
pub fn hands(world: &GameWorld, works: &[LineWork]) -> Vec<Option<usize>> {
    works.iter().map(|w| one_hand(world, w.a, w.b)).collect()
}

/// Whether each line works: its two ends belong to one market and one country holds both.
pub fn live(world: &GameWorld, lines: &[Line]) -> Vec<bool> {
    lines
        .iter()
        .map(|l| one_hand(world, l.a, l.b).is_some())
        .collect()
}

/// The lines as a week finds them.
pub struct Network<'a> {
    rules: &'a PowerLinesRules,
    lines: &'a [Line],
    /// What each line can still take this week; zero where it does not work.
    room: Vec<Fixed>,
    /// Share that comes out of each line.
    kept: Vec<Fixed>,
    /// By region, its working lines: (region at the other end, line).
    near: Vec<Vec<(u32, u32)>>,
}

/// The way from a region with power to spare to one short of it.
struct Route {
    from: u32,
    to: u32,
    kept: Fixed,
    /// Its lines: this range of the list of all routes' lines.
    lines: std::ops::Range<usize>,
}

/// Where the search for routes arrived.
#[derive(Clone, Copy)]
struct Reached {
    /// The search (its end region, plus one) that wrote this.
    by: u32,
    lines: u8,
    spent: i64,
    kept: Fixed,
    /// The next region and line towards the end.
    next: (u32, u32),
}

impl<'a> Network<'a> {
    pub fn new(
        rules: &'a PowerLinesRules,
        econ: &Economy,
        lines: &'a [Line],
        live: &[bool],
    ) -> Self {
        let mut near = vec![Vec::new(); econ.regions.len()];
        let mut room = vec![Fixed::ZERO; lines.len()];
        let mut kept = vec![Fixed::ZERO; lines.len()];
        for (i, l) in lines.iter().enumerate().filter(|(i, _)| live[*i]) {
            let (a, b) = (&econ.regions[l.a as usize], &econ.regions[l.b as usize]);
            let Some(km) = rules.km(a.state, b.state) else {
                continue;
            };
            near[l.a as usize].push((l.b, i as u32));
            near[l.b as usize].push((l.a, i as u32));
            room[i] = rules.capacity(l);
            kept[i] = rules.kept(l.class, km);
        }
        Self {
            rules,
            lines,
            room,
            kept,
            near,
        }
    }

    /// Takes what went through last week out of the room of each line.
    pub fn after_last_week(mut self) -> Self {
        for (room, l) in self.room.iter_mut().zip(self.lines) {
            *room = (*room - l.flow).max(Fixed::ZERO);
        }
        self
    }

    /// Sends the spare power to the regions short of it, the nearest first, by number of lines.
    /// At each distance a region offers all it still has to those it reaches, by their shortage;
    /// one offered more than it lacks takes what it lacks, and a line asked for more than it
    /// carries cuts every flow through it alike. What it cut is asked again of the other ways, up
    /// to `PASSES` rounds. A pair uses one way only: the fewest lines, then the least loss.
    /// Nothing depends on the order of the regions but a tie between ways.
    pub fn send(&mut self, mut spare: Vec<Fixed>, mut short: Vec<Fixed>) -> Vec<Move> {
        let mut out = Vec::new();
        let (routes, path) = self.routes(&spare, &short);
        for routes in &routes {
            for _ in 0..PASSES {
                if !self.pass(routes, &path, &mut spare, &mut short, &mut out) {
                    break;
                }
            }
        }
        out
    }

    /// One round of offers along `routes`, all of one distance. Whether a full line cut a flow.
    fn pass(
        &mut self,
        routes: &[Route],
        path: &[u32],
        spare: &mut [Fixed],
        short: &mut [Fixed],
        out: &mut Vec<Move>,
    ) -> bool {
        let open: Vec<&Route> = routes
            .iter()
            .filter(|r| {
                spare[r.from as usize].is_positive()
                    && short[r.to as usize].is_positive()
                    && (path[r.lines.clone()].iter()).all(|&l| self.room[l as usize].is_positive())
            })
            .collect();
        let mut wanted = vec![Fixed::ZERO; spare.len()];
        for r in &open {
            wanted[r.from as usize] += short[r.to as usize];
        }
        let mut offered = vec![Fixed::ZERO; spare.len()];
        let mut sent: Vec<Fixed> = open
            .iter()
            .map(|r| {
                let (from, to) = (r.from as usize, r.to as usize);
                let q = spare[from] * short[to] / wanted[from];
                offered[to] += q * r.kept;
                q
            })
            .collect();
        let mut load = vec![Fixed::ZERO; self.lines.len()];
        for (r, q) in open.iter().zip(&mut sent) {
            *q = part(*q, short[r.to as usize], offered[r.to as usize]);
            for &l in &path[r.lines.clone()] {
                load[l as usize] += *q;
            }
        }
        // All the cuts from the room the round began with.
        let mut cut = false;
        for (r, q) in open.iter().zip(&mut sent) {
            let fits = path[r.lines.clone()]
                .iter()
                .map(|&l| part(*q, self.room[l as usize], load[l as usize]))
                .min()
                .unwrap_or(*q);
            cut |= fits < *q;
            *q = fits;
        }
        for (r, q) in open.iter().zip(sent) {
            let q = q.min(spare[r.from as usize]);
            let arrives = (q * r.kept).min(short[r.to as usize]);
            if !arrives.is_positive() {
                continue;
            }
            spare[r.from as usize] -= q;
            short[r.to as usize] -= arrives;
            for &l in &path[r.lines.clone()] {
                let room = &mut self.room[l as usize];
                *room = (*room - q).max(Fixed::ZERO);
            }
            out.push(Move {
                from: r.from,
                to: r.to,
                sent: q,
                arrives,
            });
        }
        cut
    }

    /// The ways from the regions with power to spare to those short of it, by number of lines
    /// (one first), and the lines of all of them.
    fn routes(&self, spare: &[Fixed], short: &[Fixed]) -> (Vec<Vec<Route>>, Vec<u32>) {
        let mut routes: Vec<Vec<Route>> = Vec::new();
        let mut path = Vec::new();
        let mut reached = vec![
            Reached {
                by: 0,
                lines: 0,
                spent: 0,
                kept: Fixed::ZERO,
                next: (0, 0),
            };
            spare.len()
        ];
        let (mut edge, mut beyond) = (Vec::new(), Vec::new());
        for end in (0..short.len()).filter(|&i| short[i].is_positive()) {
            if self.near[end].is_empty() {
                continue;
            }
            let by = end as u32 + 1;
            reached[end] = Reached {
                by,
                lines: 0,
                spent: 0,
                kept: Fixed::ONE,
                next: (end as u32, 0),
            };
            edge.clear();
            edge.push(end as u32);
            let mut lines = 0;
            while !edge.is_empty() {
                lines += 1;
                beyond.clear();
                for &at in &edge {
                    let here = reached[at as usize];
                    for &(other, l) in &self.near[at as usize] {
                        let class = usize::from(self.lines[l as usize].class);
                        let spent = here.spent + REACH / self.rules.classes[class].reach;
                        if spent > REACH {
                            continue;
                        }
                        let kept = here.kept * self.kept[l as usize];
                        let there = &mut reached[other as usize];
                        if there.by == by {
                            // A shorter way, or one as short that loses no more.
                            if there.lines < lines
                                || (there.kept, std::cmp::Reverse(there.next.0))
                                    >= (kept, std::cmp::Reverse(at))
                            {
                                continue;
                            }
                        } else {
                            beyond.push(other);
                        }
                        *there = Reached {
                            by,
                            lines,
                            spent,
                            kept,
                            next: (at, l),
                        };
                    }
                }
                for &from in &beyond {
                    if !spare[from as usize].is_positive() {
                        continue;
                    }
                    let start = path.len();
                    let mut at = from;
                    while at as usize != end {
                        let (next, l) = reached[at as usize].next;
                        path.push(l);
                        at = next;
                    }
                    if routes.len() < usize::from(lines) {
                        routes.resize_with(usize::from(lines), Vec::new);
                    }
                    routes[usize::from(lines) - 1].push(Route {
                        from,
                        to: end as u32,
                        kept: reached[from as usize].kept,
                        lines: start..path.len(),
                    });
                }
                std::mem::swap(&mut edge, &mut beyond);
            }
        }
        (routes, path)
    }
}

/// The lines in the week's clearing (`local::clear`).
pub struct PowerWeek<'a> {
    rules: &'a PowerLinesRules,
    world: &'a GameWorld,
    /// The markets where power already flowed across the whole country before the lines.
    grids: Vec<bool>,
    pub state: PowerLinesState,
}

impl<'a> PowerWeek<'a> {
    /// `None` with the switch off.
    pub fn new(cat: &'a Catalogue, tree: Option<&TechTree>, world: &'a GameWorld) -> Option<Self> {
        let rules = cat.power_lines.as_deref()?;
        let grid = tree.and_then(|t| t.tech(&rules.grid_tech));
        Some(Self {
            rules,
            world,
            grids: (0..world.econ.markets.len())
                .map(|mi| {
                    grid.and_then(|t| world.research.stage.get(mi)?.get(t))
                        .is_some_and(|s| *s >= Stage::Industrial)
                })
                .collect(),
            state: world.power_lines.clone(),
        })
    }

    pub fn local_index(&self) -> usize {
        self.rules.li
    }

    /// The week's flows, from what each region has to spare and what it lacks. The first week
    /// strings the lines the world starts with.
    pub fn moves(&mut self, spare: &[Fixed], short: &[Fixed]) -> Vec<Move> {
        if !self.state.opened {
            self.open(spare, short);
        }
        let live = live(self.world, &self.state.lines);
        let mut net = Network::new(self.rules, &self.world.econ, &self.state.lines, &live);
        let before = net.room.clone();
        let moves = net.send(spare.to_vec(), short.to_vec());
        let after = net.room;
        for (l, (b, a)) in self
            .state
            .lines
            .iter_mut()
            .zip(before.into_iter().zip(after))
        {
            l.flow = b - a;
        }
        self.state.sent = vec![Fixed::ZERO; spare.len()];
        for m in &moves {
            self.state.sent[m.from as usize] += m.sent;
        }
        moves
    }

    /// Lines of the weakest class where the free exchange between neighbours would send power this
    /// week, with room for it, none longer than `opening_km`. A country whose power already
    /// flowed freely gets a line of the grid's class on each of its inner borders, with room for
    /// half again what the needier end lacks or has to spare.
    fn open(&mut self, spare: &[Fixed], short: &[Fixed]) {
        let (rules, econ) = (self.rules, &self.world.econ);
        let grids = &self.grids;
        let has_grid = |ri: u32| grids[usize::from(econ.regions[ri as usize].market)];
        let class = rules
            .classes
            .iter()
            .position(|c| c.tech == rules.grid_tech)
            .unwrap_or(0) as u8;
        let mut loads: BTreeMap<(u32, u32), (u8, Fixed)> = BTreeMap::new();
        for m in neighbour_moves(econ, |ri| has_grid(ri as u32), spare, short) {
            let key = (m.from.min(m.to), m.from.max(m.to));
            loads.entry(key).or_insert((0, Fixed::ZERO)).1 += m.sent;
        }
        let km = |a: u32, b: u32| {
            rules.km(
                econ.regions[a as usize].state,
                econ.regions[b as usize].state,
            )
        };
        loads.retain(|&(a, b), _| km(a, b).is_some_and(|km| km <= rules.opening_km));
        let swing = |ri: usize| spare[ri] + short[ri];
        for (ri, r) in econ.regions.iter().enumerate() {
            for &n in r.neighbours.iter().filter(|&&n| n as usize > ri) {
                if has_grid(ri as u32) && km(ri as u32, n).is_some() {
                    let load = swing(ri).max(swing(n as usize)).mul_ratio(3, 2);
                    loads.insert((ri as u32, n), (class, load));
                }
            }
        }
        let known: Vec<(u32, u32)> = self.state.lines.iter().map(|l| (l.a, l.b)).collect();
        let new =
            loads
                .into_iter()
                .filter(|(k, _)| !known.contains(k))
                .map(|((a, b), (class, load))| Line {
                    a,
                    b,
                    class,
                    circuits: rules.circuits(class, load),
                    flow: Fixed::ZERO,
                });
        self.state.lines.extend(new);
        self.state.lines.sort_by_key(|l| (l.a, l.b));
        self.state.opened = true;
    }
}

/// What the lines can bring to each region on top of last week's: `spare` is what each could
/// still make beyond its own use and `want` what it would like to use beyond that.
pub fn could_arrive(
    rules: &PowerLinesRules,
    world: &GameWorld,
    spare: Vec<Fixed>,
    want: Vec<Fixed>,
) -> Vec<Fixed> {
    let lines = &world.power_lines.lines;
    let mut out = vec![Fixed::ZERO; spare.len()];
    let live = live(world, lines);
    let mut net = Network::new(rules, &world.econ, lines, &live).after_last_week();
    for m in net.send(spare, want) {
        out[m.to as usize] += m.arrives;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A save of versions 113 to 117 with lines keeps the hash it recorded, or it would not load;
    /// what came after counts as soon as there is any.
    #[test]
    fn the_hash_of_before_the_works_stands() {
        let of = |s: &PowerLinesState| {
            let mut h = StateHasher::new();
            s.hash_state(&mut h);
            h.finish()
        };
        let old = PowerLinesState {
            opened: true,
            lines: vec![Line {
                a: 1,
                b: 2,
                class: 1,
                circuits: 3,
                flow: Fixed::from_int(5),
            }],
            sent: vec![Fixed::ONE, Fixed::ZERO],
            ..Default::default()
        };
        // As version 117 wrote it down.
        let mut h = StateHasher::new();
        true.hash_state(&mut h);
        h.write_len(1);
        1u32.hash_state(&mut h);
        2u32.hash_state(&mut h);
        1u8.hash_state(&mut h);
        3u16.hash_state(&mut h);
        Fixed::from_int(5).hash_state(&mut h);
        vec![Fixed::ONE, Fixed::ZERO].hash_state(&mut h);
        assert_eq!(of(&old), h.finish());
        let due = PowerLinesState {
            due: vec![Fixed::ZERO],
            ..old.clone()
        };
        assert_ne!(of(&due), of(&old));
    }

    /// Regions in a row, 100 km apart, each with a line to the next, of these classes and
    /// circuits. A circuit of class 0 carries 100 a week, of class 1, 400.
    fn row(lines: &[(u8, u16)]) -> (PowerLinesRules, Economy, Vec<Line>) {
        let class = |capacity: i64, loss: i64, reach: i64| LineClass {
            key: String::new(),
            tech: String::new(),
            capacity: Fixed::from_int(capacity),
            loss,
            reach,
            dollars_per_km: 1,
        };
        let n = lines.len() as u32;
        let rules = PowerLinesRules {
            grid_tech: String::new(),
            opening_km: 500,
            plant_dollars_per_kw: Fixed::ONE,
            plant_growth: 100,
            wired: Vec::new(),
            classes: vec![class(100, 100, 2), class(400, 0, 4)],
            km: (0..n as u16).map(|i| ((i, i + 1), 100)).collect(),
            li: 0,
        };
        let econ = Economy {
            regions: (0..=n)
                .map(|i| {
                    let mut r = super::super::local::tests::region(Vec::new());
                    r.state = i as u16;
                    r
                })
                .collect(),
            ..Economy::default()
        };
        let lines = (0..n)
            .zip(lines)
            .map(|(i, &(class, circuits))| Line {
                a: i,
                b: i + 1,
                class,
                circuits,
                flow: Fixed::ZERO,
            })
            .collect();
        (rules, econ, lines)
    }

    /// What arrives at each region of the row.
    fn arrivals(lines: &[(u8, u16)], live: &[bool], spare: &[i64], short: &[i64]) -> Vec<Fixed> {
        let (rules, econ, lines) = row(lines);
        let fx = |v: &[i64]| v.iter().map(|x| Fixed::from_int(*x)).collect::<Vec<_>>();
        let mut net = Network::new(&rules, &econ, &lines, live);
        let mut out = vec![Fixed::ZERO; spare.len()];
        let mut gave = out.clone();
        for m in net.send(fx(spare), fx(short)) {
            out[m.to as usize] += m.arrives;
            gave[m.from as usize] += m.sent;
        }
        for i in 0..out.len() {
            assert!(gave[i] <= Fixed::from_int(spare[i]));
            assert!(out[i] <= Fixed::from_int(short[i]));
        }
        out
    }

    fn int(n: i64) -> Fixed {
        Fixed::from_int(n)
    }

    #[test]
    fn a_line_loses_a_part_and_carries_so_much() {
        // 100 go in, a tenth stays on the way.
        assert_eq!(
            arrivals(&[(0, 1)], &[true], &[500, 0], &[0, 300])[1],
            int(90)
        );
        // Two circuits carry twice as much.
        assert_eq!(
            arrivals(&[(0, 2)], &[true], &[500, 0], &[0, 300])[1],
            int(180)
        );
        // Nobody gets more than it lacks.
        assert_eq!(
            arrivals(&[(0, 2)], &[true], &[500, 0], &[0, 45])[1],
            int(45)
        );
    }

    #[test]
    fn a_line_that_does_not_work_carries_nothing() {
        assert_eq!(
            arrivals(&[(0, 1)], &[false], &[500, 0], &[0, 300])[1],
            int(0)
        );
    }

    #[test]
    fn power_reaches_two_weak_lines_and_not_three() {
        let two = arrivals(&[(0, 1); 2], &[true; 2], &[500, 0, 0], &[0, 0, 50]);
        assert_eq!(two[2], int(50));
        let three = arrivals(&[(0, 1); 3], &[true; 3], &[500, 0, 0, 0], &[0, 0, 0, 50]);
        assert_eq!(three[3], int(0));
        // One weak line is half of the reach: two strong ones are the other half.
        let ways = [(1, 1), (0, 1), (1, 1)];
        let mixed = arrivals(&ways, &[true; 3], &[500, 0, 0, 0], &[0, 0, 0, 50]);
        assert_eq!(mixed[3], int(50));
        let ways = [(1, 1), (0, 1), (0, 1)];
        let mixed = arrivals(&ways, &[true; 3], &[500, 0, 0, 0], &[0, 0, 0, 50]);
        assert_eq!(mixed[3], int(0));
    }

    #[test]
    fn the_nearest_is_served_first() {
        let got = arrivals(&[(1, 1); 2], &[true; 2], &[100, 0, 0], &[0, 80, 80]);
        assert_eq!(got, [int(0), int(80), int(20)]);
    }

    #[test]
    fn each_side_sends_what_its_line_carries() {
        // Each side sends what its own line carries, whatever it has to spare.
        let got = arrivals(
            &[(1, 1), (1, 1)],
            &[true; 2],
            &[1000, 0, 600],
            &[0, 1000, 0],
        );
        assert_eq!(got[1], int(800));
    }

    #[test]
    fn what_the_nearest_leaves_of_a_line_goes_on() {
        // The nearer one takes 300 of the 400 the first line carries.
        let got = arrivals(&[(1, 1); 2], &[true; 2], &[1000, 0, 0], &[0, 300, 300]);
        assert_eq!(got, [int(0), int(300), int(100)]);
    }

    #[test]
    fn the_order_of_the_regions_does_not_matter() {
        let one = arrivals(
            &[(0, 1), (1, 1), (0, 2)],
            &[true; 3],
            &[70, 0, 0, 260],
            &[0, 90, 130, 0],
        );
        let mut other = arrivals(
            &[(0, 2), (1, 1), (0, 1)],
            &[true; 3],
            &[260, 0, 0, 70],
            &[0, 130, 90, 0],
        );
        other.reverse();
        assert_eq!(one, other);
    }

    #[test]
    fn a_finished_line_serves_the_demand_unmet_first() {
        let int = Fixed::from_int;
        let work = |a: u32, load: i64| LineWork {
            a,
            b: 2,
            class: 0,
            circuits: 1,
            to: 2,
            load: int(load),
            public: false,
            points: Fixed::ONE,
            left: Fixed::ZERO,
        };
        let asked = Asked {
            lack: int(100),
            worth: int(1000),
        };
        let mut state = PowerLinesState {
            asked: vec![Asked::default(), Asked::default(), asked],
            works: vec![work(0, 20), work(1, 50)],
            ..Default::default()
        };
        // 30 unmet: the first line takes 20 of them; the second the other 10, and 40 of the 100
        // the switches ask.
        state.finish(|region| if region == 2 { int(30) } else { Fixed::ZERO });
        assert!(state.works.is_empty() && state.lines.len() == 2);
        assert_eq!(state.asked[2].lack, int(60));
        assert_eq!(state.asked[2].worth, int(600));
    }
}
