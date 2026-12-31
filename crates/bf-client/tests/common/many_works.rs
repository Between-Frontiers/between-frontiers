//! A campaign whose queue of public works is as long as a player's gets: hundreds of works, most
//! of them alike.
#![allow(dead_code)] // each test binary uses only a part

use bf_client::works_view;
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

pub const TAG: &str = "BRA";

/// How many public works are in the queue.
pub fn queued(s: &Session) -> usize {
    let w = s.world();
    let ci = w.countries.iter().position(|(_, c)| c.tag == TAG).unwrap();
    w.econ.markets[ci].queue.iter().filter(|p| p.public).count()
}

/// Brazil in February 1925, with the switches of `play` and at least `n` public works.
pub fn campaign(n: usize) -> Session {
    campaign_alike(0, n)
}

/// [`campaign`] whose queue begins with `alike` works of trade in one state.
pub fn campaign_alike(alike: usize, n: usize) -> Session {
    GameData::open_with_profile("play");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = GameData::load(&root).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 7, start, 2, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: TAG.into() });
    s.sim.run_until(Date::new(1925, 2, 2));
    for round in 0..40 {
        if queued(&s) >= n {
            break;
        }
        let v = works_view::read(
            s.world(),
            TAG,
            &data.catalogue,
            data.tree.as_deref(),
            s.clock().date,
            &data.switches,
            None,
            None,
            None,
        )
        .expect("the works");
        if round == 0 && alike > 0 {
            // Trade is not a public service: the state orders it with the factories.
            let trade = v.factories.iter().find(|b| b.building == "trade_center");
            let trade = trade.expect("the state builds trade");
            for _ in 0..alike {
                s.submit(GameCommand::AddWork {
                    tag: TAG.into(),
                    region: trade.regions[0].region,
                    kind: trade.kind,
                });
            }
        }
        let left = (n - queued(&s)).saturating_sub(if round == 0 { alike } else { 0 });
        let sites: Vec<(u32, u16)> = (v.buildable.iter().chain(v.factories.iter()))
            .flat_map(|b| b.regions.iter().map(move |r| (r.region, b.kind)))
            .collect();
        assert!(!sites.is_empty(), "no room after {round} rounds");
        for (region, kind) in sites.into_iter().take(left) {
            s.submit(GameCommand::AddWork {
                tag: TAG.into(),
                region,
                kind,
            });
        }
        let next = s.clock().date.to_days() + 1;
        s.sim.run_until(Date::from_days(next));
    }
    assert!(queued(&s) >= n, "{} works", queued(&s));
    s
}
