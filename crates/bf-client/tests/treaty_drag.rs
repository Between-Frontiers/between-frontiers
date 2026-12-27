//! The clauses of the negotiation table by the pointer: from the tray to a side, from a side to
//! the other, back to the tray; with one click, to the active side; the answer read before the
//! drop; and the scale, which says how far the other side
//! is from signing by the answer the simulation gives.

mod common;
use common::layout::*;
#[path = "common/rules_env.rs"]
mod rules_env;
#[path = "common/treaty_drag_case.rs"]
mod treaty_drag_case;

use bf_client::screens::treaty_meter;
use bf_client::screens::treaty_table::default_kind;
use bf_client::treaty_view::Likely;
use bf_sim::treaty::{Clause, Side};
use egui_kittest::kittest::{NodeT, Queryable, by};
use treaty_drag_case::*;

/// Where the first line that says `part` is.
fn containing(h: &H, part: &str) -> egui::Rect {
    h.query_all(by().label_contains(part))
        .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
        .unwrap_or_else(|| panic!("no line with \"{part}\""))
        .rect()
}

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
    let mine = place(&h, "Reino Unido dá").center() + egui::vec2(0.0, 90.0);
    let theirs = place(&h, "França dá").center() + egui::vec2(0.0, 90.0);

    // From the tray to my side: before the drop the answer is told, and the draft is as it was;
    // dropped, France gains and accepts.
    let chip = place(&h, "Pagamento").center();
    lift(&mut h, chip, mine);
    treaty_drag_case::until(&mut h, "the drop was never weighed", |h| {
        h.query_all(by().label_contains("Se soltar aqui: A França aceita"))
            .next()
            .is_some()
    });
    assert!(draft(&mut h).clauses.is_empty());
    button(&mut h, mine, false);
    let p = draft(&mut h);
    assert_eq!(p.clauses.len(), 1);
    assert_eq!(p.clauses[0].giver, Side::Senior);
    weighed(&mut h);
    let w = game(&mut h).snapshot().treaty_draft.unwrap();
    let r = treaty_meter::read(&w, 1e9);
    assert_eq!(w.likely, Some(Likely::Accept));
    assert!(r.signs && r.at.unwrap() > 0.0, "{r:?}");

    // To the other side: France pays, loses and does not sign.
    let card = containing(&h, "à vista").center();
    drag(&mut h, card, theirs);
    let p = draft(&mut h);
    assert_eq!(p.clauses.len(), 1);
    assert_eq!(p.clauses[0].giver, Side::Junior);
    weighed(&mut h);
    let w = game(&mut h).snapshot().treaty_draft.unwrap();
    let r = treaty_meter::read(&w, 1e9);
    assert_ne!(w.likely, Some(Likely::Accept));
    assert!(!r.signs && r.at.is_none_or(|at| at <= 0.0), "{r:?}");

    // Dropped off the table nothing changes; on the tray it leaves.
    let tray = place(&h, "Tributo").center();
    let card = containing(&h, "à vista").center();
    drag(&mut h, card, egui::pos2(4.0, 890.0));
    assert_eq!(draft(&mut h), p);
    drag(&mut h, card, tray);
    assert!(draft(&mut h).clauses.is_empty());

    // One click puts it on the active side; the head of the other side makes that one active.
    click(&mut h, "Tributo");
    click(&mut h, "França dá");
    click(&mut h, "Tributo");
    let givers: Vec<Side> = draft(&mut h)
        .clauses
        .iter()
        .map(|c| c.giver.clone())
        .collect();
    assert_eq!(givers, [Side::Senior, Side::Junior]);

    // Escape folds the open clause, then leaves for the agendas.
    let line = containing(&h, "tributo de").center();
    h.event(egui::Event::PointerMoved(line));
    h.run_steps(2);
    button(&mut h, line, true);
    button(&mut h, line, false);
    assert!(game(&mut h).journal_window_mut().table.open.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let w = game(&mut h).journal_window_mut();
    assert!(w.table.open.is_none() && w.table.draft.is_some());
    drop(h);
    let _ = std::fs::remove_dir_all(&user);
}

/// Eight clauses given by each side, and one that binds both.
fn full(cat: &bf_sim::treaty::ClauseCatalogue, gdp: f64) -> Vec<Clause> {
    let sides = [(Side::Senior, Side::Junior), (Side::Junior, Side::Senior)];
    let keys = [
        "payment",
        "tribute",
        "debt",
        "tariff_cap",
        "tariff_preference",
        "defence",
        "non_aggression",
        "neutrality",
    ];
    let of = |key: &str, (giver, receiver): (Side, Side)| Clause {
        kind: default_kind(cat, key, gdp).unwrap(),
        giver,
        receiver,
        until: None,
        note: None,
    };
    let mut all: Vec<Clause> = keys
        .iter()
        .flat_map(|key| sides.clone().map(|s| of(key, s)))
        .collect();
    all.push(of("customs_union", sides[0].clone()));
    all
}

#[test]
fn the_table_fits() {
    let env = rules_env::rules_env();
    env.set(RULES);
    let d = bf_sim::data::GameData::load(&root()).expect("game data");
    let s = session(&d);
    let mut failures = Vec::new();
    for (locale, mine, chip) in [
        ("pt-BR", "Reino Unido dá", "Pagamento"),
        ("en", "United Kingdom gives", "Payment"),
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
        let to = place(&h, mine).center() + egui::vec2(0.0, 90.0);
        let from = place(&h, chip).center();
        drag(&mut h, from, to);
        weighed(&mut h);
        assert_eq!(draft(&mut h).clauses.len(), 1, "{locale}");
        sizes(&mut h, "one clause");
        // More lines than fit, one of them open, and the account of the other side.
        let gdp = 20e9;
        let cat = d.clauses.as_ref().expect("the catalogue");
        let t = &mut game(&mut h).journal_window_mut().table;
        t.draft.as_mut().unwrap().1.clauses = full(cat, gdp);
        t.open = Some(2);
        t.account_open = true;
        weighed(&mut h);
        // Off the clause it dropped: its tip would lie over the controls.
        h.event(egui::Event::PointerGone);
        sizes(&mut h, "full table");
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
