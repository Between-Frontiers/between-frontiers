//! The entry of the economic crisis (`bf_sim::slump`): what is lit against its limit, what the
//! usual rules already do about it, what the government may do, and what is left for it to close.
//! It repeats no control: each answer leads to the folder that owns it.

use super::*;
use bf_sim::econ::gold::Regime;
use bf_sim::slump::{CALM_MONTHS, GOLD_WEEKS, JOBLESS_RISE, PROFIT_FALL, PROFIT_MONTHS};

/// Something the government may do about the crisis. Its texts are `slump-answer-{key}`, with
/// `-does`, `-costs` and `-pace`.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub key: &'static str,
    /// The folder that owns the control.
    pub screen: Screen,
    /// How it already stands, when the country has done it.
    pub taken: Option<Label>,
    /// Keys of the interest groups that gain and that lose with it. Only a law has them: the
    /// simulation gives the groups no opinion of the other answers.
    pub backs: Vec<String>,
    pub opposes: Vec<String>,
}

impl Answer {
    fn new(key: &'static str, screen: Screen, taken: Option<Label>) -> Self {
        Self {
            key,
            screen,
            taken,
            backs: Vec::new(),
            opposes: Vec::new(),
        }
    }
}

pub(super) fn entry(
    world: &GameWorld,
    c: usize,
    rules: &Rules<'_>,
    works: &Works,
    out: &mut Vec<Entry>,
) {
    let (Some(s), Some(m)) = (world.slump.countries.get(c), world.econ.markets.get(c)) else {
        return;
    };
    let Some(open) = &s.open else { return };
    let [run, profit, jobless, short] = s.lit;
    let mut e = super::entry(
        Kind::Slump { since: open.since },
        if run { Tone::Danger } else { Tone::Warning },
        label("slump-title"),
        label("slump-cause").arg("date", Arg::Date(open.since)),
        Screen::Budget,
    );

    // What is lit now. The gold counts only while the country is on it.
    let months = |n: u8| Value::Count(i64::from(n));
    let fall = |v: i32| Value::Share(f64::from(v) / 1000.0);
    e.enter
        .push(Condition::new(label("slump-sign-run")).holds(run));
    e.enter.push(
        Condition::new(label("slump-sign-profit").value("months", months(PROFIT_MONTHS)))
            .measured(fall(s.fall))
            .limit(Cmp::AtLeast, fall(PROFIT_FALL))
            .holds(profit),
    );
    let rise = f(s.jobless - s.trend.unwrap_or(s.jobless));
    e.enter.push(
        Condition::new(label("slump-sign-jobless"))
            .measured(Value::Share(rise))
            .limit(Cmp::AtLeast, fall(JOBLESS_RISE))
            .holds(jobless),
    );
    let gold = rules.gold.and(world.gold.countries.get(c));
    let on_gold = gold.is_some_and(|g| g.regime == Regime::Gold);
    if let Some(g) = gold.filter(|_| on_gold) {
        e.enter.push(
            Condition::new(label("slump-sign-gold"))
                .measured(Value::Weeks(f64::from(g.weeks_short)))
                .limit(Cmp::AtLeast, Value::Weeks(f64::from(GOLD_WEEKS)))
                .holds(short),
        );
    }

    // What the usual rules do while nobody decides.
    if m.budget.tax_auto {
        e.forces.push(Force {
            label: label("journal-force-tax-rule"),
            value: Some(Value::Number(f(m.budget.adjust))),
            helps: m.budget.adjust <= Fixed::ONE,
        });
    }
    let kept = austerity(m);
    e.forces.push(Force {
        label: label("journal-force-kept"),
        value: Some(Value::Share(f(kept))),
        helps: kept >= Fixed::ONE,
    });

    e.answers = answers(world, c, m, rules, works, gold.is_some().then_some(on_gold));

    // What is left for it to close: all three.
    e.exit.push(
        Condition::new(label("slump-exit-calm"))
            .measured(months(open.calm))
            .limit(Cmp::AtLeast, months(CALM_MONTHS))
            .holds(open.calm >= CALM_MONTHS),
    );
    e.exit.push(
        Condition::new(label("slump-exit-profit"))
            .measured(Value::Money(f(s.profit)))
            .limit(Cmp::AtLeast, Value::Money(f(open.profit_back())))
            .holds(s.profit >= open.profit_back()),
    );
    e.exit.push(
        Condition::new(label("slump-exit-jobless"))
            .measured(Value::Share(f(s.jobless)))
            .limit(Cmp::AtMost, Value::Share(f(open.jobless_back())))
            .holds(s.jobless <= open.jobless_back()),
    );
    out.push(e);
}

/// The answers the game has today. `on_gold`: whether the country is on the gold standard, `None`
/// where the game runs without it.
fn answers(
    world: &GameWorld,
    c: usize,
    m: &Market,
    rules: &Rules<'_>,
    works: &Works,
    on_gold: Option<bool>,
) -> Vec<Answer> {
    let mut out = Vec::new();
    // A law nobody may be told of does nothing: the insurance acts through the confidence.
    if let Some(p) = rules.politics.filter(|_| !world.confidence.is_empty())
        && let Some(law) = p.law("deposit_insurance")
    {
        out.push(by_law(world, c, p, law, "deposits"));
    }
    if let Some(on) = on_gold {
        let left = (!on).then(|| label("slump-taken-gold"));
        out.push(Answer::new("gold", Screen::Money, left));
    }
    let rate = m.money.rate_command;
    out.push(Answer::new(
        "rate",
        Screen::Money,
        rate.map(|r| label("slump-taken-rate").value("rate", Value::Percent(f(r)))),
    ));
    let queued = works.public;
    out.push(Answer::new(
        "works",
        Screen::Works,
        (queued > 0).then(|| label("slump-taken-works").value("n", Value::Count(queued as i64))),
    ));
    out.push(Answer::new(
        "deficit",
        Screen::Budget,
        (m.levers.deficit_cap).map(|v| {
            label("slump-taken-deficit").value("cap", Value::Share(f64::from(v) / 1000.0))
        }),
    ));
    out.push(Answer::new("tariff", Screen::Trade, None));
    out
}

/// A law as an answer: in force since when, or who gains and who loses with it.
fn by_law(world: &GameWorld, c: usize, p: &Politics, law: usize, key: &'static str) -> Answer {
    let s = &world.politics;
    let group = usize::from(p.laws[law].group);
    if s.law_in_force(c, group) == Some(law as u16) {
        let since = (s.changes.iter().rev())
            .find(|r| usize::from(r.country) == c && usize::from(r.to) == law)
            .map(|r| r.date);
        let taken = match since {
            Some(d) => label("slump-taken-law-since").arg("date", Arg::Date(d)),
            None => label("slump-taken-law"),
        };
        return Answer::new(key, Screen::Laws, Some(taken));
    }
    let mut a = Answer::new(key, Screen::Laws, None);
    for (ig, stance) in bf_sim::polity::stances(p, s, c, law).iter().enumerate() {
        let side = match stance.total {
            0 => continue,
            t if t > 0 => &mut a.backs,
            _ => &mut a.opposes,
        };
        side.push(p.interest_groups[ig].key.clone());
    }
    a
}
