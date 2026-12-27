//! Laws that ask for a technology (switch `law_needs_tech`, docs/politics.pt-BR.md, "Lei presa a
//! pesquisa") on the real scenario of 1925: the lock is on entering a law, never on keeping it, and
//! every road into a law meets it.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Rules, Session};
use bf_sim::politics::Politics;
use bf_sim::polity::Enactor;
use bf_sim::research::Stage;
use laplace_schelling::Date;

const SWITCHES: &str = "characters,government_programmes,law_needs_tech";

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(SWITCHES))
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// The rules with `laws` asking for the web in its industrial stage, which nobody has in 1925.
fn asking_the_web(laws: &[&str]) -> Rules {
    let mut p: Politics = data().politics.as_deref().unwrap().clone();
    for l in laws {
        let i = p.law(l).unwrap();
        p.laws[i].requires = Some(("world_wide_web".into(), Stage::Industrial));
    }
    let mut rules = data().rules();
    p.ask_technologies(rules.tree.as_deref().unwrap()).unwrap();
    rules.politics = Some(Arc::new(p));
    rules
}

/// `w` from `from` to the day after `until`.
fn run(
    w: &GameWorld,
    rules: Rules,
    from: Date,
    until: Date,
    ask: Option<(&str, u16)>,
) -> GameWorld {
    let mut s = Session::new(w.clone(), 1925, from, 2, Some(rules));
    if let Some((tag, law)) = ask {
        s.submit(GameCommand::SetLaw {
            tag: tag.into(),
            law,
        });
    }
    s.sim.run_until(until);
    s.world().clone()
}

/// A country of 1925 without a radio of its own, by whether it holds the law of the state's radio.
fn without_radio(w: &GameWorld, holds: bool) -> String {
    let p = data().politics.as_ref().unwrap();
    let (g, law) = (
        p.group("broadcasting").unwrap(),
        p.law("state_broadcasting").unwrap(),
    );
    (0..w.politics.laws.len())
        .find(|&c| {
            !p.law_open(&w.research, c, law)
                && (w.politics.law_in_force(c, g) == Some(law as u16)) == holds
        })
        .map(|c| w.countries.iter().nth(c).unwrap().1.tag.clone())
        .unwrap()
}

#[test]
fn off_no_law_asks_for_anything() {
    let d = load("");
    let (p, w) = (d.politics.as_ref().unwrap(), d.new_world());
    assert!(!d.switches.law_needs_tech);
    for c in 0..w.politics.laws.len() {
        assert!((0..p.laws.len()).all(|l| p.law_open(&w.research, c, l)));
    }
}

#[test]
fn a_command_enters_the_law_only_with_the_technology() {
    let p = data().politics.as_ref().unwrap();
    let mut w = data().new_world();
    let law = p.law("state_broadcasting").unwrap() as u16;
    let g = p.group("broadcasting").unwrap();
    let tag = without_radio(&w, false);
    let c = index(&w, &tag);
    let (start, next) = (Date::new(1925, 1, 1), Date::new(1925, 1, 3));

    let shut = run(&w, data().rules(), start, next, Some((&tag, law)));
    assert_ne!(shut.politics.law_in_force(c, g), Some(law));
    assert_eq!(shut.politics.pending_laws(c).count(), 0, "no request waits");

    let radio = data().rules().tree.as_ref().unwrap().tech("radio").unwrap();
    w.research.stage[c][radio] = Stage::Prototype;
    let open = run(&w, data().rules(), start, next, Some((&tag, law)));
    assert_eq!(open.politics.law_in_force(c, g), Some(law));
}

#[test]
fn who_holds_the_law_keeps_it() {
    let w = data().new_world();
    let g = data()
        .politics
        .as_ref()
        .unwrap()
        .group("broadcasting")
        .unwrap();
    let c = index(&w, &without_radio(&w, true));
    let after = run(
        &w,
        data().rules(),
        Date::new(1925, 12, 31),
        Date::new(1926, 1, 3),
        None,
    );
    assert_eq!(
        after.politics.law_in_force(c, g),
        w.politics.law_in_force(c, g)
    );
}

/// The laws of a group all shut but the one in force: the movement for one of them neither grows
/// nor weighs on the consent.
#[test]
fn a_movement_does_not_press_for_a_shut_law() {
    let p = data().politics.as_ref().unwrap();
    let k = p
        .movements
        .iter()
        .position(|m| m.key == "labour_rights")
        .unwrap();
    let all: Vec<&str> = (p.laws.iter())
        .filter(|l| p.groups[usize::from(l.group)].key == "unions")
        .map(|l| l.key.as_str())
        .collect();
    let mut w = data().new_world();
    let c = index(&w, "BRA");
    w.politics.movements[c][k].support = 400;
    let january = |rules| {
        run(
            &w,
            rules,
            Date::new(1925, 12, 31),
            Date::new(1926, 1, 3),
            None,
        )
    };
    let (free, shut) = (january(data().rules()), january(asking_the_web(&all)));
    let m = |w: &GameWorld| w.politics.movements[c][k];
    assert_eq!(m(&shut).pressure, 0);
    assert!(m(&shut).support < 400, "{:?}", m(&shut));
    assert!(shut.politics.legitimacy(c) > free.politics.legitimacy(c));
}

/// Italy's list begins with the unions of the state: shut, the next one takes its turn.
#[test]
fn a_programme_passes_over_a_shut_law() {
    let w = run(
        &data().new_world(),
        data().rules(),
        Date::new(1925, 1, 1),
        Date::new(1925, 1, 10),
        None,
    );
    let first = |rules| {
        let after = run(
            &w,
            rules,
            Date::new(1925, 12, 31),
            Date::new(1926, 1, 3),
            None,
        );
        let ita = index(&after, "ITA");
        (after.politics.changes.iter())
            .find(|r| usize::from(r.country) == ita && matches!(r.by, Enactor::Programme(_)))
            .map(|r| {
                data().politics.as_ref().unwrap().laws[usize::from(r.to)]
                    .key
                    .clone()
            })
    };
    assert_eq!(first(data().rules()).as_deref(), Some("state_unions"));
    assert_eq!(
        first(asking_the_web(&["state_unions"])).as_deref(),
        Some("prior_censorship")
    );
}

#[test]
fn an_unknown_technology_is_an_error() {
    let mut p: Politics = data().politics.as_deref().unwrap().clone();
    p.laws[0].requires = Some(("town_crier".into(), Stage::Science));
    let rules = data().rules();
    let e = p.ask_technologies(rules.tree.as_deref().unwrap());
    assert!(e.unwrap_err().contains("town_crier"));
}
