//! Tariff preference inside a bond (switch `tariff_offers`, docs/treaties.pt-BR.md, "Preferência
//! de tarifa entre quem tem vínculo") on the real scenario: with the United Kingdom's tariff
//! raised, Canada and it sign the same margin both ways.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{ClauseCatalogue, ClauseKind, Proposal, Side, ValueTerm};
use bf_sim::treaty_table::account;
use laplace_schelling::{Date, Fixed};

const ON: &str = "negotiation,tariff_offers";

fn load(rules: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(ON))
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// A world with a year of trade behind it: Canada and the United Kingdom sell each other
/// `each_way`; the kingdom charges `british` per mille and Canada a quarter.
fn world(british: i64, each_way: i64) -> GameWorld {
    let mut w = data().new_world();
    let n = w.countries.len();
    let (gbr, can) = (index(&w, "GBR"), index(&w, "CAN"));
    w.econ.trade.fit(n);
    for (s, b) in [(gbr, can), (can, gbr)] {
        w.econ.trade.last_year[s * n + b] = Fixed::from_int(each_way);
        // What each buys elsewhere.
        let usa = index(&w, "USA");
        w.econ.trade.last_year[usa * n + b] = Fixed::from_int(each_way * 3);
    }
    w.econ.markets[gbr].laws.effects[0].tariff = Fixed::from_ratio(british, 1000);
    w.econ.markets[can].laws.effects[0].tariff = Fixed::from_ratio(250, 1000);
    w
}

fn offers(w: &GameWorld) -> Vec<bf_sim::preference::Offer> {
    let setup = data().rules().tariff_offers.expect("the switch is on");
    bf_sim::preference::offers(&setup, w)
}

fn clauses() -> std::sync::Arc<ClauseCatalogue> {
    let setup = data().rules().tariff_offers.expect("the switch is on");
    std::sync::Arc::clone(&setup.clauses)
}

fn margin_of(p: &Proposal) -> Fixed {
    match p.clauses[0].kind {
        ClauseKind::TariffPreference { margin } => margin,
        ref k => panic!("{k:?}"),
    }
}

#[test]
fn it_needs_the_table() {
    assert!(load("tariff_offers").rules().tariff_offers.is_none());
    assert!(load("negotiation").rules().tariff_offers.is_none());
}

#[test]
fn a_dominion_offers_the_same_margin_both_ways_once_both_charge() {
    let w = world(250, 1_000_000_000);
    let all = offers(&w);
    assert_eq!(all.len(), 1, "only the pair that trades: {all:?}");
    let o = &all[0];
    assert_eq!((o.from.as_str(), o.to.as_str()), ("CAN", "GBR"));
    assert_eq!(margin_of(&o.proposal), Fixed::from_ratio(12, 100));
    assert_eq!(o.proposal.clauses[0].giver, Side::All);
    assert!(!o.to_player);
    // The account shows the reason, in the trade line.
    let v = account(&w, &clauses(), &o.proposal, "GBR");
    assert!(v.term(ValueTerm::Trade) > Fixed::ZERO);
    assert_eq!(v.total, v.term(ValueTerm::Trade));
}

#[test]
fn free_trade_on_either_side_leaves_nothing_to_offer() {
    let mut w = world(20, 1_000_000_000);
    assert!(offers(&w).is_empty());
    let can = index(&w, "CAN");
    w.econ.markets[can].laws.effects[0].tariff = Fixed::from_ratio(20, 1000);
    assert!(offers(&w).is_empty());
}

/// Points of tariff set against the other are a dispute, not a rate to bargain with.
#[test]
fn who_presses_the_other_with_a_tariff_signs_no_preference() {
    let mut w = world(250, 1_000_000_000);
    let (gbr, can) = (index(&w, "GBR"), index(&w, "CAN"));
    w.tariffs.table_mut(gbr).set_partner(can as u16, Some(250));
    assert!(offers(&w).is_empty());
    w.tariffs.table_mut(gbr).set_partner(can as u16, None);
    assert_eq!(offers(&w).len(), 1);
}

#[test]
fn without_trade_between_them_there_is_no_offer() {
    assert!(offers(&world(250, 0)).is_empty());
}

#[test]
fn a_margin_given_for_nothing_is_a_loss_to_the_giver() {
    let mut w = world(250, 1_000_000_000);
    let mut p = offers(&w).remove(0).proposal;
    let gbr = index(&w, "GBR");
    // Now the giver makes at home what the margin would let in.
    w.econ.markets[gbr]
        .supply
        .iter_mut()
        .for_each(|s| *s = Fixed::from_int(1_000_000));
    p.clauses[0].giver = Side::Parties(vec!["GBR".into()]);
    p.clauses[0].receiver = Side::Parties(vec!["CAN".into()]);
    let cat = clauses();
    assert!(account(&w, &cat, &p, "GBR").total < Fixed::ZERO);
    assert!(account(&w, &cat, &p, "CAN").total > Fixed::ZERO);
}

/// From 1 to 10 January: signed between two AIs; waiting on the table for the player.
#[test]
fn january_signs_it_or_asks_the_player() {
    let run = |player: Option<&str>| {
        let start = Date::new(1926, 1, 1);
        let mut w = world(250, 1_000_000_000);
        // The law itself, which the government reads back, and the year that closes on 1 January.
        let rules = data().rules();
        let p = rules.politics.as_deref().expect("politics on");
        let law = p.law("protective_tariffs").expect("in laws.ron");
        let gbr = index(&w, "GBR");
        w.politics.laws[gbr][usize::from(p.laws[law].group)] = Some(law as u16);
        // Britain's plants are the larger, so it gains only if it sells Canada a little more.
        let n = w.countries.len();
        let can = index(&w, "CAN");
        w.econ.trade.last_year[gbr * n + can] = Fixed::from_int(1_060_000_000);
        w.econ.trade.year = w.econ.trade.last_year.clone();
        let mut s = Session::new(w, 1925, start, 2, Some(data().rules()));
        if let Some(p) = player {
            s.submit(GameCommand::ChoosePlayer { tag: p.into() });
        }
        s.sim.run_until(Date::new(1926, 1, 10));
        s
    };
    let is_margin = |k: &ClauseKind| matches!(k, ClauseKind::TariffPreference { .. });
    let signed = |s: &Session| {
        let t = &s.world().treaties;
        t.agreements
            .iter()
            .filter(|a| a.kept.iter().any(|c| is_margin(&c.kind)))
            .map(|a| (a.side_a[0].clone(), a.side_b[0].clone(), a.term_years))
            .collect::<Vec<_>>()
    };
    let ai = run(None);
    assert_eq!(signed(&ai), vec![("CAN".into(), "GBR".into(), Some(5))]);
    // One in force, none more.
    assert!(offers(ai.world()).is_empty());
    let played = run(Some("GBR"));
    assert!(signed(&played).is_empty());
    let open = &played.world().treaties.table.open;
    assert_eq!(open.len(), 1);
    assert_eq!((open[0].from.as_str(), open[0].to.as_str()), ("CAN", "GBR"));
    // The player of the dominion is asked by the overlord.
    let dominion = run(Some("CAN"));
    let open = &dominion.world().treaties.table.open;
    assert_eq!((open[0].from.as_str(), open[0].to.as_str()), ("GBR", "CAN"));
}
