//! The record of the player's decisions (`bf_sim::decisions`; docs/saves.pt-BR.md, "Registro das
//! decisões"), in the rules the player's own game runs: orders of every lever by a chosen country
//! are found, dated and followed, and a world with the record runs the same as one without it.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::bills::WHOLE;
use bf_sim::data::GameData;
use bf_sim::decisions::{Decision, DecisionEntry, DecisionsMonth};
use bf_sim::econ::levers::WorkKey;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::polity::{Enactor, LawChangeRecord};
use bf_sim::records::{EndedWar, WarEnd};
use bf_sim::save_format::{WORLD_MAGIC, WORLD_VERSION, decode_world, encode_world};
use bf_sim::treaty::{Agreement, AgreementStatus, Proposal};
use bf_sim::war::crisis::War;
use laplace_schelling::hash::hash_of;
use laplace_schelling::{Date, Fixed};

const PLAYER: &str = "FRA";
const START: Date = Date::new(1925, 1, 1);

fn data() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let play = GameData::profile(&root.join("data"), "play").unwrap_or_else(|e| panic!("{e}"));
        GameData::load_with(&root, &play).unwrap_or_else(|e| panic!("{e}"))
    })
}

fn index(w: &GameWorld, tag: &str) -> u16 {
    w.countries.iter().position(|(_, c)| c.tag == tag).unwrap() as u16
}

/// A campaign of [`PLAYER`], with the record or without it.
fn session(w: GameWorld, from: Date, record: bool) -> Session {
    let mut rules = data().rules();
    // A lower threshold than the game's: what a campaign of a year finishes in a month is small.
    rules.decisions = rules.decisions.filter(|_| record).map(|r| {
        let mut r = (*r).clone();
        r.works_share = 10;
        r.into()
    });
    let mut s = Session::new(w, 1925, from, 2, Some(rules));
    s.submit(GameCommand::ChoosePlayer { tag: PLAYER.into() });
    s
}

/// The month's reading, on its own.
fn reader() -> DecisionsMonth {
    let r = data().rules();
    DecisionsMonth {
        rules: r.decisions.expect("data/politics/decisions.ron"),
        catalogue: r.catalogue,
        borders: r.borders,
        duties: r.duties,
    }
}

/// The two goods and the partner the country imports most of.
fn imports(w: &GameWorld, ci: usize) -> (Vec<u16>, usize) {
    let m = &w.econ.markets[ci];
    let mut goods: Vec<usize> = (0..m.net_import.len()).collect();
    goods.sort_by_key(|&g| std::cmp::Reverse(m.net_import[g].max(Fixed::ZERO) * m.price[g]));
    let t = &w.econ.trade;
    let n = usize::from(t.n);
    let partner = (0..n).max_by_key(|p| t.year[p * n + ci]).unwrap();
    (goods[..2].iter().map(|g| *g as u16).collect(), partner)
}

/// Gives the orders of the test and runs to the end; `mark` sees each step's world.
fn campaign(record: bool) -> Session {
    let d = data();
    let mut s = session(d.new_world(), START, record);
    let tag = || PLAYER.to_string();
    s.sim.run_until(Date::new(1925, 3, 10));
    let ci = usize::from(index(s.world(), PLAYER));
    let (goods, partner) = imports(s.world(), ci);
    let tag_of = |s: &Session, c: usize| s.world().countries.iter().nth(c).unwrap().1.tag.clone();
    let partner = tag_of(&s, partner);

    // March: tax up by ten points, tariff on two goods, points on the largest partner; an embargo
    // imposed and lifted in the same month, which is nothing.
    let rates = |s: &Session| s.world().econ.markets[ci].budget.tax_rates;
    let up = |r: [Fixed; 3], by: i64| Some(r.map(|x| (x.raw() + by) as u16));
    s.submit(GameCommand::SetTaxRates {
        tag: tag(),
        rates: up(rates(&s), 100),
    });
    s.submit(GameCommand::SetGoodsTariff {
        tag: tag(),
        goods,
        per_mille: Some(600),
    });
    s.submit(GameCommand::SetPartnerTariff {
        tag: tag(),
        partner,
        per_mille: Some(200),
        breach: false,
    });
    let embargo = |target: &str, on| GameCommand::Embargo {
        tag: PLAYER.into(),
        target: target.into(),
        on,
    };
    s.submit(embargo("ARG", true));
    s.submit(embargo("BRA", true));
    s.sim.run_until(Date::new(1925, 3, 20));
    s.submit(embargo("ARG", false));

    // The law with the most support among those that take time, and the works of the first kinds.
    let rules = d.rules();
    let politics = rules.politics.unwrap();
    let (bills, governing) = (rules.bills.unwrap(), rules.governing.unwrap());
    let w = s.world();
    let law = (0..politics.laws.len())
        .filter(|&l| {
            let group = usize::from(politics.laws[l].group);
            w.politics.law_in_force(ci, group) != Some(l as u16)
                && politics.law_open(&w.research, ci, l)
        })
        .filter_map(|l| {
            let r = bills.read(&governing, &politics, w, ci, l, Date::new(1925, 3, 20))?;
            Some((r.support + r.street, std::cmp::Reverse(l)))
        })
        .max()
        .expect("a law that takes time");
    assert!(law.0 > 0, "{law:?}");
    let law = GameCommand::SetLaw {
        tag: tag(),
        law: law.1.0 as u16,
    };
    s.submit(law.clone());
    let home: Vec<u32> = (0..w_regions(&s))
        .filter(|r| usize::from(s.world().econ.regions[*r as usize].market) == ci)
        .collect();
    let rail = d
        .catalogue
        .buildings
        .iter()
        .position(|b| b.key == "railway");
    let rail = rail.expect("railways") as u16;
    for r in home.iter().take(40) {
        s.submit(GameCommand::AddWork {
            tag: tag(),
            region: *r,
            kind: rail,
        });
    }

    // Asked for again on its way, the law keeps the day of the first order; its vote is brought to
    // the first of April.
    s.sim.run_until(Date::new(1925, 3, 25));
    s.submit(law);
    s.sim.run_until(Date::new(1925, 3, 28));
    let [bill] = &mut s.sim.world_mut().bills.bills[..] else {
        panic!("one bill")
    };
    bill.done = WHOLE - 1;

    // Three points more in each of two months: under the threshold one by one, over it together.
    for month in [6, 7] {
        s.sim.run_until(Date::new(1925, month, 10));
        s.submit(GameCommand::SetTaxRates {
            tag: tag(),
            rates: up(rates(&s), -30),
        });
    }

    // The method of the kind with the most jobs that has another one.
    let w = s.world();
    let kind = (0..d.catalogue.buildings.len())
        .filter(|&k| d.catalogue.buildings[k].methods.len() > 1)
        .max_by_key(|&k| {
            (w.econ
                .regions
                .iter()
                .filter(|r| usize::from(r.market) == ci))
            .flat_map(|r| &r.plants)
            .filter(|p| usize::from(p.kind) == k)
            .map(|p| {
                let m = &d.catalogue.buildings[k].methods[usize::from(p.method)];
                p.staffing.raw() * p.levels * m.workers
            })
            .sum::<i64>()
        })
        .unwrap();
    s.submit(GameCommand::SetMethod {
        tag: tag(),
        kind: kind as u16,
        method: Some(0),
    });
    s.sim.run_until(Date::new(1926, 4, 3));
    s
}

fn w_regions(s: &Session) -> u32 {
    s.world().econ.regions.len() as u32
}

#[test]
fn a_campaign_with_the_record_runs_as_one_without_it() {
    let (with, without) = std::thread::scope(|t| {
        let a = t.spawn(|| campaign(true));
        let b = t.spawn(|| campaign(false));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(with.state_hash(), without.state_hash());
    assert!(without.world().decisions.entries.is_empty());

    let w = with.world();
    let state = &w.decisions;
    for e in &state.entries {
        println!("{} {:?} {:?} {:?}", e.date, e.ordered, e.what, e.group);
    }
    let of = |f: fn(&Decision) -> bool| -> Vec<&DecisionEntry> {
        state.entries.iter().filter(|e| f(&e.what)).collect()
    };
    let taxes = of(|d| matches!(d, Decision::Tax { .. }));
    let days: Vec<Date> = taxes.iter().map(|e| e.date).collect();
    assert_eq!(days, [Date::new(1925, 3, 10), Date::new(1925, 7, 10)]);
    let [first, _] = &taxes[..] else {
        unreachable!()
    };
    assert_eq!(first.group.len(), 8);
    let [Some(on), Some(after), None] = &first.portraits else {
        panic!("{:?}", first.portraits)
    };
    assert_eq!(
        (on.date, after.date),
        (Date::new(1925, 4, 1), Date::new(1926, 4, 1))
    );
    for p in [
        &on.own,
        &after.own,
        &on.group.unwrap(),
        &after.group.unwrap(),
    ] {
        assert!(p.gdp_per_thousand > Fixed::ZERO, "{p:?}");
        assert!((20..80).contains(&p.life.to_int_round()), "{p:?}");
        assert!(
            p.literacy > Fixed::ZERO && p.literacy <= Fixed::ONE,
            "{p:?}"
        );
        assert!(p.legitimacy > Fixed::ZERO, "{p:?}");
    }
    assert_eq!((on.own.months, after.own.months), (3, 12));
    // The running year is that of the yearly record, but for the months between.
    let ci = usize::from(index(w, PLAYER));
    let people: i64 = (w.econ.regions.iter())
        .filter(|r| usize::from(r.market) == ci)
        .map(|r| r.population())
        .sum();
    let year = w.econ.markets[ci].gdp_last_year.to_f64_lossy() * 1000.0 / people as f64;
    let run = after.own.gdp_per_thousand.to_f64_lossy();
    assert!((run / year - 1.0).abs() < 0.1, "{run} against {year}");

    assert_eq!(of(|d| matches!(d, Decision::Tariff { .. })).len(), 1);
    assert_eq!(of(|d| matches!(d, Decision::PartnerTariff { .. })).len(), 1);
    let bra = index(w, "BRA");
    let embargoes = of(|d| matches!(d, Decision::Embargo { .. }));
    let [e] = &embargoes[..] else {
        panic!("{embargoes:?}")
    };
    assert_eq!(
        e.what,
        Decision::Embargo {
            on_whom: bra,
            on: true
        }
    );
    assert!(!e.group.contains(&bra));
    let laws = of(|d| matches!(d, Decision::Law { .. }));
    assert_eq!(laws.len(), 1);
    assert_eq!(laws[0].ordered, Some(Date::new(1925, 3, 20)));
    assert_eq!(laws[0].date, Date::new(1925, 4, 1));
    assert_eq!(of(|d| matches!(d, Decision::Method { .. })).len(), 1);
    let works = of(|d| matches!(d, Decision::Works { .. }));
    assert!(!works.is_empty());
    for e in works {
        assert!(e.ordered.unwrap() < e.date, "{e:?}");
    }

    // A save keeps the record; the world runs the same with it cleared on the way.
    let bytes = encode_world(w, None).unwrap();
    let kept = decode_world(&bytes).unwrap();
    assert_eq!(kept.decisions, *state);
    let mut bare = kept.clone();
    bare.decisions = Default::default();
    assert_eq!(hash_of(&bare), hash_of(&kept));
    println!(
        "{} bytes in {}, {} entries",
        bytes.len() - encode_world(&bare, None).unwrap().len(),
        bytes.len(),
        state.entries.len()
    );
    let run = |w: GameWorld| {
        let mut s = session(w, Date::new(1926, 4, 3), true);
        s.sim.run_until(Date::new(1926, 5, 10));
        s.state_hash()
    };
    assert_eq!(run(kept), run(bare));
}

/// What the test cannot order in a few months, put in the world by hand.
#[test]
fn wars_agreements_and_laws_are_read_off_the_world() {
    let d = data();
    let mut w = d.new_world();
    w.player = w.country_by_tag(PLAYER);
    let reader = reader();
    let (fra, ger, esp) = (index(&w, PLAYER), index(&w, "GER"), index(&w, "ESP"));
    let demand = || Proposal {
        side_a: vec![PLAYER.into()],
        side_b: vec!["GER".into()],
        clauses: Vec::new(),
        term_years: None,
        notice_years: 0,
    };
    let war = |id, foe| War {
        id,
        side_a: vec![fra],
        side_b: vec![foe],
        crisis: 900,
        demand: demand(),
        since: (1925, 1, 20),
    };
    let law = |date, by| LawChangeRecord {
        date,
        country: fra,
        from: 0,
        to: 1,
        by,
    };
    let signed = Agreement {
        id: 9_000,
        key: "test".into(),
        side_a: vec!["ESP".into()],
        side_b: vec![PLAYER.into()],
        signed: 1925,
        term_years: None,
        notice_years: 0,
        kept: Vec::new(),
        status: AgreementStatus::InForce,
    };
    // The first reading only learns what is there.
    reader.read(Date::new(1925, 1, 1), &mut w);
    assert!(w.decisions.entries.is_empty() && w.decisions.seen.is_some());

    w.war.conflicts.wars.push(war(901, ger));
    w.treaties.agreements.push(signed.clone());
    let day = Date::new(1925, 1, 15);
    w.politics.changes.push(law(day, Enactor::Command));
    let declare = GameCommand::Declare {
        tag: PLAYER.into(),
        crisis: 900,
        war: true,
    };
    bf_sim::decisions::ordered(&mut w, &declare, Date::new(1925, 1, 18));
    // Another country's order is not the player's.
    let other = GameCommand::Declare {
        tag: "GER".into(),
        crisis: 902,
        war: true,
    };
    bf_sim::decisions::ordered(&mut w, &other, Date::new(1925, 1, 18));
    assert_eq!(w.decisions.orders.len(), 1);
    reader.read(Date::new(1925, 2, 1), &mut w);
    let found = |w: &GameWorld, from: usize| -> Vec<(Decision, Date, Option<Date>)> {
        (w.decisions.entries[from..].iter())
            .map(|e| (e.what.clone(), e.date, e.ordered))
            .collect()
    };
    let begun = |id, foe| Decision::War {
        id,
        others: vec![foe],
        end: None,
    };
    let bond = |signed| Decision::Agreement {
        id: 9_000,
        others: vec![esp],
        signed,
    };
    assert_eq!(
        found(&w, 0),
        [
            (Decision::Law { from: 0, to: 1 }, day, None),
            (bond(true), Date::new(1925, 2, 1), None),
            (
                begun(901, ger),
                Date::new(1925, 1, 20),
                Some(Date::new(1925, 1, 18))
            ),
        ]
    );
    let groups: Vec<&Vec<u16>> = w.decisions.entries.iter().map(|e| &e.group).collect();
    assert!(groups.iter().all(|g| g.len() == 8 && !g.contains(&fra)));
    assert!(!groups[1].contains(&esp) && groups.iter().all(|g| !g.contains(&ger)));
    assert!(w.decisions.orders.is_empty());

    // The war ends, another begins and ends between two readings, the agreement is denounced.
    w.war.conflicts.wars.clear();
    for (id, foe) in [(901, ger), (903, esp)] {
        w.records.wars.push(EndedWar {
            id,
            side_a: vec![foe],
            side_b: vec![fra],
            demand: demand(),
            since: Date::new(1925, 2, 5),
            until: Date::new(1925, 2, 20),
            end: WarEnd::Withdrawn,
            agreement: None,
            held: Vec::new(),
        });
    }
    w.treaties.agreements.retain(|a| a.id != signed.id);
    w.records.notices.push(bf_sim::records::Notice {
        agreement: signed.id,
        by: "ESP".into(),
        date: Date::new(1925, 2, 10),
        ends: 1925,
    });
    // A law of a movement's is not the player's.
    w.politics.changes.push(law(day, Enactor::Movement(0)));
    reader.read(Date::new(1925, 3, 1), &mut w);
    let ended = |id, foe| Decision::War {
        id,
        others: vec![foe],
        end: Some(WarEnd::Withdrawn),
    };
    let until = Date::new(1925, 2, 20);
    assert_eq!(
        found(&w, 3),
        [
            (bond(false), Date::new(1925, 3, 1), None),
            (begun(903, esp), Date::new(1925, 2, 5), None),
            (ended(901, ger), until, None),
            (ended(903, esp), until, None),
        ]
    );

    // Another country taken: what it had is no decision, and the old entries are followed on.
    w.player = w.country_by_tag("ESP");
    reader.read(Date::new(1927, 3, 1), &mut w);
    assert_eq!(w.decisions.entries.len(), 7);
    let e = &w.decisions.entries[0];
    assert_eq!(e.country, fra);
    assert!(e.portraits.iter().all(Option::is_some));

    // Past the ceiling, the laws, agreements and wars leave by age.
    let mut few = (*reader.rules).clone();
    few.kept = 2;
    let reader = DecisionsMonth {
        rules: few.into(),
        ..reader
    };
    let last = found(&w, 5);
    reader.read(Date::new(1927, 4, 1), &mut w);
    assert_eq!(found(&w, 0), last);
}

/// A work taken out of the queue leaves no order behind.
#[test]
fn a_work_cancelled_is_forgotten() {
    let d = data();
    let mut s = session(d.new_world(), START, true);
    s.sim.run_until(Date::new(1925, 1, 5));
    let ci = usize::from(index(s.world(), PLAYER));
    let rail = d
        .catalogue
        .buildings
        .iter()
        .position(|b| b.key == "railway");
    let kind = rail.unwrap() as u16;
    let region = (s.world().econ.regions.iter())
        .position(|r| usize::from(r.market) == ci)
        .unwrap() as u32;
    s.submit(GameCommand::AddWork {
        tag: PLAYER.into(),
        region,
        kind,
    });
    s.sim.run_until(Date::new(1925, 1, 7));
    assert_eq!(s.world().decisions.orders.len(), 1);
    let queue = &s.world().econ.markets[ci].queue;
    let ours = queue.iter().rfind(|p| p.region == region && p.kind == kind);
    let work = WorkKey::of(ours.expect("the work in the queue"));
    s.submit(GameCommand::CancelWork {
        tag: PLAYER.into(),
        work,
    });
    s.sim.run_until(Date::new(1925, 2, 2));
    assert!(s.world().decisions.orders.is_empty());
}

/// Works too small for the threshold are left out, but for the kinds of `landmarks`: a port once a
/// year, a monument every time.
#[test]
fn small_works_enter_when_their_kind_is_a_landmark() {
    let d = data();
    let mut w = d.new_world();
    w.player = w.country_by_tag(PLAYER);
    let reader = reader();
    let kind = |key: &str| {
        let at = d.catalogue.buildings.iter().position(|b| b.key == key);
        at.unwrap_or_else(|| panic!("{key}")) as u16
    };
    let [port, school, monument] = ["port", "school", "monument"].map(kind);
    reader.read(Date::new(1925, 1, 1), &mut w);
    let mut month = |year, m: u8, of: &[(u16, i64)]| {
        let before = w.decisions.entries.len();
        w.decisions.spending = Fixed::from_int(100_000);
        let done = Date::new(year, m, 10);
        for (kind, cost) in of {
            w.decisions.built.push(bf_sim::decisions::Built {
                kind: *kind,
                works: 1,
                cost: Fixed::from_int(*cost),
                done,
                ordered: Date::new(1925, 1, 5),
            });
        }
        reader.read(Date::new(year, m + 1, 1), &mut w);
        (w.decisions.entries[before..].iter())
            .map(|e| match e.what {
                Decision::Works { kind, .. } => kind,
                _ => panic!("{e:?}"),
            })
            .collect::<Vec<u16>>()
    };
    let small = [(port, 1), (school, 1), (monument, 1)];
    assert_eq!(month(1925, 1, &small), [port, monument]);
    assert_eq!(month(1925, 2, &small), [monument]);
    // Large works enter whatever the kind and whatever came before.
    let large = [(port, 1_000_000), (school, 1_000_000)];
    assert_eq!(month(1925, 3, &large), [port, school]);
    assert_eq!(month(1926, 2, &small), [monument]);
    assert_eq!(month(1926, 3, &small), [port, monument]);
}

/// A version 127 body ends before the record, empty without a player: seven empty parts.
#[test]
fn a_save_from_before_the_record_opens_with_it_empty() {
    let mut w = data().new_world();
    // Handed over by the rules when a session opens, not saved.
    w.borders.defence = None;
    let mut bytes = encode_world(&w, None).unwrap();
    assert_eq!(bytes.split_off(bytes.len() - 7), [0; 7]);
    let at = WORLD_MAGIC.len();
    assert_eq!(bytes[at..at + 4], WORLD_VERSION.to_le_bytes());
    bytes[at..at + 4].copy_from_slice(&127u32.to_le_bytes());
    assert_eq!(decode_world(&bytes).unwrap(), w);
}

/// How many decisions a long campaign keeps and what they weigh in the save. The orders are a
/// script, not a person's campaign: taxes and tariffs nudged or moved, a law asked for every
/// eighteen months, public works every quarter, a pact, an embargo, a method and a demand now and
/// then. `CAMPAIGN=FRA,30 cargo test -p bf-sim --release --test decisions -- --ignored --nocapture`
#[test]
#[ignore = "a measure of minutes, printed"]
fn a_scripted_campaign_counted() {
    use bf_sim::treaty::{Clause, ClauseKind, Side};
    let of = std::env::var("CAMPAIGN").unwrap_or_else(|_| "FRA,30".into());
    let (tag, years) = of.split_once(',').expect("TAG,YEARS");
    let years: i32 = years.parse().unwrap();
    let d = data();
    let mut rules = d.rules();
    let politics = rules.politics.clone().unwrap();
    // `WORKS=1` records every work and prints it with what the government spent in the year, to
    // read any threshold off one run.
    let every = std::env::var_os("WORKS").is_some();
    if every {
        let mut all = (*rules.decisions.unwrap()).clone();
        (all.works_share, all.kept) = (0, usize::MAX);
        rules.decisions = Some(all.into());
    }
    let mut looked = 0;
    let mut s = Session::new(d.new_world(), 1925, START, 2, Some(rules));
    s.submit(GameCommand::ChoosePlayer { tag: tag.into() });
    let own = || tag.to_string();
    let ci = usize::from(index(s.world(), tag));
    let kinds: Vec<u16> = ["railway", "school", "hospital", "power_plant", "steel_mill"]
        .iter()
        .filter_map(|k| d.catalogue.buildings.iter().position(|b| b.key == *k))
        .map(|k| k as u16)
        .collect();
    let begun = std::time::Instant::now();
    for quarter in 0..years * 4 {
        let (year, q) = (1925 + quarter / 4, quarter % 4);
        for back in [2, 1, 0] {
            let month = year * 12 + q * 3 - back;
            if month < 1925 * 12 {
                continue;
            }
            s.sim
                .run_until(Date::new(month / 12, (month % 12 + 1) as u8, 10));
            let state = &s.world().decisions;
            let spent: Fixed = state.spent.iter().copied().sum();
            let spent = spent.to_f64_lossy() * 12.0 / state.spent.len().max(1) as f64;
            for e in state.entries.iter().skip(looked) {
                if let Decision::Works { kind, works, cost } = e.what
                    && every
                {
                    let key = &d.catalogue.buildings[usize::from(kind)].key;
                    let share = cost.to_f64_lossy() / spent;
                    println!("WORK {tag} {} {key} {works} {share:.4}", e.date);
                }
            }
            looked = state.entries.len();
        }
        let n = quarter as usize;
        // Works: ten a quarter, of one kind, over the country's states.
        let regions = &s.world().econ.regions;
        let home: Vec<u32> = (0..regions.len())
            .filter(|&r| usize::from(regions[r].market) == ci)
            .map(|r| r as u32)
            .collect();
        for i in 0..10.min(home.len()) {
            s.submit(GameCommand::AddWork {
                tag: own(),
                region: home[(n * 10 + i) % home.len()],
                kind: kinds[n % kinds.len()],
            });
        }
        let w = s.world();
        let partners: Vec<String> = {
            let t = &w.econ.trade;
            let m = usize::from(t.n);
            let mut by: Vec<usize> = (0..m).filter(|p| *p != ci).collect();
            by.sort_by_key(|p| std::cmp::Reverse(t.last_year.get(p * m + ci).copied()));
            let tags: Vec<&String> = w.countries.iter().map(|(_, c)| &c.tag).collect();
            by.iter().take(12).map(|p| tags[*p].clone()).collect()
        };
        // Taxes: a small move most years, a large one every fourth.
        if q == 0 && year % 2 == 1 {
            let by = if year % 4 == 1 { 60 } else { 20 };
            let up = if year % 8 < 4 { 1 } else { -1 };
            let now = w.econ.markets[ci].budget.tax_rates;
            let rates = now.map(|r| (r.raw() + by * up).clamp(0, 600) as u16);
            s.submit(GameCommand::SetTaxRates {
                tag: own(),
                rates: Some(rates),
            });
        }
        if q == 1 && year % 2 == 0 {
            let (goods, _) = imports(s.world(), ci);
            s.submit(GameCommand::SetGoodsTariff {
                tag: own(),
                goods,
                per_mille: Some([100, 350, 200][n / 8 % 3]),
            });
        }
        if q == 2 && year % 3 == 0 {
            s.submit(GameCommand::SetPartnerTariff {
                tag: own(),
                partner: partners[n / 12 % 3].clone(),
                per_mille: Some([150, -100][n / 12 % 2]),
                breach: false,
            });
        }
        if quarter % 6 == 3 {
            let w = s.world();
            let law = (0..politics.laws.len())
                .map(|i| (i + n * 7) % politics.laws.len())
                .find(|&l| {
                    let g = usize::from(politics.laws[l].group);
                    w.politics
                        .law_in_force(ci, g)
                        .is_some_and(|x| usize::from(x) != l)
                        && politics.law_open(&w.research, ci, l)
                });
            if let Some(law) = law {
                s.submit(GameCommand::SetLaw {
                    tag: own(),
                    law: law as u16,
                });
            }
        }
        if q == 3 && year % 5 == 0 {
            s.submit(GameCommand::SetMethod {
                tag: own(),
                kind: (n % d.catalogue.buildings.len()) as u16,
                method: Some(0),
            });
        }
        if q == 3 && year % 10 == 2 {
            for on in [true, false] {
                let at = if on { n / 40 } else { (n / 40).wrapping_sub(1) };
                if let Some(target) = partners.get(3 + at) {
                    s.submit(GameCommand::Embargo {
                        tag: own(),
                        target: target.clone(),
                        on,
                    });
                }
            }
        }
        let to = partners[n / 8 % partners.len()].clone();
        let clause = |kind| Clause {
            kind,
            giver: Side::Junior,
            receiver: Side::Senior,
            until: None,
            note: None,
        };
        let proposal = |clauses| Proposal {
            side_a: vec![own()],
            side_b: vec![to.clone()],
            clauses,
            term_years: Some(10),
            notice_years: 1,
        };
        if q == 2 && year % 2 == 1 {
            s.submit(GameCommand::ProposeTreaty {
                tag: own(),
                to: to.clone(),
                proposal: proposal(vec![clause(ClauseKind::NonAggression)]),
            });
        }
        if q == 1 && year % 25 == 10 {
            let of = Fixed::from_int(1000);
            s.submit(GameCommand::Demand {
                tag: own(),
                target: to.clone(),
                demand: proposal(vec![clause(ClauseKind::Payment { amount: of })]),
                weeks: None,
            });
        }
        let crises: Vec<u32> = (s.world().war.conflicts.crises.iter())
            .filter(|c| usize::from(c.by) == ci)
            .map(|c| c.id)
            .collect();
        for crisis in crises {
            s.submit(GameCommand::Declare {
                tag: own(),
                crisis,
                war: true,
            });
        }
    }
    let w = s.world();
    let state = &w.decisions;
    let name = |e: &DecisionEntry| {
        let all = format!("{:?}", e.what);
        all.split([' ', '{']).next().unwrap_or_default().to_string()
    };
    let mut by = std::collections::BTreeMap::<(i32, String), u32>::new();
    for e in &state.entries {
        *by.entry((e.date.year / 10 * 10, name(e))).or_default() += 1;
    }
    println!("{by:#?}");
    let mut bare = w.clone();
    bare.decisions = Default::default();
    let size = |w: &GameWorld| encode_world(w, None).unwrap().len();
    let mut no_window = w.clone();
    no_window.decisions.windows.clear();
    println!(
        "{of}: {} entries, {:.1} a year, {} bytes of which {} the running year, save {}, {:?}",
        state.entries.len(),
        state.entries.len() as f64 / f64::from(years),
        size(w) - size(&bare),
        size(w) - size(&no_window),
        size(w),
        begun.elapsed()
    );
}
