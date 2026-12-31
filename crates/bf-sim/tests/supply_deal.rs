//! A firm supply clause in force (`supply_deal`, switch `supply_contracts`, docs/trade.pt-BR.md,
//! "Contratos de fornecimento"): what it sends in a month and what the two treasuries settle for
//! it, how it is broken, how it ends without anyone breaking it, and what may be signed.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::econ::supply::SupplyContract;
use bf_sim::game::{GameWorld, Session, Switches};
use bf_sim::records::TransferKind;
use bf_sim::supply_deal::{most, price_of, violations, week};
use bf_sim::treaty::{
    Agreement, AgreementStatus, ArmsCap, ArmsCategory, BreachCause, Clause, ClauseCatalogue,
    ClauseKind, Proposal, Side, SupplyMode, SupplyPrice,
};
use bf_sim::war::crisis::War;
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

fn day(m: u8, d: u8) -> Date {
    Date::new(1925, m, d)
}

/// The game from 1 January, with the switch.
fn session() -> Session {
    let d = data();
    let switches = Switches {
        supply_contracts: true,
        ..Switches::shipped()
    };
    let rules = d.rules_with(switches);
    Session::new(d.new_world(), 1925, day(1, 1), 2, Some(rules))
}

/// The game two weeks in: every market has a week behind it.
fn played() -> Session {
    let mut s = session();
    s.sim.run_until(day(1, 13));
    s
}

fn coal() -> u16 {
    data().catalogue.good("coal").unwrap()
}

/// Who sells the most coal abroad and who buys the most of it.
fn ends(w: &GameWorld) -> (u16, u16) {
    let g = usize::from(coal());
    let by = |sign: i64| {
        let m = w.econ.markets.iter().enumerate();
        m.max_by_key(|(_, m)| m.net_import[g] * sign).unwrap().0 as u16
    };
    (by(-1), by(1))
}

fn tag(w: &GameWorld, i: u16) -> String {
    let mut all = w.countries.iter();
    all.nth(usize::from(i)).unwrap().1.tag.clone()
}

fn clause(quantity: Fixed, price: SupplyPrice, mode: SupplyMode) -> Clause {
    Clause {
        kind: ClauseKind::Supply {
            good: "coal".into(),
            quantity,
            price,
            mode,
        },
        giver: Side::Senior,
        receiver: Side::Junior,
        until: None,
        note: None,
    }
}

/// `seller` promises `buyer` `quantity` of coal a year at `price`; the agreement's number.
fn sign(
    w: &mut GameWorld,
    (seller, buyer): (u16, u16),
    quantity: Fixed,
    price: SupplyPrice,
) -> u32 {
    let (a, b) = (tag(w, seller), tag(w, buyer));
    w.treaties.sign(Agreement {
        id: 0,
        key: "coal".into(),
        side_a: vec![a],
        side_b: vec![b],
        signed: 1925,
        term_years: Some(5),
        notice_years: 0,
        kept: vec![clause(quantity, price, SupplyMode::Firm)],
        status: AgreementStatus::InForce,
    })
}

fn contract(w: &GameWorld) -> &SupplyContract {
    assert_eq!(w.supply.contracts.len(), 1);
    &w.supply.contracts[0]
}

fn broken(w: &GameWorld, id: u32) -> Vec<(String, BreachCause)> {
    (w.treaties.breaches.iter())
        .filter(|b| b.agreement == id)
        .map(|b| (b.by.clone(), b.cause))
        .collect()
}

/// Twice what the good is worth in the world today.
fn dear(w: &GameWorld) -> SupplyPrice {
    SupplyPrice::Agreed {
        price: price_of(w, &data().catalogue, coal()) * 2,
    }
}

fn near(a: Fixed, b: Fixed) -> bool {
    (a - b).abs() <= Fixed::ONE + b.abs() / 100
}

#[test]
fn a_month_sends_its_weeks_and_the_treasuries_settle_the_difference() {
    let d = data();
    let mut s = played();
    let w = s.sim.world_mut();
    let pair = ends(w);
    let q = most(w, &d.catalogue, pair.0, pair.1, coal()) / 4;
    assert!(q > Fixed::ZERO, "there is coal to promise");
    let price = dear(w);
    let id = sign(w, pair, q, price);
    // The Mondays 19 and 26 January.
    s.sim.run_until(day(2, 2));
    let w = s.sim.world_mut();
    let c = contract(w).clone();
    assert_eq!((c.seller, c.buyer, c.quantity), (pair.0, pair.1, q));
    assert!(near(c.sent, q.mul_ratio(2, 52)), "{} of {q}", c.sent);
    assert!(c.owing > Fixed::ZERO, "dearer than the world's");
    assert_eq!(c.settled, Fixed::ZERO);
    // The first Monday of February: the buyer's treasury pays, the seller's receives.
    let (si, bi) = (usize::from(c.seller), usize::from(c.buyer));
    w.econ.markets[bi].treasury = c.owing * 3;
    let before = w.econ.markets[si].treasury;
    week(w, &d.catalogue, day(2, 2));
    let m = &w.econ.markets;
    assert_eq!(m[bi].treasury, c.owing * 2);
    assert_eq!(m[si].treasury - before, c.owing);
    let after = contract(w);
    assert_eq!((after.settled, after.owing), (c.owing, Fixed::ZERO));
    assert!(broken(w, id).is_empty());
    let line = (w.records.transfers.iter())
        .find(|t| t.kind == TransferKind::Supply)
        .expect("the payment is in the records");
    assert_eq!(
        (line.from, line.to, line.amount),
        (c.buyer, c.seller, c.owing)
    );
    // Saved and loaded, the same contract.
    let bytes = bf_sim::save_format::encode_world(w, None).unwrap();
    let back = bf_sim::save_format::decode_world(&bytes).unwrap();
    assert_eq!(back.supply, w.supply);
}

#[test]
fn a_treasury_that_cannot_pay_breaks_the_promise_once_and_the_seller_waits() {
    let d = data();
    let mut s = played();
    let w = s.sim.world_mut();
    let pair = ends(w);
    let q = most(w, &d.catalogue, pair.0, pair.1, coal()) / 4;
    let price = dear(w);
    let id = sign(w, pair, q, price);
    s.sim.run_until(day(2, 2));
    let w = s.sim.world_mut();
    let owing = contract(w).owing;
    w.econ.markets[usize::from(pair.1)].treasury = Fixed::ZERO;
    week(w, &d.catalogue, day(2, 2));
    let buyer = tag(w, pair.1);
    let unpaid = vec![(buyer, BreachCause::ServiceUnpaid)];
    assert_eq!(broken(w, id), unpaid);
    assert!(contract(w).unpaid);
    assert_eq!(w.supply.due[0].quantity, Fixed::ZERO, "nothing is sent");
    // March, still without money: the same promise is not broken twice in a year.
    w.econ.markets[usize::from(pair.1)].treasury = Fixed::ZERO;
    week(w, &d.catalogue, day(3, 2));
    assert_eq!(broken(w, id), unpaid);
    // April: it pays, and the goods leave again.
    w.econ.markets[usize::from(pair.1)].treasury = owing * 2;
    week(w, &d.catalogue, day(4, 6));
    let c = contract(w);
    assert_eq!((c.unpaid, c.owing, c.settled), (false, Fixed::ZERO, owing));
    assert!(w.supply.due[0].quantity > Fixed::ZERO);
}

#[test]
fn an_embargo_ends_the_contract_and_is_a_breach_of_who_ordered_it() {
    let d = data();
    let mut s = played();
    let w = s.sim.world_mut();
    let pair = ends(w);
    let q = most(w, &d.catalogue, pair.0, pair.1, coal()) / 4;
    let price = dear(w);
    let id = sign(w, pair, q, price);
    week(w, &d.catalogue, day(1, 19));
    assert_eq!(w.supply.contracts.len(), 1);
    w.tariffs.embargoes.push((pair.1, pair.0));
    w.tariffs.embargoes.sort_unstable();
    week(w, &d.catalogue, day(1, 26));
    assert_eq!(
        broken(w, id),
        [(tag(w, pair.1), BreachCause::Undelivered)],
        "the buyer closed the border"
    );
    assert!(w.supply.contracts.is_empty() && w.supply.due.is_empty());
    assert_eq!(w.supply.past[0].ended, Some(day(1, 26)));
    assert!(
        w.treaties
            .in_force(id)
            .is_none_or(|a| a.status != AgreementStatus::InForce)
    );
}

#[test]
fn a_war_between_the_two_ends_it_with_nothing_broken() {
    let d = data();
    let mut s = played();
    let w = s.sim.world_mut();
    let pair = ends(w);
    let q = most(w, &d.catalogue, pair.0, pair.1, coal()) / 4;
    let price = dear(w);
    let id = sign(w, pair, q, price);
    week(w, &d.catalogue, day(1, 19));
    w.war.conflicts.wars.push(War {
        id: 1,
        side_a: vec![pair.0],
        side_b: vec![pair.1],
        crisis: 1,
        demand: Proposal {
            side_a: Vec::new(),
            side_b: Vec::new(),
            clauses: Vec::new(),
            term_years: None,
            notice_years: 0,
        },
        since: (1925, 1, 20),
    });
    week(w, &d.catalogue, day(1, 26));
    assert!(broken(w, id).is_empty());
    assert!(w.supply.contracts.is_empty());
    assert_eq!(w.supply.past.len(), 1);
}

#[test]
fn the_term_ends_it_with_nothing_broken_and_a_denunciation_is_a_breach_worth_a_year() {
    let d = data();
    let mut s = played();
    let w = s.sim.world_mut();
    let pair = ends(w);
    let q = most(w, &d.catalogue, pair.0, pair.1, coal()) / 4;
    let price = dear(w);
    let id = sign(w, pair, q, price);
    week(w, &d.catalogue, day(1, 19));
    let mut term = w.clone();
    // Five years on, on time every year.
    for year in 1926..1930 {
        let c = &mut term.supply.contracts[0];
        c.sent = c.owed + c.late;
        week(&mut term, &d.catalogue, Date::new(year, 1, 12));
        assert_eq!(term.supply.contracts.len(), 1, "{year}");
    }
    week(&mut term, &d.catalogue, Date::new(1930, 1, 14));
    assert!(term.supply.contracts.is_empty());
    assert!(broken(&term, id).is_empty());
    // The buyer leaves before its time.
    let buyer = tag(w, pair.1);
    let worth = q * price_of(w, &d.catalogue, coal());
    bf_sim::treaty_table::denounce_valued(w, id, &buyer, day(1, 20), Fixed::ZERO);
    let b = &w
        .treaties
        .breaches
        .iter()
        .find(|b| b.agreement == id)
        .unwrap();
    assert_eq!((b.by.as_str(), b.cause), (&*buyer, BreachCause::Denounced));
    assert_eq!(b.harmed, [tag(w, pair.0)]);
    assert!(near(b.value, worth), "{} of {worth}", b.value);
}

#[test]
fn a_promise_beyond_what_is_made_is_not_signed() {
    let d = data();
    let s = played();
    let w = s.world();
    let pair = ends(w);
    let mut cat: ClauseCatalogue = d.clauses.clone().unwrap();
    cat.supply = d.supply_rules(&Switches {
        supply_contracts: true,
        ..Switches::shipped()
    });
    let can = most(w, &d.catalogue, pair.0, pair.1, coal());
    let world = SupplyPrice::World {
        discount: Fixed::ZERO,
    };
    let of = |clauses: Vec<Clause>| Proposal {
        side_a: vec![tag(w, pair.0)],
        side_b: vec![tag(w, pair.1)],
        clauses,
        term_years: Some(5),
        notice_years: 0,
    };
    let firm = |q| clause(q, world, SupplyMode::Firm);
    assert!(violations(w, &cat, &of(vec![firm(can)])).is_empty());
    assert_eq!(
        violations(w, &cat, &of(vec![firm(can * 2)])),
        [(0, "quantity")]
    );
    // Two clauses share the limit.
    let twice = of(vec![firm(can), firm(can / 2)]);
    assert_eq!(violations(w, &cat, &twice), [(1, "quantity")]);
    // An intention is a goal, and may be of more.
    let goal = clause(can * 2, world, SupplyMode::Intention);
    assert!(violations(w, &cat, &of(vec![goal])).is_empty());
    let free = SupplyPrice::Agreed { price: Fixed::ZERO };
    let gift = clause(can / 2, free, SupplyMode::Firm);
    assert_eq!(violations(w, &cat, &of(vec![gift])), [(0, "price")]);
    // Off, no clause of supply does anything.
    cat.supply = None;
    assert!(violations(w, &cat, &of(vec![firm(can * 2)])).is_empty());
    assert_eq!(cat.idle("supply"), Some("supply"));
}

/// A treaty that limits a country's ships closes warships to it, firm or as a goal, and nothing
/// else: Germany under Versailles.
#[test]
fn arms_a_treaty_limits_are_not_promised_to_who_is_limited() {
    let d = data();
    let mut cat: ClauseCatalogue = d.clauses.clone().unwrap();
    cat.supply = d.supply_rules(&Switches {
        supply_contracts: true,
        ..Switches::shipped()
    });
    let goods = &d.catalogue;
    let mut world = played().world().clone();
    let w = &mut world;
    let ships = goods.good("warships").unwrap();
    let n = w.econ.markets.len() as u16;
    let (seller, buyer) = (0..n)
        .flat_map(|a| (0..n).map(move |b| (a, b)))
        .find(|&(a, b)| most(w, goods, a, b, ships) > Fixed::ONE)
        .expect("a pair that could trade warships");
    let ask = |w: &GameWorld, mode| {
        let mut c = clause(
            Fixed::ONE,
            SupplyPrice::World {
                discount: Fixed::ZERO,
            },
            mode,
        );
        if let ClauseKind::Supply { good, .. } = &mut c.kind {
            *good = "warships".into();
        }
        let p = Proposal {
            side_a: vec![tag(w, seller)],
            side_b: vec![tag(w, buyer)],
            clauses: vec![c],
            term_years: Some(5),
            notice_years: 1,
        };
        violations(w, &cat, &p)
    };
    assert!(ask(w, SupplyMode::Firm).is_empty() && ask(w, SupplyMode::Intention).is_empty());
    let coal_before = most(w, goods, seller, buyer, coal());

    let (a, b) = (tag(w, seller), tag(w, buyer));
    w.treaties.sign(Agreement {
        id: 0,
        key: "limit".into(),
        side_a: vec![a],
        side_b: vec![b.clone()],
        signed: 1920,
        term_years: None,
        notice_years: 0,
        kept: vec![Clause {
            kind: ClauseKind::ArmsLimit {
                caps: vec![ArmsCap {
                    party: b,
                    category: ArmsCategory::Submarines,
                    max: 0,
                }],
            },
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        }],
        status: AgreementStatus::InForce,
    });
    assert_eq!(most(w, goods, seller, buyer, ships), Fixed::ZERO);
    assert_eq!(ask(w, SupplyMode::Firm), [(0, "quantity")]);
    assert_eq!(ask(w, SupplyMode::Intention), [(0, "quantity")]);
    assert_eq!(most(w, goods, seller, buyer, coal()), coal_before);
}
