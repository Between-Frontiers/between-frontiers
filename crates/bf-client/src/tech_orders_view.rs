//! What the research screen and the side panel read of the technologies the state orders
//! (`Switches::tech_orders`, `bf_sim::tech_orders`): what may be asked for, the order and the public
//! programme under way, and what each technology makes without one, for the forecast the player sees
//! before signing.

use std::sync::Arc;

use bf_sim::econ::public::goods_before_orders;
use bf_sim::game::{GameWorld, Rules};
use bf_sim::research::{Stage, TechTree};
use bf_sim::tech_orders::{Forecast, Form, Means, OrdersSetup, Refusal, TechOrder};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

#[derive(Clone, Debug, PartialEq)]
pub struct OrdersView {
    pub month: (i32, u8),
    /// The month of the research still to come, which the forecasts count from.
    pub from: (i32, u8),
    pub setup: Arc<OrdersSetup>,
    /// Research points a month and output of the last year.
    pub points: Fixed,
    pub gdp: Fixed,
    /// The most an order may ask for beside the nuclear programme, in [`OrdersSetup`]'s shares.
    pub ceiling: u16,
    /// The state's purchases a year, all it may give up for an order.
    pub purchases: Fixed,
    pub techs: Vec<Line>,
    pub order: Option<Running>,
    pub programme: Option<Running>,
    /// What an order brought this month or the last.
    pub moved: Option<Moved>,
    ways: Arc<Vec<(Fixed, Fixed)>>,
    seen: Seen,
}

/// A technology as the simulation has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub may: Result<Form, Refusal>,
    pub stage: Stage,
    pub progress: Fixed,
    /// See [`Means::alone`] and [`Means::later`].
    pub alone: Fixed,
    pub later: Fixed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Running {
    pub tech: u16,
    pub share: u16,
    pub priority: bool,
    pub since: (i32, u8),
    pub spent: Fixed,
    /// In hand for the next research ([`Means::saved`], [`Means::carry`]).
    pub saved: Fixed,
    pub carry: u32,
    /// The stage it was at when read.
    pub stage: Stage,
}

/// An ordered technology that reached another stage: only who watched it change knows.
#[derive(Clone, Debug, PartialEq)]
pub struct Moved {
    pub tech: u16,
    pub stage: Stage,
    pub form: Form,
    pub spent: Fixed,
    /// The month it changed in.
    pub month: (i32, u8),
}

/// What, changed, asks for another reading before the month ends: who plays, the research done, the
/// orders and the stage of what they ask for, the nuclear programme, and the goal.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    country: usize,
    from: (i32, u8),
    orders: Vec<(u16, u16, bool, Stage)>,
    nuclear: Option<u16>,
    focus: Option<u16>,
}

impl Seen {
    fn of(w: &GameWorld, date: Date, c: usize) -> Self {
        let theirs = |o: &&TechOrder| usize::from(o.country) == c;
        let row = |o: &TechOrder| (o.tech, o.share, o.priority, stage(w, c, o.tech));
        Self {
            country: c,
            from: next_research(date),
            orders: w.tech_orders.rows.iter().filter(theirs).map(row).collect(),
            nuclear: w.war.nuclear.of(c as u16).map(|p| p.share),
            focus: w.research.focus.get(c).copied().flatten(),
        }
    }
}

fn stage(w: &GameWorld, c: usize, t: u16) -> Stage {
    let stages = w.research.stage.get(c);
    stages
        .and_then(|s| s.get(usize::from(t)))
        .copied()
        .unwrap_or_default()
}

/// The day of the month the research is made (`bf_sim::research_system::Research`).
const RESEARCH_DAY: u8 = 22;

/// The month of the next research: a date is the morning of a day still to run.
fn next_research(date: Date) -> (i32, u8) {
    if date.day <= RESEARCH_DAY {
        (date.year, date.month)
    } else {
        later((date.year, date.month), 1)
    }
}

/// `n` months after.
fn later((y, m): (i32, u8), n: i32) -> (i32, u8) {
    let m = y * 12 + i32::from(m) - 1 + n;
    (m.div_euclid(12), (m.rem_euclid(12) + 1) as u8)
}

/// Months from the first to the second.
pub fn months((y0, m0): (i32, u8), (y1, m1): (i32, u8)) -> i32 {
    (y1 - y0) * 12 + i32::from(m1) - i32::from(m0)
}

/// Read again on a new month, after its research and when one of the orders changed; what an order
/// spent follows it every week. `None` with the rule off.
pub fn read(
    w: &GameWorld,
    rules: &Rules,
    date: Date,
    c: usize,
    last: &Option<Arc<OrdersView>>,
) -> Option<Arc<OrdersView>> {
    let setup = rules.tech_orders.as_ref()?;
    let tree = rules.tree.as_ref()?;
    let month = (date.year, date.month);
    let seen = Seen::of(w, date, c);
    let running = |form: Form| {
        w.tech_orders.of(c, form).map(|o| Running {
            tech: o.tech,
            share: o.share,
            priority: o.priority,
            since: (o.since.0, o.since.1),
            spent: o.spent,
            saved: o.month,
            carry: o.carry,
            stage: stage(w, c, o.tech),
        })
    };
    let (order, programme) = (running(Form::Order), running(Form::Programme));
    let last = last.as_ref().filter(|l| l.seen.country == c);
    if let Some(l) = last
        && l.month == month
        && l.seen == seen
    {
        if l.order == order && l.programme == programme {
            return Some(Arc::clone(l));
        }
        return Some(Arc::new(OrdersView {
            order,
            programme,
            ..OrdersView::clone(l)
        }));
    }
    // What comes without an order takes a month of the whole world's research to read: once a month,
    // after the one of this month, and again when a stage changed.
    let ways = match last {
        Some(l)
            if l.month == month && l.seen.from == seen.from && moved(l, w, c, month).is_none() =>
        {
            Arc::clone(&l.ways)
        }
        _ => Arc::new(rules.research()?.alone_all(date, w, c)),
    };
    let m = w.econ.markets.get(c)?;
    let zero = (Fixed::ZERO, Fixed::ZERO);
    let techs = (0..tree.techs.len())
        .map(|t| {
            let (alone, later) = ways.get(t).copied().unwrap_or(zero);
            Line {
                may: setup.may(w, tree, c, t),
                stage: stage(w, c, t as u16),
                progress: w.research.progress[c][t],
                alone,
                later,
            }
        })
        .collect();
    let whole = TechOrder {
        country: c as u16,
        share: u16::MAX,
        ..Default::default()
    };
    Some(Arc::new(OrdersView {
        month,
        from: seen.from,
        setup: Arc::clone(setup),
        points: w.research.points.get(c).copied().unwrap_or(Fixed::ZERO),
        gdp: m.gdp_last_year.max(Fixed::ZERO),
        ceiling: setup.share(w, &whole),
        purchases: goods_before_orders(m).max(Fixed::ZERO) * 52,
        techs,
        order,
        programme,
        moved: last.and_then(|l| {
            moved(l, w, c, month)
                .filter(|x| seen_to_move(tree, l, x))
                .or_else(|| (l.moved.clone()).filter(|x| (0..2).contains(&months(x.month, month))))
        }),
        ways,
        seen,
    }))
}

/// Which of the orders of `last` reached another stage since.
fn moved(last: &OrdersView, w: &GameWorld, c: usize, month: (i32, u8)) -> Option<Moved> {
    let both = [
        (&last.order, Form::Order),
        (&last.programme, Form::Programme),
    ];
    both.into_iter().find_map(|(was, form)| {
        let was = was.as_ref()?;
        let now = stage(w, c, was.tech);
        (now > was.stage).then(|| Moved {
            tech: was.tech,
            stage: now,
            form,
            // The last reading of it, while the simulation still keeps it the newest.
            spent: (w.tech_orders.of(c, form))
                .filter(|o| o.tech == was.tech)
                .map_or(was.spent, |o| o.spent),
            month,
        })
    })
}

/// Whether the screens tell the two stages apart: a prototype of what is taught is one more part of
/// the way out of the idea ([`bf_sim::research::Tech::shown`]).
fn seen_to_move(tree: &TechTree, last: &OrdersView, m: &Moved) -> bool {
    let tech = &tree.techs[usize::from(m.tech)];
    let shown = |stage| tech.shown(stage, Fixed::ZERO).0;
    let was = [&last.order, &last.programme]
        .into_iter()
        .flatten()
        .find(|o| o.tech == m.tech);
    was.is_none_or(|was| shown(was.stage) != shown(m.stage))
}

impl OrdersView {
    /// Stage and progress of `t` as the screens tell them.
    pub fn shown(&self, tree: &TechTree, t: usize) -> (Stage, Fixed) {
        let line = &self.techs[t];
        tree.techs[t].shown(line.stage, line.progress)
    }

    /// How an order of `t` with `share` and `priority` would go from today.
    pub fn forecast(&self, tree: &TechTree, t: usize, share: u16, priority: bool) -> Forecast {
        let line = &self.techs[t];
        // Another technology starts with nothing in hand.
        let (saved, carry) = (self.order.as_ref())
            .filter(|o| usize::from(o.tech) == t)
            .map_or((Fixed::ZERO, 0), |o| (o.saved, o.carry));
        let means = Means {
            points: self.points,
            gdp: self.gdp,
            share,
            priority,
            alone: line.alone,
            later: line.later,
            saved,
            carry,
        };
        let from = (line.stage, line.progress);
        self.setup.forecast(tree, t, from, self.from, means)
    }

    /// The share an order starts from: the least with which the money is not what holds it, no more
    /// than half a percent of GDP until the player says so.
    pub fn first_share(&self, tree: &TechTree, t: usize) -> u16 {
        use bf_sim::tech_orders::Limit;
        let most = self.ceiling.min(FIRST_MOST);
        (1..=most / STEP)
            .map(|k| k * STEP)
            .find(|&s| self.forecast(tree, t, s, false).limit != Some(Limit::Money))
            .unwrap_or(most)
    }

    /// What `share` comes to in a year.
    pub fn yearly(&self, share: u16) -> f64 {
        self.gdp.to_f64_lossy() * f64::from(share) / SHARE_UNIT
    }

    /// When a practice reaches its next stage at today's pace.
    pub fn at_this_pace(&self, t: usize) -> Option<(i32, u8)> {
        let l = &self.techs[t];
        let left = (Fixed::ONE - l.progress).to_f64_lossy();
        let pace = l.alone.to_f64_lossy();
        let n = (left / pace).ceil();
        // The first of them is the research of `from`.
        (pace > 0.0 && n < 900.0).then(|| later(self.from, n as i32 - 1))
    }
}

/// What − and + move an order's share by, and the least it may be: a hundredth of a percent of GDP.
pub const STEP: u16 = bf_sim::tech_orders::LEAST_SHARE;
const FIRST_MOST: u16 = 500;
/// Shares are in hundredths of a thousandth of GDP.
pub const SHARE_UNIT: f64 = 100_000.0;
