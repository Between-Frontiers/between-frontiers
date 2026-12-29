//! The orders of the lens of works, as the queue and its order then stand: a lot, an urgent lot,
//! what is taken back, and the works moved or taken out. None touches what was already paid, a
//! private work, or another country.

use std::path::PathBuf;

use bf_client::build_orders::{BuildOrder, Lot, public_keys, run};
use bf_sim::data::GameData;
use bf_sim::econ::levers::{WorkKey, state_buildable};
use bf_sim::econ::state::Project;
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

const TAG: &str = "FRA";

struct Played {
    s: Session,
    ci: usize,
    done: Vec<Lot>,
    /// Two buildings France may put up, each in a state with room for ten of them.
    one: (u32, u16),
    two: (u32, u16),
}

impl Played {
    fn new() -> Self {
        GameData::open_with_profile("play");
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = GameData::load(&root).expect("game data");
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(data.new_world(), 7, start, 2, Some(data.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
        s.sim.run_until(Date::new(1925, 3, 2));
        let mut all = s.world().countries.iter();
        let ci = all.position(|(_, c)| c.tag == TAG).unwrap();
        drop(all);
        let (tree, year) = (data.tree.as_deref(), s.clock().date.year);
        let offers = state_buildable(&data.catalogue, s.world(), tree, year, ci);
        let mut p = Self {
            s,
            ci,
            done: Vec::new(),
            one: (0, 0),
            two: (0, 0),
        };
        let mut roomy: Vec<(u32, u16)> = Vec::new();
        for (region, kinds) in offers {
            for (kind, _) in kinds {
                if roomy.last().is_some_and(|&(r, _)| r == region) || roomy.len() == 2 {
                    continue;
                }
                let before = p.queue().len();
                p.build((region, kind), 10, false);
                if p.queue().len() == before + 10 {
                    roomy.push((region, kind));
                }
                p.run(BuildOrder::Undo);
                assert_eq!(p.queue().len(), before, "the trial left something behind");
            }
        }
        (p.one, p.two) = (roomy[0], roomy[1]);
        p.done.clear();
        p
    }

    fn run(&mut self, order: BuildOrder) {
        run(&mut self.s, &mut self.done, order);
    }

    fn build(&mut self, (region, kind): (u32, u16), n: usize, top: bool) {
        self.run(BuildOrder::Build {
            region,
            kind,
            n,
            top,
        });
    }

    fn queue(&self) -> Vec<Project> {
        self.s.world().econ.markets[self.ci].queue.clone()
    }

    fn keys(&self) -> Vec<WorkKey> {
        public_keys(self.s.world(), self.ci)
    }

    fn order(&self) -> Option<Vec<WorkKey>> {
        let order = self.s.world().levers.order(self.ci);
        order.map(<[WorkKey]>::to_vec)
    }

    /// The queues of every other country, and the private works of this one.
    fn others(&self) -> Vec<Vec<Project>> {
        let markets = self.s.world().econ.markets.iter().enumerate();
        markets
            .map(|(i, m)| {
                let theirs = m.queue.iter().filter(|p| i != self.ci || !p.public);
                theirs.cloned().collect()
            })
            .collect()
    }
}

fn at(k: &WorkKey, place: (u32, u16)) -> bool {
    (k.region, k.kind) == place
}

#[test]
fn a_lot_goes_to_the_end_and_an_urgent_one_to_the_head() {
    let mut p = Played::new();
    let (queue, keys, others) = (p.queue(), p.keys(), p.others());
    p.build(p.one, 5, false);
    assert_eq!(p.queue()[..queue.len()], queue[..]);
    assert_eq!(p.queue().len(), queue.len() + 5);
    assert_eq!(p.order(), None, "a common lot fixes no order");
    let with_five = p.keys();
    assert_eq!(with_five[..keys.len()], keys[..]);
    p.build(p.two, 10, true);
    let now = p.keys();
    assert!(now[..10].iter().all(|k| at(k, p.two)), "{now:?}");
    assert_eq!(now[10..], with_five[..], "the others keep their order");
    assert_eq!(p.others(), others);
}

#[test]
fn undo_gives_back_the_queue_and_its_order_lot_by_lot() {
    let mut p = Played::new();
    let (queue, order) = (p.queue(), p.order());
    p.build(p.one, 5, false);
    let (queue_one, keys_one) = (p.queue(), p.keys());
    p.build(p.two, 5, true);
    p.run(BuildOrder::Undo);
    assert_eq!(p.queue(), queue_one);
    assert_eq!(p.keys(), keys_one);
    p.run(BuildOrder::Undo);
    assert_eq!((p.queue(), p.order()), (queue.clone(), order.clone()));
    // Nothing left to take back: nothing changes.
    p.run(BuildOrder::Undo);
    assert_eq!((p.queue(), p.order()), (queue, order));
}

/// The right click and the undo leave a work that has points paid where it is.
#[test]
fn what_was_paid_stays() {
    let mut p = Played::new();
    p.build(p.one, 5, true);
    let place = p.one;
    let mine = |q: &[Project], paid: bool| {
        q.iter()
            .filter(|w| w.public && (w.region, w.kind) == place && (w.left < w.points) == paid)
            .count()
    };
    // Week by week, until some of them have points and others none.
    let mut to = Date::new(1925, 3, 2);
    for _ in 0..40 {
        if mine(&p.queue(), true) > 0 {
            break;
        }
        to = Date::from_days(to.to_days() + 7);
        p.s.sim.run_until(to);
    }
    // The first ones may be paid whole by now: the ones without points come after them.
    p.build(place, 5, false);
    let (paid, unpaid) = (mine(&p.queue(), true), mine(&p.queue(), false));
    println!("paid {paid}, unpaid {unpaid}");
    assert!(paid > 0 && unpaid > 1, "nothing to tell apart");
    let others = p.others();
    let (region, kind) = place;
    p.run(BuildOrder::Unbuild { region, kind, n: 1 });
    assert_eq!(mine(&p.queue(), true), paid);
    assert_eq!(mine(&p.queue(), false), unpaid - 1);
    p.run(BuildOrder::Undo);
    assert_eq!(mine(&p.queue(), true), paid);
    assert_eq!(p.others(), others);
}

#[test]
fn works_move_together_and_none_is_lost() {
    let mut p = Played::new();
    p.build(p.one, 5, false);
    p.build(p.two, 5, false);
    let (keys, queue) = (p.keys(), p.queue());
    // The last ten: five of the first building, then five of the second.
    let from = keys.len() - 5;
    let moved = keys[from..from + 5].to_vec();
    assert!(moved.iter().all(|k| at(k, p.two)));
    let to = keys.len() - 10;
    p.run(BuildOrder::Move {
        keys: moved.clone(),
        from,
        to,
    });
    let now = p.keys();
    assert_eq!(now[to..to + 5], moved[..]);
    let mut left = now.clone();
    left.drain(to..to + 5);
    let mut before = keys.clone();
    before.drain(from..from + 5);
    assert_eq!(left, before);
    assert_eq!(p.queue(), queue, "moving takes no work and pays none");
    // Past the end: at the end.
    p.run(BuildOrder::Move {
        keys: moved.clone(),
        from: to,
        to: 10_000,
    });
    assert!(p.keys().ends_with(&moved));
    assert_eq!(p.keys().len(), keys.len());
}

#[test]
fn only_the_works_named_are_dropped() {
    let mut p = Played::new();
    p.build(p.one, 5, false);
    p.build(p.two, 5, false);
    let (queue, others) = (p.queue(), p.others());
    let key = *p.keys().iter().find(|k| at(k, p.one)).unwrap();
    p.run(BuildOrder::Drop {
        keys: vec![key, key],
    });
    let now = p.queue();
    assert_eq!(now.len(), queue.len() - 2);
    let count = |q: &[Project], place| {
        q.iter()
            .filter(|w| w.public && at(&WorkKey::of(w), place))
            .count()
    };
    assert_eq!(count(&now, p.one), count(&queue, p.one) - 2);
    assert_eq!(count(&now, p.two), count(&queue, p.two));
    assert_eq!(p.others(), others);
}
