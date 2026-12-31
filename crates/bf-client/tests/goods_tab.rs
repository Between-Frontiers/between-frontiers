//! The economy window's goods tab: a month in, the market's goods are listed, and the counts of the
//! filters add up; the search narrows them; a good opens on who makes it, "See in Buildings" goes
//! to the buildings tab on the maker, and "Build" to the works with it picked.

mod common;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_client::screens::economy::Tab;
use common::layout::{app, root};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use laplace_schelling::calendar::Date;

fn steps(h: &mut Harness<'_, bf_client::App>) {
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
    }
    common::layout::settle(h);
}

#[test]
fn the_market_is_read_good_by_good() {
    let user = std::env::temp_dir().join(format!("bf-goods-tab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let mut session = bf_sim::game::Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    session.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: "SWE".into() });
    while session.clock().date < Date::new(1925, 2, 15) {
        session.sim.step();
    }
    let mut save = saves::create(&user.join("saves"), "Bens", 1925, Date::new(1925, 1, 1)).unwrap();
    save.meta.player = Some("SWE".into());
    save.meta.date = session.clock().date;
    std::fs::write(
        save.dir.join(saves::WORLD_FILE),
        session.save("test", "Bens").unwrap(),
    )
    .unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), "en", egui::vec2(1600.0, 900.0));
    h.ctx.options_mut(|o| o.warn_on_id_clash = true);
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    let started = std::time::Instant::now();
    while h.state().shared.world.is_none() && started.elapsed().as_secs() < 30 {
        steps(&mut h);
    }
    steps(&mut h);
    h.key_press(egui::Key::N);
    steps(&mut h);
    h.get_by_label("Goods").click();
    steps(&mut h);
    // Every good stands one way or another: the counts add up to the whole.
    let count = |h: &Harness<'_, bf_client::App>, word: &str| -> usize {
        let start = format!("{word} (");
        let label = h
            .query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::Button))
            .filter_map(|n| n.accesskit_node().label())
            .find(|l| l.starts_with(&start))
            .unwrap_or_else(|| panic!("the filter {word}"));
        label[start.len()..].trim_end_matches(')').parse().unwrap()
    };
    let each: usize = ["Short", "From abroad", "Surplus", "In balance"]
        .iter()
        .map(|w| count(&h, w))
        .sum();
    assert_eq!(each, count(&h, "All"));
    // A local good: the way to the lens of works, with its maker picked.
    h.get_by_label("Transportation").scroll_to_me();
    steps(&mut h);
    h.get_by_label("Transportation").click();
    steps(&mut h);
    assert!(
        h.query_by_label("See on the map the states that lack it")
            .is_some(),
        "the way to the lens"
    );
    h.query_all(
        egui_kittest::kittest::by()
            .role(egui::accesskit::Role::Button)
            .label_contains("Build "),
    )
    .next()
    .expect("a maker of transport the state may order")
    .click();
    steps(&mut h);
    match &mut h.state_mut().screen {
        Screen::Game(g) => {
            assert!(g.economy_tab().is_none(), "the lens takes its place");
            let lens = g.build_lens().expect("the lens of works");
            assert!(lens.kind.is_some(), "a building picked");
        }
        _ => panic!("not in a campaign"),
    }
    h.key_press(egui::Key::N);
    steps(&mut h);
    h.get_by_label("Goods").click();
    steps(&mut h);
    // The list sorts by a number that has no column of its own.
    let sorts = egui_kittest::kittest::by().role(egui::accesskit::Role::ComboBox);
    h.get(sorts).click();
    steps(&mut h);
    h.get_by_label("Imports").click();
    steps(&mut h);
    let sorts = egui_kittest::kittest::by().role(egui::accesskit::Role::ComboBox);
    assert_eq!(h.get(sorts).value().as_deref(), Some("Imports"));
    // Iron ore is listed; the search narrows the list to it.
    assert!(
        h.query_by_label("Iron ore").is_some(),
        "the goods are listed"
    );
    h.query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput))
        .next()
        .expect("the search")
        .click();
    steps(&mut h);
    h.event(egui::Event::Text("iron".into()));
    steps(&mut h);
    assert!(h.query_by_label("Grain").is_none(), "the search narrows");
    h.get_by_label("Iron ore").click();
    steps(&mut h);
    h.query_all(egui_kittest::kittest::by().label_contains("see in Buildings"))
        .next()
        .expect("a maker of iron ore")
        .click();
    steps(&mut h);
    match &h.state().screen {
        Screen::Game(g) => {
            let (tab, open) = g.economy_tab().expect("the economy window");
            assert_eq!(tab, Tab::Buildings, "the buildings tab");
            assert!(open.is_some(), "on the maker");
        }
        _ => panic!("not in a campaign"),
    }
    let _ = std::fs::remove_dir_all(&user);
}

/// With a good of many users open, its price year by year included, the table still shows its
/// header and rows inside the window at every size.
#[test]
fn an_open_good_leaves_room_for_the_table() {
    let user = std::env::temp_dir().join(format!("bf-goods-card-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let data = bf_sim::data::GameData::load(&root()).expect("game data");
    let mut session = bf_sim::game::Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    session.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: "GBR".into() });
    // Two closed years, which the chart needs.
    while session.clock().date < Date::new(1927, 1, 20) {
        session.sim.step();
    }
    let mut save = saves::create(&user.join("saves"), "Bens", 1925, Date::new(1925, 1, 1)).unwrap();
    save.meta.player = Some("GBR".into());
    save.meta.date = session.clock().date;
    std::fs::write(
        save.dir.join(saves::WORLD_FILE),
        session.save("test", "Bens").unwrap(),
    )
    .unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), "en", egui::vec2(1600.0, 900.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    let started = std::time::Instant::now();
    while h.state().shared.world.is_none() && started.elapsed().as_secs() < 30 {
        steps(&mut h);
    }
    steps(&mut h);
    h.key_press(egui::Key::N);
    steps(&mut h);
    h.get_by_label("Goods").click();
    steps(&mut h);
    // The list goes in pages: the search finds the good on whichever it is, and is emptied after,
    // so that the table is measured full.
    let search = || egui_kittest::kittest::by().role(egui::accesskit::Role::TextInput);
    (h.query_all(search()).next().expect("the search")).click();
    steps(&mut h);
    h.event(egui::Event::Text("steel".into()));
    steps(&mut h);
    h.get_by_label("Steel").click();
    steps(&mut h);
    (h.query_all(search()).next().expect("the search")).click();
    steps(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.key_press(egui::Key::Backspace);
    steps(&mut h);
    assert!(h.query_by_label("78 of 78").is_some(), "the full list");
    assert!(
        h.query_by_label_contains("Price over base").is_some(),
        "the chart's line"
    );
    let mut failures = Vec::new();
    for (w, hh) in common::layout::SIZES {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(6);
        let case = format!("{w}×{hh}");
        let head = h
            .query_all(egui_kittest::kittest::by().role(egui::accesskit::Role::ColumnHeader))
            .map(|n| n.rect())
            .next();
        // The window ends above the screen's lower edge; the header needs a row's height more.
        match head {
            Some(r) if r.bottom() + 26.0 <= hh - 16.0 => {}
            r => failures.push(format!("{case}: the table's header at {r:?}")),
        }
        failures.extend(common::layout::check(&h, &case));
        failures.extend(common::layout::no_overlapping_text(&h, &case));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let _ = std::fs::remove_dir_all(&user);
}
