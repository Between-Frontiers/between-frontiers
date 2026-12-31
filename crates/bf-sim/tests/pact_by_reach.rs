//! `Switches::pact_by_reach` (docs/ai.pt-BR.md, "Alcance nos pactos"): a pact is made by who can
//! keep it, against an enemy that arrives, with an interest in whoever it defends.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use bf_sim::alliance::{AllianceSetup, DealKind, deal_proposal, deals, offer};
use bf_sim::data::GameData;
use bf_sim::game::{GameWorld, Session};
use bf_sim::pact_reach::{Neutral, NeutralsFile, No, Reach, View, Way};
use bf_sim::relations::Relations;
use bf_sim::treaty::{ClauseCatalogue, ClauseKind};
use bf_sim::treaty_table::{ProposalAnswer, respond};
use bf_sim::war::catalogue::Domain;
use bf_sim::war::crisis::War;
use laplace_schelling::Date;

const ON: &str = "war,crisis,forces,negotiation,ai_alliance,ai_agreements,pact_by_reach";

fn root() -> PathBuf {
    // `BF_ROOT`: the long report runs from a copy of the binary, on another worktree's data.
    std::env::var_os("BF_ROOT").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    )
}

fn load(rules: &str) -> (GameData, Arc<AllianceSetup>) {
    let root = root();
    let d = GameData::load_with(&root, rules).unwrap_or_else(|e| panic!("{e}"));
    let setup = d.rules().ai_alliance.expect("the alliance system");
    (d, setup)
}

fn catalogue(d: &GameData) -> ClauseCatalogue {
    (*d.rules().treaties.unwrap().clauses.clone().unwrap()).clone()
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn tag(w: &GameWorld, i: u16) -> &str {
    &w.countries.iter().nth(usize::from(i)).unwrap().1.tag
}

fn play(w: &mut GameWorld, tag: &str) {
    let c = w.countries.iter().find(|(_, c)| c.tag == tag);
    w.player = c.map(|(id, _)| id);
}

fn measured(s: &AllianceSetup, w: &GameWorld, year: i32) -> Relations {
    let sh = &s.shadow;
    bf_sim::relations::measure(&sh.relations, &sh.cat, w, sh.table.as_deref(), year)
}

fn reach(s: &AllianceSetup) -> &Reach {
    s.reach.as_deref().expect("the values of the reach")
}

/// `t` loses its navy.
fn no_navy(s: &AllianceSetup, w: &mut GameWorld, t: &str) {
    let i = usize::from(ix(w, t));
    let types = &s.shadow.military.types;
    w.war.countries[i]
        .formations
        .retain(|f| types[f.unit as usize].domain != Domain::Sea);
}

#[test]
fn switzerland_and_brazil_have_nothing_to_promise_each_other() {
    let (d, s) = load(ON);
    let mut w = d.new_world();
    play(&mut w, "BRA");
    let rel = measured(&s, &w, 1925);
    // The reach alone is enough: Switzerland is read as if it were not neutral.
    let mut r = reach(&s).clone();
    r.neutrals.clear();
    let v = View::new(&r, &w, &s.shadow.military, &rel);
    let (bra, che) = (ix(&w, "BRA"), ix(&w, "CHE"));
    assert_eq!(v.arrival(bra, che).way, Way::None);
    assert_eq!(v.arrival(che, bra).way, Way::None);
    for e in 0..w.countries.len() as u16 {
        for kind in [
            DealKind::Guarantee,
            DealKind::Alliance,
            DealKind::NonAggression,
        ] {
            assert!(v.judge(kind, bra, che, Some(e)).is_err());
            assert!(v.judge(kind, che, bra, Some(e)).is_err());
        }
    }
    let made = deals(&s, &w, &rel);
    assert!(
        !made
            .iter()
            .any(|x| (x.a.min(x.b), x.a.max(x.b)) == (bra.min(che), bra.max(che)))
    );
}

/// Without a navy Brazil keeps a promise only where it goes by land.
#[test]
fn brazil_without_a_navy_guarantees_nobody_out_of_south_america() {
    let (d, s) = load(ON);
    let mut w = d.new_world();
    no_navy(&s, &mut w, "BRA");
    let rel = measured(&s, &w, 1925);
    let v = View::new(reach(&s), &w, &s.shadow.military, &rel);
    let bra = ix(&w, "BRA");
    let south = [
        "ARG", "BOL", "BRA", "CHL", "COL", "ECU", "PER", "PRY", "URY", "VEN",
    ];
    let mut near = 0;
    for c in 0..w.countries.len() as u16 {
        let by_land = v.arrival(bra, c).way == Way::Land;
        near += usize::from(by_land && c != bra);
        if south.contains(&tag(&w, c)) {
            continue;
        }
        assert_eq!(v.arrival(bra, c).way, Way::None, "{}", tag(&w, c));
        for e in 0..w.countries.len() as u16 {
            assert!(v.judge(DealKind::Guarantee, bra, c, Some(e)).is_err());
        }
    }
    assert!(near > 0, "its neighbours stay within reach");
}

/// The guarantee of 1939: Britain and France, great powers with a way, to Poland against Germany.
#[test]
fn britain_and_france_can_guarantee_poland() {
    let (d, s) = load(ON);
    let w = d.new_world();
    let rel = measured(&s, &w, 1925);
    let v = View::new(reach(&s), &w, &s.shadow.military, &rel);
    let (pol, ger) = (ix(&w, "POL"), ix(&w, "GER"));
    for t in ["GBR", "FRA"] {
        let g = ix(&w, t);
        println!("{t}: {:?}", v.arrival(g, pol));
        assert_eq!(
            v.judge(DealKind::Guarantee, g, pol, Some(ger)),
            Ok(()),
            "{t}"
        );
    }
}

/// A country without a sea is defended by its neighbour, over land.
#[test]
fn a_landlocked_country_has_its_neighbour() {
    let (d, s) = load(ON);
    let mut w = d.new_world();
    no_navy(&s, &mut w, "BRA");
    let rel = measured(&s, &w, 1925);
    let v = View::new(reach(&s), &w, &s.shadow.military, &rel);
    let (bra, bol) = (ix(&w, "BRA"), ix(&w, "BOL"));
    let a = v.arrival(bra, bol);
    assert_eq!(a.way, Way::Land);
    assert!(a.power.is_positive());
    let chl = ix(&w, "CHL");
    assert_eq!(v.judge(DealKind::Guarantee, bra, bol, Some(chl)), Ok(()));
}

/// The navy bounds what goes by sea, and the enemy has to arrive too.
#[test]
fn the_sea_carries_what_the_navy_carries() {
    let (d, s) = load(ON);
    let w = d.new_world();
    let rel = measured(&s, &w, 1925);
    let v = View::new(reach(&s), &w, &s.shadow.military, &rel);
    let (usa, gbr) = (ix(&w, "USA"), ix(&w, "GBR"));
    assert_eq!(v.arrival(usa, gbr).way, Way::Sea);
    let mut bare = w.clone();
    no_navy(&s, &mut bare, "USA");
    let v = View::new(reach(&s), &bare, &s.shadow.military, &rel);
    assert_eq!(v.arrival(usa, gbr).way, Way::None);
    // Paraguay threatens nobody across the ocean.
    let pry = ix(&bare, "PRY");
    assert!(matches!(
        v.judge(DealKind::Guarantee, ix(&bare, "FRA"), gbr, Some(pry)),
        Err(No::Safe(_))
    ));
}

/// The setup with Belgium neutral from 1920 to `until`.
fn with_neutral(s: &AllianceSetup, t: &str, until: &str) -> Reach {
    let mut r = reach(s).clone();
    r.neutrals = vec![Neutral {
        country: t.into(),
        from: "1920-01-01".into(),
        until: Some(until.into()),
        source: "a test".into(),
    }];
    r
}

#[test]
fn a_neutral_signs_no_defence_until_it_is_at_war() {
    let (d, s) = load(ON);
    let mut w = d.new_world();
    let rel = measured(&s, &w, 1925);
    let (fra, bel, ger) = (ix(&w, "FRA"), ix(&w, "BEL"), ix(&w, "GER"));
    let judge = |r: &Reach, w: &GameWorld| {
        View::new(r, w, &s.shadow.military, &rel).judge(DealKind::Guarantee, fra, bel, Some(ger))
    };
    assert_eq!(judge(reach(&s), &w), Ok(()));
    let neutral = with_neutral(&s, "BEL", "1940-05-10");
    assert_eq!(judge(&neutral, &w), Err(No::Neutral(bel)));
    assert_eq!(judge(&with_neutral(&s, "BEL", "1924-05-10"), &w), Ok(()));

    // At the table: whatever it is paid, and only for a defence.
    let p = |kind| deal_proposal(&s.rules, kind, "FRA", "BEL");
    assert!(neutral.refuses(&w, &p(DealKind::Guarantee), "BEL"));
    assert!(neutral.refuses(&w, &p(DealKind::Alliance), "BEL"));
    assert!(!neutral.refuses(&w, &p(DealKind::NonAggression), "BEL"));
    assert!(!neutral.refuses(&w, &p(DealKind::Guarantee), "FRA"));
    let mut cat = catalogue(&d);
    let old = cat.security.as_deref().expect("the pacts in the account");
    cat.security = Some(Arc::new(AllianceSetup {
        shadow: old.shadow.clone(),
        more: old.more,
        ask_player: old.ask_player,
        rules: old.rules.clone(),
        honour: old.honour,
        clauses: old.clauses.clone(),
        agendas: old.agendas.clone(),
        reach: Some(Arc::new(neutral.clone())),
    }));
    let said = respond(&w, &cat, &p(DealKind::Guarantee), "BEL", true);
    assert_eq!(said.0, ProposalAnswer::Refuse);

    w.war.conflicts.wars.push(War {
        id: 900,
        side_a: vec![ger],
        side_b: vec![bel],
        crisis: 0,
        demand: p(DealKind::Guarantee),
        since: (1925, 1, 1),
    });
    assert!(!neutral.neutral(&w, "BEL"));
}

/// The treaties of 1815: Switzerland takes no guarantee even from a neighbour that arrives.
#[test]
fn switzerland_is_neutral_by_treaty() {
    let (d, s) = load(ON);
    let w = d.new_world();
    let r = reach(&s);
    assert!(r.neutral(&w, "CHE"));
    assert!(!r.neutral(&w, "FRA"));
    let rel = measured(&s, &w, 1925);
    let (fra, che, ger) = (ix(&w, "FRA"), ix(&w, "CHE"), ix(&w, "GER"));
    let v = View::new(r, &w, &s.shadow.military, &rel);
    assert_eq!(
        v.judge(DealKind::Guarantee, fra, che, Some(ger)),
        Err(No::Neutral(che))
    );
    let p = deal_proposal(&s.rules, DealKind::Guarantee, "FRA", "CHE");
    assert!(r.refuses(&w, &p, "CHE"));
}

#[test]
fn a_neutral_needs_a_source() {
    let entry = |source: &str, until: Option<&str>| NeutralsFile {
        neutrals: vec![Neutral {
            country: "CHE".into(),
            from: "1920-01-01".into(),
            until: until.map(Into::into),
            source: source.into(),
        }],
    };
    assert!(entry("a treaty", None).check().is_ok());
    assert!(entry(" ", None).check().is_err());
    assert!(entry("a treaty", Some("1919-01-01")).check().is_err());
}

/// What the player reads: who promises, why, and what it can send.
#[test]
fn the_offer_says_who_promises_and_what_arrives() {
    let (d, s) = load(ON);
    let w = d.new_world();
    let cat = catalogue(&d);
    let p = deal_proposal(&s.rules, DealKind::Guarantee, "BRA", "CHE");
    assert!(matches!(p.clauses[0].kind, ClauseKind::BorderGuarantee));
    let o = offer(&w, &cat, &p, "BRA").expect("a pact");
    assert_eq!((o.i_promise, o.other_promises), (true, false));
    assert_eq!(o.sends.way, Way::None);
    let o = offer(&w, &cat, &p, "CHE").expect("a pact");
    assert_eq!((o.i_promise, o.other_promises), (false, true));
}

/// The pacts of 1925–35 in the player's profile, with the verdict of the reach on each.
/// `BF_OFF=1`: with the switch off. `BF_ME`: the country played. `BF_YEARS`: how many.
#[test]
#[ignore = "report: ten years of the player's profile"]
fn ten_years_of_pacts() {
    let root = root();
    let mut rules = GameData::profile(&root.join("data"), "play").unwrap();
    let off = std::env::var("BF_OFF").is_ok();
    if off {
        assert!(rules.contains("pact_by_reach"));
        rules = rules
            .replace("pact_by_reach,", "")
            .replace(",pact_by_reach", "");
    }
    let years: i32 = std::env::var("BF_YEARS").map_or(11, |y| y.parse().unwrap());
    let (d, s) = load(&rules);
    assert_eq!(reach(&s).on, !off);
    let start = Date::new(1925, 1, 1);
    let mut g = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    if let Ok(me) = std::env::var("BF_ME") {
        g.submit(bf_sim::game::GameCommand::ChoosePlayer { tag: me });
    }
    let mut total: BTreeMap<String, usize> = BTreeMap::new();
    for y in 1925..1925 + years {
        g.sim.run_until(Date::new(y, 1, 5));
        let w = g.world();
        let rel = measured(&s, w, y);
        let v = View::new(reach(&s), w, &s.shadow.military, &rel);
        let enemies = bf_sim::alliance::main_enemies(
            &rel,
            w.countries.len(),
            s.rules.hostility_min,
            &BTreeMap::new(),
        );
        for x in deals(&s, w, &rel) {
            let e = enemies[usize::from(x.b)];
            let says = match v.judge(x.kind, x.a, x.b, e) {
                Ok(()) => "fica".to_string(),
                Err(No::Neutral(c)) => format!("neutro {}", tag(w, c)),
                Err(No::Far(p, q)) => format!("sem alcance {}>{}", tag(w, p), tag(w, q)),
                Err(No::Safe(c)) => format!("sem ameaca a {}", tag(w, c)),
                Err(No::Stranger(p, q)) => format!("sem interesse {}>{}", tag(w, p), tag(w, q)),
            };
            let short = says.split(' ').take(2).collect::<Vec<_>>().join(" ");
            *total.entry(format!("{:?} {short}", x.kind)).or_default() += 1;
            println!(
                "ZZ {y} {:?} {}>{} contra {} jogador={} {says} ida={:?} {} volta={:?} {}",
                x.kind,
                tag(w, x.a),
                tag(w, x.b),
                e.map_or("-", |e| tag(w, e)),
                x.to_player,
                v.arrival(x.a, x.b).way,
                v.arrival(x.a, x.b).thousands,
                v.arrival(x.b, x.a).way,
                v.arrival(x.b, x.a).thousands,
            );
        }
    }
    for (k, n) in total {
        println!("ZZ total {k}: {n}");
    }
}
