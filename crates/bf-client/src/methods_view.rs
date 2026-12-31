//! The production methods of the buildings the player's country has (the symbols of the economy
//! window and of the state panel): for each building, every method with the technology it needs,
//! its inputs, outputs and jobs per level, its owners' profit per level at this month's prices and
//! the country's wage, which plants run it, and which one the owners would pick now
//! (`monthly::best_method`, the rule of the yearly switch). The state's schools, hospitals and
//! laboratories are here too, with what a level costs in the place of a profit. Read only, once a
//! month.
//!
//! The rule switches a plant once a year when another method earns 10 % more on its capital
//! (`yearly::SWITCH_MARGIN`); the country's investment fund pays the new equipment. The
//! government may fix the method of a kind instead (`econ::industry`, `SetMethod`, owner's
//! decisions M1 and M2), outside laissez-faire and with `Switches::fixed_methods` on.

use std::sync::Arc;

use bf_sim::econ::Catalogue;
use bf_sim::game::{GameWorld, Switches};
use bf_sim::research::TechTree;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

/// One method of a building.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodRow {
    pub index: u8,
    pub key: String,
    /// Technology key that unlocks it, if any.
    pub tech: Option<String>,
    /// How far the country has it: the method opens at the industrial stage.
    pub tech_stage: bf_sim::research::Stage,
    /// The country may build with it now.
    pub available: bool,
    /// The country can run it: it is available and the market has its inputs
    /// (`monthly::method_usable`).
    pub usable: bool,
    /// The inputs the market is short of: (good key, share of the orders it fills).
    pub missing: Vec<(String, f64)>,
    /// Per level per year at productivity 1: (good key, quantity).
    pub inputs: Vec<(String, f64)>,
    pub outputs: Vec<(String, f64)>,
    /// Per level: (profession key, workers).
    pub jobs: Vec<(String, i64)>,
    /// Owners' profit of a level over a year at this month's prices, the country's wage and
    /// the mean productivity of its plants.
    pub profit: f64,
    /// Of a level over a year at productivity 1, at this month's prices: the value of what it
    /// makes, and that value less its inputs'.
    pub sales: f64,
    pub value_added: f64,
    /// The pay of its hands over a year, at the country's wage.
    pub pay: f64,
    /// Levels and states running it.
    pub levels: i64,
    pub states: usize,
}

impl MethodRow {
    /// The owners' profit of a level over a year in a plant of productivity `tfp`.
    pub fn profit_at(&self, tfp: f64) -> f64 {
        self.value_added * tfp - self.pay
    }

    /// What a level of a public building costs in a year: the state and the users buy all it
    /// makes (`econ::week`), and its pay and its inputs come out of that.
    pub fn cost_at(&self, tfp: f64) -> f64 {
        self.sales * tfp
    }

    /// All it makes, for two methods of one building that make the same good.
    fn made(&self) -> f64 {
        self.outputs.iter().map(|(_, q)| q).sum()
    }
}

/// A plant of the kind: its state, and the method it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateRun {
    /// Region index in the simulation.
    pub region: u32,
    /// Map state id.
    pub state: u16,
    pub method: u8,
    pub levels: i64,
    pub tfp: f64,
    /// `gradual_switches`: the month its plants look at their methods.
    pub month: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KindMethods {
    pub kind: u16,
    pub key: String,
    pub group: u8,
    /// Built and paid for by the state, with no owners.
    pub public: bool,
    /// A state firm: its owner is the treasury.
    pub state_firm: bool,
    pub levels: i64,
    /// Mean productivity of its plants, by levels.
    pub tfp: f64,
    pub methods: Vec<MethodRow>,
    /// Its plants, state by state.
    pub runs: Vec<StateRun>,
    /// The method the owners would pick now, if any can run.
    pub best: Option<u8>,
    /// The method the government fixed for the kind, if any.
    pub fixed: Option<u8>,
    /// States with a plant of the kind, and of them those already on the fixed method.
    pub states: usize,
    pub states_on_fixed: usize,
    /// Levels the state owns.
    pub own: i64,
    /// `state_levels_obey`: how far the state's levels are from the fixed method, and what it costs.
    pub order: Option<bf_sim::econ::yearly::StateOrderReading>,
}

impl KindMethods {
    /// The plant of the kind in `region`.
    pub fn run_in(&self, region: u32) -> Option<&StateRun> {
        self.runs.iter().find(|r| r.region == region)
    }

    /// The method most levels run.
    pub fn main(&self) -> Option<&MethodRow> {
        self.methods
            .iter()
            .max_by_key(|m| (m.levels, std::cmp::Reverse(m.index)))
    }

    /// What the owners would earn more in a year, over the plants that run another method, with
    /// the one they would pick now. Zero for a public building, which has no profit.
    pub fn gain(&self) -> f64 {
        let best = self.best.and_then(|b| self.methods.get(usize::from(b)));
        let Some(best) = best.filter(|_| !self.public) else {
            return 0.0;
        };
        let more = |r: &StateRun| {
            let now = self.methods.get(usize::from(r.method))?.profit_at(r.tfp);
            Some((best.profit_at(r.tfp) - now).max(0.0) * r.levels as f64)
        };
        self.runs.iter().filter_map(more).sum()
    }

    /// Some plant would earn more with a method the country can run; of a public building, would
    /// make more.
    pub fn has_better(&self) -> bool {
        if !self.public {
            return self.gain() > 0.0;
        }
        let least = (self.methods.iter())
            .filter(|m| m.levels > 0)
            .map(MethodRow::made)
            .fold(f64::INFINITY, f64::min);
        self.methods.iter().any(|m| m.usable && m.made() > least)
    }

    /// The country can run a method that some of its plants do not.
    pub fn has_other(&self) -> bool {
        self.methods
            .iter()
            .any(|m| m.usable && m.levels < self.levels)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MethodsView {
    pub month: (i32, u8),
    /// The country's tag, for the commands.
    pub tag: String,
    /// `Switches::fixed_methods` is on in this game.
    pub rule_on: bool,
    /// The ownership law lets the government fix methods (every law but laissez-faire).
    pub may_fix: bool,
    /// The methods the country fixed (kind, method): the view is read again when they change.
    pub fixed: Vec<(u16, u8)>,
    /// The buildings the country has, most levels first, and the public ones it has none of.
    pub kinds: Vec<KindMethods>,
    /// `gradual_switches`: the country's states whose plants looked at their methods on the
    /// first of this month, those of next month, and all of them (`yearly::switch_month`);
    /// `None` with the switch off.
    pub gradual: Option<(usize, usize, usize)>,
    /// `switch_by_level`: a plant changes level by level, as its machines arrive.
    pub by_level: bool,
    /// No year has closed yet: nobody switches.
    pub first_year: bool,
    /// `orders_on_monday`: a fixed method starts on the next Monday, not in the state's month.
    pub weekly_orders: bool,
    /// `state_levels_obey`: under any law the government picks the method of the state's levels.
    pub state_levels: bool,
}

impl MethodsView {
    /// Whether the government may fix the method of `k`: of every level, or of the state's own.
    pub fn can_fix(&self, k: &KindMethods) -> bool {
        self.rule_on && (self.may_fix || self.own_only(k))
    }

    /// An order for `k` reaches only the levels the state owns.
    pub fn own_only(&self, k: &KindMethods) -> bool {
        self.state_levels && !self.may_fix && k.own > 0
    }
}

impl MethodsView {
    pub fn kind(&self, kind: u16) -> Option<&KindMethods> {
        self.kinds.iter().find(|k| k.kind == kind)
    }
}

/// An input the market fills less than this is short (`monthly::method_usable`).
const SHORT: f64 = 0.5;

pub fn read(
    world: &GameWorld,
    tag: &str,
    cat: &Arc<Catalogue>,
    tree: Option<&Arc<TechTree>>,
    date: Date,
    switches: &Switches,
) -> Option<MethodsView> {
    let gradual = switches.gradual_switches;
    let ci = world.countries.iter().position(|(_, c)| c.tag == tag)?;
    let econ = &world.econ;
    let m = econ.markets.get(ci)?;
    let unlocks =
        bf_sim::econ::Unlocks::new(cat, date.year, tree.map(Arc::as_ref), &world.research)
            .with_own_input(switches.own_input_fix)
            .with_input_loss(switches.method_by_input_loss);
    let wage = bf_sim::econ::monthly::market_wages(econ, false)
        .get(ci)
        .copied()
        .unwrap_or(Fixed::ZERO);
    let good = |g: u16| {
        cat.goods
            .get(usize::from(g))
            .map_or_else(String::new, |x| x.key.clone())
    };
    // Levels, states and productivity × levels of each building's plants, by method.
    let n = cat.buildings.len();
    let mut levels: Vec<Vec<(i64, usize)>> = cat
        .buildings
        .iter()
        .map(|b| vec![(0, 0); b.methods.len()])
        .collect();
    let mut tfp: Vec<(f64, i64)> = vec![(0.0, 0); n];
    let mut runs: Vec<Vec<StateRun>> = vec![Vec::new(); n];
    for (ri, r) in econ.regions.iter().enumerate() {
        if usize::from(r.market) != ci {
            continue;
        }
        for p in r.plants.iter().filter(|p| p.levels > 0) {
            let (k, me) = (usize::from(p.kind), usize::from(p.method));
            let Some(b) = cat.buildings.get(k) else {
                continue;
            };
            if let Some(slot) = levels[k].get_mut(me) {
                slot.0 += p.levels;
                slot.1 += 1;
            }
            let t = bf_sim::econ::plant_tfp(r, m, b).to_f64_lossy();
            tfp[k].0 += t * p.levels as f64;
            tfp[k].1 += p.levels;
            runs[k].push(StateRun {
                region: ri as u32,
                state: r.state,
                method: p.method,
                levels: p.levels,
                tfp: t,
                month: gradual.then(|| bf_sim::econ::yearly::switch_month(ri)),
            });
        }
    }
    // Goods that clear state by state (transport, power before the grid) are judged in each
    // state by the yearly switch; the market's figure for them says nothing: taken as met.
    let buy: Vec<Fixed> = m
        .buy_ratio
        .iter()
        .zip(&cat.goods)
        .map(|(b, g)| if g.local { Fixed::ONE } else { *b })
        .collect();
    let rule = switches
        .state_levels_on()
        .then(|| bf_sim::econ::yearly::SwitchRule::new(Arc::clone(cat), tree.cloned(), switches));
    let mut kinds = Vec::new();
    for (k, b) in cat.buildings.iter().enumerate() {
        let total: i64 = levels[k].iter().map(|x| x.0).sum();
        // A service the state has none of yet shows the methods it would open with.
        if total == 0 && !b.public {
            continue;
        }
        let mean_tfp = if tfp[k].1 > 0 {
            Fixed::from_f64_lossy(tfp[k].0 / tfp[k].1 as f64)
        } else {
            Fixed::ONE
        };
        let wage = world.farm_pay.wage_for(b, ci, wage);
        // The value of a year of `goods` at this month's prices.
        let worth = |goods: &[(u16, Fixed)]| -> f64 {
            let of = |(g, q): &(u16, Fixed)| {
                let price = m.price.get(usize::from(*g)).copied().unwrap_or(Fixed::ZERO);
                q.to_f64_lossy() * price.to_f64_lossy() * 52.0
            };
            goods.iter().map(of).sum()
        };
        let methods = b
            .methods
            .iter()
            .enumerate()
            .map(|(mi, me)| MethodRow {
                index: mi as u8,
                key: me.key.clone(),
                tech: tree
                    .and_then(|t| t.method_tech.get(k)?.get(mi).copied().flatten())
                    .and_then(|t| tree?.techs.get(usize::from(t)))
                    .map(|t| t.key.clone()),
                tech_stage: tree
                    .and_then(|t| t.method_tech.get(k)?.get(mi).copied().flatten())
                    .and_then(|t| world.research.stage.get(ci)?.get(usize::from(t)).copied())
                    .unwrap_or_default(),
                available: unlocks.method(cat, ci, k, mi),
                usable: bf_sim::econ::monthly::method_usable(cat, k, mi, &unlocks, ci, &buy),
                missing: me
                    .inputs
                    .iter()
                    .filter(|(g, _)| !(unlocks.own_input && me.outputs.iter().any(|(o, _)| o == g)))
                    .filter_map(|(g, _)| {
                        let at = usize::from(*g);
                        let got = if unlocks.goods.get(at).copied().unwrap_or(true) {
                            buy.get(at)?.to_f64_lossy()
                        } else {
                            0.0
                        };
                        (got < SHORT).then(|| (good(*g), got))
                    })
                    .collect(),
                inputs: me
                    .inputs
                    .iter()
                    .map(|(g, q)| (good(*g), q.to_f64_lossy() * 52.0))
                    .collect(),
                outputs: me
                    .outputs
                    .iter()
                    .map(|(g, q)| (good(*g), q.to_f64_lossy() * 52.0))
                    .collect(),
                jobs: me
                    .jobs
                    .iter()
                    .map(|(p, w)| {
                        (
                            bf_sim::economy::PROFESSIONS
                                .get(usize::from(*p))
                                .map_or_else(String::new, |s| (*s).to_owned()),
                            *w,
                        )
                    })
                    .collect(),
                profit: me.profit(&m.plan_prices(), mean_tfp, wage).to_f64_lossy() * 52.0,
                sales: worth(&me.outputs),
                value_added: worth(&me.outputs) - worth(&me.inputs),
                pay: wage.to_f64_lossy() * me.workers as f64 * 52.0,
                levels: levels[k][mi].0,
                states: levels[k][mi].1,
            })
            .collect();
        let best = bf_sim::econ::monthly::best_method(
            cat,
            k,
            &unlocks,
            ci,
            &m.plan_prices(),
            &buy,
            mean_tfp,
            wage,
        )
        .map(|(mi, _)| mi);
        let fixed = world.industry.fixed(ci, k as u16);
        let own: i64 = (econ.regions.iter().enumerate())
            .filter(|(_, r)| usize::from(r.market) == ci)
            .map(|(ri, _)| world.industry.state_level(ri, k as u16))
            .sum();
        let order = fixed.filter(|_| own > 0).and_then(|to| {
            let rule = rule.as_ref()?;
            Some(bf_sim::econ::yearly::read_state_order(
                rule, world, date.year, ci, None, k as u16, to,
            ))
        });
        kinds.push(KindMethods {
            kind: k as u16,
            key: b.key.clone(),
            group: b.group_ix,
            public: b.public,
            state_firm: b.state_firm,
            levels: total,
            tfp: mean_tfp.to_f64_lossy(),
            methods,
            states: runs[k].len(),
            runs: std::mem::take(&mut runs[k]),
            best,
            fixed,
            own,
            order,
            states_on_fixed: fixed.map_or(0, |f| levels[k].get(usize::from(f)).map_or(0, |x| x.1)),
        });
    }
    kinds.sort_by(|a, b| b.levels.cmp(&a.levels).then(a.kind.cmp(&b.kind)));
    Some(MethodsView {
        gradual: switches.gradual_switches.then(|| {
            let next = date.month % 12 + 1;
            let mut by = (0usize, 0usize, 0usize);
            for (ri, r) in econ.regions.iter().enumerate() {
                if usize::from(r.market) != ci {
                    continue;
                }
                let at = bf_sim::econ::yearly::switch_month(ri);
                by.0 += usize::from(at == date.month);
                by.1 += usize::from(at == next);
                by.2 += 1;
            }
            by
        }),
        weekly_orders: switches.orders_on_monday,
        state_levels: switches.state_levels_on(),
        month: (date.year, date.month),
        tag: tag.to_owned(),
        by_level: switches.switch_by_level,
        first_year: econ.history.is_empty(),
        rule_on: switches.fixed_methods,
        may_fix: bf_sim::econ::industry::may_fix(&m.laws.effects[0]),
        fixed: world.industry.methods.get(ci).cloned().unwrap_or_default(),
        kinds,
    })
}

/// The methods country `tag` fixed now: a view whose list differs is read again.
pub fn fixed_now(world: &GameWorld, tag: &str) -> Vec<(u16, u8)> {
    world
        .countries
        .iter()
        .position(|(_, c)| c.tag == tag)
        .and_then(|ci| world.industry.methods.get(ci).cloned())
        .unwrap_or_default()
}
