//! The lens of works in the tests: a campaign of the player's game with the lens open, a state
//! that takes the building chosen or refuses it, and what the queue holds.
#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;

use bf_client::build_lens::LensView;
use bf_client::build_orders::{BuildOrder, run};
use bf_sim::data::GameData;
use bf_sim::econ::levers::state_buildable;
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

/// A building some state takes and another refuses, what the country lacks first.
pub fn split_kind(h: &mut H, view: &LensView) -> u16 {
    let mut kinds: Vec<_> = view.kinds.iter().filter(|k| k.closed.is_none()).collect();
    kinds.sort_by(|a, b| {
        let wanted = b.wanted().cmp(&a.wanted());
        wanted.then(b.gap.total_cmp(&a.gap))
    });
    for k in kinds {
        let seen = choose(h, Some(k.kind));
        let open = seen.places.iter().filter(|p| p.refusal.is_none()).count();
        if open > 0 && open < seen.places.len() {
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
