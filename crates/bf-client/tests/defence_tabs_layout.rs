//! The five tabs of the defence folder: each opens by its name, keeps its own content,
//! shows the gauges of the country, and all fit
//! from 960 × 540 to 4K in both languages; the tabs and the date stay where they are when a page
//! scrolls.

mod common;
use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::forces::Page;
use common::layout::*;
use egui::Key;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;
/// A tab's name and a text only its page has.
type Tab = (Page, &'static str, &'static str);

const PT: [Tab; 5] = [
    (Page::Strength, "Efetivo", "Em serviço no país"),
    (Page::People, "Pessoal", "Efetivo em paz"),
    (
        Page::Supplies,
        "Suprimentos",
        "Reserva de guerra em depósito",
    ),
    (
        Page::Doctrine,
        "Doutrina e modelos",
        "Composição das forças",
    ),
    (
        Page::Nuclear,
        "Programa nuclear",
        "Nenhum programa nuclear nem",
    ),
];
const EN: [Tab; 5] = [
    (Page::Strength, "Strength", "In service, whole country"),
    (Page::People, "Personnel", "Peacetime strength"),
    (Page::Supplies, "Supplies", "War reserve in store"),
    (
        Page::Doctrine,
        "Doctrine and models",
        "Composition of the forces",
    ),
    (
        Page::Nuclear,
        "Nuclear programme",
        "No nuclear programme and",
    ),
];

fn has(h: &H, part: &str) -> bool {
    h.query_all(by().label_contains(part)).next().is_some()
}

/// The tab of that name: other widgets of the window may carry the same words.
fn tab<'a>(h: &'a H, name: &'a str) -> Option<egui_kittest::Node<'a>> {
    h.query_all(by().label(name))
        .find(|n| n.accesskit_node().role() != egui::accesskit::Role::Label)
}

#[test]
fn each_tab_opens_its_page_and_fits() {
    // SAFETY: the only test of this binary; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("BF_RULES", "forces") };
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = bf_sim::game::Session::new(data.new_world(), 7, start, 1, Some(data.rules()));
    s.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: "GBR".into() });
    while s.clock().date < Date::new(1925, 2, 2) {
        s.sim.step();
    }
    let mut failures = Vec::new();
    for (locale, tabs) in [("pt-BR", PT), ("en", EN)] {
        let user =
            std::env::temp_dir().join(format!("bf-defence-tabs-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut save = saves::create(&user.join("saves"), "Defesa", 7, start).unwrap();
        save.meta.player = Some("GBR".into());
        save.meta.date = s.clock().date;
        std::fs::write(
            save.dir.join(saves::WORLD_FILE),
            s.save("test", "tabs").unwrap(),
        )
        .unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        for key in [Key::G, Key::T] {
            h.key_press(key);
            h.run_steps(4);
        }
        settle(&mut h);
        // The folder opens on the first tab.
        if !has(&h, tabs[0].2) {
            failures.push(format!("{locale}: does not open on {:?}", tabs[0].1));
        }
        for (page, name, _) in tabs {
            let Some(n) = tab(&h, name) else {
                failures.push(format!("{locale}: no tab {name:?}"));
                continue;
            };
            n.click();
            h.run_steps(4);
            h.event(egui::Event::PointerGone);
            settle(&mut h);
            for (other, _, text) in tabs {
                if has(&h, text) != (other == page) {
                    failures.push(format!("{locale} {page:?}: wrong about {text:?}"));
                }
            }
            for (w, hh) in SIZES {
                h.set_size(egui::vec2(w, hh));
                h.run_steps(4);
                let case = format!("{locale} {w}×{hh} {page:?}");
                failures.extend(check(&h, &case));
                failures.extend(no_overlapping_text(&h, &case));
            }
            // The gauges are there on every page.
            let gauges = if locale == "en" {
                [
                    "In service: ",
                    "Trained reserve: ",
                    "Equipment: ",
                    "Training: ",
                    "Depot: ",
                ]
            } else {
                [
                    "Em serviço: ",
                    "Reserva treinada: ",
                    "Equipamento: ",
                    "Treino: ",
                    "Depósito: ",
                ]
            };
            for g in gauges {
                if !has(&h, g) {
                    failures.push(format!("{locale} {page:?}: no gauge {g:?}"));
                }
            }
            // Scrolled to the end, the tabs are where they were.
            h.set_size(egui::vec2(1280.0, 720.0));
            h.run_steps(4);
            let before = tab(&h, name).map(|n| n.rect());
            for _ in 0..10 {
                h.key_press_modifiers(egui::Modifiers::SHIFT, Key::PageDown);
                h.run_steps(2);
            }
            if tab(&h, name).map(|n| n.rect()) != before {
                failures.push(format!("{locale} {page:?}: the tabs scroll with the page"));
            }
            h.set_size(egui::vec2(1600.0, 900.0));
            h.run_steps(4);
        }
        // A gauge leads to the page with the lines behind it.
        let (depot, lines) = if locale == "en" {
            ("Depot: ", tabs[2].2)
        } else {
            ("Depósito: ", tabs[2].2)
        };
        h.query_all(by().label_contains(depot))
            .next()
            .unwrap()
            .click();
        h.run_steps(4);
        settle(&mut h);
        if !has(&h, lines) {
            failures.push(format!("{locale}: {depot:?} does not lead to {lines:?}"));
        }
        // The reserve opens its drawer, which fits and leads to the Agendas.
        let [name, reserve, ready, mobilize, entry] = if locale == "en" {
            [
                "Ministry of Defence",
                "Trained reserve: ",
                "Ready in",
                "Mobilize, in Agendas",
                "Armed forces in peace",
            ]
        } else {
            [
                "Ministério da Defesa",
                "Reserva treinada: ",
                "Prontos em",
                "Mobilizar, em Agendas",
                "Forças armadas em paz",
            ]
        };
        if !has(&h, name) {
            failures.push(format!("{locale}: the folder is not the {name:?}"));
        }
        h.query_all(by().label_contains(reserve))
            .next()
            .unwrap()
            .click();
        h.run_steps(4);
        h.event(egui::Event::PointerGone);
        h.run_steps(4);
        for text in [ready, mobilize] {
            if !has(&h, text) {
                failures.push(format!("{locale}: no {text:?} in the drawer"));
            }
        }
        for (w, hh) in SIZES.into_iter().chain([(1600.0, 900.0)]) {
            h.set_size(egui::vec2(w, hh));
            h.run_steps(4);
            // The strip scrolls with the page in a low window, and its drawer closes.
            if !has(&h, ready) {
                h.query_all(by().label_contains(reserve))
                    .next()
                    .unwrap()
                    .click();
                h.run_steps(4);
            }
            let case = format!("{locale} {w}×{hh} drawer");
            if !has(&h, ready) {
                failures.push(format!("{case}: not open"));
            }
            failures.extend(check(&h, &case));
        }
        match h.query_all(by().label_contains(mobilize)).next() {
            Some(n) => n.click(),
            None => failures.push(format!("{locale}: the drawer closed on a resize")),
        }
        h.run_steps(4);
        settle(&mut h);
        if !has(&h, entry) || has(&h, name) {
            failures.push(format!("{locale}: {mobilize:?} does not lead to {entry:?}"));
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
