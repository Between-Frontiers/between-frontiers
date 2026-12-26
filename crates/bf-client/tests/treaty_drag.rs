//! The clauses of the negotiation table by the pointer: from the shelf to a side, from a side to
//! the other, back to the shelf; with two clicks; and the scale, which says how far the other side
//! is from signing by the answer the simulation gives.

mod common;
use common::layout::*;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::treaty_meter;
use bf_client::treaty_view::Likely;
use bf_sim::treaty::Side;
use egui_kittest::kittest::Queryable;
use treaty_drag_case::*;

fn click(h: &mut H, label: &str) {
    let at = place(h, label).center();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(2);
    button(h, at, true);
    button(h, at, false);
}

#[test]
fn clauses_go_where_they_are_dropped() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = session(&d);
    let user = std::env::temp_dir().join(format!("bf-treaty-drag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    open(&mut h, &user, &s);
    weighed(&mut h);
    let mine = place(&h, "O Reino Unido dá").center() + egui::vec2(0.0, 40.0);
    let theirs = place(&h, "A França dá").center() + egui::vec2(0.0, 40.0);

    // From the shelf to my side: France gains and accepts.
    let chip = place(&h, "Pagamento").center();
    drag(&mut h, chip, mine);
    let p = draft(&mut h);
    assert_eq!(p.clauses.len(), 1);
    assert_eq!(p.clauses[0].giver, Side::Senior);
    weighed(&mut h);
    let w = game(&mut h).snapshot().treaty_draft.unwrap();
    let r = treaty_meter::read(&w);
    assert_eq!(w.likely, Some(Likely::Accept));
    assert!(r.signs && r.at > 0.0, "{r:?}");

    // To the other side: France pays, loses and does not sign.
    let card = place(&h, "Pagamento").center();
    drag(&mut h, card, theirs);
    let p = draft(&mut h);
    assert_eq!(p.clauses.len(), 1);
    assert_eq!(p.clauses[0].giver, Side::Junior);
    weighed(&mut h);
    let w = game(&mut h).snapshot().treaty_draft.unwrap();
    let r = treaty_meter::read(&w);
    assert_ne!(w.likely, Some(Likely::Accept));
    assert!(!r.signs && r.at <= 0.0, "{r:?}");

    // Dropped off the table nothing changes; on the shelf it leaves.
    let shelf = place(&h, "Tributo").center();
    let card = h
        .query_all(egui_kittest::kittest::by().label("Pagamento"))
        .map(|n| n.rect())
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap()
        .center();
    drag(&mut h, card, egui::pos2(4.0, 890.0));
    assert_eq!(draft(&mut h), p);
    drag(&mut h, card, shelf);
    assert!(draft(&mut h).clauses.is_empty());
    // The account of the empty table comes back before the next click: it moves the shelf.
    weighed(&mut h);

    // Two clicks: the clause, then the side.
    click(&mut h, "Tributo");
    click(&mut h, "Pôr aqui: Tributo");
    assert_eq!(draft(&mut h).clauses.len(), 1);
    assert_eq!(draft(&mut h).clauses[0].giver, Side::Senior);
    drop(h);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn the_table_fits() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = session(&d);
    let mut failures = Vec::new();
    for (locale, mine, chip) in [
        ("pt-BR", "O Reino Unido dá", "Pagamento"),
        ("en", "The United Kingdom gives", "Payment"),
    ] {
        let user = std::env::temp_dir().join(format!("bf-treaty-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        open(&mut h, &user, &s);
        let mut sizes = |h: &mut H, what: &str| {
            for (w, hh) in [
                (960.0, 540.0),
                (1280.0, 720.0),
                (3840.0, 2160.0),
                (1600.0, 900.0),
            ] {
                h.set_size(egui::vec2(w, hh));
                h.run_steps(4);
                let c = format!("{locale} {what} {w}×{hh}");
                failures.extend(check(h, &c));
                failures.extend(no_overlapping_text(h, &c));
            }
        };
        weighed(&mut h);
        sizes(&mut h, "empty table");
        let to = place(&h, mine).center() + egui::vec2(0.0, 40.0);
        let from = place(&h, chip).center();
        drag(&mut h, from, to);
        weighed(&mut h);
        assert_eq!(draft(&mut h).clauses.len(), 1, "{locale}");
        sizes(&mut h, "one clause");
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
