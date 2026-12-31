//! The orders of the lens of works, as the commands the simulation has: several works at once, at
//! the end of the queue or at its head, taken back one lot after another, and moved in the queue.
//! They run beside the session, between two ticks, so each reads the queue the one before left.

use bf_sim::econ::levers::{WorkKey, order_queue};
use bf_sim::econ::state::{Market, Project};
use bf_sim::game::{GameCommand, GameWorld, Session};

/// Lots that can be taken back.
const KEPT: usize = 20;

#[derive(Clone, Debug, PartialEq)]
pub enum BuildOrder {
    /// `n` works of `kind` in `region`, as many as fit; `top`: before every other public work.
    Build {
        region: u32,
        kind: u16,
        n: usize,
        top: bool,
    },
    /// Takes the last `n` of them that have no point paid yet out of the queue.
    Unbuild { region: u32, kind: u16, n: usize },
    /// Takes back what the last lot put in the queue, where no point was paid.
    Undo,
    /// Puts these works, shown together from the place `from`, at the place `to` of the public works
    /// left without them.
    Move {
        keys: Vec<WorkKey>,
        from: usize,
        to: usize,
    },
    /// Takes these works out of the queue, whatever was paid for them.
    Drop { keys: Vec<WorkKey> },
}

/// A lot put in the queue, to be taken back.
#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    added: Vec<WorkKey>,
    /// The order of the public works before it and the one it fixed, when it fixed one.
    order: Option<(Option<Vec<WorkKey>>, Vec<WorkKey>)>,
}

/// The player's country: its tag and its index.
fn player(s: &Session) -> Option<(String, usize)> {
    let tag = s.player()?;
    let mut all = s.world().countries.iter();
    let ci = all.position(|(_, c)| c.tag == tag)?;
    Some((tag.to_owned(), ci))
}

fn queue(w: &GameWorld, ci: usize) -> &[Project] {
    w.econ.markets.get(ci).map_or(&[], |m| &m.queue)
}

/// `works` in the order the week gives the points in.
pub fn in_order(works: Vec<Project>, order: Option<&[WorkKey]>) -> Vec<Project> {
    let mut m = Market {
        queue: works,
        ..Market::empty(0)
    };
    if let Some(order) = order {
        order_queue(&mut m, order);
    }
    m.queue
}

/// The public works of country `ci`, in the order the week gives the points in.
pub fn public_keys(w: &GameWorld, ci: usize) -> Vec<WorkKey> {
    in_order(queue(w, ci).to_vec(), w.levers.order(ci))
        .iter()
        .filter(|p| p.public)
        .map(WorkKey::of)
        .collect()
}

/// `order` without the keys no work answers to any more, each as many times as there are works.
fn living(order: &[WorkKey], works: &[Project]) -> Vec<WorkKey> {
    let mut left: Vec<WorkKey> = (works.iter().filter(|p| p.public))
        .map(WorkKey::of)
        .collect();
    (order.iter().copied())
        .filter(|k| {
            let at = left.iter().position(|l| l == k);
            at.map(|i| left.swap_remove(i)).is_some()
        })
        .collect()
}

/// The order that puts `new` before the other public works; those it does not list follow.
pub fn at_the_head(new: &[WorkKey], order: Option<&[WorkKey]>, before: &[Project]) -> Vec<WorkKey> {
    let mut out = new.to_vec();
    out.extend(living(order.unwrap_or_default(), before));
    out
}

/// Runs `order`; `done` holds the lots that can be taken back.
pub fn run(s: &mut Session, done: &mut Vec<Lot>, order: BuildOrder) {
    let Some((tag, ci)) = player(s) else {
        return;
    };
    match order {
        BuildOrder::Build {
            region,
            kind,
            n,
            top,
        } => {
            let before = queue(s.world(), ci).to_vec();
            let was = s.world().levers.order(ci).map(<[WorkKey]>::to_vec);
            for _ in 0..n {
                let tag = tag.clone();
                s.submit(GameCommand::AddWork { tag, region, kind });
            }
            let added: Vec<WorkKey> = (queue(s.world(), ci).iter().skip(before.len()))
                .map(WorkKey::of)
                .collect();
            if added.is_empty() {
                return;
            }
            let order = top.then(|| {
                let now = at_the_head(&added, was.as_deref(), &before);
                set_order(s, &tag, Some(now.clone()));
                (was, now)
            });
            done.push(Lot { added, order });
            if done.len() > KEPT {
                done.remove(0);
            }
        }
        BuildOrder::Unbuild { region, kind, n } => {
            for _ in 0..n {
                let last = (queue(s.world(), ci).iter())
                    .rfind(|p| p.public && p.region == region && p.kind == kind && unpaid(p))
                    .map(WorkKey::of);
                if !last.is_some_and(|k| cancel_unpaid(s, &tag, ci, k)) {
                    break;
                }
            }
        }
        BuildOrder::Undo => {
            // A lot of which nothing is left to take back gives way to the one before it.
            while let Some(lot) = done.pop() {
                let mut taken = false;
                for k in lot.added.iter().rev() {
                    taken |= cancel_unpaid(s, &tag, ci, *k);
                }
                if let Some((before, after)) = lot.order
                    && s.world().levers.order(ci) == Some(&after[..])
                {
                    set_order(s, &tag, before);
                    taken = true;
                }
                if taken {
                    break;
                }
            }
        }
        BuildOrder::Move { keys, from, to } => {
            let mut all = public_keys(s.world(), ci);
            let mut moved = Vec::new();
            for k in &keys {
                // Works alike may stand elsewhere too: those nearest to where they were shown.
                let alike = all.iter().enumerate().filter(|(_, a)| *a == k);
                let nearest = alike.map(|(i, _)| i).min_by_key(|i| i.abs_diff(from));
                if let Some(i) = nearest {
                    moved.push(all.remove(i));
                }
            }
            if moved.is_empty() {
                return;
            }
            let to = to.min(all.len());
            all.splice(to..to, moved);
            set_order(s, &tag, Some(all));
        }
        BuildOrder::Drop { keys } => {
            for work in keys {
                let tag = tag.clone();
                s.submit(GameCommand::CancelWork { tag, work });
            }
        }
    }
}

fn unpaid(p: &Project) -> bool {
    p.lacking() == p.points
}

/// Cancels the work `key` the command would take, the last of those alike, if nothing was paid.
fn cancel_unpaid(s: &mut Session, tag: &str, ci: usize, key: WorkKey) -> bool {
    let mut alike = queue(s.world(), ci).iter().rev();
    let last = alike.find(|p| p.public && WorkKey::of(p) == key);
    let free = last.is_some_and(unpaid);
    if free {
        s.submit(GameCommand::CancelWork {
            tag: tag.to_owned(),
            work: key,
        });
    }
    free
}

fn set_order(s: &mut Session, tag: &str, order: Option<Vec<WorkKey>>) {
    s.submit(GameCommand::SetWorksOrder {
        tag: tag.to_owned(),
        order,
    });
}
