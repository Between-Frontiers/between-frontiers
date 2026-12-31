//! Phase 2 on the engine: research effort, the four stages of every technology in every
//! country, and what they change in the economy (productivity by building group, demography,
//! literacy). Rules in `docs/research.pt-BR.md`.

use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, ResourceId, System, TickCtx};
use laplace_schelling::{Date, Fixed};

use crate::demography::education::{ENROLS, SCHOOL_LEVELS, WHOLE};
use crate::econ::public::{CARE_PER_PERSON, coverage};
use crate::econ::week::ECON;
use crate::econ::{Catalogue, Unlocks, milli};
use crate::economy::BUILDING_GROUPS;
use crate::game::GameWorld;
use crate::research::{EFFECTS, Practice, ResearchState, Stage, TechTree};
use crate::tech_orders::{Form, OrdersSetup, TechOrders, practice_month};

pub const RESEARCH: ResourceId = ResourceId(11);

/// Research points a year of a thousand literate researchers at the bench makes, before the
/// duplication of effort. Calibrated so that the leader keeps the dates of the frontier
/// (`docs/research.pt-BR.md`, "Pesquisa que custa").
pub const POINTS_PER_EFFORT: Fixed = milli(42_900);

/// Share of R&D spending that is not pay (instruments, materials, services): what a laboratory
/// short of its inputs loses at most. Median of the 2021 shares in Eurostat `rd_e_gerdcost`
/// (personnel 38.6-66.5 % in six countries; `data/economy/buildings.ron`, "laboratory").
const INSTRUMENT_SHARE: Fixed = milli(440);

/// `effort^(3/4)`: doubling the researchers less than doubles the ideas, because they step on
/// each other's toes (the duplication of the idea production function, `λ = 3/4` in the
/// robustness case of Bloom, Jones, Van Reenen and Webb 2020).
fn duplicated(effort: Fixed) -> Fixed {
    let sqrt = |x: Fixed| -> Fixed {
        let raw = u128::try_from(x.raw().max(0)).unwrap_or(0) * 1000;
        Fixed::from_raw(i64::try_from(raw.isqrt()).unwrap_or(i64::MAX))
    };
    let root = sqrt(effort);
    root * sqrt(root)
}
/// Share of the effort spent on new science; the rest builds prototypes of what is known.
const SCIENCE_SHARE: Fixed = milli(700);
/// How much cheaper it is to learn what the whole world already knows.
const SPILLOVER: Fixed = milli(750);
/// A prototype costs this share of the science.
pub(crate) const PROTOTYPE_COST: Fixed = milli(500);
/// Years from industry to everywhere in an average country.
const DIFFUSION_YEARS: i64 = 10;
/// Years an average literate country takes to copy a stage of what others already make.
const IMITATION_YEARS: i64 = 5;
/// Years for a technology made abroad to reach full use at home (vaccines, the pill) without
/// being made there.
const ADOPTION_YEARS: i64 = 15;
/// Least reach of the service that spreads a practice (design value, docs/research.pt-BR.md,
/// "Caminho da prática").
const LEAST_REACH: Fixed = milli(250);

pub struct Research {
    pub cat: Arc<Catalogue>,
    pub tree: Arc<TechTree>,
    /// `game::Switches::small_market_wage_floor`.
    pub wage_floor: bool,
    /// `game::Switches::foreign_technique`: foreign plants speed up imitation and diffusion.
    pub foreign_technique: bool,
    /// The nuclear programme (N1, N2), with `Switches::war`: the money it delivered is credited
    /// to its chain, it is the state buyer of its prototypes, and weapons are imitated slower.
    pub programme: Option<Arc<crate::war::programme::ProgrammeSetup>>,
    /// The technologies the state orders (`Switches::tech_orders`); `None` off.
    pub orders: Option<Arc<OrdersSetup>>,
}

/// Share of the levels of the buildings each technology serves (`Tech::methods`) that foreign
/// owners hold in each country, `[country][tech]` (`docs/foreign-capital.pt-BR.md`, C5): the
/// plant a foreigner built brings its technique, its engineers and its suppliers, and what it
/// shows is copied around it. A stake counts the share the contract has not passed to the local
/// partner. `None` where no plant is foreign.
fn foreign_shares(
    world: &GameWorld,
    tree: &TechTree,
    n: usize,
    nk: usize,
    year: i32,
) -> Option<Vec<Vec<Fixed>>> {
    if world.foreign.stakes.is_empty() {
        return None;
    }
    let econ = &world.econ;
    let mut levels = vec![vec![0i64; nk]; n];
    for r in &econ.regions {
        let c = usize::from(r.market);
        if c >= n {
            continue;
        }
        for p in &r.plants {
            if let Some(l) = levels[c].get_mut(usize::from(p.kind)) {
                *l += p.levels.max(0);
            }
        }
    }
    let mut foreign = vec![vec![Fixed::ZERO; nk]; n];
    for s in world.foreign.stakes() {
        let c = usize::from(econ.regions[s.region as usize].market);
        if c < n && usize::from(s.kind) < nk {
            foreign[c][usize::from(s.kind)] += s.foreign_share(year) * s.levels;
        }
    }
    let shares = (0..n)
        .map(|c| {
            tree.techs
                .iter()
                .map(|t| {
                    let mut kinds: Vec<usize> =
                        t.methods.iter().map(|(b, _)| usize::from(*b)).collect();
                    kinds.sort_unstable();
                    kinds.dedup();
                    let all: i64 = kinds.iter().filter_map(|&k| levels[c].get(k)).sum();
                    if all <= 0 {
                        return Fixed::ZERO;
                    }
                    let own: Fixed = kinds
                        .iter()
                        .filter_map(|&k| foreign[c].get(k))
                        .copied()
                        .sum();
                    (own / all).clamp(Fixed::ZERO, Fixed::ONE)
                })
                .collect()
        })
        .collect();
    Some(shares)
}

impl Research {
    /// What this month's research would make of each technology in country `c` with no order there:
    /// the laboratories, the buyer and imitation. The screen of the orders asks it, for a country
    /// with an order and for one that is only thinking of it ([`crate::tech_orders::Means::alone`]);
    /// and, for a technology at science, what the month would make of its industry were the prototype
    /// ready ([`crate::tech_orders::Means::later`]), else zero.
    pub fn alone_all(&self, date: Date, world: &GameWorld, c: usize) -> Vec<(Fixed, Fixed)> {
        let now = &world.research;
        if now.stage.get(c).is_none() || now.progress.get(c).is_none() {
            return Vec::new();
        }
        let mut orders = world.tech_orders.clone();
        (orders.rows).retain(|o| usize::from(o.country) != c || o.form() != Form::Order);
        let made = |from: &ResearchState| -> Vec<Fixed> {
            let after = self.month(date, world, from, Some(orders.clone())).state;
            (0..from.stage[c].len())
                .map(|t| {
                    if after.stage[c][t] == from.stage[c][t] {
                        after.progress[c][t] - from.progress[c][t]
                    } else {
                        Fixed::ONE - from.progress[c][t]
                    }
                })
                .collect()
        };
        let mut ready = now.clone();
        let mut waits = vec![false; now.stage[c].len()];
        for (t, waits) in waits.iter_mut().enumerate() {
            if now.stage[c][t] == Stage::Science && !self.tree.is_practice(t) {
                *waits = true;
                ready.stage[c][t] = Stage::Prototype;
                ready.progress[c][t] = Fixed::ZERO;
            }
        }
        let later = made(&ready);
        (made(now).into_iter().zip(later).zip(waits))
            .map(|((now, later), waits)| (now, if waits { later } else { Fixed::ZERO }))
            .collect()
    }

    /// [`Research::alone_all`] of the stage under way of one technology.
    pub fn alone(&self, date: Date, world: &GameWorld, c: usize, t: usize) -> Fixed {
        let all = self.alone_all(date, world, c);
        all.get(t).map_or(Fixed::ZERO, |a| a.0)
    }

    /// A month of research from `from`, the world's own but for a question, under `orders`.
    fn month(
        &self,
        date: Date,
        world: &GameWorld,
        from: &ResearchState,
        mut orders: Option<TechOrders>,
    ) -> ResearchChanges {
        let tree = &*self.tree;
        let cat = &*self.cat;
        let year = date.year;
        let mut state = from.clone();
        let n = state.stage.len().min(world.econ.markets.len());
        let nt = tree.techs.len();
        let facts = facts(cat, world);
        let services = if tree.has_practices() {
            services(cat, world)
        } else {
            Vec::new()
        };
        let world_gdp: Fixed = facts.iter().map(|f| f.gdp).sum::<Fixed>().max(milli(1));
        // The yardstick of a researcher's quality: the wage of the best-paid economy among those
        // with at least 1 % of world output (a microstate does not set it).
        let wages = crate::econ::monthly::market_wages(&world.econ, self.wage_floor);
        let world_wage = wages
            .iter()
            .zip(&facts)
            .filter(|(_, f)| f.gdp * 100 >= world_gdp)
            .map(|(w, _)| *w)
            .max()
            .unwrap_or(Fixed::ZERO);
        let unlocks = Unlocks::new(cat, year, Some(tree), from);

        // Share of world GDP at or past each stage, by technology.
        let share_at = |stage: Stage| -> Vec<Fixed> {
            (0..nt)
                .map(|t| {
                    let g: Fixed = (0..n)
                        .filter(|&c| from.stage[c][t] >= stage)
                        .map(|c| facts[c].gdp)
                        .sum();
                    g / world_gdp
                })
                .collect()
        };
        let known = share_at(Stage::Science);
        let industrial = share_at(Stage::Industrial);
        let diffused = share_at(Stage::Diffused);

        // Demand for each good in each market and in the world, at market prices.
        let ng = cat.goods.len();
        let mut world_demand = vec![Fixed::ZERO; ng];
        for m in &world.econ.markets {
            for (g, d) in world_demand.iter_mut().enumerate() {
                *d += m.demand[g] * m.price[g];
            }
        }
        // Goods each technology serves: what its methods make, and the goods it brings.
        let served: Vec<Vec<u16>> = tree
            .techs
            .iter()
            .map(|t| {
                let mut goods: Vec<u16> = t.goods.clone();
                for &(b, m) in &t.methods {
                    for (g, _) in &cat.buildings[b as usize].methods[m as usize].outputs {
                        goods.push(*g);
                    }
                }
                goods.sort_unstable();
                goods.dedup();
                goods
            })
            .collect();

        let requirements_met = |c: usize, t: usize, stages: &[Stage]| {
            tree.techs[t]
                .requires
                .iter()
                .all(|&r| stages[r as usize] >= Stage::Science)
                && c < n
        };
        // What the world already makes reaches a country through the channel its laws open
        // (trade and foreign capital): the cheaper prototypes, the push of foreign industry and
        // imitation scale with it. Published science crosses closed borders far more easily: its
        // spillover takes the same channel lifted to a high floor. Fully open, both are one.
        let science_cost = |t: usize, channel: Fixed| -> Fixed {
            let tech = &tree.techs[t];
            Fixed::from_int(i64::from(tech.cost))
                * (Fixed::ONE
                    - SPILLOVER * known[t] * crate::foreign_capital::science_channel(channel))
                * ahead(year, tech.science_from())
        };

        let foreign = if self.foreign_technique {
            foreign_shares(world, tree, n, cat.buildings.len(), year)
        } else {
            None
        };
        // How much faster a technology spreads in country `c` for its foreign plants (C5); one
        // where none is foreign. The law's transfer to a local partner waits for the contract
        // terms in the laws.
        let spread = |c: usize, t: usize| -> Fixed {
            foreign.as_ref().map_or(Fixed::ONE, |f| {
                crate::foreign_capital::transfer_rate(f[c][t], Fixed::ZERO)
            })
        };

        let mut paid = vec![Fixed::ZERO; n];
        for c in 0..n {
            let f = &facts[c];
            let boost = Fixed::ONE + state.effects[c][3] * 2;
            // Research is the researchers the laboratories employ, which the state and the firms
            // pay for, counted by quality: each at his country's wage over the best-paid large
            // economy's, at most one (R&D spending deflated by a common wage is a
            // quality-adjusted number of researchers, Bloom et al. 2020, p. 1113). Not every
            // engineer in the country: a poor country's cheap researcher counts for what he
            // costs.
            let quality = if world_wage > Fixed::ZERO {
                (wages.get(c).copied().unwrap_or(Fixed::ZERO) / world_wage)
                    .clamp(Fixed::ZERO, Fixed::ONE)
            } else {
                Fixed::ONE
            };
            let effort = Fixed::from_ratio(f.research, 1000) * quality;
            let points = duplicated(effort) * POINTS_PER_EFFORT * boost / 12;
            state.points[c] = points;
            // Every month, so that a new country or a treaty never leaves a practice at a prototype.
            if let Some(service) = services.get(c) {
                for (t, tech) in tree.techs.iter().enumerate() {
                    let Some(practice) = tech.practice else {
                        continue;
                    };
                    let (mut stage, mut progress) =
                        tech.without_prototype(state.stage[c][t], state.progress[c][t]);
                    // The school is no programme: its stage is what the enrolment shows.
                    // Until the first school year of a campaign there is none to read: 1925 holds.
                    if let Some(cuts) = practice.cuts()
                        && !world.education.regions.is_empty()
                    {
                        let enrolment = service.enrolment[cuts.level];
                        if stage != Stage::Unknown || enrolment >= cuts.innovation {
                            (stage, progress) = cuts.read(stage, enrolment);
                        }
                    }
                    state.stage[c][t] = stage;
                    state.progress[c][t] = progress;
                    let firsts = &mut state.firsts[t];
                    firsts[Stage::Prototype as usize] = 0;
                    for s in [Stage::Science, Stage::Industrial, Stage::Diffused] {
                        if stage >= s && firsts[s as usize] == 0 {
                            firsts[s as usize] = year;
                        }
                    }
                }
            }
            let stages = state.stage[c].clone();
            // What the state ordered (`Switches::tech_orders`): the month its money and its people
            // make, and the people it takes off everything else.
            let whole = points;
            let mut points = points;
            let mut ordered = None;
            if let (Some(setup), Some(orders)) = (self.orders.as_deref(), orders.as_mut())
                && let Some(o) = (orders.rows.iter_mut())
                    .find(|o| usize::from(o.country) == c && o.form() == Form::Order)
                && let t = usize::from(o.tech)
                && let Some(step) = setup.step(tree, t, stages[t], year)
            {
                let (made, held) = o.advance(setup, step, points);
                points -= held;
                ordered = Some((t, made, state.progress[c][t]));
            }
            let channel = imitation_channel(world.econ.markets.get(c));

            // A programme-only technology (the production reactor) is out of reach without a
            // nuclear programme: no civil research, prototype, industry or imitation.
            let in_programme = self
                .programme
                .as_deref()
                .is_some_and(|_| world.war.nuclear.of(c as u16).is_some());
            let allowed = |t: usize| in_programme || !tree.techs[t].programme_only;
            // New science: the chosen technology, or what it still requires; without one, the
            // cheapest open.
            let open = |t: usize| {
                stages[t] == Stage::Unknown && requirements_met(c, t, &stages) && allowed(t)
            };
            let target = state.focus[c]
                .map(usize::from)
                .filter(|&t| t < nt)
                .and_then(|t| tree.next_toward(&stages, t, in_programme))
                .or_else(|| {
                    (0..nt)
                        .filter(|&t| open(t))
                        .min_by_key(|&t| (science_cost(t, channel), t))
                });
            if let Some(t) = target {
                state.progress[c][t] +=
                    points * SCIENCE_SHARE / science_cost(t, channel).max(milli(1));
            }

            // The nuclear programme's month: its money delivered goes to the first technology
            // of its chain still to understand or to prototype, at the programme's price of a
            // point of cost, with the same penalty for being ahead of history.
            let programme = self
                .programme
                .as_deref()
                .and_then(|ps| world.war.nuclear.of(c as u16).map(|p| (ps, p.month)));
            if let Some((ps, money)) = programme {
                let next = ps.chain.iter().copied().find(|&t| {
                    (stages[t] == Stage::Unknown && requirements_met(c, t, &stages))
                        || stages[t] == Stage::Science
                });
                if let Some(t) = next {
                    let tech = &tree.techs[t];
                    let (base, history) = if stages[t] == Stage::Unknown {
                        (Fixed::ONE, tech.science_from())
                    } else {
                        (PROTOTYPE_COST, tech.demonstrated)
                    };
                    let cost = Fixed::from_int(i64::from(tech.cost))
                        * Fixed::from_int(i64::from(ps.rule.dollars_per_cost))
                        * base
                        * ahead(year, history);
                    if cost.is_positive() {
                        state.progress[c][t] += money / cost;
                    }
                }
            }

            // Prototypes of what is understood.
            let at_science: Vec<usize> = (0..nt)
                .filter(|&t| stages[t] == Stage::Science && allowed(t) && !tree.is_practice(t))
                .collect();
            if !at_science.is_empty() {
                let each =
                    |points: Fixed| points * (Fixed::ONE - SCIENCE_SHARE) / at_science.len() as i64;
                for &t in &at_science {
                    // Without the order, its technology would have its part of all of them.
                    let of_it = ordered.is_some_and(|(o, ..)| o == t);
                    let each = each(if of_it { whole } else { points });
                    let tech = &tree.techs[t];
                    let cost = Fixed::from_int(i64::from(tech.cost))
                        * PROTOTYPE_COST
                        * (Fixed::ONE - SPILLOVER * industrial[t] * channel)
                        * ahead(year, tech.demonstrated);
                    state.progress[c][t] += each / cost.max(milli(1));
                }
            }

            // Prototype to industry: needs a buyer.
            let per_head = if f.population > 0 {
                f.gdp / f.population
            } else {
                Fixed::ZERO
            };
            let m = &world.econ.markets[c];
            for t in 0..nt {
                if stages[t] != Stage::Prototype || !allowed(t) {
                    continue;
                }
                let tech = &tree.techs[t];
                let existing: Vec<usize> = served[t]
                    .iter()
                    .map(|g| *g as usize)
                    .filter(|&g| unlocks.goods[g])
                    .collect();
                let mut buyer = if !existing.is_empty() {
                    let mine: Fixed = existing.iter().map(|&g| m.demand[g] * m.price[g]).sum();
                    let all: Fixed = existing.iter().map(|&g| world_demand[g]).sum();
                    if all > Fixed::ZERO {
                        (mine / (all * milli(30))).clamp(Fixed::ZERO, milli(1500))
                    } else {
                        Fixed::ZERO
                    }
                } else if !served[t].is_empty() {
                    // A good nobody makes yet: rich consumers are the first buyers.
                    (per_head / 6_000).clamp(Fixed::ZERO, milli(1500))
                } else {
                    (milli(500) + f.literacy).min(milli(1500))
                };
                if tech.state_buyer {
                    buyer = buyer.max((f.gdp / world_gdp * 8).clamp(Fixed::ZERO, milli(1500)));
                }
                // The programme is the buyer of its chain's prototypes.
                if let Some(ps) = self.programme.as_deref()
                    && ps.chain.contains(&t)
                    && world.war.nuclear.of(c as u16).is_some()
                {
                    buyer = buyer.max(Fixed::from_ratio(i64::from(ps.rule.buyer), 1000));
                }
                let years = i64::from((tech.industrialized - tech.demonstrated).max(2));
                let rate = buyer * (Fixed::ONE + industrial[t] * channel * 2)
                    / (years * 12)
                    / ahead(year, tech.industrialized);
                state.progress[c][t] += rate;
            }

            // Imitation: what is made at scale abroad is copied, a stage at a time, faster where
            // people read; no own research needed; through the same channel.
            for t in 0..nt {
                // A practice already understood spreads by its service, below.
                let served = tree.is_practice(t) && stages[t] >= Stage::Science;
                if stages[t] < Stage::Industrial
                    && industrial[t] > Fixed::ZERO
                    && allowed(t)
                    && !served
                {
                    // N2: weapons are copied slower than what is made in the open.
                    let weapon = self
                        .programme
                        .as_deref()
                        .filter(|ps| ps.weapons.contains(&t))
                        .map_or(Fixed::ONE, |ps| {
                            Fixed::from_ratio(i64::from(ps.rule.imitation), 1000)
                        });
                    state.progress[c][t] += (milli(300) + f.literacy) * industrial[t] * channel
                        / (IMITATION_YEARS * 12)
                        * spread(c, t)
                        * weapon;
                }
            }

            // Industry to everywhere.
            for t in 0..nt {
                if stages[t] == Stage::Industrial && !tree.is_practice(t) {
                    state.progress[c][t] += (milli(500) + f.literacy) * (Fixed::ONE + diffused[t])
                        / (DIFFUSION_YEARS * 12)
                        * spread(c, t);
                }
            }

            // The order and what the technology would have made without it do not add up: the larger
            // of the two is the month's.
            if let Some((t, made, before)) = ordered {
                let alone = state.progress[c][t] - before;
                state.progress[c][t] = before + alone.max(made);
            }

            // Practices: the service that applies them takes them to people, not the laboratory nor
            // the factory. The two of the school were read from the enrolment above.
            if let Some(service) = services.get(c) {
                for (t, tech) in tree.techs.iter().enumerate() {
                    let Some(practice) = tech.practice.filter(|p| p.cuts().is_none()) else {
                        continue;
                    };
                    let mut reach = service.reach(tree, t, practice, &stages);
                    // The government's programme carries the service further, never past everyone.
                    if let (Some(setup), Some(orders)) = (self.orders.as_deref(), orders.as_mut())
                        && let Some(o) = (orders.rows.iter_mut()).find(|o| {
                            usize::from(o.country) == c
                                && usize::from(o.tech) == t
                                && o.form() == Form::Programme
                        })
                        && matches!(stages[t], Stage::Science | Stage::Industrial)
                    {
                        let (cost, more) = setup.practice(o.priority);
                        let cost = practice_month(f.gdp, cost);
                        o.spent += cost;
                        paid[c] += cost;
                        reach = (reach + more).min(Fixed::ONE);
                    }
                    let years = tech.practice_years();
                    let taught = (milli(500) + service.literacy) * reach;
                    state.progress[c][t] += match stages[t] {
                        Stage::Science => {
                            taught.min(Fixed::ONE) / (years * 12)
                                + (milli(300) + service.literacy) * industrial[t] * channel * reach
                                    / (2 * IMITATION_YEARS * 12)
                        }
                        Stage::Industrial => {
                            taught * (Fixed::ONE + diffused[t]) / (years.max(DIFFUSION_YEARS) * 12)
                        }
                        _ => Fixed::ZERO,
                    };
                }
            }

            // Stages advance when progress fills. A school's stage is the reading of its enrolment,
            // except the idea itself, which is understood like any other.
            for t in 0..nt {
                let practice = tree.techs[t].practice;
                let read = practice.is_some_and(|p| p.cuts().is_some());
                if state.progress[c][t] >= Fixed::ONE
                    && !(read && state.stage[c][t] != Stage::Unknown)
                    && let Some(next) = state.stage[c][t].next(practice.is_some())
                {
                    state.stage[c][t] = next;
                    state.progress[c][t] = Fixed::ZERO;
                    // What is left over was of the stage that ended, at its price.
                    if let Some(o) = (orders.iter_mut().flat_map(|o| &mut o.rows))
                        .find(|o| usize::from(o.country) == c && usize::from(o.tech) == t)
                    {
                        o.carry = 0;
                    }
                    let first = &mut state.firsts[t][next as usize];
                    if *first == 0 {
                        *first = year;
                    }
                }
            }
        }

        // Effects, as a share of what the whole tree can give.
        let mut totals = [Fixed::ZERO; 5];
        for tech in &tree.techs {
            for &(e, v) in &tech.effects {
                totals[e as usize] += Fixed::from_int(i64::from(v));
            }
        }
        for c in 0..n {
            let mut e = [Fixed::ZERO; 5];
            for (t, tech) in tree.techs.iter().enumerate() {
                // What others make is bought and used: vaccines, antibiotics and the pill spread
                // over the years after the first factory, faster where people read.
                let first = state.firsts[t][Stage::Industrial as usize];
                // Nobody imports a school.
                let imported = tech.practice.is_none_or(|p| p.cuts().is_none());
                let adoption = if first > 0 && imported {
                    let years =
                        Fixed::from_ratio(i64::from(year - first), ADOPTION_YEARS).min(Fixed::ONE);
                    years * (milli(400) + facts[c].literacy * milli(600))
                } else {
                    Fixed::ZERO
                };
                let w = tech
                    .weight(state.stage[c][t], state.progress[c][t])
                    .max(adoption);
                for &(k, v) in &tech.effects {
                    e[k as usize] += Fixed::from_int(i64::from(v)) * w;
                }
            }
            for k in 0..EFFECTS.len() {
                state.effects[c][k] = if totals[k] > Fixed::ZERO {
                    e[k] / totals[k]
                } else {
                    Fixed::ZERO
                };
            }
        }

        // Productivity by building group, relative to where the country stood in 1925.
        let tags: Vec<&str> = world
            .countries
            .iter()
            .map(|(_, c)| c.tag.as_str())
            .collect();
        let tech_tfp = (0..n)
            .map(|c| {
                // Where the country stood, once for all the groups. Counted the way it is counted
                // today, so that no country gains or loses for how a stage weighs.
                let tag = tags.get(c).copied();
                let start_weight: Vec<Fixed> = (tree.techs.iter().enumerate())
                    .map(|(t, tech)| {
                        if tech.productivity.is_empty() {
                            return Fixed::ZERO;
                        }
                        let s0 = tag.map_or(Stage::Unknown, |tag| tree.start_stage(t, tag));
                        let (s0, p0) = tech.opening(s0, tag.unwrap_or_default());
                        tech.weight(s0, p0)
                    })
                    .collect();
                BUILDING_GROUPS
                    .iter()
                    .map(|group| {
                        let mut now = Fixed::ONE;
                        let mut start = Fixed::ONE;
                        for (t, tech) in tree.techs.iter().enumerate() {
                            for (g, v) in &tech.productivity {
                                if g == group {
                                    let gain = Fixed::from_ratio(i64::from(*v), 1000);
                                    now *= Fixed::ONE
                                        + gain
                                            * tech.weight(state.stage[c][t], state.progress[c][t]);
                                    start *= Fixed::ONE + gain * start_weight[t];
                                }
                            }
                        }
                        now / start
                    })
                    .collect()
            })
            .collect();
        ResearchChanges {
            state,
            tech_tfp,
            orders: orders.map(|o| (o, paid)),
        }
    }
}

pub struct ResearchChanges {
    state: ResearchState,
    tech_tfp: Vec<Vec<Fixed>>,
    /// The orders after the month, and what each treasury pays for its public programme; `None`
    /// with `Switches::tech_orders` off.
    orders: Option<(TechOrders, Vec<Fixed>)>,
}

/// Share of today's imitation rate a country keeps through its trade and foreign capital laws
/// (`foreign_capital::imitation_channel`, `docs/late-industrialization.pt-BR.md`). A market
/// without politics keeps all of it.
fn imitation_channel(m: Option<&crate::econ::Market>) -> Fixed {
    m.map_or(Fixed::ONE, |m| {
        let laws = &m.laws.effects[0];
        crate::foreign_capital::imitation_channel(laws.tariff, laws.foreign_investment)
    })
}

/// Cost multiplier for being ahead of history: five years early doubles the cost.
pub(crate) fn ahead(year: i32, history: i32) -> Fixed {
    if year >= history {
        return Fixed::ONE;
    }
    let d = Fixed::from_ratio(i64::from(history - year), 5);
    Fixed::ONE + d * d
}

struct CountryFacts {
    /// Researchers at the country's laboratories, as they are staffed.
    research: i64,
    literacy: Fixed,
    population: i64,
    gdp: Fixed,
}

/// What spreads the practices of a country (`Switches::practice_path`), over the regions that are
/// not colonies.
#[derive(Clone, Copy, Default)]
struct Service {
    literacy: Fixed,
    /// Share of the people the hospitals reach.
    care: Fixed,
    /// Pupils over the children of the age, per ten thousand, by school level: the country's sum,
    /// not the mean of its regions.
    enrolment: [u16; SCHOOL_LEVELS],
}

fn services(cat: &Catalogue, world: &GameWorld) -> Vec<Service> {
    #[derive(Clone, Copy, Default)]
    struct Sum {
        people: i64,
        literacy: Fixed,
        care: Fixed,
        pupils: [i64; SCHOOL_LEVELS],
        children: [i64; SCHOOL_LEVELS],
    }
    let econ = &world.econ;
    let hospital = cat.hospital.map(usize::from);
    let mut sums = vec![Sum::default(); econ.markets.len()];
    for (ri, r) in econ.regions.iter().enumerate().filter(|(_, r)| !r.colony) {
        let s = &mut sums[usize::from(r.market)];
        let people = r.population();
        s.people += people;
        s.literacy += r.literacy * people;
        s.care += coverage(cat, r, hospital, CARE_PER_PERSON) * people;
        let (Some(school), Some(ages)) = (
            world.education.regions.get(ri),
            world.demography.ages.get(ri),
        ) else {
            continue;
        };
        for (l, pupils) in school.pupils(ages).into_iter().enumerate() {
            s.pupils[l] += pupils;
            s.children[l] += ENROLS[l].clone().map(|g| ages[g].max(0)).sum::<i64>();
        }
    }
    sums.iter()
        .map(|s| {
            let people = s.people.max(1);
            Service {
                literacy: s.literacy / people,
                care: s.care / people,
                enrolment: std::array::from_fn(|l| {
                    let e = s.pupils[l] * i64::from(WHOLE) / s.children[l].max(1);
                    e.clamp(0, i64::from(WHOLE)) as u16
                }),
            }
        })
        .collect()
}

impl Service {
    /// How far the service that applies technology `t` goes in a country at `stages`, a quarter to
    /// one. Shops, firms and farms: how far what the practice needs has arrived.
    fn reach(&self, tree: &TechTree, t: usize, practice: Practice, stages: &[Stage]) -> Fixed {
        let reach = match practice {
            Practice::PrimarySchool => Fixed::from_ratio(i64::from(self.enrolment[0]), 10_000),
            Practice::DistanceLearning => Fixed::from_ratio(i64::from(self.enrolment[1]), 10_000),
            Practice::HigherEducation => Fixed::from_ratio(i64::from(self.enrolment[2]), 10_000),
            Practice::Health => self.care,
            Practice::Business => {
                let needs = &tree.techs[t].requires;
                let arrived: Fixed = (needs.iter())
                    .map(|&r| match stages[usize::from(r)] {
                        Stage::Industrial => milli(500),
                        Stage::Diffused => Fixed::ONE,
                        _ => Fixed::ZERO,
                    })
                    .sum();
                arrived / (needs.len().max(1) as i64)
            }
        };
        reach.clamp(LEAST_REACH, Fixed::ONE)
    }
}

fn facts(cat: &Catalogue, world: &GameWorld) -> Vec<CountryFacts> {
    let econ = &world.econ;
    let mut out: Vec<CountryFacts> = econ
        .markets
        .iter()
        .map(|m| CountryFacts {
            research: 0,
            literacy: Fixed::ZERO,
            population: 0,
            gdp: m.gdp_last_year.max(Fixed::ZERO),
        })
        .collect();
    for r in &econ.regions {
        let c = &mut out[r.market as usize];
        let people = r.population();
        // Only the metropole's laboratories count: a colony does not research.
        if let Some(lab) = cat.laboratory.filter(|_| !r.colony) {
            let b = &cat.buildings[usize::from(lab)];
            let workers = b.methods[0].workers;
            // A researcher counts for what his method makes against the first one: with a
            // computer, more (`Switches::computer_efficiency`; with it off the first method is the
            // only one, and the factor is one).
            let first = b.methods[0].output_value;
            c.research += r
                .plants
                .iter()
                .filter(|p| p.kind == lab)
                .map(|p| {
                    let made = b
                        .methods
                        .get(usize::from(p.method))
                        .map_or(first, |m| m.output_value);
                    let gain = if first > Fixed::ZERO && made > first {
                        made / first
                    } else {
                        Fixed::ONE
                    };
                    // A researcher without instruments researches less, by the share of R&D
                    // that is not pay; never nothing (`INSTRUMENT_SHARE`).
                    let missing = Fixed::ONE - p.input_ratio.clamp(Fixed::ZERO, Fixed::ONE);
                    (Fixed::from_int(p.levels * workers)
                        * p.staffing
                        * gain
                        * (Fixed::ONE - INSTRUMENT_SHARE * missing))
                        .to_int_floor()
                })
                .sum::<i64>();
        }
        c.literacy += r.literacy * people;
        c.population += people;
    }
    for c in &mut out {
        if c.population > 0 {
            c.literacy = c.literacy / c.population;
        }
    }
    out
}

impl System<GameWorld> for Research {
    type Changes = ResearchChanges;

    fn name(&self) -> &'static str {
        "research"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 22 }
    }

    fn access(&self) -> Access {
        let a = Access::new()
            .read(ECON)
            .write(ECON)
            .read(RESEARCH)
            .write(RESEARCH);
        // The schools and the ages they enrol (only with the practices, for the same reason as
        // below).
        let a = if self.tree.has_practices() {
            a.read(crate::demography::DEMOGRAPHY)
        } else {
            a
        };
        // The programmes' money (only with the programme, so the schedule is the same without).
        if self.programme.is_some() {
            a.read(crate::war::WAR)
        } else {
            a
        }
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> ResearchChanges {
        let orders = (self.orders.as_deref()).map(|_| world.tech_orders.clone());
        self.month(ctx.date, world, &world.research, orders)
    }

    fn apply(&self, _ctx: &TickCtx, changes: ResearchChanges, world: &mut GameWorld) {
        world.research = changes.state;
        for (m, tfp) in world.econ.markets.iter_mut().zip(changes.tech_tfp) {
            m.tech_tfp = tfp;
        }
        if let Some((orders, paid)) = changes.orders {
            world.tech_orders = orders;
            for (m, paid) in world.econ.markets.iter_mut().zip(paid) {
                m.treasury -= paid;
            }
        }
    }
}
