//! The tariff by good: a good is found by a few letters without opening its category, with its rate
//! ready to be typed; the filters add up and one rate goes to exactly the goods they leave; the
//! good's page in the economy leads to its rate, and back.

mod common;
use common::layout::*;
#[path = "common/many_works.rs"]
mod many_works;
use many_works::{TAG, campaign};

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_sim::econ::customs::TariffTable;
use egui::{Key, Modifiers};
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn click(h: &mut H, label: &str) {
    let n = h.query_all(by().label(label)).next();
    n.unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    h.run_steps(8);
    h.query_all(by().label(label)).next().unwrap().click();
    h.run_steps(4);
    settle(h);
}

/// The label that starts with `start` and the number in it: "Falta (12)".
fn counted(h: &H, start: &str) -> (String, usize) {
    let label = nodes(h)
        .into_iter()
        .map(|n| n.label)
        .find(|l| l.starts_with(start) && l.chars().any(|c| c.is_ascii_digit()))
        .unwrap_or_else(|| panic!("no {start}"));
    let n: String = label.chars().filter(char::is_ascii_digit).collect();
    let n = n.parse().unwrap();
    (label, n)
}

fn search(h: &mut H, text: &str) {
    let id = egui::Id::unique("tariff-goods-search");
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(3);
}

/// The table as the player set it, the game being paused.
fn table(h: &H) -> TariffTable {
    let Screen::Game(g) = &h.state().screen else {
        panic!("not in the game");
    };
    let drafts = g.government_drafts().expect("the government's window");
    drafts.tariffs.clone().unwrap_or_default()
}

#[test]
fn a_good_is_found_by_name_and_the_filters_take_one_rate() {
    let mut s = campaign(0);
    s.sim.run_until(Date::new(1925, 3, 3));
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let index = |key: &str| {
        let at = data.catalogue.goods.iter().position(|g| g.key == key);
        at.unwrap_or_else(|| panic!("no {key}"))
    };
    let coal = index("coal");

    let user = std::env::temp_dir().join(format!("bf-tariff-goods-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Tarifas", 7, start).unwrap();
    save.meta.player = Some(TAG.into());
    let world = save.dir.join(saves::WORLD_FILE);
    std::fs::write(world, s.save("test", "tariffs").unwrap()).unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), "pt-BR", egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    settle(&mut h);
    h.key_press(Key::G);
    h.run_steps(4);
    h.key_press_modifiers(Modifiers::SHIFT, Key::T);
    h.run_steps(4);
    settle(&mut h);

    // A few letters, without the accent, and Enter: the rate is a field, all of it marked.
    search(&mut h, "carv");
    h.key_press(Key::Enter);
    h.run_steps(6);
    settle(&mut h);
    assert_eq!(table(&h), TariffTable::default(), "nothing is set yet");
    h.event(egui::Event::Text("7,5".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    settle(&mut h);
    let now = table(&h);
    assert_eq!(now.good(coal), Some(Fixed::from_ratio(75, 1000)), "{now:?}");
    assert_eq!(now.goods.len(), 1, "no other good changed: {now:?}");

    // What the country does not make: one rate for all of it, and for nothing else.
    search(&mut h, " ");
    let (label, n) = counted(&h, "Não produzimos (");
    assert!(n > 1, "{n} goods not made in Brazil");
    click(&mut h, &label);
    let (label, to) = counted(&h, "Aplicar a ");
    assert_eq!(to, n, "the button says how many");
    let mut failures = Vec::new();
    for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        failures.extend(check(&h, &format!("{w}×{hh}")));
    }
    click(&mut h, &label);
    let all = table(&h);
    let others = all.goods.iter().filter(|(g, _)| usize::from(*g) != coal);
    let others = others.count();
    assert!(others == n || others + 1 == n, "{others} set of {n}");
    // With the goods fixed as well: the filters add up.
    let (label, fixed) = counted(&h, "Tarifa fixada (");
    assert!(fixed <= n, "{fixed} fixed among the {n} not made");
    click(&mut h, &label);
    assert_eq!(counted(&h, "Aplicar a ").1, fixed);

    // The good's name leads to its page, and the page back to the rate, in its category.
    for start in ["Não produzimos (", "Tarifa fixada ("] {
        let (label, _) = counted(&h, start);
        click(&mut h, &label);
    }
    search(&mut h, "carvao");
    h.key_press(Key::Escape);
    h.run_steps(4);
    click(&mut h, "Carvão");
    let Screen::Game(g) = &h.state().screen else {
        panic!("not in the game");
    };
    assert!(
        g.government_window().is_none(),
        "the economy took its place"
    );
    click(&mut h, "Tarifa de importação deste bem");
    let Screen::Game(g) = &h.state().screen else {
        panic!("not in the game");
    };
    assert!(g.government_window().is_some(), "the trade tab is open");
    let coal = nodes(&h).into_iter().find(|n| n.label == "Carvão");
    let row = coal.expect("the good's row").rect;
    assert!(h.ctx.content_rect().contains_rect(row), "in sight: {row:?}");
    let _ = std::fs::remove_dir_all(&user);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
