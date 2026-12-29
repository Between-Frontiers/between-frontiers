//! What the lens of works shows (`docs/ui-refinement`, "Lente de construção"): the buildings the
//! state may order, those whose good is missing first; every state of the country against the
//! building chosen; and the lot a click on one of them would put in the queue. Read beside the
//! session, never in the frame, and only what the question or the queue changed.

use std::sync::Arc;

use bf_sim::econ::Project;
use bf_sim::econ::construction::{Slow, Waiting, holders, stopped};
use bf_sim::econ::levers::WorkKey;
use bf_sim::econ::public::PublicKinds;
use bf_sim::game::{GameWorld, Rules};
use laplace_schelling::calendar::Date;

use crate::build_balance::{Balance, Country, Cover, Order, Refusal, When};
use crate::build_orders::{at_the_head, in_order};
use crate::good_situation::{Situation, Why};
use crate::works_forecast::Forecast;
use crate::works_view::WorksView;

/// What the player looks at in the lens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    /// The building chosen.
    pub kind: Option<u16>,
    /// The state asked about (map state id).
    pub state: Option<u16>,
    /// Works one click orders.
    pub lot: u8,
    /// They go before the other public works.
    pub top: bool,
}

/// Why no state takes a building now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closed {
    /// This technology first (key).
    Tech(String),
    /// No state has room, land, deposit or coast for it.
    NoRoom,
}

/// A building of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct KindLine {
    pub kind: u16,
    /// Building key.
    pub building: String,
    /// Sector (`economy::BUILDING_GROUPS` index).
    pub group: u8,
    /// Cost of one level where it is cheapest.
    pub cost: f64,
    pub closed: Option<Closed>,
    /// Key of the good it makes first; `None` when it sells nothing.
    pub good: Option<String>,
    pub situation: Situation,
    /// What is missing of it, at the base price over a year, and how many levels would make it.
    pub gap: f64,
    pub levels: f64,
    pub cover: Cover,
    /// Key of the input that goes missing when the queue would cover the gap.
    pub starved: Option<String>,
    pub held: Option<Why>,
    /// Of a good that stays in its state: how many states lack it.
    pub states_short: Option<usize>,
}

impl KindLine {
    /// The queue leaves part of what is missing.
    pub fn wanted(&self) -> bool {
        match self.states_short {
            Some(n) => n > 0,
            None => self.gap > 0.0 && matches!(self.cover, Cover::Part | Cover::Starved(_)),
        }
    }
}

/// A state of the country, against the building chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceLine {
    pub region: u32,
    /// Map state id.
    pub state: u16,
    /// Levels it has, and those in the public queue; of every building when none is chosen.
    pub has: i64,
    pub queued: u32,
    /// The first public work of the queue is one of them.
    pub first: bool,
    pub refusal: Option<Refusal>,
    /// The transport or the electricity it lacks (good key), and from when.
    pub short: Option<(When, String)>,
}

/// A good of the country the building makes or takes.
#[derive(Clone, Debug, PartialEq)]
pub struct GoodCell {
    /// Good key.
    pub good: String,
    /// The building makes it.
    pub made: bool,
    /// Left over (+) or missing (−), at the base price over a year.
    pub balance: Balance,
    /// From when it is missing, by more than nothing.
    pub short: Option<When>,
    /// What already holds the plants that make it back.
    pub held: Option<Why>,
}

/// The lot a click would order.
#[derive(Clone, Debug, PartialEq)]
pub struct LotLine {
    pub state: u16,
    /// What was asked for.
    pub lot: u8,
    pub top: bool,
    pub order: Order,
    /// The goods of the order, main one first.
    pub goods: Vec<GoodCell>,
    /// The keys of its local goods, beside `order.local`.
    pub local: Vec<String>,
    pub cost: f64,
    /// Weeks until the first and the last of them are ready.
    pub weeks: (Option<i64>, Option<i64>),
    /// Private works that get their points before the first of them.
    pub private_before: usize,
    /// Works alike are already under way: the order puts the furthest on at the head, this far
    /// done, and the new ones behind.
    pub lifts: Option<f64>,
    /// The state is held by another: nothing goes at its head.
    pub occupied: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LensView {
    ask: Ask,
    /// What the lists were read from.
    from: From,
    pub kinds: Arc<Vec<KindLine>>,
    pub places: Arc<Vec<PlaceLine>>,
    pub lot: Option<Arc<LotLine>>,
    /// Lots that can be taken back.
    pub done: usize,
}

type From = (crate::works_view::Signature, Date);

impl LensView {
    /// The question answered.
    pub fn ask(&self) -> &Ask {
        &self.ask
    }

    pub fn place(&self, state: u16) -> Option<&PlaceLine> {
        self.places.iter().find(|p| p.state == state)
    }
}

/// The first day of the week of `date`: the market moves by the week.
fn week(date: Date) -> Date {
    Date::from_days(date.to_days() - date.to_days().rem_euclid(7))
}

/// `last` is kept where neither the question nor the country changed.
#[allow(clippy::too_many_arguments)]
pub fn read(
    world: &GameWorld,
    ci: usize,
    rules: &Rules,
    date: Date,
    (works, slow): (&WorksView, Slow<'_>),
    ask: &Ask,
    done: usize,
    last: Option<&LensView>,
) -> Option<LensView> {
    let from = (works.signature, week(date));
    let last = last.filter(|l| l.from == from);
    if let Some(l) = last
        && l.ask == *ask
    {
        return Some(LensView { done, ..l.clone() });
    }
    let tree = rules.tree.as_deref();
    let cat = &rules.catalogue;
    let country = Country::read(world, ci, cat, tree, date.year, &rules.switches)?;
    let kinds = match last {
        Some(l) => Arc::clone(&l.kinds),
        None => Arc::new(kinds(world, ci, rules, works, &country)),
    };
    let places = match last.filter(|l| l.ask.kind == ask.kind) {
        Some(l) => Arc::clone(&l.places),
        None => Arc::new(places(world, ci, rules, works, &country, ask.kind)),
    };
    let at = ask.state.and_then(|s| places.iter().find(|p| p.state == s));
    let lot = ask.kind.zip(at).and_then(|(kind, p)| {
        let order = country.order(p.region, kind, usize::from(ask.lot.max(1)));
        lot(world, ci, rules, (works, slow), ask, p, order).map(Arc::new)
    });
    Some(LensView {
        ask: ask.clone(),
        from,
        kinds,
        places,
        lot,
        done,
    })
}

fn kinds(
    world: &GameWorld,
    ci: usize,
    rules: &Rules,
    works: &WorksView,
    country: &Country<'_>,
) -> Vec<KindLine> {
    let cat = &rules.catalogue;
    let public = PublicKinds::new(cat);
    let mine: Vec<u32> = (world.econ.regions.iter().enumerate())
        .filter(|(_, r)| usize::from(r.market) == ci)
        .map(|(i, _)| i as u32)
        .collect();
    let mut out: Vec<KindLine> = Vec::new();
    for (k, b) in cat.buildings.iter().enumerate() {
        if b.informal {
            continue;
        }
        let kind = k as u16;
        let offer = (works.buildable.iter().chain(works.factories.iter()))
            .find(|o| o.kind == kind)
            .and_then(|o| {
                // Of the land it holds abroad the lens says nothing.
                o.regions.iter().find(|r| mine.contains(&r.region))
            });
        let closed = match offer {
            Some(_) => None,
            None => {
                if public.category_of(k).is_none() && !rules.switches.state_industry {
                    continue;
                }
                let why = |r: &u32| country.refusal(*r, kind, 0);
                let mut whys = mine.iter().map(why).peekable();
                if whys.peek().is_none() {
                    continue;
                }
                let whys: Vec<Refusal> = whys.collect();
                if whys.contains(&Refusal::Unknown) {
                    let tech = rules.tree.as_deref().and_then(|t| {
                        let first = t.method_tech.get(k)?.iter().flatten().next()?;
                        t.techs.get(usize::from(*first))
                    });
                    match tech {
                        Some(t) => Some(Closed::Tech(t.key.clone())),
                        None => continue,
                    }
                } else if whys.iter().all(|w| *w == Refusal::NotTheirs) {
                    continue;
                } else {
                    Some(Closed::NoRoom)
                }
            }
        };
        let region = offer.map_or_else(|| mine.first().copied(), |o| Some(o.region));
        let makes = region.and_then(|r| country.makes(kind, r));
        let mut line = KindLine {
            kind,
            building: b.key.clone(),
            group: b.group_ix,
            cost: offer.map_or(0.0, |o| o.cost),
            closed,
            good: None,
            situation: Situation::Even,
            gap: 0.0,
            levels: 0.0,
            cover: Cover::Nothing,
            starved: None,
            held: None,
            states_short: None,
        };
        if let Some((g, q)) = makes {
            let f = country.figures(g);
            let gap = crate::build_balance::gap(&f);
            let good = &cat.goods[usize::from(g)];
            line.good = Some(good.key.clone());
            line.situation = f.situation();
            line.gap = gap * good.base_price.to_f64_lossy() * 52.0;
            line.levels = if q > 0.0 { gap / q } else { 0.0 };
            line.cover = country.cover(g);
            if let Cover::Starved(i) = line.cover {
                line.starved = cat.goods.get(usize::from(i)).map(|d| d.key.clone());
            }
            line.held = country.held(g);
            line.states_short = country.states_short(g);
        }
        out.push(line);
    }
    out
}

fn places(
    world: &GameWorld,
    ci: usize,
    rules: &Rules,
    works: &WorksView,
    country: &Country<'_>,
    kind: Option<u16>,
) -> Vec<PlaceLine> {
    let offer = kind.and_then(|kind| {
        (works.buildable.iter().chain(works.factories.iter())).find(|o| o.kind == kind)
    });
    let of_kind = |k: u16| kind.is_none_or(|kind| kind == k);
    let queue = world.econ.markets.get(ci).map_or(&[][..], |m| &m.queue);
    let first = works.rows.first().map(|r| r.key);
    (world.econ.regions.iter().enumerate())
        .filter(|(_, r)| usize::from(r.market) == ci)
        .map(|(i, r)| {
            let region = i as u32;
            let queued = (queue.iter())
                .filter(|p| p.public && p.region == region && of_kind(p.kind))
                .count() as u32;
            let open = offer.is_some_and(|o| o.regions.iter().any(|x| x.region == region));
            PlaceLine {
                region,
                state: r.state,
                has: match kind {
                    Some(k) => r.levels_of(k),
                    None => 0,
                },
                queued,
                first: works.ordered
                    && first.is_some_and(|k| k.region == region && of_kind(k.kind)),
                refusal: kind
                    .filter(|_| !open)
                    .map(|k| country.refusal(region, k, 0)),
                short: country.shortage(region).map(|(when, g)| {
                    let key = &rules.catalogue.goods[usize::from(g)].key;
                    (when, key.clone())
                }),
            }
        })
        .collect()
}

/// The queue with `order` in it, as the simulation would leave it, and what comes of it.
fn lot(
    world: &GameWorld,
    ci: usize,
    rules: &Rules,
    (works, slow): (&WorksView, Slow<'_>),
    ask: &Ask,
    place: &PlaceLine,
    order: Order,
) -> Option<LotLine> {
    let m = world.econ.markets.get(ci)?;
    let price = (rules.catalogue.construction)
        .and_then(|g| m.price.get(usize::from(g)))
        .map_or(0.0, |p| p.to_f64_lossy());
    let new: Vec<WorkKey> = order.works.iter().map(WorkKey::of).collect();
    let goods = &rules.catalogue.goods;
    let cell = |l: &crate::build_balance::GoodLine| {
        let good = goods.get(usize::from(l.good))?;
        let yearly = good.base_price.to_f64_lossy() * 52.0;
        Some(GoodCell {
            good: good.key.clone(),
            made: l.per_level > 0.0,
            balance: Balance {
                today: l.balance.today * yearly,
                queue: l.balance.queue * yearly,
                order: l.balance.order * yearly,
            },
            short: l.balance.short_from(l.slack),
            held: l.held.clone(),
        })
    };
    let cells = order.goods.iter().filter_map(cell).collect();
    let local = (order.local.iter())
        .filter_map(|l| goods.get(usize::from(l.good)))
        .map(|g| g.key.clone())
        .collect();
    let occupied = order.refusal == Some(Refusal::Occupied);
    let mut out = LotLine {
        state: place.state,
        lot: ask.lot,
        top: ask.top,
        cost: (order.works.iter())
            .map(|p| p.points.to_f64_lossy() * price)
            .sum(),
        weeks: (None, None),
        private_before: 0,
        lifts: None,
        occupied,
        goods: cells,
        local,
        order,
    };
    if new.is_empty() {
        return Some(out);
    }
    let fixed = world.levers.order(ci);
    let head = ask.top.then(|| at_the_head(&new, fixed, &m.queue));
    let mut queue: Vec<Project> = m.queue.clone();
    queue.extend(out.order.works.iter().cloned());
    let queue = in_order(queue, head.as_deref().or(fixed));
    let switches = &rules.switches;
    let held = (switches.occupied_works && !switches.occupier_works)
        .then(|| stopped(world))
        .flatten();
    let by = (switches.occupied_works && switches.occupier_works)
        .then(|| holders(world))
        .flatten();
    let waiting = Waiting {
        stopped: held.as_deref(),
        holders: by.as_deref().map(|h| (h, ci as u16)),
        slow,
    };
    let forecast = Forecast::of(&queue, works.trade, waiting);
    let slots: Vec<usize> = (0..queue.len()).filter(|&i| queue[i].public).collect();
    let mine: Vec<usize> = if ask.top {
        slots.into_iter().take(new.len()).collect()
    } else {
        // Works not in the order given follow it, as they came: the new ones are the last.
        let from = slots.len().saturating_sub(new.len());
        slots.into_iter().skip(from).collect()
    };
    let first = *mine.first()?;
    out.private_before = queue[..first].iter().filter(|p| !p.public).count();
    let ready = mine.iter().map(|&i| forecast.weeks[i]);
    out.weeks = (
        forecast.weeks[first],
        ready
            .collect::<Option<Vec<_>>>()
            .and_then(|w| w.into_iter().max()),
    );
    if ask.top {
        out.lifts = (mine.iter().map(|&i| &queue[i]))
            .find(|p| p.left < p.points)
            .map(|p| 1.0 - p.left.to_f64_lossy() / p.points.to_f64_lossy());
    }
    Some(out)
}
