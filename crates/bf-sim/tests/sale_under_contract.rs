//! The state sells levels of a mine whose good is promised abroad (`state_sales` with
//! `supply_contracts`): the country's fund pays the seller's treasury for the levels, the contract
//! stays as it was, the country goes on delivering and the buyer's treasury goes on settling, and
//! a save in the middle changes nothing.

use std::path::PathBuf;
use std::sync::Arc;

use bf_sim::data::GameData;
use bf_sim::econ::industry::state_builds;
use bf_sim::econ::state_sales::{Eyes, SaleRule, StateSalesMonth};
use bf_sim::game::{GameWorld, Session};
use bf_sim::records::TransferKind;
use bf_sim::supply_deal::{most, price_of};
use bf_sim::treaty::{
    Agreement, AgreementStatus, Clause, ClauseKind, Side, SupplyMode, SupplyPrice,
};
use laplace_schelling::schedule::{System, TickCtx};
use laplace_schelling::{Date, Fixed};

/// Levels the state gets in the mine on sale.
const OWN: i64 = 24;

fn day(m: u8, d: u8) -> Date {
    Date::new(1925, m, d)
}

fn data() -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load(&root).unwrap_or_else(|e| panic!("{e}"));
    d.switches.state_industry = true;
    d.switches.state_sales = true;
    d.switches.supply_contracts = true;
    d
}

/// Who sells the most of `g` abroad and who buys the most of it.
fn ends(w: &GameWorld, g: usize) -> (usize, usize) {
    let by = |sign: i64| {
        let m = w.econ.markets.iter().enumerate();
        m.max_by_key(|(_, m)| m.net_import[g] * sign).unwrap().0
    };
    (by(-1), by(1))
}

fn tag(w: &GameWorld, i: usize) -> String {
    w.countries.iter().nth(i).unwrap().1.tag.clone()
}

/// `seller` promises `buyer` `quantity` of coal a year, at twice its price in the world.
fn sign(d: &GameData, w: &mut GameWorld, (seller, buyer): (usize, usize), quantity: Fixed) {
    let coal = d.catalogue.good("coal").unwrap();
    let price = price_of(w, &d.catalogue, coal) * 2;
    let (a, b) = (tag(w, seller), tag(w, buyer));
    w.treaties.sign(Agreement {
        id: 0,
        key: "coal".into(),
        side_a: vec![a],
        side_b: vec![b],
        signed: 1925,
        term_years: Some(5),
        notice_years: 0,
        kept: vec![Clause {
            kind: ClauseKind::Supply {
                good: "coal".into(),
                quantity,
                price: SupplyPrice::Agreed { price },
                mode: SupplyMode::Firm,
            },
            giver: Side::Senior,
            receiver: Side::Junior,
            until: None,
            note: None,
        }],
        status: AgreementStatus::InForce,
    });
}

#[test]
fn selling_a_mine_under_contract_changes_its_owner_and_nothing_of_the_contract() {
    let d = data();
    let coal = d.catalogue.good("coal").unwrap();
    let rule = || {
        SaleRule::new(
            Arc::clone(&d.catalogue),
            d.rules().tree.clone(),
            &d.switches,
        )
    };
    let mut s = Session::new(d.new_world(), 1925, day(1, 1), 2, Some(d.rules()));
    s.sim.run_until(day(1, 13));
    let w = s.sim.world_mut();
    let (seller, buyer) = ends(w, usize::from(coal));
    let q = most(w, &d.catalogue, seller as u16, buyer as u16, coal) / 4;
    assert!(q > Fixed::ZERO, "there is coal to promise");
    sign(&d, w, (seller, buyer), q);
    // The Mondays 19 and 26 January.
    s.sim.run_until(day(2, 2));

    let w = s.sim.world_mut();
    let sales = rule();
    let (ri, kind) = {
        let eyes = Eyes::new(&sales, w, 1925);
        (w.econ.regions.iter().enumerate())
            .filter(|(_, r)| usize::from(r.market) == seller)
            .find_map(|(ri, r)| {
                let pi = (0..r.plants.len()).find(|&pi| {
                    let p = &r.plants[pi];
                    let b = &d.catalogue.buildings[usize::from(p.kind)];
                    b.key == "coal_mine"
                        && state_builds(b)
                        && p.levels >= 2 * OWN
                        && eyes.worth(ri, pi).price > Fixed::ZERO
                })?;
                Some((ri, r.plants[pi].kind))
            })
            .expect("a coal mine of the seller worth buying")
    };
    w.industry.add_state_level(ri, kind, OWN);
    let rich = Fixed::from_int(1_000_000_000);
    w.econ.markets[seller].pool += rich;
    w.econ.markets[buyer].treasury += rich;

    // The month's sale: the fund pays, the seller's treasury receives, and nobody else moves.
    w.state_sales.ask(seller as u16, ri as u32, kind, OWN, 0);
    let supply = w.supply.clone();
    assert_eq!(supply.contracts.len(), 1);
    assert!(supply.contracts[0].owing > Fixed::ZERO);
    let levels = w.econ.regions[ri].levels_of(kind);
    let money = |w: &GameWorld| {
        let m = &w.econ.markets;
        (m[seller].pool, m[seller].treasury, m[buyer].treasury)
    };
    let before = money(w);
    let ctx = TickCtx {
        date: day(2, 2),
        tick: 1,
        seed: 7,
        stream: 0,
    };
    let month = StateSalesMonth { rule: rule() };
    let sold = month.compute(&ctx, w);
    month.apply(&ctx, sold, w);
    let order = w.state_sales.of(ri as u32, kind).unwrap();
    assert_eq!(order.sold, 2);
    let paid = order.received;
    assert!(paid > Fixed::ZERO);
    assert_eq!(money(w), (before.0 - paid, before.1 + paid, before.2));
    assert_eq!(w.industry.state_level(ri, kind), OWN - 2);
    assert_eq!(w.econ.regions[ri].levels_of(kind), levels);
    assert_eq!(w.supply, supply, "the contract is the country's");

    // Saved with both in course, and opened again.
    let bytes = s.save("test", "sale under contract").unwrap();
    let mut back = Session::load(&bytes, 2, Some(d.rules())).unwrap();
    assert_eq!(back.world().supply, s.world().supply);
    assert_eq!(back.world().state_sales, s.world().state_sales);
    assert_eq!(back.state_hash(), s.state_hash());

    // Five weeks more, from 2 February to 2 March, in the game and in the one opened.
    for s in [&mut s, &mut back] {
        s.sim.run_until(day(3, 3));
        let w = s.world();
        let c = &w.supply.contracts[0];
        assert_eq!(
            (usize::from(c.seller), usize::from(c.buyer)),
            (seller, buyer)
        );
        // The seller's country delivers every week, whoever has the mine.
        let due = q.mul_ratio(7, 52);
        assert!(
            (c.sent - due).abs() <= Fixed::ONE + due / 100,
            "{} sent of {due}",
            c.sent
        );
        let left = w.econ.markets[seller].contracted(usize::from(coal)).left;
        assert_eq!(left, w.supply.sent[0]);
        assert!(left > Fixed::ZERO);
        // And the buyer's treasury pays the seller's, on the first Monday of each month.
        assert!(!c.unpaid && c.settled > Fixed::ZERO);
        let lines: Vec<_> = (w.records.transfers.iter())
            .filter(|t| t.kind == TransferKind::Supply)
            .collect();
        assert!(!lines.is_empty());
        assert!(
            (lines.iter()).all(|t| (usize::from(t.from), usize::from(t.to)) == (buyer, seller))
        );
        assert!(
            (w.treaties.breaches.iter()).all(|b| b.agreement != c.agreement),
            "nobody broke it"
        );
        assert!(w.industry.state_level(ri, kind) <= OWN - 2);
    }
    assert_eq!(back.state_hash(), s.state_hash());
}
