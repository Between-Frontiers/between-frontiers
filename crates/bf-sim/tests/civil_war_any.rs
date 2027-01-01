//! `Switches::civil_war_any` (`war::civil_any`, docs/war.pt-BR.md, "Guerra civil em qualquer
//! país") on the real scenario. The movements are put past their marks by hand: their own path
//! takes years.

use std::path::PathBuf;

use bf_sim::borders::independence::push;
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::war::civil::{CivilSetup, Goal};
use bf_sim::war::memory::Memory;
use bf_sim::war::{civil_any, colonial};
use laplace_schelling::Date;

fn load(on: bool, tweak: impl FnOnce(&mut GameData)) -> GameData {
    load_with("", on, tweak)
}

/// As [`load`], with the switches `rules` on since the load: theirs read more data.
fn load_with(rules: &str, on: bool, tweak: impl FnOnce(&mut GameData)) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    d.enable_crisis();
    d.switches.war = true;
    d.switches.civil_war = true;
    d.switches.civil_war_any = on;
    tweak(&mut d);
    d
}

/// Legitimacy is measured every month: these tests leave it out of the way.
fn any_legitimacy(d: &mut GameData) {
    let c = d.war.as_mut().unwrap().conduct.as_mut().unwrap();
    let c = c.colonial.as_mut().unwrap().civil.as_mut().unwrap();
    c.legitimacy_max = 1000;
    c.any.as_mut().unwrap().land.legitimacy_max = 1000;
}

fn setup(d: &GameData) -> std::sync::Arc<colonial::ColonialSetup> {
    (d.rules().fight.as_ref())
        .and_then(|f| f.colonial.clone())
        .expect("the colonial rules in war.ron")
}

fn session(d: &GameData) -> Session {
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.sim.run_until(Date::new(1925, 2, 3));
    s
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    (w.countries.iter().position(|(_, c)| c.tag == tag)).expect("in the world") as u16
}

fn regime(s: &CivilSetup) -> Goal {
    Goal {
        movement: s.movement,
        law: s.regime,
        group: s.group,
    }
}

/// Puts the movement for a change of regime of `tag` at `support` and runs until its war opens.
fn rise(d: &GameData, tag: &str, support: u16) -> (Session, u16) {
    let mut s = session(d);
    let civil = setup(d).civil.clone().unwrap();
    let c = index(s.world(), tag);
    s.sim.world_mut().politics.movements[usize::from(c)][civil.movement].support = support;
    for _ in 0..28 {
        s.sim.step();
        if s.world()
            .civil
            .wars
            .iter()
            .any(|w| w.owner == c && w.opened)
        {
            return (s, c);
        }
    }
    panic!("no civil war in {tag}: {:?}", s.world().civil.wars);
}

fn rebels(w: &GameWorld, owner: u16) -> u16 {
    let x = w.civil.wars.iter().find(|x| x.owner == owner).unwrap();
    index(w, &x.rebels)
}

#[test]
fn a_country_out_of_the_pairs_splits() {
    let d = load(true, any_legitimacy);
    let (s, pol) = rise(&d, "POL", 600);
    let w = s.world();
    let k = setup(&d);
    let civil = k.civil.as_ref().unwrap();
    let war = &w.civil.wars[0];
    let r = rebels(w, pol);
    assert!(w.war.conflicts.at_war(pol, r));
    assert!(w.econ.regions.iter().any(|x| x.market == r));
    // The capital stays with the government.
    let warsaw = civil.capitals["POL"];
    assert!((w.econ.regions.iter()).any(|x| x.state == warsaw && x.market == pol));
    // The rebels govern by the law they fight for, know what Poland knows and owe
    // nothing of its debt: what they borrowed fills their own treasury's reserve, and beyond it at
    // most their first week of government.
    let (o, r) = (usize::from(pol), usize::from(r));
    assert_eq!(w.politics.law_in_force(r, civil.group), Some(civil.regime));
    assert_eq!(w.research.stage[r], w.research.stage[o]);
    let m = &w.econ.markets[r];
    let (b, owed) = (&m.budget, m.money.total_debt() - m.treasury);
    let week = b.payroll + b.goods + b.services + b.works + b.interest;
    let poland = w.econ.markets[o].money.total_debt();
    eprintln!(
        "the rebels owe {owed:?} beyond their cash, spent {week:?} in the week; Poland owes {poland:?}"
    );
    assert!(owed <= week, "{owed:?} owed, {week:?} spent");
    assert_eq!(civil.goal_of(w, &war.rebels), regime(civil));
    eprintln!("POL: {war:?}");
}

#[test]
fn off_only_the_pairs_split() {
    let d = load(false, any_legitimacy);
    let mut s = session(&d);
    let civil = setup(&d).civil.clone().unwrap();
    assert!(civil.any.is_none());
    let pol = usize::from(index(s.world(), "POL"));
    s.sim.world_mut().politics.movements[pol][civil.movement].support = 900;
    s.sim.run_until(Date::new(1925, 3, 3));
    assert!(s.world().civil.is_empty());
    assert!(s.world().war.colonial.is_empty());
}

#[test]
fn a_legitimate_country_does_not_split() {
    let d = load(true, |_| {});
    let mut s = session(&d);
    let civil = setup(&d).civil.clone().unwrap();
    let any = civil.any.as_ref().unwrap();
    let gbr = index(s.world(), "GBR");
    let w = s.sim.world_mut();
    w.politics.movements[usize::from(gbr)][civil.movement].support = 900;
    w.politics.legitimacy[usize::from(gbr)] = 900;
    assert_eq!(civil_any::rising(&civil, any, w, gbr, regime(&civil)), None);
    w.politics.legitimacy[usize::from(gbr)] = 100;
    assert!(civil_any::rising(&civil, any, w, gbr, regime(&civil)).is_some());
}

#[test]
fn the_land_rises_where_it_is_strong_and_few_troops_stand() {
    let d = load(true, any_legitimacy);
    let mut s = session(&d);
    let civil = setup(&d).civil.clone().unwrap();
    let any = civil.any.as_ref().unwrap();
    let chn = index(s.world(), "CHN");
    let w = s.sim.world_mut();
    let capital = civil.capitals["CHN"];
    let mut states: Vec<u16> = (w.econ.regions.iter())
        .filter(|r| r.market == chn && !r.colony && r.state != capital)
        .map(|r| r.state)
        .collect();
    states.sort_unstable();
    states.dedup();
    let half: Vec<u16> = states.iter().copied().step_by(2).collect();
    assert_eq!(civil_any::rising(&civil, any, w, chn, any.land), None);
    w.civil.land = half.iter().map(|&x| (chn, x, 600)).collect();
    // No troops: every strong state, and no other.
    w.war.soldiers.iter_mut().for_each(|x| *x = 0);
    let (behind, mut found) = civil_any::rising(&civil, any, w, chn, any.land).expect("rises");
    found.sort_unstable();
    assert_eq!(found, half);
    assert!(behind >= any.rules.land.mark);
    // A state the troops hold stays quiet.
    let held = half[0];
    for (i, r) in w.econ.regions.iter().enumerate() {
        if r.market == chn && r.state == held {
            w.war.soldiers[i] = r.population() * i64::from(any.rules.held) / 1000 + 1;
        }
    }
    let (_, found) = civil_any::rising(&civil, any, w, chn, any.land).expect("rises");
    assert!(!found.contains(&held));
}

#[test]
fn the_war_of_a_large_country_keeps_under_its_ceiling() {
    let d = load(true, any_legitimacy);
    let (mut s, chn) = rise(&d, "CHN", 600);
    let k = setup(&d);
    let csr = rebels(s.world(), chn);
    let lost = |w: &GameWorld| -> u64 {
        (w.war.fighting.losses.iter())
            .filter(|(c, _)| [chn, csr].contains(c))
            .map(|x| x.1)
            .sum()
    };
    let mut before = lost(s.world());
    let mut seen = 0;
    for _ in 0..12 {
        let w = s.world();
        let Some(rec) = w.war.colonial.iter().find(|c| c.colony == csr) else {
            break;
        };
        let cap = civil_any::loss_cap(&k, w, rec).expect("a ceiling");
        let arms = civil_any::arms_cap(&k, w, rec).unwrap();
        let mil = &d.war.as_ref().unwrap().military;
        let men = colonial::irregulars(mil, k.irregular, &w.war.countries[usize::from(csr)]).0;
        assert!(men <= arms, "{men} irregulars over {arms}");
        for _ in 0..7 {
            s.sim.step();
        }
        let now = lost(s.world());
        // The people change a little in the week.
        let week = now.saturating_sub(before);
        assert!(
            week <= cap + cap / 50 + 2,
            "{week} lost in a week, over {cap}"
        );
        seen = seen.max(week);
        before = now;
    }
    assert!(seen > 0, "nobody fought");
}

#[test]
fn a_save_in_the_middle_of_the_war_goes_on_the_same() {
    let d = load(true, any_legitimacy);
    let (mut s, _) = rise(&d, "POL", 600);
    let bytes = bf_sim::save_format::encode_world(s.world(), None).unwrap();
    let back = bf_sim::save_format::decode_world(&bytes).expect("reads back");
    assert_eq!(back.civil, s.world().civil);
    let date = s.sim.clock().date;
    let mut again = Session::new(back, 1925, date, 2, Some(d.rules()));
    for _ in 0..21 {
        s.sim.step();
        again.sim.step();
    }
    assert_eq!(s.world().civil, again.world().civil);
    assert_eq!(s.world().war.colonial, again.world().war.colonial);
}

#[test]
fn the_rebels_win_and_the_country_takes_their_law() {
    let d = load(true, any_legitimacy);
    let (mut s, pol) = rise(&d, "POL", 600);
    let k = setup(&d);
    let civil = k.civil.clone().unwrap();
    let r = rebels(s.world(), pol);
    let date = s.sim.clock().date;
    let war = s.world().war.colonial[0].war;
    colonial::end(&k, s.sim.world_mut(), &[war], &[war], date);
    assert!(s.world().civil.wars.is_empty());
    let o = usize::from(pol);
    assert_eq!(
        s.world().politics.law_in_force(o, civil.group),
        Some(civil.regime)
    );
    s.sim.step();
    s.sim.step();
    assert!(!s.world().econ.regions.iter().any(|x| x.market == r));
}

/// A civil war over, with the rebels standing, still wakes no colony of the old owner; it does
/// those of a third country that fought the rebels (`Switches::war_wakes_colonies`).
#[test]
fn a_civil_war_over_wakes_no_colony_of_its_country() {
    let rules = "independence,war_memory,war_wakes_colonies";
    let d = load_with(rules, true, any_legitimacy);
    assert!(d.rules().war_memory.unwrap().keeps_apart);
    let (mut s, por) = rise(&d, "POR", 600);
    let (r, gbr) = (rebels(s.world(), por), index(s.world(), "GBR"));
    let memory = |country| Memory {
        country,
        against: r,
        losses: 400_000,
        occupation: 0,
    };
    let w = s.sim.world_mut();
    w.war_memory.pairs.extend([memory(por), memory(gbr)]);
    w.war_memory.pairs.sort_by_key(|m| (m.country, m.against));
    // Past the month's step, with the war under way; then it ends and the week forgets it.
    for _ in 0..35 {
        s.sim.step();
    }
    let w = s.sim.world_mut();
    assert!(w.civil.wars.iter().any(|x| x.owner == por), "still at war");
    w.war.conflicts.wars.clear();
    w.war.colonial.clear();
    // The movement goes home too, or it would proclaim another war the same week.
    for m in &mut w.politics.movements[usize::from(por)] {
        m.support = 0;
    }
    for _ in 0..8 {
        s.sim.step();
    }
    let w = s.world();
    assert!(w.war_memory.broke_away(por, r), "kept after the war");
    let left = w.civil.wars.iter().find(|x| x.owner == por);
    assert!(left.is_none(), "forgotten: {left:?}");
    assert!(w.econ.regions.iter().any(|x| x.market == r), "standing");
    let setup = d.rules().independence.unwrap();
    let spent = |key: &str| {
        let u = w.independence.units.iter().find(|u| u.key == key).unwrap();
        push(&setup, w, u, 1925).spent
    };
    assert!(w.war_memory.of(por, r).unwrap().term() > 390);
    assert_eq!(spent("AGO"), 0);
    assert!(spent("NGA") > 390);
}
