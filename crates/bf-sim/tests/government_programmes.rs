//! Government programmes (switch `government_programmes`, docs/politics.pt-BR.md, "Programa de
//! governo") on the real scenario of 1925: Italy, the Soviet Union and China follow their lists, one
//! law at a time, and a country with a player does not.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::polity::{Enactor, LawChangeRecord};
use bf_sim::programmes::StepDef;
use bf_sim::save_format::{decode_world, encode_world};
use laplace_schelling::Date;

fn load(more: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let switches = "history_entries,characters,historical_lives,government_programmes";
    GameData::load_with(&root, &format!("{switches}{more}")).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(""))
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// The world of 10 January 1925, with the heads of government of the start in office.
fn seated() -> &'static GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD.get_or_init(|| seated_of(data()))
}

/// [`seated`] by the rules of `d`, which may have laws of their own.
fn seated_of(d: &GameData) -> GameWorld {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 1, 10));
    s.world().clone()
}

/// `w` through the first of January of `year`, with nobody mobilized (full legitimacy but for the
/// seated head) unless `angry` names a country, and played by `player`.
fn january(w: &GameWorld, year: i32, angry: Option<usize>, player: Option<&str>) -> GameWorld {
    january_of(data(), w, year, angry, player)
}

/// [`january`] by the rules of `d`.
fn january_of(
    d: &GameData,
    w: &GameWorld,
    year: i32,
    angry: Option<usize>,
    player: Option<&str>,
) -> GameWorld {
    let mut w = w.clone();
    for (c, ms) in w.politics.movements.iter_mut().enumerate() {
        for m in ms {
            m.support = if angry == Some(c) { 1000 } else { 0 };
        }
    }
    let mut s = Session::new(w, 1925, Date::new(year - 1, 12, 31), 2, Some(d.rules()));
    if let Some(tag) = player {
        s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    }
    s.sim.run_until(Date::new(year, 1, 2));
    s.world().clone()
}

/// The laws a programme enacted in `tag`, in order, with their years.
fn enacted(w: &GameWorld, tag: &str) -> Vec<(i32, String)> {
    enacted_of(data(), w, tag)
}

/// [`enacted`] by the laws of `d`.
fn enacted_of(d: &GameData, w: &GameWorld, tag: &str) -> Vec<(i32, String)> {
    let c = index(w, tag);
    let p = d.politics.as_ref().unwrap();
    (w.politics.changes.iter())
        .filter(|r| usize::from(r.country) == c && matches!(r.by, Enactor::Programme(_)))
        .map(|r| (r.date.year, p.laws[usize::from(r.to)].key.clone()))
        .collect()
}

fn years(list: &[(i32, String)]) -> Vec<(i32, &str)> {
    list.iter().map(|(y, l)| (*y, l.as_str())).collect()
}

#[test]
fn off_no_government_has_a_programme() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let d = GameData::load_with(&root, "").unwrap();
    assert!(!d.switches.government_programmes && d.rules().programmes.is_none());
}

/// On the first day nobody is in office and no job is filled: not a state of any country.
#[test]
fn the_first_day_brings_no_programme() {
    let by_programme = |r: &&LawChangeRecord| matches!(r.by, Enactor::Programme(_));
    assert_eq!(
        (seated().politics.changes.iter())
            .filter(by_programme)
            .count(),
        0
    );
}

#[test]
fn italy_enacts_its_list_one_law_a_year() {
    let mut w = seated().clone();
    for year in 1926..=1930 {
        w = january(&w, year, None, None);
    }
    assert_eq!(
        years(&enacted(&w, "ITA")),
        [
            (1926, "state_unions"),
            (1927, "prior_censorship"),
            (1928, "political_police"),
            (1929, "no_free_elections"),
        ]
    );
}

/// Peasants on their own land are not jobless: an elected government at full employment has no
/// programme, and one whose townspeople lost their jobs has.
#[test]
fn the_crisis_programme_waits_for_real_unemployment() {
    let w = january(seated(), 1926, None, None);
    for tag in ["USA", "GBR", "GER", "FRA"] {
        assert!(enacted(&w, tag).is_empty(), "{tag}");
    }
    let mut slump = seated().clone();
    let usa = index(&slump, "USA");
    for r in &mut slump.econ.regions {
        if usize::from(r.market) == usa {
            for p in &mut r.pops {
                p.employed = 0;
            }
        }
    }
    let slump = january(&slump, 1926, None, None);
    assert_eq!(years(&enacted(&slump, "USA")), [(1926, "regulated_market")]);
}

#[test]
fn a_country_with_a_player_keeps_its_laws() {
    let w = january(seated(), 1926, None, Some("ITA"));
    assert!(enacted(&w, "ITA").is_empty());
}

#[test]
fn the_plan_waits_for_the_years_in_office_and_the_legitimacy() {
    // Stalin took office on 3 April 1922: four full years in January 1927, five in 1928.
    let w = january(seated(), 1927, None, None);
    assert!(enacted(&w, "SOV").is_empty());
    let sov = index(&w, "SOV");
    // Every movement at its height leaves no legitimacy, and the laws after the plan wait too.
    let unrest = january(&w, 1928, Some(sov), None);
    assert!(enacted(&unrest, "SOV").is_empty());
    let mut w = january(&w, 1928, None, None);
    assert_eq!(years(&enacted(&w, "SOV")), [(1928, "planned_economy")]);
    for year in 1929..=1934 {
        w = january(&w, year, None, None);
    }
    assert_eq!(
        years(&enacted(&w, "SOV")),
        [
            (1928, "planned_economy"),
            (1930, "collective_farming"),
            (1932, "internal_passports"),
            (1934, "police_state"),
        ]
    );
}

/// Mongolia is a single-party state whose economy is not the state's, and its regime is not new.
#[test]
fn a_single_party_without_a_state_economy_has_no_programme() {
    let w = january(seated(), 1930, None, None);
    assert!(enacted(&w, "MGL").is_empty());
}

#[test]
fn a_new_regime_brings_a_programme_for_a_few_years() {
    let mut w = seated().clone();
    let (mgl, p) = (index(&w, "MGL"), data().politics.as_ref().unwrap());
    let law = |k: &str| p.law(k).unwrap() as u16;
    let g = usize::from(p.laws[p.law("military_dictatorship").unwrap()].group);
    w.politics.laws[mgl][g] = Some(law("military_dictatorship"));
    w.politics.changes.push(LawChangeRecord {
        date: Date::new(1928, 6, 1),
        country: mgl as u16,
        from: law("one_party_state"),
        to: law("military_dictatorship"),
        by: Enactor::Movement(0),
    });
    // Its press and its police already go further than the list: they are passed over.
    let near = january(&w, 1929, None, None);
    let far = january(&w, 1935, None, None);
    for (_, l) in enacted(&near, "MGL") {
        assert!(!["prior_censorship", "political_police"].contains(&l.as_str()));
    }
    assert!(enacted(&far, "MGL").is_empty());
}

/// Germany under a single party since June 1932, brought by `by`.
fn single_party_germany(by: Enactor) -> GameWorld {
    single_party_of(data(), seated().clone(), by)
}

/// [`single_party_germany`] in `w`, by the laws of `d`.
fn single_party_of(d: &GameData, mut w: GameWorld, by: Enactor) -> GameWorld {
    let (ger, p) = (index(&w, "GER"), d.politics.as_ref().unwrap());
    let to = p.law("one_party_state").unwrap();
    let g = usize::from(p.laws[to].group);
    let from = w.politics.laws[ger][g].unwrap();
    w.politics.laws[ger][g] = Some(to as u16);
    w.politics.changes.push(LawChangeRecord {
        date: Date::new(1932, 6, 1),
        country: ger as u16,
        from,
        to: to as u16,
        by,
    });
    w
}

/// `street_regime_at_once`: only the regime a movement brought hurries, and only in the first
/// January; without the switch it takes one law a year.
#[test]
fn a_regime_from_the_street_enacts_its_programme_at_once() {
    let on = load(",street_regime_at_once");
    let laws = |d: &GameData, by, year| {
        let w = january_of(d, &single_party_germany(by), year, None, None);
        enacted(&w, "GER")
    };
    let street = Enactor::Movement(0);
    let all = laws(&on, street, 1933);
    assert!(all.len() > 1, "{all:?}");
    assert!(all.iter().any(|(_, l)| l == "no_free_elections"), "{all:?}");
    assert_eq!(laws(data(), street, 1933), all[..1]);
    assert_eq!(laws(&on, Enactor::Groups, 1933), all[..1]);
    assert_eq!(laws(&on, street, 1934).len(), 1);
}

/// Two laws of one group on a list, both open: the hurry takes the first and leaves the other.
#[test]
fn at_once_takes_one_law_of_each_group() {
    let mut d = load(",street_regime_at_once");
    let laws = |d: &GameData| {
        let w = single_party_germany(Enactor::Movement(0));
        let w = january_of(d, &w, 1933, None, None);
        (enacted(&w, "GER").into_iter())
            .map(|(_, l)| l)
            .collect::<Vec<_>>()
    };
    let before = laws(&d);
    let second = "prior_censorship";
    assert!(before.iter().any(|l| l == second), "{before:?}");
    let first = StepDef {
        law: "press_licensing".into(),
        from: vec!["free_press".into()],
    };
    for x in &mut d.programmes.as_mut().unwrap().programmes {
        if let Some(i) = x.laws.iter().position(|s| s.law == second) {
            x.laws.insert(i, first.clone());
        }
    }
    let after = laws(&d);
    let expected: Vec<String> = (before.into_iter())
        .map(|l| if l == second { first.law.clone() } else { l })
        .collect();
    assert_eq!(after, expected);
}

/// `laws_need_votes` with `street_regime_at_once`: a programme is a government's without a player,
/// and a house the player's, so no vote stops the programme. The player's country gets no
/// programme, and its house goes on while the new regime keeps the vote.
#[test]
fn no_house_votes_the_programme_of_a_regime_from_the_street() {
    let before = ",street_regime_at_once,banking_law,who_governs,law_takes_time";
    let (off, on) = (load(before), load(&format!("{before},laws_need_votes")));
    let street = single_party_of(&off, seated_of(&off), Enactor::Movement(0));
    let ger = index(&street, "GER");
    let run = |d: &GameData, player| january_of(d, &street, 1933, None, player);
    let (a, b) = (run(&off, None), run(&on, None));
    assert!(enacted_of(&on, &b, "GER").len() > 1);
    assert_eq!(enacted_of(&off, &a, "GER"), enacted_of(&on, &b, "GER"));
    assert!(b.house.is_empty());
    let played = run(&on, Some("GER"));
    assert!(enacted_of(&on, &played, "GER").is_empty());
    assert!(played.house.of(ger).is_some());
}

/// Nobody enacts two laws of a programme in a year, and every one replaces a law of its `from`.
#[test]
fn one_law_a_year_and_never_a_step_back() {
    let mut w = seated().clone();
    for year in 1926..=1927 {
        w = january(&w, year, None, None);
    }
    let (p, file) = (
        data().politics.as_ref().unwrap(),
        data().programmes.as_ref().unwrap(),
    );
    let mut seen = std::collections::BTreeSet::new();
    let mut any = 0;
    for r in &w.politics.changes {
        let Enactor::Programme(i) = r.by else {
            continue;
        };
        any += 1;
        assert!(seen.insert((r.country, r.date.year)));
        let key = |l: u16| &p.laws[usize::from(l)].key;
        let step = (file.programmes[usize::from(i)].laws.iter())
            .find(|s| &s.law == key(r.to))
            .expect("a law of the programme");
        assert!(step.from.contains(key(r.from)));
    }
    assert!(any > 0);
}

#[test]
fn a_save_keeps_a_programme_law() {
    let w = january(seated(), 1926, None, None);
    let back = decode_world(&encode_world(&w, None).unwrap()).unwrap();
    assert_eq!(back.politics.changes, w.politics.changes);
    assert_eq!(years(&enacted(&back, "ITA")), [(1926, "state_unions")]);
}
