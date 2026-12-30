//! The objects on the table around the map: each opens what its label says, in the four ages of
//! the table, on the leaning map too; a drag over one moves the table, a window over one keeps
//! the click, and while the map is drawn on they stay still.

mod common;
#[path = "common/pick_case.rs"]
mod pick_case;
#[path = "common/proposal_case.rs"]
mod proposal_case;
#[path = "common/rules_env.rs"]
mod rules_env;

use bf_client::map::table::{self, Object};
use bf_client::screens::government::Tab;
use bf_client::screens::journal;
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, Session};
use common::layout::{app, root};
use egui::{Key, PointerButton, Pos2};
use laplace_schelling::calendar::Date;
use pick_case::*;

/// The rules the player's own game opens with.
fn play(env: &rules_env::RulesEnv) -> GameData {
    env.set(&GameData::profile(&root().join("data"), "play").expect("play"));
    GameData::load(&root()).expect("game data")
}

/// Poland's campaign as it opens in `year`.
fn opening(d: &GameData, year: i32) -> Session {
    let start = Date::new(year, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "POL".into() });
    s
}

fn campaign(name: &str, session: &Session) -> (H, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!("bf-desk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    h.ctx.options_mut(|o| o.warn_on_id_clash = true);
    open(&mut h, &user, session, "POL");
    (h, user)
}

/// Where the object is on the screen now.
fn on_screen(h: &H, object: Object) -> Pos2 {
    let (map, year) = (
        h.state().shared.map.as_ref().unwrap(),
        game(h).snapshot().date.year,
    );
    table::place(&view(h).1, h.ctx.content_rect(), map, year, object).expect("it lies there")
}

/// Brings the object as near `to` as the table goes, at this zoom, with the pointer away.
fn bring_to(h: &mut H, object: Object, zoom: f32, to: Pos2) -> Pos2 {
    h.event(egui::Event::PointerGone);
    for _ in 0..3 {
        let camera = view(h).1;
        let at = on_screen(h, object);
        let texel = camera.center + (at - to) / camera.zoom;
        let v = h.state_mut().shared.map_view.as_mut().unwrap();
        v.camera.as_mut().unwrap().look_at(texel, zoom);
        h.run_steps(2);
    }
    on_screen(h, object)
}

fn middle(h: &H) -> Pos2 {
    h.ctx.content_rect().center() + egui::vec2(0.0, 60.0)
}

fn point(h: &mut H, at: Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(3);
}

/// The object near the middle of the screen, with the pointer on it.
fn hover(h: &mut H, object: Object, zoom: f32) -> Pos2 {
    let to = middle(h);
    let at = bring_to(h, object, zoom, to);
    point(h, at);
    at
}

/// Puts the pointer on the object and tells how many more times `label` is painted then: the HUD
/// may have the same words.
fn labels(h: &mut H, object: Object, zoom: f32, label: &str) -> (Pos2, usize) {
    let to = middle(h);
    let at = bring_to(h, object, zoom, to);
    let before = painted(h, label);
    point(h, at);
    (at, painted(h, label).saturating_sub(before))
}

fn click(h: &mut H, at: Pos2) {
    button(h, at, PointerButton::Primary, true);
    button(h, at, PointerButton::Primary, false);
    h.run_steps(3);
}

/// How many times `text` is painted, tips drawn straight on a layer included.
fn painted(h: &H, text: &str) -> usize {
    fn count(shape: &egui::Shape, text: &str) -> usize {
        match shape {
            egui::Shape::Text(t) => usize::from(t.galley.text() == text),
            egui::Shape::Vec(v) => v.iter().map(|s| count(s, text)).sum(),
            _ => 0,
        }
    }
    let shapes = &h.output().shapes;
    shapes.iter().map(|s| count(&s.shape, text)).sum()
}

/// What is open: the government's folder, or the entry of the Agendas.
#[derive(Debug, PartialEq)]
enum Shown {
    Nothing,
    Folder(Tab),
    Agendas(Option<String>),
}

fn shown(h: &H) -> Shown {
    let g = game(h);
    match (g.government_window(), g.journal_window()) {
        (Some(w), None) => Shown::Folder(w.tab),
        (None, Some(w)) => Shown::Agendas(w.picked.clone()),
        (None, None) if g.open_windows().is_empty() => Shown::Nothing,
        _ => panic!("two windows: {:?}", g.open_windows()),
    }
}

fn escape(h: &mut H) {
    for _ in 0..3 {
        if shown(h) != Shown::Nothing {
            h.key_press(Key::Escape);
            h.run_steps(4);
        }
    }
    assert_eq!(shown(h), Shown::Nothing, "Escape closes it");
}

/// The object says `label` under the pointer and opens `opens`.
fn opens(h: &mut H, object: Object, zoom: f32, label: &str, opens: &Shown) {
    let (at, seen) = labels(h, object, zoom, label);
    let case = format!("{object:?} at {zoom}, {at:?}");
    assert_eq!(seen, 1, "{case}: \"{label}\"");
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand,
        "{case}"
    );
    let selected = h.state().shared.map_view.as_ref().unwrap().selected_owner;
    click(h, at);
    assert_eq!(&shown(h), opens, "{case}");
    escape(h);
    let after = h.state().shared.map_view.as_ref().unwrap().selected_owner;
    assert_eq!(after, selected, "{case}: the click chose a country");
}

#[test]
fn each_object_opens_what_its_label_says_in_the_four_ages() {
    let env = rules_env::rules_env();
    let data = play(&env);
    for year in [1925, 1955, 1975, 1995] {
        let (mut h, user) = campaign(&format!("{year}"), &opening(&data, year));
        assert!(
            until(&mut h, |h| {
                let s = game(h).snapshot();
                s.treaty_table.is_some() && s.laws.is_some() && s.crises.is_some()
            }),
            "{year}: the views did not come"
        );
        // The table ends before the stamp comes out from under the list of works.
        let layout = &mut h.state_mut().shared.hud.layout;
        let works = bf_client::hud::PanelId::Outliner.key();
        layout.panels.get_mut(works).unwrap().visible = false;
        for (tilt, zoom) in [(false, 0.6), (true, 0.5)] {
            h.state_mut().shared.map_view.as_mut().unwrap().tilt = tilt;
            let folder = Shown::Folder;
            opens(
                &mut h,
                Object::Debt,
                zoom,
                "Dívidas entre governos",
                &folder(Tab::Ledger),
            );
            opens(&mut h, Object::War, zoom, "Defesa", &folder(Tab::Forces));
            let agreements = Shown::Agendas(Some(journal::AGREEMENTS.to_owned()));
            opens(
                &mut h,
                Object::Treaties,
                zoom,
                "Acordos do país",
                &agreements,
            );
            opens(&mut h, Object::Stamp, zoom, "Leis", &folder(Tab::Laws));
            match year {
                1925 => opens(&mut h, Object::Inkwell, zoom, "Leis", &folder(Tab::Laws)),
                1975 => opens(
                    &mut h,
                    Object::Calculator,
                    zoom,
                    "Orçamento",
                    &folder(Tab::Budget),
                ),
                _ => {
                    let object = if year == 1955 {
                        Object::Radio
                    } else {
                        Object::Telephone
                    };
                    for (label, muted) in [("Desligar o som", true), ("Ligar o som", false)] {
                        let (at, seen) = labels(&mut h, object, zoom, label);
                        assert_eq!(seen, 1, "{year}: \"{label}\"");
                        click(&mut h, at);
                        assert_eq!(h.state().shared.settings.muted, muted, "{year}");
                    }
                }
            }
            // The pen turns the drawing on; then nothing on the table answers.
            let (at, seen) = labels(&mut h, Object::Pen, zoom, "Desenhar no mapa");
            assert_eq!(seen, 1, "{year}: the pen");
            click(&mut h, at);
            assert!(game(&h).pen().on, "{year}: the pen draws");
            let (at, seen) = labels(&mut h, Object::Debt, zoom, "Dívidas entre governos");
            assert_eq!(seen, 0, "{year}: drawing");
            click(&mut h, at);
            assert_eq!(shown(&h), Shown::Nothing, "{year}: drawing");
            game_mut(&mut h).pen_mut().leave();
            h.run_steps(3);
        }
        let _ = std::fs::remove_dir_all(&user);
    }
}

#[test]
fn the_calendar_and_the_telegram_go_to_what_waits() {
    let env = rules_env::rules_env();
    let data = play(&env);
    let session = proposal_case::asked(&data);
    let open = &session.world().treaties.table.open;
    let first = (open.iter().filter(|p| p.to == "POL"))
        .min_by_key(|p| p.id)
        .expect("a proposal");
    let entry = Shown::Agendas(Some(format!("{}{}", journal::RECEIVED, first.id)));
    let (mut h, user) = campaign("due", &session);
    assert!(until(&mut h, |h| {
        let s = game(h).snapshot();
        s.treaty_table.is_some_and(|t| !t.incoming.is_empty())
    }));
    let by = game(&h).snapshot().treaty_table.unwrap().incoming[0].deadline;
    let i18n = &h.state().shared.i18n;
    let due = format!(
        "Agendas: prazo em {}",
        bf_client::text::date_short(i18n, by)
    );
    opens(
        &mut h,
        Object::Telegram,
        0.6,
        "Proposta da Alemanha",
        &entry,
    );
    opens(&mut h, Object::Calendar, 0.6, &due, &entry);
    let _ = std::fs::remove_dir_all(&user);
}

#[test]
fn a_drag_a_window_and_a_panel_keep_the_click() {
    let env = rules_env::rules_env();
    let data = play(&env);
    let (mut h, user) = campaign("drag", &opening(&data, 1925));

    // A drag that starts on an object moves the table.
    let (at, seen) = labels(&mut h, Object::War, 0.6, "Defesa");
    assert_eq!(seen, 1);
    let labelled = painted(&h, "Defesa");
    let before = view(&h).1.center;
    button(&mut h, at, PointerButton::Primary, true);
    for step in 1..6 {
        h.event(egui::Event::PointerMoved(
            at - egui::vec2(24.0, 0.0) * step as f32,
        ));
        h.run_steps(1);
    }
    assert_eq!(
        painted(&h, "Defesa"),
        labelled - 1,
        "a label while it moves"
    );
    button(
        &mut h,
        at - egui::vec2(120.0, 0.0),
        PointerButton::Primary,
        false,
    );
    h.run_steps(3);
    assert_eq!(shown(&h), Shown::Nothing, "the drag opened something");
    assert!((view(&h).1.center - before).length() > 50.0, "it moved");

    // The cup only moves: no label, no window, no country, and then all is still again.
    let at = hover(&mut h, Object::Cup, 0.6);
    let selected = h.state().shared.map_view.as_ref().unwrap().selected_owner;
    click(&mut h, at);
    assert_eq!(shown(&h), Shown::Nothing);
    let after = h.state().shared.map_view.as_ref().unwrap().selected_owner;
    assert_eq!(after, selected);

    // With a window over it the folder does not answer: the window stays as it is.
    let at = hover(&mut h, Object::War, 0.6);
    game_mut(&mut h).government_window_mut().tab = Tab::Budget;
    h.run_steps(3);
    click(&mut h, at);
    let still = matches!(shown(&h), Shown::Folder(tab) if tab != Tab::Forces);
    assert!(still || shown(&h) == Shown::Nothing, "{:?}", shown(&h));
    escape(&mut h);

    // The same with the folder under the figures of the country, at the top left.
    let at = bring_to(&mut h, Object::War, 0.6, egui::pos2(150.0, 30.0));
    // As far up as the table goes, still inside the panel.
    assert!((at - egui::pos2(150.0, 30.0)).length() < 15.0, "{at:?}");
    let before = painted(&h, "Defesa");
    point(&mut h, at);
    assert_eq!(painted(&h, "Defesa"), before, "a label under the panel");
    click(&mut h, at);
    assert_ne!(shown(&h), Shown::Folder(Tab::Forces));
    let _ = std::fs::remove_dir_all(&user);
}
