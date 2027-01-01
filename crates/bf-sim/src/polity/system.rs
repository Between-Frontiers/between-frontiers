//! The politics system: enacts the laws asked for, measures the clout of the interest groups,
//! moves the movements and lets the countries without a player change their laws under
//! pressure. Rules and constants in `docs/politics.pt-BR.md` ("Dinâmica").

use std::sync::Arc;

use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Date, Fixed};

use super::measure::{self, Facts};
use super::{
    Enactor, LawChangeRecord, MILLE, MovementState, POLITY, PoliticsState, Pressure, TaxContext,
    stances,
};
use crate::econ::catalogue::Catalogue;
use crate::econ::prof::P;
use crate::econ::state::LawEffects;
use crate::econ::week::ECON;
use crate::econ::{milli, public};
use crate::game::GameWorld;
use crate::politics::{Among, GoalRef, LawChange, Measure, Politics, Scope, effect_index, margin};

/// A movement must have mobilized this share of the population it is measured against (per
/// mille: support × recruits ÷ people) before a government yields to it.
pub const MIN_MOBILIZED: i32 = 40;
/// Weight of the mobilized share against the clout of the interest groups: a movement that has
/// mobilized 10 % weighs as much as groups with 40 % of the clout.
pub const PUSH_WEIGHT: i32 = 4;
/// Net backing (per mille of clout, after the push) a change needs at full legitimacy; the bar
/// falls in proportion as legitimacy does.
pub const THRESHOLD: i32 = 300;
/// Net backing (per mille of clout) at which the interest groups change a law with no
/// movement asking for it.
pub const GROUPS_THRESHOLD: i32 = 700;
/// A stance of this many weight × per mille counts in full for or against a law.
pub const STANCE_UNIT: i64 = 500;
/// Legitimacy lost per mille of the population mobilized by movements still unanswered.
pub const LEGITIMACY_LOSS: i32 = 3;
/// Years after a change of government during which the groups that count rewrite laws with no
/// movement asking.
pub const REGIME_YEARS: i32 = 5;
/// Years a law group rests after a change before the country changes it again by itself.
pub const COOLDOWN_YEARS: i32 = 5;

/// Unemployment among those it draws, per mille, at which a sale of the state's levels feeds
/// `nationalization` in full: the one its own cause asks for (`data/politics/movements.ron`).
const SALE_JOBLESS: i32 = 150;

/// Effect indices the economy reads, resolved at load.
struct Wired {
    within: usize,
    between: usize,
    caps: [usize; 3],
    collection: usize,
    health: usize,
    education: usize,
    research_share: usize,
    research_priority: usize,
    enrolment: usize,
    rent: usize,
    ownership: usize,
    profit_to_treasury: usize,
    investment: usize,
    tariff: usize,
    frontier: usize,
    foreign_investment: usize,
    tribute: usize,
    discrimination: usize,
    church: usize,
    franchise: usize,
    repression: usize,
    censorship: usize,
    state_media: usize,
}

impl Wired {
    fn new() -> Self {
        let e = |k: &str| effect_index(k).unwrap_or_else(|| panic!("effect {k}"));
        Self {
            within: e("migration_within_state"),
            between: e("migration_between_states"),
            caps: [e("tax_cap_lower"), e("tax_cap_middle"), e("tax_cap_upper")],
            collection: e("tax_collection"),
            health: e("health_state_share"),
            education: e("education_state_share"),
            research_share: e("research_state_share"),
            research_priority: e("research_priority"),
            enrolment: e("school_enrolment_target"),
            rent: e("landowner_rent"),
            ownership: e("state_ownership"),
            profit_to_treasury: e("state_profit_to_treasury"),
            investment: e("state_investment_share"),
            tariff: e("tariff"),
            frontier: e("frontier_access"),
            foreign_investment: e("foreign_investment"),
            tribute: e("colonial_tribute"),
            discrimination: e("discrimination"),
            church: e("church_privilege"),
            franchise: e("franchise"),
            repression: e("repression"),
            censorship: e("censorship"),
            state_media: e("state_media"),
        }
    }
}

pub struct PoliticsSystem {
    pub politics: Arc<Politics>,
    cat: Arc<Catalogue>,
    /// Per mille of each profession in each interest group.
    shares: Vec<[u16; P]>,
    /// Per mille of each profession each movement kind can recruit.
    recruits: Vec<[u16; P]>,
    /// School and hospital building kinds.
    kinds: (Option<usize>, Option<usize>),
    /// Goods of the import-share indicator (consumer and industrial goods that trade).
    manufactures: Vec<usize>,
    /// The `schooling` and `hospital_care` goods.
    public_goods: [Option<u16>; 3],
    wired: Wired,
    /// The law group of the forms of government.
    government: Option<usize>,
    /// The mass media's effects (`Switches::media_effects`, slice 2); `None` off.
    media: Option<Arc<crate::media::MediaRules>>,
    /// The movement for a change of regime, where the pressure the state's media hide goes.
    regime_change: Option<usize>,
    /// The movements a state's sale of its own levels feeds and calms (`econ::state_sales`).
    nationalization: Option<usize>,
    market_reform: Option<usize>,
    /// FN18, the lost territory (`Switches::lost_territory`); `None` off.
    lost: Option<Arc<crate::relations::LostSetup>>,
    /// The peasant on a plot of his own is not unemployed (`Switches::own_plot_is_work`).
    own_plot: bool,
    /// The movements read who lost a living (`Switches::lost_living`).
    lost_living: bool,
    /// The movements read the advantage of the other regime (`Switches::regime_contrast`).
    regime_contrast: bool,
    /// The state gives part of its firms' profit back to works (`Switches::plan_reinvests`).
    plan_reinvests: bool,
    /// The legitimacy counts only the movements of the metropole's own people
    /// (`Switches::legitimacy_at_home`).
    at_home: bool,
    /// H7b, the characters' effects (`Switches::characters`); `None` off.
    characters: Option<Arc<crate::characters::CharactersSetup>>,
    /// What the answer to a strike costs in legitimacy (`Switches::peace_strikes`); `None` off.
    strikes: Option<Arc<crate::strikes::StrikeSetup>>,
    /// The governments' programmes (`Switches::government_programmes`); `None` off.
    programmes: Option<Arc<crate::programmes::ProgrammesSetup>>,
    /// Who governs (`Switches::who_governs`); `None` off.
    governing: Option<Arc<crate::governing::GoverningSetup>>,
    /// The laws that take time (`Switches::law_takes_time`); `None` off.
    bills: Option<Arc<crate::bills::BillsSetup>>,
    /// Ruling by decree (`Switches::rule_by_decree`); `None` off.
    decrees: Option<Arc<crate::decrees::DecreesSetup>>,
    /// The laws that take hold little by little (`Switches::laws_take_hold`); `None` off.
    rollout: Option<Arc<crate::rollout::RolloutSetup>>,
    /// The civil war in any country (`Switches::civil_war_any`); `None` off.
    civil: Option<Arc<crate::war::civil::CivilSetup>>,
}

/// What goes back to works of the state firms' profit where the state makes all the investment
/// (`state_investment_share` whole), of what the law sends to the treasury; less in proportion.
/// Chosen by the Soviet investment rate of 1937 and 1940, not by growth
/// (docs/regime-contrast.pt-BR.md, "O plano reinveste").
pub const PLAN_RETURN: Fixed = milli(500);

impl PoliticsSystem {
    pub fn new(politics: Arc<Politics>, cat: Arc<Catalogue>) -> Self {
        let row = |list: &[(u8, u16)], all: bool| {
            let mut r = [if all { MILLE } else { 0 }; P];
            for &(pi, s) in list {
                r[usize::from(pi)] = s;
            }
            r
        };
        let shares = politics
            .interest_groups
            .iter()
            // Groups of one community recruit nobody until communities live in the pops.
            .map(|g| {
                row(
                    if g.community.is_none() {
                        &g.professions
                    } else {
                        &[]
                    },
                    false,
                )
            })
            .collect();
        let recruits = politics
            .movements
            .iter()
            .map(|m| row(&m.professions, m.professions.is_empty()))
            .collect();
        let manufactures = cat
            .goods
            .iter()
            .enumerate()
            .filter(|(_, g)| g.tradable && matches!(g.category.as_str(), "consumer" | "industrial"))
            .map(|(i, _)| i)
            .collect();
        let good = |k: &str| cat.good(k);
        Self {
            kinds: (cat.building("school"), cat.building("hospital")),
            public_goods: [good("schooling"), good("hospital_care"), good("research")],
            manufactures,
            shares,
            recruits,
            wired: Wired::new(),
            government: politics.group(crate::politics::GOVERNMENT_GROUP),
            media: None,
            lost: None,
            own_plot: false,
            lost_living: false,
            regime_contrast: false,
            plan_reinvests: false,
            at_home: false,
            characters: None,
            strikes: None,
            programmes: None,
            governing: None,
            bills: None,
            decrees: None,
            rollout: None,
            civil: None,
            regime_change: politics
                .movements
                .iter()
                .position(|m| m.key == "regime_change"),
            nationalization: (politics.movements.iter()).position(|m| m.key == "nationalization"),
            market_reform: (politics.movements.iter()).position(|m| m.key == "market_reform"),
            politics,
            cat,
        }
    }

    /// The same system with the movements reading who lost a living (`Switches::lost_living`).
    pub fn with_lost_living(mut self, on: bool) -> Self {
        self.lost_living = on;
        self
    }

    /// The same system with the legitimacy of the metropole's own people
    /// (`Switches::legitimacy_at_home`).
    pub fn with_legitimacy_at_home(mut self, on: bool) -> Self {
        self.at_home = on;
        self
    }

    /// The same system with the peasant on his own plot at work (`Switches::own_plot_is_work`).
    pub fn with_own_plot(mut self, on: bool) -> Self {
        self.own_plot = on;
        self
    }

    /// The same system with the advantage of the other regime measured
    /// (`Switches::regime_contrast`).
    pub fn with_regime_contrast(mut self, on: bool) -> Self {
        self.regime_contrast = on;
        self
    }

    /// The same system with the state giving part of its firms' profit back to works
    /// (`Switches::plan_reinvests`).
    pub fn with_plan_reinvests(mut self, on: bool) -> Self {
        self.plan_reinvests = on;
        self
    }

    /// The same system with the lost territory measured (`Switches::lost_territory`).
    pub fn with_lost_territory(mut self, lost: Option<Arc<crate::relations::LostSetup>>) -> Self {
        self.lost = lost;
        self
    }

    /// The same system with the characters' effects (H7b, `Switches::characters`).
    pub fn with_characters(
        mut self,
        characters: Option<Arc<crate::characters::CharactersSetup>>,
    ) -> Self {
        self.characters = characters;
        self
    }

    /// The same system with the strikes in peace (`Switches::peace_strikes`).
    pub fn with_strikes(mut self, strikes: Option<Arc<crate::strikes::StrikeSetup>>) -> Self {
        self.strikes = strikes;
        self
    }

    /// The same system with the governments' programmes (`Switches::government_programmes`).
    pub fn with_programmes(
        mut self,
        programmes: Option<Arc<crate::programmes::ProgrammesSetup>>,
    ) -> Self {
        self.programmes = programmes;
        self
    }

    /// The same system with who governs (`Switches::who_governs`).
    pub fn with_governing(
        mut self,
        governing: Option<Arc<crate::governing::GoverningSetup>>,
    ) -> Self {
        self.governing = governing;
        self
    }

    /// The same system with the laws that take time (`Switches::law_takes_time`).
    pub fn with_bills(mut self, bills: Option<Arc<crate::bills::BillsSetup>>) -> Self {
        self.bills = bills;
        self
    }

    /// The same system with ruling by decree (`Switches::rule_by_decree`).
    pub fn with_decrees(mut self, decrees: Option<Arc<crate::decrees::DecreesSetup>>) -> Self {
        self.decrees = decrees;
        self
    }

    /// The same system with the laws that take hold little by little (`Switches::laws_take_hold`).
    pub fn with_rollout(mut self, rollout: Option<Arc<crate::rollout::RolloutSetup>>) -> Self {
        self.rollout = rollout;
        self
    }

    /// The same system with the civil war in any country (`Switches::civil_war_any`).
    pub fn with_civil(mut self, civil: Option<Arc<crate::war::civil::CivilSetup>>) -> Self {
        self.civil = civil.filter(|c| c.any.is_some());
        self
    }

    /// Whether movement `k` may rise in arms: its law is one a government may refuse.
    fn may_rise(&self, k: usize) -> bool {
        (self.civil.as_deref()).is_some_and(|s| {
            k == s.movement || s.any.as_ref().is_some_and(|a| k == a.land.movement)
        })
    }

    /// The same system with the mass media's effects (`Switches::media_effects`).
    pub fn with_media(mut self, media: Option<Arc<crate::media::MediaRules>>) -> Self {
        self.media = media;
        self
    }

    /// Clout of each interest group, per mille. Of the political weight, the franchise share
    /// (per mille of adults with a vote) goes by headcount and the rest by income: with no
    /// vote only money speaks; with universal suffrage, heads and money weigh half and half.
    fn clout(&self, f: &Facts, franchise: i32) -> Vec<u16> {
        let franchise = i128::from(franchise.clamp(0, 1000));
        let ts: i128 = f.size.iter().map(|&s| i128::from(s)).sum();
        let ti: i128 = f.income.iter().sum();
        self.shares
            .iter()
            .map(|row| {
                let part = |v: &dyn Fn(usize) -> i128, total: i128| -> i128 {
                    if total <= 0 {
                        return 0;
                    }
                    (0..P).map(|p| i128::from(row[p]) * v(p)).sum::<i128>() / total
                };
                let heads = part(&|p| i128::from(f.size[p]), ts);
                let money = part(&|p| f.income[p], ti);
                ((franchise * heads + (2000 - franchise) * money) / 2000).clamp(0, 1000) as u16
            })
            .collect()
    }

    /// The economy's reading of the laws in force in country `c`, metropole and colonies.
    fn law_effects(
        &self,
        rollouts: &crate::rollout::RolloutState,
        c: usize,
        laws: &[Option<u16>],
    ) -> [LawEffects; 2] {
        let w = &self.wired;
        [Scope::Metropole, Scope::Colonies].map(|scope| {
            let d = self.politics.declared(laws, scope);
            let mut e = LawEffects::default();
            // A subject on its way is read at the mean of its laws.
            let mean = |i: usize| {
                let r = self.rollout.as_deref()?;
                r.effect(&self.politics, rollouts, c, laws, scope, i)
            };
            let fx = |i: usize| mean(i).or_else(|| d[i].map(|v| milli(i64::from(v))));
            let share = |i: usize| fx(i).map(|v| v.clamp(Fixed::ZERO, Fixed::ONE));
            e.migration_reach = [
                fx(w.within).unwrap_or(Fixed::ONE),
                fx(w.between).unwrap_or(Fixed::ONE),
            ];
            for (c, &i) in w.caps.iter().enumerate() {
                if let Some(v) = fx(i) {
                    e.tax_caps[c] = v.min(public::MAX_TAX);
                }
            }
            if let Some(v) = fx(w.collection) {
                e.tax_collection = v.min(Fixed::ONE);
            }
            for (good, i) in self
                .public_goods
                .iter()
                .zip([w.education, w.health, w.research_share])
            {
                if let (Some(g), Some(v)) = (good, share(i)) {
                    e.public_share.push((*g, v));
                }
            }
            if let Some(v) = share(w.enrolment) {
                e.enrolment_target = v;
            }
            if let Some(v) = fx(w.rent) {
                e.landowner_rent = v;
            }
            if let Some(v) = share(w.ownership) {
                e.state_ownership = v;
            }
            if let Some(v) = share(w.profit_to_treasury) {
                e.state_profit_to_treasury = v;
            }
            // What the state invests of its firms' profit stays in the fund that pays the works
            // (`econ::week`); the treasury gets the rest.
            if let Some(v) = share(w.investment).filter(|_| self.plan_reinvests) {
                e.state_profit_to_treasury *= Fixed::ONE - v * PLAN_RETURN;
            }
            if let Some(v) = share(w.tariff) {
                e.tariff = v;
            }
            if let Some(v) = share(w.frontier) {
                e.frontier_access = v;
            }
            if let Some(v) = fx(w.foreign_investment) {
                e.foreign_investment = v.max(Fixed::ZERO);
            }
            if let Some(v) = fx(w.research_priority) {
                e.research_priority = v.max(Fixed::ZERO);
            }
            if let Some(v) = share(w.church) {
                e.church_privilege = v;
            }
            if scope == Scope::Colonies {
                e.colonial_tribute = share(w.tribute).unwrap_or(Fixed::ZERO);
                e.discrimination = share(w.discrimination).unwrap_or(Fixed::ZERO);
            }
            e
        })
    }

    /// One year of movements in country `c`, and the laws its government yields. `idle` is the
    /// unemployment the programmes read (zero with their switch off).
    #[allow(clippy::too_many_arguments)]
    fn year(
        &self,
        date: Date,
        world: &GameWorld,
        c: usize,
        facts: &[Facts; 2],
        decide: bool,
        idle: Fixed,
        out: &mut Changes,
    ) {
        let p = &*self.politics;
        let s = &world.politics;
        let laws = &s.laws[c];
        let effects = [
            p.effects(laws, Scope::Metropole),
            p.effects(laws, Scope::Colonies),
        ];
        let mut movements = s.movements[c].clone();
        // The mass media (slice 2, MD2 and MD3): a movement grows faster where free media reach,
        // slower where the state's do; what the state's media hold back feeds the movement for a
        // change of regime, which comes out at the collapse.
        let media = self.media.as_deref().map(|rules| {
            let ch = crate::media::channels(
                rules,
                &world.media,
                c,
                effects[0][self.wired.state_media],
                effects[0][self.wired.censorship],
            );
            (
                1000 + rules.effects.free_growth * ch.free / 1000,
                rules.effects.official_damp * ch.official / 1000,
            )
        });
        let mut hidden = 0i32;
        // The part of its own capital the state sold last year, per mille.
        let sold = world.state_sales.sold_in(c, date.year - 1);
        // (movement, law, mobilized per mille) of the movements whose goal is not in force.
        let mut unanswered: Vec<(usize, u16, i32)> = Vec::new();
        let mut mobilized_total = 0i32;
        for (k, kind) in p.movements.iter().enumerate() {
            let scope = match kind.among {
                Among::Everyone => 0,
                Among::Colonies => 1,
                // Communities are not in the pops yet.
                Among::Targeted => {
                    movements[k] = MovementState::default();
                    continue;
                }
            };
            let f = &facts[scope];
            let people = f.population();
            let row = &self.recruits[k];
            let recruits = self.recruits(f, k);
            let satisfied = match kind.goal {
                GoalRef::Law(l) => laws.contains(&Some(l)),
                // Independence and revision need borders, diplomacy and war (phases 4 and 5):
                // measured, never won.
                GoalRef::Independence | GoalRef::Revision => false,
                // Peace: the movement against the war is moved by the war every week
                // (`war::antiwar`); here it is mirrored, and counts while the country fights.
                GoalRef::Peace => {
                    let a = world.war.antiwar.of(c as u16);
                    let st = &mut movements[k];
                    st.support = a.map_or(0, |a| a.per_mille());
                    st.pressure = a.map_or(0, |a| a.pressure);
                    st.weakest = 0;
                    let mob = a.map_or(0, |a| i32::from(a.mobilized));
                    mobilized_total += mob;
                    continue;
                }
            };
            let mut weakest = 0u8;
            let mut pressure = i32::MAX;
            for (i, &(m, b)) in kind.cause.iter().enumerate() {
                let value = match m {
                    Measure::Indicator(x) if usize::from(x) == measure::LEGITIMACY => {
                        Some(i32::from(s.legitimacy(c)))
                    }
                    Measure::Indicator(x) => f.indicator(usize::from(x), row),
                    Measure::Effect(e) => Some(effects[scope][usize::from(e)]),
                };
                let mg = value.map_or(0, |v| margin(b, v, kind.range(i)));
                if mg < pressure {
                    pressure = mg;
                    weakest = i as u8;
                }
            }
            // `law_needs_tech`: nobody can give the next law on the way yet, so the cause does not
            // hold.
            let closed = match kind.goal {
                GoalRef::Law(l) if !satisfied => self
                    .step_toward(laws, l)
                    .is_some_and(|n| !p.law_open(&world.research, c, usize::from(n))),
                _ => false,
            };
            if people == 0 || recruits == 0 || satisfied || closed {
                pressure = 0;
            }
            let st = &mut movements[k];
            // H3: the historical pressure's factor (zero with the switch off).
            let history = world.history_pressure.factor(c, k);
            let pressure = Pressure::new(weakest, pressure, st, history).total();
            let mut support = i32::from(st.support);
            if pressure > 0 {
                let mut growth = i32::from(kind.growth);
                if let (Some(d), GoalRef::Law(l)) = (self.decrees.as_deref(), kind.goal) {
                    let state = out.decrees.as_ref().unwrap_or(&world.decrees);
                    growth = growth * d.growth(p, state, c, l) / 1000;
                }
                if let Some(a) = self.civil.as_deref().and_then(|s| s.any.as_ref())
                    && world.civil.refuses(c, k)
                {
                    growth = growth * a.rules.refusal_growth as i32 / 1000;
                }
                if let Some((faster, damp)) = media {
                    let held = growth * damp / 1000;
                    if Some(k) != self.regime_change {
                        hidden += held * pressure / 1000;
                    }
                    growth = (growth * faster / 1000 - held).max(0);
                }
                support += (growth * pressure / 1000).max(1);
            } else if support > 0 {
                // Halves every `persistence` years (ln 2 ≈ 0.693).
                support -= (support * 693 / (1000 * i32::from(kind.persistence))).max(1);
            }
            if sold > 0 && people > 0 && !satisfied {
                if Some(k) == self.nationalization {
                    let idle = f.indicator(measure::UNEMPLOYMENT, row).unwrap_or(0);
                    let felt = idle.clamp(0, SALE_JOBLESS) * 1000 / SALE_JOBLESS;
                    support += i32::from(kind.growth) * sold / 1000 * felt / 1000;
                } else if Some(k) == self.market_reform {
                    support -= support * sold / 1000;
                }
            }
            st.support = support.clamp(0, 1000) as u16;
            st.pressure = pressure as u16;
            st.weakest = weakest;
            if people > 0 && !satisfied && !closed {
                let mob = (i64::from(st.support) * recruits / people).clamp(0, 1000) as i32;
                if !(self.at_home && kind.among == Among::Colonies) {
                    mobilized_total += mob;
                }
                if let GoalRef::Law(l) = kind.goal {
                    unanswered.push((k, l, mob));
                }
            }
        }
        if let Some(st) = self
            .regime_change
            .filter(|_| hidden > 0)
            .and_then(|rc| movements.get_mut(rc))
        {
            st.support = (i32::from(st.support) + hidden).clamp(0, 1000) as u16;
        }
        // H7b: a seated head of government adds to the consent.
        let head = if self.characters.is_some() && world.characters.head(c).is_some() {
            crate::characters::HEAD_LEGITIMACY
        } else {
            0
        };
        let monuments = crate::monuments::legitimacy(world, c, date);
        // What the answer to the last strike still costs (`Switches::peace_strikes`).
        let strike = self
            .strikes
            .as_ref()
            .map_or(0, |s| world.strikes.dent(c, &s.rules.answers));
        let decrees = (self.decrees.as_deref()).map_or(0, |d| {
            d.dent(out.decrees.as_ref().unwrap_or(&world.decrees), c)
        });
        let house = (self.bills.as_deref().and_then(|b| b.house.as_ref())).map_or(0, |h| {
            (out.house.as_ref().unwrap_or(&world.house)).dent(h, c, date)
        });
        let sales = crate::econ::state_sales::reaction(p, world, c, date.year - 1);
        let legitimacy = (1000 - mobilized_total * LEGITIMACY_LOSS + head + monuments + sales
            - strike
            - decrees
            - house)
            .clamp(0, 1000);
        out.movements.push((c, movements, legitimacy as u16));
        if !decide {
            // The player who leaves the street without its law refuses it.
            for &(k, _, mob) in &unanswered {
                if mob >= MIN_MOBILIZED && self.may_rise(k) {
                    out.refused.push((c as u16, k as u16));
                }
            }
            return;
        }

        // The government yields to the strongest push in each law group, if the interest
        // groups that count do not block it; and the groups that count change a law by
        // themselves when they back it by a wide margin.
        let repression = effects[0][self.wired.repression].clamp(0, 1000);
        let threshold = THRESHOLD * legitimacy / 1000;
        // Who governs: the groups outside the government weigh less in what it does.
        let clout: Vec<u16> = match self.governing.as_deref() {
            Some(g) => {
                let governing = out.governing.as_ref().unwrap_or(&world.governing);
                g.weigh(p, s, governing, c, &s.clout[c])
            }
            None => s.clout[c].clone(),
        };
        let clout = &clout;
        // H7b: a group leader moves its group's backing of the laws it pushes.
        let led = |l: usize| -> i32 {
            let (Some(ch), Some(leaders)) = (self.characters.as_deref(), s.leaders.get(c)) else {
                return 0;
            };
            leaders
                .iter()
                .enumerate()
                .filter_map(|(ig, x)| x.map(|id| (ig, id)))
                .map(|(ig, id)| {
                    i64::from(clout.get(ig).copied().unwrap_or(0)) * ch.group_push(id, l as u16)
                        / 1000
                })
                .sum::<i64>() as i32
        };
        let backing = |l: usize| -> i32 { backing_with(p, s, c, l, clout) + led(l) };
        let mut push = vec![0i32; p.laws.len()];
        let mut pusher = vec![None; p.laws.len()];
        for &(k, goal, mob) in &unanswered {
            let Some(l) = self.step_toward(laws, goal) else {
                continue;
            };
            // Mobilization before repression; repression is applied per law below.
            let v = mob;
            if v > push[usize::from(l)] {
                push[usize::from(l)] = v;
                pusher[usize::from(l)] = Some(k as u16);
            }
        }
        let new_regime = self.government.is_some_and(|gg| {
            s.changes.iter().rev().any(|r| {
                usize::from(r.country) == c
                    && usize::from(p.laws[usize::from(r.to)].group) == gg
                    && date.year - r.date.year <= REGIME_YEARS
            })
        });
        // The government's own programme decides first, and its law group waits for nobody.
        let asked: Vec<usize> = (self.programmes.as_deref())
            .map(|x| x.next(world, p, c, date, legitimacy, idle))
            .unwrap_or_default()
            .into_iter()
            .map(|(l, i)| {
                out.enact.push((c as u16, l, Enactor::Programme(i)));
                usize::from(p.laws[usize::from(l)].group)
            })
            .collect();
        for (g, group) in p.groups.iter().enumerate() {
            if laws[g].is_none() || asked.contains(&g) || self.resting(s, c, g, date) {
                continue;
            }
            let mut best: Option<(u16, Enactor, i32)> = None;
            let at = group.laws.iter().position(|&x| laws[g] == Some(x));
            for (i, &l) in group.laws.iter().enumerate() {
                let li = usize::from(l);
                if laws[g] == Some(l) || !p.law_open(&world.research, c, li) {
                    continue;
                }
                // Without a movement, only a new regime rewrites laws, and one step along the
                // group's order at a time.
                let next = new_regime && at.is_some_and(|a| a.abs_diff(i) == 1);
                if !(push[li] > 0 && pusher[li].is_some()) && !next {
                    continue;
                }
                let b = backing(li);
                // The government refuses the law its groups lose by, when the movement that asks
                // for it may rise in arms.
                let refused = b < 0
                    && push[li] >= MIN_MOBILIZED
                    && pusher[li].is_some_and(|k| self.may_rise(usize::from(k)));
                if let Some(k) = pusher[li].filter(|_| refused) {
                    out.refused.push((c as u16, k));
                }
                // The state represses what the groups that count oppose, not what they back:
                // repression bites in proportion to the clout not backing the law.
                let bite = repression * (1000 - b.clamp(0, 1000)) / 1000;
                let pushed = push[li] * (1000 - bite) / 1000;
                let moved = pushed >= MIN_MOBILIZED && !refused;
                if !moved && !next {
                    continue;
                }
                let (score, by) = match pusher[li] {
                    Some(k) if moved => (
                        pushed * PUSH_WEIGHT + b,
                        // H7b: a movement led by an agitator.
                        match s
                            .movements
                            .get(c)
                            .and_then(|m| m.get(usize::from(k)))
                            .and_then(|m| m.leader)
                        {
                            Some(ch) => Enactor::Led(k, ch),
                            None => Enactor::Movement(k),
                        },
                    ),
                    _ => (b, Enactor::Groups),
                };
                let bar = if by == Enactor::Groups {
                    GROUPS_THRESHOLD
                } else {
                    threshold
                };
                if score >= bar && best.is_none_or(|(_, _, x)| score > x) {
                    best = Some((l, by, score));
                }
            }
            if let Some((l, by, _)) = best {
                out.enact.push((c as u16, l, by));
            }
        }
    }

    /// The people of `f` movement kind `k` draws from: the one place that says who they are.
    fn recruits(&self, f: &Facts, k: usize) -> i64 {
        (0..P)
            .map(|q| (i128::from(f.size[q]) * i128::from(self.recruits[k][q]) / 1000) as i64)
            .sum()
    }

    /// The decrees of the day: what was due is voted, and the player's new one enters in force.
    fn decrees(
        &self,
        date: Date,
        world: &GameWorld,
        (d, b, g): (
            &crate::decrees::DecreesSetup,
            &crate::bills::BillsSetup,
            &crate::governing::GoverningSetup,
        ),
        player: Option<usize>,
        out: &mut Changes,
    ) {
        let p = &*self.politics;
        let mut state = world.decrees.clone();
        let mut touched: Vec<usize> = (state.standing.iter().map(|x| x.country))
            .chain(state.scars.iter().map(|x| x.country))
            .map(usize::from)
            .collect();
        // A law voted today on the subject of a decree takes its place, and the decree ends at no
        // cost, though its own vote were due.
        state.standing.retain(|x| {
            let subject = p.laws[usize::from(x.law)].group;
            !(out.enact.iter())
                .any(|e| e.0 == x.country && p.laws[usize::from(e.1)].group == subject)
        });
        for (c, l) in d.day(b, g, p, world, date, &mut state) {
            out.enact.push((c, l, Enactor::Overturned));
        }
        for (c, l) in std::mem::take(&mut state.asked) {
            let (c, law) = (usize::from(c), usize::from(l));
            if player != Some(c) || law >= p.laws.len() {
                continue;
            }
            // The vote of the day on the same subject comes first.
            let subject = p.laws[law].group;
            let voted = |e: &(u16, u16, Enactor)| {
                usize::from(e.0) == c && p.laws[usize::from(e.1)].group == subject
            };
            if out.enact.iter().any(voted) {
                continue;
            }
            let Some(Ok(terms)) = d.read(b, g, p, world, c, law, date) else {
                continue;
            };
            let group = usize::from(p.laws[law].group);
            let Some(before) = world.politics.law_in_force(c, group) else {
                continue;
            };
            out.enact.push((c as u16, l, Enactor::Command));
            state.standing.push(crate::decrees::Decree {
                country: c as u16,
                law: l,
                before,
                since: date,
                confirmed: terms.confirmation.is_none(),
                price: terms.price,
            });
            // The bill on the same subject has nothing left to change.
            let bills = out.bills.as_ref().unwrap_or(&world.bills);
            if (bills.of(c)).is_some_and(|x| usize::from(p.laws[usize::from(x.law)].group) == group)
            {
                let mut bills = bills.clone();
                bills.withdraw(c);
                out.bills = Some(bills);
            }
            touched.push(c);
        }
        touched.sort_unstable();
        touched.dedup();
        out.dents = (touched.into_iter())
            .map(|c| (c, d.dent(&state, c) - d.dent(&world.decrees, c)))
            .filter(|x| x.1 != 0)
            .collect();
        out.decrees = Some(state);
    }

    /// Who is in the street for each law one step from those of `c`, per mille of the people: the
    /// strongest movement for it, as the government of a country without a player counts it.
    fn street(&self, world: &GameWorld, c: usize, facts: &[Facts; 2]) -> Vec<(u16, u16, u16)> {
        let p = &*self.politics;
        let s = &world.politics;
        let mut out: Vec<(u16, u16, u16)> = Vec::new();
        for (k, kind) in p.movements.iter().enumerate() {
            let f = match kind.among {
                Among::Everyone => &facts[0],
                Among::Colonies => &facts[1],
                Among::Targeted => continue,
            };
            let GoalRef::Law(goal) = kind.goal else {
                continue;
            };
            let support = s.movements.get(c).and_then(|m| m.get(k));
            let support = i64::from(support.map_or(0, |m| m.support));
            let (people, Some(l)) = (f.population(), self.step_toward(&s.laws[c], goal)) else {
                continue;
            };
            if people == 0 || support == 0 {
                continue;
            }
            let v = (support * self.recruits(f, k) / people).clamp(0, 1000) as u16;
            match out.iter_mut().find(|r| r.1 == l) {
                Some(r) => r.2 = r.2.max(v),
                None if v > 0 => out.push((c as u16, l, v)),
                None => {}
            }
        }
        out.sort_unstable();
        out
    }

    /// Reform goes by steps: the next law of the group on the way from the law in force to `goal`.
    /// `None` when the country holds no law of the group or already holds the goal.
    fn step_toward(&self, laws: &[Option<u16>], goal: u16) -> Option<u16> {
        let p = &*self.politics;
        let g = usize::from(p.laws[usize::from(goal)].group);
        let group = &p.groups[g];
        let at = group.laws.iter().position(|&x| laws[g] == Some(x))?;
        let to = group.laws.iter().position(|&x| x == goal)?;
        if at == to {
            return None;
        }
        // Forms of government have no order: a regime falls at once.
        if Some(g) == self.government {
            return Some(goal);
        }
        // Laws aimed at communities are skipped unless they are the goal itself.
        let step = |i: usize| if to > at { i + 1 } else { i - 1 };
        let mut i = step(at);
        while i != to && p.laws[usize::from(group.laws[i])].targeted {
            i = step(i);
        }
        Some(group.laws[i])
    }

    /// Whether law group `g` of country `c` changed less than [`COOLDOWN_YEARS`] ago.
    fn resting(&self, s: &PoliticsState, c: usize, g: usize, date: Date) -> bool {
        s.changes.iter().rev().any(|r| {
            usize::from(r.country) == c
                && usize::from(self.politics.laws[usize::from(r.to)].group) == g
                && date.year - r.date.year < COOLDOWN_YEARS
        })
    }
}

/// How the interest groups of `c` back enacting `law`, weighted by their clout: from −1000
/// (every group that counts against it, by a full stance unit) to 1000.
pub fn backing(p: &Politics, s: &PoliticsState, c: usize, law: usize) -> i32 {
    let clout = s.clout.get(c).map_or(&[][..], Vec::as_slice);
    backing_with(p, s, c, law, clout)
}

fn backing_with(p: &Politics, s: &PoliticsState, c: usize, law: usize, clout: &[u16]) -> i32 {
    stances(p, s, c, law)
        .iter()
        .enumerate()
        .map(|(ig, st)| {
            let unit = (st.total * 1000 / STANCE_UNIT).clamp(-1000, 1000);
            i64::from(clout.get(ig).copied().unwrap_or(0)) * unit / 1000
        })
        .sum::<i64>() as i32
}

#[derive(Default)]
pub struct Changes {
    /// (country, law, who) to enact, in order.
    enact: Vec<(u16, u16, Enactor)>,
    clout: Option<Vec<Vec<u16>>>,
    taxes: Option<Vec<TaxContext>>,
    /// (country, movements, legitimacy).
    movements: Vec<(usize, Vec<MovementState>, u16)>,
    /// Recompute the economy's reading of every country's laws.
    refresh: bool,
    /// Who governs, on the days a government is formed.
    governing: Option<crate::governing::GoverningState>,
    /// The bills, on the days they move or one is asked for.
    bills: Option<crate::bills::BillsState>,
    /// The decrees, on the days there is one, and the legitimacy (country, per mille) they take or
    /// give back that day.
    decrees: Option<crate::decrees::DecreesState>,
    dents: Vec<(usize, i32)>,
    house: Option<crate::house::HouseState>,
    /// Public works promised to a group: a step up.
    works: Vec<(usize, crate::house::Works)>,
    /// The laws on their way to hold, on the first of the month while there is any.
    rollouts: Option<crate::rollout::RolloutState>,
    /// (country, movement) whose law the government refuses this year, and the land movement by
    /// state (`war::civil_any`), in January.
    refused: Vec<(u16, u16)>,
    land: Option<Vec<(u16, u16, u16)>>,
}

impl System<GameWorld> for PoliticsSystem {
    type Changes = Changes;

    fn name(&self) -> &'static str {
        "politics"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Daily
    }

    fn access(&self) -> Access {
        let a = Access::new()
            .read(ECON)
            .write(ECON)
            .read(POLITY)
            .write(POLITY)
            // The immigrant share (`measure::immigrant_share`).
            .read(crate::demography::DEMOGRAPHY);
        // The lost territory reads who controls each region (FN18).
        let a = if self.lost.is_some() || self.bills.is_some() {
            a.read(crate::war::state::WAR)
        } else {
            a
        };
        // A bill is hurried by a crisis.
        if self.bills.is_some() {
            a.read(crate::slump::SLUMP)
        } else {
            a
        }
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Changes {
        let s = &world.politics;
        let p = &*self.politics;
        let mut out = Changes::default();
        if let Some(g) = self.governing.as_deref() {
            out.governing = g.step(p, world, ctx.date);
        }
        // The bills move on the first of the month, before one is asked for.
        let mut passed = Vec::new();
        let first = ctx.date.day == 1;
        let player =
            (world.player).and_then(|id| world.countries.iter().position(|(i, _)| i == id));
        if let (Some(b), Some(g)) = (self.bills.as_deref(), self.governing.as_deref())
            && first
            && !world.bills.is_empty()
        {
            let mut state = world.bills.clone();
            passed = b.month(g, p, world, ctx.date, &mut state);
            for &(c, l) in &passed {
                out.enact.push((c, l, Enactor::Command));
            }
            out.bills = Some(state);
        }
        if let (Some(d), Some(b), Some(g)) = (
            self.decrees.as_deref(),
            self.bills.as_deref(),
            self.governing.as_deref(),
        ) && !world.decrees.is_empty()
        {
            self.decrees(ctx.date, world, (d, b, g), player, &mut out);
        }
        if let Some(r) = self.rollout.as_deref().filter(|_| first)
            && !world.rollouts.is_empty()
        {
            let mut state = world.rollouts.clone();
            r.month(p, world, &mut state, ctx.date);
            out.rollouts = Some(state);
        }
        // Laws asked for by command, the newest request of each group.
        let group = |l: u16| p.laws.get(usize::from(l)).map(|law| usize::from(law.group));
        for (i, &(c, l)) in s.pending.iter().enumerate() {
            let Some(g) = group(l) else {
                continue;
            };
            let superseded = s.pending[i + 1..]
                .iter()
                .any(|&(c2, l2)| c2 == c && group(l2) == Some(g));
            if !superseded
                && s.law_in_force(usize::from(c), g)
                    .is_some_and(|cur| cur != l)
                && p.law_open(&world.research, usize::from(c), usize::from(l))
            {
                // Only the player's laws take time: the others in the list are the AI's.
                let who = out.governing.as_ref().unwrap_or(&world.governing);
                match self.bills.as_deref() {
                    // A decree overturned closes its subject to the bills too.
                    Some(_)
                        if player == Some(usize::from(c))
                            && (out.decrees.as_ref().unwrap_or(&world.decrees))
                                .resting(p, c.into(), g, ctx.date)
                                .is_some() => {}
                    Some(b)
                        if player == Some(usize::from(c))
                            && b.takes_time(p, s, who, usize::from(c), usize::from(l)) =>
                    {
                        let state = out.bills.get_or_insert_with(|| world.bills.clone());
                        b.propose(p, state, c, l, ctx.date);
                    }
                    _ => out.enact.push((c, l, Enactor::Command)),
                }
            }
        }
        // Who sits in the house and what it was promised, after the vote and the new bills.
        if let (Some(b), Some(g)) = (self.bills.as_deref(), self.governing.as_deref())
            && let Some(h) = &b.house
        {
            let bills = out.bills.as_ref().unwrap_or(&world.bills);
            if let Some((state, works)) = h.day(b, g, p, world, bills, &passed, ctx.date) {
                for x in &state.houses {
                    let c = usize::from(x.country);
                    let more = state.dent(h, c, ctx.date) - world.house.dent(h, c, ctx.date);
                    if more > 0 {
                        out.dents.push((c, more));
                    }
                }
                out.house = Some(state);
                out.works = works;
            }
        }
        if ctx.date.day != 1 || world.econ.regions.is_empty() {
            return out;
        }
        out.refresh = true;
        let econ = &world.econ;
        let mut facts = measure::facts(
            &self.cat,
            self.kinds,
            &self.manufactures,
            self.own_plot,
            world,
        );
        // DEP1: who lost a living. The labour market keeps the stock too, with `laid_off_wait`.
        if self.lost_living {
            measure::add_lost_living(&mut facts, world);
        }
        if self.regime_contrast {
            super::contrast::add(&mut facts, &self.cat, world);
        }
        // The lost territory, for the year's movements (FN18).
        if let Some(l) = self.lost.as_deref().filter(|_| ctx.date.month == 1) {
            let lost = crate::relations::lost_territory(&l.relations, world, l.table.as_deref());
            for (f, v) in facts.iter_mut().zip(lost) {
                f[0].lost_territory = Some(v.min(1000) as i32);
            }
        }
        // C3a: the households' fear for their deposits, with the confidence.
        for (f, c) in facts.iter_mut().zip(&world.confidence.markets) {
            f[0].bank_fear = Some((-c.household).clamp(0, 1000));
        }
        // FN8: the memory of occupation is a wound like the land lost: revisionism reads the
        // larger (empty while `war_memory` is off).
        if ctx.date.month == 1 && !world.war_memory.is_empty() {
            for (c, f) in facts.iter_mut().enumerate() {
                let m = world.war_memory.occupation(c as u16);
                if m > 0 {
                    f[0].lost_territory = Some(f[0].lost_territory.unwrap_or(0).max(m));
                }
            }
        }
        let n = s.laws.len().min(facts.len());
        if self.bills.is_some() {
            let state = out.bills.get_or_insert_with(|| world.bills.clone());
            state.street = (0..n)
                .filter(|&c| player == Some(c) || state.of(c).is_some())
                .flat_map(|c| self.street(world, c, &facts[c]))
                .collect();
        }
        out.taxes = Some(
            (0..n)
                .map(|c| {
                    let m = &econ.markets[c];
                    let b = &m.budget;
                    let rates = if b.tax_auto {
                        public::historical_rates(ctx.date.year)
                            .map(|r| (r * b.adjust).min(public::MAX_TAX))
                    } else {
                        b.tax_rates
                    };
                    let mille = |x: Fixed| {
                        (i128::from(x.raw()) * 1000 / i128::from(Fixed::ONE.raw())).clamp(0, 1000)
                            as u16
                    };
                    let f = &facts[c][0];
                    let mut by_class = [0i128; 3];
                    for (q, inc) in f.income.iter().enumerate() {
                        by_class[public::CLASS_OF[q]] += inc;
                    }
                    let total: i128 = by_class.iter().sum();
                    TaxContext {
                        stress: f.fiscal_stress.clamp(0, 1000) as u16,
                        wanted: rates.map(mille),
                        income: by_class.map(|v| {
                            if total > 0 {
                                (v * 1000 / total) as u16
                            } else {
                                0
                            }
                        }),
                    }
                })
                .collect(),
        );
        out.clout = Some(
            (0..n)
                .map(|c| {
                    let f = p.effects(&s.laws[c], Scope::Metropole)[self.wired.franchise];
                    self.clout(&facts[c][0], f)
                })
                .collect(),
        );
        if ctx.date.month == 1 {
            let idle = match self.programmes {
                Some(_) => measure::jobless(&self.cat, world),
                None => Vec::new(),
            };
            for (c, f) in facts.iter().enumerate().take(n) {
                let u = idle.get(c).copied().unwrap_or(Fixed::ZERO);
                self.year(ctx.date, world, c, f, player != Some(c), u, &mut out);
            }
            if let Some(a) = self.civil.as_deref().and_then(|s| s.any.as_ref()) {
                out.refused.sort_unstable();
                out.refused.dedup();
                out.land = Some(crate::war::civil_any::land_year(a, world, &out.refused));
            }
        }
        out
    }

    fn apply(&self, ctx: &TickCtx, changes: Changes, world: &mut GameWorld) {
        let p = &*self.politics;
        if let Some(g) = changes.governing {
            world.governing = g;
        }
        if let Some(b) = changes.bills {
            world.bills = b;
        }
        if let Some(h) = changes.house {
            world.house = h;
        }
        for (c, w) in changes.works {
            if let Some(m) = world.econ.markets.get_mut(c) {
                let weight = &mut m.budget.priority[w as usize];
                *weight = (*weight + 1).min(public::MAX_PRIORITY);
            }
        }
        if let Some(d) = changes.decrees {
            world.decrees = d;
        }
        if let Some(r) = changes.rollouts {
            world.rollouts = r;
        }
        if let Some(land) = changes.land {
            world.civil.land = land;
            world.civil.refused = changes.refused;
        }
        // Asked for with the switch off, it is dropped.
        world.decrees.asked.clear();
        world.house.asked.clear();
        let s = &mut world.politics;
        let mut changed = Vec::new();
        for (c, l, by) in changes.enact {
            let g = usize::from(p.laws[usize::from(l)].group);
            let Some(slot) = s.laws.get_mut(usize::from(c)).and_then(|v| v.get_mut(g)) else {
                continue;
            };
            let Some(from) = slot.replace(l) else {
                continue;
            };
            if from != l {
                if let Some(r) = self.rollout.as_deref() {
                    r.enacted(&mut world.rollouts, c, g as u16, (from, l), ctx.date);
                }
                s.changes.push(LawChangeRecord {
                    date: ctx.date,
                    country: c,
                    from,
                    to: l,
                    by,
                });
                changed.push(usize::from(c));
            }
        }
        s.pending.clear();
        if let Some(clout) = changes.clout {
            s.clout = clout;
        }
        if let Some(taxes) = changes.taxes {
            s.taxes = taxes;
        }
        // In January the reading below already counts them.
        for (c, dent) in changes.dents {
            if let Some(v) = s.legitimacy.get_mut(c) {
                *v = (i32::from(*v) - dent).clamp(0, 1000) as u16;
            }
        }
        for (c, movements, legitimacy) in changes.movements {
            s.movements[c] = movements;
            s.legitimacy[c] = legitimacy;
        }
        let countries: Vec<usize> = if changes.refresh {
            (0..s.laws.len()).collect()
        } else {
            changed
        };
        for c in countries {
            let effects = self.law_effects(&world.rollouts, c, &world.politics.laws[c]);
            if let Some(m) = world.econ.markets.get_mut(c)
                && m.laws.effects != effects
            {
                m.laws.effects = effects;
                public::lower_to_caps(m);
            }
        }
    }
}

/// One dated law change of the reference history against the campaign.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScoreRow {
    pub tag: String,
    pub law: String,
    /// Reference date, `YYYY-MM-DD`.
    pub reference: String,
    /// First date the country enacted that law in the campaign, if it did.
    pub simulated: Option<Date>,
}

impl ScoreRow {
    /// Simulated year minus reference year; `None` if it never happened.
    pub fn delay(&self) -> Option<i32> {
        let year: i32 = self.reference[..4].parse().ok()?;
        self.simulated.map(|d| d.year - year)
    }
}

/// The campaign's law changes against the dated reference changes, plus the changes the
/// campaign made that the reference does not list.
#[derive(Clone, Debug, Default)]
pub struct Scoreboard {
    pub rows: Vec<ScoreRow>,
    /// (tag, law, date) of simulated changes with no reference counterpart.
    pub extra: Vec<(String, String, Date)>,
}

pub fn score_against_history(
    p: &Politics,
    history: &[LawChange],
    tags: &[&str],
    state: &PoliticsState,
) -> Scoreboard {
    let first = |c: usize, law: usize| {
        state
            .changes
            .iter()
            .find(|r| usize::from(r.country) == c && usize::from(r.to) == law)
            .map(|r| r.date)
    };
    let mut rows = Vec::new();
    for h in history {
        let (Some(c), Some(l)) = (tags.iter().position(|t| *t == h.tag), p.law(&h.law)) else {
            continue;
        };
        rows.push(ScoreRow {
            tag: h.tag.clone(),
            law: h.law.clone(),
            reference: h.date.clone(),
            simulated: first(c, l),
        });
    }
    let extra = state
        .changes
        .iter()
        .filter(|r| {
            let law = &p.laws[usize::from(r.to)].key;
            let tag = tags.get(usize::from(r.country)).copied().unwrap_or("");
            !history.iter().any(|h| h.tag == tag && h.law == *law)
        })
        .map(|r| {
            (
                tags.get(usize::from(r.country))
                    .copied()
                    .unwrap_or("")
                    .to_owned(),
                p.laws[usize::from(r.to)].key.clone(),
                r.date,
            )
        })
        .collect();
    Scoreboard { rows, extra }
}
