//! The Government folder on every logical screen in both languages, with who governs and the
//! characters on and off: no text runs into another or leaves the page, with a file open and
//! without; the files open and lead back, and the links reach the Laws and the Agendas.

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
use governing_case::{RULES, open_folder, press};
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

/// The words of the folder in a language: the clout's caption, the group and the movement pressed,
/// the way back, the head's office, the law of the vote, the monuments, and the two sides.
const WORDS: [(&str, [&str; 6]); 2] = [
    (
        "pt-BR",
        [
            "Trabalhadores: ",
            "Movimentos",
            "Chefe de governo: ",
            "Direito a voto: ",
            "Monumentos concluídos: ",
            "Fora do governo",
        ],
    ),
    (
        "en",
        [
            "Workers: ",
            "Movements",
            "Head of government: ",
            "Right to vote: ",
            "Finished monuments: ",
            "Out of government",
        ],
    ),
];

#[test]
fn the_folder_reads_on_every_screen_with_its_rules_on_and_off() {
    let env = rules_env::rules_env();
    let mut failures = Vec::new();
    // With a head of government; without one in the data; and with the rules off.
    for (case, tag, rules) in [
        ("head", "USA", RULES),
        ("on", "GBR", RULES),
        ("off", "GBR", ""),
    ] {
        env.set(rules);
        let mut s = session(tag, rules);
        let (seated, on) = (case == "head", case != "off");
        if seated {
            seat(&mut s, tag);
        }
        for (locale, [group, movements, head, vote, monuments, outside]) in WORDS {
            let name = format!("{locale} {case}");
            let (mut h, user) = open(&s, tag, locale, case);
            every_size(&mut h, &name, &mut failures);
            // What a rule that is off would say is not there, nor an empty place for it.
            for (part, wanted) in [(head, seated), (outside, on)] {
                if has(&h, part) != wanted {
                    failures.push(format!("{name}: {part:?}, wanted {wanted}"));
                }
            }
            press(&mut h, group);
            every_size(&mut h, &format!("{name} group"), &mut failures);
            press(&mut h, movements);
            if seated {
                press(&mut h, head);
                every_size(&mut h, &format!("{name} head"), &mut failures);
                press(&mut h, movements);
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
