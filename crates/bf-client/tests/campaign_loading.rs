//! A campaign opens behind the loading screen: the frames go on while it loads, the stages show and
//! fit from 960 × 540 to 1920 × 1080 in both languages, a damaged campaign goes back to the
//! campaigns; and before the first week closes the budget shows no figure as zero.

mod common;
use common::layout::*;

use std::time::Duration;

use bf_client::app::Transition;
use bf_client::government::Accounts;
use bf_client::saves::{self, Save};
use bf_client::screens::Screen;
use bf_client::screens::government::Tab;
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
    h.state_mut().load(save, None, &ctx);
}

/// Keeps the loading screen at the stage and after the time, or lets it go on.
fn hold(h: &mut H, at: Option<(usize, u64)>) {
    let Screen::Loading(state) = &mut h.state_mut().screen else {
        panic!("not loading");
    };
    state.held = at.map(|(stage, ms)| (stage, Duration::from_millis(ms)));
    h.run_steps(2);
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
                "Nova campanha: Ordem e Progresso",
                "Dados lidos",
                "Montando o mundo",
                "Fazer as primeiras contas",
                "Gravar a campanha",
                "Há 6 s nesta carga",
            ],
        ),
        (
            "en",
            [
                "New campaign: Ordem e Progresso",
                "Data read",
                "Building the world",
                "Work out the first figures",
                "Save the campaign",
                "Loading for 6 s",
            ],
        ),
    ] {
        let home = user(locale);
        let mut h = app(home.clone(), locale, egui::vec2(1280.0, 720.0));
        h.run_steps(4);
        load(&mut h, campaign(&home, "BRA"));
        // A short opening shows no sheet, and the time comes only in a long one.
        hold(&mut h, Some((1, 400)));
        assert!(!says(&h, stages[2]), "{locale}: the sheet flashes");
        hold(&mut h, Some((1, 2900)));
        assert!(says(&h, stages[2]) && !says(&h, stages[5]), "{locale}");
        hold(&mut h, Some((1, 6200)));
        for size in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            h.set_size(size.into());
            h.run_steps(2);
            assert!(loading(&h), "{locale} {size:?}: loaded in the frame");
            let case = format!("{locale} {size:?}");
            for stage in stages {
                assert!(says(&h, stage), "{case}: no {stage}");
            }
            failures.extend(check(&h, &case));
            failures.extend(no_overlapping_text(&h, &case));
        }
        hold(&mut h, None);
        assert!(until(&mut h, |h| !loading(h)), "{locale}: never loaded");
        assert!(matches!(h.state().screen, Screen::Game(_)), "{locale}");
        let _ = std::fs::remove_dir_all(&home);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Back to a point, and on with a saved campaign: the line says which.
#[test]
fn the_sheet_says_what_was_asked_for() {
    let home = user("asked");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(960.0, 540.0));
    h.run_steps(4);
    let save = campaign(&home, "BRA");
    load(&mut h, save.clone());
    assert!(until(&mut h, |h| !loading(h)), "never loaded");
    let ctx = h.ctx.clone();
    for (point, line) in [
        (None, "Continuando Ordem e Progresso"),
        (
            Some("Antes da crise".to_owned()),
            "Voltando ao ponto: Antes da crise",
        ),
    ] {
        h.state_mut().load(save.clone(), point, &ctx);
        hold(&mut h, Some((1, 1000)));
        assert!(says(&h, line), "no {line}");
        assert!(says(&h, "Abrindo o mundo salvo"));
    }
    hold(&mut h, None);
    assert!(until(&mut h, |h| !loading(h)), "never loaded");
    let _ = std::fs::remove_dir_all(&home);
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
    let notice = h.state().shared.toasted().unwrap_or_default();
    assert!(
        notice.ends_with("o arquivo não é um save deste jogo"),
        "{notice}"
    );
    let _ = std::fs::remove_dir_all(&home);
}

/// A campaign played whose world file is gone does not start over: it goes back to the campaigns,
/// which say so, nothing is written in its folder, and the file put back opens it.
#[test]
fn a_campaign_whose_world_is_gone_is_not_started_over() {
    let home = user("gone");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let new = campaign(&home, "BRA");
    let world = new.dir.join(saves::WORLD_FILE);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(new.clone()), &ctx);
    assert!(matches!(h.state().screen, Screen::Game(_)));
    let save = saves::list(&home.join("saves")).remove(0);
    assert!(save.meta.started, "its first save does not mark it");
    let kept = home.join("kept.lss");
    std::fs::rename(&world, &kept).unwrap();
    let files = |save: &Save| {
        let read = |e: std::io::Result<std::fs::DirEntry>| {
            let path = e.unwrap().path();
            (path.clone(), std::fs::read(path).ok())
        };
        let mut all: Vec<_> = std::fs::read_dir(&save.dir).unwrap().map(read).collect();
        all.sort();
        all
    };
    let before = files(&save);

    // The copy of when it was created does not know it was played: the file on disk does.
    load(&mut h, new);
    assert!(until(&mut h, |h| !loading(h)), "never ended");
    assert_eq!(files(&save), before, "an old copy started it over");

    load(&mut h, save.clone());
    assert!(until(&mut h, |h| !loading(h)), "never ended");
    assert!(matches!(h.state().screen, Screen::Saves(_)));
    let notice = h.state().shared.toasted().unwrap_or_default();
    assert!(
        notice.contains("falta o arquivo do mundo") && notice.contains("nada foi gravado"),
        "{notice}"
    );
    assert_eq!(files(&save), before, "something was written in its folder");
    h.run_steps(4);
    assert!(says(&h, "Falta o arquivo do mundo"), "the card is silent");
    let name = by().role(Role::Button).label("Ordem e Progresso");
    h.query_all(name).next().expect("the campaign").click();
    h.run_steps(4);
    assert!(says(&h, "O jogo não começou outra no lugar"));
    let failures = no_overlapping_text(&h, "world gone");
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    std::fs::rename(&kept, &world).unwrap();
    load(&mut h, save);
    assert!(until(&mut h, |h| !loading(h)), "never loaded");
    assert!(matches!(h.state().screen, Screen::Game(_)));
    let _ = std::fs::remove_dir_all(&home);
}

/// The key of the government opens its first folder, the budget. The icon of the rack with that
/// name would close it again.
fn open_budget(h: &mut H) {
    h.key_press(Key::G);
    h.run_steps(10);
    let Screen::Game(g) = &h.state().screen else {
        panic!("no game");
    };
    assert_eq!(g.government_tab(), Some(Tab::Budget));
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
    open_budget(&mut h);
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
    open_budget(&mut h);
    assert!(!says(&h, note), "the note stays after the week closed");
    assert!(says(&h, "Imposto de renda"));
    let _ = std::fs::remove_dir_all(&home);
}
