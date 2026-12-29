//! The army by theatre, in the Defence folder, with the rules the player's own game opens with:
//! the theatres open on their contingents; those marked are joined, cut and named, and the
//! simulation does it; on a front they are held, and the foot says why. It fits every supported
//! logical screen, in both languages.

mod common;
use common::layout::*;

#[path = "common/war_case.rs"]
mod war_case;

use bf_client::app::Transition;
use bf_client::saves;
use bf_sim::game::{GameCommand, Session};
use egui::Key;
use egui_kittest::kittest::{NodeT, Queryable, by};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn has(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

/// Clicks what is not plain text and starts with `part`.
fn click(h: &mut H, part: &str) -> Result<(), String> {
    let found = h
        .query_all(by().label_contains(part))
        .find(|n| {
            let node = n.accesskit_node();
            let plain = node.role() == egui::accesskit::Role::Label;
            !plain && node.label().is_some_and(|l| l.starts_with(part))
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

/// The folder of the played campaign `s`, open on its first tab.
fn open(s: &Session, tag: &str, locale: &str) -> H {
    let name = format!("bf-contingents-{tag}-{locale}-{}", std::process::id());
    let user = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&user);
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Contingentes", 7, start).unwrap();
    save.meta.player = Some(tag.into());
    save.meta.date = s.clock().date;
    let bytes = s.save("test", "contingents").unwrap();
    std::fs::write(save.dir.join(saves::WORLD_FILE), bytes).unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user, locale, egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    let ready = |h: &H| h.state().shared.world.is_some() && h.state().shared.map.is_some();
    assert!(
        until(&mut h, ready),
        "{tag} {locale}: the campaign did not open"
    );
    for key in [Key::G, Key::T] {
        h.key_press(key);
        h.run_steps(4);
    }
    settle(&mut h);
    h
}

struct Texts {
    locale: &'static str,
    by_theatre: &'static str,
    /// The box of a theatre, and its line.
    all: &'static str,
    any: &'static str,
    europe: &'static str,
    /// What a contingent's line starts with.
    number: &'static str,
    total: &'static str,
    join: &'static str,
    split: &'static str,
    name: &'static str,
    save: &'static str,
    /// What is said of those on a front.
    held: &'static str,
    link: &'static str,
    /// What the war window's tab starts with.
    fronts: &'static str,
}

const PT: Texts = Texts {
    locale: "pt-BR",
    by_theatre: "Por teatro",
    all: "Marcar todos: Europa",
    any: "Marcar todos: ",
    europe: "Europa: ",
    number: "Nº ",
    total: "Total: ",
    join: "Juntar",
    split: "Dividir em 2",
    name: "Dar nome",
    save: "Gravar",
    held: "mande à reserva primeiro",
    link: "Ordens na aba Frentes",
    fronts: "Selecionar os contingentes",
};
const EN: Texts = Texts {
    locale: "en",
    by_theatre: "By theatre",
    all: "Mark all: Europe",
    any: "Mark all: ",
    europe: "Europe: ",
    number: "No. ",
    total: "Total: ",
    join: "Join",
    split: "Split in 2",
    name: "Name",
    save: "Save",
    held: "send them to the reserve first",
    link: "Orders in the Fronts tab",
    fronts: "Select its contingents",
};

/// How many contingents the total of the foot counts.
fn counted(h: &H, total: &str) -> Option<usize> {
    let all = nodes(h);
    let n = all.iter().find(|n| n.label.starts_with(total))?;
    n.label[total.len()..].split(' ').next()?.parse().ok()
}

#[test]
fn contingents_are_joined_cut_and_named_by_theatre() {
    let data = war_case::played(&root());
    let names = bf_sim::data::GameData::profile(&root().join("data"), "play").expect("play");
    // SAFETY: the only test of this binary; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var("BF_RULES", &names) };
    let start = Date::new(1925, 1, 1);
    let mut peace = Session::new(data.new_world(), 7, start, 1, Some(data.rules()));
    peace.submit(GameCommand::ChoosePlayer { tag: "GBR".into() });
    peace.sim.run_until(Date::new(1925, 2, 2));
    let world = peace.world();
    let gbr = world.countries.iter().position(|(_, c)| c.tag == "GBR");
    let cc = world.contingents.of(gbr.expect("Britain") as u16);
    let raised = cc.expect("the contingents").list.len();
    let war = war_case::brazil_at_war(&data);
    let mut failures = Vec::new();
    for t in [PT, EN] {
        if let Err(e) = at_peace(&peace, &t, raised, &mut failures) {
            failures.push(format!("{} at peace: {e}", t.locale));
        }
        if let Err(e) = on_a_front(&war, &t, &mut failures) {
            failures.push(format!("{} at war: {e}", t.locale));
        }
    }
    unsafe { std::env::remove_var("BF_RULES") };
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn at_peace(s: &Session, t: &Texts, raised: usize, out: &mut Vec<String>) -> Result<(), String> {
    let mut h = open(s, "GBR", t.locale);
    let case = |what: &str| format!("{} {what}", t.locale);
    fits(&mut h, &case("by type"), out);
    click(&mut h, t.by_theatre)?;
    if counted(&h, t.total) != Some(raised) {
        return Err(format!(
            "{:?} of {raised} contingents",
            counted(&h, t.total)
        ));
    }
    fits(&mut h, &case("by theatre"), out);
    click(&mut h, t.all)?;
    fits(&mut h, &case("marked"), out);
    // Joined into one, which stays marked and is then cut in two: nothing is left marked, and the
    // total says what the simulation did.
    click(&mut h, t.join)?;
    click(&mut h, t.split)?;
    let count = |h: &H| counted(h, t.total);
    if !until(&mut h, |h| count(h).is_some_and(|n| n < raised)) {
        return Err(format!("not joined: {:?} of {raised}", count(&h)));
    }
    settle(&mut h);
    let after = count(&h);
    // One of the two, named.
    click(&mut h, t.europe)?;
    click(&mut h, t.number)?;
    click(&mut h, t.name)?;
    fits(&mut h, &case("being named"), out);
    h.event(egui::Event::Text("Guarda".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    if !until(&mut h, |h| has(h, "Guarda · ")) {
        return Err("not named".into());
    }
    if count(&h).is_some() && count(&h) != after {
        return Err(format!("naming changed the count: {:?}", count(&h)));
    }
    fits(&mut h, &case("open and named"), out);
    Ok(())
}

/// Those on a front are neither joined nor cut: the foot says so and leads to the war window.
fn on_a_front(s: &Session, t: &Texts, out: &mut Vec<String>) -> Result<(), String> {
    let mut h = open(s, "BRA", t.locale);
    click(&mut h, t.by_theatre)?;
    click(&mut h, t.any)?;
    if !has(&h, t.held) {
        return Err(format!("no reason {:?}", t.held));
    }
    fits(&mut h, &format!("{} on a front", t.locale), out);
    click(&mut h, t.link)?;
    if !has(&h, t.fronts) {
        return Err(format!("the link does not open {:?}", t.fronts));
    }
    Ok(())
}
