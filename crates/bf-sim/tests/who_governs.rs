//! Who governs (switch `who_governs`, docs/politics.pt-BR.md, "Quem governa") on the real scenario of
//! 1925: where the list comes from, what changes it, the satisfaction and its weight in the laws
//! a country without a player chooses.

#[path = "common/old_war.rs"]
mod old_war;

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::politics::Politics;
use bf_sim::polity::{Enactor, LawChangeRecord};
use bf_sim::save_format::{
    WORLD_MAGIC, WORLD_VERSION, decode_world, encode_world, encode_world_postcard,
};
use laplace_schelling::Date;
use old_war::before_126;

const START: Date = Date::new(1925, 1, 1);

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap_or_else(|e| panic!("{e}"))
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load("who_governs"))
}

fn politics() -> &'static Politics {
    data().politics.as_deref().unwrap()
}

fn index(w: &GameWorld, tag: &str) -> usize {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap()
}

/// `w` from the start of `from` to the start of `to`.
fn run(d: &GameData, w: GameWorld, from: Date, to: Date) -> GameWorld {
    let mut s = Session::new(w, 1925, from, 2, Some(d.rules()));
    s.sim.run_until(to);
    s.world().clone()
}

/// The world of 3 January 1925.
fn seated() -> &'static GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD.get_or_init(|| run(data(), data().new_world(), START, Date::new(1925, 1, 3)))
}

/// Two days more.
fn later(w: GameWorld) -> GameWorld {
    run(data(), w, Date::new(1925, 1, 3), Date::new(1925, 1, 5))
}

fn who(w: &GameWorld, c: usize) -> Vec<&'static str> {
    let p = politics();
    (w.governing.groups(c).iter())
        .map(|&g| p.interest_groups[usize::from(g)].key.as_str())
        .collect()
}

/// `who` without the order of the catalogue.
fn assert_who(w: &GameWorld, c: usize, want: &[&str]) {
    let (mut got, mut want) = (who(w, c), want.to_vec());
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(got, want);
}

/// Puts `law` in force in `c`, on the record as the game does.
fn enact(w: &mut GameWorld, c: usize, law: &str) {
    let p = politics();
    let l = p.law(law).unwrap();
    let g = usize::from(p.laws[l].group);
    let from = w.politics.laws[c][g].replace(l as u16).unwrap();
    w.politics.changes.push(LawChangeRecord {
        date: Date::new(1925, 1, 2),
        country: c as u16,
        from,
        to: l as u16,
        by: Enactor::Command,
    });
}

/// The key of the law of `group` in force in `c`.
fn in_force(w: &GameWorld, c: usize, group: &str) -> &'static str {
    let p = politics();
    let l = w.politics.law_in_force(c, p.group(group).unwrap()).unwrap();
    &p.laws[usize::from(l)].key
}

/// A country under `form` and with none of the lines of the scenario.
fn with_form(w: &GameWorld, form: &str, vote: Option<&str>) -> usize {
    (0..w.politics.laws.len())
        .find(|&c| {
            in_force(w, c, "government") == form
                && vote.is_none_or(|v| in_force(w, c, "franchise") == v)
                && [
                    "GER", "MEX", "ESP", "BRA", "POL", "TUR", "ITA", "USA", "CHN", "FRA", "CAN",
                    "NLD", "CZE", "AUS", "SWE", "HUN", "DEN", "ROM", "GBR", "AUT",
                ]
                .iter()
                .all(|t| index(w, t) != c)
        })
        .unwrap_or_else(|| panic!("nobody under {form}"))
}

#[test]
fn off_nobody_is_said_to_govern() {
    let d = load("");
    let w = run(&d, d.new_world(), START, Date::new(1925, 1, 3));
    assert!(w.governing.is_empty());
}

#[test]
fn the_list_comes_from_the_source_or_from_the_table() {
    let w = seated();
    let (_, sources) = data().governing.as_ref().unwrap();
    assert_eq!(sources.countries.len(), 20);
    for d in &sources.countries {
        // Every tag exists, and every line still waits for its document.
        let groups: Vec<&str> = d.groups.iter().map(String::as_str).collect();
        assert_who(w, index(w, &d.tag), &groups);
        assert!(d.to_confirm && d.source.contains("rev. "), "{}", d.tag);
    }
    assert_eq!(w.governing.countries.len(), w.politics.laws.len());
    assert!((0..w.politics.laws.len()).all(|c| !w.governing.groups(c).is_empty()));
    assert_who(
        w,
        with_form(w, "constitutional_monarchy", None),
        &["landed_estates", "officialdom", "military"],
    );
    assert_who(
        w,
        with_form(w, "one_party_state", None),
        &["workers", "officialdom", "military"],
    );
    assert_who(
        w,
        with_form(w, "parliamentary_monarchy", Some("universal_suffrage")),
        &["business", "professional_classes"],
    );
}

#[test]
fn an_ordinary_law_does_not_change_who_governs_and_a_new_form_does() {
    let mut w = seated().clone();
    let (ger, bra) = (index(&w, "GER"), index(&w, "BRA"));
    let before = w.governing.countries[ger].clone();
    let vote = in_force(&w, ger, "franchise");
    let other = ["male_suffrage", "universal_suffrage"]
        .into_iter()
        .find(|v| *v != vote)
        .unwrap();
    enact(&mut w, ger, other);
    enact(&mut w, bra, "one_party_state");
    let w = later(w);
    assert_eq!(w.governing.countries[ger], before);
    // The line of the scenario ends with the regime it described.
    assert_who(&w, bra, &["workers", "officialdom", "military"]);
    assert!(w.governing.countries[bra].since > before.since);
}

#[test]
fn a_country_that_begins_again_takes_the_table_and_not_its_old_line() {
    let mut w = seated().clone();
    let esp = index(&w, "ESP");
    // What `borders::op` does to a country born, or born again, with its parent's laws.
    w.governing.forget(esp);
    let w = later(w);
    assert_who(
        &w,
        esp,
        &["landed_estates", "officialdom", "churches", "military"],
    );
}

#[test]
fn a_fallen_cabinet_changes_sides_only_where_people_vote() {
    let mut w = seated().clone();
    let voted = with_form(&w, "parliamentary_monarchy", Some("universal_suffrage"));
    let crown = (0..w.politics.laws.len())
        .find(|&c| {
            in_force(&w, c, "government") == "constitutional_monarchy"
                && in_force(&w, c, "franchise") != "no_free_elections"
        })
        .unwrap();
    let unvoted = (0..w.politics.laws.len())
        .find(|&c| in_force(&w, c, "franchise") == "no_free_elections")
        .unwrap();
    let kept = w.governing.countries[unvoted].clone();
    for c in [voted, crown, unvoted] {
        w.governing.cabinet_fell(c);
    }
    let w = later(w);
    assert_who(
        &w,
        voted,
        &[
            "landed_estates",
            "peasantry",
            "workers",
            "officialdom",
            "churches",
            "military",
        ],
    );
    let after = who(&w, crown);
    assert!(after.contains(&"officialdom") && after.contains(&"military"));
    assert!(!after.contains(&"landed_estates") && after.contains(&"workers"));
    assert_eq!(w.governing.countries[unvoted], kept);
    assert!(w.governing.countries.iter().all(|g| !g.fell));
}

/// A country, a law it does not have and a group of its government that loses more than the
/// limit of discontent by it.
fn a_loss(w: &GameWorld) -> (usize, usize, usize) {
    let p = politics();
    for c in 0..w.politics.laws.len() {
        for l in 0..p.laws.len() {
            let g = usize::from(p.laws[l].group);
            let Some(from) = w.politics.law_in_force(c, g) else {
                continue;
            };
            if p.groups[g].key == "government" || usize::from(from) == l {
                continue;
            }
            for &ig in w.governing.groups(c) {
                let ig = usize::from(ig);
                if p.score(ig, l) - p.score(ig, usize::from(from)) < -150
                    && w.politics.clout[c][ig] > 0
                {
                    return (c, l, ig);
                }
            }
        }
    }
    panic!("no law hurts a group that governs");
}

#[test]
fn a_group_that_loses_a_law_is_discontented_and_weighs_less() {
    let p = politics();
    let rules = data().rules();
    let setup = rules.governing.as_deref().unwrap();
    let mut w = seated().clone();
    for c in 0..w.politics.laws.len() {
        for ig in 0..p.interest_groups.len() {
            assert_eq!(w.governing.satisfaction(p, &w.politics, c, ig), 0);
        }
    }
    let (c, l, ig) = a_loss(&w);
    let clout = w.politics.clout[c].clone();
    let weigh = |w: &GameWorld| setup.weigh(p, &w.politics, &w.governing, c, &clout);
    let before = weigh(&w);
    enact(&mut w, c, &p.laws[l].key);
    assert!(w.governing.satisfaction(p, &w.politics, c, ig) < -300);
    let after = weigh(&w);
    assert!(after[ig] < before[ig], "{before:?} {after:?}");
}

#[test]
fn the_same_law_has_more_backing_when_those_who_want_it_govern() {
    let p = politics();
    let rules = data().rules();
    let setup = rules.governing.as_deref().unwrap();
    let w = seated();
    let ger = index(w, "GER");
    let clout = &w.politics.clout[ger];
    let total = |v: &[u16]| v.iter().map(|&x| i32::from(x)).sum::<i32>();
    // Each group in turn, alone in the government and then the only one outside it.
    for ig in 0..p.interest_groups.len() {
        if clout[ig] == 0 {
            continue;
        }
        let all: Vec<u16> = (0..p.interest_groups.len() as u16).collect();
        let (one, others): (Vec<u16>, Vec<u16>) = all.iter().partition(|&&g| usize::from(g) == ig);
        let mut a = w.governing.clone();
        let mut b = w.governing.clone();
        a.countries[ger].groups = one;
        b.countries[ger].groups = others;
        let inside = setup.weigh(p, &w.politics, &a, ger, clout);
        let outside = setup.weigh(p, &w.politics, &b, ger, clout);
        assert!(inside[ig] > clout[ig] && outside[ig] < clout[ig], "{ig}");
        // The weights only move among the groups: rounding takes one from each at most.
        for v in [&inside, &outside] {
            let lost = total(clout) - total(v);
            assert!(
                (0..=p.interest_groups.len() as i32).contains(&lost),
                "{lost}"
            );
        }
    }
}

#[test]
fn the_legitimacy_does_not_read_who_governs() {
    let off = load("");
    let end = Date::new(1926, 1, 1);
    let a = run(&off, off.new_world(), START, end);
    let b = run(data(), data().new_world(), START, end);
    assert_eq!(a.politics.legitimacy, b.politics.legitimacy);
    assert!(a.governing.is_empty() && !b.governing.is_empty());
}

#[test]
fn a_save_keeps_who_governs_and_one_of_115_opens() {
    let w = seated();
    let back = decode_world(&encode_world(w, None).unwrap()).unwrap();
    assert_eq!(back.governing, w.governing);
    // A version 118 body ends before the economic crisis. One of 117 also lacks
    // the last four lists of the power lines, empty here, which come just before who governs; one
    // of 116 ends before the part-time forces, another empty list.
    let mut old = w.clone();
    old.governing = Default::default();
    // Every version up to 118 ends before the economic crisis, the men disbanded, the laws on
    // their way (three lists), the orders against a crisis and the decrees (four): ten empty
    // lists.
    let of_118 = |w: &GameWorld| {
        let mut bytes = before_126(w, encode_world_postcard(w, None).unwrap());
        assert_eq!(bytes.split_off(bytes.len() - 10), [0; 10]);
        bytes
    };
    let mut bytes = of_118(&old);
    let at = WORLD_MAGIC.len();
    assert_eq!(bytes[at..at + 4], WORLD_VERSION.to_le_bytes());
    let end = bytes.len() - 2;
    let mut older = of_118(w);
    older[at..at + 4].copy_from_slice(&118u32.to_le_bytes());
    assert_eq!(decode_world(&older).unwrap(), *w);
    let mut of_117 = of_118(w);
    assert_eq!(of_117.drain(end - 4..end).collect::<Vec<u8>>(), [0; 4]);
    of_117[at..at + 4].copy_from_slice(&117u32.to_le_bytes());
    assert_eq!(decode_world(&of_117).unwrap(), *w);
    let mut of_116 = of_117;
    assert_eq!(of_116.pop(), Some(0));
    of_116[at..at + 4].copy_from_slice(&116u32.to_le_bytes());
    assert_eq!(decode_world(&of_116).unwrap(), *w);
    // A version 115 body ends before who governs, empty here.
    bytes.truncate(end - 4);
    bytes[at..at + 4].copy_from_slice(&115u32.to_le_bytes());
    let opened = decode_world(&bytes).unwrap();
    assert_eq!(opened.politics, old.politics);
    assert!(opened.governing.is_empty());
}
