//! A campaign opens behind the loading screen: the frames go on while it loads, the stages show and
//! fit from 960 × 540 to 1920 × 1080 in both languages, a damaged campaign goes back to the
//! campaigns; and before the first week closes the budget shows no figure as zero. One left while it
//! could not be saved stays open, and one left with a save in flight opens after it.

mod common;
use common::layout::*;

use std::time::Duration;

use bf_client::app::Transition;
use bf_client::government::Accounts;
use bf_client::points::{self, Kind, Point};
use bf_client::save_writer::InFlight;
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

/// Every file of the campaign, with what it holds.
fn files(dir: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut all = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.extend(files(&path));
        } else {
            all.insert(path.clone(), std::fs::read(path).unwrap());
        }
    }
    all
}

/// A restore point whose engine save holds `bytes`.
fn point(save: &Save, id: &str, date: Date, written: u64, bytes: &[u8]) {
    std::fs::create_dir_all(points::dir(save)).unwrap();
    std::fs::write(points::save_path(save, id), bytes).unwrap();
    let point = Point {
        id: id.into(),
        kind: Kind::Manual,
        name: None,
        date,
        written,
        bytes: 0,
    };
    points::record(save, point).unwrap();
}

/// Going back to a point that does not open leaves the campaign and all its points as they were,
/// byte by byte, and the screen says so. One that opens takes the campaign's place.
#[test]
fn a_point_that_does_not_open_leaves_the_campaign() {
    let home = user("bad-point");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    let save = campaign(&home, "BRA");
    h.state_mut().apply(Transition::Game(save.clone()), &ctx);
    h.state_mut().apply(Transition::Menu, &ctx);
    let world = std::fs::read(save.dir.join(saves::WORLD_FILE)).unwrap();
    let date = Date::new(1925, 2, 1);
    point(&save, "whole", date, 1, &world);
    point(&save, "cut", date, 2, &world[..world.len() / 2]);
    let before = files(&save.dir);

    // The newest point is the one picked.
    let back = |h: &mut H| {
        h.state_mut().apply(Transition::Saves, &ctx);
        h.run_steps(4);
        let name = by().role(Role::Button).label("Voltar a este ponto");
        let button = h.query_all(name).next();
        button.expect("the button of the point").click();
        h.run_steps(2);
        assert!(until(h, |h| !loading(h)), "never ended");
    };
    back(&mut h);
    assert!(matches!(h.state().screen, Screen::Saves(_)));
    let after = files(&save.dir);
    assert!(before.keys().eq(after.keys()), "files came or went");
    for (path, bytes) in &before {
        assert!(after[path] == *bytes, "{} changed", path.display());
    }
    let notice = h.state().shared.toasted().unwrap_or_default();
    assert!(
        notice.ends_with("o ponto está danificado. Ela ficou como estava"),
        "{notice}"
    );
    load(&mut h, saves::list(&home.join("saves")).remove(0));
    assert!(until(&mut h, |h| !loading(h)), "never ended");
    assert!(matches!(h.state().screen, Screen::Game(_)));

    h.state_mut().apply(Transition::Menu, &ctx);
    points::delete(&save, "cut").unwrap();
    std::fs::write(save.dir.join(saves::WORLD_FILE), b"half").unwrap();
    back(&mut h);
    assert!(matches!(h.state().screen, Screen::Game(_)));
    assert!(std::fs::read(save.dir.join(saves::WORLD_FILE)).unwrap() == world);
    let now = saves::list(&home.join("saves")).remove(0);
    assert_eq!(now.meta.date, date);
    let _ = std::fs::remove_dir_all(&home);
}

/// The same from inside the game, with the quick load: the campaign stays where the player was.
#[test]
fn a_quick_save_that_does_not_open_leaves_the_campaign() {
    let home = user("bad-quick");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    let save = campaign(&home, "BRA");
    h.state_mut().apply(Transition::Game(save.clone()), &ctx);
    h.run_steps(4);
    h.key_press(Key::F5);
    let saved = until(&mut h, |_| points::list(&save).len() == 1);
    assert!(saved, "no quick save");
    let quick = points::save_path(&save, points::QUICK);
    let whole = std::fs::read(&quick).unwrap();
    std::fs::write(&quick, &whole[..whole.len() / 2]).unwrap();
    h.key_press(Key::F9);
    h.run_steps(2);
    let left = until(&mut h, |h| matches!(h.state().screen, Screen::Saves(_)));
    assert!(left, "the point opened");
    let save = saves::list(&home.join("saves")).remove(0);
    assert_eq!(saves::readable(&save), saves::Readable::Yes);
    assert_eq!(points::list(&save).len(), 2);
    load(&mut h, save);
    assert!(until(&mut h, |h| !loading(h)), "never ended");
    assert!(matches!(h.state().screen, Screen::Game(_)));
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

/// Presses the button of this name.
fn press(h: &mut H, name: &str) {
    let button = by().role(Role::Button).label(name);
    h.query_all(button).next().expect(name).click();
    h.run_steps(4);
}

/// A campaign left with a save still on its way to the disk opens after it, on the world it wrote.
#[test]
fn a_campaign_opens_after_the_save_of_before() {
    let home = user("in-flight");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(960.0, 540.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    let save = campaign(&home, "BRA");
    h.state_mut().apply(Transition::Game(save), &ctx);
    let save = saves::list(&home.join("saves")).remove(0);
    let world = save.dir.join(saves::WORLD_FILE);
    let good = std::fs::read(&world).unwrap();
    std::fs::write(&world, b"half").unwrap();
    let flight = InFlight::to(vec![world.clone()]);
    load(&mut h, save);
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(50));
        h.run_steps(1);
        assert!(loading(&h), "it did not wait for the save");
    }
    std::fs::write(&world, good).unwrap();
    drop(flight);
    assert!(until(&mut h, |h| !loading(h)), "never loaded");
    assert!(matches!(h.state().screen, Screen::Game(_)));
    let _ = std::fs::remove_dir_all(&home);
}

/// Without a save of where the player is, the quick load does not leave the game.
#[test]
fn no_way_back_no_jump() {
    let home = user("no-way-back");
    let mut h = app(home.clone(), "pt-BR", egui::vec2(960.0, 540.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    let save = campaign(&home, "BRA");
    h.state_mut().apply(Transition::Game(save), &ctx);
    h.run_steps(4);
    let save = saves::list(&home.join("saves")).remove(0);
    let world = save.dir.join(saves::WORLD_FILE);
    let kinds = || -> Vec<Kind> { points::list(&save).iter().map(|p| p.kind).collect() };
    h.key_press(Key::F5);
    assert!(until(&mut h, |_| kinds() == [Kind::Quick]), "no quick save");
    // Nothing can be written over a folder.
    std::fs::remove_file(&world).unwrap();
    std::fs::create_dir(&world).unwrap();
    h.key_press(Key::F9);
    h.run_steps(4);
    assert!(matches!(h.state().screen, Screen::Game(_)), "it left");
    assert_eq!(kinds(), [Kind::Quick]);
    std::fs::remove_dir(&world).unwrap();
    h.key_press(Key::F9);
    h.run_steps(2);
    assert!(until(&mut h, |h| matches!(
        h.state().screen,
        Screen::Game(_)
    )));
    assert!(until(&mut h, |_| kinds().len() == 2), "{:?}", kinds());
    assert!(world.is_file());
    let _ = std::fs::remove_dir_all(&home);
}

/// A save that fails on the way out keeps the campaign open and asks; leaving without it, or once
/// it works, is the player's choice.
#[test]
fn a_campaign_that_does_not_save_is_not_dropped() {
    for (locale, exit, title, again, go, stay) in [
        (
            "pt-BR",
            "Sair para o menu principal",
            "A campanha não foi salva",
            "Tentar de novo",
            "Sair sem salvar",
            "Ficar no jogo",
        ),
        (
            "en",
            "Exit to main menu",
            "The campaign was not saved",
            "Try again",
            "Leave without saving",
            "Stay in the game",
        ),
    ] {
        let home = user(&format!("unsaved-{locale}"));
        let mut h = app(home.clone(), locale, egui::vec2(1280.0, 720.0));
        h.run_steps(4);
        let ctx = h.ctx.clone();
        let save = campaign(&home, "BRA");
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        let world = saves::list(&home.join("saves"))[0]
            .dir
            .join(saves::WORLD_FILE);
        let playing = |h: &H| matches!(h.state().screen, Screen::Game(_));
        // Nothing can be written over a folder.
        let kept = home.join("kept.lss");
        std::fs::rename(&world, &kept).unwrap();
        std::fs::create_dir(&world).unwrap();
        let leave = |h: &mut H| {
            h.key_press(Key::Escape);
            h.run_steps(4);
            press(h, exit);
        };
        leave(&mut h);
        assert!(playing(&h), "{locale}: dropped");
        let mut failures = Vec::new();
        for size in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            h.set_size(size.into());
            h.run_steps(4);
            assert!(says(&h, title), "{locale}: no word of it");
            let case = format!("{locale} {size:?}");
            failures.extend(check(&h, &case));
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        press(&mut h, again);
        assert!(playing(&h) && says(&h, title), "{locale}: still failing");
        // Escape stays, and opens nothing else.
        h.key_press(Key::Escape);
        h.run_steps(4);
        assert!(
            playing(&h) && !says(&h, title) && !says(&h, exit),
            "{locale}"
        );
        leave(&mut h);
        press(&mut h, stay);
        assert!(playing(&h) && !says(&h, title), "{locale}");
        leave(&mut h);
        std::fs::remove_dir(&world).unwrap();
        press(&mut h, again);
        assert!(matches!(h.state().screen, Screen::Menu), "{locale}: saved");
        assert!(world.is_file(), "{locale}");

        // Without saving: what was there stays.
        let save = saves::list(&home.join("saves")).remove(0);
        h.state_mut().apply(Transition::Game(save), &ctx);
        h.run_steps(4);
        std::fs::remove_file(&world).unwrap();
        std::fs::create_dir(&world).unwrap();
        leave(&mut h);
        press(&mut h, go);
        assert!(matches!(h.state().screen, Screen::Menu), "{locale}: left");
        assert!(world.is_dir(), "{locale}");
        let _ = std::fs::remove_dir_all(&home);
    }
}
