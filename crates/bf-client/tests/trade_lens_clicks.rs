//! The lens of trade on the map of a campaign: a click on a country opens its sheet, the
//! adjustment ordered there reaches the simulation and is undone, and an agreement goes to the
//! negotiation table filled in, sent to nobody.

#[path = "common/build_case.rs"]
mod build_case;
mod common;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/union_case.rs"]
mod union_case;

use std::sync::Arc;

use bf_client::screens::government::Tab;
use bf_client::screens::journal::AGREEMENTS;
use bf_client::trade_lens::LensView;
use bf_sim::data::GameData;
use common::layout::{app, nodes, root};
use egui_kittest::kittest::{NodeT, Queryable, by};
use pick_case::*;

fn lens(h: &H) -> Option<Arc<LensView>> {
    game(h).snapshot().trade_lens
}

/// Clicks the button named `label`, or whose name begins so, once it shows.
fn tap(h: &mut H, label: &str) {
    // The whole name first: the country's figures begin with a sign too.
    let at = |h: &H| {
        let mut starts = None;
        for (i, n) in h.query_all(by().label_contains(label)).enumerate() {
            match n.accesskit_node().label() {
                Some(l) if l == label => return Some(i),
                Some(l) if l.starts_with(label) => starts = starts.or(Some(i)),
                _ => {}
            }
        }
        starts
    };
    assert!(until(h, |h| at(h).is_some()), "no \"{label}\"");
    let nth = at(h).unwrap();
    let named = |h: &H| {
        h.query_all(by().label_contains(label))
            .nth(nth)
            .map(|n| n.rect())
    };
    let all = h.query_all(by().label_contains(label));
    all.into_iter().nth(nth).unwrap().scroll_to_me();
    h.run_steps(8);
    assert!(named(h).is_some(), "\"{label}\" went away");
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

    // The figures of the sheet follow one another, a line each.
    let line_of = |what: &str| {
        let lines = nodes(&h).into_iter().filter(|n| n.label == what);
        let y = lines.map(|n| n.rect.top()).max_by(f32::total_cmp);
        y.unwrap_or_else(|| panic!("no {what}"))
    };
    let apart = line_of("Compramos dele") - line_of("Vendemos a ele");
    assert!((1.0..60.0).contains(&apart), "{apart} apart");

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
    // The partners are in view: the way back is where the player sees it.
    h.run_steps(8);
    let back = h.query_all(by().label("Ver e gerenciar no mapa")).next();
    let back = back.expect("the way back").rect();
    let folder = nodes(&h)
        .into_iter()
        .find(|n| n.label == "government")
        .expect("the folder");
    assert!(folder.rect.contains_rect(back), "{back:?} out of sight");
    tap(&mut h, "Ver e gerenciar no mapa");
    h.run_steps(2);
    assert!(game_mut(&mut h).trade_lens().is_some(), "the way back");
    let _ = std::fs::remove_dir_all(&user);
}

/// Presses the key of the map mode of trade.
fn mode(h: &mut H) {
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Num0);
    h.run_steps(4);
}

#[test]
fn trade_is_a_map_mode_and_tells_what_the_union_changed() {
    use bf_client::notices::{Goto, What};
    use bf_client::trade_lens::{Standing, Way};
    GameData::open_with_profile("play");
    let s = union_case::played(&root());
    let user = std::env::temp_dir().join(format!("bf-trade-mode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    open(&mut h, &user, &s, "BRA");
    let is_open = |h: &mut H| game_mut(h).trade_lens().is_some();

    // The key opens the lens and closes it; with a folder open, the lens takes its place, and a
    // folder takes the place of the lens; another mode closes it.
    mode(&mut h);
    assert!(is_open(&mut h), "the key opens the lens");
    mode(&mut h);
    assert!(!is_open(&mut h), "and closes it");
    h.key_press(egui::Key::B);
    h.run_steps(4);
    assert!(game(&h).open_folder().is_some(), "the budget");
    mode(&mut h);
    assert!(is_open(&mut h) && game(&h).open_folder().is_none());
    h.key_press(egui::Key::B);
    h.run_steps(4);
    assert!(!is_open(&mut h) && game(&h).open_folder().is_some());
    h.key_press(egui::Key::B);
    h.run_steps(2);
    mode(&mut h);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Num1);
    h.run_steps(4);
    assert!(!is_open(&mut h), "another mode closes it");
    // The list of modes has it too.
    let named = |h: &H| -> Vec<egui::Rect> {
        let all = h.query_all(by().label("Comércio"));
        all.map(|n| n.rect()).collect()
    };
    let rack = named(&h);
    h.key_press(egui::Key::V);
    h.run_steps(4);
    let listed = named(&h).into_iter().position(|r| !rack.contains(&r));
    let nth = listed.expect("the mode of trade in the list");
    let all = h.query_all(by().label("Comércio"));
    all.into_iter().nth(nth).unwrap().click();
    h.run_steps(4);
    assert!(is_open(&mut h), "from the list of modes");

    // By the agreements, on the sheet of the partner.
    assert!(until(&mut h, |h| lens(h).is_some()), "no answer");
    tap(&mut h, "Acordos");
    assert_eq!(game_mut(&mut h).trade_lens().unwrap().way, Way::Deals);
    let seen = lens(&h).unwrap();
    assert_eq!(seen.country("USA").unwrap().standing(), Standing::Union);
    game_mut(&mut h).trade_lens().unwrap().pick("USA");
    h.run_steps(6);
    let deals = game(&h).snapshot().deals.expect("the deals");
    let d = deals.with("USA").expect("the union").clone();
    assert_eq!(d.since, Some(union_case::SIGNED));
    assert!(
        d.charges_us.without > d.charges_us.with,
        "their tariff fell"
    );
    assert_eq!(d.charges_us.with, seen.country("USA").unwrap().charges_us);
    assert!(d.we_charge.without > d.we_charge.with, "and ours");
    assert!(d.exports.last.is_some() && d.exports.pace.is_some());
    assert!(d.forgone() > 0.0);
    let since = "União aduaneira desde 7 set. 1925";
    assert!(h.query_all(by().label_contains(since)).next().is_some());

    // The preference it had is covered, the adjustment is kept and off, and the way to the
    // agreement is there, here and in the table of partners.
    let says = |h: &H, t: &str| h.query_all(by().label_contains(t)).next().is_some();
    assert!(says(&h, "preferência de 10,0 pontos, sem efeito"));
    assert!(says(&h, "Ajuste guardado"));
    let off = |h: &H| {
        let mut all = h.query_all(by().label("+"));
        all.any(|n| n.accesskit_node().is_disabled())
    };
    assert!(off(&h), "the adjustment is off");
    h.get_by_label("Ver o acordo").scroll_to_me();
    h.run_steps(8);
    tap(&mut h, "Ver o acordo");
    let agendas = |h: &H| {
        let w = game(h).journal_window();
        w.is_some_and(|w| w.picked.as_deref() == Some(AGREEMENTS))
    };
    assert!(agendas(&h), "the agreement in the Agendas");
    game_mut(&mut h).start_trade();
    h.run_steps(4);
    tap(&mut h, "Por parceiro");
    h.run_steps(6);
    assert_eq!(game(&h).government_tab(), Some(Tab::Trade));
    assert!(says(&h, "Ajuste guardado") && off(&h));
    assert!(!says(&h, "pontos · União"), "the union stands alone");

    // The later notice leads to the same sheet. What was there at the opening is told in silence.
    let told: Vec<_> = game(&h).notices_told();
    let later = told.iter().find(
        |e| matches!(&e.what, What::TradeDeal { deal, later: true, .. } if deal.tag == "USA"),
    );
    assert_eq!(later.expect("told").goto, Goto::Trade("USA".into()));
    let _ = std::fs::remove_dir_all(&user);
}
