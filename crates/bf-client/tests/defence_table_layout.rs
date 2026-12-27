//! The table of the defence folder: an origin opens on its types, a domain counts its units over
//! the country's total, types of two origins are marked and disbanded in one step, and the men of
//! an order stand under the total with the way to the queue. It fits from 960 × 540 to 4K in both
//! languages, open and closed.

mod common;
use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_sim::game::GameCommand;
use common::layout::*;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

/// A line or a button that starts with `part`: the gauges name types too, after their own name.
fn has(h: &H, part: &str) -> bool {
    h.query_all(by().label_contains(part)).any(|n| {
        let node = n.accesskit_node();
        // Plain text says itself in its value.
        let said = node.label().or_else(|| node.value());
        said.is_some_and(|l| l.starts_with(part))
    })
}

/// Clicks what is not plain text and starts with `part`.
fn click(h: &mut H, part: &str) -> Result<(), String> {
    let found = h
        .query_all(by().label_contains(part))
        .find(|n| {
            let node = n.accesskit_node();
            node.role() != Role::Label && node.label().is_some_and(|l| l.starts_with(part))
        })
        .map(|n| n.click());
    h.run_steps(4);
    h.event(egui::Event::PointerGone);
    settle(h);
    found.ok_or_else(|| format!("no {part:?} to click"))
}

fn fits(h: &mut H, what: &str, failures: &mut Vec<String>) {
    for (w, hh) in SIZES {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        let case = format!("{w}×{hh} {what}");
        failures.extend(check(h, &case));
        failures.extend(no_overlapping_text(h, &case));
    }
    h.set_size(egui::vec2(1600.0, 900.0));
    h.run_steps(4);
}

struct Texts {
    locale: &'static str,
    home: &'static str,
    infantry: &'static str,
    sea: &'static str,
    battleships: &'static str,
    all: &'static str,
    navy: &'static str,
    subtotal: &'static str,
    total: &'static str,
    strategic: &'static str,
    none: &'static str,
    /// The way to the marks a filter hides, one and two of them.
    out: [&'static str; 2],
    ask: &'static str,
    yes: &'static str,
    depot: &'static str,
    forming: &'static str,
    queue: &'static str,
    back: &'static str,
}

const PT: Texts = Texts {
    locale: "pt-BR",
    home: "Terra, na metrópole:",
    infantry: "Infantaria:",
    sea: "Mar",
    battleships: "Encouraçados:",
    all: "Todos",
    navy: "Marinha, 1 marcado",
    subtotal: "Subtotal: Mar",
    total: "Total nacional:",
    strategic: "Estratégico",
    none: "Nenhuma força estratégica em serviço.",
    out: ["1 fora do filtro · Infantaria ›", "2 fora do filtro ›"],
    ask: "Dissolver 2 tipos",
    yes: "Dissolver ",
    depot: "Volta ao depósito",
    forming: "Em formação",
    queue: "Encomendas",
    back: "‹ Efetivo",
};
const EN: Texts = Texts {
    locale: "en",
    home: "Land, in the metropole:",
    infantry: "Infantry:",
    sea: "Sea",
    battleships: "Battleships:",
    all: "All",
    navy: "Navy, 1 marked",
    subtotal: "Subtotal: Sea",
    total: "National total:",
    strategic: "Strategic",
    none: "No strategic forces in service.",
    out: [
        "1 outside the filter · Infantry ›",
        "2 outside the filter ›",
    ],
    ask: "Disband 2 types",
    yes: "Disband ",
    depot: "Back to the depot",
    forming: "In formation",
    queue: "Orders",
    back: "‹ Strength",
};

#[test]
fn the_table_opens_filters_marks_and_leads_to_its_steps() {
    // SAFETY: the only test of this binary; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("BF_RULES", "forces") };
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let start = Date::new(1925, 1, 1);
    let mut s = bf_sim::game::Session::new(data.new_world(), 7, start, 1, Some(data.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    s.submit(GameCommand::OrderForces {
        tag: "GBR".into(),
        unit: "infantry".into(),
        elements: 20,
        colonial: false,
    });
    while s.clock().date < Date::new(1925, 2, 2) {
        s.sim.step();
    }
    let mut failures = Vec::new();
    for t in [PT, EN] {
        let mut wrong = Vec::new();
        run(&s, &t, &mut wrong);
        failures.extend(wrong.into_iter().map(|x| format!("{}: {x}", t.locale)));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn run(s: &bf_sim::game::Session, t: &Texts, failures: &mut Vec<String>) {
    let user = std::env::temp_dir().join(format!(
        "bf-defence-table-{}-{}",
        t.locale,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&user);
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Defesa", 7, start).unwrap();
    save.meta.player = Some("GBR".into());
    save.meta.date = s.clock().date;
    std::fs::write(
        save.dir.join(saves::WORLD_FILE),
        s.save("test", "table").unwrap(),
    )
    .unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), t.locale, egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    for key in [Key::G, Key::T] {
        h.key_press(key);
        h.run_steps(4);
    }
    settle(&mut h);
    let said = |h: &H, part: &str, on: bool, when: &str| {
        (has(h, part) != on).then(|| {
            let not = if on { "no" } else { "still" };
            format!("{when}: {not} {part:?}")
        })
    };
    // Closed: the origins, the total, and the men of the order out of it.
    failures.extend(said(&h, t.home, true, "closed"));
    failures.extend(said(&h, t.infantry, false, "closed"));
    failures.extend(said(&h, t.total, true, "closed"));
    failures.extend(said(&h, t.forming, true, "closed"));
    fits(&mut h, "closed", failures);
    failures.extend(click(&mut h, t.home).err());
    failures.extend(said(&h, t.infantry, true, "open"));
    failures.extend(click(&mut h, t.infantry).err());
    // A domain shows its types at once, and its sum over the country's.
    failures.extend(click(&mut h, t.sea).err());
    failures.extend(said(&h, t.home, false, "at sea"));
    failures.extend(said(&h, t.subtotal, true, "at sea"));
    failures.extend(said(&h, t.out[0], true, "at sea"));
    failures.extend(said(&h, t.total, true, "at sea"));
    failures.extend(click(&mut h, t.battleships).err());
    fits(&mut h, "at sea", failures);
    failures.extend(click(&mut h, t.strategic).err());
    failures.extend(said(&h, t.none, true, "strategic"));
    fits(&mut h, "strategic", failures);
    // The marks and the open lines stay through the filters, and the link leads to them.
    failures.extend(click(&mut h, t.out[1]).err());
    failures.extend(said(&h, t.infantry, true, "at the mark"));
    failures.extend(said(&h, t.out[1], false, "at the mark"));
    failures.extend(click(&mut h, t.all).err());
    failures.extend(said(&h, t.infantry, true, "back in all"));
    failures.extend(said(&h, t.navy, true, "back in all"));
    fits(&mut h, "open and marked", failures);
    // The way back keeps them; so does the step.
    failures.extend(click(&mut h, t.ask).err());
    failures.extend(said(&h, t.depot, true, "disbanding"));
    fits(&mut h, "disbanding", failures);
    failures.extend(click(&mut h, t.back).err());
    failures.extend(said(&h, t.ask, true, "back from the step"));
    // The order's men lead to the queue.
    failures.extend(click(&mut h, t.forming).err());
    failures.extend(said(&h, t.queue, true, "orders"));
    failures.extend(said(&h, t.total, false, "orders"));
    fits(&mut h, "orders", failures);
    failures.extend(click(&mut h, t.back).err());
    failures.extend(click(&mut h, t.ask).err());
    // Confirmed, both types lose an element.
    let forces = |h: &H| match &h.state().screen {
        Screen::Game(g) => g.snapshot().forces.expect("forces"),
        _ => panic!("not in a campaign"),
    };
    let elements = |h: &H, unit: &str| -> f64 {
        let f = forces(h);
        let of = f.rows.iter().filter(|r| r.unit == unit);
        of.map(|r| r.elements).sum()
    };
    let before = ["infantry", "battleship"].map(|u| elements(&h, u));
    let stock = forces(&h).stock;
    let yes = h
        .query_all(by().role(Role::Button).label_contains(t.yes))
        .next()
        .map(|n| n.click());
    if yes.is_none() {
        failures.push("no confirming button".into());
        return;
    }
    h.run_steps(4);
    failures.extend(said(&h, t.total, true, "confirmed"));
    failures.extend(said(&h, t.ask, false, "confirmed"));
    h.key_press(Key::Space);
    let started = std::time::Instant::now();
    while forces(&h).stock == stock && started.elapsed().as_secs() < 30 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run_steps(1);
    }
    h.key_press(Key::Space);
    h.run_steps(4);
    let after = ["infantry", "battleship"].map(|u| elements(&h, u));
    // The order may have brought some infantry in meanwhile; a ship takes months.
    if after[1] > before[1] - 0.9 || after[0] >= before[0] + 0.5 {
        failures.push(format!("disbanded {before:?} → {after:?}"));
    }
    drop(h);
    let _ = std::fs::remove_dir_all(&user);
}
