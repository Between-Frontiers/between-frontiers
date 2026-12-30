//! The generation as a method of production (switch `generation_choice`; docs/war.pt-BR.md,
//! "Gerações como método de produção"). The player chooses, type by type, the generation its
//! forces move to and at what pace, and the change ends on a date.
//!
//! Without it a formation gives up 1/520 of what is left each week (`Forces::modernize`): with
//! all the money in the world, nothing in that rule ever ends. The countries without a player
//! keep that rule.
//!
//! - **On land** the men change by weekly classes. A class leaves the older generations, the
//!   oldest first, and goes straight to the chosen one: its men lose part of their training,
//!   hand in what the new generation does not use, and are apart from the trained ones for the
//!   type's training weeks ([`Formation::refit`]). The class is a share of the type **as it was
//!   when the change began**, so the last man has a date.
//! - **At sea and in the air** nothing changes in place (FN4): with a choice, what retires by
//!   age is ordered again in the chosen generation; [`Pace::Fast`] also orders each January a
//!   share of the older ones ahead of their time, and each one leaves when its replacement
//!   arrives.
//! - A class that began ends in the generation it entered for. A new choice counts the type again
//!   and holds for the classes after it. [`Pace::Hold`] only opens no more classes.

use laplace_schelling::hash::{HashState, StateHasher};
use laplace_schelling::{Date, Fixed};
use serde::{Deserialize, Serialize};

use super::ai_orders::category_at;
use super::arms::{ArmsRules, CapRoom};
use super::catalogue::{Domain, Military, Mobility};
use super::state::{CountryWar, ForceOrder, Formation, PeaceRules};
use super::system::{add_goods, can_equip, join_formation, newest_generation};
use crate::game::GameWorld;

/// `refit` in `data/military/peace.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefitRule {
    /// Years over which the whole of a type enters the change, at the normal pace.
    pub normal_years: u32,
    /// The same, at the fast pace.
    pub fast_years: u32,
    /// Men under refit at once at least, however small the type is.
    pub least_men: u32,
    /// Training a man enters the change with at most, per mille.
    pub training: u32,
}

impl RefitRule {
    fn years(&self, pace: Pace) -> u32 {
        match pace {
            Pace::Fast => self.fast_years.max(1),
            Pace::Hold | Pace::Normal => self.normal_years.max(1),
        }
    }
}

/// How fast a type changes generation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pace {
    /// No new class: the type stays as it is.
    Hold,
    #[default]
    Normal,
    Fast,
}

/// Men changing generation together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Class {
    /// Weeks left.
    pub weeks: u16,
    /// Elements it entered with. Losses come off the formation; [`settle`] shares them out.
    pub elements: Fixed,
}

impl HashState for Class {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u16(self.weeks);
        self.elements.hash_state(h);
    }
}

/// Why no class, or a smaller one, entered this week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Block {
    /// The player holds the type where it is.
    Held,
    /// The mobilization stopped the work of peace.
    Mobilized,
    /// The country cannot equip the generation any more.
    CannotEquip,
    /// A treaty's cap on the category the new generation counts in.
    TreatyCap,
    /// The composition the player fixed has no room for the wheels or tracks of the generation.
    Composition,
    /// The military budget and the depot do not cover the equipment.
    Money,
}

/// The change a type is in: what it is measured against.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub target: u8,
    pub pace: Pace,
    /// Elements of the type when it began.
    pub base: Fixed,
    pub since: Date,
}

/// What the player chose for one type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// Unit type key in `units.ron`.
    pub unit: String,
    /// False for a type the player never chose: the newest generation, at the normal pace.
    pub chosen: bool,
    /// The generation; `None`: always the newest the country can equip.
    pub generation: Option<u8>,
    pub pace: Pace,
    /// Asked for by the command and not yet read by the week.
    pub ask: Option<(Option<u8>, Pace)>,
    pub run: Option<Run>,
    pub blocked: Option<Block>,
    /// Ships or aircraft that left for a replacement since January: the cohorts of
    /// `war::aging` take them as new.
    pub renewed: Fixed,
}

impl Choice {
    fn new(unit: &str) -> Self {
        Self {
            unit: unit.to_owned(),
            chosen: false,
            generation: None,
            pace: Pace::Normal,
            ask: None,
            run: None,
            blocked: None,
            renewed: Fixed::ZERO,
        }
    }
}

impl HashState for Choice {
    fn hash_state(&self, h: &mut StateHasher) {
        fn generation(g: Option<u8>, h: &mut StateHasher) {
            h.write_u8(g.map_or(0, |g| g + 1));
        }
        h.write_len(self.unit.len());
        for b in self.unit.bytes() {
            h.write_u8(b);
        }
        self.chosen.hash_state(h);
        generation(self.generation, h);
        h.write_u8(self.pace as u8);
        match self.ask {
            None => h.write_u8(0),
            Some((g, pace)) => {
                h.write_u8(1);
                generation(g, h);
                h.write_u8(pace as u8);
            }
        }
        match &self.run {
            None => h.write_u8(0),
            Some(r) => {
                h.write_u8(1);
                h.write_u8(r.target);
                h.write_u8(r.pace as u8);
                r.base.hash_state(h);
                h.write_i64(i64::from(r.since.year));
                h.write_u8(r.since.month);
                h.write_u8(r.since.day);
            }
        }
        h.write_u8(self.blocked.map_or(0, |b| b as u8 + 1));
        self.renewed.hash_state(h);
    }
}

/// The choice of the type `unit` in a country's list, which is sorted by type.
fn find<'a>(choices: &'a [Choice], unit: &str) -> Option<&'a Choice> {
    (choices.binary_search_by(|k| k.unit.as_str().cmp(unit)).ok()).map(|i| &choices[i])
}

impl CountryWar {
    /// What was chosen for the type `unit`, if anything.
    pub fn choice(&self, unit: &str) -> Option<&Choice> {
        find(&self.choices, unit)
    }

    pub(crate) fn choice_mut(&mut self, unit: &str) -> &mut Choice {
        let i = match (self.choices).binary_search_by(|k| k.unit.as_str().cmp(unit)) {
            Ok(i) => i,
            Err(i) => {
                self.choices.insert(i, Choice::new(unit));
                i
            }
        };
        &mut self.choices[i]
    }
}

/// Why a choice is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The switch `generation_choice` is off.
    Off,
    /// The type does not change generation: missiles, warheads, satellites, and the ships and
    /// aircraft of a game without `force_aging`.
    NoRefit,
    /// The catalogue has no such type or generation.
    Unknown,
    /// The country neither makes its equipment nor has where to buy it.
    CannotEquip,
    /// Part of the type already is in a newer one: nobody goes back.
    Older,
}

/// Whether country `ci` may take type `unit` to `generation` (`None`: the newest).
pub fn check(
    mil: &Military,
    peace: &PeaceRules,
    world: &GameWorld,
    ci: usize,
    c: &CountryWar,
    unit: u16,
    generation: Option<u8>,
) -> Result<(), Refusal> {
    if peace.refit.is_none() {
        return Err(Refusal::Off);
    }
    let ty = mil.types.get(usize::from(unit)).ok_or(Refusal::Unknown)?;
    let ages = (peace.aging.as_ref()).is_some_and(|a| a.life(ty.domain).is_some());
    if ty.domain != Domain::Land && !ages {
        return Err(Refusal::NoRefit);
    }
    let Some(g) = generation else {
        return Ok(());
    };
    if usize::from(g) >= ty.generations.len() {
        return Err(Refusal::Unknown);
    }
    let newest_held = (c.formations.iter())
        .filter(|f| f.unit == unit && f.elements.is_positive())
        .map(|f| f.generation)
        .max();
    if newest_held.is_some_and(|h| h > g) {
        return Err(Refusal::Older);
    }
    if !can_equip(mil, world, ci, unit, usize::from(g)) {
        return Err(Refusal::CannotEquip);
    }
    Ok(())
}

/// The generation an order of type `ty` is laid down in: the one the government chose while it
/// can equip it, the newest it can equip otherwise. An order given on the day of a choice
/// already follows it.
pub fn laid_down(
    mil: &Military,
    world: &GameWorld,
    ci: usize,
    choices: &[Choice],
    ty: u16,
) -> Option<u8> {
    let chosen = find(choices, &mil.types[usize::from(ty)].key)
        .and_then(|k| k.ask.map_or(k.generation, |(g, _)| g));
    chosen
        .filter(|&g| can_equip(mil, world, ci, ty, usize::from(g)))
        .or_else(|| newest_generation(mil, world, ci, ty))
}

/// The equipment one element needs in generation `to` beyond what `from` brings (`None`: a new
/// one, which brings nothing), by good.
fn beyond(mil: &Military, ty: u16, from: Option<u8>, to: u8) -> Vec<(u16, Fixed)> {
    let old = from.map(|g| &mil.spec(ty, usize::from(g)).equipment);
    (mil.spec(ty, usize::from(to)).equipment.iter())
        .map(|(g, q)| {
            let had = old
                .and_then(|o| o.iter().find(|(k, _)| k == g))
                .map_or(Fixed::ZERO, |e| e.1);
            (*g, (*q - had).max(Fixed::ZERO))
        })
        .collect()
}

/// What equips one element in generation `to` at `prices`, beyond what `from` brings: the
/// account of the order's screen (`orders_view`) when it brings nothing.
pub fn equipment_cost(
    mil: &Military,
    prices: &[Fixed],
    ty: u16,
    from: Option<u8>,
    to: u8,
) -> Fixed {
    (beyond(mil, ty, from, to).iter())
        .map(|(g, q)| *q * prices[usize::from(*g)])
        .sum()
}

/// Whether the formation takes part in the change of its type: not the men called up, who go
/// home, nor those already in a class.
fn changes(f: &Formation, ty: u16) -> bool {
    f.unit == ty && !f.called_up && f.refit.is_empty() && f.elements.is_positive()
}

/// Every element of type `ty` in service, those in a class too.
fn standing(c: &CountryWar, ty: u16) -> Fixed {
    (c.formations.iter())
        .filter(|f| f.unit == ty && !f.called_up)
        .map(|f| f.elements)
        .sum()
}

/// The elements of type `ty` still to enter a class toward `target`.
fn left_of(c: &CountryWar, ty: u16, target: u8) -> Fixed {
    (c.formations.iter())
        .filter(|f| changes(f, ty) && f.generation < target)
        .map(|f| f.elements)
        .sum()
}

/// The weeks a class of type `ty` takes in generation `target`.
fn class_weeks(mil: &Military, ty: u16, target: u8) -> u32 {
    mil.spec(ty, usize::from(target)).training_weeks.max(1)
}

/// The class of a week: the share of `base` that puts the whole of it through in the years of
/// the pace, and at least what keeps `least_men` under refit at once.
fn class_of(
    rule: &RefitRule,
    mil: &Military,
    ty: u16,
    target: u8,
    pace: Pace,
    base: Fixed,
) -> Fixed {
    let share = base / i64::from(52 * rule.years(pace));
    let men = i64::from(mil.spec(ty, usize::from(target)).men.max(1));
    let least =
        Fixed::from_ratio(i64::from(rule.least_men), men) / i64::from(class_weeks(mil, ty, target));
    share.max(least)
}

/// Makes the classes of `f` add up to its elements: the losses came off every class alike.
fn settle(f: &mut Formation) {
    let sum: Fixed = f.refit.iter().map(|k| k.elements).sum();
    if sum == f.elements || !sum.is_positive() {
        return;
    }
    let mut rest = f.elements;
    for k in &mut f.refit {
        k.elements = k.elements.mul_div(f.elements, sum).min(rest);
        rest -= k.elements;
    }
    if let Some(k) = f.refit.last_mut() {
        k.elements += rest;
    }
}

/// A week less for every class; those that end join the trained men of their kind. It runs with
/// the switch off too: a class that began ends.
pub(crate) fn finish(c: &mut CountryWar) {
    let mut done = Vec::new();
    let mut lost = false;
    for f in c.formations.iter_mut().filter(|f| !f.refit.is_empty()) {
        settle(f);
        lost |= !f.elements.is_positive();
        let mut ready = Fixed::ZERO;
        f.refit.retain_mut(|k| {
            k.weeks = k.weeks.saturating_sub(1);
            if k.weeks == 0 {
                ready += k.elements;
            }
            k.weeks > 0
        });
        if !ready.is_positive() {
            continue;
        }
        let whole = f.refit.is_empty();
        let n = if whole {
            f.elements
        } else {
            ready.min(f.elements)
        };
        let kit = take(f, n);
        done.push((
            (f.unit, f.generation, f.colonial, f.raised),
            n,
            f.training,
            kit,
        ));
    }
    if done.is_empty() && !lost {
        return;
    }
    // A formation whose last class ended is empty; one lost to the last man goes too.
    c.formations
        .retain(|f| f.elements.is_positive() || (f.called_up && f.refit.is_empty()));
    for (key, n, training, kit) in done {
        join_formation(c, key, n, training, kit);
    }
}

/// Takes `n` elements out of `f` with their share of its equipment.
fn take(f: &mut Formation, n: Fixed) -> Vec<(u16, Fixed)> {
    let whole = n >= f.elements;
    let share = if whole { Fixed::ONE } else { n / f.elements };
    f.elements = if whole { Fixed::ZERO } else { f.elements - n };
    (f.equipment.iter_mut())
        .map(|(g, q)| {
            let part = if whole { *q } else { *q * share };
            *q -= part;
            (*g, part)
        })
        .collect()
}

/// What the week of the changes reads.
pub(crate) struct Week<'a> {
    pub rule: &'a RefitRule,
    pub mil: &'a Military,
    pub peace: &'a PeaceRules,
    pub world: &'a GameWorld,
    pub ci: usize,
    pub date: Date,
    pub prices: &'a [Fixed],
    /// The mobilization stopped the work of peace.
    pub suspended: bool,
}

impl Week<'_> {
    /// What the player asked for since last week, if the country may do it.
    pub fn read_asks(&self, c: &mut CountryWar) {
        for i in 0..c.choices.len() {
            let Some((generation, pace)) = c.choices[i].ask.take() else {
                continue;
            };
            let ok = self.mil.unit(&c.choices[i].unit).is_some_and(|ty| {
                check(self.mil, self.peace, self.world, self.ci, c, ty, generation).is_ok()
            });
            if ok {
                let k = &mut c.choices[i];
                (k.chosen, k.generation, k.pace) = (true, generation, pace);
            }
        }
        c.choices.retain(|k| k.chosen || k.run.is_some());
    }

    /// Opens the week's class of every land type with men in an older generation, as far as
    /// `money`, the depot, the caps and the composition the player fixed (`class_room`) allow.
    pub fn open(
        &self,
        c: &mut CountryWar,
        mut money: Fixed,
        mut class_room: Option<(Fixed, Fixed)>,
        cap_room: &mut CapRoom,
    ) {
        let mil = self.mil;
        let mut depot = c.depot.clone();
        for ty in 0..mil.types.len() as u16 {
            if mil.types[usize::from(ty)].domain != Domain::Land {
                continue;
            }
            let key = &mil.types[usize::from(ty)].key;
            let known = c.choice(key);
            let (wanted, pace) = known.map_or((None, Pace::Normal), |k| (k.generation, k.pace));
            if known.is_none() && !c.formations.iter().any(|f| changes(f, ty)) {
                continue;
            }
            let target = wanted.or_else(|| newest_generation(mil, self.world, self.ci, ty));
            let left = target.map_or(Fixed::ZERO, |t| left_of(c, ty, t));
            let Some(target) = target.filter(|_| left.is_positive()) else {
                if known.is_some() {
                    let k = c.choice_mut(key);
                    (k.run, k.blocked) = (None, None);
                    let chosen = k.chosen;
                    if !chosen {
                        c.choices.retain(|k| k.unit != *key);
                    }
                }
                continue;
            };
            // A change begins, or begins again under another choice: the type is counted now.
            let base = standing(c, ty);
            let k = c.choice_mut(key);
            let run = match k.run.take() {
                Some(r) if r.target == target && r.pace == pace => r,
                _ => Run {
                    target,
                    pace,
                    base,
                    since: self.date,
                },
            };
            let base = run.base;
            k.run = Some(run);
            k.blocked = if pace == Pace::Hold {
                Some(Block::Held)
            } else if self.suspended {
                Some(Block::Mobilized)
            } else if !can_equip(mil, self.world, self.ci, ty, usize::from(target)) {
                Some(Block::CannotEquip)
            } else {
                None
            };
            if k.blocked.is_some() {
                continue;
            }
            let class = class_of(self.rule, mil, ty, target, pace, base).min(left);
            let blocked = self.open_class(
                c,
                (ty, target),
                class,
                &mut money,
                &mut depot,
                &mut class_room,
                cap_room,
            );
            c.choice_mut(key).blocked = blocked;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn open_class(
        &self,
        c: &mut CountryWar,
        (ty, target): (u16, u8),
        class: Fixed,
        money: &mut Fixed,
        depot: &mut [(u16, Fixed)],
        class_room: &mut Option<(Fixed, Fixed)>,
        cap_room: &mut CapRoom,
    ) -> Option<Block> {
        let mil = self.mil;
        let mut blocked = None;
        let mut want = class;
        let mut from: Vec<usize> = (0..c.formations.len())
            .filter(|&i| changes(&c.formations[i], ty) && c.formations[i].generation < target)
            .collect();
        from.sort_by_key(|&i| (c.formations[i].generation, i));
        let will = category_at(mil, ty, Some(target));
        let to_class = mil.spec(ty, usize::from(target)).mobility;
        for i in from {
            if !want.is_positive() {
                break;
            }
            let f = &c.formations[i];
            let (old, colonial) = (f.generation, f.colonial);
            let mut n = want.min(f.elements);
            let capped = category_at(mil, ty, Some(old)) != will;
            if capped {
                let fits = cap_room.fits(will, n);
                if fits < n {
                    (n, blocked) = (fits, Some(Block::TreatyCap));
                }
            }
            let moves = !colonial && mil.spec(ty, usize::from(old)).mobility != to_class;
            let room = class_room
                .as_mut()
                .and_then(|(wheels, tracks)| match to_class {
                    Mobility::Wheeled if moves => Some(wheels),
                    Mobility::Tracked if moves => Some(tracks),
                    _ => None,
                });
            if let Some(room) = &room
                && **room < n
            {
                (n, blocked) = ((**room).max(Fixed::ZERO), Some(Block::Composition));
            }
            // The depot pays first; what it lacks is bought as replacement over the next weeks.
            let extra = beyond(mil, ty, Some(old), target);
            let to_buy = |n: Fixed, depot: &[(u16, Fixed)]| -> Fixed {
                (extra.iter())
                    .map(|(g, q)| {
                        let stock = (depot.binary_search_by_key(g, |e| e.0))
                            .map_or(Fixed::ZERO, |k| depot[k].1);
                        (*q * n - stock).max(Fixed::ZERO) * self.prices[usize::from(*g)]
                    })
                    .sum()
            };
            let cost = to_buy(n, depot);
            if cost > *money {
                n = n.mul_div((*money).max(Fixed::ZERO), cost);
                blocked = Some(Block::Money);
            }
            if !n.is_positive() {
                continue;
            }
            *money -= to_buy(n, depot).min(*money);
            for (g, q) in &extra {
                if let Ok(k) = depot.binary_search_by_key(g, |e| e.0) {
                    depot[k].1 = (depot[k].1 - *q * n).max(Fixed::ZERO);
                }
            }
            if capped {
                cap_room.take(will, n);
            }
            if let Some(room) = room {
                *room -= n;
            }
            want -= n;
            self.enter(c, i, target, n);
        }
        c.formations
            .retain(|f| f.elements.is_positive() || f.called_up);
        blocked
    }

    /// Moves `n` elements of formation `i` into a new class of `target`.
    fn enter(&self, c: &mut CountryWar, i: usize, target: u8, n: Fixed) {
        let f = &mut c.formations[i];
        let (unit, colonial, raised) = (f.unit, f.colonial, f.raised);
        let training = (f.training).min(Fixed::from_ratio(i64::from(self.rule.training), 1000));
        let carried = take(f, n);
        // The new generation takes what it uses; the rest goes to the depot.
        let per = &self.mil.spec(unit, usize::from(target)).equipment;
        let mut kit = Vec::new();
        for (g, q) in carried {
            let uses = (per.iter().find(|(k, _)| *k == g)).map_or(Fixed::ZERO, |e| e.1 * n);
            let keep = q.min(uses);
            if keep.is_positive() {
                add_goods(&mut kit, g, keep);
            }
            if q > keep {
                add_goods(&mut c.depot, g, q - keep);
            }
        }
        let class = Class {
            weeks: class_weeks(self.mil, unit, target).min(u32::from(u16::MAX)) as u16,
            elements: n,
        };
        let same = c.formations.iter_mut().find(|f| {
            !f.refit.is_empty()
                && f.unit == unit
                && f.generation == target
                && f.colonial == colonial
                && f.raised == raised
        });
        match same {
            Some(f) => {
                settle(f);
                let total = f.elements + n;
                f.training = (f.training * f.elements + training * n) / total;
                f.elements = total;
                for (g, q) in kit {
                    add_goods(&mut f.equipment, g, q);
                }
                f.refit.push(class);
            }
            None => c.formations.push(Formation {
                unit,
                generation: target,
                elements: n,
                colonial,
                called_up: false,
                equipment: kit,
                training,
                raised,
                refit: vec![class],
            }),
        }
    }

    /// January, at sea and in the air: with the fast pace, orders this year's share of the ships
    /// and aircraft of an older generation ahead of their age. Each leaves as its replacement
    /// arrives ([`replaced`]).
    pub fn hasten(&self, c: &mut CountryWar) {
        let mil = self.mil;
        for i in 0..c.choices.len() {
            let k = &c.choices[i];
            let Some(ty) = mil.unit(&k.unit) else {
                continue;
            };
            if mil.types[usize::from(ty)].domain == Domain::Land {
                continue;
            }
            let pace = k.pace;
            let Some(target) = (k.generation)
                .or_else(|| newest_generation(mil, self.world, self.ci, ty))
                .filter(|&g| can_equip(mil, self.world, self.ci, ty, usize::from(g)))
            else {
                continue;
            };
            let on_order: Fixed = (c.queue.iter())
                .filter(|o| o.replaces && o.unit == k.unit)
                .map(|o| o.ordered - o.delivered)
                .sum();
            let older = left_of(c, ty, target);
            let base = standing(c, ty);
            let k = &mut c.choices[i];
            k.blocked = (pace == Pace::Hold && older.is_positive()).then_some(Block::Held);
            if pace != Pace::Fast || !older.is_positive() {
                k.run = None;
                continue;
            }
            let run = match k.run.take() {
                Some(r) if r.target == target && r.pace == pace => r,
                _ => Run {
                    target,
                    pace,
                    base,
                    since: self.date,
                },
            };
            let n = yearly(self.rule, run.base).min(whole(older - on_order));
            k.run = Some(run);
            if n <= 0 {
                continue;
            }
            let unit = k.unit.clone();
            c.enqueue(ForceOrder {
                id: 0,
                unit,
                generation: Some(target),
                colonial: false,
                ordered: Fixed::from_int(n),
                delivered: Fixed::ZERO,
                built: Vec::new(),
                buying: Vec::new(),
                stalled: 0,
                replaces: true,
            });
        }
    }
}

/// Elements, the last one perhaps a part, in whole ones.
fn whole(n: Fixed) -> i64 {
    (n + Fixed::from_raw(Fixed::SCALE - 1))
        .to_int_floor()
        .max(0)
}

/// The ships or aircraft a January of the fast pace replaces.
fn yearly(rule: &RefitRule, base: Fixed) -> i64 {
    whole(base / i64::from(rule.fast_years.max(1)))
}

/// `n` ships or aircraft of `generation` ordered in place of older ones arrived: as many of the
/// oldest leave.
pub(crate) fn replaced(mil: &Military, c: &mut CountryWar, ty: u16, generation: u8, n: Fixed) {
    let before = standing(c, ty);
    super::aging::retire(c, ty, n, Some(generation));
    let gone = before - standing(c, ty);
    let key = &mil.types[usize::from(ty)].key;
    if c.choice(key).is_some() {
        c.choice_mut(key).renewed += gone;
    }
}

/// The elements ordered in place of older ones of type `ty` beyond those still in service: their
/// own already retired by age, so what `war::aging` retires is on order already.
pub(crate) fn beyond_older(c: &CountryWar, ty: u16, key: &str) -> Fixed {
    let mut target = None;
    let mut pending = Fixed::ZERO;
    for o in c.queue.iter().filter(|o| o.replaces && o.unit == key) {
        target = target.max(o.generation);
        pending += o.ordered - o.delivered;
    }
    target.map_or(Fixed::ZERO, |t| {
        (pending - left_of(c, ty, t)).max(Fixed::ZERO)
    })
}

/// Whether the player's country orders again what retires of type `key`: only where it chose a
/// generation and did not hold it.
pub(crate) fn renews(c: &CountryWar, key: &str) -> bool {
    (c.choice(key)).is_some_and(|k| k.chosen && k.pace != Pace::Hold)
}

/// What the queries read besides the world.
#[derive(Clone, Copy)]
pub struct Setup<'a> {
    pub mil: &'a Military,
    pub peace: &'a PeaceRules,
    /// The treaty caps by type; `None` with their switch off.
    pub arms: Option<&'a ArmsRules>,
    pub date: Date,
}

/// The elements of a type in one generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rung {
    pub generation: u8,
    /// In service, out of the change.
    pub elements: Fixed,
    /// In a class toward this generation.
    pub refit: Fixed,
    /// Whether the government may choose it.
    pub may: Result<(), Refusal>,
}

/// A type's change: the one under way, or what a choice would bring. The command, the preview
/// and the screen read this same account.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Index in [`Military::types`].
    pub unit: u16,
    /// False while the player never chose for this type.
    pub chosen: bool,
    /// The generation asked for; `None`: always the newest.
    pub generation: Option<u8>,
    pub pace: Pace,
    /// The generation it means today; `None` while the country can equip none.
    pub target: Option<u8>,
    /// Every generation of the catalogue, the oldest first.
    pub rungs: Vec<Rung>,
    /// Elements still to enter the change.
    pub left: Fixed,
    /// Elements that enter it each week (on land) or are ordered each January (elsewhere).
    pub class: Fixed,
    /// Elements in the change at once at the most, on land; zero elsewhere.
    pub together: Fixed,
    /// Weeks to the last one ready, with the money it needs; `None` while it cannot end.
    pub weeks: Option<u32>,
    /// The equipment still to pay, at this week's prices, before what the depot gives.
    pub cost: Fixed,
    /// What stops it now.
    pub blocked: Option<Block>,
}

/// The change of type `unit` of country `ci` under `ask` (generation and pace), or the one under
/// way with `None`.
pub fn plan(
    s: Setup<'_>,
    world: &GameWorld,
    ci: usize,
    unit: u16,
    ask: Option<(Option<u8>, Pace)>,
) -> Result<Plan, Refusal> {
    let Setup { mil, peace, .. } = s;
    let rule = peace.refit.as_ref().ok_or(Refusal::Off)?;
    let c = world.war.countries.get(ci).ok_or(Refusal::Unknown)?;
    let ty = mil.types.get(usize::from(unit)).ok_or(Refusal::Unknown)?;
    let known = c.choice(&ty.key);
    let today = known.map_or((None, Pace::Normal), |k| {
        k.ask.unwrap_or((k.generation, k.pace))
    });
    let (generation, pace) = ask.unwrap_or(today);
    let may = |g| check(mil, peace, world, ci, c, unit, g);
    may(generation)?;
    let target = generation.or_else(|| newest_generation(mil, world, ci, unit));
    let rungs: Vec<Rung> = (0..ty.generations.len() as u8)
        .map(|g| {
            let of = |refit: bool| -> Fixed {
                (c.formations.iter())
                    .filter(|f| f.unit == unit && f.generation == g && !f.called_up)
                    .filter(|f| f.refit.is_empty() != refit)
                    .map(|f| f.elements)
                    .sum()
            };
            Rung {
                generation: g,
                elements: of(false),
                refit: of(true),
                may: may(Some(g)),
            }
        })
        .collect();
    let mut out = Plan {
        unit,
        chosen: known.is_some_and(|k| k.chosen),
        generation,
        pace,
        target,
        rungs,
        left: Fixed::ZERO,
        class: Fixed::ZERO,
        together: Fixed::ZERO,
        weeks: Some(0),
        cost: Fixed::ZERO,
        blocked: None,
    };
    // The classes under way end whatever is chosen.
    let last_class = (c.formations.iter())
        .filter(|f| f.unit == unit)
        .flat_map(|f| f.refit.iter().map(|k| u32::from(k.weeks)))
        .max()
        .unwrap_or(0);
    out.weeks = Some(last_class);
    let Some(target) = target else {
        return Ok(out);
    };
    out.left = left_of(c, unit, target);
    if !out.left.is_positive() {
        return Ok(out);
    }
    let base = (known.and_then(|k| k.run.as_ref()))
        .filter(|r| r.target == target && r.pace == pace)
        .map_or_else(|| standing(c, unit), |r| r.base);
    let prices = world.econ.markets.get(ci).map_or(&[][..], |m| &m.price[..]);
    let land = ty.domain == Domain::Land;
    if !prices.is_empty() {
        out.cost = (out.rungs.iter().filter(|r| r.generation < target))
            .map(|r| {
                let from = land.then_some(r.generation);
                r.elements * equipment_cost(mil, prices, unit, from, target)
            })
            .sum();
    }
    // The mobilization stops any choice; the rest of what was read last week is this choice's.
    out.blocked = (known.and_then(|k| k.blocked))
        .filter(|b| *b == Block::Mobilized || (generation, pace) == today);
    if land && out.blocked != Some(Block::TreatyCap) {
        let will = category_at(mil, unit, Some(target));
        let entering: Fixed = (out.rungs.iter())
            .filter(|r| r.generation < target && category_at(mil, unit, Some(r.generation)) != will)
            .map(|r| r.elements)
            .sum();
        let tag = world.countries.iter().nth(ci).map(|(_, s)| s.tag.as_str());
        if let (Some(arms), Some(tag)) = (s.arms, tag)
            && CapRoom::of(arms, mil, world, ci, tag, c).fits(will, entering) < entering
        {
            out.blocked = Some(Block::TreatyCap);
        }
    }
    if pace == Pace::Hold {
        (out.blocked, out.weeks) = (Some(Block::Held), None);
        return Ok(out);
    }
    if land {
        out.class = class_of(rule, mil, unit, target, pace, base).min(out.left);
        let weeks = class_weeks(mil, unit, target);
        let opened = whole(out.left / out.class).max(1) as u32;
        out.together = (out.class * i64::from(weeks)).min(out.left);
        out.weeks = Some(opened + weeks);
    } else {
        let build = peace.build_weeks(&ty.key);
        let life = peace.aging.as_ref().and_then(|a| a.life(ty.domain));
        // The oldest cohorts are the oldest generations: the last of them to retire by age.
        let mut rest = out.left;
        let by_age = (world.force_ages.of(ci as u16, unit).into_iter())
            .flat_map(|t| t.cohorts.iter())
            .find(|(_, e)| {
                rest -= *e;
                !rest.is_positive()
            })
            .zip(life)
            .map(|((year, _), life)| year + i32::from(life));
        let by_order = (pace == Pace::Fast).then(|| {
            let n = yearly(rule, base).max(1);
            out.class = Fixed::from_int(n);
            s.date.year + (whole(out.left) + n - 1).div_euclid(n) as i32
        });
        let year = match (by_order, by_age) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        // Without a choice nothing is ordered in place of what retires.
        let replaces = ask.is_some() || known.is_some_and(|k| k.chosen || k.ask.is_some());
        out.weeks = year
            .filter(|_| replaces)
            .map(|y| weeks_to_january(s.date, y) + build);
    }
    if matches!(
        out.blocked,
        Some(Block::TreatyCap | Block::Composition | Block::CannotEquip)
    ) {
        out.weeks = None;
    }
    Ok(out)
}

/// Weeks from `date` to the first week of `year`.
fn weeks_to_january(date: Date, year: i32) -> u32 {
    let gone = i64::from(date.month - 1) * 365 / 12 + i64::from(date.day);
    let days = i64::from(year - date.year) * 365 - gone;
    (days.max(0) / 7) as u32
}

#[cfg(test)]
mod tests;
