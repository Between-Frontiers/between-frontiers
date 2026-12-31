//! What a supply contract changes before it is signed, what it is worth to each side, and what the
//! AI proposes (`supply_offer`, switch `supply_contracts`, docs/trade.pt-BR.md, "Contratos de
//! fornecimento").

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session, Switches};
use bf_sim::supply_deal::{most, price_of, violations};
use bf_sim::supply_offer::{Draft, SupplyRules, View, draft_of, offers};
use bf_sim::treaty::{
    Clause, ClauseCatalogue, ClauseKind, Proposal, Reputation, Side, SupplyMode, SupplyPrice,
    ValueTerm,
};
use bf_sim::treaty_table::account;
use laplace_schelling::{Date, Fixed};

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        GameData::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    })
}

/// The table, and what the state and the works ask sought abroad with the rest, as in the game.
fn switches() -> Switches {
    Switches {
        supply_contracts: true,
        negotiation: true,
        market_orders_trade: true,
        ..Switches::shipped()
    }
}

fn session() -> Session {
    let d = data();
    let rules = d.rules_with(switches());
    let start = Date::new(1925, 1, 1);
    Session::new(d.new_world(), 1925, start, 2, Some(rules))
}

/// The game after its first week, the day before the January proposals.
fn world() -> &'static GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD.get_or_init(|| {
        let mut s = session();
        s.sim.run_until(Date::new(1925, 1, 6));
        s.world().clone()
    })
}

fn rules() -> Arc<SupplyRules> {
    data().supply_rules(&switches()).unwrap()
}

fn clauses() -> Arc<ClauseCatalogue> {
    data().rules_with(switches()).supply_offers.unwrap()
}

fn tag(w: &GameWorld, i: u16) -> String {
    let mut all = w.countries.iter();
    all.nth(usize::from(i)).unwrap().1.tag.clone()
}

const WORLD_PRICE: SupplyPrice = SupplyPrice::World {
    discount: Fixed::ZERO,
};

/// Coal from who sells the most abroad to who buys the most, half of all that may be signed.
fn coal(w: &GameWorld) -> Draft {
    let good = data().catalogue.good("coal").unwrap();
    let by = |sign: i64| {
        let m = w.econ.markets.iter().enumerate();
        m.max_by_key(|(_, m)| m.net_import[usize::from(good)] * sign)
            .unwrap()
            .0 as u16
    };
    let (seller, buyer) = (by(-1), by(1));
    Draft {
        good,
        seller,
        buyer,
        quantity: most(w, &data().catalogue, seller, buyer, good) / 2,
        price: WORLD_PRICE,
        mode: SupplyMode::Firm,
    }
}

fn paper(w: &GameWorld, d: &Draft) -> Proposal {
    Proposal {
        side_a: vec![tag(w, d.seller)],
        side_b: vec![tag(w, d.buyer)],
        clauses: vec![Clause {
            kind: ClauseKind::Supply {
                good: "coal".into(),
                quantity: d.quantity,
                price: d.price,
                mode: d.mode,
            },
            giver: Side::Senior,
            receiver: Side::Junior,
            until: None,
            note: None,
        }],
        term_years: Some(5),
        notice_years: 0,
    }
}

fn near(a: Fixed, b: Fixed) -> bool {
    (a - b).abs() <= Fixed::ONE + b.abs() / 1000
}

#[test]
fn without_the_contract_the_preview_is_the_week_that_closed() {
    let (w, rules) = (world(), rules());
    let view = View::new(w, &rules);
    let mut moved = 0;
    for g in 0..data().catalogue.goods.len() {
        if !data().catalogue.goods[g].tradable {
            continue;
        }
        let d = Draft {
            good: g as u16,
            ..coal(w)
        };
        let p = view.preview(&d).unwrap();
        for (i, home) in [(d.seller, p.seller.0), (d.buyer, p.buyer.0)] {
            let m = &w.econ.markets[usize::from(i)];
            let key = &data().catalogue.goods[g].key;
            let sold = -m.net_import[g] * 52;
            assert!(near(home.sold_abroad, sold), "{key}: {home:?}, {sold}");
            assert_eq!(home.met, m.buy_ratio[g], "{key}");
            moved += usize::from(sold != Fixed::ZERO);
        }
    }
    assert!(moved > 0, "nothing was traded");
}

#[test]
fn the_contract_reaches_the_buyer_and_presses_the_sellers_home() {
    let (w, rules) = (world(), rules());
    let d = coal(w);
    let p = View::new(w, &rules).preview(&d).unwrap();
    assert!(near(p.sent, d.quantity), "{} of {}", p.sent, d.quantity);
    assert!(p.between.1 >= p.sent && p.between.1 > p.between.0, "{p:?}");
    assert!(p.buyer.1.met >= p.buyer.0.met, "{p:?}");
    assert!(p.buyer.1.price <= p.buyer.0.price, "{p:?}");
    assert!(p.seller.1.met <= p.seller.0.met, "{p:?}");
    assert!(p.seller.1.price >= p.seller.0.price, "{p:?}");
    assert_eq!(p.settled, Fixed::ZERO, "at the world price nothing is owed");
    // An intention sends nothing of its own: it only draws the buyer to the seller.
    let goal = Draft {
        mode: SupplyMode::Intention,
        ..d
    };
    let i = View::new(w, &rules).preview(&goal).unwrap();
    assert_eq!((i.sent, i.settled), (Fixed::ZERO, Fixed::ZERO));
    assert!(i.between.1 >= i.between.0, "{i:?}");
}

#[test]
fn a_price_over_the_worlds_passes_from_the_buyers_worth_to_the_sellers() {
    let (w, rules) = (world(), rules());
    let view = View::new(w, &rules);
    let d = coal(w);
    let dear = Draft {
        price: SupplyPrice::Agreed {
            price: price_of(w, &data().catalogue, d.good) * 2,
        },
        ..d
    };
    let (plain, over) = (view.yearly(&d), view.yearly(&dear));
    let paid = view.preview(&dear).unwrap().settled;
    assert!(paid > Fixed::ZERO);
    assert!(near(over.0 - plain.0, paid));
    assert!(near(plain.1 - over.1, paid));
    let goal = Draft {
        mode: SupplyMode::Intention,
        ..d
    };
    assert!(near(view.yearly(&goal).1 * 10, plain.1));
}

/// What the table offers may always be signed, and begins by what one has over and the other lacks.
#[test]
fn what_the_seller_can_promise_may_be_signed_as_it_comes() {
    let (w, rules) = (world(), rules());
    let coal = coal(w);
    let all = View::new(w, &rules).choices(coal.seller, coal.buyer);
    assert!(
        all.iter().any(|c| c.good == coal.good),
        "no coal in {all:?}"
    );
    for c in &all {
        let limit = most(w, &data().catalogue, coal.seller, coal.buyer, c.good);
        assert!(c.most <= limit && c.most.raw() % Fixed::ONE.raw() == 0);
        assert!(c.start >= Fixed::ONE && c.start <= c.most, "{c:?}");
        let mut p = paper(w, &coal);
        p.clauses[0].kind = ClauseKind::Supply {
            good: data().catalogue.goods[usize::from(c.good)].key.clone(),
            quantity: c.start,
            price: WORLD_PRICE,
            mode: SupplyMode::Firm,
        };
        let broken = violations(w, &clauses(), &p);
        assert!(broken.is_empty(), "{c:?}: {broken:?}");
    }
    let view = View::new(w, &rules);
    assert!(view.choices(coal.seller, u16::MAX).is_empty());
    // The partners of a good are those of whom the good is among the choices, the largest first.
    let mut seen = 0;
    for (who, sells) in [(coal.seller, true), (coal.buyer, false)] {
        for good in 0..data().catalogue.goods.len() as u16 {
            let found = view.partners(who, good, sells, 3);
            assert!(found.len() <= 3 && found.is_sorted_by(|a, b| a.1.start >= b.1.start));
            for (other, c) in &found {
                assert_ne!(*other, who);
                let (seller, buyer) = if sells { (who, *other) } else { (*other, who) };
                assert!(view.choices(seller, buyer).contains(c));
                seen += 1;
            }
        }
    }
    assert!(seen > 0, "nobody has over what another lacks");
}

#[test]
fn a_seller_that_broke_its_word_is_worth_less_to_the_buyer() {
    let mut w = world().clone();
    let d = coal(&w);
    let (p, cat, buyer) = (paper(&w, &d), clauses(), tag(&w, d.buyer));
    let trusted = account(&w, &cat, &p, &buyer);
    assert!(trusted.term(ValueTerm::Trade) > Fixed::ZERO);
    assert_eq!(trusted.term(ValueTerm::Trust), Fixed::ZERO);
    let half = w.econ.markets[usize::from(d.seller)].gdp_last_year / 2;
    w.treaties.reputation.insert(
        tag(&w, d.seller),
        Reputation {
            general: half,
            security: Fixed::ZERO,
        },
    );
    let doubted = account(&w, &cat, &p, &buyer);
    assert!(near(
        doubted.term(ValueTerm::Trust) * -2,
        trusted.term(ValueTerm::Trade)
    ));
    assert!(doubted.total < trusted.total);
}

#[test]
fn who_is_short_asks_once_and_both_sides_gain() {
    let (w, cat, rules) = (world(), clauses(), rules());
    let all = offers(&cat, w);
    assert!(!all.is_empty(), "no country sought a contract");
    let mut buyers = Vec::new();
    for o in &all {
        assert!(!o.to_player);
        let c = &o.proposal.clauses[0];
        let d = draft_of(w, &rules, &o.proposal, c).unwrap();
        let over = SupplyPrice::World {
            discount: Fixed::from_ratio(-1, 10),
        };
        assert_eq!((d.price, d.mode), (over, SupplyMode::Firm));
        assert_eq!(tag(w, d.buyer), o.from);
        assert!(w.econ.markets[usize::from(d.buyer)].buy_ratio[usize::from(d.good)] < Fixed::ONE);
        assert!(violations(w, &cat, &o.proposal).is_empty(), "{o:?}");
        for side in [&o.from, &o.to] {
            assert!(account(w, &cat, &o.proposal, side).total > Fixed::ZERO);
        }
        buyers.push(d.buyer);
    }
    let asked = buyers.len();
    buyers.sort_unstable();
    buyers.dedup();
    assert_eq!(buyers.len(), asked, "a country asked twice");
}

#[test]
fn the_player_is_asked_and_two_letters_a_year_at_most() {
    let mut w = world().clone();
    let cat = clauses();
    // The country most asked to sell.
    let all = offers(&cat, &w);
    let asked = |t: &str| all.iter().filter(|o| o.to == t).count();
    let most_asked = (all.iter().map(|o| o.to.clone()))
        .max_by_key(|t| asked(t))
        .unwrap();
    w.player = w.country_by_tag(&most_asked);
    let now = offers(&cat, &w);
    let letters = now.iter().filter(|o| o.to_player).count();
    assert!(letters <= 2, "{letters}");
    for o in &now {
        assert_ne!(o.from, most_asked, "the player asks for itself");
        assert_eq!(o.to_player, o.to == most_asked);
    }
    println!(
        "{most_asked}: asked by {}, {letters} letters",
        asked(&most_asked)
    );
}

#[test]
fn january_signs_them_and_the_next_week_sends() {
    let run = |player: Option<&str>| {
        let mut s = session();
        if let Some(p) = player {
            s.submit(GameCommand::ChoosePlayer { tag: p.into() });
        }
        s.sim.run_until(Date::new(1925, 1, 20));
        s
    };
    let s = run(None);
    let w = s.world();
    assert!(!w.supply.contracts.is_empty(), "none was signed");
    let sent: Fixed = w.supply.contracts.iter().map(|c| c.sent).sum();
    assert!(sent > Fixed::ZERO);
    // The same contracts, where the player is not one of the two: no letter is signed for it.
    let seller = tag(w, w.supply.contracts[0].seller);
    let p = run(Some(&seller));
    let me = p.world().country_by_tag(&seller).unwrap().index() as u16;
    let mine = |c: &&bf_sim::econ::supply::SupplyContract| c.seller == me || c.buyer == me;
    assert_eq!(p.world().supply.contracts.iter().filter(mine).count(), 0);
}

#[test]
fn without_the_table_no_one_proposes() {
    let off = Switches {
        negotiation: false,
        ..switches()
    };
    assert!(data().rules_with(off).supply_offers.is_none());
    let off = Switches {
        supply_contracts: false,
        ..switches()
    };
    assert!(data().rules_with(off).supply_offers.is_none());
}
