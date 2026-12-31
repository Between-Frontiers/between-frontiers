//! Technologies the state orders (switch `tech_orders`, docs/research.pt-BR.md, "Encomenda
//! tecnológica") on the real scenario.

use std::path::PathBuf;
use std::sync::OnceLock;

use bf_sim::borders::op::{Operation, Terms};
use bf_sim::data::GameData;
use bf_sim::game::{GameCommand, GameWorld, Session};
use bf_sim::research::{Stage, TechTree};
use bf_sim::save_format::{decode_world, encode_world};
use bf_sim::tech_orders::{Form, Limit, Means, OrdersSetup, Refusal, TechOrder};
use laplace_schelling::{Date, Fixed};

/// The scenario of 1925 with the calendar of 1955: what the orders read is the year and the stages.
const START: Date = Date::new(1955, 1, 1);
/// The day after the research of March: the money bought in February has been used.
const LATER: Date = Date::new(1955, 3, 23);

fn load(switches: &str) -> GameData {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    GameData::load_with(&root, switches).unwrap()
}

fn on() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load("schooling,practice_path,tech_orders"))
}

fn off() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| load("schooling,practice_path"))
}

/// The same with the war on: the nuclear programmes only run with it.
fn at_arms() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut d = load("schooling,practice_path,tech_orders");
        d.enable_crisis();
        d.switches.war = true;
        d
    })
}

fn tree() -> &'static TechTree {
    on().tree.as_deref().unwrap()
}

fn setup() -> OrdersSetup {
    let file = on().tech_orders.as_ref().unwrap();
    file.resolve(tree(), &on().catalogue).unwrap()
}

fn tech(key: &str) -> usize {
    tree().tech(key).unwrap_or_else(|| panic!("no {key}"))
}

/// The world with technology `key` at `stage` in `tag`, and all it needs at `needs`.
fn world(tag: &str, key: &str, stage: Stage, needs: Stage) -> (GameWorld, usize, usize) {
    ready(on(), tag, key, stage, needs)
}

fn ready(
    data: &GameData,
    tag: &str,
    key: &str,
    stage: Stage,
    needs: Stage,
) -> (GameWorld, usize, usize) {
    let mut w = data.new_world();
    let c = w.countries.iter().position(|(_, c)| c.tag == tag).unwrap();
    let t = tech(key);
    let mut open: Vec<usize> = tree().techs[t].requires.iter().map(|&r| r.into()).collect();
    while let Some(r) = open.pop() {
        w.research.stage[c][r] = needs;
        open.extend(tree().techs[r].requires.iter().map(|&r| usize::from(r)));
    }
    w.research.stage[c][t] = stage;
    w.research.progress[c][t] = Fixed::ZERO;
    (w, c, t)
}

fn session(data: &GameData, w: &GameWorld) -> Session {
    Session::new(w.clone(), 1925, START, 2, Some(data.rules()))
}

fn order(tag: &str, t: usize, share: Option<u16>, priority: bool) -> GameCommand {
    GameCommand::OrderTechnology {
        tag: tag.into(),
        tech: t as u16,
        share,
        priority,
        site: None,
    }
}

fn means(points_a_year: i64, gdp: i64, share: u16, priority: bool) -> Means {
    Means {
        points: Fixed::from_ratio(points_a_year, 12),
        gdp: Fixed::from_int(gdp),
        share,
        priority,
        alone: Fixed::ZERO,
        later: Fixed::ZERO,
        saved: Fixed::ZERO,
        carry: 0,
    }
}

#[test]
fn what_may_be_ordered() {
    let rule = setup();
    let (w, c, _) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let may = |key: &str| rule.may(&w, tree(), c, tech(key));
    assert_eq!(may("nuclear_power"), Ok(Form::Order));
    assert_eq!(may("nuclear_fission"), Err(Refusal::Done));
    assert_eq!(may("atomic_bomb"), Err(Refusal::Bomb));
    assert_eq!(may("mass_schooling"), Err(Refusal::School));
    let (w, c, t) = world("BRA", "supermarket", Stage::Industrial, Stage::Industrial);
    assert_eq!(rule.may(&w, tree(), c, t), Ok(Form::Programme));
}

/// A refusal for want of science names all that is left to understand, in the order to research it.
#[test]
fn an_unknown_technology_says_what_is_left() {
    let rule = setup();
    let w = on().new_world();
    let c = w
        .countries
        .iter()
        .position(|(_, c)| c.tag == "BRA")
        .unwrap();
    let left = |w: &GameWorld| match rule.may(w, tree(), c, tech("nuclear_power")) {
        Err(Refusal::Unknown(left)) => left,
        other => panic!("{other:?}"),
    };
    let all = left(&w);
    assert_eq!(all.last(), Some(&(tech("nuclear_power") as u16)));
    for key in ["nuclear_fission", "uranium_enrichment"] {
        assert!(all.contains(&(tech(key) as u16)), "{key}");
    }
    let mut stages = w.research.stage[c].clone();
    for &t in &all {
        let t = usize::from(t);
        assert_eq!(stages[t], Stage::Unknown);
        let ready = |r: &u16| stages[usize::from(*r)] != Stage::Unknown;
        assert!(tree().techs[t].requires.iter().all(ready));
        stages[t] = Stage::Science;
    }
    // Understood, with a requirement that is not: only that one is left.
    let mut w = w;
    w.research.stage[c] = stages;
    w.research.stage[c][tech("uranium_enrichment")] = Stage::Unknown;
    assert_eq!(left(&w), [tech("uranium_enrichment") as u16]);
}

#[test]
fn a_refused_order_leaves_nothing_and_off_the_command_does_nothing() {
    let (w, _, t) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let day = Date::new(1955, 1, 3);
    let mut s = session(on(), &w);
    s.submit(order("USA", tech("atomic_bomb"), Some(50), false));
    s.submit(order("USA", t, Some(0), false));
    s.sim.run_until(day);
    assert!(s.world().tech_orders.is_empty());
    s.submit(order("USA", t, Some(u16::MAX), false));
    s.sim.run_until(Date::new(1955, 1, 5));
    let rows = &s.world().tech_orders.rows;
    assert_eq!((rows.len(), rows[0].share), (1, 2000), "the ceiling of 2 %");
    s.submit(order("USA", t, Some(1), false));
    s.sim.run_until(Date::new(1955, 1, 6));
    let rows = &s.world().tech_orders.rows;
    assert_eq!(rows[0].share, 10, "the least the screen can show");

    let mut plain = session(off(), &w);
    let mut asked = session(off(), &w);
    asked.submit(order("USA", t, Some(50), false));
    for s in [&mut plain, &mut asked] {
        s.sim.run_until(day);
    }
    assert_eq!(plain.state_hash(), asked.state_hash());
}

/// Money and people make the month, the rest of the research pays for it, stopping keeps the
/// progress, and a save in the middle goes on the same.
#[test]
fn an_order_spends_holds_people_and_stops() {
    let (w, c, t) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let mut plain = session(on(), &w);
    let mut asked = session(on(), &w);
    asked.submit(order("USA", t, Some(400), true));
    plain.sim.run_until(LATER);
    asked.sim.run_until(LATER);
    let row = asked.world().tech_orders.of(c, Form::Order).unwrap();
    assert!(row.spent.is_positive() && !row.buying.is_empty(), "{row:?}");
    // Only who has an order keeps the reading of its purchases; without one, nothing is kept.
    let kept = &asked.world().tech_orders.line_share;
    assert!((kept.iter().enumerate()).all(|(k, s)| s.is_positive() == (k == c)));
    assert!(plain.world().tech_orders.is_empty());
    let progress = |s: &Session, t: usize| s.world().research.progress[c][t];
    assert!(progress(&asked, t) > progress(&plain, t));
    // The others at the same stage, which share what is left of the research.
    let others = |s: &Session| -> Fixed {
        (0..tree().techs.len())
            .filter(|&o| o != t && w.research.stage[c][o] == Stage::Science)
            .filter(|&o| !tree().is_practice(o))
            .filter(|&o| s.world().research.stage[c][o] == Stage::Science)
            .map(|o| progress(s, o))
            .sum()
    };
    assert!(others(&asked) < others(&plain));

    let bytes = encode_world(asked.world(), None).unwrap();
    let again = decode_world(&bytes).unwrap();
    assert_eq!(again.tech_orders, asked.world().tech_orders);

    let done = progress(&asked, t);
    asked.submit(order("USA", t, None, false));
    asked.sim.run_until(Date::new(1955, 3, 25));
    assert!(asked.world().tech_orders.is_empty());
    assert_eq!(progress(&asked, t), done);
}

/// A programme carries the service further where it does not reach everyone, and only there.
#[test]
fn a_programme_helps_only_where_the_service_falls_short() {
    let month = Date::new(1955, 1, 23);
    let run = |needs: Stage, ask: bool| {
        let (w, c, t) = world("BRA", "supermarket", Stage::Science, needs);
        let mut s = session(on(), &w);
        if ask {
            s.submit(order("BRA", t, Some(1), true));
        }
        s.sim.run_until(month);
        let spent = (s.world().tech_orders.of(c, Form::Programme)).map(|o| (o.share, o.spent));
        (s.world().research.progress[c][t], spent)
    };
    let (alone, none) = run(Stage::Industrial, false);
    let (helped, row) = run(Stage::Industrial, true);
    assert_eq!(none, None);
    let (share, spent) = row.unwrap();
    assert!(share == 0 && spent.is_positive());
    assert!(helped > alone, "{helped} {alone}");
    // All it needs is everywhere: the reach is whole already.
    assert_eq!(run(Stage::Diffused, true).0, run(Stage::Diffused, false).0);
}

/// The cases of the study with the output and the research of the year, held still
/// (docs/research.pt-BR.md, "Encomenda tecnológica").
#[test]
fn the_forecast_says_when_how_much_and_what_holds_it() {
    let (rule, t) = (setup(), tech("nuclear_power"));
    let science = (Stage::Science, Fixed::ZERO);
    // United States, 1951, 0.05 % of GDP: the time of the work holds it, not the people.
    let usa = |share| means(2135, 3_370_000_000_000, share, false);
    let f = rule.forecast(tree(), t, science, (1951, 1), usa(50));
    assert_eq!(f.limit, Some(Limit::Time));
    let (made, _) = f.industry.unwrap();
    assert!((1955..=1960).contains(&made), "{f:?}");
    assert!(f.held * 20 <= usa(50).points, "{f:?}");
    // Asked five years before history, it spends at least a quarter more.
    let (late, early) = (
        rule.forecast(tree(), t, science, (1951, 1), usa(400)),
        rule.forecast(tree(), t, science, (1946, 1), usa(400)),
    );
    assert!(early.spent * 4 >= late.spent * 5, "{early:?} {late:?}");
    // Two points of research a year: no money buys the people.
    let poor = means(2, 21_000_000_000, 2000, true);
    let f = rule.forecast(tree(), t, science, (1955, 1), poor);
    assert_eq!(f.limit, Some(Limit::People));
    assert!(f.prototype.is_none_or(|(y, _)| y >= 1975), "{f:?}");
    // Penicillin, United States, 1941, already a prototype (output and research of the time assumed).
    let us_1941 = means(1200, 1_900_000_000_000, 30, false);
    let penicillin = tech("penicillin");
    let start = (Stage::Prototype, Fixed::ZERO);
    let f = rule.forecast(tree(), penicillin, start, (1941, 1), us_1941);
    let (made, _) = f.industry.unwrap();
    assert!((1943..=1946).contains(&made), "{f:?}");
    assert!(f.spent * 10_000 <= us_1941.gdp * 3, "{f:?}");
    assert!(f.helps() && f.without.is_none(), "{f:?}");
}

/// A small order advances what it pays for and holds what it may, month after month, and what does
/// not make a thousandth of the stage waits for the next.
#[test]
fn an_order_never_uses_more_than_it_was_given() {
    let (rule, t) = (setup(), tech("penicillin"));
    let step = rule.step(tree(), t, Stage::Science, 1950).unwrap();
    let order = |priority, month| TechOrder {
        share: 10,
        priority,
        month,
        ..Default::default()
    };
    let many = Fixed::from_int(500);
    let money = Fixed::from_int(100_000);
    let mut o = order(false, Fixed::ZERO);
    let (mut made, mut given) = (Fixed::ZERO, Fixed::ZERO);
    for _ in 0..100 {
        o.month += money;
        given += money;
        let before = o.month;
        let (advance, held) = o.advance(&rule, step, many);
        assert!(o.month >= Fixed::ZERO && o.month <= before);
        assert!(held * 4 <= many);
        made += advance;
        assert!(made * step.dollars <= given, "{made} for {given}");
    }
    // And no less, but for the last thousandth.
    assert!((made + Fixed::from_ratio(2, 1000)) * step.dollars >= given);

    let rich = Fixed::from_int(1_000_000_000);
    for raw in 0..400 {
        let points = Fixed::from_raw(raw);
        for (priority, part) in [(false, 4), (true, 2)] {
            let (_, held) = order(priority, rich).advance(&rule, step, points);
            assert!(held * part <= points, "{held} of {points}");
        }
    }
}

/// The state already buys penicillin at half again the pace of history: the order, held by the time
/// of the work, brings nothing, and the forecast says both.
#[test]
fn a_forecast_says_when_the_order_brings_nothing() {
    let (rule, t) = (setup(), tech("penicillin"));
    let start = (Stage::Prototype, Fixed::ZERO);
    let mut usa = means(1200, 1_900_000_000_000, 30, false);
    usa.alone = Fixed::from_ratio(3, 2) / (tree().techs[t].interval() * 12);
    let f = rule.forecast(tree(), t, start, (1941, 6), usa);
    assert!(
        !f.helps() && f.next == f.without && f.next.is_some(),
        "{f:?}"
    );
    assert_eq!(f.limit, Some(Limit::Time));
    // A buyer slower than the work: the order brings it sooner.
    usa.alone = usa.alone / 3;
    let f = rule.forecast(tree(), t, start, (1941, 6), usa);
    assert!(f.helps() && f.without.is_some(), "{f:?}");
}

/// What a month makes without the order is what the simulation makes of it, before the order and
/// while it runs.
#[test]
fn the_month_without_the_order_is_the_simulation_s() {
    let day = Date::new(1955, 1, 22);
    let eve = Date::new(1955, 1, 21);
    let research = on().rules().research().unwrap();
    for (key, stage) in [
        ("nuclear_power", Stage::Science),
        ("penicillin", Stage::Prototype),
    ] {
        let (w, c, t) = world("USA", key, stage, Stage::Industrial);
        let mut plain = session(on(), &w);
        let mut asked = session(on(), &w);
        asked.submit(order("USA", t, Some(400), true));
        plain.sim.run_until(eve);
        asked.sim.run_until(eve);
        let before = plain.world().research.progress[c][t];
        let alone = research.alone(day, plain.world(), c, t);
        // With the order the economy already moved a little: close, not the same.
        let beside = research.alone(day, asked.world(), c, t);
        plain.sim.run_until(Date::new(1955, 1, 23));
        assert_eq!(plain.world().research.progress[c][t] - before, alone);
        assert!(alone.is_positive());
        assert!((beside - alone).abs() * 20 <= alone.max(Fixed::from_ratio(20, 1000)));
    }
}

/// The account has what the treasury paid the very week it paid it: an order that ends before the
/// next Monday loses none of it.
#[test]
fn a_purchase_is_in_the_account_the_day_it_is_paid() {
    let (w, c, t) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let mut s = session(on(), &w);
    s.submit(order("USA", t, Some(400), true));
    // Tuesday after the first purchase: the research of January 22 gave the country its points.
    let mut before = Fixed::ZERO;
    for tuesday in [Date::new(1955, 1, 25), Date::new(1955, 2, 1)] {
        s.sim.run_until(tuesday);
        let m = &s.world().econ.markets[c];
        let o = s.world().tech_orders.of(c, Form::Order).unwrap();
        let paid: Fixed = (o.buying.iter())
            .map(|&(g, q)| q * m.buy_ratio[usize::from(g)] * m.price[usize::from(g)])
            .sum();
        assert!(paid.is_positive(), "{o:?}");
        assert_eq!(o.spent - before, paid, "{o:?}");
        assert_eq!(o.month, o.spent);
        before = o.spent;
    }
}

/// Who leaves a country leaves no order spending there; choosing the same country changes nothing.
#[test]
fn leaving_a_country_ends_its_orders() {
    let (w, c, t) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let mut s = session(on(), &w);
    s.submit(GameCommand::ChoosePlayer { tag: "USA".into() });
    s.submit(order("USA", t, Some(400), true));
    s.sim.run_until(Date::new(1955, 2, 9));
    s.submit(GameCommand::SwitchCountry { tag: "USA".into() });
    s.sim.run_until(Date::new(1955, 2, 10));
    assert!(s.world().tech_orders.of(c, Form::Order).is_some());
    assert!(s.world().econ.markets[c].ordered.is_positive());
    let done = s.world().research.progress[c][t];
    s.submit(GameCommand::SwitchCountry { tag: "FRA".into() });
    s.sim.run_until(Date::new(1955, 2, 11));
    assert!(s.world().tech_orders.is_empty());
    let market = &s.world().econ.markets[c];
    assert_eq!(
        (market.ordered, market.ordered_line),
        (Fixed::ZERO, Fixed::ZERO)
    );
    assert_eq!(s.world().research.progress[c][t], done);
}

/// A country annexed keeps its row in the tables, not its orders, and gives no other.
#[test]
fn an_annexed_country_orders_nothing() {
    let (w, c, t) = world("BOL", "nuclear_power", Stage::Science, Stage::Industrial);
    let mut s = session(on(), &w);
    s.submit(order("BOL", t, Some(400), true));
    s.sim.run_until(Date::new(1955, 2, 9));
    assert!(s.world().tech_orders.of(c, Form::Order).is_some());
    s.submit(GameCommand::Borders {
        op: Operation::Annex {
            from: "BOL".into(),
            into: "BRA".into(),
            colony: false,
            terms: Terms::default(),
        },
    });
    s.sim.run_until(Date::new(1955, 2, 12));
    assert!(!bf_sim::extinct::exists(s.world(), c as u16));
    assert!(s.world().tech_orders.is_empty());
    assert_eq!(s.world().econ.markets[c].ordered, Fixed::ZERO);
    s.submit(order("BOL", t, Some(400), true));
    s.sim.run_until(Date::new(1955, 2, 13));
    assert!(s.world().tech_orders.is_empty());
}

/// Reopened with a tree that lost a technology, an order goes with its own and the one for what is
/// gone ends.
#[test]
fn an_order_follows_its_technology_to_another_tree() {
    let with = load("schooling,practice_path,tech_orders,helicopter");
    let old = with.tree.as_deref().unwrap();
    let gone = old.tech("helicopter").unwrap();
    let last = old.techs.len() - 1;
    let mut w = with.new_world();
    for (country, tech) in [(0, last), (1, gone), (2, 0)] {
        w.tech_orders.give(TechOrder {
            country,
            tech: tech as u16,
            share: 100,
            week: Fixed::ONE,
            ..Default::default()
        });
    }
    w.tech_orders.line_share = vec![Fixed::from_int(1000); w.econ.markets.len()];
    w.tech_orders.sync(&mut w.econ.markets);
    let bytes = session(&with, &w).save("test", "tree").unwrap();
    let s = Session::load(&bytes, 2, Some(on().rules())).unwrap();
    let rows: Vec<(u16, &str)> = (s.world().tech_orders.rows.iter())
        .map(|o| (o.country, tree().techs[usize::from(o.tech)].key.as_str()))
        .collect();
    let key = |t: usize| old.techs[t].key.as_str();
    assert_eq!(rows, [(0, key(last)), (2, key(0))]);
    let line = |c: usize| s.world().econ.markets[c].ordered_line;
    assert_eq!((line(0), line(1)), (Fixed::ONE, Fixed::ZERO));
}

/// A save with an order, opened with the rule off: ending another technology's does not bring back
/// what the order takes off the state's purchases.
#[test]
fn off_no_command_reaches_a_kept_order() {
    let (w, c, t) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let mut s = session(on(), &w);
    s.submit(order("USA", t, Some(400), true));
    s.sim.run_until(Date::new(1955, 2, 9));
    assert!(s.world().econ.markets[c].ordered_line.is_positive());
    let bytes = s.save("test", "off").unwrap();
    let mut s = Session::load(&bytes, 2, Some(off().rules())).unwrap();
    let kept = s.world().tech_orders.clone();
    assert!(!kept.is_empty());
    for tech in [tech("penicillin"), t] {
        s.submit(order("USA", tech, None, false));
        s.submit(order("USA", tech, Some(400), false));
    }
    s.sim.run_until(Date::new(1955, 2, 10));
    assert_eq!(s.world().tech_orders, kept);
    let market = &s.world().econ.markets[c];
    assert_eq!(
        (market.ordered, market.ordered_line),
        (Fixed::ZERO, Fixed::ZERO)
    );
}

/// What the order holds comes off the others: its technology never moves slower than without it.
#[test]
fn an_order_never_slows_its_own_technology() {
    let (mut w, c, t) = world("USA", "penicillin", Stage::Science, Stage::Industrial);
    // The laboratories' only prototype.
    for (o, s) in w.research.stage[c].iter_mut().enumerate() {
        if o != t && *s == Stage::Science {
            *s = Stage::Industrial;
        }
    }
    let mut s = session(on(), &w);
    s.submit(order("USA", t, Some(2000), true));
    // The morning of the research's day: the 21st is a Monday, and its market moves the points.
    s.sim.run_until(Date::new(1955, 2, 22));
    let row = s.world().tech_orders.of(c, Form::Order).unwrap();
    assert!(row.month.is_positive(), "{row:?}");
    let research = on().rules().research().unwrap();
    let alone = research.alone(Date::new(1955, 2, 22), s.world(), c, t);
    let step = (setup().step(tree(), t, Stage::Science, 1955)).unwrap();
    let mut o = row.clone();
    let (made, held) = o.advance(&setup(), step, s.world().research.points[c]);
    assert!(made < alone && held.is_positive(), "{made} {alone} {held}");
    let before = s.world().research.progress[c][t];
    assert!(before + alone < Fixed::ONE);
    s.sim.run_until(Date::new(1955, 2, 23));
    assert_eq!(s.world().research.progress[c][t] - before, alone);
}

/// The order is a line of the budget's rule: the state buys less of the rest, week by week, a save
/// in the middle keeps it, and stopping gives the room back.
#[test]
fn an_order_comes_out_of_the_state_s_other_purchases() {
    use bf_sim::econ::public::goods_budget;
    let (w, c, t) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let mut s = session(on(), &w);
    s.submit(order("USA", t, Some(400), true));
    // The first research month gives the country its points; the order buys nothing before it.
    s.sim.run_until(Date::new(1955, 2, 9));
    let market = &s.world().econ.markets[c];
    let cost = s.world().tech_orders.of(c, Form::Order).unwrap().week;
    assert!(cost.is_positive());
    assert_eq!(market.ordered, cost);
    // Off comes the part delivered over the part of the room the state spends.
    let share = s.world().tech_orders.line_share[c];
    assert!(
        share.is_positive() && share <= Fixed::from_int(2000),
        "{share:?}"
    );
    let line = cost * share / 1000;
    assert_eq!(market.ordered_line, line);
    let mut free = market.clone();
    free.ordered_line = Fixed::ZERO;
    assert_eq!(goods_budget(&free) - goods_budget(market), line);

    let again = decode_world(&encode_world(s.world(), None).unwrap()).unwrap();
    assert_eq!(again.econ.markets[c].ordered, cost);
    assert_eq!(again.econ.markets[c].ordered_line, line);

    s.submit(order("USA", t, None, false));
    s.sim.run_until(Date::new(1955, 2, 11));
    assert_eq!(s.world().econ.markets[c].ordered, Fixed::ZERO);
    assert_eq!(s.world().econ.markets[c].ordered_line, Fixed::ZERO);
    assert!(s.world().tech_orders.is_empty());
}

/// Reopened between a purchase and the research, a campaign goes on as the one never closed: the
/// week is neither bought nor credited twice.
#[test]
fn a_campaign_reopened_goes_on_with_its_order() {
    let (w, c, t) = world("USA", "nuclear_power", Stage::Science, Stage::Industrial);
    let mut went_on = session(on(), &w);
    went_on.submit(order("USA", t, Some(400), true));
    // Wednesday, after Monday's purchase and before the research of the 22nd.
    went_on.sim.run_until(Date::new(1955, 2, 16));
    assert!(
        (went_on.world().tech_orders.of(c, Form::Order)).is_some_and(|o| o.month.is_positive())
    );
    let bytes = went_on.save("test", "order").unwrap();
    let mut again = Session::load(&bytes, 2, Some(on().rules())).unwrap();
    assert_eq!(went_on.state_hash(), again.state_hash());
    // A Monday, the research, and the Monday after.
    for day in [(2, 22), (2, 23), (3, 1)] {
        let day = Date::new(1955, day.0, day.1);
        let read = |s: &mut Session| {
            s.sim.run_until(day);
            let w = s.world();
            (
                w.tech_orders.clone(),
                w.econ.markets[c].treasury,
                w.research.progress[c][t],
                s.state_hash(),
            )
        };
        assert_eq!(read(&mut went_on), read(&mut again), "{day:?}");
    }
}

/// A small order spends in the forecast what the simulation buys, from the first month, and what is
/// in hand is not counted again.
#[test]
fn the_forecast_buys_as_the_simulation_does() {
    let (rule, t) = (setup(), tech("penicillin"));
    let start = (Stage::Science, Fixed::ZERO);
    // 0.01 % of 2.4 billion: 20 thousand a month, a fifth of a thousandth of the stage.
    let small = means(6000, 2_400_000_000, 10, false);
    let f = rule.forecast(tree(), t, start, (1950, 1), small);
    let years = f.industry.map_or(75, |(y, _)| y - 1950);
    let yearly = Fixed::from_int(240_000);
    assert_eq!(f.limit, Some(Limit::Money));
    assert!(f.spent >= yearly * i64::from(years) - yearly, "{f:?}");
    assert!(f.spent <= yearly * i64::from(years + 1), "{f:?}");
    // With money to spare, what is in hand is bought once.
    let rich = means(2135, 3_370_000_000_000, 400, false);
    let new = rule.forecast(tree(), t, start, (1951, 1), rich);
    let step = rule.step(tree(), t, Stage::Science, 1951).unwrap();
    let saved = step.dollars / 1000;
    let under_way = rule.forecast(tree(), t, start, (1951, 1), Means { saved, ..rich });
    assert_eq!(under_way.next, new.next);
    assert!(
        new.spent - under_way.spent >= saved / 2,
        "{new:?} {under_way:?}"
    );
    // Nor does it hide that the money falls short.
    let poor = Means { saved, ..small };
    let f = rule.forecast(tree(), t, start, (1950, 1), poor);
    assert_eq!(f.limit, Some(Limit::Money));
}

/// The nuclear programme changes its basket on Monday, before the reading of the week that ended:
/// neither its growth nor its end moves what the order takes off the other purchases.
#[test]
fn a_nuclear_programme_that_changes_does_not_enter_the_order_s_line() {
    let d = at_arms();
    let (mut w, c, t) = ready(d, "USA", "penicillin", Stage::Science, Stage::Industrial);
    w.research.stage[c][tech("nuclear_fission")] = Stage::Science;
    let nuclear = |share| GameCommand::NuclearProgramme {
        tag: "USA".into(),
        share,
    };
    let run = |to: Option<Option<u16>>| {
        let mut s = session(d, &w);
        s.submit(nuclear(Some(1)));
        s.submit(order("USA", t, Some(200), true));
        // Tuesday: the week is settled, and the next Monday reads it.
        s.sim.run_until(Date::new(1955, 2, 15));
        if let Some(share) = to {
            s.submit(nuclear(share));
        }
        s.sim.run_until(Date::new(1955, 2, 21));
        let before = s.world().tech_orders.line_share[c];
        let bought = |s: &Session| {
            let p = s.world().war.nuclear.of(c as u16);
            p.map_or(0, |p| p.buying.len())
        };
        let had = bought(&s);
        s.sim.run_until(Date::new(1955, 2, 22));
        let now = s.world().tech_orders.clone();
        assert!(now.settled[c].room.is_positive() && now.settled[c].got.is_positive());
        (before, now.line_share[c], had)
    };
    let (_, same, had) = run(None);
    assert!(had > 0, "the programme buys");
    for to in [Some(10), None] {
        let (before, now, _) = run(Some(to));
        assert!(before.is_positive());
        let gap = (now - same).abs();
        assert!(gap * 200 <= same, "{to:?}: {now} for {same}");
    }
}
