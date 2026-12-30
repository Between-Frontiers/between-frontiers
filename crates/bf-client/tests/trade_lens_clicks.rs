//! The lens of trade on the map of a campaign: a click on a country opens its sheet, the
//! adjustment ordered there reaches the simulation and is undone, and an agreement goes to the
//! negotiation table filled in, sent to nobody.

#[path = "common/build_case.rs"]
mod build_case;
mod common;
#[path = "common/pick_case.rs"]
mod pick_case;

use std::sync::Arc;

use bf_client::screens::government::Tab;
use bf_client::trade_lens::LensView;
use bf_sim::data::GameData;
use common::layout::{app, root};
use egui_kittest::kittest::{NodeT, Queryable, by};
use pick_case::*;

fn lens(h: &H) -> Option<Arc<LensView>> {
    game(h).snapshot().trade_lens
}

/// Clicks the button named `label`, or whose name begins so, once it shows.
fn tap(h: &mut H, label: &str) {
    let at = |h: &H| {
        (h.query_all(by().label_contains(label)))
            .position(|n| (n.accesskit_node().label()).is_some_and(|l| l.starts_with(label)))
    };
    assert!(until(h, |h| at(h).is_some()), "no \"{label}\"");
    let nth = at(h).unwrap();
    let all = h.query_all(by().label_contains(label));
    all.into_iter().nth(nth).unwrap().click();
    h.run_steps(4);
}

/// The player's adjustment on the country `c`, in tenths of a point.
fn points(h: &H, c: usize) -> i32 {
    let v = game(h).snapshot().tariffs.expect("the tariffs");
    i32::from(v.table.points(u16::try_from(c).unwrap()))
}

#[test]
fn a_country_is_opened_and_dealt_with_on_the_map() {
    GameData::open_with_profile("play");
    let s = build_case::played(&root(), "BRA", 0);
    let user = std::env::temp_dir().join(format!("bf-trade-clicks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    open(&mut h, &user, &s, "BRA");
    game_mut(&mut h).start_trade();
    assert!(until(&mut h, |h| lens(h).is_some()), "no answer");
    h.run_steps(6);
    let seen = lens(&h).unwrap();
    assert!(seen.goods.iter().any(|g| g.balance > 0.0), "nothing over");
    assert!(
        seen.goods.iter().any(|g| g.balance < 0.0),
        "nothing lacking"
    );
    assert!(seen.countries.iter().all(|c| c.tag != "BRA"), "the player");
    assert!(seen.countries.iter().any(|c| c.exports > 0.0), "no sale");

    // France charges a tariff, trades, and is in no agreement in 1925.
    let line = seen.country("FRA").expect("France").clone();
    let state = {
        let world = h.state().shared.world.as_ref().unwrap();
        let c = &world.countries[line.country];
        world.states[c.states[0]].def.id
    };
    let at = inside(&h, state);
    click_texel(&mut h, at, egui::PointerButton::Primary);
    let open = |h: &mut H| game_mut(h).trade_lens().and_then(|l| l.country.clone());
    assert_eq!(open(&mut h).as_deref(), Some("FRA"), "the sheet");
    let read = |h: &H| lens(h).is_some_and(|v| v.ask.country.as_deref() == Some("FRA"));
    assert!(until(&mut h, read), "the offers were not weighed");

    let before = points(&h, line.country);
    tap(&mut h, "+");
    h.run_steps(2);
    assert_eq!(points(&h, line.country), before, "nothing before “Apply”");
    tap(&mut h, "Aplicar");
    let moved = |h: &H| points(h, line.country) == before + 10;
    assert!(until(&mut h, moved), "the adjustment did not arrive");
    tap(&mut h, "Desfazer");
    let back = |h: &H| points(h, line.country) == before;
    assert!(until(&mut h, back), "not undone");

    assert!(!lens(&h).unwrap().offers.is_empty(), "nothing to propose");
    tap(&mut h, "Pedir ");
    assert!(open(&mut h).is_none(), "the lens gives way to the table");
    let window = game(&h).journal_window().expect("the negotiation table");
    let (who, draft) = window.table.draft.as_ref().expect("a draft");
    assert_eq!(who, "FRA");
    assert!(!draft.clauses.is_empty(), "filled in");
    let world = lens(&h);
    assert!(
        world.is_none_or(|v| v.countries.iter().all(|c| !c.waiting)),
        "sent"
    );
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn the_table_of_partners_opens_the_lens_and_back() {
    GameData::open_with_profile("play");
    let s = build_case::played(&root(), "BRA", 0);
    let user = std::env::temp_dir().join(format!("bf-trade-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, &user, &s, "BRA");
    game_mut(&mut h).start_trade();
    assert!(until(&mut h, |h| lens(h).is_some()), "no answer");
    // A country too small for the map is found by its name.
    let small = lens(&h).unwrap().country("LUX").is_some();
    assert!(small, "Luxembourg is not listed");
    tap(&mut h, "Por parceiro");
    assert_eq!(game(&h).government_tab(), Some(Tab::Trade));
    assert!(game_mut(&mut h).trade_lens().is_none());
    tap(&mut h, "Ver e gerenciar no mapa");
    h.run_steps(2);
    assert!(game_mut(&mut h).trade_lens().is_some(), "the way back");
    let _ = std::fs::remove_dir_all(&user);
}
