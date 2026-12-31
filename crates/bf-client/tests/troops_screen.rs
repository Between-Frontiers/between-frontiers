//! The troops' screen over the map: men are chosen a few at a time and sent with a click on a
//! place; what leaves a front with nobody waits for a second step; an order given in the week is
//! called back; the contingents of a theatre are joined, cut and named, and the simulation does
//! it. With one contingent, with forty and with as many as a country may have, in war and in
//! peace, it fits every supported logical screen, in both languages.

mod common;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/troops_case.rs"]
mod troops_case;
#[path = "common/war_case.rs"]
mod war_case;

use std::sync::atomic::{AtomicUsize, Ordering};

use bf_client::screens::troops::Lens;
use bf_client::troops_view::{Spot, units};
use bf_sim::game::Session;
use bf_sim::war::contingents::{MOST, Stand};
use common::layout::{SIZES, app, check, no_overlapping_text, nodes, settle};
use egui::Key;
use egui_kittest::kittest::{NodeT, Queryable, by};
use pick_case::{H, game, game_mut, until};
use troops_case::{crowd, peace, play};

fn words(h: &H, id: &str) -> String {
    h.state().shared.i18n.tr(id)
}

/// Clicks the button that starts with `part`.
fn click(h: &mut H, part: &str) {
    let button = |h: &H| {
        let mut all = h.query_all(by().label_contains(part));
        let found = all.find(|n| {
            let node = n.accesskit_node();
            let plain = node.role() == egui::accesskit::Role::Label;
            !plain && !node.is_disabled() && node.label().is_some_and(|l| l.starts_with(part))
        });
        found.map(|n| n.click()).is_some()
    };
    assert!(button(h), "no {part:?} to click in {:?}", labels(h));
    h.run_steps(4);
    h.event(egui::Event::PointerGone);
    settle(h);
}

fn labels(h: &H) -> Vec<String> {
    nodes(h).into_iter().map(|n| n.label).collect()
}

fn says(h: &H, part: &str) -> bool {
    labels(h).iter().any(|l| l.contains(part))
}

fn opened(s: &Session, tag: &str, locale: &str, at: Option<Spot>) -> (H, std::path::PathBuf) {
    // The tests run side by side: a folder for each campaign, or one erases the other's.
    static OPENED: AtomicUsize = AtomicUsize::new(0);
    let nth = OPENED.fetch_add(1, Ordering::Relaxed);
    let name = format!("bf-troops-{}-{nth}", std::process::id());
    let user = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
    h.ctx.options_mut(|o| o.warn_on_id_clash = true);
    pick_case::open(&mut h, &user, s, tag);
    assert!(
        until(&mut h, |h| game(h).snapshot().army.is_some()),
        "{tag}: the army was not read"
    );
    go(&mut h, at);
    (h, user)
}

fn go(h: &mut H, at: Option<Spot>) {
    game_mut(h).start_troops(Lens::new(at));
    h.run_steps(4);
    settle(h);
}

fn lens(h: &H) -> &Lens {
    game(h).troops().expect("the troops' screen")
}

/// Where each contingent stands, by its number.
fn stands(h: &H) -> Vec<(u32, Stand)> {
    let v = game(h).snapshot().army.expect("the army");
    v.divisions.iter().map(|d| (d.id, d.place)).collect()
}

fn on(h: &H, at: Stand) -> usize {
    stands(h).iter().filter(|(_, s)| *s == at).count()
}

/// Waits until the journeys of those chosen are read.
fn planned(h: &mut H) {
    let wait = words(h, "troops-reading");
    assert!(until(h, |h| !says(h, &wait)), "the journeys never came");
}

#[test]
fn men_are_chosen_sent_and_called_back() {
    play();
    let s = troops_case::three_fronts(&common::layout::root());
    let (mut h, user) = opened(&s, "BRA", "pt-BR", None);
    let v = game(&h).snapshot().army.unwrap();
    let mut held = (v.fronts.iter())
        .filter(|f| f.divisions > 1)
        .map(|f| (f.id, Stand::Front(f.id)));
    let front = held.next().expect("a front");
    let other = held.next().expect("a second front");
    let before = (on(&h, front.1), on(&h, Stand::Reserve));
    let tick = game(&h).snapshot().tick;

    // One of the front, to the reserve.
    go(&mut h, Some(Spot::Front(front.0)));
    click(&mut h, "Escolher 1");
    assert_eq!(lens(&h).chosen.len(), 1);
    click(&mut h, "Mandar para…");
    planned(&mut h);
    assert_eq!(on(&h, front.1), before.0, "sent before a place was chosen");
    click(&mut h, "Reserva");
    assert!(until(&mut h, |h| on(h, Stand::Reserve) == before.1 + 1));
    assert_eq!(on(&h, front.1), before.0 - 1);
    assert_eq!(game(&h).snapshot().tick, tick, "paused: no tick ran");

    // Called back, it stands where it stood.
    click(&mut h, "Desfazer");
    assert!(until(&mut h, |h| on(h, front.1) == before.0));
    assert_eq!(on(&h, Stand::Reserve), before.1);
    // The simulation still counts a week for it: until then it is among those on their way.
    let v = game(&h).snapshot().army.unwrap();
    let moving = (v.divisions.iter()).filter(|d| d.place == front.1 && d.moving());
    assert_eq!(moving.count(), 1);

    // All of another front: nothing is sent before the second step.
    let front = other;
    let all = on(&h, front.1);
    go(&mut h, Some(Spot::Front(front.0)));
    click(&mut h, "Todos");
    while labels(&h).iter().any(|l| {
        let n = l
            .strip_prefix("Escolher ")
            .and_then(|n| n.parse::<u32>().ok());
        n.is_some_and(|n| n > 0)
    }) {
        click(&mut h, "Escolher ");
    }
    assert_eq!(lens(&h).chosen.len(), all);
    click(&mut h, "Mandar para…");
    planned(&mut h);
    click(&mut h, "Reserva");
    assert!(says(&h, "fica sem ninguém"), "no second step");
    assert_eq!(on(&h, front.1), all, "sent before the second step");
    click(&mut h, "Não mandar");
    assert_eq!(on(&h, front.1), all, "sent against the answer");
    click(&mut h, "Mandar para…");
    planned(&mut h);
    click(&mut h, "Reserva");
    click(&mut h, "Mandar assim");
    assert!(until(&mut h, |h| on(h, front.1) == 0));
    // Escape goes up a level at a time, then out.
    for _ in 0..4 {
        h.key_press(Key::Escape);
        h.run_steps(3);
    }
    assert!(game(&h).troops().is_none(), "Escape does not leave");
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn contingents_are_joined_cut_and_named() {
    play();
    let mut s = peace("GBR", &common::layout::root());
    crowd(&mut s, "GBR", 40);
    let (mut h, user) = opened(&s, "GBR", "pt-BR", None);
    let count = |h: &H| stands(h).len();
    let raised = count(&h);
    // The theatre with the most men.
    let v = game(&h).snapshot().army.unwrap();
    let mut by = std::collections::BTreeMap::new();
    for u in units(&v) {
        *by.entry(u.at.clone()).or_insert(0_usize) += 1;
    }
    let theatre = by.into_iter().max_by_key(|(_, n)| *n).unwrap().0;
    go(&mut h, Some(theatre.clone()));
    click(&mut h, "Um a um");
    let rows = |h: &H| -> Vec<String> {
        let all = nodes(h).into_iter();
        let rows = all.filter(|n| n.role == egui::accesskit::Role::CheckBox);
        rows.map(|n| n.label).collect()
    };
    let two = rows(&h);
    assert!(two.len() > 1, "nothing to join: {two:?}");
    for r in &two[..2] {
        click(&mut h, r);
    }
    assert_eq!(lens(&h).chosen.len(), 2);
    click(&mut h, "Juntar");
    assert!(until(&mut h, |h| count(h) == raised - 1), "not joined");
    assert!(lens(&h).chosen.is_empty());

    go(&mut h, Some(theatre.clone()));
    click(&mut h, "Um a um");
    // The largest first: the smallest cannot be cut.
    click(&mut h, "Homens");
    let first = rows(&h)[0].clone();
    click(&mut h, &first);
    click(&mut h, "Dividir em 2");
    assert!(until(&mut h, |h| count(h) == raised), "not cut");

    go(&mut h, Some(theatre.clone()));
    click(&mut h, "Um a um");
    let first = rows(&h)[0].clone();
    click(&mut h, &first);
    click(&mut h, "Dar nome");
    h.event(egui::Event::Text("Guarda".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    let named = |h: &H| {
        let v = game(h).snapshot().army.unwrap();
        (v.divisions.iter()).any(|d| d.name.as_deref() == Some("Guarda"))
    };
    assert!(until(&mut h, named), "not named");
    assert_eq!(count(&h), raised, "naming changed the count");
    let _ = std::fs::remove_dir_all(&user);
}

/// Every page of the screen, at every size.
fn pages(s: &Session, tag: &str, case: &str, failures: &mut Vec<String>) {
    for locale in ["pt-BR", "en"] {
        let (mut h, user) = opened(s, tag, locale, None);
        let mut fits = |h: &mut H, what: &str| {
            for (w, hh) in SIZES {
                h.set_size(egui::vec2(w, hh));
                h.run_steps(4);
                let case = format!("{case} {locale} {w}×{hh} {what}");
                failures.extend(check(h, &case));
                failures.extend(no_overlapping_text(h, &case));
            }
            h.set_size(egui::vec2(1600.0, 900.0));
            h.run_steps(4);
        };
        fits(&mut h, "places");
        let v = game(&h).snapshot().army.unwrap();
        let mut spots: Vec<Spot> = v.fronts.iter().map(|f| Spot::Front(f.id)).collect();
        spots.truncate(1);
        let mut at: Vec<Spot> = (units(&v).into_iter())
            .map(|u| u.at)
            .filter(|s| !matches!(s, Spot::Front(_)))
            .collect();
        at.sort();
        at.dedup();
        spots.extend(at.into_iter().take(2));
        for spot in spots {
            go(&mut h, Some(spot.clone()));
            fits(&mut h, &format!("{spot:?}"));
            let open = words(&h, "troops-open");
            if !says(&h, &open) {
                continue;
            }
            click(&mut h, &open);
            fits(&mut h, &format!("{spot:?} one by one"));
            let row = nodes(&h).into_iter();
            let row = row.filter(|n| n.role == egui::accesskit::Role::CheckBox);
            let Some(row) = row.map(|n| n.label).next() else {
                panic!("{case} {locale}: a group with nobody in its list");
            };
            click(&mut h, &row);
            if lens(&h).chosen.is_empty() {
                continue;
            }
            fits(&mut h, &format!("{spot:?} one chosen"));
            let send = words(&h, "troops-send");
            click(&mut h, &send);
            planned(&mut h);
            fits(&mut h, &format!("{spot:?} where to"));
        }
        let _ = std::fs::remove_dir_all(&user);
    }
}

#[test]
fn it_fits_with_three_fronts() {
    play();
    let mut failures = Vec::new();
    let s = troops_case::three_fronts(&common::layout::root());
    pages(&s, "BRA", "three fronts", &mut failures);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn it_fits_with_one_contingent_and_with_forty() {
    play();
    let mut failures = Vec::new();
    for n in [1, 40] {
        let mut s = peace("GBR", &common::layout::root());
        crowd(&mut s, "GBR", n);
        pages(&s, "GBR", &format!("{n} contingents"), &mut failures);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn it_fits_with_as_many_as_there_may_be() {
    play();
    let mut failures = Vec::new();
    let mut s = peace("GBR", &common::layout::root());
    let n = crowd(&mut s, "GBR", MOST);
    // The men of Britain in peace make no more than some eighty, far from the [`MOST`] of the rules.
    assert!(n >= 80, "only {n} contingents");
    pages(&s, "GBR", &format!("{n} contingents"), &mut failures);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
