//! The symbols of the production methods in the economy window: they fit every supported logical
//! screen in both languages, and so does the page of a method, with its year ahead read; there the
//! method the government fixed goes back to the owners, and Escape leads back to the buildings.

mod common;
use common::layout::*;

use bf_client::app::Transition;
use bf_client::saves;
use egui::accesskit::Role;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;

/// The symbol that says `words`, among the buttons.
fn sign(h: &egui_kittest::Harness<'_, bf_client::App>, words: &str) -> bool {
    nodes(h)
        .iter()
        .any(|n| n.role == Role::Button && n.label.contains(words))
}

#[test]
fn the_symbols_fit_and_the_fixed_method_goes_back() {
    let names = bf_sim::data::GameData::profile(&root().join("data"), "play").expect("play");
    // SAFETY: the client takes its switches from `BF_RULES`; one test in this binary.
    unsafe { std::env::set_var("BF_RULES", &names) };
    let data = bf_sim::data::GameData::load_with(&root(), &names).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut session =
        bf_sim::game::Session::new(data.new_world(), 1925, start, 2, Some(data.rules()));
    session.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: "CHE".into() });
    session.sim.step();
    // Switzerland's market is regulated: its government may fix a method.
    let shops = (data.catalogue.buildings.iter())
        .position(|b| b.key == "trade_center")
        .expect("trade_center");
    session.submit(bf_sim::game::GameCommand::SetMethod {
        tag: "CHE".into(),
        kind: shops as u16,
        method: Some(0),
    });
    while session.clock().date < Date::new(1925, 2, 3) {
        session.sim.step();
    }
    let mut failures = Vec::new();
    for (locale, find, university, see, fixed, public, [other, foot, release, up]) in [
        (
            "pt-BR",
            "comércio",
            "universidade",
            "ver",
            "fixado pelo governo",
            "Serviços públicos",
            [
                "Grandes lojas",
                "Diferença no lucro dos donos por ano, se os preços ficassem como hoje",
                "Devolver aos donos",
                "Prédios",
            ],
        ),
        (
            "en",
            "commerce",
            "university",
            "see",
            "fixed by the government",
            "Public services",
            [
                "Department stores",
                "Difference in the owners' profit a year, if prices stayed as today",
                "Hand back to the owners",
                "Buildings",
            ],
        ),
    ] {
        let user =
            std::env::temp_dir().join(format!("bf-matrix-methods-{locale}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let mut save = saves::create(&user.join("saves"), "Métodos", 1925, start).unwrap();
        save.meta.player = Some("CHE".into());
        std::fs::write(
            save.dir.join(saves::WORLD_FILE),
            session.save("test", "methods").unwrap(),
        )
        .unwrap();
        saves::write(&save).unwrap();
        let mut h = app(user.clone(), locale, egui::vec2(1600.0, 900.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        settle(&mut h);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::E);
        h.run_steps(4);
        let mut fits = |h: &mut egui_kittest::Harness<'_, bf_client::App>, what: &str| {
            for (w, hh) in SIZES {
                h.set_size(egui::vec2(w, hh));
                h.run_steps(4);
                let case = format!("{locale} {w}×{hh} {what}");
                failures.extend(check(h, &case));
                failures.extend(no_overlapping_text(h, &case));
            }
            h.set_size(egui::vec2(1600.0, 900.0));
            h.run_steps(4);
        };
        fits(&mut h, "symbols");
        let type_in = |h: &mut egui_kittest::Harness<'_, bf_client::App>, text: &str| {
            // In the place of what the search holds.
            let field = h.query_all(by().role(Role::TextInput)).next();
            field.expect("the search").focus();
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.run_steps(1);
            let field = h.query_all(by().role(Role::TextInput)).next();
            field.expect("the search").type_text(text);
            h.run_steps(4);
        };
        type_in(&mut h, find);
        assert!(sign(&h, fixed), "{locale}: the fixed method says so");
        // Another building may come before the shops in the list: theirs is beside the fixed symbol.
        let symbol = (nodes(&h).into_iter())
            .find(|n| n.role == Role::Button && n.label.contains(fixed))
            .expect("the fixed symbol");
        let away = |r: egui::Rect| (r.center().y - symbol.rect.center().y).abs();
        h.query_all(by().label(see))
            .min_by(|a, b| away(a.rect()).total_cmp(&away(b.rect())))
            .expect("the word that opens the page")
            .click();
        h.run_steps(4);
        fits(&mut h, "page of the method in use");
        // Another method: the year ahead comes from the simulation.
        let press = |h: &mut egui_kittest::Harness<'_, bf_client::App>, words: &str| {
            let found = h.query_all(by().label(words)).next();
            let found = found.unwrap_or_else(|| {
                let all: Vec<_> = nodes(h).into_iter().map(|n| n.label).collect();
                panic!("{locale}: no \"{words}\" in {all:?}")
            });
            found.click();
            h.run_steps(4);
        };
        press(&mut h, other);
        assert!(
            until(&mut h, |h| nodes(h).iter().any(|n| n.label == foot)),
            "{locale}: the year ahead was not read"
        );
        fits(&mut h, "page of another method");
        // The method fixed goes back from its own page, and Escape leads to the buildings.
        press(&mut h, up);
        assert!(sign(&h, fixed), "{locale}: not back at the buildings");
        h.query_all(by().role(Role::Button).label_contains(fixed))
            .next()
            .expect("the fixed symbol")
            .click();
        h.run_steps(4);
        press(&mut h, release);
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        assert!(
            until(&mut h, |h| !sign(h, fixed)),
            "{locale}: still fixed after the click"
        );
        // The public services have their own heading and their symbols.
        type_in(&mut h, university);
        assert!(
            nodes(&h).iter().any(|n| n.label.contains(public)),
            "{locale}: no heading of the public services"
        );
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
