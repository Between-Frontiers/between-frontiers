//! The player's trade of the week by good and partner (`econ::trade::PartnerWeek`): it adds up to
//! what the pairs traded, and it is an output only, out of the save and of the hash.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::econ::trade::PartnerWeek;
use bf_sim::game::{GameCommand, Session, Switches};
use laplace_schelling::{Date, Fixed, hash_of};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn switches() -> Switches {
    Switches {
        trade_by_pair: true,
        ..Switches::default()
    }
}

fn session(tag: &str) -> Session {
    let d = data();
    let rules = d.rules_with(switches());
    let mut s = Session::new(d.new_world(), 1925, Date::new(1925, 1, 1), 2, Some(rules));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    s
}

#[test]
fn the_players_lines_add_up_to_what_its_pairs_traded() {
    for tag in ["GBR", "BRA"] {
        let mut s = session(tag);
        // The economy's week closes on Mondays: February 2 and 9.
        s.sim.run_until(Date::new(1925, 2, 6));
        let before = s.world().econ.trade.year.clone();
        s.sim.run_until(Date::new(1925, 2, 13));
        let t = &s.world().econ.trade;
        let n = usize::from(t.n);
        let me = s.world().player.expect("a player").index();
        let lines = t.of_player.as_deref().expect("the week's lines");
        assert_eq!(usize::from(lines.market), me);
        assert!(!lines.bought.is_empty() && !lines.sold.is_empty(), "{tag}");
        for p in 0..n {
            let sum = |of: &[(u16, u16, Fixed)]| -> Fixed {
                let with = of.iter().filter(|l| usize::from(l.1) == p);
                with.map(|l| l.2).sum()
            };
            let week = |s: usize, b: usize| t.year[s * n + b] - before[s * n + b];
            assert_eq!(sum(&lines.bought), week(p, me), "{tag} buys from {p}");
            assert_eq!(sum(&lines.sold), week(me, p), "{tag} sells to {p}");
        }
    }
}

#[test]
fn the_lines_stay_out_of_the_save_and_of_the_hash() {
    let mut s = session("BRA");
    s.sim.run_until(Date::new(1925, 2, 6));
    let mut bare = s.world().clone();
    assert!(bare.econ.trade.of_player.is_some());
    bare.econ.trade.of_player = None;
    assert_eq!(hash_of(&bare), hash_of(s.world()));

    // Opened again it is empty until the first week, and then the same as in the game not closed.
    let bytes = s.save("test", "trade").unwrap();
    let rules = data().rules_with(switches());
    let mut again = Session::load(&bytes, 2, Some(rules)).unwrap();
    assert_eq!(again.world().econ.trade.of_player, None);
    for s in [&mut s, &mut again] {
        s.sim.run_until(Date::new(1925, 2, 13));
    }
    assert!(again.world().econ.trade.of_player.is_some());
    assert_eq!(
        again.world().econ.trade.of_player,
        s.world().econ.trade.of_player
    );
    assert_eq!(again.state_hash(), s.state_hash());
}

/// What the record weighs and takes: the lines of the largest traders in a week, and the time to
/// pick them out of flows where every pair trades every good, more than there are.
#[test]
#[ignore = "a measure, run with --ignored --nocapture"]
fn the_lines_cost_little() {
    for tag in ["USA", "GBR", "BRA", "LUX"] {
        let mut s = session(tag);
        s.sim.run_until(Date::new(1925, 2, 6));
        let t = &s.world().econ.trade;
        let l = t.of_player.as_deref().expect("the week's lines");
        let line = std::mem::size_of::<(u16, u16, Fixed)>();
        let bytes = (l.bought.capacity() + l.sold.capacity()) * line;
        println!(
            "LINHAS {tag}: {} compras, {} vendas, {bytes} bytes",
            l.bought.len(),
            l.sold.len()
        );
    }
    let n = data().new_world().econ.markets.len();
    let goods = data().catalogue.goods.len();
    let flows: Vec<(usize, Fixed)> = (0..n * n).map(|p| (p, Fixed::ONE)).collect();
    let runs = 200;
    let from = std::time::Instant::now();
    for _ in 0..runs {
        let mut w = PartnerWeek::new(n / 2);
        for g in 0..goods {
            w.take(g, n, &flows);
        }
        std::hint::black_box(&w);
    }
    let each = from.elapsed().as_secs_f64() * 1e3 / f64::from(runs);
    println!("TEMPO {n} mercados × {goods} bens, todos os pares: {each:.3} ms por semana");
}
