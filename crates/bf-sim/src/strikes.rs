//! Strikes in peace (`Switches::peace_strikes`, off; docs/politics.pt-BR.md, "Greve em paz";
//! the owner's GP1 to GP7, all as recommended). Numbers in `data/politics/strikes.ron`.
//!
//! - GP1: no lottery. Each country keeps a tension, 0 to 1000, that rises month by month with the
//!   support for the labour movement and with the fall of the real wage over a year in the sector
//!   where it fell most, and eases by itself. The screen can show it before anything stops.
//! - GP2: past the mark, the sectors whose wage fell stop; past a second one the others join in
//!   support, and the strike is general.
//! - GP3: the government concedes (the sector's wage goes back to a year ago's, out of the
//!   owners' share), waits (the strike runs out by itself) or represses (it ends sooner, costs
//!   legitimacy, and part of the tension is back a year later).
//! - GP4: the player answers with `GameCommand::AnswerStrike` within some weeks; silence waits.
//! - GP5: who strikes earns nothing: the plants run without them, so the wages are not paid, and
//!   the strike lasts as long as their savings.
//! - GP6: under a repressive law the marks are higher and more workers stop.
//! - GP7: the stoppage is the one of the strike against the war (`econ::monthly::on_strike`),
//!   with a cause of its own; at war only the war's strike runs.

use std::sync::Arc;

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use laplace_schelling::{Date, Fixed, Weekday};
use serde::{Deserialize, Serialize};

use crate::econ::catalogue::Catalogue;
use crate::econ::state::Region;
use crate::economy::BUILDING_GROUPS;
use crate::game::GameWorld;
use crate::politics::{GoalRef, Politics, Scope};

/// `data/politics/strikes.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrikeRules {
    pub movement: String,
    /// Building groups ([`BUILDING_GROUPS`]) whose workers strike.
    pub sectors: Vec<String>,
    /// Professions whose savings pay for the strike.
    pub strikers: Vec<String>,
    pub tension: TensionRules,
    pub walkout: WalkoutRules,
    pub answers: AnswerRules,
}

/// How the tension moves, per mille.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TensionRules {
    pub support: u16,
    pub wage_fall: u16,
    pub fall_from: u16,
    pub ease: u16,
    pub ease_won: u16,
    pub sector_from: u16,
    pub workers_from: u16,
    pub strike: u16,
    pub general: u16,
    pub repression_mark: u16,
    pub repression_turnout: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WalkoutRules {
    pub turnout: u16,
    pub support_turnout: u16,
    pub weeks: (u16, u16),
    pub savings: u16,
    pub repressed_pace: u16,
    pub answer_weeks: u16,
    pub ai_weeks: u16,
    pub rest: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerRules {
    pub raise: (u16, u16),
    pub raise_years: u16,
    pub concede_dent: u16,
    pub repress_dent: u16,
    pub dent_weeks: u16,
    pub after: (u16, u16, u16),
    pub grudge: u16,
    pub legitimacy_price: u16,
}

/// The rules with their names resolved.
#[derive(Clone, Debug)]
pub struct StrikeSetup {
    pub rules: StrikeRules,
    pub politics: Arc<Politics>,
    pub cat: Arc<Catalogue>,
    movement: usize,
    /// By building kind, the index of its group in [`BUILDING_GROUPS`] when its workers strike.
    sector_of: Vec<Option<u8>>,
    strikers: Vec<usize>,
    /// The interest groups of the owners and of the workers.
    owners: Option<usize>,
    workers: Option<usize>,
    /// `Switches::wage_by_scarcity`: the wage share the week pays follows it too.
    pub scarcity: bool,
}

impl StrikeSetup {
    pub fn new(
        rules: StrikeRules,
        politics: Arc<Politics>,
        cat: Arc<Catalogue>,
        scarcity: bool,
    ) -> Result<Self, String> {
        let movement = politics
            .movement(&rules.movement)
            .ok_or_else(|| format!("strikes.ron: no movement {}", rules.movement))?;
        for s in &rules.sectors {
            if !BUILDING_GROUPS.contains(&s.as_str()) {
                return Err(format!("strikes.ron: no building group {s}"));
            }
        }
        let strikers = rules
            .strikers
            .iter()
            .map(|k| {
                crate::economy::PROFESSIONS
                    .iter()
                    .position(|p| p == k)
                    .ok_or_else(|| format!("strikes.ron: no profession {k}"))
            })
            .collect::<Result<_, _>>()?;
        let sector_of = cat
            .buildings
            .iter()
            .map(|b| {
                (!b.public && !b.informal && rules.sectors.contains(&b.group))
                    .then(|| BUILDING_GROUPS.iter().position(|g| *g == b.group))
                    .flatten()
                    .map(|i| i as u8)
            })
            .collect();
        let group = |k: &str| politics.interest_groups.iter().position(|g| g.key == k);
        Ok(Self {
            movement,
            sector_of,
            strikers,
            owners: group("business"),
            workers: group("workers"),
            rules,
            politics,
            cat,
            scarcity,
        })
    }

    /// The sector (index in [`BUILDING_GROUPS`]) of a building kind whose workers strike.
    pub fn sector(&self, kind: u16) -> Option<u8> {
        self.sector_of.get(usize::from(kind)).copied().flatten()
    }

    /// The marks of a strike and of a general one, under a law of this `repression`.
    pub fn marks(&self, repression: i32) -> (u16, u16) {
        let t = &self.rules.tension;
        let up = (i32::from(t.repression_mark) * repression.clamp(0, 1000) / 1000) as u16;
        ((t.strike + up).min(980), (t.general + up).min(1000))
    }
}

/// What a government does with a strike.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrikeAnswer {
    Concede,
    Wait,
    Repress,
}

/// The real wage of a sector: the average of the last quarter and that of the last year.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectorWage {
    /// Index in [`BUILDING_GROUPS`].
    pub sector: u8,
    pub now: Fixed,
    pub before: Fixed,
}

impl SectorWage {
    /// How far the real wage is below a year ago's, per mille.
    pub fn fall(&self) -> u16 {
        if self.before <= Fixed::ZERO || self.now >= self.before {
            return 0;
        }
        let (n, b) = (i128::from(self.now.raw()), i128::from(self.before.raw()));
        (1000 - n.max(0) * 1000 / b).clamp(0, 1000) as u16
    }
}

/// A sector that stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stopped {
    pub sector: u8,
    /// Of its workers, those who stopped at first, per mille.
    pub turnout: u16,
    /// It stopped in support of another.
    pub support: bool,
}

/// A strike going on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walkout {
    pub since: Date,
    /// The strike fund at the start, in weeks, and what is left of it.
    pub fund: u16,
    pub left: u16,
    pub weeks: u16,
    pub sectors: Vec<Stopped>,
    /// `None`: not answered yet.
    pub answer: Option<StrikeAnswer>,
    /// The value added not made so far.
    pub lost: Fixed,
}

impl Walkout {
    /// Of a sector's workers, those stopped now, per mille.
    pub fn stopped(&self, s: &Stopped) -> u16 {
        (u32::from(s.turnout) * u32::from(self.left) / u32::from(self.fund.max(1))) as u16
    }

    pub fn general(&self) -> bool {
        self.sectors.iter().any(|s| s.support)
    }
}

/// A strike that ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    pub since: Date,
    pub until: Date,
    /// The sectors that stopped.
    pub sectors: Vec<u8>,
    pub general: bool,
    /// How it ended; `None`, a war broke it.
    pub answer: Option<StrikeAnswer>,
    pub lost: Fixed,
}

/// A raise conceded to a sector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raise {
    pub sector: u8,
    /// Over the wage share, on the day it was conceded.
    pub factor: Fixed,
    /// Weeks before it has worn off, of `AnswerRules::raise_years`.
    pub left: u16,
}

impl Raise {
    /// The factor now: it goes back to 1 in a straight line.
    pub fn now(&self, years: u16) -> Fixed {
        let weeks = 52 * i64::from(years.max(1));
        Fixed::ONE + (self.factor - Fixed::ONE).mul_ratio(i64::from(self.left), weeks)
    }
}

/// The labour peace of a country.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unrest {
    /// 0 to 1000.
    pub tension: u16,
    /// Weeks its wages were read; the fall counts after a year of them.
    pub read: u16,
    pub wages: Vec<SectorWage>,
    pub walkout: Option<Walkout>,
    /// Weeks before another strike.
    pub rest: u16,
    pub raises: Vec<Raise>,
    /// Legitimacy lost to the last answer, and the weeks until it is back.
    pub dent: (u16, u16),
    /// What a repressed strike still adds to the tension, and in how many weeks.
    pub grudge: (u16, u16),
    pub ended: Vec<Ended>,
}

/// By country index; empty with the switch off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrikeState {
    pub countries: Vec<Unrest>,
}

impl StrikeState {
    pub fn is_empty(&self) -> bool {
        self.countries.is_empty()
    }

    pub fn of(&self, c: usize) -> Option<&Unrest> {
        self.countries.get(c)
    }

    /// Per mille of the workers of `sector` stopped in the country `c`.
    pub fn stopped(&self, c: usize, sector: u8) -> u16 {
        self.of(c)
            .and_then(|u| u.walkout.as_ref())
            .and_then(|w| Some(w.stopped(w.sectors.iter().find(|s| s.sector == sector)?)))
            .unwrap_or(0)
    }

    /// The stoppages of the country `c`: (building group, per mille); empty in labour peace.
    pub fn stoppages(&self, c: usize) -> Vec<(&'static str, u16)> {
        let Some(w) = self.of(c).and_then(|u| u.walkout.as_ref()) else {
            return Vec::new();
        };
        w.sectors
            .iter()
            .map(|s| (BUILDING_GROUPS[usize::from(s.sector)], w.stopped(s)))
            .collect()
    }

    /// The raises in force in the country `c`, by building kind; they wear off in `years`.
    pub fn raises(&self, cat: &Catalogue, c: usize, years: u16) -> Vec<(u16, Fixed)> {
        let Some(u) = self.of(c).filter(|u| !u.raises.is_empty()) else {
            return Vec::new();
        };
        cat.buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.public && !b.informal)
            .filter_map(|(k, b)| {
                let raise = u
                    .raises
                    .iter()
                    .find(|x| BUILDING_GROUPS[usize::from(x.sector)] == b.group)?;
                Some((k as u16, raise.now(years)))
            })
            .collect()
    }

    /// The government of the country `c` answers its strike. A strike conceded or repressed has
    /// its answer; one waited out can still be answered.
    pub fn answer(&mut self, c: usize, answer: StrikeAnswer) {
        if let Some(w) = self.countries.get_mut(c).and_then(|u| u.walkout.as_mut())
            && matches!(w.answer, None | Some(StrikeAnswer::Wait))
        {
            w.answer = Some(answer);
        }
    }

    /// The legitimacy the country `c` still misses for its last answer, per mille.
    pub fn dent(&self, c: usize, rules: &AnswerRules) -> i32 {
        self.of(c).map_or(0, |u| {
            i32::from(u.dent.0) * i32::from(u.dent.1) / i32::from(rules.dent_weeks.max(1))
        })
    }
}

impl HashState for StrikeState {
    fn hash_state(&self, h: &mut StateHasher) {
        let day = |h: &mut StateHasher, d: Date| h.write_i64(d.to_days());
        let answer = |h: &mut StateHasher, a: Option<StrikeAnswer>| {
            h.write_u8(a.map_or(0, |a| a as u8 + 1));
        };
        h.write_len(self.countries.len());
        for u in &self.countries {
            for v in [
                u.tension, u.read, u.rest, u.dent.0, u.dent.1, u.grudge.0, u.grudge.1,
            ] {
                h.write_u16(v);
            }
            h.write_len(u.wages.len());
            for w in &u.wages {
                h.write_u8(w.sector);
                w.now.hash_state(h);
                w.before.hash_state(h);
            }
            h.write_len(u.raises.len());
            for r in &u.raises {
                h.write_u8(r.sector);
                r.factor.hash_state(h);
                h.write_u16(r.left);
            }
            h.write_u8(u8::from(u.walkout.is_some()));
            if let Some(w) = &u.walkout {
                day(h, w.since);
                for v in [w.fund, w.left, w.weeks] {
                    h.write_u16(v);
                }
                h.write_len(w.sectors.len());
                for s in &w.sectors {
                    h.write_u8(s.sector);
                    h.write_u16(s.turnout);
                    h.write_u8(u8::from(s.support));
                }
                answer(h, w.answer);
                w.lost.hash_state(h);
            }
            h.write_len(u.ended.len());
            for e in &u.ended {
                day(h, e.since);
                day(h, e.until);
                h.write_len(e.sectors.len());
                for s in &e.sectors {
                    h.write_u8(*s);
                }
                h.write_u8(u8::from(e.general));
                answer(h, e.answer);
                e.lost.hash_state(h);
            }
        }
    }
}

/// What a sector was last week, in a country's own prices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sector {
    pub wages: Fixed,
    pub value_added: Fixed,
    /// Workers at work.
    pub hands: Fixed,
}

/// Adds the metropole's plants of `r` to its country's sectors (by [`BUILDING_GROUPS`]). The
/// wage bill comes back from the owners' share the plant kept, `profit = value × (1 − share)`.
fn read_sectors(setup: &StrikeSetup, r: &Region, raises: &[(u16, Fixed)], out: &mut [Sector]) {
    let cat = &*setup.cat;
    let scarce = if setup.scarcity {
        crate::econ::scarcity::wage_factor(cat, r)
    } else {
        Fixed::ONE
    };
    for p in &r.plants {
        let Some(s) = setup.sector(p.kind) else {
            continue;
        };
        let b = &cat.buildings[usize::from(p.kind)];
        let Some(method) = b.methods.get(usize::from(p.method)) else {
            continue;
        };
        let s = &mut out[usize::from(s)];
        s.hands += Fixed::from_int(method.workers * p.levels) * p.staffing;
        let raise = raises.iter().find(|x| x.0 == p.kind).map(|x| x.1);
        let share =
            crate::econ::scarcity::labor_share(b.labor_share, raise.map_or(scarce, |f| scarce * f));
        if p.profit > Fixed::ZERO && share < Fixed::ONE {
            let value = p.profit / (Fixed::ONE - share);
            s.value_added += value;
            s.wages += value - p.profit;
        }
    }
}

/// `x` moved toward `to` by one part in `n`.
fn toward(x: Fixed, to: Fixed, n: i64) -> Fixed {
    let step = (to - x).mul_ratio(1, n);
    // Under the unit of the type, whole steps.
    if step == Fixed::ZERO { to } else { x + step }
}

/// The month of the tension: up with the support (`support`, per mille) and the mean fall of the
/// wage (`mean_fall`), down by itself, faster once the movement `won` its law.
pub fn tension_after(t: &TensionRules, tension: u16, support: u16, fall: u16, won: bool) -> u16 {
    let up = u32::from(support) * u32::from(t.support) / 1000
        + u32::from(fall) * u32::from(t.wage_fall) / 1000;
    let ease = u32::from(if won { t.ease_won } else { t.ease });
    let down = (u32::from(tension) * ease / 1000).max(1);
    (u32::from(tension) + up).saturating_sub(down).min(1000) as u16
}

/// The cost of each answer to the strike of the country `c`, in millionths of its GDP of a year,
/// for the AI's choice and the screen: what production is still lost, what the owners pay in a
/// year of the raise, and the legitimacy at its price, each weighed by who carries it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Costs {
    pub concede: i64,
    pub wait: i64,
    pub repress: i64,
    /// The legitimacy conceding and repressing would cost, per mille.
    pub concede_dent: u16,
    pub repress_dent: u16,
}

impl Costs {
    /// The cheapest; waiting first when equal, then conceding.
    pub fn best(&self) -> StrikeAnswer {
        if self.wait <= self.concede && self.wait <= self.repress {
            StrikeAnswer::Wait
        } else if self.concede <= self.repress {
            StrikeAnswer::Concede
        } else {
            StrikeAnswer::Repress
        }
    }
}

/// The raise that takes `w` back to a year ago, between the bounds of the rules.
fn raise_of(rules: &AnswerRules, w: Option<&SectorWage>) -> Fixed {
    let (lo, hi) = rules.raise;
    let f = w
        .filter(|w| w.now > Fixed::ZERO)
        .map_or(Fixed::ONE, |w| w.before / w.now);
    f.clamp(
        Fixed::from_ratio(i64::from(lo), 1000),
        Fixed::from_ratio(i64::from(hi), 1000),
    )
}

/// The owners' and the workers' weights against each other, per mille of the two.
fn weights(setup: &StrikeSetup, world: &GameWorld, c: usize) -> (i64, i64) {
    let clout = |g: Option<usize>| -> i64 {
        g.and_then(|g| world.politics.clout.get(c)?.get(g).copied())
            .map_or(0, i64::from)
    };
    let (o, w) = (clout(setup.owners), clout(setup.workers));
    if o + w == 0 {
        (500, 500)
    } else {
        (o * 1000 / (o + w), w * 1000 / (o + w))
    }
}

fn repression(setup: &StrikeSetup, world: &GameWorld, c: usize) -> i32 {
    crate::politics::effect_index("repression")
        .and_then(|i| {
            crate::polity::effects_in_force(&setup.politics, &world.politics, c, Scope::Metropole)
                .get(i)
                .copied()
        })
        .unwrap_or(0)
        .clamp(0, 1000)
}

/// The sectors of the country `c` last week, by [`BUILDING_GROUPS`].
pub fn sectors(setup: &StrikeSetup, world: &GameWorld, c: usize) -> Vec<Sector> {
    let raises = world
        .strikes
        .raises(&setup.cat, c, setup.rules.answers.raise_years);
    let mut out = vec![Sector::default(); BUILDING_GROUPS.len()];
    for r in &world.econ.regions {
        if usize::from(r.market) == c && !r.colony {
            read_sectors(setup, r, &raises, &mut out);
        }
    }
    out
}

/// What each answer would cost the country `c`; `None` without a strike.
pub fn costs(setup: &StrikeSetup, world: &GameWorld, c: usize) -> Option<Costs> {
    let u = world.strikes.of(c)?;
    let w = u.walkout.as_ref()?;
    Some(costs_of(setup, world, c, u, w, &sectors(setup, world, c)))
}

fn costs_of(
    setup: &StrikeSetup,
    world: &GameWorld,
    c: usize,
    u: &Unrest,
    w: &Walkout,
    now: &[Sector],
) -> Costs {
    let a = &setup.rules.answers;
    let (owners, workers) = weights(setup, world, c);
    let gdp = world
        .econ
        .markets
        .get(c)
        .map_or(0, |m| i128::from(m.gdp_last_year.raw()))
        .max(1);
    let millionths = |v: Fixed| (i128::from(v.raw()) * 1_000_000 / gdp) as i64;
    let mut week = Fixed::ZERO;
    let mut raise = Fixed::ZERO;
    for s in &w.sectors {
        let x = now[usize::from(s.sector)];
        week += lost(x.value_added, w.stopped(s));
        if !s.support {
            let wage = u.wages.iter().find(|x| x.sector == s.sector);
            raise += x.wages * (raise_of(a, wage) - Fixed::ONE) * 52;
        }
    }
    // The strike runs down in a straight line: half the weeks at today's loss.
    let over = |weeks: i64| millionths(week.mul_ratio(weeks, 2));
    let left = i64::from(w.left);
    let concede_dent = (i64::from(a.concede_dent) * owners / 1000) as u16;
    let tolerated = 1000 - i64::from(repression(setup, world, c));
    let repress_dent =
        (i64::from(a.repress_dent) * workers / 1000 * (500 + tolerated / 2) / 1000) as u16;
    // One per mille of GDP is a thousand millionths.
    let price = |dent: u16| i64::from(dent) * i64::from(a.legitimacy_price);
    Costs {
        concede: millionths(raise) * 2 * owners / 1000 + price(concede_dent),
        wait: over(left),
        repress: over(left / i64::from(setup.rules.walkout.repressed_pace.max(1)))
            + price(repress_dent),
        concede_dent,
        repress_dent,
    }
}

/// The value added a sector that made `made` with `stopped` per mille of its workers out did
/// not make.
fn lost(made: Fixed, stopped: u16) -> Fixed {
    let s = i64::from(stopped.min(950));
    made.mul_ratio(s, 1000 - s)
}

/// One week of the country `c`.
fn week(setup: &StrikeSetup, world: &GameWorld, c: usize, date: Date, now: &[Sector]) -> Unrest {
    let rules = &setup.rules;
    let mut u = world.strikes.of(c).cloned().unwrap_or_default();
    let Some(m) = world.econ.markets.get(c) else {
        return u;
    };
    read_wages(&mut u, now, m.money.price_level);
    // What fades by itself.
    u.rest = u.rest.saturating_sub(1);
    u.dent.1 = u.dent.1.saturating_sub(1);
    if u.dent.1 == 0 {
        u.dent.0 = 0;
    }
    for r in &mut u.raises {
        r.left = r.left.saturating_sub(1);
    }
    u.raises.retain(|r| r.left > 0);
    if u.grudge.1 > 0 {
        u.grudge.1 -= 1;
        if u.grudge.1 == 0 {
            u.tension = (u.tension + u.grudge.0).min(1000);
            u.grudge.0 = 0;
        }
    }
    let id = c as u16;
    let at_war = world
        .war
        .conflicts
        .wars
        .iter()
        .any(|w| w.side_a.contains(&id) || w.side_b.contains(&id));
    if at_war {
        // GP7: at war only the strike against it.
        if let Some(w) = u.walkout.take() {
            close(&mut u, w, date, None);
        }
        return u;
    }
    let total: Fixed = now.iter().map(|s| s.hands).sum();
    if date.day <= 7 {
        let st = world
            .politics
            .movements
            .get(c)
            .and_then(|m| m.get(setup.movement));
        let won = match setup.politics.movements[setup.movement].goal {
            GoalRef::Law(l) => world
                .politics
                .laws
                .get(c)
                .is_some_and(|laws| laws.contains(&Some(l))),
            _ => false,
        };
        let fall = mean_fall(&rules.tension, &falls(rules, &u, now, total), now, total);
        let support = st.map_or(0, |s| s.support);
        u.tension = tension_after(&rules.tension, u.tension, support, fall, won);
    }
    let held = repression(setup, world, c);
    if let Some(w) = u.walkout.take() {
        go_on(setup, world, c, date, now, &mut u, w, held);
    } else if u.rest == 0
        && u.tension >= setup.marks(held).0
        && enough_workers(rules, world, c, total)
    {
        start(setup, world, c, date, now, &mut u, held);
    }
    u
}

/// The averages of the real wage by sector, after this week.
fn read_wages(u: &mut Unrest, now: &[Sector], price_level: Fixed) {
    if price_level <= Fixed::ZERO {
        return;
    }
    let first_year = u.read < 52;
    for (i, s) in now.iter().enumerate() {
        if s.hands <= Fixed::ZERO || s.wages <= Fixed::ZERO {
            continue;
        }
        // Per thousand workers: a week's wage is a small number for the type.
        let real = s
            .wages
            .mul_div(Fixed::from_int(1000), s.hands)
            .mul_div(crate::econ::money::INDEX_BASE, price_level);
        let i = i as u8;
        match u.wages.iter_mut().find(|w| w.sector == i) {
            Some(w) => {
                w.now = toward(w.now, real, 13);
                // The first year only sets the level the falls are measured from.
                w.before = if first_year {
                    w.now
                } else {
                    toward(w.before, real, 52)
                };
            }
            None => u.wages.push(SectorWage {
                sector: i,
                now: real,
                before: real,
            }),
        }
    }
    u.read = u.read.saturating_add(1);
}

/// The sectors large enough to count, with how far their real wage fell.
fn falls(rules: &StrikeRules, u: &Unrest, now: &[Sector], total: Fixed) -> Vec<(u8, u16)> {
    let least = total.mul_ratio(i64::from(rules.tension.sector_from), 1000);
    u.wages
        .iter()
        .filter(|w| {
            let hands = now[usize::from(w.sector)].hands;
            hands > Fixed::ZERO && hands >= least
        })
        .map(|w| (w.sector, w.fall()))
        .collect()
}

/// The fall of the real wage over all the `total` workers of the sectors, per mille: that of each
/// sector that would stop for its wage, by its workers. The others count as no fall, so that a
/// rise in one does not hide a fall in another.
fn mean_fall(t: &TensionRules, falls: &[(u8, u16)], now: &[Sector], total: Fixed) -> u16 {
    if total <= Fixed::ZERO {
        return 0;
    }
    let sum: i128 = falls
        .iter()
        .filter(|(_, f)| *f >= t.fall_from)
        .map(|(s, f)| i128::from(now[usize::from(*s)].hands.raw()) * i128::from(*f))
        .sum();
    (sum / i128::from(total.raw())).clamp(0, 1000) as u16
}

fn enough_workers(rules: &StrikeRules, world: &GameWorld, c: usize, total: Fixed) -> bool {
    let jobs: i64 = world
        .econ
        .regions
        .iter()
        .filter(|r| usize::from(r.market) == c && !r.colony)
        .flat_map(|r| r.pops.iter().map(|p| p.employed.max(0)))
        .sum();
    total > Fixed::ZERO
        && total.to_int_floor() * 1000 >= jobs * i64::from(rules.tension.workers_from)
}

/// Of a sector's workers, those who stop at this tension, per mille.
fn turnout(rules: &StrikeRules, tension: u16, repression: i32) -> u16 {
    let t = u32::from(rules.walkout.turnout) * u32::from(tension) / 1000;
    let harder = 1000 + u32::from(rules.tension.repression_turnout) * repression as u32 / 1000;
    (t * harder / 1000).min(950) as u16
}

#[allow(clippy::too_many_arguments)]
fn start(
    setup: &StrikeSetup,
    world: &GameWorld,
    c: usize,
    date: Date,
    now: &[Sector],
    u: &mut Unrest,
    held: i32,
) {
    let rules = &setup.rules;
    let total: Fixed = now.iter().map(|s| s.hands).sum();
    let counted = falls(rules, u, now, total);
    let mut core: Vec<u8> = counted
        .iter()
        .filter(|(_, f)| *f >= rules.tension.fall_from)
        .map(|(s, _)| *s)
        .collect();
    if core.is_empty() {
        // No wage fell: the largest sector, for the law.
        core.extend(
            counted
                .iter()
                .max_by_key(|(s, _)| (now[usize::from(*s)].hands, std::cmp::Reverse(*s)))
                .map(|(s, _)| *s),
        );
    }
    if core.is_empty() {
        return;
    }
    let out = turnout(rules, u.tension, held);
    let fund = fund(setup, world, c);
    let mut w = Walkout {
        since: date,
        fund,
        left: fund,
        weeks: 0,
        sectors: core
            .into_iter()
            .map(|sector| Stopped {
                sector,
                turnout: out,
                support: false,
            })
            .collect(),
        answer: None,
        lost: Fixed::ZERO,
    };
    join(setup, u, now, &mut w, held);
    u.walkout = Some(w);
}

/// Past the second mark, the other sectors stop in support.
fn join(setup: &StrikeSetup, u: &Unrest, now: &[Sector], w: &mut Walkout, held: i32) {
    if w.general() || u.tension < setup.marks(held).1 {
        return;
    }
    let rules = &setup.rules;
    let out = (u32::from(turnout(rules, u.tension, held))
        * u32::from(rules.walkout.support_turnout)
        / 1000) as u16;
    for (i, s) in now.iter().enumerate() {
        let i = i as u8;
        if s.hands > Fixed::ZERO && !w.sectors.iter().any(|x| x.sector == i) {
            w.sectors.push(Stopped {
                sector: i,
                turnout: out,
                support: true,
            });
        }
    }
}

/// The weeks the workers can go without wages: a share of their savings over their income.
fn fund(setup: &StrikeSetup, world: &GameWorld, c: usize) -> u16 {
    let w = &setup.rules.walkout;
    let (mut savings, mut income) = (Fixed::ZERO, Fixed::ZERO);
    for r in &world.econ.regions {
        if usize::from(r.market) != c || r.colony {
            continue;
        }
        for &p in &setup.strikers {
            savings += r.pops[p].savings.max(Fixed::ZERO);
            income += r.pops[p].income.max(Fixed::ZERO);
        }
    }
    let weeks = if income > Fixed::ZERO {
        (savings / income)
            .mul_ratio(i64::from(w.savings), 1000)
            .to_int_floor()
    } else {
        0
    };
    weeks.clamp(i64::from(w.weeks.0.max(1)), i64::from(w.weeks.1)) as u16
}

/// A week of a strike: the answer, what it lost, and its end.
#[allow(clippy::too_many_arguments)]
fn go_on(
    setup: &StrikeSetup,
    world: &GameWorld,
    c: usize,
    date: Date,
    now: &[Sector],
    u: &mut Unrest,
    mut w: Walkout,
    held: i32,
) {
    let rules = &setup.rules;
    w.weeks += 1;
    for s in w.sectors.clone() {
        w.lost += lost(now[usize::from(s.sector)].value_added, w.stopped(&s));
    }
    let id = world.countries.iter().nth(c).map(|(id, _)| id);
    let played = world.player.is_some() && world.player == id;
    if w.answer.is_none() {
        if played {
            if w.weeks >= rules.walkout.answer_weeks {
                w.answer = Some(StrikeAnswer::Wait);
            }
        } else if w.weeks >= rules.walkout.ai_weeks {
            w.answer = Some(costs_of(setup, world, c, u, &w, now).best());
        }
    }
    if w.answer == Some(StrikeAnswer::Concede) {
        let a = &rules.answers;
        let dent = costs_of(setup, world, c, u, &w, now).concede_dent;
        for s in w.sectors.iter().filter(|s| !s.support) {
            let f = raise_of(a, u.wages.iter().find(|x| x.sector == s.sector));
            let left = 52 * a.raise_years.max(1);
            let raise = |factor| Raise {
                sector: s.sector,
                factor,
                left,
            };
            match u.raises.iter_mut().find(|x| x.sector == s.sector) {
                Some(old) => {
                    let most = Fixed::from_ratio(i64::from(a.raise.1), 1000);
                    *old = raise((old.now(a.raise_years) * f).min(most));
                }
                None => u.raises.push(raise(f)),
            }
        }
        u.dent = (dent, a.dent_weeks);
        u.tension = u.tension.min(a.after.0);
        u.rest = rules.walkout.rest;
        close(u, w, date, Some(StrikeAnswer::Concede));
        return;
    }
    let repressed = w.answer == Some(StrikeAnswer::Repress);
    if repressed && u.grudge.1 == 0 {
        let a = &rules.answers;
        // The first week of the repression: its price, and what comes back a year later.
        u.dent = (
            costs_of(setup, world, c, u, &w, now).repress_dent,
            a.dent_weeks,
        );
        u.grudge = (a.grudge, 52);
    }
    let pace = if repressed {
        rules.walkout.repressed_pace
    } else {
        1
    };
    w.left = w.left.saturating_sub(pace);
    if w.left == 0 {
        let after = &rules.answers.after;
        u.tension = u.tension.min(if repressed { after.2 } else { after.1 });
        u.rest = rules.walkout.rest;
        let answer = w.answer.or(Some(StrikeAnswer::Wait));
        close(u, w, date, answer);
        return;
    }
    join(setup, u, now, &mut w, held);
    u.walkout = Some(w);
}

fn close(u: &mut Unrest, w: Walkout, date: Date, answer: Option<StrikeAnswer>) {
    u.ended.push(Ended {
        since: w.since,
        until: date,
        general: w.general(),
        sectors: w.sectors.iter().map(|s| s.sector).collect(),
        answer,
        lost: w.lost,
    });
}

/// Every Monday, before the economy's week.
pub struct StrikeWeek {
    pub setup: Arc<StrikeSetup>,
}

impl System<GameWorld> for StrikeWeek {
    type Changes = Vec<Unrest>;

    fn name(&self) -> &'static str {
        "strikes"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Weekly(Weekday::Monday)
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .read(crate::war::WAR)
            .write(crate::econ::week::ECON)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Vec<Unrest> {
        let n = world.econ.markets.len();
        let setup = &*self.setup;
        let raises: Vec<_> = (0..n)
            .map(|c| {
                world
                    .strikes
                    .raises(&setup.cat, c, setup.rules.answers.raise_years)
            })
            .collect();
        let mut now = vec![vec![Sector::default(); BUILDING_GROUPS.len()]; n];
        for r in world.econ.regions.iter().filter(|r| !r.colony) {
            let c = usize::from(r.market);
            if c < n {
                read_sectors(setup, r, &raises[c], &mut now[c]);
            }
        }
        (0..n)
            .map(|c| week(setup, world, c, ctx.date, &now[c]))
            .collect()
    }

    /// The plants run without those who stopped since last week, and with those who came back.
    /// The labour market sets the staffing again every month, with the same stoppage.
    fn apply(&self, _: &TickCtx, next: Vec<Unrest>, world: &mut GameWorld) {
        let old = std::mem::replace(&mut world.strikes, StrikeState { countries: next });
        for r in world.econ.regions.iter_mut().filter(|r| !r.colony) {
            let c = usize::from(r.market);
            let moved = |s: &StrikeState| s.of(c).is_some_and(|u| u.walkout.is_some());
            if !moved(&old) && !moved(&world.strikes) {
                continue;
            }
            for p in &mut r.plants {
                let Some(s) = self.setup.sector(p.kind) else {
                    continue;
                };
                let (was, is) = (old.stopped(c, s), world.strikes.stopped(c, s));
                if was != is {
                    p.staffing = p
                        .staffing
                        .mul_ratio(1000 - i64::from(is), 1000 - i64::from(was.min(999)))
                        .min(Fixed::ONE);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> StrikeRules {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/politics/strikes.ron"
        );
        ron::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn the_tension_follows_the_wage_and_eases() {
        let t = rules().tension;
        let months =
            |support, fall, n| (0..n).fold(0, |x, _| tension_after(&t, x, support, fall, false));
        // Support alone, without a fall, stays under the mark.
        assert!(months(100, 0, 240) < t.strike);
        // A twentieth off everybody's wage gets there, and not in the first months.
        assert!(months(100, 50, 6) < t.strike);
        assert!(months(100, 50, 24) >= t.strike);
        assert!(tension_after(&t, 500, 0, 0, true) < tension_after(&t, 500, 0, 0, false));
    }

    #[test]
    fn the_fall_is_the_mean_of_all_the_workers() {
        let t = rules().tension;
        let hands = |n: &[i64]| -> Vec<Sector> {
            n.iter()
                .map(|n| Sector {
                    hands: Fixed::from_int(*n),
                    ..Sector::default()
                })
                .collect()
        };
        let mean =
            |falls: &[(u8, u16)]| mean_fall(&t, falls, &hands(&[100, 300]), Fixed::from_int(400));
        assert_eq!(mean(&[(0, 200), (1, 200)]), 200);
        // A quarter of the workers: a quarter of the fall, whatever the others gained.
        assert_eq!(mean(&[(0, 200), (1, 0)]), 50);
        // A sector under the least fall moves nobody.
        assert_eq!(mean(&[(0, 200), (1, t.fall_from - 1)]), 50);
        assert_eq!(mean(&[]), 0);
        assert_eq!(mean_fall(&t, &[], &[], Fixed::ZERO), 0);
    }

    #[test]
    fn a_strike_runs_down_with_its_fund() {
        let s = Stopped {
            sector: 1,
            turnout: 600,
            support: false,
        };
        let mut w = Walkout {
            since: Date::new(1926, 5, 3),
            fund: 10,
            left: 10,
            weeks: 0,
            sectors: vec![s],
            answer: None,
            lost: Fixed::ZERO,
        };
        assert_eq!(w.stopped(&s), 600);
        w.left = 5;
        assert_eq!(w.stopped(&s), 300);
        w.left = 0;
        assert_eq!(w.stopped(&s), 0);
        // A sector at three quarters of its hands made three quarters of its value.
        assert_eq!(lost(Fixed::from_int(75), 250), Fixed::from_int(25));
    }

    #[test]
    fn the_raise_takes_the_wage_back_within_bounds() {
        let a = rules().answers;
        let w = |now, before| SectorWage {
            sector: 1,
            now: Fixed::from_int(now),
            before: Fixed::from_int(before),
        };
        assert_eq!(
            raise_of(&a, Some(&w(100, 110))),
            Fixed::from_ratio(1100, 1000)
        );
        assert_eq!(
            raise_of(&a, Some(&w(100, 100))),
            Fixed::from_ratio(1050, 1000)
        );
        assert_eq!(
            raise_of(&a, Some(&w(100, 300))),
            Fixed::from_ratio(1250, 1000)
        );
        assert_eq!(w(90, 100).fall(), 100);
        assert_eq!(w(110, 100).fall(), 0);
    }

    #[test]
    fn a_raise_wears_off_over_the_years() {
        let r = |left| Raise {
            sector: 1,
            factor: Fixed::from_ratio(1050, 1000),
            left,
        };
        assert_eq!(r(156).now(3), Fixed::from_ratio(1050, 1000));
        assert_eq!(r(155).now(3), Fixed::from_ratio(1050, 1000));
        assert_eq!(r(78).now(3), Fixed::from_ratio(1025, 1000));
        assert_eq!(r(0).now(3), Fixed::ONE);
    }

    #[test]
    fn the_cheapest_answer_wins() {
        let c = |concede, wait, repress| Costs {
            concede,
            wait,
            repress,
            ..Default::default()
        };
        assert_eq!(c(2, 1, 3).best(), StrikeAnswer::Wait);
        assert_eq!(c(1, 2, 3).best(), StrikeAnswer::Concede);
        assert_eq!(c(3, 2, 1).best(), StrikeAnswer::Repress);
    }
}
