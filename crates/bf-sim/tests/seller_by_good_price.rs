//! The seller chosen by the price of the good (`econ::good_choice`, docs/trade.pt-BR.md, section
//! 18a; switch `seller_by_good_price`): off, nothing is kept; on, the habit is kept and saved, and
//! a tariff fixed on one good stays out of the choice for the rest of its group.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session, Switches};
use bf_sim::save_format::{decode_world, encode_world};
use laplace_schelling::Date;
use laplace_schelling::hash::hash_of;

const BASE: &str = "trade_by_pair,trade_gross,customs_duties";
const ON: &str = ",seller_by_good_price";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| GameData::load(&root()).unwrap())
}

/// The world on `until`, with the British tariff on textiles at 100 % from the first day or not.
fn play(more: &str, tariff: bool, until: Date) -> Session {
    let d = data();
    let switches = Switches::shipped().with(&format!("{BASE}{more}")).unwrap();
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules_with(switches)));
    if tariff {
        s.submit(GameCommand::SetGoodsTariff {
            tag: "GBR".into(),
            goods: vec![d.catalogue.good("textiles").unwrap()],
            per_mille: Some(1000),
        });
    }
    s.sim.run_until(until);
    s
}

/// Britain's preferences after the first month's reckoning, one row by group.
fn british(s: &Session) -> Vec<Vec<(u16, u16)>> {
    let w = s.world();
    let gbr = (w.countries.iter())
        .position(|(_, c)| c.tag == "GBR")
        .unwrap();
    let groups = bf_sim::economy::BUILDING_GROUPS.len();
    w.econ.trade.pref[gbr * groups..(gbr + 1) * groups].to_vec()
}

#[test]
fn off_nothing_is_kept_and_on_the_habit_is_kept_and_saved() {
    let until = Date::new(1925, 3, 9);
    let off = play("", false, until);
    assert!(off.world().econ.trade.good_prices.is_empty());
    let on = play(ON, false, until);
    let w = on.world();
    assert!(
        (w.econ.trade.good_prices.iter().flatten()).any(|r| *r != 0 && *r != 1000),
        "no good is off the mean of its group"
    );
    assert_ne!(off.state_hash(), on.state_hash());
    let back = decode_world(&encode_world(w, None).unwrap()).unwrap();
    assert_eq!(hash_of(w), hash_of(&back));
}

#[test]
fn a_tariff_on_one_good_stays_out_of_the_rest_of_its_group() {
    let until = Date::new(1925, 1, 9);
    let rows = |more: &str, tariff: bool| british(&play(more, tariff, until));
    assert_ne!(
        rows("", false),
        rows("", true),
        "off, it moves the group's mean"
    );
    assert_eq!(rows(ON, false), rows(ON, true));
    let on = play(ON, true, until);
    let felt = &on.world().exchange.arrival.felt;
    assert!(
        felt.iter().any(|l| !l.is_empty()),
        "the good's own tariff is felt"
    );
}
