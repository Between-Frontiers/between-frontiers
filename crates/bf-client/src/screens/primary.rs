//! The week's primary result: its block in the country figures and its chart in the budget.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::figures::{NONE, Stat, summary};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Flow, ink};
use egui::Ui;
use laplace_schelling::calendar::Date;

use crate::budget_weeks::{BudgetWeeks, SHOWN, Week};
use crate::text::{date_short, money, money_short};

/// "+US$ 19 mi", "−US$ 38 mi": the sign on both sides, because it is what the number is about.
fn signed(value: f64, write: impl Fn(f64) -> String) -> String {
    let text = write(value.abs());
    if value < 0.0 {
        format!("−{text}")
    } else if value > 0.0 {
        format!("+{text}")
    } else {
        text
    }
}

pub fn signed_short(i18n: &I18n, value: f64) -> String {
    signed(value, |v| money_short(i18n, v))
}

fn on(i18n: &I18n, key: &str, day: Date) -> String {
    i18n.tr_args(key, &[("date", Arg::String(date_short(i18n, day)))])
}

/// What stands between the primary result and the balance, and the year so far, written.
pub fn breakdown(i18n: &I18n, weeks: &BudgetWeeks) -> Vec<(String, String)> {
    let (Some(w), Some(year)) = (weeks.last(), weeks.year()) else {
        return Vec::new();
    };
    let short = |v| signed_short(i18n, v);
    let mut out = vec![(i18n.tr("primary-interest"), short(-w.interest))];
    if w.governments != 0.0 {
        out.push((i18n.tr("primary-governments"), short(w.governments)));
    }
    out.push((i18n.tr("primary-after"), short(w.balance())));
    out.push((year_label(i18n, weeks), short(year.primary)));
    out
}

fn year_label(i18n: &I18n, weeks: &BudgetWeeks) -> String {
    if weeks.foreseen() {
        return i18n.tr("primary-year-ahead");
    }
    match weeks.year().and_then(|y| y.since) {
        Some(day) => on(i18n, "primary-since", day),
        None => i18n.tr("primary-year"),
    }
}

/// What the mark beside the number stands for.
pub fn short_after_interest(i18n: &I18n, w: &Week) -> Option<String> {
    w.short_after_interest().then(|| {
        i18n.tr_args(
            "primary-short",
            &[("amount", Arg::String(signed_short(i18n, w.balance())))],
        )
    })
}

/// The bars of the last half year, `height` tall; `pointed` gives each its text under the pointer.
/// Nothing before the first week closes.
pub fn chart(ui: &mut Ui, i18n: &I18n, weeks: &BudgetWeeks, height: f32, pointed: bool) {
    let ahead = weeks.ahead();
    let shown: Vec<Week> = weeks.shown().iter().chain(ahead).copied().collect();
    let (Some(first), Some(last)) = (shown.first(), shown.last()) else {
        return;
    };
    let values: Vec<f64> = shown.iter().map(|w| w.primary).collect();
    let texts: Vec<String> = if pointed {
        shown
            .iter()
            .map(|w| {
                let amount = signed(w.primary, |v| money(i18n, v));
                let mut text = format!("{} · {amount}", date_short(i18n, w.day));
                if ahead.iter().any(|a| a.day == w.day) {
                    text = i18n.tr_args("primary-ahead", &[("week", Arg::String(text))]);
                }
                match short_after_interest(i18n, w) {
                    Some(mark) => format!("{text}\n{mark}"),
                    None => text,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let from = if shown.len() >= SHOWN {
        i18n.tr_args("primary-weeks-ago", &[("n", Arg::Num(SHOWN as f64))])
    } else {
        on(i18n, "primary-from", first.day)
    };
    Flow {
        values: &values,
        ahead: ahead.len(),
        texts: &texts,
        slots: SHOWN,
        height,
        ends: [&from, &date_short(i18n, last.day)],
        name: &i18n.tr("primary-chart"),
    }
    .show(ui);
}

/// Why the chart is short, while it is.
pub fn short_record(i18n: &I18n, weeks: &BudgetWeeks) -> Option<String> {
    if weeks.foreseen() {
        return Some(i18n.tr("primary-session-ahead"));
    }
    (weeks.shown().len() < SHOWN).then(|| i18n.tr("primary-session"))
}

/// The budget's own copy, over the accounts: the week in numbers and the bars.
pub fn section(ui: &mut Ui, i18n: &I18n, weeks: &BudgetWeeks) {
    let week = weeks.last();
    ui.spacing_mut().item_spacing.y = space::XS;
    let heading = i18n.tr("tile-primary");
    let tip = i18n.tr("tile-primary-tip");
    bf_ui_kit::noted(ui, &tip, |ui| bf_ui_kit::heading(ui, &heading));
    let Some(w) = week else {
        bf_ui_kit::small(ui, &i18n.tr("primary-none"));
        return;
    };
    let closed = if weeks.foreseen() {
        "primary-foreseen"
    } else {
        "primary-closed"
    };
    // What the caption with the date may come to say this year: its height must not change with
    // the day, or the levers under it move from below the pointer.
    let captions: Vec<String> = (1..=12)
        .map(|month| Date::new(w.day.year, month, 28))
        .map(|day| on(i18n, closed, day))
        .collect();
    let labels = [
        on(i18n, closed, w.day),
        i18n.tr("primary-interest"),
        i18n.tr("primary-after"),
        year_label(i18n, weeks),
    ];
    let values = [
        signed_short(i18n, w.primary),
        signed_short(i18n, -w.interest),
        signed_short(i18n, w.balance()),
        weeks
            .year()
            .map_or(NONE.into(), |y| signed_short(i18n, y.primary)),
    ];
    let governments = if w.governments == 0.0 {
        String::new()
    } else {
        let amount = Arg::String(signed_short(i18n, w.governments));
        i18n.tr_args("primary-with-governments", &[("amount", amount)])
    };
    let stats: Vec<Stat<'_>> = labels
        .iter()
        .zip(&values)
        .enumerate()
        .map(|(k, (label, value))| {
            let stat = Stat::new(label, value);
            match k {
                0 => stat.steady(&captions),
                2 => stat.tip(&governments),
                _ => stat,
            }
        })
        .collect();
    summary(ui, &stats);
    chart(ui, i18n, weeks, 56.0, true);
    // One line, always kept: a week that has something to say must not push the levers under it
    // from below the pointer.
    let mark = short_after_interest(i18n, w);
    let (text, color) = match (mark, short_record(i18n, weeks)) {
        (Some(mark), _) => (mark, ink(ui).danger),
        (None, note) => (note.unwrap_or_default(), ink(ui).text_muted),
    };
    let font = bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::SMALL);
    let line = egui::RichText::new(text).font(font).color(color);
    ui.add(egui::Label::new(line).truncate());
    bf_ui_kit::gap(ui, space::SM);
}
