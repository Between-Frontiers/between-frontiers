//! The entry of the economic crisis (`bf_sim::slump`): what is lit against its limit, what the
//! usual rules already do about it, what the government may do, and what is left for it to close.
//! It repeats no control: each answer leads to the folder that owns it.

use super::*;
use bf_sim::econ::gold::Regime;
use bf_sim::slump::{CALM_MONTHS, OUTPUT_FALL, PROFIT_FALL, PROFIT_MONTHS};

/// Something the government may do about the crisis. Its texts are `slump-answer-{key}`, with
/// `-does`, `-costs` and `-pace`.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub key: &'static str,
    /// The folder that owns the control; `None` for the gold standard, a decision of the journal's
    /// own window.
    pub folder: Option<Screen>,
    /// The country has done it.
    pub taken: bool,
    /// How it stands today, done or not.
    pub stands: Option<Label>,
    /// Keys of the interest groups that gain and that lose with it. Only a law has them: the
    /// simulation gives the groups no opinion of the other answers.
    pub backs: Vec<String>,
    pub opposes: Vec<String>,
}

impl Answer {
    /// An answer that is done once there is something to say of it.
    fn new(key: &'static str, folder: Option<Screen>, stands: Option<Label>) -> Self {
        Self {
            key,
            folder,
            taken: stands.is_some(),
            stands,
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
    let [output, run, profit] = s.lit;
    let mut e = super::entry(
        Kind::Slump { since: open.since },
        if run { Tone::Danger } else { Tone::Warning },
        label("slump-title"),
        label("slump-cause").arg("date", Arg::Date(open.since)),
        Screen::Budget,
    );

    // What is lit now, then the jobless and the gold, which light nothing. The gold is said only
    // while the country is on it.
    let months = |n: u8| Value::Count(i64::from(n));
    let fall = |v: i32| Value::Share(f64::from(v) / 1000.0);
    e.enter.push(
        Condition::new(label("slump-sign-output"))
            .measured(fall(s.drop))
            .limit(Cmp::AtLeast, fall(OUTPUT_FALL))
            .holds(output),
    );
    e.enter
        .push(Condition::new(label("slump-sign-run")).holds(run));
    e.enter.push(
        Condition::new(label("slump-sign-profit").value("months", months(PROFIT_MONTHS)))
            .measured(fall(s.fall))
            .limit(Cmp::AtLeast, fall(PROFIT_FALL))
            .holds(profit),
    );
    e.enter.push(
        Condition::new(label("slump-jobless").value("then", Value::Share(f(open.jobless))))
            .measured(Value::Share(f(s.jobless))),
    );
    let gold = rules.gold.and(world.gold.countries.get(c));
    let on_gold = gold.is_some_and(|g| g.regime == Regime::Gold);
    if let Some(g) = gold.filter(|_| on_gold) {
        e.enter.push(
            Condition::new(label("slump-gold")).measured(Value::Weeks(f64::from(g.weeks_short))),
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

    e.exit.push(
        Condition::new(label("slump-exit-calm"))
            .measured(months(open.calm))
            .limit(Cmp::AtLeast, months(CALM_MONTHS))
            .holds(open.calm >= CALM_MONTHS),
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
        out.push(Answer::new("gold", None, left));
    }
    let rate = m.money.rate_command;
    out.push(Answer::new(
        "rate",
        Some(Screen::Money),
        rate.map(|r| label("slump-taken-rate").value("rate", Value::Percent(f(r)))),
    ));
    let queued = works.public;
    // The state always has some routine works: the count is said, but is no answer given.
    out.push(Answer {
        taken: false,
        ..Answer::new(
            "works",
            Some(Screen::Works),
            Some(label("slump-stands-works").value("n", Value::Count(queued as i64))),
        )
    });
    out.push(Answer::new(
        "deficit",
        Some(Screen::Budget),
        (m.levers.deficit_cap).map(|v| {
            label("slump-taken-deficit").value("cap", Value::Share(f64::from(v) / 1000.0))
        }),
    ));
    out.push(Answer::new("tariff", Some(Screen::Trade), None));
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
        return Answer::new(key, Some(Screen::Laws), Some(taken));
    }
    let mut a = Answer::new(key, Some(Screen::Laws), None);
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
