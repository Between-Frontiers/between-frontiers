//! A campaign of Great Britain with a contract of coal to Italy in force, and one proposed to it.
#![allow(dead_code)]

use bf_sim::econ::supply::SupplyYear;
use bf_sim::game::Session;
use bf_sim::supply_offer::{Draft, View};
use bf_sim::treaty::{
    Agreement, AgreementStatus, Clause, ClauseKind, Proposal, Side, SupplyMode, SupplyPrice,
};
use bf_sim::treaty_table::Pending;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

fn sold(good: &str, quantity: Fixed) -> Clause {
    Clause {
        kind: ClauseKind::Supply {
            good: good.into(),
            quantity,
            price: SupplyPrice::World {
                discount: Fixed::from_ratio(1, 10),
            },
            mode: SupplyMode::Firm,
        },
        giver: Side::Senior,
        receiver: Side::Junior,
        until: None,
        note: None,
    }
}

/// Great Britain sells coal to Italy, with two years behind it and the last one short; and a
/// country that is short of something Britain makes proposes to buy it. `s` is the British
/// campaign in February 1925.
pub fn selling(d: &bf_sim::data::GameData, mut s: Session) -> Session {
    let w = s.sim.world_mut();
    let id = w.treaties.sign(Agreement {
        id: 0,
        key: "coal".into(),
        side_a: vec!["GBR".into()],
        side_b: vec!["ITA".into()],
        signed: 1925,
        term_years: Some(5),
        notice_years: 0,
        kept: vec![sold("coal", Fixed::from_int(520))],
        status: AgreementStatus::InForce,
    });
    s.sim.run_until(Date::new(1925, 2, 17));
    let w = s.sim.world_mut();
    let c = (w.supply.contracts.iter_mut())
        .find(|c| c.agreement == id)
        .expect("the contract runs");
    assert!(c.sent > Fixed::ZERO, "nothing was sent");
    let year = |year, sent| SupplyYear {
        year,
        owed: Fixed::from_int(520),
        sent: Fixed::from_int(sent),
        settled: Fixed::ZERO,
    };
    c.years = vec![year(1923, 520), year(1924, 480)];
    c.late = Fixed::from_int(40);
    c.settled = Fixed::from_int(-7000);
    let rules = d.rules();
    let rules = (rules.supply_offers.as_ref())
        .and_then(|c| c.supply.clone())
        .expect("the contracts are on");
    let gbr = w.country_by_tag("GBR").unwrap().index() as u16;
    let (buyer, d) = {
        let view = View::new(w, &rules);
        let short = |good: u16| {
            let (buyer, c) = view.partners(gbr, good, true, 1).pop()?;
            let d = Draft {
                good,
                seller: gbr,
                buyer,
                quantity: c.start,
                price: SupplyPrice::World {
                    discount: Fixed::ZERO,
                },
                mode: SupplyMode::Firm,
            };
            let met = view.preview(&d)?.buyer.0.met;
            (met < Fixed::from_ratio(9, 10)).then_some((buyer, d))
        };
        (0..rules.goods.goods.len() as u16)
            .find_map(short)
            .expect("a partner is short of something")
    };
    let good = rules.goods.goods[usize::from(d.good)].key.clone();
    let mut tags = w.countries.iter().map(|(_, c)| c.tag.clone());
    let buyer = tags.nth(usize::from(buyer)).unwrap();
    drop(tags);
    let t = &mut w.treaties.table;
    t.next_id += 1;
    t.open.push(Pending {
        id: t.next_id,
        from: buyer.clone(),
        to: "GBR".into(),
        proposal: Proposal {
            side_a: vec![buyer],
            side_b: vec!["GBR".into()],
            clauses: vec![Clause {
                giver: Side::Junior,
                receiver: Side::Senior,
                ..sold(&good, d.quantity)
            }],
            term_years: Some(5),
            notice_years: 0,
        },
        sent: Date::new(1925, 2, 16),
        deadline: Date::new(1925, 3, 30),
        round: 1,
    });
    s
}
