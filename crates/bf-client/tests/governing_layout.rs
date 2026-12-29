//! The Government folder on every logical screen in both languages, with who governs and the
//! characters on and off: no text runs into another or leaves the page, with a file open and
//! without; the files open under their rows and close there, and the links reach the Laws and the
//! Agendas.

mod common;
use common::layout::*;
#[path = "common/governing_case.rs"]
mod governing_case;
#[path = "common/rules_env.rs"]
mod rules_env;

use bf_client::app::Transition;
use bf_client::saves;
use bf_client::screens::Screen;
use bf_client::screens::government::Tab;
use bf_sim::characters::{CharactersFile, Role};
use bf_sim::game::{GameCommand, Session};
use governing_case::{DECREE, RULES, WAR, decree, open_folder, press, unsettle};
use laplace_schelling::calendar::Date;

type H = egui_kittest::Harness<'static, bf_client::App>;

fn game(h: &H) -> &bf_client::screens::game::State {
    match &h.state().screen {
        Screen::Game(g) => g,
        _ => panic!("not in a campaign"),
    }
}

fn has(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| n.label.contains(part))
}

/// A year into the campaign, after a measure of the legitimacy, with the longest name in office.
fn session(tag: &str, rules: &str) -> Session {
    let data = bf_sim::data::GameData::load_with(&root(), rules).expect("game data");
    let mut s = Session::new(
        data.new_world(),
        1925,
        Date::new(1925, 1, 1),
        2,
        Some(data.rules()),
    );
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    s.sim.run_until(Date::new(1926, 1, 9));
    s
}

/// The longest name a head of government of the country has in the file.
fn longest(tag: &str) -> String {
    let text = std::fs::read_to_string(root().join("data/history/characters.ron")).expect("file");
    let file: CharactersFile = ron::from_str(&text).expect("characters parse");
    (file.characters.iter())
        .filter(|c| matches!(c.role, Role::HeadOfGovernment) && c.country == tag)
        .map(|c| c.name.clone())
        .max_by_key(|n| n.chars().count())
        .expect("a head of government")
}

/// The campaign with its longest name in office; the date it was seated is before the measure.
fn seat(s: &mut Session, tag: &str) {
    let name = longest(tag);
    let text = std::fs::read_to_string(root().join("data/history/characters.ron")).expect("file");
    let file: CharactersFile = ron::from_str(&text).expect("characters parse");
    let i = (file.characters.iter())
        .position(|c| c.name == name && c.country == tag)
        .expect("the character");
    let world = s.sim.world_mut();
    let c = (world.countries.iter())
        .position(|(_, c)| c.tag == tag)
        .expect("the country");
    world.characters.characters[i].appeared = Some((1925, 2, 1));
    world.characters.characters[i].died = None;
    world.characters.heads[c] = Some(i as u16);
}

fn open(s: &Session, tag: &str, locale: &str, case: &str) -> (H, std::path::PathBuf) {
    let user = std::env::temp_dir().join(format!(
        "bf-governing-{case}-{locale}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&user);
    let mut save =
        saves::create(&user.join("saves"), "Governo", 1925, Date::new(1925, 1, 1)).unwrap();
    save.meta.player = Some(tag.into());
    save.meta.date = s.clock().date;
    std::fs::write(
        save.dir.join(saves::WORLD_FILE),
        s.save("test", "governing").unwrap(),
    )
    .unwrap();
    saves::write(&save).unwrap();
    let mut h = app(user.clone(), locale, egui::vec2(1280.0, 720.0));
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Transition::Game(save), &ctx);
    settle(&mut h);
    open_folder(&mut h);
    assert_eq!(game(&h).government_tab(), Some(Tab::Governing));
    (h, user)
}

fn every_size(h: &mut H, case: &str, failures: &mut Vec<String>) {
    for (w, hh) in SIZES {
        h.set_size(egui::vec2(w, hh));
        h.run_steps(4);
        let case = format!("{case} {w}×{hh}");
        failures.extend(check(h, &case));
        failures.extend(no_overlapping_text(h, &case));
    }
    h.set_size(egui::vec2(1280.0, 720.0));
    h.run_steps(4);
}

/// The words of the folder in a language: the group pressed, a word of its file, the head's office,
/// the law of the vote, the monuments, the side out of government and the word for a movement's
/// share of the street.
const WORDS: [(&str, [&str; 7]); 2] = [
    (
        "pt-BR",
        [
            "Trabalhadores: ",
            "Da renda, representa",
            "Chefe de governo: ",
            "Direito de voto: ",
            "Monumentos: ",
            "Fora do governo",
            "Na rua, da população",
        ],
    ),
    (
        "en",
        [
            "Workers: ",
            "Share of income it speaks for",
            "Head of government: ",
            "Voting rights: ",
            "Monuments: ",
            "Out of government",
            "In the street, of the people",
        ],
    ),
];

/// Whether the file of the row that starts with `row` shows from its first text, which has `first`,
/// right under the row or the head that stays for it; and the law of `link` still in sight.
fn from_its_start(h: &H, row: &str, first: &str, link: &str) -> Result<(), String> {
    let all = nodes(h);
    let find = |role: Option<egui::accesskit::Role>, part: &str| {
        let mut found = all.iter().filter(|n| {
            !n.scrolled && role.is_none_or(|r| n.role == r) && n.label.starts_with(part)
        });
        found.next_back().map(|n| (n.shown, n.rect))
    };
    let button = Some(egui::accesskit::Role::Button);
    let (head, _) = find(button, row).ok_or("the row is out of sight")?;
    let (shown, text) = find(None, first).ok_or("the start of the file is out of sight")?;
    if text.top() < head.bottom() - 1.0 || text.top() > head.bottom() + 24.0 {
        return Err(format!("row {head:?}, file from {text:?}"));
    }
    if shown.height() < text.height() - 1.0 {
        return Err(format!(
            "the start of the file is cut: {shown:?} of {text:?}"
        ));
    }
    if !link.is_empty() && find(button, link).is_none() {
        return Err(format!("{link:?} is out of sight"));
    }
    Ok(())
}

/// A file opens from its start on every width, the law a movement asks for stays with it, and on a
/// tall screen the folder is as tall as before once the file is closed.
#[test]
fn a_file_opens_from_its_start() {
    let env = rules_env::rules_env();
    let mut failures = Vec::new();
    for (tag, rules, row, first, link) in [
        ("GBR", RULES, "Trabalhadores: ", "Assalariados", ""),
        (
            "ESP",
            WAR,
            "Troca de regime: ",
            "Um governo que deixa",
            "Estado de partido único",
        ),
    ] {
        env.set(rules);
        let mut s = session(tag, rules);
        if tag == "ESP" {
            unsettle(&mut s, tag);
        }
        let (mut h, user) = open(&s, tag, "pt-BR", "start");
        for (w, hh) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0)] {
            h.set_size(egui::vec2(w, hh));
            settle(&mut h);
            let height = |h: &H| {
                let all = nodes(h);
                let window = all.iter().find(|n| n.label == "government");
                window.expect("the window").rect.height()
            };
            let before = height(&h);
            press(&mut h, row);
            settle(&mut h);
            h.run_steps(30);
            if let Err(e) = from_its_start(&h, row, first, link) {
                failures.push(format!("{tag} {w}: {e}"));
            }
            press(&mut h, row);
            settle(&mut h);
            if (height(&h) - before).abs() > 1.0 {
                failures.push(format!("{tag} {w}: {before} before, {} after", height(&h)));
            }
        }
        drop(h);
        let _ = std::fs::remove_dir_all(&user);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The part the movements take, in the sum of the legitimacy.
fn movements(locale: &str) -> &'static str {
    if locale == "en" {
        "Movements: "
    } else {
        "Movimentos: "
    }
}

#[test]
fn the_folder_reads_on_every_screen_with_its_rules_on_and_off() {
    let env = rules_env::rules_env();
    let mut failures = Vec::new();
    // With a head of government; without one in the data; close to a civil war; with a decree in
    // force; and with the rules off.
    for (case, tag, rules) in [
        ("head", "USA", RULES),
        ("on", "GBR", RULES),
        ("near", "ESP", WAR),
        ("decree", "GBR", DECREE),
        ("off", "GBR", ""),
    ] {
        env.set(rules);
        let mut s = session(tag, rules);
        let (seated, on) = (case == "head", case != "off");
        if seated {
            seat(&mut s, tag);
        }
        if case == "near" {
            unsettle(&mut s, tag);
        }
        if case == "decree" {
            decree(&mut s, tag);
        }
        for (locale, [group, income, head, vote, monuments, outside, street]) in WORDS {
            let name = format!("{locale} {case}");
            let (mut h, user) = open(&s, tag, locale, case);
            every_size(&mut h, &name, &mut failures);
            // What a rule that is off would say is not there, nor an empty place for it.
            // A country whose head has no name in the data still has the line.
            let title = if locale == "en" { "Decree" } else { "Decreto" };
            let decreed = nodes(&h).iter().any(|n| n.label.starts_with(title));
            if decreed != (case == "decree") {
                failures.push(format!("{name}: the decree's part, shown {decreed}"));
            }
            for (part, wanted) in [(head, on), (outside, on), (income, false)] {
                if has(&h, part) != wanted {
                    failures.push(format!("{name}: {part:?}, wanted {wanted}"));
                }
            }
            press(&mut h, group);
            every_size(&mut h, &format!("{name} group"), &mut failures);
            if !has(&h, income) {
                failures.push(format!("{name}: the group did not open its file"));
            }
            // The same row closes it.
            press(&mut h, group);
            if has(&h, income) {
                failures.push(format!("{name}: the group did not close its file"));
            }
            if seated {
                press(&mut h, head);
                every_size(&mut h, &format!("{name} head"), &mut failures);
                press(&mut h, head);
            }
            // The part of the legitimacy opens the list at the strongest movement, where one has
            // people in the street.
            let leads = nodes(&h).iter().any(|n| {
                n.role == egui::accesskit::Role::Button && n.label.starts_with(movements(locale))
            });
            if case == "near" && !leads {
                failures.push(format!("{name}: the movements' part leads nowhere"));
            }
            if leads {
                press(&mut h, movements(locale));
                if !has(&h, street) {
                    failures.push(format!("{name}: no movement opened from the sum"));
                }
                every_size(&mut h, &format!("{name} movement"), &mut failures);
            }
            press(&mut h, vote);
            if game(&h).government_tab() != Some(Tab::Laws) {
                failures.push(format!("{name}: the vote does not lead to its law"));
            }
            open_folder(&mut h);
            if has(&h, monuments) {
                press(&mut h, monuments);
                if game(&h).journal_window().is_none() {
                    failures.push(format!("{name}: the monuments do not open the Agendas"));
                }
            }
            drop(h);
            let _ = std::fs::remove_dir_all(&user);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
