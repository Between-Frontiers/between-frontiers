//! The negotiation table of the United Kingdom, played in February 1925, with France, and the
//! pointer that carries clauses over it.
#![allow(dead_code)]

use std::path::Path;
use std::time::{Duration, Instant};

use bf_client::app::Transition;
use bf_client::screens::treaty_table::TableUi;
use bf_client::screens::{Screen, game, journal};
use bf_client::{App, saves};
use bf_sim::game::{GameCommand, Session};
use bf_sim::treaty::Proposal;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;

pub type H = Harness<'static, App>;

pub const RULES: &str = "war,crisis,forces,relations,negotiation,land_not_for_sale,land_price,\
                         payment_within_cash";

pub fn session(d: &bf_sim::data::GameData) -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    s.sim.run_until(Date::new(1925, 2, 3));
    s
}

pub fn game(h: &mut H) -> &mut game::State {
    match &mut h.state_mut().screen {
        Screen::Game(g) => g,
        _ => panic!("not in a campaign"),
    }
}

/// Steps until `ok`; the limit only ends a test whose answer never comes.
pub fn until(h: &mut H, what: &str, ok: impl Fn(&mut H) -> bool) {
    let started = Instant::now();
    while !ok(h) {
        assert!(started.elapsed().as_secs() < 120, "{what}");
        std::thread::sleep(Duration::from_millis(25));
        h.run_steps(1);
    }
    h.run_steps(3);
}

/// Opens the campaign on an empty table with France.
pub fn open(h: &mut H, user: &Path, s: &Session) {
    let mut save = saves::create(&user.join("saves"), "Mesa", 7, Date::new(1925, 1, 1)).unwrap();
    save.meta.player = Some("GBR".into());
    std::fs::write(
        save.dir.join(saves::WORLD_FILE),
        s.save("test", "table").unwrap(),
    )
    .unwrap();
    saves::write(&save).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    until(h, "the table never came", |h| {
        h.state().shared.world.is_some() && game(h).snapshot().treaty_table.is_some()
    });
    h.state_mut().shared.keys.set_hint_mode(false);
    h.key_press(egui::Key::J);
    h.run_steps(4);
    let w = game(h).journal_window_mut();
    w.picked = Some(journal::TABLE.into());
    w.table = TableUi::with("GBR", "FRA");
    h.run_steps(4);
}

pub fn draft(h: &mut H) -> Proposal {
    game(h).journal_window_mut().table.draft.clone().unwrap().1
}

/// The account of the draft as it stands came back.
pub fn weighed(h: &mut H) {
    until(h, "the draft was never weighed", |h| {
        let p = draft(h);
        let snap = game(h).snapshot();
        snap.treaty_draft.is_some_and(|w| w.proposal == p)
    });
}

/// Where the first element that reads exactly `label` is, from the top.
pub fn place(h: &H, label: &str) -> Rect {
    let mut all: Vec<Rect> = h.query_all(by().label(label)).map(|n| n.rect()).collect();
    all.sort_by(|a, b| a.top().total_cmp(&b.top()));
    *all.first().unwrap_or_else(|| panic!("no \"{label}\""))
}

/// Presses on `from` and moves to `to`, the button still down.
pub fn lift(h: &mut H, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    h.run_steps(2);
    button(h, from, true);
    for k in 1..=6 {
        h.event(Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
        h.run_steps(1);
    }
    h.run_steps(1);
}

pub fn button(h: &mut H, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

pub fn drag(h: &mut H, from: Pos2, to: Pos2) {
    lift(h, from, to);
    button(h, to, false);
}
