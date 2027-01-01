//! Yearly systems: the change of production methods, schooling, and the statistics.

use std::collections::BTreeMap;
use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Fixed, Weekday};
use rayon::prelude::*;

use super::catalogue::Catalogue;
use super::line_works::Asked;
use super::monthly::best_method_with_family;
use super::state::YearRecord;
use super::switching::{Switching, SwitchingState};
use super::tractor::{self, Moved};
use super::week::ECON;
use super::{Unlocks, fill, milli, plant_tfp};
use crate::game::GameWorld;

/// Share of a private plant's levels that wears out each year: capital lasts about sixty years,
/// and what the pool spends on new levels first replaces what wore out. Public buildings are
/// the state's to keep.
pub const DEPRECIATION: Fixed = milli(15);

/// Share of its 1925 distance to the leader a region's institutions can close, at full
/// literacy: the rest of the gap persists (conditional convergence).
const CLOSE_WITH_SCHOOLING: Fixed = milli(500);

/// A plant switches when another method earns this much more.
const SWITCH_MARGIN: Fixed = milli(1100);
/// The gain that marks a switch the government ordered (`econ::industry`): paid first.
const MANDATED: Fixed = Fixed::MAX;
/// The farms of the staple crops (`Switches::staple_farms_switch_if_sold`).
const STAPLE_FARMS: [&str; 3] = ["grain_farm", "maize_farm", "rice_paddy"];
/// Literacy speed with no schools, and the gain at full enrolment (the phase 1 speed is 1).
/// Without a school, few learn to read (adult
/// classes, a literate relative): India with a tenth of its children in school went from 10 to
/// 17 % literate between 1925 and 1950, Brazil with a third from 37 to 48 % (UNESCO 1957).
const SCHOOL_BASE: Fixed = milli(300);
const SCHOOL_GAIN: Fixed = milli(900);
/// Enrolment that mission schools reach in the colonies outside the Treasury, at full
/// `church_privilege` of the metropole's religion law (missions follow the flag), paid by the
/// churches, grants and fees. Sovereign countries' church schools are in their own coverage. British Africa (established church)
/// had 19 % of children in school in 1938, 95 % of them in missions; French Africa (separation)
/// 6 % (Frankema 2012).
pub const RELIGIOUS_SCHOOLS: Fixed = milli(400);

/// GT5: whether the families who work a level of `b` by `method` keep it up with their own work,
/// so that it asks for no goods and does not wear out: a farm worked by hand.
pub fn kept_by_family(b: &super::catalogue::Building, method: u8) -> bool {
    b.farm.is_some() && b.methods[usize::from(method)].family_hands() > 0
}

pub struct Yearly {
    pub cat: Arc<Catalogue>,
    pub tree: Option<Arc<crate::research::TechTree>>,
    /// `game::Switches::small_market_wage_floor`.
    pub wage_floor: bool,
    /// `Switches::foreign_contract`: the contracts and the hosts' laws act on the stakes.
    pub foreign_contract: bool,
    /// The reach of the mass media (`Switches::media`): its stocks move on 1 January.
    pub media: Option<Arc<crate::media::MediaRules>>,
    /// `Switches::fixed_methods`: the plants move to the method the government fixed.
    pub fixed_methods: bool,
    /// `Switches::construction_loop_fix`: the fund's committed money at base price.
    pub loop_fix: bool,
    /// `Switches::fear_keeps_money`.
    pub fear_keeps: bool,
    /// The peace dividend (`Switches::peace_dividend`, DP1): its taxes' part lowers the rates.
    pub dividend: Option<Arc<super::public::DividendRule>>,
    /// `Switches::own_input_fix`: a method short of its own output as input can be switched to.
    pub own_input: bool,
    /// `Switches::method_by_input_loss` (CG1 b).
    pub input_loss: bool,
    /// `Switches::gradual_switches`: [`MethodSwitches`] changes the methods month by month.
    pub gradual: bool,
    /// EW1 (A) (`Switches::wage_by_scarcity`): the methods read the state's dearer hands.
    pub scarcity: bool,
    /// EF1 (`Switches::last_plant_upkeep`, `econ::last_plant`): the fund pays for the year's wear
    /// of the country's last level of a kind.
    pub last_plant_upkeep: bool,
    /// OF1 (`Switches::farm_gap_closes`): farms' own productivity closes on the rest of the
    /// economy's as they take up machines and fertilizer.
    pub farm_gap: bool,
    /// TM1 (`Switches::switch_by_level`): see [`SwitchRule::by_level`].
    pub by_level: bool,
    /// TR1 (`Switches::family_hours_unpaid`): see [`SwitchRule::family_hours`].
    pub family_hours: bool,
    /// `Switches::switch_by_real_loss`: see [`SwitchRule::real_loss`].
    pub real_loss: bool,
    /// TR1 (`Switches::tractor_pace_by_gain`): see [`SwitchRule::tractor`].
    pub tractor: bool,
    /// `Switches::staple_farms_switch_if_sold`: see [`SwitchRule::if_sold`].
    pub if_sold: bool,
    /// `Switches::nuclear_capital` ([`SwitchRule::nuclear_capital`]).
    pub nuclear_capital: bool,
    /// `Switches::deep_power_lack_asks` ([`SwitchRule::deep_lack`]).
    pub deep_lack: bool,
    /// ES1 (`Switches::taxes_climb_back`): see `public::yearly_taxes`.
    pub taxes_climb_back: bool,
    /// `Switches::taxes_come_down`: see `public::yearly_taxes`.
    pub taxes_come_down: bool,
    /// `Switches::crisis_works`: the player may hold the January's tax rise during a crisis.
    pub crisis_works: bool,
    /// DT1 (`Switches::central_bank_by_cause`, `econ::bank`): the pairs of neighbouring states,
    /// which the region's door reads; `None` while it is off.
    pub bank_borders: Option<Arc<Vec<(u16, u16)>>>,
    /// GT5 (`Switches::hand_farms_last`): see [`kept_by_family`].
    pub hand_farms: bool,
}

pub struct YearlyChanges {
    methods: Vec<Vec<u8>>,
    /// Equipment the switches ordered, by market: (good, quantity).
    switches: Vec<Orders>,
    /// The levels that wait for it (`econ::switching`).
    started: Vec<Switching>,
    /// The levels that change on their own, and those of them that take up the tractor, by
    /// market (`econ::tractor`).
    moved: Vec<Moved>,
    crossed: Vec<i64>,
    literacy: Vec<Fixed>,
    tfp: Vec<Fixed>,
    records: Vec<YearRecord>,
    /// The year's series for the charts (`econ::series`); `None` on the first tick.
    series: Option<(
        Vec<super::series::YearSeries>,
        Vec<super::series::YearPrices>,
    )>,
}

impl System<GameWorld> for Yearly {
    type Changes = YearlyChanges;
    fn name(&self) -> &'static str {
        "economy-year"
    }
    fn cadence(&self) -> Cadence {
        Cadence::Yearly { month: 1, day: 1 }
    }
    fn access(&self) -> Access {
        Access::new()
            .read(ECON)
            .write(ECON)
            .write(crate::foreign_stakes::FOREIGN)
    }
    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> YearlyChanges {
        let cat = &*self.cat;
        let econ = &world.econ;
        let year = ctx.date.year;
        let switched = if self.gradual {
            // `MethodSwitches` does it month by month: the plants keep their methods here.
            Switched {
                methods: econ
                    .regions
                    .iter()
                    .map(|r| r.plants.iter().map(|p| p.method).collect())
                    .collect(),
                ..Switched::default()
            }
        } else {
            method_switches(
                &SwitchRule {
                    cat: Arc::clone(&self.cat),
                    tree: self.tree.clone(),
                    wage_floor: self.wage_floor,
                    fixed_methods: self.fixed_methods,
                    loop_fix: self.loop_fix,
                    fear_keeps: self.fear_keeps,
                    own_input: self.own_input,
                    input_loss: self.input_loss,
                    scarcity: self.scarcity,
                    by_level: self.by_level,
                    family_hours: self.family_hours,
                    real_loss: self.real_loss,
                    tractor: self.tractor,
                    if_sold: self.if_sold,
                    nuclear_capital: self.nuclear_capital,
                    deep_lack: self.deep_lack,
                    // Only with `gradual`, which leaves this branch.
                    weekly_orders: false,
                    state_levels: false,
                },
                world,
                year,
                Turn::Year,
            )
        };
        // Schooling: literacy closes part of its gap each year, faster where people are richer
        // and where schools reach more of the children.
        let school = cat.building("school");
        // With schooling by cohort (`demography::education`), literacy comes from it in the
        // demography's January; this rule runs only without it.
        let by_cohort = world.education.regions.len() == econ.regions.len();
        let literacy = econ
            .regions
            .iter()
            .map(|r| {
                if by_cohort {
                    return r.literacy;
                }
                let total = r.population().max(1);
                let comfort: Fixed = r
                    .pops
                    .iter()
                    .map(|p| p.satisfaction[1] * p.size)
                    .sum::<Fixed>()
                    / total;
                // Mass schooling, radio and television speed it up.
                let boost = world
                    .research
                    .effects
                    .get(r.market as usize)
                    .map_or(Fixed::ONE, |e| Fixed::ONE + e[2] * milli(300));
                // Schooling beyond what the education law asks for does not count.
                let laws = &world.econ.markets[r.market as usize].laws;
                let religious = if r.colony {
                    RELIGIOUS_SCHOOLS * laws.effects[0].church_privilege
                } else {
                    Fixed::ZERO
                };
                let schools =
                    (super::public::coverage(cat, r, school, super::public::PUPILS_PER_PERSON)
                        + religious)
                        .min(laws.of(r).enrolment_target)
                        .min(Fixed::ONE);
                let reach = if school.is_some() {
                    SCHOOL_BASE + schools * SCHOOL_GAIN
                } else {
                    Fixed::ONE
                };
                let speed = (milli(8) + comfort * milli(25)) * boost * reach;
                r.literacy + (Fixed::ONE - r.literacy) * speed
            })
            .collect();
        // Stand-in for research until phase 2: productivity grows faster where more people can
        // read, and regions behind the leader catch up in proportion to the gap (capped at 2×).
        let leader = econ
            .regions
            .iter()
            .map(|r| r.tfp)
            .max()
            .unwrap_or(Fixed::ONE);
        let leader_start = econ
            .regions
            .iter()
            .map(|r| r.tfp_start)
            .max()
            .unwrap_or(Fixed::ONE);
        let tfp = econ
            .regions
            .iter()
            .map(|r| {
                // With research, technology moves productivity by building group and only the
                // rest of the 1925 gap (institutions, schooling) closes here.
                let own = if world.research.is_empty() {
                    milli(4) + r.literacy * milli(14)
                } else {
                    Fixed::ZERO
                };
                // Convergence is conditional: a region closes in on the share of the leader its
                // institutions allow, which starts at its 1925 standing and rises with schooling
                // (`CLOSE_WITH_SCHOOLING` of the rest at full literacy).
                let standing = (r.tfp_start / leader_start.max(milli(1))).min(Fixed::ONE);
                let reach = standing
                    + (Fixed::ONE - standing) * CLOSE_WITH_SCHOOLING * r.literacy * r.literacy;
                let gap = ((leader * reach - r.tfp) / r.tfp.max(milli(1)))
                    .clamp(Fixed::ZERO, Fixed::from_int(2));
                let catch_up = gap * (milli(5) + r.literacy * milli(20));
                r.tfp * (Fixed::ONE + own + catch_up)
            })
            .collect();
        let mut records = Vec::new();
        for (mi, m) in econ.markets.iter().enumerate() {
            let regions: Vec<_> = econ
                .regions
                .iter()
                .filter(|r| r.market as usize == mi)
                .collect();
            let population: i64 = regions.iter().map(|r| r.population()).sum();
            if population == 0 {
                continue;
            }
            let literacy = regions
                .iter()
                .map(|r| r.literacy * r.population())
                .sum::<Fixed>()
                / population;
            let urban = regions
                .iter()
                .map(|r| r.urban_share() * r.population())
                .sum::<Fixed>()
                / population;
            let basic = regions
                .iter()
                .flat_map(|r| r.pops.iter())
                .map(|p| (p.satisfaction[0] + p.satisfaction[1]) * p.size)
                .sum::<Fixed>()
                / (population * 2);
            records.push(YearRecord {
                year: year - 1,
                market: mi as u16,
                population,
                gdp: m.gdp_running,
                literacy,
                urban,
                basic_needs: fill(basic, Fixed::ONE),
            });
        }
        let series = (ctx.tick > 0)
            .then(|| super::series::close_year(year - 1, &world.series, econ, &world.demography));
        YearlyChanges {
            methods: switched.methods,
            switches: switched.orders,
            started: switched.started,
            moved: switched.moved,
            crossed: switched.crossed,
            literacy,
            tfp,
            records,
            series,
        }
    }
    fn apply(&self, ctx: &TickCtx, changes: YearlyChanges, world: &mut GameWorld) {
        // With `Switches::upkeep_replaces_wear` the funds have made good their part by month
        // (`last_plant::mend`) and the rest is already in `Plant::wear`.
        let by_month = self.cat.replaced_wear.is_some();
        let wear = if by_month { Fixed::ZERO } else { DEPRECIATION };
        // The last levels the funds keep up this year (EF1), before the wear.
        let mut kept = if self.last_plant_upkeep && !by_month && ctx.tick > 0 {
            super::last_plant::upkeep(&self.cat, world, DEPRECIATION)
        } else {
            Vec::new()
        };
        if self.hand_farms {
            // What does not wear out is not mended.
            kept.retain(|u| {
                let b = &self.cat.buildings[usize::from(u.kind)];
                !world.econ.regions[u.region]
                    .plants
                    .iter()
                    .any(|p| p.kind == u.kind && p.levels > 0 && kept_by_family(b, p.method))
            });
        }
        super::last_plant::order(&mut world.econ, &kept);
        let econ = &mut world.econ;
        // Trade by pair: the year closes on the first of January.
        if ctx.tick > 0 {
            econ.trade.roll_year();
        }
        let foreign = &mut world.foreign;
        // The state's levels worn out this year: (region, kind, levels).
        let mut worn: Vec<(usize, u16, i64)> = Vec::new();
        for (((ri, r, methods), lit), tfp) in econ
            .regions
            .iter_mut()
            .enumerate()
            .zip(changes.methods)
            .map(|((ri, r), m)| (ri, r, m))
            .zip(changes.literacy)
            .zip(changes.tfp)
        {
            r.literacy = lit;
            // The first January has no year behind it: no prices seen yet, and the 1925 plants
            // were sized for the methods they start with.
            if ctx.tick > 0 {
                // Owners hold levels of a kind, whatever the method: the wear is shared over all
                // of the kind's plants here (one, unless it is changing method level by level).
                let mut of_kind: Vec<(u16, i64)> = Vec::new();
                if self.by_level || self.tractor {
                    for p in &r.plants {
                        match of_kind.last_mut() {
                            Some(e) if e.0 == p.kind => e.1 += p.levels,
                            _ => of_kind.push((p.kind, p.levels)),
                        }
                    }
                }
                for (p, m) in r.plants.iter_mut().zip(methods) {
                    p.method = m;
                    let b = &self.cat.buildings[p.kind as usize];
                    let lasts = self.hand_farms && kept_by_family(b, p.method);
                    if !b.public && !b.informal && !lasts {
                        p.wear += Fixed::from_int(p.levels) * wear;
                        if let Some(u) = kept.iter().find(|u| u.region == ri && u.kind == p.kind) {
                            p.wear -= DEPRECIATION * u.kept;
                        }
                        let gone = p.wear.to_int_floor().min(p.levels);
                        // The state's levels (`econ::industry`) wear out with the rest, in
                        // proportion; the treasury replaces them, as a public work.
                        let state = world.industry.state_level(ri, p.kind);
                        let all = of_kind.iter_mut().find(|e| e.0 == p.kind);
                        let before = all.as_ref().map_or(p.levels, |e| e.1);
                        let state_gone = if state > 0 && before > 0 {
                            (gone * state / before).min(state)
                        } else {
                            0
                        };
                        if state_gone > 0 {
                            worn.push((ri, p.kind, state_gone));
                        }
                        foreign.plant_shrank(ri as u32, p.kind, before, before - gone);
                        if let Some(e) = all {
                            e.1 -= gone;
                        }
                        p.levels -= gone;
                        p.wear -= Fixed::from_int(gone);
                    }
                }
                r.tfp = tfp;
                if self.farm_gap && r.farm_tfp > Fixed::ZERO && r.farm_tfp < Fixed::ONE {
                    r.farm_tfp = super::farms::closed(&self.cat, r);
                }
            }
        }
        if self.farm_gap {
            world.farms.read(&econ.regions);
        }
        // The state's worn levels leave its share, and the treasury asks for them again: they
        // queue as public works, paid as any (E4: only the cash limits them).
        for (ri, kind, n) in worn {
            world.industry.add_state_level(ri, kind, -n);
            let market = world.econ.regions[ri].market;
            for _ in 0..n {
                world.levers.requests.push(super::levers::WorkRequest {
                    market,
                    region: ri as u32,
                    kind,
                });
            }
        }
        // The contracts and the laws of the hosts, on the plants left after the wear.
        if self.foreign_contract {
            crate::foreign_stakes::january(world, &self.cat, ctx.date.year);
        }
        let before: Vec<Fixed> = match self.bank_borders {
            Some(_) => (world.econ.markets.iter())
                .map(|m| m.money.inflation_last_year)
                .collect(),
            None => Vec::new(),
        };
        let econ = &mut world.econ;
        if ctx.tick > 0 {
            world.switching.orders.extend(changes.started);
            tractor::change(&mut econ.regions, &changes.moved);
            world.tractors.spend(&changes.crossed);
            for (m, goods) in econ.markets.iter_mut().zip(changes.switches) {
                for (g, q) in goods {
                    m.construction[g as usize] += q;
                }
            }
        }
        // Last year's inflation and the central banks; taxes for the year ahead.
        for (mi, m) in econ.markets.iter_mut().enumerate() {
            super::money::yearly(m, ctx.date.year, self.bank_borders.is_some());
            let before = (self.crisis_works && world.crisis_orders.of(mi).hold_taxes)
                .then(|| super::public::TaxesHeld::of(m));
            super::public::yearly_taxes(
                m,
                ctx.date.year,
                self.taxes_climb_back,
                self.taxes_come_down,
            );
            if let Some(before) = before {
                before.hold(m);
            }
            if let Some(rule) = &self.dividend {
                let reference = world.dividend.get(mi).copied().unwrap_or(Fixed::ZERO);
                super::public::dividend_taxes(m, &self.cat, rule, reference);
            }
        }
        if let Some(borders) = &self.bank_borders {
            super::bank::january(world, borders, &before, ctx.date.year);
        }
        let econ = &mut world.econ;
        // The first January of the run has no full year behind it: keep the 1925 figures.
        if ctx.tick > 0 {
            econ.history.extend(changes.records);
            if let Some(series) = changes.series {
                world.series.close(series);
            }
            // The mass media (`media`): each market's stocks move by the year that closed.
            if let Some(rules) = &self.media {
                let n = econ.markets.len();
                let last = ctx.date.year - 1;
                let mut by: Vec<crate::media::MarketYear> = (0..n)
                    .map(|_| crate::media::MarketYear {
                        population: 0,
                        literacy: Fixed::ZERO,
                        gdp_per_head: Fixed::ZERO,
                        open: [false; 3],
                    })
                    .collect();
                for r in econ.history.iter().rev().take_while(|r| r.year == last) {
                    if let Some(m) = by.get_mut(usize::from(r.market)) {
                        m.population = r.population;
                        m.literacy = r.literacy;
                        m.gdp_per_head = if r.population > 0 {
                            r.gdp / r.population
                        } else {
                            Fixed::ZERO
                        };
                    }
                }
                for (mi, m) in by.iter_mut().enumerate() {
                    for k in 0..3 {
                        let t = usize::from(rules.sets[k].0);
                        m.open[k] = world
                            .research
                            .stage
                            .get(mi)
                            .and_then(|s| s.get(t))
                            .is_some_and(|s| *s >= crate::research::Stage::Industrial);
                    }
                }
                crate::media::year(rules, &mut world.media, &by);
            }
            for m in &mut econ.markets {
                m.gdp_last_year = m.gdp_running;
                m.gdp_running = Fixed::ZERO;
            }
        }
    }
}

/// Goods a market orders: (good, quantity).
type Orders = Vec<(u16, Fixed)>;

/// What the method switches read from their system: `Yearly` once a year for every plant, or
/// [`MethodSwitches`] each month for a twelfth of the regions (`Switches::gradual_switches`).
pub struct SwitchRule {
    pub cat: Arc<Catalogue>,
    pub tree: Option<Arc<crate::research::TechTree>>,
    pub wage_floor: bool,
    pub fixed_methods: bool,
    pub loop_fix: bool,
    /// `Switches::fear_keeps_money`: the investors' fear holds back the machines of a new method.
    pub fear_keeps: bool,
    /// `Switches::own_input_fix`.
    pub own_input: bool,
    /// `Switches::method_by_input_loss` (CG1 b).
    pub input_loss: bool,
    /// EW1 (A) (`Switches::wage_by_scarcity`): a plant weighs its methods at its state's wage
    /// (`econ::scarcity::relative`), not the country's.
    pub scarcity: bool,
    /// TM1 (`Switches::switch_by_level`): the fund pays the switch level by level, and a level
    /// changes when its equipment comes (`econ::switching`).
    pub by_level: bool,
    /// TR1 (`Switches::family_hours_unpaid`): a farm weighing a method counts no wage for the
    /// peasants it already has, on either side of the comparison.
    pub family_hours: bool,
    /// `Switches::switch_by_real_loss`: a plant that loses money weighs a new method against what
    /// it loses, not against zero ([`worth_switching`]).
    pub real_loss: bool,
    /// TR1 (`Switches::tractor_pace_by_gain`): the farms that take up the
    /// tractor change level by level, as far as the country's quota goes (`econ::tractor`).
    pub tractor: bool,
    /// `Switches::staple_farms_switch_if_sold`: grain, maize and rice farms change method only
    /// where the country sells what they grow ([`unsold`]).
    pub if_sold: bool,
    /// `Switches::nuclear_capital`: the capital of the method a plant already runs does not count
    /// against changing it.
    pub nuclear_capital: bool,
    /// `Switches::orders_on_monday`: the methods the government fixed are [`OrderedMethods`]'s,
    /// every week, and the state's turn leaves them alone.
    pub weekly_orders: bool,
    /// `Switches::state_levels_obey`: an order holds for the state's own levels under any law, and
    /// the treasury pays their switch ([`state_switches`]).
    pub state_levels: bool,
    /// `Switches::deep_power_lack_asks`: a switch the state cannot feed even by half asks for power.
    pub deep_lack: bool,
}

/// Whose turn it is to look at the methods.
#[derive(Clone, Copy)]
enum Turn<'a> {
    /// Every region's, on 1 January.
    Year,
    /// That of the regions whose index is this month (0 to 11) modulo 12.
    Month(usize),
    /// Only the government's orders, in the regions marked (`Switches::orders_on_monday`).
    Orders(&'a [bool]),
}

impl Turn<'_> {
    fn of(self, region: usize) -> bool {
        match self {
            Self::Year => true,
            Self::Month(c) => usize::from(switch_month(region)) - 1 == c,
            Self::Orders(due) => due[region],
        }
    }

    fn orders(self) -> bool {
        matches!(self, Self::Orders(_))
    }
}

impl SwitchRule {
    /// The rule the game runs with `switches`.
    pub fn new(
        cat: Arc<Catalogue>,
        tree: Option<Arc<crate::research::TechTree>>,
        switches: &crate::game::Switches,
    ) -> Self {
        Self {
            cat,
            tree,
            wage_floor: switches.small_market_wage_floor,
            fixed_methods: switches.fixed_methods,
            loop_fix: switches.construction_loop_fix,
            fear_keeps: switches.fear_keeps_money,
            own_input: switches.own_input_fix,
            input_loss: switches.method_by_input_loss,
            scarcity: switches.wage_by_scarcity,
            by_level: switches.switch_by_level,
            tractor: switches.tractor_pace_by_gain,
            family_hours: switches.family_hours_unpaid,
            real_loss: switches.switch_by_real_loss,
            if_sold: switches.staple_farms_switch_if_sold,
            nuclear_capital: switches.nuclear_capital,
            weekly_orders: switches.gradual_switches
                && switches.fixed_methods
                && switches.orders_on_monday,
            state_levels: switches.state_levels_on(),
            deep_lack: switches.deep_power_lack_asks,
        }
    }
}

/// What the switches decide: the methods the plants run next, the equipment ordered by market,
/// and the levels that wait for it (`Switches::switch_by_level`).
#[derive(Default)]
struct Switched {
    methods: Vec<Vec<u8>>,
    orders: Vec<Orders>,
    started: Vec<Switching>,
    /// Levels of the tractor's crops that change apart from the rest of their plant, and how many
    /// take up the tractor out of each market's quota (`econ::tractor`).
    moved: Vec<Moved>,
    crossed: Vec<i64>,
    /// By region that looked at its methods, what the switches that wait for power ask of the
    /// lines (`econ::line_works`); empty without `power_lines`.
    asked: Vec<(usize, Asked)>,
    /// By market, what the treasury hands the fund for the machines of the state's levels.
    by_treasury: Vec<Fixed>,
}

/// Whether a method that scores `new` (`monthly::method_score`) beats the one in use, `current`,
/// by [`SWITCH_MARGIN`]. A plant that loses money compares with zero, so it stays on its method
/// until another one earns; with `real_loss` (`Switches::switch_by_real_loss`) it moves as soon
/// as the other one cuts the loss by the same margin.
pub fn worth_switching(new: Fixed, current: Fixed, real_loss: bool) -> bool {
    if real_loss && current.is_negative() {
        return new > current - current * (SWITCH_MARGIN - Fixed::ONE);
    }
    new > current.max(Fixed::ZERO) * SWITCH_MARGIN
}

/// By market and kind, the staple farms ([`STAPLE_FARMS`]) whose country does not sell what they
/// can grow: the levels at work times the share of the harvest sold last week, under
/// `monthly::BUSY_UTILIZATION` of the levels built and being built. It is the bar a new level of
/// the same farm must clear, with the sales added.
pub fn unsold(cat: &Catalogue, econ: &super::Economy) -> Vec<Vec<bool>> {
    let none = vec![Fixed::ZERO; cat.buildings.len()];
    let mut used = vec![none.clone(); econ.markets.len()];
    let mut built = vec![none; econ.markets.len()];
    for r in &econ.regions {
        for p in &r.plants {
            let (mi, k) = (usize::from(r.market), usize::from(p.kind));
            let levels = Fixed::from_int(p.levels);
            used[mi][k] += levels * p.utilization;
            built[mi][k] += levels;
        }
    }
    let mut out = vec![vec![false; cat.buildings.len()]; econ.markets.len()];
    for (mi, m) in econ.markets.iter().enumerate() {
        for p in &m.queue {
            built[mi][usize::from(p.kind)] += Fixed::ONE;
        }
        for key in STAPLE_FARMS {
            let Some(k) = cat.building(key) else { continue };
            let crop = usize::from(cat.buildings[k].methods[0].outputs[0].0);
            out[mi][k] = built[mi][k] > Fixed::ZERO
                && used[mi][k] * m.sell_ratio[crop]
                    < built[mi][k] * super::monthly::BUSY_UTILIZATION;
        }
    }
    out
}

/// What the plants of a region would like to run next.
struct Wishes {
    /// The methods the state's own transport and power allow, the switches that wait left out.
    methods: Vec<u8>,
    /// Gain per level of the switch each plant wants, whether it waits or not.
    gains: Vec<Fixed>,
    /// Levels whose switch waits, by the local good the state lacks (`Catalogue::local` order).
    held: Vec<i64>,
    /// What those that wait for power ask of the lines (`Switches::power_lines`).
    asked: Asked,
}

/// By region, the levels whose next method waits for each local good (`Catalogue::local` order):
/// the state has too little transport or power to spare for it. Every region as if it were its
/// turn, before asking whether the fund can pay. Reads only, for the bench.
pub fn held_switches(rule: &SwitchRule, world: &GameWorld, year: i32) -> Vec<Vec<i64>> {
    wishes(rule, world, year, Turn::Year, None)
        .into_iter()
        .map(|w| w.held)
        .collect()
}

/// The methods the plants of the regions whose `turn` it is want, as far as the state can feed
/// them. With `moves`, only what the state's levels in it want: by region and plant, the method
/// ordered and how many levels go to it.
fn wishes(
    rule: &SwitchRule,
    world: &GameWorld,
    year: i32,
    turn: Turn<'_>,
    moves: Option<&StateMoves>,
) -> Vec<Wishes> {
    let part = |ri: usize, i: usize| moves.and_then(|m| m.get(&(ri, i)).copied());
    let cat = &*rule.cat;
    let econ = &world.econ;
    let unlocks = Unlocks::new(cat, year, rule.tree.as_deref(), &world.research)
        .with_own_input(rule.own_input)
        .with_input_loss(rule.input_loss);
    let wages = super::monthly::market_wages(econ, rule.wage_floor);
    // EW1 (A): each state's wage over its country's average.
    let relative = rule
        .scarcity
        .then(|| super::scarcity::relative(econ, &super::scarcity::factors(cat, econ)));
    let national = super::local::national(
        cat,
        rule.tree.as_deref(),
        &world.research,
        econ.markets.len(),
    );
    let unsold = rule.if_sold.then(|| unsold(cat, econ));
    // By region: the switch each plant wants, and its gain.
    // With `lit` (the electricity's place among the goods), what those of a state with less than
    // half the power it asks would want with all of it; the other states' want nothing here.
    let look = |lit: Option<usize>| -> Vec<Vec<Option<(u8, Fixed)>>> {
        econ.regions
            .par_iter()
            .enumerate()
            .map(|(ri, r)| {
                let m = &econ.markets[r.market as usize];
                // Not its turn: the plants keep their methods.
                let mut looks = turn.of(ri);
                // Transport and power are judged at the state's price and supply.
                let mut view =
                    super::local::View::last_week(cat, m, r, &national[r.market as usize])
                        .with_split(cat, super::split::of(&world.split_goods, ri))
                        .with_received(cat, world.sales.of(ri));
                if let Some(g) = lit {
                    looks &= view.buy[g] < Fixed::from_ratio(1, 2);
                    view.buy[g] = Fixed::ONE;
                }
                r.plants
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        if moves.is_some() {
                            let country = usize::from(r.market);
                            let kind = usize::from(p.kind);
                            return part(ri, i)
                                .filter(|&(to, _)| {
                                    let to = usize::from(to);
                                    super::monthly::method_usable(
                                        cat, kind, to, &unlocks, country, &view.buy,
                                    )
                                })
                                .map(|(to, _)| (to, MANDATED));
                        }
                        if !looks {
                            return None;
                        }
                        let b = &cat.buildings[p.kind as usize];
                        let wage = world.farm_pay.wage_for(
                            b,
                            usize::from(r.market),
                            wages[r.market as usize],
                        );
                        let wage = match &relative {
                            Some(rel) => wage * rel[ri],
                            None => wage,
                        };
                        let tfp = plant_tfp(r, m, b);
                        let now = &b.methods[p.method as usize];
                        let family = if rule.family_hours {
                            now.family_hands()
                        } else {
                            0
                        };
                        let price = view.plan_price();
                        let current = now.profit_with_family(&price, tfp, wage, family);
                        // A method the government fixed (`econ::industry`, M1): the plant moves
                        // to it whatever it earns, ahead of the market's switches, or keeps its
                        // method while it cannot run the fixed one.
                        if let Some(fixed) = super::monthly::fixed_method(
                            cat,
                            world,
                            rule.fixed_methods,
                            p.kind as usize,
                            &unlocks,
                            ri,
                            &price,
                            &view.buy,
                            tfp,
                            wage,
                        ) {
                            return fixed
                                .filter(|&(mi, _)| mi != p.method)
                                .filter(|_| turn.orders() || !rule.weekly_orders)
                                .map(|(mi, _)| (mi, MANDATED));
                        }
                        // What no order holds waits for its state's month.
                        if turn.orders() {
                            return None;
                        }
                        // Nobody modernizes a farm whose harvest finds no buyer.
                        if unsold
                            .as_ref()
                            .is_some_and(|u| u[usize::from(r.market)][usize::from(p.kind)])
                        {
                            return None;
                        }
                        match best_method_with_family(
                            cat,
                            p.kind as usize,
                            &unlocks,
                            r.market as usize,
                            &price,
                            &view.buy,
                            tfp,
                            wage,
                            family,
                        ) {
                            Some((mi, profit))
                                if mi != p.method
                                    && worth_switching(
                                        super::monthly::method_score(
                                            &b.methods[mi as usize],
                                            profit,
                                        ),
                                        // What stands is paid for: only the new method answers for
                                        // its capital (`Method::capital`).
                                        if rule.nuclear_capital {
                                            current
                                        } else {
                                            super::monthly::method_score(now, current)
                                        },
                                        rule.real_loss,
                                    )
                                    && super::monthly::pays_wires(
                                        super::monthly::wires(cat, p.kind as usize, mi, tfp),
                                        profit - current,
                                        &econ.markets[r.market as usize],
                                    ) =>
                            {
                                Some((mi, profit - current))
                            }
                            _ => None,
                        }
                    })
                    .collect()
            })
            .collect()
    };
    let candidates = look(None);
    let lit = (cat.power_lines.as_deref())
        .filter(|_| rule.deep_lack && moves.is_none() && !turn.orders())
        .map(|rules| look(Some(usize::from(cat.local[rules.local_index()]))));
    // What the power lines could bring to the switches a state cannot feed by itself.
    let brought = cat.power_lines.as_deref().map(|rules| {
        let li = rules.local_index();
        let (spare, want): (Vec<Fixed>, Vec<Fixed>) = econ
            .regions
            .par_iter()
            .zip(&candidates)
            .enumerate()
            .map(|(ri, (r, wants))| {
                let m = &econ.markets[r.market as usize];
                let sent = world.power_lines.sent.get(ri).copied();
                let spare = own_spare(cat, r, m, li) - sent.unwrap_or(Fixed::ZERO);
                let more: Fixed = r
                    .plants
                    .iter()
                    .enumerate()
                    .zip(wants)
                    .filter_map(|((i, p), c)| {
                        let p = &moving(p, part(ri, i));
                        let extra = more_use(cat, r, m, p, (*c)?.0, cat.local[li]);
                        Some(extra.max(Fixed::ZERO))
                    })
                    .sum();
                let left = spare.max(Fixed::ZERO) - more;
                (left.max(Fixed::ZERO), (-left).max(Fixed::ZERO))
            })
            .unzip();
        (
            li,
            super::power_lines::could_arrive(rules, world, spare, want),
        )
    });
    econ.regions
        .par_iter()
        .zip(candidates)
        .enumerate()
        .map(|(ri, (r, candidates))| {
            let m = &econ.markets[r.market as usize];
            let gains: Vec<Fixed> = candidates
                .iter()
                .map(|c| c.map_or(Fixed::ZERO, |(_, g)| g))
                .collect();
            // The lines also took part of what the state could spare last week.
            let by_line = brought.as_ref().map(|(li, arrives)| {
                let sent = world.power_lines.sent.get(ri).copied();
                (*li, arrives[ri], sent.unwrap_or(Fixed::ZERO))
            });
            let national = &national[r.market as usize];
            let mut wanted: Vec<Option<(u8, Fixed)>> = if by_line.is_some() {
                candidates.clone()
            } else {
                Vec::new()
            };
            if let Some(lit) = &lit {
                for (want, lit) in wanted.iter_mut().zip(&lit[ri]) {
                    *want = lit.or(*want);
                }
            }
            let part = |i| part(ri, i);
            let (methods, held, left) =
                power_at_hand(cat, r, m, national, by_line, candidates, part);
            let asked = by_line.map_or_else(Asked::default, |(li, arrives, _)| {
                let mut asked = waiting_for_power(cat, r, m, li, &wanted, &methods);
                // What the lines would still bring is there for them, but not enough.
                let rest = arrives.min(left[li]).max(Fixed::ZERO);
                asked.serve(rest);
                asked
            });
            Wishes {
                methods,
                gains,
                held,
                asked,
            }
        })
        .collect()
}

/// The methods the plants run next and the equipment the switches order, by market. Only the
/// regions whose `turn` it is look at their methods; the others keep theirs.
fn method_switches(rule: &SwitchRule, world: &GameWorld, year: i32, turn: Turn<'_>) -> Switched {
    let cat = &*rule.cat;
    let econ = &world.econ;
    let mut asked = Vec::new();
    let state = match rule.state_levels {
        true => state_switches(rule, world, year, turn),
        false => StateSwitches::default(),
    };
    let methods = wishes(rule, world, year, turn, None)
        .into_iter()
        .enumerate()
        .map(|(ri, w)| {
            // An order asks nothing of the lines, and must not wipe what the state's turn asked.
            if cat.power_lines.is_some() && !turn.orders() && turn.of(ri) {
                asked.push((ri, w.asked));
            }
            (w.methods, w.gains)
        })
        .collect();
    let waiting = rule.by_level.then_some(&world.switching);
    let tractor = rule.tractor.then(|| {
        (
            tractor::Methods::new(cat, true),
            world.tractors.open(econ.markets.len()),
        )
    });
    let owed: Vec<Fixed> = (0..econ.markets.len())
        .map(|mi| world.power_lines.owed(cat, econ, mi))
        .collect();
    let paid = paid_switches(
        cat,
        econ,
        &owed,
        methods,
        rule.loop_fix,
        rule.fear_keeps,
        waiting,
        &state.theirs,
        tractor,
    );
    let mut out = Switched { asked, ..paid };
    state.join(cat, econ, &mut out);
    out
}

/// By region and plant, the method ordered for the state's levels there and how many of them have
/// still to go to it.
type StateMoves = BTreeMap<(usize, usize), (u8, i64)>;

/// The switches of the state's own levels (`Switches::state_levels_obey`).
#[derive(Default)]
struct StateSwitches {
    /// By region and plant, the levels that are the state's under an order: the owners' switches,
    /// and the fund's money, leave them alone.
    theirs: BTreeMap<(usize, usize), i64>,
    started: Vec<Switching>,
    /// By market, their price today.
    cost: Vec<Fixed>,
}

impl StateSwitches {
    /// Adds the switches to `out`: the machines go to the country's orders, which the fund buys
    /// week by week, and the treasury hands it their price of today.
    fn join(self, cat: &Catalogue, econ: &super::Economy, out: &mut Switched) {
        for s in &self.started {
            let r = &econ.regions[s.region as usize];
            let mi = usize::from(r.market);
            let m = &econ.markets[mi];
            let kind = usize::from(s.kind);
            let tfp = plant_tfp(r, m, &cat.buildings[kind]);
            let capital = switch_capital(cat, kind, s.to, tfp) * s.levels;
            for &(g, share, work) in &cat.buildings[kind].construction {
                if !work {
                    let money = capital.mul_ratio(share, 1000);
                    out.orders[mi].push((g, money / m.price[usize::from(g)]));
                }
            }
        }
        out.started.extend(self.started);
        out.by_treasury = self.cost;
    }
}

/// Where the state's levels of `kind` in region `ri` are under an order for `to`, those already
/// waiting for its machines left out ([`super::industry::state_split`]).
fn split_for(world: &GameWorld, ri: usize, kind: u16, to: u8) -> Vec<(usize, i64)> {
    let plants = &world.econ.regions[ri].plants;
    let levels = world.econ.regions[ri].levels_of(kind);
    let own = world.industry.state_level(ri, kind).min(levels);
    let own = (own - world.switching.coming(ri, kind, to)).max(0);
    super::industry::state_split(plants, kind, own, to, |p| {
        p.levels - world.switching.waiting(ri, kind, p.method)
    })
}

/// The orders that stand for the state's levels in the regions `of` picks: (region, kind, method).
fn state_orders(
    world: &GameWorld,
    of: impl Fn(usize) -> bool,
) -> impl Iterator<Item = (usize, u16, u8)> {
    (world.industry.state_levels.iter().enumerate())
        .filter(move |(ri, _)| of(*ri))
        .flat_map(move |(ri, list)| {
            list.iter().filter_map(move |&(kind, _)| {
                let to = super::industry::state_order(world, ri, kind)?;
                Some((ri, kind, to))
            })
        })
}

/// The state's levels that go to the method ordered for them, in the regions whose `turn` it is,
/// as far as the treasury pays ([`super::public::machines_cash`]).
fn state_switches(
    rule: &SwitchRule,
    world: &GameWorld,
    year: i32,
    turn: Turn<'_>,
) -> StateSwitches {
    let mut out = StateSwitches::default();
    let mut moves = StateMoves::new();
    let looks = turn.orders() || !rule.weekly_orders;
    for (ri, kind, to) in state_orders(world, |ri| turn.of(ri)) {
        for (i, n) in split_for(world, ri, kind, to) {
            out.theirs.insert((ri, i), n);
            if looks && world.econ.regions[ri].plants[i].method != to {
                moves.insert((ri, i), (to, n));
            }
        }
    }
    if moves.is_empty() {
        return out;
    }
    let weeks = match turn {
        Turn::Orders(_) => Fixed::ONE,
        _ => Fixed::from_ratio(52, 12),
    };
    let paid = pay_moves(rule, world, year, turn, &moves, weeks);
    out.started = paid.started;
    out.cost = paid.cost;
    out
}

/// What of `moves` starts: the levels whose method runs there (known, with its inputs, power and
/// transport at hand), and of them those the treasury pays, in the order of the regions.
struct PaidMoves {
    can_run: i64,
    price: Fixed,
    started: Vec<Switching>,
    cost: Vec<Fixed>,
}

fn pay_moves(
    rule: &SwitchRule,
    world: &GameWorld,
    year: i32,
    turn: Turn<'_>,
    moves: &StateMoves,
    weeks: Fixed,
) -> PaidMoves {
    let cat = &*rule.cat;
    let econ = &world.econ;
    let want = wishes(rule, world, year, turn, Some(moves));
    let mut out = PaidMoves {
        can_run: 0,
        price: Fixed::ZERO,
        started: Vec::new(),
        cost: vec![Fixed::ZERO; econ.markets.len()],
    };
    let mut cash: BTreeMap<usize, Fixed> = BTreeMap::new();
    for (&(ri, i), &(to, n)) in moves {
        if want[ri].methods[i] != to {
            continue;
        }
        let r = &econ.regions[ri];
        let p = &r.plants[i];
        let mi = usize::from(r.market);
        let tfp = plant_tfp(r, &econ.markets[mi], &cat.buildings[usize::from(p.kind)]);
        let level = switch_cost(cat, usize::from(p.kind), to, tfp);
        out.can_run += n;
        out.price += level * n;
        let left = cash
            .entry(mi)
            .or_insert_with(|| super::public::machines_cash(cat, world, mi, rule.loop_fix, weeks));
        let n = match level > Fixed::ZERO {
            true => n.min((*left / level).to_int_floor()),
            false => n,
        };
        if n <= 0 {
            continue;
        }
        *left -= level * n;
        out.cost[mi] += level * n;
        out.started.push(Switching {
            region: ri as u32,
            kind: p.kind,
            from: p.method,
            to,
            levels: n,
            done: 0,
            left: Fixed::ONE,
        });
    }
    out
}

/// What an order for `method` does to the state's levels of a kind, read before it is given or
/// while it stands (`Switches::state_levels_obey`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateOrderReading {
    /// Levels of the kind, and of them the state's.
    pub all: i64,
    pub own: i64,
    /// Of the state's: those that already run the method, and those waiting for its machines.
    pub on_it: i64,
    pub coming: i64,
    /// Those still to switch, and of them those that cannot run it where they are (unknown, or
    /// short of its inputs, power or transport).
    pub to_switch: i64,
    pub cannot: i64,
    /// The treasury's price for the ones that can, and how many it pays with this week's cash.
    pub price: Fixed,
    pub pays_now: i64,
}

/// Reads an order for `method` on the state's levels of `kind` in market `mi`, in the one `region`
/// or in the whole country. Changes nothing.
pub fn read_state_order(
    rule: &SwitchRule,
    world: &GameWorld,
    year: i32,
    mi: usize,
    region: Option<usize>,
    kind: u16,
    method: u8,
) -> StateOrderReading {
    let mut out = StateOrderReading::default();
    let mut moves = StateMoves::new();
    for (ri, r) in world.econ.regions.iter().enumerate() {
        if usize::from(r.market) != mi || region.is_some_and(|x| x != ri) {
            continue;
        }
        let levels = r.levels_of(kind);
        let own = world.industry.state_level(ri, kind).min(levels);
        out.all += levels;
        out.own += own;
        out.coming += world.switching.coming(ri, kind, method).min(own);
        for (i, n) in split_for(world, ri, kind, method) {
            if r.plants[i].method == method {
                out.on_it += n;
            } else {
                out.to_switch += n;
                moves.insert((ri, i), (method, n));
            }
        }
    }
    if !moves.is_empty() {
        let paid = pay_moves(rule, world, year, Turn::Year, &moves, Fixed::ONE);
        out.cannot = out.to_switch - paid.can_run;
        out.price = paid.price;
        out.pays_now = paid.started.iter().map(|s| s.levels).sum();
    }
    out
}

/// Plant `p` with only the levels of `part`, when only they switch.
fn moving(p: &super::Plant, part: Option<(u8, i64)>) -> std::borrow::Cow<'_, super::Plant> {
    match part {
        Some((_, levels)) => std::borrow::Cow::Owned(super::Plant {
            levels,
            ..p.clone()
        }),
        None => std::borrow::Cow::Borrowed(p),
    }
}

/// `Switches::gradual_switches`: the month (1 to 12) on whose first day region `ri` looks at its
/// methods, its index modulo 12 ([`MethodSwitches`]).
pub fn switch_month(ri: usize) -> u8 {
    (ri % 12) as u8 + 1
}

/// `Switches::gradual_switches`: the switches of method run on the first of each month for the
/// regions whose index is the month (0 to 11) modulo 12, each paid from what the fund has free
/// that month, as firms renew their equipment at different times of the year; `Yearly` leaves
/// the methods alone. Not in the first year, whose plants were sized for the methods they
/// start with (no year of prices behind them).
pub struct MethodSwitches {
    pub rule: SwitchRule,
}

pub struct SwitchChanges(Switched);

impl System<GameWorld> for MethodSwitches {
    type Changes = Option<SwitchChanges>;
    fn name(&self) -> &'static str {
        "economy-method-switches"
    }
    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 1 }
    }
    fn access(&self) -> Access {
        Access::new().read(ECON).write(ECON)
    }
    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Option<SwitchChanges> {
        // The first year: `Yearly` keeps the 1925 methods until it closes a year.
        if world.econ.history.is_empty() {
            return None;
        }
        let cohort = usize::from(ctx.date.month).saturating_sub(1) % 12;
        Some(SwitchChanges(method_switches(
            &self.rule,
            world,
            ctx.date.year,
            Turn::Month(cohort),
        )))
    }
    fn apply(&self, _ctx: &TickCtx, changes: Option<SwitchChanges>, world: &mut GameWorld) {
        if let Some(changes) = changes {
            changes.apply(world);
        }
    }
}

impl SwitchChanges {
    fn apply(self, world: &mut GameWorld) {
        let Self(changes) = self;
        world.switching.orders.extend(changes.started);
        world.tractors.spend(&changes.crossed);
        if !changes.asked.is_empty() {
            let asked = &mut world.power_lines.asked;
            asked.resize(world.econ.regions.len(), Asked::default());
            for (ri, a) in changes.asked {
                asked[ri] = a;
            }
        }
        let econ = &mut world.econ;
        for (r, methods) in econ.regions.iter_mut().zip(changes.methods) {
            for (p, m) in r.plants.iter_mut().zip(methods) {
                p.method = m;
            }
        }
        tractor::change(&mut econ.regions, &changes.moved);
        for (m, goods) in econ.markets.iter_mut().zip(changes.orders) {
            for (g, q) in goods {
                m.construction[g as usize] += q;
            }
        }
        // The state's machines: the fund buys them with what the treasury hands it, a public
        // work in the week's budget.
        for (m, cost) in econ.markets.iter_mut().zip(changes.by_treasury) {
            m.treasury -= cost;
            m.pool += cost;
            m.budget.works += cost;
        }
    }
}

/// `Switches::orders_on_monday`: each Monday the plants that do not run the method the government
/// fixed for them start on it, whatever their state's month, from the first year on. Same price
/// and same purse as in the state's turn ([`paid_switches`]): what the fund cannot pay this week
/// is asked again the next. The owners' own switches stay with [`MethodSwitches`].
pub struct OrderedMethods {
    pub rule: SwitchRule,
}

impl System<GameWorld> for OrderedMethods {
    type Changes = Option<SwitchChanges>;
    fn name(&self) -> &'static str {
        "economy-ordered-methods"
    }
    fn cadence(&self) -> Cadence {
        Cadence::Weekly(Weekday::Monday)
    }
    fn access(&self) -> Access {
        Access::new().read(ECON).write(ECON)
    }
    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Option<SwitchChanges> {
        let due = due(&self.rule, world);
        due.contains(&true).then(|| {
            SwitchChanges(method_switches(
                &self.rule,
                world,
                ctx.date.year,
                Turn::Orders(&due),
            ))
        })
    }
    fn apply(&self, _ctx: &TickCtx, changes: Option<SwitchChanges>, world: &mut GameWorld) {
        if let Some(changes) = changes {
            changes.apply(world);
        }
    }
}

/// By region, whether some plant still has levels to move to the method the government fixed:
/// those already waiting for their machines are not asked again.
fn due(rule: &SwitchRule, world: &GameWorld) -> Vec<bool> {
    let regions = world.econ.regions.iter().enumerate();
    if world.industry.methods.is_empty() && world.state_methods.is_empty() {
        return vec![false; regions.len()];
    }
    regions
        .map(|(ri, r)| {
            r.plants.iter().any(|p| {
                let waiting = if rule.by_level {
                    world.switching.waiting(ri, p.kind, p.method)
                } else {
                    0
                };
                p.levels > waiting
                    && super::industry::ordered_method(&rule.cat, world, ri, p.kind)
                        .is_some_and(|m| m != p.method)
            }) || rule.state_levels
                && state_orders(world, |x| x == ri).any(|(_, kind, to)| {
                    (split_for(world, ri, kind, to).iter()).any(|&(i, _)| r.plants[i].method != to)
                })
        })
        .collect()
}

/// A new method is new equipment: the switches the plants want (`wanted`: methods by region
/// and the gain per level of each switch) are paid by the country's investment pool, the most
/// profitable for the money first, as far as the pool goes. A switch costs the equipment part
/// (what is not building work) of the construction basket of a level of the new method; it
/// joins the market's construction orders like the machines of a new level.
#[allow(clippy::too_many_arguments)]
fn paid_switches(
    cat: &Catalogue,
    econ: &super::Economy,
    // What each fund still owes the power lines going up.
    owed: &[Fixed],
    wanted: Vec<(Vec<u8>, Vec<Fixed>)>,
    loop_fix: bool,
    fear_keeps: bool,
    // The switches under way when they go level by level.
    by_level: Option<&SwitchingState>,
    // By region and plant, the state's levels: neither the owners nor the fund switch them.
    theirs: &BTreeMap<(usize, usize), i64>,
    // The methods with a tractor and the levels each market may still put on one.
    tractor: Option<(tractor::Methods, Vec<i64>)>,
) -> Switched {
    let (tractors, mut open) = match tractor {
        Some((methods, open)) => (Some(methods), open),
        None => (None, Vec::new()),
    };
    // Whether the levels of a kind change one by one: all with TM1, the tractor's crops with TR1.
    let covered = |kind: u16| tractors.as_ref().is_some_and(|t| t.covers(kind));
    let mut crossed = vec![0; open.len()];
    let mut moved: Vec<Moved> = Vec::new();
    let mut budget: Vec<Fixed> = econ
        .markets
        .iter()
        .zip(owed)
        .map(|(m, lines)| {
            let free = m.pool - super::monthly::committed(cat, m, loop_fix) - *lines;
            if fear_keeps {
                super::confidence::open_to_works(m.confidence.as_ref(), free, cat.works_in_fear)
            } else {
                free
            }
        })
        .collect();
    // The switches the government ordered (`econ::industry`) come out of the fund ahead of the
    // works it committed to: what they spend is taken from the market's switches and, through
    // the orders, from the new works of the months after.
    let mut ordered: Vec<Fixed> = econ.markets.iter().map(|m| m.pool).collect();
    // (gain per unit of cost, region, plant, cost)
    let mut offers: Vec<Vec<(Fixed, usize, usize, Fixed)>> = vec![Vec::new(); econ.markets.len()];
    for (ri, (r, (methods, gains))) in econ.regions.iter().zip(&wanted).enumerate() {
        for (i, p) in r.plants.iter().enumerate() {
            let new = methods[i];
            if new == p.method {
                continue;
            }
            let tfp = plant_tfp(
                r,
                &econ.markets[r.market as usize],
                &cat.buildings[p.kind as usize],
            );
            let level_cost = switch_cost(cat, p.kind as usize, new, tfp);
            // Level by level, those already waiting for their machines are out.
            let free = by_level.map_or(p.levels, |s| p.levels - s.waiting(ri, p.kind, p.method))
                - theirs.get(&(ri, i)).copied().unwrap_or(0);
            if by_level.is_some() && free <= 0 {
                continue;
            }
            let cost = level_cost * free;
            let ratio = if gains[i] == MANDATED {
                Fixed::MAX
            } else if level_cost > Fixed::ZERO {
                gains[i] / level_cost
            } else {
                Fixed::MAX
            };
            offers[r.market as usize].push((ratio, ri, i, cost));
        }
    }
    let mut methods: Vec<Vec<u8>> = econ
        .regions
        .iter()
        .map(|r| r.plants.iter().map(|p| p.method).collect())
        .collect();
    let mut orders: Vec<Orders> = vec![Vec::new(); econ.markets.len()];
    let mut started: Vec<Switching> = Vec::new();
    for (mi, mut list) in offers.into_iter().enumerate() {
        list.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let m = &econ.markets[mi];
        for (ratio, ri, i, mut cost) in list {
            let r = &econ.regions[ri];
            let p = &r.plants[i];
            let new = wanted[ri].0[i];
            let tfp = plant_tfp(r, m, &cat.buildings[p.kind as usize]);
            let mut n = p.levels;
            let mandated = ratio == Fixed::MAX && wanted[ri].1[i] == MANDATED;
            let apart = covered(p.kind);
            // The government's order is not a farmer who copies another: no quota holds it.
            let crosses = !mandated
                && tractors
                    .as_ref()
                    .is_some_and(|t| t.crosses(p.kind, p.method, new));
            if by_level.is_some() || apart {
                // As many levels as the money pays.
                n -= by_level.map_or(0, |s| s.waiting(ri, p.kind, p.method));
                n -= theirs.get(&(ri, i)).copied().unwrap_or(0);
                if crosses {
                    n = n.min(open[mi]);
                }
                let level = switch_cost(cat, p.kind as usize, new, tfp);
                let purse = if mandated { ordered[mi] } else { budget[mi] };
                if level > Fixed::ZERO {
                    n = n.min((purse / level).to_int_floor());
                }
                if n <= 0 {
                    continue;
                }
                cost = level * n;
            }
            if mandated {
                if cost > ordered[mi] {
                    continue;
                }
                ordered[mi] -= cost;
                budget[mi] = budget[mi].min(ordered[mi]);
            } else {
                if cost > budget[mi] {
                    continue;
                }
                budget[mi] -= cost;
            }
            if crosses {
                open[mi] -= n;
                crossed[mi] += n;
            }
            if by_level.is_some() {
                started.push(Switching {
                    region: ri as u32,
                    kind: p.kind,
                    from: p.method,
                    to: new,
                    levels: n,
                    done: 0,
                    left: Fixed::ONE,
                });
            } else if apart {
                moved.push(Moved {
                    region: ri as u32,
                    kind: p.kind,
                    from: p.method,
                    to: new,
                    levels: n,
                });
            } else {
                methods[ri][i] = new;
            }
            let bd = &cat.buildings[p.kind as usize];
            for &(g, share, work) in &bd.construction {
                if !work {
                    let money =
                        (switch_capital(cat, p.kind as usize, new, tfp) * n).mul_ratio(share, 1000);
                    orders[mi].push((g, money / m.price[g as usize]));
                }
            }
        }
    }
    Switched {
        methods,
        orders,
        started,
        moved,
        crossed,
        asked: Vec::new(),
        by_treasury: Vec::new(),
    }
}

/// What the switches of `r` that wait for power (`wanted`, against the `methods` it runs next)
/// ask of the lines and plants, whatever the state has to spare. One waiting for transport too, or
/// that would not pay its machines, asks nothing. `li`: the electricity's place among the local
/// goods.
fn waiting_for_power(
    cat: &Catalogue,
    r: &super::Region,
    m: &super::Market,
    li: usize,
    wanted: &[Option<(u8, Fixed)>],
    methods: &[u8],
) -> Asked {
    let mut out = Asked::default();
    for ((p, want), now) in r.plants.iter().zip(wanted).zip(methods) {
        let Some((mi, gain)) = want.filter(|w| w.0 != *now && w.1 != MANDATED) else {
            continue;
        };
        let extra = more_use(cat, r, m, p, mi, cat.local[li]);
        let tfp = plant_tfp(r, m, &cat.buildings[p.kind as usize]);
        let machines = switch_cost(cat, p.kind as usize, mi, tfp);
        let net = (gain * 52 - machines * super::monthly::hurdle(m)) * p.levels;
        if extra.is_positive() && net.is_positive() {
            out.lack += extra;
            out.worth += net;
        }
    }
    out
}

/// What switching a level to `method` costs: the equipment share of its capital
/// (`monthly::level_capital`).
fn switch_cost(cat: &Catalogue, kind: usize, method: u8, tfp: Fixed) -> Fixed {
    switch_capital(cat, kind, method, tfp).mul_ratio(equipment_share(cat, kind), 1000)
}

/// The part of a level's construction basket that is not building work, per mille.
fn equipment_share(cat: &Catalogue, kind: usize) -> i64 {
    cat.buildings[kind]
        .construction
        .iter()
        .filter(|(_, _, work)| !work)
        .map(|(_, share, _)| *share)
        .sum()
}

/// The capital whose equipment share a switch to `method` buys: a level's, and the wires the
/// method needs (`monthly::wires`), all of them equipment.
fn switch_capital(cat: &Catalogue, kind: usize, method: u8, tfp: Fixed) -> Fixed {
    let level = super::monthly::method_capital(cat, kind, method as usize, tfp);
    let wires = super::monthly::wires(cat, kind, method, tfp);
    if wires <= Fixed::ZERO {
        return level;
    }
    level + wires.mul_ratio(1000, equipment_share(cat, kind).max(1))
}

/// What plant `p` would use of good `g` with `method` on top of what it uses now.
fn more_use(
    cat: &Catalogue,
    r: &super::Region,
    m: &super::Market,
    p: &super::Plant,
    method: u8,
    g: u16,
) -> Fixed {
    let scale = super::week::plant_run(cat, r, m, p).2;
    let use_of = |method: u8| -> Fixed {
        cat.buildings[p.kind as usize].methods[method as usize]
            .inputs
            .iter()
            .filter(|(gi, _)| *gi == g)
            .map(|(_, q)| *q)
            .sum::<Fixed>()
            * scale
    };
    use_of(method) - use_of(p.method)
}

/// What the state makes of local good `li` at full use, less what it used last week.
pub(super) fn own_spare(cat: &Catalogue, r: &super::Region, m: &super::Market, li: usize) -> Fixed {
    let g = cat.local[li];
    let made: Fixed = r
        .plants
        .iter()
        .map(|p| {
            let q: Fixed = cat.buildings[p.kind as usize].methods[p.method as usize]
                .outputs
                .iter()
                .filter(|(gi, _)| *gi == g)
                .map(|(_, q)| *q)
                .sum();
            if q == Fixed::ZERO {
                return q;
            }
            q * super::week::plant_capacity(cat, r, m, p)
        })
        .sum();
    let used = r.local.get(li).map_or(Fixed::ZERO, |l| l.demand);
    made - used
}

/// The methods the plants of `r` run next year, from the switches they want (`candidates`, new
/// method and gain). A switch that needs more of the state's own transport or power than the
/// state has to spare waits, the most profitable first: a mill is electrified when there is a
/// line to plug it into. Also the levels that wait, by the local good that falls short, and what
/// is left to spare of each. `by_line`
/// (`econ::power_lines`): the electricity's place among the local goods, what the lines could
/// bring and what they took last week.
fn power_at_hand(
    cat: &Catalogue,
    r: &super::Region,
    m: &super::Market,
    national: &[bool],
    by_line: Option<(usize, Fixed, Fixed)>,
    candidates: Vec<Option<(u8, Fixed)>>,
    // The levels that would switch of each plant, when not all of them.
    part: impl Fn(usize) -> Option<(u8, i64)>,
) -> (Vec<u8>, Vec<i64>, Vec<Fixed>) {
    let mut methods: Vec<u8> = r.plants.iter().map(|p| p.method).collect();
    let nl = cat.local.len();
    let mut held = vec![0; nl];
    let mut spare = vec![Fixed::ZERO; nl];
    for (li, spare) in spare.iter_mut().enumerate() {
        if national.get(li).copied().unwrap_or(false) {
            *spare = Fixed::MAX;
            continue;
        }
        *spare = own_spare(cat, r, m, li).max(Fixed::ZERO);
        if let Some((_, arrives, sent)) = by_line.filter(|b| b.0 == li) {
            *spare = (*spare - sent).max(Fixed::ZERO) + arrives;
        }
    }
    let mut wanted: Vec<(Fixed, usize, u8)> = candidates
        .iter()
        .enumerate()
        .filter_map(|(i, c)| c.map(|(mi, gain)| (gain, i, mi)))
        .collect();
    wanted.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, i, mi) in wanted {
        let p = &moving(&r.plants[i], part(i));
        let extra: Vec<Fixed> = cat
            .local
            .iter()
            .map(|&g| more_use(cat, r, m, p, mi, g))
            .collect();
        if extra.iter().zip(&spare).all(|(e, s)| *e <= *s) {
            for (s, e) in spare.iter_mut().zip(&extra) {
                if *s != Fixed::MAX {
                    *s -= *e;
                }
            }
            methods[i] = mi;
        } else {
            for (h, (e, s)) in held.iter_mut().zip(extra.iter().zip(&spare)) {
                if e > s {
                    *h += p.levels;
                }
            }
        }
    }
    (methods, held, spare)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::econ::catalogue::{Building, Good, Method};
    use crate::econ::state::{LocalGood, empty_pops};
    use crate::econ::{Market, Plant, Region};

    fn good(key: &str, local: bool) -> Good {
        Good {
            key: key.into(),
            category: "energy".into(),
            base_price: Fixed::ONE,
            available_from: 1925,
            tradable: !local,
            local,
            split: false,
            national_with: None,
            stock: None,
        }
    }

    fn method(inputs: Vec<(u16, i64)>, outputs: Vec<(u16, i64)>) -> Method {
        let q = |v: Vec<(u16, i64)>| {
            v.into_iter()
                .map(|(g, n)| (g, Fixed::from_int(n)))
                .collect()
        };
        Method {
            available_from: 1925,
            inputs: q(inputs),
            outputs: q(outputs),
            ..Method::default()
        }
    }

    fn building(key: &str, methods: Vec<Method>) -> Building {
        Building {
            key: key.into(),
            group: "light_industry".into(),
            methods,
            ..Building::default()
        }
    }

    fn plant(kind: u16) -> Plant {
        Plant {
            kind,
            levels: 1,
            method: 0,
            staffing: Fixed::ONE,
            input_ratio: Fixed::ONE,
            utilization: Fixed::ONE,
            profit: Fixed::ZERO,
            losing_weeks: 0,
            wear: Fixed::ZERO,
        }
    }

    /// Goods: electricity (local), coal, cloth. A power plant makes 100 a week; two mills burn
    /// coal and could switch to an electric method that takes 50.
    fn world(used_last_week: i64) -> (Catalogue, Region) {
        let mill = || {
            vec![
                method(vec![(1, 10)], vec![(2, 10)]),
                method(vec![(0, 50)], vec![(2, 20)]),
            ]
        };
        let cat = Catalogue {
            goods: vec![
                good("electricity", true),
                good("coal", false),
                good("cloth", false),
            ],
            buildings: vec![
                building("power_plant", vec![method(vec![(1, 50)], vec![(0, 100)])]),
                building("mill_a", mill()),
                building("mill_b", mill()),
            ],
            local: vec![0],
            ..Catalogue::default()
        };
        let region = Region {
            market: 0,
            colony: false,
            pops: empty_pops(),
            plants: vec![plant(0), plant(1), plant(2)],
            literacy: Fixed::ZERO,
            deposits: Vec::new(),
            land: Vec::new(),
            frontier: Vec::new(),
            wild_km2: [0; 2],
            cleared_km2: [0; 2],
            pioneer_km2: Fixed::ZERO,
            subsistence: Fixed::ZERO,
            tfp: Fixed::ONE,
            tfp_start: Fixed::ONE,
            farm_tfp: Fixed::ZERO,
            farm_land: Fixed::ZERO,
            trade_tfp: [Fixed::ZERO; 2],
            state: 0,
            neighbours: Vec::new(),
            local: vec![LocalGood {
                price: Fixed::ONE,
                buy: Fixed::ONE,
                sell: Fixed::ONE,
                demand: Fixed::from_int(used_last_week),
            }],
        };
        (cat, region)
    }

    #[test]
    fn plants_electrify_only_as_far_as_the_state_has_power_to_spare() {
        // 70 to spare: room for one mill, the one that gains more.
        let (cat, r) = world(30);
        let wants = vec![
            None,
            Some((1, Fixed::from_int(5))),
            Some((1, Fixed::from_int(9))),
        ];
        let (methods, held, _) = power_at_hand(
            &cat,
            &r,
            &Market::empty(3),
            &[false],
            None,
            wants.clone(),
            |_| None,
        );
        assert_eq!((methods, held), (vec![0, 0, 1], vec![1]));
        // With the grid across the country, the state's own plants do not limit anyone.
        let (methods, held, _) = power_at_hand(
            &cat,
            &r,
            &Market::empty(3),
            &[true],
            None,
            wants.clone(),
            |_| None,
        );
        assert_eq!((methods, held), (vec![0, 1, 1], vec![0]));
        // Nothing to spare: both wait.
        let (cat, r) = world(100);
        let (methods, held, _) =
            power_at_hand(&cat, &r, &Market::empty(3), &[false], None, wants, |_| None);
        assert_eq!((methods, held), (vec![0, 0, 0], vec![2]));
    }
}
