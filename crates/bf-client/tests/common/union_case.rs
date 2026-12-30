//! Brazil in a customs union with the United States since September 1925, seen in March 1926: a
//! whole year of trade behind it, and the table still remembering the day.
#![allow(dead_code)]

use std::path::Path;

use bf_sim::game::Session;
use bf_sim::treaty::{Agreement, AgreementStatus, Clause, ClauseKind, Proposal, Side};
use bf_sim::treaty_table::{Closed, Outcome};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

pub const SIGNED: Date = Date {
    year: 1925,
    month: 9,
    day: 7,
};

/// Signs the union on the day the session is on.
pub fn sign(s: &mut Session, me: &str, other: &str) -> u32 {
    let date = s.clock().date;
    let kept = vec![Clause {
        kind: ClauseKind::CustomsUnion,
        giver: Side::All,
        receiver: Side::All,
        until: None,
        note: None,
    }];
    let w = s.sim.world_mut();
    let id = w.treaties.sign(Agreement {
        id: 0,
        key: "test_union".into(),
        side_a: vec![me.into()],
        side_b: vec![other.into()],
        signed: date.year,
        term_years: None,
        notice_years: 1,
        kept: kept.clone(),
        status: AgreementStatus::InForce,
    });
    let mut proposal: Proposal = bf_client::screens::treaty_table::empty(me, other);
    proposal.clauses = kept;
    w.treaties.table.closed.push(Closed {
        id: 9000,
        from: me.into(),
        to: other.into(),
        proposal,
        date,
        outcome: Outcome::Signed(id),
    });
    id
}

/// A preference of ten points each way, older than the union.
fn prefer(s: &mut Session, me: &str, other: &str) {
    let signed = s.clock().date.year;
    s.sim.world_mut().treaties.sign(Agreement {
        id: 0,
        key: "test_preference".into(),
        side_a: vec![me.into()],
        side_b: vec![other.into()],
        signed,
        term_years: None,
        notice_years: 1,
        kept: vec![Clause {
            kind: ClauseKind::TariffPreference {
                margin: Fixed::from_ratio(1, 10),
            },
            giver: Side::All,
            receiver: Side::All,
            until: None,
            note: None,
        }],
        status: AgreementStatus::InForce,
    });
}

/// The union covers a preference and an adjustment of two points, both older.
pub fn played(root: &Path) -> Session {
    let mut s = super::build_case::played(root, "BRA", 0);
    prefer(&mut s, "BRA", "USA");
    s.sim.run_until(SIGNED);
    sign(&mut s, "BRA", "USA");
    s.sim.run_until(Date::new(1926, 3, 2));
    let w = s.sim.world_mut();
    let place = |tag: &str| w.countries.iter().position(|(_, c)| c.tag == tag);
    let (me, other) = (place("BRA").unwrap(), place("USA").unwrap());
    let table = w.tariffs.countries.get_mut(me).expect("the table");
    table.set_partner(other as u16, Some(20));
    s
}
