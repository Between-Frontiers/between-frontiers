//! The lens of works in the tests: a campaign of the player's game with the lens open, a state
//! that takes the building chosen or refuses it, and what the queue holds.
#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;

use bf_client::build_lens::LensView;
use bf_client::build_orders::{BuildOrder, public_keys, run};
use bf_sim::data::GameData;
use bf_sim::econ::levers::{WorkKey, state_buildable};
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

use super::pick_case::*;

/// `tag` in March 1925 with `queue` public works, a few to each state in turn.
pub fn played(root: &Path, tag: &str, queue: usize) -> Session {
    let data = GameData::load(root).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    let ci = {
        let mut all = s.world().countries.iter();
        all.position(|(_, c)| c.tag == tag).expect("the country")
    };
    let (tree, year) = (data.tree.as_deref(), s.clock().date.year);
    let offers = state_buildable(&data.catalogue, s.world(), tree, year, ci);
    let count = |s: &Session| {
        let queue = &s.world().econ.markets[ci].queue;
        queue.iter().filter(|p| p.public).count()
    };
    let (mut done, mut turn) = (Vec::new(), 0);
    while count(&s) < queue && turn < queue * 4 {
        let (region, kinds) = &offers[turn % offers.len()];
        if let Some((kind, _)) = kinds.get(turn / offers.len() % kinds.len().max(1)) {
            let order = BuildOrder::Build {
                region: *region,
                kind: *kind,
                n: (queue - count(&s)).min(3),
                top: false,
            };
            run(&mut s, &mut done, order);
        }
        turn += 1;
    }
    s
}

/// `tag` with four public works and no other: one building in three states, the first of them paid
/// in part, then another building.
pub fn grouped(root: &Path, tag: &str) -> Session {
    let mut s = played(root, tag, 0);
    let data = GameData::load(root).expect("game data");
    let ci = {
        let mut all = s.world().countries.iter();
        all.position(|(_, c)| c.tag == tag).expect("the country")
    };
    let mut done = Vec::new();
    let clear = |s: &mut Session, but: Option<(u32, u16)>| {
        let mut keys = public_keys(s.world(), ci);
        keys.retain(|k| Some((k.region, k.kind)) != but);
        run(s, &mut Vec::new(), BuildOrder::Drop { keys });
    };
    let mut build = |s: &mut Session, region: u32, kind: u16| {
        let before = public_keys(s.world(), ci).len();
        let (n, top) = (1, false);
        let order = BuildOrder::Build {
            region,
            kind,
            n,
            top,
        };
        run(s, &mut done, order);
        public_keys(s.world(), ci).len() > before
    };
    let (tree, year) = (data.tree.as_deref(), s.clock().date.year);
    let offers = state_buildable(&data.catalogue, s.world(), tree, year, ci);
    let takes = |kind: u16| -> Vec<u32> {
        (offers.iter())
            .filter(|(_, kinds)| kinds.iter().any(|(k, _)| *k == kind))
            .map(|(region, _)| *region)
            .collect()
    };
    let kinds: std::collections::BTreeSet<u16> = (offers.iter())
        .flat_map(|(_, kinds)| kinds.iter().map(|(k, _)| *k))
        .collect();
    let first = (kinds.iter().copied())
        .max_by_key(|k| takes(*k).len())
        .expect("a building to put up");
    let regions = takes(first);
    clear(&mut s, None);
    assert!(build(&mut s, regions[0], first), "the first work refused");
    let paid = |s: &Session| {
        let queue = &s.world().econ.markets[ci].queue;
        (queue.iter())
            .find(|p| p.public && (p.region, p.kind) == (regions[0], first))
            .map(|p| p.left < p.points)
    };
    let mut to = s.clock().date;
    for _ in 0..40 {
        if paid(&s) != Some(false) {
            break;
        }
        to = Date::from_days(to.to_days() + 7);
        s.sim.run_until(to);
    }
    assert_eq!(paid(&s), Some(true), "the first work is not paid in part");
    clear(&mut s, Some((regions[0], first)));
    let mut more = 0;
    for region in &regions[1..] {
        if more < 2 && build(&mut s, *region, first) {
            more += 1;
        }
    }
    assert_eq!(more, 2, "three states do not take the building");
    let other = (kinds.iter().copied())
        .filter(|k| *k != first)
        .any(|k| takes(k).iter().any(|r| build(&mut s, *r, k)));
    assert!(other, "no other building goes up");
    s
}

/// The public works in the order shown, and how much of each is paid.
pub fn paid_works(h: &H) -> Vec<(WorkKey, f64)> {
    let works = game(h).snapshot().works.expect("the works");
    works.rows.iter().map(|r| (r.key, r.progress)).collect()
}

pub fn lens(h: &H) -> Option<Arc<LensView>> {
    game(h).snapshot().build
}

/// Public works in the queue shown.
pub fn queued(h: &H) -> usize {
    game(h).snapshot().works.map_or(0, |w| w.rows.len())
}

/// Opens the lens with `kind` chosen, and waits for its answer.
pub fn choose(h: &mut H, kind: Option<u16>) -> Arc<LensView> {
    game_mut(h).start_build(kind);
    let read = |h: &H| lens(h).is_some_and(|v| v.ask().kind == kind);
    assert!(until(h, read), "the lens did not answer");
    h.run_steps(6);
    lens(h).unwrap()
}

/// A building some state takes and another refuses, what the country lacks first; in a country of
/// one state, a building it takes.
pub fn split_kind(h: &mut H, view: &LensView) -> u16 {
    let mut kinds: Vec<_> = view.kinds.iter().filter(|k| k.closed.is_none()).collect();
    kinds.sort_by(|a, b| {
        let wanted = b.wanted().cmp(&a.wanted());
        wanted.then(b.gap.total_cmp(&a.gap))
    });
    for k in kinds {
        let seen = choose(h, Some(k.kind));
        let open = seen.places.iter().filter(|p| p.refusal.is_none()).count();
        if open > 0 && (open < seen.places.len() || seen.places.len() == 1) {
            return k.kind;
        }
    }
    panic!("every building goes up everywhere, or nowhere");
}

/// The states that take the building chosen, or those that refuse it.
pub fn states(view: &LensView, open: bool) -> Vec<u16> {
    let of = |p: &&bf_client::build_lens::PlaceLine| p.refusal.is_none() == open;
    view.places.iter().filter(of).map(|p| p.state).collect()
}
