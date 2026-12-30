//! Shortcuts you can find: F1 opens the sheet of keys over any window and Escape closes the
//! sheet alone; the sheet's search narrows it; the main windows open with one key, the same that
//! shows on their buttons after Alt.

mod common;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_client::screens::government::Tab;
use common::layout::app;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

fn steps(h: &mut Harness<'_, bf_client::App>) {
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run_steps(1);
    }
    common::layout::settle(h);
}

fn open(h: &Harness<'_, bf_client::App>) -> Vec<&'static str> {
    match &h.state().screen {
        Screen::Game(g) => g.open_windows(),
        _ => Vec::new(),
    }
}

#[test]
fn the_keys_are_found_and_answer() {
    let user = std::env::temp_dir().join(format!("bf-shortcuts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&user);
    let mut h = app(user.clone(), "en", egui::vec2(1600.0, 900.0));
    // As in a debug build: two widgets with one id fail the test in release too.
    h.ctx.options_mut(|o| o.warn_on_id_clash = true);
    h.run_steps(4);
    let mut save = saves::create(
        &user.join("saves"),
        "Keys",
        7,
        laplace_schelling::calendar::Date::new(1925, 1, 1),
    )
    .unwrap();
    save.meta.player = Some("SWE".into());
    saves::write(&save).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    let started = std::time::Instant::now();
    while h.state().shared.world.is_none() && started.elapsed().as_secs() < 20 {
        steps(&mut h);
    }
    steps(&mut h);
    // One key for each main window.
    for (key, window) in [
        (egui::Key::N, "economy"),
        (egui::Key::K, "war"),
        (egui::Key::I, "influence"),
        (egui::Key::G, "government"),
    ] {
        h.key_press(key);
        steps(&mut h);
        assert_eq!(open(&h), vec![window], "{key:?} opens {window}");
    }
    // The keys show only after Alt, and they are the real ones: the letter that opens a window
    // without the tips opens it with them.
    let code = |h: &Harness<'_, bf_client::App>, id: &str| {
        h.state().shared.keys.code_of(id).map(str::to_owned)
    };
    assert_eq!(code(&h, "window.economy"), None, "no key shows before Alt");
    h.key_press(egui::Key::AltLeft);
    steps(&mut h);
    for (id, key) in [
        ("time.pause", "Space"),
        ("window.economy", "N"),
        ("window.menu", "F10"),
        ("gov.tab_budget", "B"),
        ("gov.tab_works", "Shift+B"),
    ] {
        assert_eq!(code(&h, id).as_deref(), Some(key), "{id}");
    }
    let tab = |h: &Harness<'_, bf_client::App>| match &h.state().screen {
        Screen::Game(g) => g.government_tab(),
        _ => None,
    };
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::B);
    steps(&mut h);
    assert_eq!(tab(&h), Some(Tab::Works), "Shift+B is the works' key");
    h.key_press(egui::Key::B);
    steps(&mut h);
    assert_eq!(tab(&h), Some(Tab::Budget), "B is the budget's");
    h.key_press(egui::Key::N);
    steps(&mut h);
    assert_eq!(open(&h), vec!["economy"], "N, with the tips lit");
    h.key_press(egui::Key::Escape);
    steps(&mut h);
    assert_eq!(code(&h, "window.economy"), None, "Escape puts them out");
    h.key_press(egui::Key::G);
    steps(&mut h);
    assert_eq!(open(&h), vec!["government"]);
    // F1 over the government: the sheet, with every key; the search narrows it.
    h.key_press(egui::Key::F1);
    steps(&mut h);
    assert_eq!(open(&h), vec!["government", "keys-sheet"]);
    assert!(
        h.query_by_label("Pause or resume").is_some(),
        "the pause on the sheet"
    );
    h.event(egui::Event::Text("research".into()));
    steps(&mut h);
    assert!(
        h.query_by_label("Pause or resume").is_none(),
        "the search narrows"
    );
    // Escape leaves the search, and then closes the sheet alone.
    for _ in 0..2 {
        h.key_press(egui::Key::Escape);
        steps(&mut h);
    }
    assert_eq!(
        open(&h),
        vec!["government"],
        "Escape closes the sheet, not the window"
    );
    let _ = std::fs::remove_dir_all(&user);
}
