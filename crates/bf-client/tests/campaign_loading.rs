//! A campaign opens behind the loading screen: the frames go on while it loads, the stages show and
//! fit from 960 × 540 to 1920 × 1080 in both languages, a damaged campaign goes back to the
//! campaigns; and before the first week closes the budget shows no figure as zero.

mod common;
use common::layout::*;

use bf_client::app::Transition;
use bf_client::government::Accounts;
use bf_client::saves::{self, Save};
use bf_client::screens::Screen;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{Queryable, by};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn user(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bf-loading-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn campaign(user: &std::path::Path, tag: &str) -> Save {
    let start = Date::new(1925, 1, 1);
    let mut save = saves::create(&user.join("saves"), "Ordem e Progresso", 7, start).unwrap();
    save.meta.player = Some(tag.into());
    saves::write(&save).unwrap();
    save
}

fn load(h: &mut H, save: Save) {
    let ctx = h.ctx.clone();
    h.state_mut().load(save, &ctx);
}

fn says(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

fn loading(h: &H) -> bool {
    matches!(h.state().screen, Screen::Loading(_))
}

#[test]
fn a_campaign_loads_while_the_frames_go_on() {
    let mut failures = Vec::new();
    for (locale, stages) in [
        (
            "pt-BR",
            [
                "Lendo os dados do jogo",
                "Montando o mundo",
                "Fazendo as primeiras contas",
                "Gravando a campanha",
            ],
        ),
        (
            "en",
            [
                "Reading the game's data",
                "Building the world",
                "Working out the first figures",
                "Saving the campaign",
            ],
        ),
    ] {
        let home = user(locale);
        let mut h = app(home.clone(), locale, egui::vec2(1280.0, 720.0));
        h.run_steps(4);
        load(&mut h, campaign(&home, "BRA"));
        for size in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            h.set_size(size.into());
            h.run_steps(2);
            // The data alone takes longer than these frames.
            assert!(loading(&h), "{locale} {size:?}: loaded in the frame");
            let case = format!("{locale} {size:?}");
            for stage in stages {
                assert!(says(&h, stage), "{case}: no {stage}");
            }
            failures.extend(check(&h, &case));
            failures.extend(no_overlapping_text(&h, &case));
        }
        assert!(until(&mut h, |h| !loading(h)), "{locale}: never loaded");
        assert!(matches!(h.state().screen, Screen::Game(_)), "{locale}");
        let _ = std::fs::remove_dir_all(&home);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_damaged_campaign_goes_back_to_the_campaigns() {
    let home = user("damaged");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let save = campaign(&home, "BRA");
    std::fs::write(save.dir.join(saves::WORLD_FILE), b"not a world").unwrap();
    load(&mut h, save);
    assert!(until(&mut h, |h| !loading(h)), "never ended");
    assert!(matches!(h.state().screen, Screen::Saves(_)));
    let _ = std::fs::remove_dir_all(&home);
}

/// The tab of the budget. Another part of the page has the same name.
fn open_budget(h: &H) {
    let name = by().role(Role::Button).label("Orçamento");
    let tab = h.query_all(name).next();
    tab.expect("the tab of the budget").click();
}

/// On the day a campaign opens the budget shows what the rule expects of the first week, and says
/// so; after the first Monday the week's own accounts stand.
#[test]
fn the_first_week_is_expected_and_then_settled() {
    let home = user("week");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    let save = campaign(&home, "BRA");
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    settle(&mut h);
    h.key_press(Key::G);
    h.run_steps(4);
    open_budget(&h);
    h.run_steps(6);
    let note = "Previsão para a primeira semana";
    assert!(
        says(&h, note),
        "the budget does not say its figures are expected"
    );
    assert!(!says(&h, "US$ 0"), "a missing figure as zero");
    let failures = no_overlapping_text(&h, "first day");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let settled = |h: &H| match &h.state().screen {
        Screen::Game(g) => g
            .snapshot()
            .government
            .is_some_and(|g| g.accounts == Accounts::Settled),
        _ => false,
    };
    assert!(!settled(&h));
    h.key_press(Key::Escape);
    h.run_steps(4);
    h.key_press(Key::Space);
    assert!(until(&mut h, settled), "no week closed");
    h.key_press(Key::Space);
    h.run_steps(4);
    h.key_press(Key::G);
    h.run_steps(4);
    open_budget(&h);
    h.run_steps(6);
    assert!(!says(&h, note), "the note stays after the week closed");
    assert!(says(&h, "Imposto de renda"));
    let _ = std::fs::remove_dir_all(&home);
}
