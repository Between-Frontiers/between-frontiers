//! What the lens of works says of an order is what the simulation then does with it, with the
//! switches the player's game opens with.

use std::path::PathBuf;
use std::time::Instant;

use bf_client::build_balance::{Country, Cover, Refusal, gap};
use bf_client::works_forecast::Forecast;
use bf_sim::data::GameData;
use bf_sim::econ::construction::Waiting;
use bf_sim::econ::levers::state_buildable;
use bf_sim::game::{GameCommand, Session};
use laplace_schelling::calendar::Date;

const TAG: &str = "FRA";
const MOST: usize = 10;

fn france() -> (GameData, Session, usize) {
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
    (data, s, ci)
}

fn country<'a>(data: &'a GameData, s: &'a Session, ci: usize) -> Country<'a> {
    let (tree, year) = (data.tree.as_deref(), s.clock().date.year);
    Country::read(s.world(), ci, &data.catalogue, tree, year, &data.switches).expect("the country")
}

/// Every offer of the first states: as many works enter the queue as the order said, of the same
/// method and cost; and one that stops short says why.
#[test]
fn an_order_is_taken_as_it_said() {
    let (data, mut s, ci) = france();
    let (tree, year) = (data.tree.as_deref(), s.clock().date.year);
    let offers = state_buildable(&data.catalogue, s.world(), tree, year, ci);
    let mut short = 0;
    for (region, kinds) in offers.into_iter().take(12) {
        for (kind, _) in kinds {
            let order = country(&data, &s, ci).order(region, kind, MOST);
            let before = s.world().econ.markets[ci].queue.len();
            for _ in 0..MOST {
                s.submit(GameCommand::AddWork {
                    tag: TAG.into(),
                    region,
                    kind,
                });
            }
            let queue = &s.world().econ.markets[ci].queue;
            assert_eq!(queue[before..], order.works[..], "{region} {kind}");
            if order.works.len() < MOST {
                short += 1;
                assert!(
                    matches!(order.refusal, Some(Refusal::Full(n)) if n > 0),
                    "{region} {kind}: {:?}",
                    order.refusal
                );
            } else {
                assert_eq!(order.refusal, None);
            }
        }
    }
    println!("orders cut short: {short}");
    assert!(short > 0, "no state ran out of room");
}

/// The order moves its own good up and its inputs down, and what the queue covers is said.
#[test]
fn the_balance_follows_the_works() {
    let (data, mut s, ci) = france();
    let cat = &data.catalogue;
    let (tree, year) = (data.tree.as_deref(), s.clock().date.year);
    let offers = state_buildable(cat, s.world(), tree, year, ci);
    let c = country(&data, &s, ci);
    // The offer that needs fewest levels to make what is missing.
    let need = |region: u32, kind: u16| {
        let o = c.order(region, kind, 1);
        let g = o.goods.first().filter(|g| g.per_level > 0.0)?;
        (g.gap > 0.0 && o.cover == Cover::Part).then(|| {
            (
                ((g.gap - (g.balance.queue - g.balance.today)) / g.per_level).ceil(),
                g.good,
            )
        })
    };
    let (n, good, region, kind) = offers
        .iter()
        .flat_map(|(r, kinds)| kinds.iter().map(move |(k, _)| (*r, *k)))
        .filter_map(|(r, k)| need(r, k).map(|(n, g)| (n, g, r, k)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("something is missing in France");
    println!("{} × {n}", cat.buildings[usize::from(kind)].key);
    let order = c.order(region, kind, MOST);
    let made = &order.goods[0];
    let added = made.per_level * order.works.len() as f64;
    assert!((made.balance.order - made.balance.queue - added).abs() < 1e-6);
    for g in &order.goods[1..] {
        assert!(g.balance.order <= g.balance.queue, "{g:?}");
    }
    assert!(gap(&c.figures(good)) > 0.0);
    drop(c);
    for _ in 0..n as usize {
        s.submit(GameCommand::AddWork {
            tag: TAG.into(),
            region,
            kind,
        });
    }
    let after = country(&data, &s, ci);
    let cover = after.cover(good);
    println!("then {cover:?}");
    assert!(
        matches!(cover, Cover::Whole | Cover::Starved(_)),
        "{cover:?}"
    );
}

/// What a click costs: the order read again, and the dates with ten more works in a long queue.
#[test]
fn an_order_is_read_in_little_time() {
    let (data, mut s, ci) = france();
    let (tree, year) = (data.tree.as_deref(), s.clock().date.year);
    let offers = state_buildable(&data.catalogue, s.world(), tree, year, ci);
    let pairs: Vec<(u32, u16)> = offers
        .iter()
        .flat_map(|(r, kinds)| kinds.iter().map(move |(k, _)| (*r, *k)))
        .collect();
    for &(region, kind) in pairs.iter().cycle().take(100) {
        s.submit(GameCommand::AddWork {
            tag: TAG.into(),
            region,
            kind,
        });
    }
    let t = Instant::now();
    let c = country(&data, &s, ci);
    println!("country: {:?}", t.elapsed());
    let t = Instant::now();
    let order = c.order(pairs[0].0, pairs[0].1, MOST);
    println!("order: {:?}", t.elapsed());
    let m = &s.world().econ.markets[ci];
    let trade = bf_client::works_forecast::Trade::read(
        m,
        usize::from(data.catalogue.construction.expect("construction")),
        Waiting::default(),
        None,
    );
    let mut queue = order.works;
    queue.extend(m.queue.iter().cloned());
    let t = Instant::now();
    let dates = Forecast::of(&queue, trade, Waiting::default());
    println!("dates of {} works: {:?}", queue.len(), t.elapsed());
    assert_eq!(dates.weeks.len(), queue.len());
}
