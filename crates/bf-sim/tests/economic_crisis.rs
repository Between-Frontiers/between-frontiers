//! The economic crisis (switch `economic_crisis`, docs/confidence.pt-BR.md, "Crise econômica") on the
//! real scenario of 1925: read once a month, saved, and blind to a province that changes hands.

#[path = "common/old_war.rs"]
mod old_war;

use std::path::PathBuf;

use bf_sim::data::GameData;
use bf_sim::econ::gold::Regime;
use bf_sim::game::{GameCommand, GameWorld, Rules, Session};
use bf_sim::save_format::{
    WORLD_MAGIC, WORLD_VERSION, decode_world, encode_world, encode_world_postcard,
};
use bf_sim::slump::{Held, OpenSlump, WORKS_MILLE, WorksAccount};
use laplace_schelling::{Date, Fixed};
use old_war::before_126;

fn at(switches: &str, to: Date) -> Session {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"));
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    s.sim.run_until(to);
    s
}

#[test]
fn off_nothing_is_read_and_a_save_of_118_opens() {
    let s = at("", Date::new(1925, 2, 3));
    let w = s.world();
    assert!(w.slump.is_empty());
    // A version 118 body is this one without its last three fields: the crisis, the men disbanded
    // and the orders against a crisis, an empty list each.
    let mut bytes = before_126(w, encode_world_postcard(w, None).unwrap());
    assert_eq!(bytes.split_off(bytes.len() - 3), [0; 3]);
    let v = WORLD_MAGIC.len();
    assert_eq!(bytes[v..v + 4], WORLD_VERSION.to_le_bytes());
    bytes[v..v + 4].copy_from_slice(&118u32.to_le_bytes());
    let opened = decode_world(&bytes).unwrap();
    assert_eq!((&opened.econ, &opened.part_time), (&w.econ, &w.part_time));
    assert!(opened.slump.is_empty());
}

#[test]
fn read_each_month_saved_and_blind_to_the_borders() {
    let s = at("confidence,economic_crisis", Date::new(1925, 4, 5));
    let w = s.world();
    assert_eq!(w.slump.countries.len(), w.econ.markets.len());
    let usa = (w.countries.iter().position(|(_, c)| c.tag == "USA")).unwrap();
    let read = &w.slump.countries[usa];
    // January 1st only starts the count: February, March and April bring a month each.
    assert_eq!(read.output.len(), 3);
    assert!(read.output.iter().all(|&o| o > Fixed::ZERO));
    // The months add up to the year's account.
    let weeks = [4, 4, 5];
    let sum: Fixed = (read.output.iter().zip(weeks)).map(|(&o, n)| o * n).sum();
    let off = (sum - read.counted).abs();
    assert!(off < Fixed::ONE, "{sum:?} against {:?}", read.counted);

    let back = decode_world(&encode_world(w, None).expect("encodes")).expect("decodes");
    assert_eq!(back.slump, w.slump);

    // Half of the regions of the United States go to France: the output kept goes with the income.
    let mut w = w.clone();
    let fra = (w.countries.iter().position(|(_, c)| c.tag == "FRA")).unwrap();
    let (usa_before, fra_before) = (
        w.slump.countries[usa].output[0],
        w.slump.countries[fra].output[0],
    );
    let before = w.slump.moving(&w.econ);
    let mut moved = 0;
    for r in w.econ.regions.iter_mut() {
        if usize::from(r.market) == usa && !r.colony {
            moved += 1;
            if moved % 2 == 0 {
                r.market = fra as u16;
            }
        }
    }
    w.slump.moved(&w.econ, &before);
    let (u, f) = (&w.slump.countries[usa], &w.slump.countries[fra]);
    assert!(u.output[0] < usa_before && u.output[0] > Fixed::ZERO);
    assert!(f.output[0] > fra_before);
}

/// The world of `at` with a crisis open in the United States, `calm` months into its end.
fn in_crisis(switches: &str, to: Date, calm: u8) -> (GameWorld, usize, Rules) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"));
    let mut w = at(switches, to).world().clone();
    let usa = (w.countries.iter().position(|(_, c)| c.tag == "USA")).unwrap();
    w.slump.countries[usa].open = Some(OpenSlump {
        since: Date::new(to.year, to.month, 1),
        opened_by: [true, false, false],
        jobless: Fixed::ZERO,
        calm,
    });
    (w, usa, data.rules())
}

/// `w` run on from `from` to `to`, with the works and the hold of the taxes ordered first.
fn ordered(w: &GameWorld, rules: &Rules, from: Date, to: Date, order: (u16, bool)) -> GameWorld {
    let mut s = Session::new(w.clone(), 1925, from, 2, Some(rules.clone()));
    if order != (0, false) {
        s.submit(GameCommand::SetCrisisResponse {
            tag: "USA".into(),
            works: order.0,
            hold_taxes: order.1,
        });
    }
    s.sim.run_until(to);
    s.world().clone()
}

const RULES: &str = "confidence,economic_crisis,crisis_works";

#[test]
fn the_works_ordered_start_on_the_debt_and_stay_under_the_ceiling() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 9, 5));
    let (mut w, usa, rules) = in_crisis(RULES, from, 0);
    // Short of cash, as in a crisis: the rule starts nothing.
    w.econ.markets[usa].treasury = Fixed::ZERO;
    let without = ordered(&w, &rules, from, to, (0, false));
    let with = ordered(&w, &rules, from, to, (99, false));
    assert_eq!(with.crisis_orders.of(usa).works, WORKS_MILLE);
    let left = |w: &GameWorld| -> Fixed {
        (w.econ.markets[usa].queue.iter())
            .filter(|p| p.public)
            .map(|p| p.left)
            .sum()
    };
    let debt = |w: &GameWorld| w.econ.markets[usa].money.total_debt();
    println!(
        "left {:?} / {:?}, debt {:?} / {:?}, works {:?} / {:?}, gdp {:?}",
        left(&with),
        left(&without),
        debt(&with),
        debt(&without),
        with.econ.markets[usa].budget.works,
        without.econ.markets[usa].budget.works,
        with.econ.markets[usa].gdp_last_year,
    );
    assert!(left(&with) > left(&without));
    assert!(debt(&with) > debt(&without));
    // The month's part never passes a twelfth of the ceiling.
    let m = &w.econ.markets[usa];
    let month = m.gdp_last_year.mul_ratio(i64::from(WORKS_MILLE), 12_000);
    let room = bf_sim::econ::money::crisis_room(m, WORKS_MILLE);
    assert!(
        room > Fixed::ZERO && room <= month + Fixed::ONE,
        "{room:?} {month:?}"
    );
}

/// Leave to build is no money: put by and unused, it moves nothing in the treasury, the debt, the
/// money or the queue. No subject has weight, so that nothing begins.
#[test]
fn the_leave_put_by_is_no_money() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 9, 5));
    let (mut w, usa, rules) = in_crisis(RULES, from, 0);
    w.econ.markets[usa].budget.priority.fill(0);
    let without = ordered(&w, &rules, from, to, (0, false));
    let with = ordered(&w, &rules, from, to, (WORKS_MILLE, false));
    let a = with.crisis_orders.account(usa).unwrap();
    assert!(a.room > Fixed::ZERO && a.works.is_empty());
    assert_eq!(a.held, Held::Nothing);
    assert!(without.econ == with.econ);
}

/// Taken back and given again, the order begins from nothing: no leave is won by the trick.
#[test]
fn an_order_given_again_begins_from_nothing() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 7, 5));
    let (mut w, usa, rules) = in_crisis(RULES, from, 0);
    w.econ.markets[usa].budget.priority.fill(0);
    let room = |w: &GameWorld| w.crisis_orders.account(usa).map_or(Fixed::ZERO, |a| a.room);
    let held = ordered(&w, &rules, from, to, (WORKS_MILLE, false));
    let put_by = room(&held);
    let day = Date::new(1925, 7, 6);
    let mut off = Session::new(held, 1925, to, 2, Some(rules.clone()));
    let order = |works| GameCommand::SetCrisisResponse {
        tag: "USA".into(),
        works,
        hold_taxes: false,
    };
    off.submit(order(0));
    off.sim.run_until(day);
    assert_eq!(room(off.world()), Fixed::ZERO);
    off.submit(order(WORKS_MILLE));
    off.sim.run_until(Date::new(1925, 7, 8));
    assert_eq!(off.world().crisis_orders.of(usa).works, WORKS_MILLE);
    assert_eq!(room(off.world()), Fixed::ZERO);
    off.sim.run_until(Date::new(1925, 8, 3));
    let again = room(off.world());
    assert!(
        again > Fixed::ZERO && again < put_by,
        "{again:?} {put_by:?}"
    );
}

/// With the lenders shut, what was put by begins nothing and is gone.
#[test]
fn what_was_put_by_begins_nothing_once_the_lenders_shut() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 7, 8));
    let (mut w, usa, rules) = in_crisis(RULES, from, 0);
    let weights = w.econ.markets[usa].budget.priority;
    w.econ.markets[usa].budget.priority.fill(0);
    let mut w = ordered(&w, &rules, from, to, (WORKS_MILLE, false));
    assert!(w.crisis_orders.account(usa).unwrap().room > Fixed::ZERO);
    w.econ.markets[usa].budget.priority = weights;
    let begin = |w: &GameWorld| {
        let next = ordered(w, &rules, to, Date::new(1925, 7, 9), (0, false));
        next.crisis_orders.account(usa).unwrap().clone()
    };
    assert!(!begin(&w).works.is_empty());
    let m = &mut w.econ.markets[usa];
    // Twice the GDP: beyond the debt anybody lends on. On the day of the works, for a week of its
    // interest makes the state write part of it off, and the lenders come back.
    m.money.debt_home = m.gdp_last_year * 2;
    let a = begin(&w);
    assert_eq!((a.room, a.held), (Fixed::ZERO, Held::Lenders));
    assert!(a.works.is_empty());
}

/// On gold and under the legal cover the order begins nothing more, and what was put by is gone; the
/// works begun go on.
#[test]
fn an_order_begins_nothing_while_the_gold_is_short() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 7, 8));
    let (w, usa, rules) = in_crisis(&format!("{RULES},payments_settle,gold_standard"), from, 0);
    let mut w = ordered(&w, &rules, from, to, (WORKS_MILLE, false));
    assert_eq!(w.gold.countries[usa].regime, Regime::Gold);
    let begin = |w: &GameWorld| {
        let next = ordered(w, &rules, to, Date::new(1925, 7, 9), (0, false));
        next.crisis_orders.account(usa).unwrap().clone()
    };
    let begun = |a: &WorksAccount| a.begun.iter().sum::<Fixed>();
    let before = w.crisis_orders.account(usa).unwrap().clone();
    assert!(begun(&before) > Fixed::ZERO);
    w.gold.countries[usa].weeks_short = 0;
    let covered = begin(&w);
    assert!(begun(&covered) > begun(&before));
    assert_ne!(covered.held, Held::Gold);
    w.gold.countries[usa].weeks_short = 1;
    let short = begin(&w);
    assert_eq!((short.room, short.held), (Fixed::ZERO, Held::Gold));
    assert_eq!(begun(&short), begun(&before));
    assert!(!short.works.is_empty() && short.works.len() <= before.works.len());
    // Off the standard no cover is asked for.
    w.gold.countries[usa].regime = Regime::Float;
    assert_ne!(begin(&w).held, Held::Gold);
}

/// The works begun are the account's: not one in a subject without weight, and each paid as it goes.
#[test]
fn the_works_of_the_order_follow_the_weights_and_are_counted_as_paid() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 9, 5));
    let (mut w, usa, rules) = in_crisis(RULES, from, 0);
    w.econ.markets[usa].budget.priority = [1, 0, 1, 0, 0];
    let with = ordered(&w, &rules, from, to, (WORKS_MILLE, false));
    let a = with.crisis_orders.account(usa).unwrap();
    assert!(!a.works.is_empty());
    assert!([1, 3, 4].iter().all(|&c| a.begun[c] == Fixed::ZERO));
    // March to September: six months counted.
    assert_eq!(a.paid.len(), 6);
    let paid: Fixed = a.paid.iter().sum();
    let begun: Fixed = a.begun.iter().sum();
    assert!(paid > Fixed::ZERO && paid <= begun, "{paid:?} {begun:?}");
    let back = decode_world(&encode_world(&with, None).unwrap()).unwrap();
    assert_eq!(back.crisis_orders, with.crisis_orders);
}

#[test]
fn the_taxes_held_do_not_rise_in_january() {
    let (from, to) = (Date::new(1925, 12, 5), Date::new(1926, 1, 3));
    let (mut w, usa, rules) = in_crisis(RULES, from, 0);
    // Owing what it could not borrow, the rule raises the taxes by a tenth.
    w.econ.markets[usa].budget.interest = w.econ.markets[usa].budget.revenue_avg;
    let before = w.econ.markets[usa].budget.clone();
    let mut m = w.econ.markets[usa].clone();
    bf_sim::econ::public::yearly_taxes(&mut m, 1926, false, false);
    assert!(m.budget.adjust > before.adjust);
    bf_sim::econ::public::TaxesHeld::of(&w.econ.markets[usa]).hold(&mut m);
    assert_eq!(m.budget.adjust, before.adjust);
    assert_eq!(m.budget.tax_rates, before.tax_rates);
    let held = ordered(&w, &rules, from, to, (0, true));
    let b = &held.econ.markets[usa].budget;
    assert!(b.adjust <= before.adjust);
    assert!((b.tax_rates.iter().zip(before.tax_rates)).all(|(now, was)| *now <= was));
}

#[test]
fn the_orders_end_with_the_crisis_and_need_one() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 4, 3));
    // Eleven calm months: April 1st brings the last, if nothing lights a sign.
    let (w, usa, rules) = in_crisis(RULES, from, 11);
    let kept = ordered(&w, &rules, from, Date::new(1925, 3, 20), (20, true));
    assert_eq!(kept.crisis_orders.of(usa).works, 20);
    let back = decode_world(&encode_world(&kept, None).unwrap()).unwrap();
    assert_eq!(back.crisis_orders, kept.crisis_orders);
    let ended = ordered(&w, &rules, from, to, (20, true));
    assert!(!ended.slump.open(usa));
    assert_eq!(ended.crisis_orders.of(usa), Default::default());
    let kept = ended.crisis_orders.account(usa);
    assert!(kept.is_none_or(|a| a.room == Fixed::ZERO));
    // With no crisis open the order is not taken.
    let mut calm = w.clone();
    calm.slump.countries[usa].open = None;
    let refused = ordered(&calm, &rules, from, Date::new(1925, 3, 20), (20, true));
    assert!(refused.crisis_orders.is_empty());
}

#[test]
fn off_the_orders_do_nothing() {
    let (from, to) = (Date::new(1925, 3, 5), Date::new(1925, 6, 5));
    let (w, _, rules) = in_crisis("confidence,economic_crisis", from, 0);
    let with = ordered(&w, &rules, from, to, (20, true));
    let without = ordered(&w, &rules, from, to, (0, false));
    assert_eq!(with.econ, without.econ);
}
