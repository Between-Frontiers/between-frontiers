//! The supply contract on the negotiation table: it opens with the good the seller has over and the
//! buyer lacks, its account comes back with what it changes in the two countries, and at every
//! screen size, in the two languages, it stays inside its window with no text over another.

mod common;
use common::layout::*;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::treaty_table::Drawer;
use bf_sim::treaty::{Clause, ClauseKind, Side, SupplyMode, SupplyPrice};
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::Fixed;
use treaty_drag_case::*;

fn click(h: &mut H, label: &str) {
    let at = place(h, label).center();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(2);
    button(h, at, true);
    button(h, at, false);
}

fn contract(h: &mut H) -> (String, Fixed, SupplyPrice, SupplyMode) {
    match draft(h).clauses.first().map(|c| c.kind.clone()) {
        Some(ClauseKind::Supply {
            good,
            quantity,
            price,
            mode,
        }) => (good, quantity, price, mode),
        other => panic!("no contract: {other:?}"),
    }
}

fn rules() -> String {
    format!("{RULES},supply_contracts")
}

#[test]
fn a_contract_opens_with_a_good_and_says_what_it_changes() {
    let env = rules_env::rules_env();
    env.set(&rules());
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = session(&d);
    let user = std::env::temp_dir().join(format!("bf-supply-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    open(&mut h, &user, &s);
    weighed(&mut h);
    game(&mut h).journal_window_mut().table.drawer = Drawer::Trade;
    h.run_steps(3);

    click(&mut h, "Contrato de fornecimento");
    weighed(&mut h);
    let (good, quantity, price, mode) = contract(&mut h);
    let goods = game(&mut h).snapshot().treaty_draft.unwrap().goods.clone();
    let first = goods[0].first().expect("the seller has goods to promise");
    assert_eq!((good.as_str(), quantity), (first.key.as_str(), first.start));
    assert_eq!(mode, SupplyMode::Firm);
    assert!(matches!(price, SupplyPrice::World { discount } if discount == Fixed::ZERO));
    assert_eq!(draft(&mut h).term_years, Some(5));

    // At the world price the treasuries settle nothing; an agreed one, dearer, they do.
    treaty_drag_case::until(&mut h, "what it changes never showed", |h| {
        let shows = |part| h.query_all(by().label_contains(part)).next().is_some();
        shows("Os Tesouros não acertam nada") && shows("do que procura")
    });
    let unit = first.price;
    let table = &mut game(&mut h).journal_window_mut().table;
    table.draft.as_mut().unwrap().1.clauses[0].kind = ClauseKind::Supply {
        good,
        quantity,
        price: SupplyPrice::Agreed { price: unit * 2 },
        mode,
    };
    weighed(&mut h);
    treaty_drag_case::until(&mut h, "the settling never showed", |h| {
        let part = "Pela diferença para o preço mundial";
        h.query_all(by().label_contains(part)).next().is_some()
    });

    // An intention is a goal: it settles nothing.
    click(&mut h, "Intenção");
    assert_eq!(contract(&mut h).3, SupplyMode::Intention);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn a_good_left_over_leads_to_the_table() {
    let env = rules_env::rules_env();
    env.set(&rules());
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = session(&d);
    let user = std::env::temp_dir().join(format!("bf-supply-goods-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    open(&mut h, &user, &s);
    weighed(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    h.key_press(egui::Key::N);
    settle(&mut h);
    click(&mut h, "Bens");
    settle(&mut h);
    let goods = game(&mut h).snapshot().goods.expect("the goods");
    let row = (goods.goods.iter())
        .find(|g| !g.buyers.is_empty())
        .expect("the country has something over that another lacks");
    let i18n =
        bf_i18n::I18n::load(&root().join("assets/i18n"), bf_i18n::Locale::PtBr).expect("the texts");
    let name = i18n.tr(&format!("good-{}", row.key));
    // The list goes in pages: the search finds the good on whichever it is.
    let search = by().role(egui::accesskit::Role::TextInput);
    (h.query_all(search).next().expect("the search")).click();
    settle(&mut h);
    h.event(egui::Event::Text(name.clone()));
    settle(&mut h);
    h.get_by_label(&name).click();
    settle(&mut h);
    let country = bf_client::text::country_name(&i18n, &row.buyers[0].tag);
    h.query_all(by().label_contains(&format!("{country}: ")))
        .next()
        .expect("the way to the table")
        .click();
    settle(&mut h);
    weighed(&mut h);
    let p = draft(&mut h);
    assert_eq!(p.side_b, [row.buyers[0].tag.clone()]);
    assert_eq!(p.clauses[0].giver, Side::Senior);
    let (good, quantity, ..) = contract(&mut h);
    assert_eq!((good, quantity), (row.key.clone(), row.buyers[0].quantity));
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn it_fits_every_screen_in_both_languages() {
    let env = rules_env::rules_env();
    env.set(&rules());
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = session(&d);
    let mut failures = Vec::new();
    for locale in ["pt-BR", "en"] {
        for (w, tall) in SIZES {
            let case = format!("{locale} {w}x{tall}");
            let user = std::env::temp_dir()
                .join(format!("bf-supply-fit-{}-{locale}-{w}", std::process::id()));
            let _ = std::fs::remove_dir_all(&user);
            let mut h = app(user.clone(), locale, egui::vec2(w, tall));
            h.run_steps(4);
            open(&mut h, &user, &s);
            weighed(&mut h);
            let goods = game(&mut h).snapshot().treaty_draft.unwrap().goods.clone();
            let good = goods[0].first().expect("a good to promise");
            let kind = |quantity, price| ClauseKind::Supply {
                good: good.key.clone(),
                quantity,
                price,
                mode: SupplyMode::Firm,
            };
            let agreed = SupplyPrice::Agreed {
                price: good.price * 2,
            };
            for (what, kind) in [
                ("dear", kind(good.start, agreed)),
                ("over", kind(good.most * 2, agreed)),
            ] {
                let table = &mut game(&mut h).journal_window_mut().table;
                let p = &mut table.draft.as_mut().unwrap().1;
                p.clauses = vec![Clause {
                    kind,
                    giver: Side::Senior,
                    receiver: Side::Junior,
                    until: None,
                    note: None,
                }];
                p.term_years = Some(5);
                table.open = Some(0);
                h.run_steps(2);
                weighed(&mut h);
                settle(&mut h);
                let case = format!("{case} {what}");
                let off = check(&h, &case);
                if !off.is_empty() {
                    let bars = h.query_all(by().role(egui::accesskit::Role::ScrollBar));
                    failures.extend(bars.map(|b| format!("{case}: a bar at {:?}", b.rect())));
                }
                failures.extend(off);
                failures.extend(no_overlapping_text(&h, &case));
            }
            let _ = std::fs::remove_dir_all(&user);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
