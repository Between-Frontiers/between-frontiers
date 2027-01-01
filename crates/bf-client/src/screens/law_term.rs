//! How long the chosen law takes and how it would be voted (switch `law_takes_time`,
//! `bf_sim::bills`): the vote and the majority first, then the factors the term is made of, in the
//! order they multiply.

use bf_i18n::{Arg, I18n};
use bf_sim::bills::{Emergency, Reading, WHOLE};
use bf_sim::game::GameCommand;
use bf_ui_kit::tokens::space;
use egui::Ui;
use laplace_schelling::calendar::Date;

use crate::laws_view::LawsView;

/// The term of `law`, nothing for one in force the next day, and what the player promised or took
/// back for its votes.
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    view: &LawsView,
    law: usize,
    date: Date,
) -> Option<GameCommand> {
    let (r, vote) = (view.term(law)?, view.vote(law, date)?);
    let mut asked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = space::XXS;
        bf_ui_kit::noted(ui, &i18n.tr("bill-title-tip"), |ui| {
            bf_ui_kit::caption(ui, &i18n.tr("bill-title"))
        });
        if let Some(bill) = view.underway(law) {
            let done = f64::from(bill.done) / f64::from(WHOLE);
            let since = crate::text::date_long(i18n, bill.since);
            bf_ui_kit::figures::meter(
                ui,
                &i18n.tr("bill-done"),
                &crate::text::pct_text(i18n, i18n.decimal(done * 100.0, 0)),
                Some(done),
                &i18n.tr_args("bill-done-tip", &[("date", Arg::String(since))]),
            );
        }
        let vote = crate::text::month_year(i18n, vote);
        bf_ui_kit::stat_line(ui, &i18n.tr("bill-vote"), &vote, &i18n.tr("bill-vote-tip"));
        if r.vote.is_some() && view.house().is_some() {
            asked = super::law_votes::show(ui, i18n, view, law, r);
        } else {
            support(ui, i18n, r);
        }
        bf_ui_kit::gap(ui, space::XXS);
        for [name, value, tip] in factors(i18n, view, r) {
            bf_ui_kit::stat_line(ui, &name, &value, &tip);
        }
    });
    bf_ui_kit::gap(ui, space::XS);
    asked
}

/// How the law would fare where the support of the groups is weighed, with no house.
fn support(ui: &mut Ui, i18n: &I18n, r: &Reading) {
    let result = if r.passes() {
        "bill-passes"
    } else {
        "bill-falls"
    };
    let sum = [("value", Arg::String(points(i18n, r.support + r.street)))];
    let parts = [
        ("groups", Arg::String(points(i18n, r.support))),
        ("street", Arg::String(points(i18n, r.street))),
    ];
    let tip = if r.votes {
        "bill-majority-tip"
    } else {
        "bill-majority-rulers-tip"
    };
    bf_ui_kit::stat_line(
        ui,
        &i18n.tr("bill-majority"),
        &i18n.tr_args(result, &sum),
        &i18n.tr_args(tip, &parts),
    );
}

/// Name, value and tip of each factor of the term, and the term.
fn factors(i18n: &I18n, view: &LawsView, r: &Reading) -> Vec<[String; 3]> {
    let months = |thousandths: i64| {
        let m = thousandths as f64 / 1000.0;
        let digits = usize::from(m < 10.0 && thousandths % 1000 != 0);
        let n = [
            ("n", Arg::Num(m)),
            ("months", Arg::String(i18n.decimal(m, digits))),
        ];
        i18n.tr_args("bill-months", &n)
    };
    let times = |f: i64| {
        let v = [("value", Arg::String(i18n.decimal(f as f64 / 1000.0, 2)))];
        i18n.tr_args("bill-times", &v)
    };
    let legitimacy = view.live().map_or(0, |l| l.legitimacy);
    let legitimacy = i18n.decimal(f64::from(legitimacy) / 10.0, 0);
    let share = [(
        "value",
        Arg::String(crate::text::pct_text(i18n, legitimacy)),
    )];
    let union = union_key(r.votes, r.union);
    let union_tip = if r.votes {
        "bill-union-tip"
    } else {
        "bill-rulers-tip"
    };
    let mut out = vec![
        [
            i18n.tr("bill-base"),
            months(i64::from(r.base) * 1000),
            i18n.tr("bill-base-tip"),
        ],
        [
            i18n.tr_args("bill-legitimacy", &share),
            times(r.legitimacy),
            i18n.tr("bill-legitimacy-tip"),
        ],
        [i18n.tr(union), times(r.union), i18n.tr(union_tip)],
    ];
    if let Some(e) = r.emergency {
        let name = match e {
            Emergency::War => "bill-war",
            Emergency::BankRun => "bill-bank-run",
            Emergency::Slump => "bill-slump",
            Emergency::NewRegime => "bill-new-regime",
        };
        let by = i18n.decimal(r.hurry as f64 / 1000.0, usize::from(r.hurry % 1000 != 0));
        out.push([
            i18n.tr(name),
            i18n.tr_args("bill-divided", &[("value", Arg::String(by))]),
            i18n.tr("bill-emergency-tip"),
        ]);
    }
    out.push([
        i18n.tr("bill-term"),
        months(r.term),
        i18n.tr("bill-term-tip"),
    ]);
    out
}

/// What the factor of those who govern is called: the name goes the way the factor does, faster
/// under 1000 and slower from there.
fn union_key(votes: bool, factor: i64) -> &'static str {
    match (votes, factor) {
        (true, ..=600) => "bill-union-whole",
        (true, ..=999) => "bill-union-mostly",
        (true, _) => "bill-union-split",
        (false, ..=999) => "bill-rulers-for",
        (false, 1000) => "bill-rulers-even",
        (false, _) => "bill-rulers-against",
    }
}

/// Per mille as signed points of a hundred.
fn points(i18n: &I18n, per_mille: i32) -> String {
    let n = i18n.decimal(f64::from(per_mille.abs()) / 10.0, 0);
    match per_mille.signum() {
        1 => format!("+{n}"),
        -1 => format!("−{n}"),
        _ => n,
    }
}

#[cfg(test)]
mod tests {
    use super::union_key;

    /// A factor that hurries the law is not told as a divided government.
    #[test]
    fn the_name_goes_the_way_the_factor_does() {
        assert_eq!(union_key(true, 500), "bill-union-whole");
        assert_eq!(union_key(true, 610), "bill-union-mostly");
        assert_eq!(union_key(true, 999), "bill-union-mostly");
        assert_eq!(union_key(true, 1500), "bill-union-split");
        assert_eq!(union_key(false, 999), "bill-rulers-for");
        assert_eq!(union_key(false, 1001), "bill-rulers-against");
    }
}
