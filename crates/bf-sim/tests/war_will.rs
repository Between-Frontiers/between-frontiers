//! `war_will` under the player's profile: Brazil and Uruguay at war, and what each signs by how it
//! stands in it.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, Proposal, Side, ValueTerm};
use bf_sim::treaty_table::{Pending, ProposalAnswer, ai_answer, end_worth, land_worth, war_end};
use bf_sim::war::crisis::War;
use bf_sim::war::support::Fall;
use bf_sim::war::will::{Stance, reading};
use laplace_schelling::{Date, Fixed};

const START: Date = Date::new(1925, 3, 3);
const END_YEARS: u32 = 1000;

/// The player's profile, with or without the switch.
fn load(on: bool) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let play = GameData::profile(&root.join("data"), "play").unwrap();
    let mut names: Vec<&str> = play.split(',').map(str::trim).collect();
    names.retain(|n| *n != "war_will");
    if on {
        names.push("war_will");
    }
    GameData::load_with(&root, &names.join(",")).unwrap()
}

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load(true))
}

fn cat() -> &'static ClauseCatalogue {
    static CAT: OnceLock<ClauseCatalogue> = OnceLock::new();
    CAT.get_or_init(|| {
        let rules = data().rules();
        let cat = rules.treaties.unwrap().clauses.as_deref().unwrap().clone();
        assert!(cat.war_will.is_some(), "the switch is read");
        cat
    })
}

fn ix(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

fn region(w: &GameWorld, state: &str) -> u32 {
    let id = data().border_rules.state_ids[state];
    w.econ.regions.iter().position(|r| r.state == id).unwrap() as u32
}

fn treaty(kind: ClauseKind, giver: Side, receiver: Side) -> Proposal {
    Proposal {
        side_a: vec!["BRA".into()],
        side_b: vec!["URY".into()],
        clauses: vec![Clause {
            kind,
            giver,
            receiver,
            until: None,
            note: None,
        }],
        term_years: None,
        notice_years: 0,
    }
}

fn plain() -> Proposal {
    treaty(ClauseKind::NonAggression, Side::All, Side::All)
}

/// A payment of `n`, by Brazil or by Uruguay.
fn pay(n: i64, brazil: bool) -> Proposal {
    let kind = ClauseKind::Payment {
        amount: Fixed::from_int(n),
    };
    if brazil {
        treaty(kind, Side::Senior, Side::Junior)
    } else {
        treaty(kind, Side::Junior, Side::Senior)
    }
}

/// Brazil declared on Uruguay on 3 March 1925 and asks for the whole of it; read after a week.
fn at_war() -> &'static GameWorld {
    static WORLD: OnceLock<GameWorld> = OnceLock::new();
    WORLD.get_or_init(|| {
        let d = data();
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: "SOV".into() });
        s.sim.run_until(START);
        let w = s.sim.world_mut();
        let (b, u) = (ix(w, "BRA"), ix(w, "URY"));
        w.war.conflicts.wars.push(War {
            id: 900,
            side_a: vec![b],
            side_b: vec![u],
            crisis: u32::MAX,
            demand: treaty(ClauseKind::Union, Side::Junior, Side::Senior),
            since: (1925, 3, 3),
        });
        for _ in 0..8 {
            s.sim.step();
        }
        let mut w = s.world().clone();
        w.war.fighting.control.clear();
        w.war.fighting.occupied.clear();
        // Neither wants out: the same guns on both sides, and the support of a war just begun.
        let army = w.war.countries[usize::from(b)].formations.clone();
        w.war.countries[usize::from(u)].formations = army;
        for s in &mut w.war.fighting.support {
            (s.value, s.fallen, s.weeks) = (700, None, 1);
        }
        w
    })
}

/// The world of [`at_war`] with the war between `a`, who declared, and `b`: the same guns on both
/// sides, and the support of a war just begun.
fn war_between(a: &str, b: &str) -> GameWorld {
    let mut w = at_war().clone();
    let (a, b) = (ix(&w, a), ix(&w, b));
    let army = w.war.countries[usize::from(ix(&w, "BRA"))]
        .formations
        .clone();
    let war = w.war.conflicts.wars.iter_mut().find(|x| x.id == 900);
    let war = war.unwrap();
    (war.side_a, war.side_b) = (vec![a], vec![b]);
    let fresh = w.war.fighting.support[0].clone();
    for c in [a, b] {
        w.war.countries[usize::from(c)].formations = army.clone();
        let list = &mut w.war.fighting.support;
        if let Err(i) = list.binary_search_by_key(&c, |s| s.country) {
            let mut s = fresh.clone();
            s.country = c;
            list.insert(i, s);
        }
    }
    w
}

/// `b` gives `states` to `a`, for `pays` of money if any.
fn cession(a: &str, b: &str, states: &[&str], pays: Fixed) -> Proposal {
    let states = states.iter().map(|s| (*s).to_owned()).collect();
    let cede = ClauseKind::CedeStates { states };
    let mut p = treaty(cede, Side::Junior, Side::Senior);
    (p.side_a, p.side_b) = (vec![a.into()], vec![b.into()]);
    if pays.is_positive() {
        let pay = ClauseKind::Payment { amount: pays };
        let c = treaty(pay, Side::Senior, Side::Junior).clauses.remove(0);
        p.clauses.push(c);
    }
    p
}

/// What `b` answers `a`, and the term that weighed most in a refusal.
fn reply(w: &GameWorld, a: &str, b: &str, p: &Proposal) -> (ProposalAnswer, Option<ValueTerm>) {
    let sent = Pending {
        id: 0,
        from: a.into(),
        to: b.into(),
        proposal: p.clone(),
        sent: START,
        deadline: START,
        round: bf_sim::treaty_table::MAX_ROUNDS,
    };
    ai_answer(w, cat(), &sent, true, END_YEARS)
}

fn stance(w: &GameWorld, tag: &str) -> Stance {
    reading(w, cat(), &plain(), tag).expect("at war").stance
}

fn answer(w: &GameWorld, cat: &ClauseCatalogue, to: &str, p: &Proposal) -> ProposalAnswer {
    let from = if to == "BRA" { "URY" } else { "BRA" };
    let sent = Pending {
        id: 0,
        from: from.into(),
        to: to.into(),
        proposal: p.clone(),
        sent: START,
        deadline: START,
        round: bf_sim::treaty_table::MAX_ROUNDS,
    };
    ai_answer(w, cat, &sent, true, END_YEARS).0
}

fn signs(w: &GameWorld, to: &str, p: &Proposal) -> bool {
    answer(w, cat(), to, p) == ProposalAnswer::Accept
}

fn support(w: &mut GameWorld, tag: &str, change: impl Fn(&mut bf_sim::war::support::Support)) {
    let c = ix(w, tag);
    let list = &mut w.war.fighting.support;
    change(list.iter_mut().find(|s| s.country == c).unwrap());
}

/// `by` holds the region of `state` for `weeks`. Both lists are read in the order of the regions.
fn hold(w: &mut GameWorld, state: &str, by: &str, weeks: u32) {
    let (region, by) = (region(w, state), ix(w, by));
    w.war.fighting.control.push((region, by));
    w.war.fighting.control.sort_unstable();
    w.war
        .fighting
        .occupied
        .push(bf_sim::war::occupation::Occupied {
            region,
            by,
            weeks,
            resistance: 0,
            garrison: 1000,
            taken: Fixed::ZERO,
        });
    w.war.fighting.occupied.sort_by_key(|o| o.region);
}

/// Declared on, holding nothing: a peace that takes nothing, and no payment for it.
#[test]
fn who_was_attacked_signs_a_peace_at_no_loss() {
    let w = at_war();
    assert_eq!(stance(w, "URY"), Stance::Holds);
    assert!(signs(w, "URY", &plain()));
    assert!(signs(w, "URY", &pay(1_000_000, true)));
    assert!(!signs(w, "URY", &pay(100_000, false)));
    assert_eq!(end_worth(w, cat(), &plain(), "URY", END_YEARS), Fixed::ZERO);
}

/// The attacker wants something for its war: not the plain peace, nor paying for it; a payment, or
/// its demand.
#[test]
fn who_attacked_signs_what_gives_it_something() {
    let w = at_war();
    assert_eq!(stance(w, "BRA"), Stance::Fights);
    assert!(!signs(w, "BRA", &plain()));
    assert!(!signs(w, "BRA", &pay(1_000_000, true)));
    assert!(signs(w, "BRA", &pay(1_000_000, false)));
    let demand = treaty(ClauseKind::Union, Side::Junior, Side::Senior);
    assert!(signs(w, "BRA", &demand));
    // Off, it signs the plain peace: the end of the war is worth its forces' cost.
    let off = ClauseCatalogue {
        war_will: None,
        ..cat().clone()
    };
    assert!(war_end(w, &plain(), "BRA", END_YEARS).is_positive());
    assert_eq!(answer(w, &off, "BRA", &plain()), ProposalAnswer::Accept);
}

/// Who was attacked and took land of the attacker's fights for more too.
#[test]
fn who_holds_the_enemys_land_does_not_give_it_back_for_nothing() {
    let mut w = at_war().clone();
    hold(&mut w, "BRA-RS", "URY", 3);
    assert_eq!(stance(&w, "URY"), Stance::Fights);
    assert!(!signs(&w, "URY", &plain()));
    let r = reading(&w, cat(), &plain(), "URY").unwrap();
    assert!(r.occupies && !r.declared);
    assert_eq!((r.support, r.peace), (700, 300));
}

/// No land for the end of the war from who does not want out; the government that fell gives it.
#[test]
fn land_is_not_given_while_the_government_stands() {
    let mut w = at_war().clone();
    let state = ClauseKind::CedeStates {
        states: vec!["BRA-RS".into()],
    };
    let cede = treaty(state, Side::Senior, Side::Junior);
    assert!(!signs(&w, "BRA", &cede));
    for s in ["BRA", "URY"] {
        support(&mut w, s, |s| s.weeks = 60);
    }
    assert_eq!(stance(&w, "BRA"), Stance::Stalled);
    assert!(!signs(&w, "BRA", &cede), "nor once the war stands still");
    support(&mut w, "BRA", |s| s.fallen = Some(Fall::Cabinet));
    assert!(signs(&w, "BRA", &cede), "defeated");
}

/// The other side of it: Uruguay declared, and asks Brazil, who does not want out, for a state.
/// Refused by the land, whatever is paid for it; given by who wants out once Uruguay holds it. And to Uruguay, land out
/// of its demand is something for its war.
#[test]
fn who_was_attacked_does_not_give_a_state() {
    let mut w = war_between("URY", "BRA");
    let refused = (ProposalAnswer::Refuse, Some(ValueTerm::Territory));
    for pays in [0, 1_000_000] {
        let p = cession("URY", "BRA", &["BRA-RS"], Fixed::from_int(pays));
        assert_eq!(reading(&w, cat(), &p, "BRA").unwrap().stance, Stance::Holds);
        assert_eq!(reply(&w, "URY", "BRA", &p), refused, "for {pays}");
    }
    let p = cession("URY", "BRA", &["BRA-RS"], Fixed::ZERO);
    assert_eq!(
        reading(&w, cat(), &p, "URY").unwrap().stance,
        Stance::Fights
    );
    assert_eq!(reply(&w, "BRA", "URY", &p).0, ProposalAnswer::Accept);
    // Who wants out keeps a state so large while it holds it (`land_price_in_war`).
    support(&mut w, "BRA", |s| s.value = 299);
    assert_eq!(reply(&w, "URY", "BRA", &p), refused);
    hold(&mut w, "BRA-RS", "URY", 3);
    assert_eq!(reply(&w, "URY", "BRA", &p).0, ProposalAnswer::Accept);
}

/// A colony has at war the price it has in peace: refused for nothing and for half of it, signed
/// for twice. The buyer is the player: between two AIs land is sold only by who is in arrears (RV3d).
#[test]
fn a_colony_is_given_for_its_price() {
    let mut w = war_between("URY", "GBR");
    w.player = w
        .countries
        .iter()
        .find(|(_, c)| c.tag == "URY")
        .map(|(id, _)| id);
    let price = land_worth(&w, cat(), ix(&w, "GBR"), "JAM").expect("for sale");
    let ask = |pays: Fixed| cession("URY", "GBR", &["JAM"], pays);
    let refused = (ProposalAnswer::Refuse, Some(ValueTerm::Territory));
    assert_eq!(reply(&w, "URY", "GBR", &ask(Fixed::ZERO)), refused);
    let half = price.mul_ratio(1, 2);
    assert_eq!(reply(&w, "URY", "GBR", &ask(half)), refused);
    let twice = price.mul_ratio(2, 1);
    assert_eq!(
        reply(&w, "URY", "GBR", &ask(twice)).0,
        ProposalAnswer::Accept
    );
    // Who wants out gives it for the end of the war, that pays for so small a colony.
    support(&mut w, "GBR", |s| s.value = 299);
    let given = reply(&w, "URY", "GBR", &ask(Fixed::ZERO)).0;
    assert_eq!(given, ProposalAnswer::Accept);
}

/// The peace at no loss gives back what each side holds of the other's.
#[test]
fn the_peace_at_no_loss_gives_the_land_back_to_both() {
    let mut w = war_between("BRA", "ARG");
    hold(&mut w, "BRA-RS", "ARG", 60);
    hold(&mut w, "ARG-PATAGONIA", "BRA", 60);
    for tag in ["BRA", "ARG"] {
        support(&mut w, tag, |s| s.weeks = 60);
    }
    let mut p = plain();
    p.side_b = vec!["ARG".into()];
    for (a, b) in [("BRA", "ARG"), ("ARG", "BRA")] {
        assert_eq!(reply(&w, a, b, &p).0, ProposalAnswer::Accept, "{b}");
    }
    let owners = |w: &GameWorld| {
        ["BRA-RS", "ARG-PATAGONIA"].map(|s| w.econ.regions[region(w, s) as usize].market)
    };
    let before = owners(&w);
    assert_eq!(before, [ix(&w, "BRA"), ix(&w, "ARG")]);
    let start = Date::new(1925, 3, 11);
    let mut s = Session::new(w, 1925, start, 2, Some(data().rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.submit(GameCommand::ProposeTreaty {
        tag: "BRA".into(),
        to: "ARG".into(),
        proposal: p,
    });
    s.sim.run_until(Date::new(1925, 3, 24));
    let w = s.world();
    assert!(!w.war.conflicts.at_war(before[0], before[1]), "signed");
    assert_eq!(owners(w), before);
    let mut held = w.war.fighting.control.iter();
    assert!(
        held.all(|(_, by)| !before.contains(by)),
        "nobody holds the other's"
    );
}

/// Tibet in 1941, in the count of the player's profile: attacked, with next to no army and its
/// government standing, it asked for the peace by offering itself whole. With the switch it does
/// not, until its government falls.
#[test]
fn a_government_that_stands_does_not_offer_its_country() {
    // The week of Tibet's first offer of the union, and whether its government had fallen.
    let first = |d: &GameData| -> Option<(u32, bool)> {
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: "CHN".into() });
        s.sim.run_until(START);
        let w = s.sim.world_mut();
        let (c, t) = (ix(w, "CHN"), ix(w, "TIB"));
        let mut demand = treaty(ClauseKind::Union, Side::Junior, Side::Senior);
        (demand.side_a, demand.side_b) = (vec!["CHN".into()], vec!["TIB".into()]);
        w.war.conflicts.wars.push(War {
            id: 900,
            side_a: vec![c],
            side_b: vec![t],
            crisis: u32::MAX,
            demand,
            since: (1925, 3, 3),
        });
        (1..=26).find_map(|week| {
            (0..7).for_each(|_| {
                s.sim.step();
            });
            let w = s.world();
            let asked = w.treaties.table.open.iter().any(|p| {
                let union = |c: &Clause| matches!(c.kind, ClauseKind::Union);
                p.from == "TIB" && p.proposal.clauses.iter().any(union)
            });
            let fallen = w.war.fighting.support_of(t)?.fallen.is_some();
            asked.then_some((week, fallen))
        })
    };
    let off = first(&load(false)).expect("without the switch it offers itself");
    assert!(!off.1, "its government stands: {off:?}");
    if let Some((week, fallen)) = first(data()) {
        assert!(fallen && week > off.0, "week {week}, fallen {fallen}");
    }
}

/// Fallen, spent, or far weaker: as before the switch.
#[test]
fn who_wants_out_answers_as_before() {
    let off = ClauseCatalogue {
        war_will: None,
        ..cat().clone()
    };
    let all = [plain(), pay(1_000_000, true), pay(1_000_000, false)];
    type Change = fn(&mut GameWorld);
    let changes: [(&str, Change); 3] = [
        ("fallen", |w| {
            support(w, "BRA", |s| s.fallen = Some(Fall::Cabinet))
        }),
        ("spent", |w| support(w, "BRA", |s| s.value = 299)),
        ("weak", |w| {
            let b = usize::from(ix(w, "BRA"));
            w.war.countries[b].formations.clear();
        }),
    ];
    for (what, change) in changes {
        let mut w = at_war().clone();
        change(&mut w);
        assert_eq!(stance(&w, "BRA"), Stance::WantsOut, "{what}");
        for p in &all {
            let (on, off) = (answer(&w, cat(), "BRA", p), answer(&w, &off, "BRA", p));
            assert_eq!(on, off, "{what}: {p:?}");
        }
    }
}

/// A year in which nobody took land: the attacker signs the plain peace, and pays nothing for it.
/// Land taken in it, a state's worth, keeps it fighting; held for longer, it does not.
#[test]
fn a_war_that_stands_still_ends_at_no_loss() {
    let mut w = at_war().clone();
    for (weeks, want) in [(51, Stance::Fights), (52, Stance::Stalled)] {
        for tag in ["BRA", "URY"] {
            support(&mut w, tag, |s| s.weeks = weeks);
        }
        assert_eq!(stance(&w, "BRA"), want, "{weeks} weeks");
    }
    assert!(signs(&w, "BRA", &plain()));
    assert!(!signs(&w, "BRA", &pay(1_000_000, true)));
    for (weeks, want) in [(51, Stance::Fights), (52, Stance::Stalled)] {
        let mut held = w.clone();
        hold(&mut held, "BRA-RS", "URY", weeks);
        assert_eq!(stance(&held, "BRA"), want, "taken {weeks} weeks ago");
    }
}

/// The player's war: Brazil declares on Uruguay in March 1925, orders the advance on 1 April and
/// asks for a peace before it, with half of the country under it and with all of it. Prints what
/// Uruguay answers each time, without and with the switch.
/// Run: `bf-cargo test --release -p bf-sim --test war_will -- --ignored --nocapture`.
#[test]
#[ignore = "report: a war in the player's profile, twice"]
fn brazil_asks_uruguay_for_peace() {
    for on in [false, true] {
        println!("== war_will {on}");
        three_moments(&load(on));
    }
}

fn three_moments(d: &GameData) {
    let rules = d.rules();
    let treaties = rules.treaties.clone().unwrap();
    let cat = treaties.clauses.as_deref().unwrap();
    let depth = &rules.fight.as_ref().unwrap().depth_km;
    let start = Date::new(1925, 1, 1);
    let mut s = Session::new(d.new_world(), 1925, start, 2, Some(d.rules()));
    s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
    s.sim.run_until(Date::new(1925, 3, 2));
    let (b, u) = (ix(s.world(), "BRA"), ix(s.world(), "URY"));
    s.submit(GameCommand::Demand {
        tag: "BRA".into(),
        target: "URY".into(),
        demand: treaty(ClauseKind::Union, Side::Junior, Side::Senior),
        weeks: None,
    });
    for _ in 0..30 {
        let c = &s.world().war.conflicts;
        if c.at_war(b, u) {
            break;
        }
        if let Some(crisis) = c.crises.first().map(|c| c.id) {
            s.submit(GameCommand::Declare {
                tag: "BRA".into(),
                crisis,
                war: true,
            });
        }
        s.sim.step();
    }
    assert!(s.world().war.conflicts.at_war(b, u), "no war");
    s.sim.run_until(Date::new(1925, 4, 1));
    let asked = [
        ("the peace alone", plain()),
        ("Brazil pays 1M", pay(1_000_000, true)),
        ("Uruguay pays 1M", pay(1_000_000, false)),
        (
            "the union",
            treaty(ClauseKind::Union, Side::Junior, Side::Senior),
        ),
    ];
    let land = |w: &GameWorld| -> i64 {
        let f = &w.war.fighting;
        let regions = w.econ.regions.iter().zip(0u32..);
        let own = regions.filter(|(r, _)| r.market == u);
        let share = own.map(|(r, i)| {
            let taken = f.controller(i, u) != u;
            let into = f.advance.iter().filter(|(_, to, _)| *to == i);
            let km = into.map(|x| x.2).max().unwrap_or(Fixed::ZERO);
            let all = depth.get(&r.state).copied().unwrap_or(Fixed::ONE);
            let part = if taken { Fixed::ONE } else { km / all };
            (part * Fixed::from_int(1000)).to_int_floor().min(1000)
        });
        share.max().unwrap_or(0)
    };
    let print = |s: &Session, what: &str| {
        let w = s.world();
        let mil = &rules.war.as_ref().unwrap().0;
        let army = bf_sim::war::nuclear_use::land_men(mil, &w.war.countries[usize::from(u)]);
        let x = w.war.fighting.support_of(u);
        println!(
            "{} {what}: under Brazil {} per mille | men {army} | support {:?} fallen {:?} | stance {:?}",
            s.clock().date,
            land(w),
            x.map(|x| x.value),
            x.and_then(|x| x.fallen),
            reading(w, cat, &plain(), "URY").map(|r| r.stance),
        );
        for (name, p) in &asked {
            let sent = Pending {
                id: 0,
                from: "BRA".into(),
                to: "URY".into(),
                proposal: p.clone(),
                sent: s.clock().date,
                deadline: s.clock().date,
                round: bf_sim::treaty_table::MAX_ROUNDS,
            };
            println!(
                "    {name}: {:?}",
                ai_answer(w, cat, &sent, true, END_YEARS)
            );
        }
    };
    print(&s, "before the advance");
    s.submit(GameCommand::SetPosture {
        tag: "BRA".into(),
        enemy: "URY".into(),
        attack: true,
    });
    let mut half = false;
    for _ in 0..7 * 156 {
        s.sim.step();
        let w = s.world();
        if !w.war.conflicts.at_war(b, u) {
            println!("{} the war is over", s.clock().date);
            return;
        }
        let under = land(w);
        if under >= 1000 {
            print(&s, "all of it");
            watch(&mut s, 70);
            print(
                &s,
                "all of it, seventy weeks on, and Brazil answered nothing",
            );
            return;
        }
        if !half && under >= 500 {
            half = true;
            print(&s, "half of it");
        }
    }
    print(&s, "three years on, and not taken");
}

/// Brazil answers nothing for `weeks`: prints each change in what Uruguay has on the table, and
/// how what left it ended.
fn watch(s: &mut Session, weeks: u32) {
    let mut last = None;
    for _ in 0..weeks * 7 {
        s.sim.step();
        let t = &s.world().treaties.table;
        let open: Vec<_> = (t.open.iter().filter(|p| p.from == "URY"))
            .map(|p| (p.id, p.sent, p.deadline))
            .collect();
        let closed: Vec<_> = (t.closed.iter().filter(|c| c.from == "URY"))
            .map(|c| (c.id, c.date, c.outcome.clone()))
            .collect();
        let now = Some((open, closed));
        if now != last {
            let (open, closed) = now.as_ref().unwrap();
            println!(
                "    {} Uruguay's proposals: open {open:?} | closed {closed:?}",
                s.clock().date
            );
            last = now;
        }
    }
}
