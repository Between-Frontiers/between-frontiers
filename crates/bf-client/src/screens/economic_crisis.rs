//! The page of the economic crisis in the Agendas (`crate::journal::SlumpView`). What stays while it
//! scrolls: since when, what is lit and how far it is from closing. Then the output, the signs, what
//! already acts, and the answers of the government, each with the way to the folder that gives it.

use bf_i18n::{Arg, I18n};
use bf_sim::politics::BANKING_GROUP;
use bf_sim::slump::{CALM_MONTHS, OUTPUT_FALL, PROFIT_FALL, PROFIT_MONTHS};
use bf_ui_kit::figures::line_bar;
use bf_ui_kit::months::Months;
use bf_ui_kit::tables::{Choice, Choices, Sign, beside, signs};
use bf_ui_kit::tokens::space;
use egui::Ui;

use super::journal::{GOLD, ORDERS, Response, open_key, text};
use super::seek::{self, Spot};
use crate::journal::{Answer, Screen, SlumpView, State};
use crate::keys;
use crate::tariff_view::TariffView;
use crate::text::{month_year, pct_read};

const OUTPUT: usize = 0;
const RUN: usize = 1;
const PROFIT: usize = 2;
/// The months compared at each end of the output's series (`bf_sim::slump`).
const QUARTER: usize = 3;
/// The scale of the chart of the output: always the same, so that two crises compare by eye.
const CHART: (f64, f64) = (-0.25, 0.05);
/// The bar of the months without a sign.
const CALM_W: f32 = 160.0;
const CALM_FOLDED_W: f32 = 80.0;
/// How far the page goes before its head folds: more than the line the head gives up.
const FOLD_AT: f32 = 32.0;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// A change as a whole percentage with its sign; no change has none.
fn signed(i18n: &I18n, x: f64) -> String {
    let whole = (x * 100.0).round();
    let sign = if whole < 0.0 {
        "−"
    } else if whole > 0.0 {
        "+"
    } else {
        ""
    };
    format!("{sign}{}", pct_read(i18n, whole.abs()))
}

fn count(i18n: &I18n, id: &str, name: &str, n: i64) -> String {
    i18n.tr_args(id, &[(name, Arg::Num(n as f64))])
}

/// The signs of `on`, with their numbers: "produção −9 % · corrida aos bancos". Empty for none.
fn words(i18n: &I18n, v: &SlumpView, on: [bool; 3]) -> String {
    let words = [
        i18n.tr_args("slump-lit-output", &[("fall", arg(signed(i18n, v.output)))]),
        i18n.tr("slump-lit-run"),
        i18n.tr_args("slump-lit-profit", &[("fall", arg(signed(i18n, v.profit)))]),
    ];
    let on = words.into_iter().zip(on).filter(|(_, on)| *on);
    on.map(|(w, _)| w).collect::<Vec<_>>().join(" · ")
}

/// What opened it: the output alone, or the run and the profit together. A run that came with the
/// output alone opened nothing.
fn causes(by: [bool; 3]) -> [bool; 3] {
    let pair = by[RUN] && by[PROFIT];
    [by[OUTPUT], pair, pair]
}

/// The line of the side panel: what opened it, in its first month; then the month, what is lit and
/// how far it is from closing, "4º mês · produção −10 % · 0 de 12".
pub fn notice_line(i18n: &I18n, v: &SlumpView) -> String {
    if v.month == 1 {
        return words(i18n, v, causes(v.opened_by));
    }
    let lit = words(i18n, v, v.lit);
    let id = if lit.is_empty() {
        "slump-pace"
    } else {
        "slump-pace-lit"
    };
    i18n.tr_args(
        id,
        &[
            ("month", arg(v.month.to_string())),
            ("lit", arg(lit)),
            ("calm", arg(v.calm.to_string())),
            ("all", arg(CALM_MONTHS.to_string())),
        ],
    )
}

/// Whether the head goes in two lines once the page under it is at `offset`: with the first line of
/// it gone, until it is back at the top. The room it gives is less than that, so it does not swing.
pub fn folds(folded: bool, offset: f32) -> bool {
    offset > if folded { 0.0 } else { FOLD_AT }
}

/// What stays while the page scrolls, in three lines, or two when `folded`. True when the pin is
/// taken off.
pub fn head(ui: &mut Ui, i18n: &I18n, v: &SlumpView, pinned: bool, folded: bool) -> bool {
    ui.spacing_mut().item_spacing.y = space::XS;
    let milli = |x: i32| crate::text::pct_read(i18n, f64::from(x) / 10.0);
    let rule = i18n.tr_args(
        "slump-rule",
        &[
            ("fall", arg(milli(OUTPUT_FALL))),
            ("profit", arg(milli(PROFIT_FALL))),
            ("n", arg(PROFIT_MONTHS.to_string())),
            ("all", arg(CALM_MONTHS.to_string())),
        ],
    );
    let since = month_year(i18n, (v.since.year, v.since.month));
    let opened = i18n.tr_args(
        "slump-opened",
        &[("date", arg(since)), ("month", arg(v.month.to_string()))],
    );
    let mut free = false;
    ui.horizontal(|ui| {
        bf_ui_kit::noted(ui, &rule, |ui| {
            bf_ui_kit::heading(ui, &i18n.tr("slump-title"))
        });
        bf_ui_kit::small(ui, &opened);
        // The side panel says it while it lasts: there is nothing to pin, only an old pin to take.
        free = pinned && bf_ui_kit::link(ui, &i18n.tr("journal-unpin")).clicked();
    });
    let lit = words(i18n, v, v.lit);
    let signs = |ui: &mut Ui| {
        if lit.is_empty() {
            bf_ui_kit::small(ui, &i18n.tr("slump-none-lit"));
        } else {
            bf_ui_kit::warn(ui, &lit);
        }
    };
    let args = [
        ("calm", arg(v.calm.to_string())),
        ("all", arg(CALM_MONTHS.to_string())),
    ];
    let calm = |ui: &mut Ui, id: &str, bar: f32| {
        bf_ui_kit::noted(ui, &i18n.tr("slump-calm-tip"), |ui| {
            bf_ui_kit::small(ui, &i18n.tr_args(id, &args))
        });
        if v.calm > 0 {
            line_bar(ui, f64::from(v.calm) / f64::from(CALM_MONTHS), bar);
        }
    };
    if folded {
        let row = |ui: &mut Ui| {
            signs(ui);
            ui.add_space(space::SM);
            calm(ui, "slump-calm-short", CALM_FOLDED_W);
        };
        // The line of the signs lit stands at the top of its row, and what follows it goes level.
        if lit.is_empty() {
            ui.horizontal(row);
        } else {
            ui.horizontal_top(row);
        }
    } else {
        signs(ui);
        ui.horizontal(|ui| calm(ui, "slump-calm", CALM_W));
    }
    free
}

/// The page under [`head`]. `month`: the one it was read in; `open`: the answer that is open.
pub fn body(
    ui: &mut Ui,
    i18n: &I18n,
    v: &SlumpView,
    month: (i32, u8),
    tariffs: Option<&TariffView>,
    open: &mut Option<usize>,
    out: &mut Response,
) {
    ui.spacing_mut().item_spacing.y = space::XS;
    output(ui, i18n, v, month);
    let now = sign_table(ui, i18n, v);
    watched(ui, i18n, v, now);
    at_work(ui, i18n, v);
    answers(ui, i18n, v, tariffs, open, out);
}

/// The month `back` months before `month`.
fn before(month: (i32, u8), back: usize) -> (i32, u8) {
    let n = month.0 * 12 + i32::from(month.1) - 1 - back as i32;
    (n.div_euclid(12), n.rem_euclid(12) as u8 + 1)
}

/// The output month by month against the mean of the same quarter a year before; nothing while the
/// simulation has not kept enough months, as after the borders moved.
fn output(ui: &mut Ui, i18n: &I18n, v: &SlumpView, month: (i32, u8)) {
    let n = v.months.len();
    if n != 12 + QUARTER {
        return;
    }
    let base = v.months[..QUARTER].iter().sum::<f64>() / QUARTER as f64;
    if base <= 0.0 {
        return;
    }
    let points: Vec<f64> = v.months.iter().map(|x| x / base - 1.0).collect();
    // The last point is the month before the reading.
    let named = |k: usize| month_year(i18n, before(month, n - k));
    let texts: Vec<String> = (points.iter().enumerate())
        .map(|(k, x)| format!("{}: {}", named(k), signed(i18n, *x)))
        .collect();
    let limit = -f64::from(OUTPUT_FALL) / 1000.0;
    let limit_name = i18n.tr_args("slump-chart-limit", &[("fall", arg(signed(i18n, limit)))]);
    let opened = month_year(i18n, (v.since.year, v.since.month));
    let opened = i18n.tr_args("slump-chart-opened", &[("date", arg(opened))]);
    let since = crate::journal::months_between((v.since.year, v.since.month), month) as usize;
    let mark = (n - 1).checked_sub(since).map(|k| (k, &*opened));
    // The month furthest past the scale says its number, for its line is cut.
    let past = |x: f64| (CHART.0 - x).max(x - CHART.1);
    let cut = (0..n).max_by(|a, b| past(points[*a]).total_cmp(&past(points[*b])));
    let cut = cut.filter(|k| past(points[*k]) > 0.0);
    let cut = cut.map(|k| (k, signed(i18n, points[k])));
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::noted(ui, &i18n.tr("slump-chart-tip"), |ui| {
        bf_ui_kit::heading(ui, &i18n.tr("slump-chart"))
    });
    let base = [("from", arg(named(0))), ("to", arg(named(QUARTER - 1)))];
    bf_ui_kit::small(ui, &i18n.tr_args("slump-chart-what", &base));
    Months {
        points: &points,
        texts: &texts,
        part: QUARTER,
        ends: [&named(0), &named(n - 1)],
        limit: (limit, &limit_name),
        zero: &signed(i18n, 0.0),
        parts: [&i18n.tr("slump-chart-base"), &i18n.tr("slump-chart-read")],
        now: &signed(i18n, v.output),
        range: CHART,
        floor: &signed(i18n, CHART.0),
        mark,
        cut: cut.as_ref().map(|(k, t)| (*k, &**t)),
    }
    .show(ui);
}

/// The three signs as the rule joins them: the output, or the run and the profit together. Gives
/// where the column of now ends.
fn sign_table(ui: &mut Ui, i18n: &I18n, v: &SlumpView) -> f32 {
    let tr = |id: &str| i18n.tr(id);
    let milli = |x: i32| signed(i18n, -f64::from(x) / 1000.0);
    let months = i64::from(PROFIT_MONTHS);
    let profit = signed(i18n, v.profit);
    // How far it is into the months the sign asks for.
    let profit = if v.weak > 0 && v.weak < PROFIT_MONTHS {
        let args = [("fall", arg(profit)), ("month", arg(v.weak.to_string()))];
        i18n.tr_args("slump-sign-profit-now", &args)
    } else {
        profit
    };
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &tr("slump-signs"));
    let now = signs(
        ui,
        [
            &tr("slump-col-sign"),
            &tr("slump-col-now"),
            &tr("slump-col-lights"),
        ],
        &tr("slump-lit"),
        &[
            Sign {
                label: &tr("slump-sign-output"),
                now: &signed(i18n, v.output),
                limit: &milli(OUTPUT_FALL),
                lit: v.lit[OUTPUT],
                tip: &tr("slump-sign-output-tip"),
                ..Sign::default()
            },
            Sign {
                joins: &tr("slump-or"),
                apart: true,
                label: &tr("slump-sign-run"),
                now: &tr(if v.lit[RUN] { "slump-yes" } else { "slump-no" }),
                limit: &tr("slump-if-any"),
                lit: v.lit[RUN],
                tip: &tr("slump-sign-run-tip"),
            },
            Sign {
                joins: &tr("slump-and"),
                label: &tr("slump-sign-profit"),
                now: &profit,
                limit: &i18n.tr_args(
                    "slump-sign-profit-limit",
                    &[
                        ("fall", arg(milli(PROFIT_FALL))),
                        ("n", Arg::Num(months as f64)),
                    ],
                ),
                lit: v.lit[PROFIT],
                tip: &tr("slump-sign-profit-tip"),
                ..Sign::default()
            },
        ],
    );
    let names = ["slump-by-output", "slump-by-run", "slump-by-profit"];
    let by = names.iter().zip(causes(v.opened_by)).filter(|(_, on)| *on);
    let by = crate::text::and_list(i18n, by.map(|(id, _)| tr(id)).collect());
    bf_ui_kit::small(ui, &i18n.tr_args("slump-opened-by", &[("signs", arg(by))]));
    let all = [("all", arg(CALM_MONTHS.to_string()))];
    bf_ui_kit::small(ui, &i18n.tr_args("slump-any-resets", &all));
    now
}

/// What goes with a crisis and lights nothing, its numbers under the column of now, which ends at
/// `now`.
fn watched(ui: &mut Ui, i18n: &I18n, v: &SlumpView, now: f32) {
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::noted(ui, &i18n.tr("slump-watch-tip"), |ui| {
        bf_ui_kit::heading(ui, &i18n.tr("slump-watch"))
    });
    let whole = |x: f64| (x * 100.0).round();
    // From the numbers as they are written, so that they add up.
    let moved = whole(v.jobless) - whole(v.jobless_then);
    let id = match moved {
        0.0 => "slump-jobless-same",
        x if x > 0.0 => "slump-jobless-up",
        _ => "slump-jobless-down",
    };
    let more = i18n.tr_args(id, &[("points", arg(i18n.decimal(moved.abs(), 0)))]);
    let jobless = pct_read(i18n, whole(v.jobless));
    beside(ui, now, &i18n.tr("slump-jobless"), &jobless, &more);
    if let Some(g) = &v.gold_short {
        let weeks = count(i18n, "slump-gold", "n", i64::from(g.weeks));
        let written = |x: f64| pct_read(i18n, whole(x));
        let legal = i18n.tr_args("slump-gold-legal", &[("legal", arg(written(g.legal)))]);
        beside(ui, now, &weeks, &written(g.cover), &legal);
    }
}

/// What the usual rules changed on their own; nothing where they changed nothing.
fn at_work(ui: &mut Ui, i18n: &I18n, v: &SlumpView) {
    let rows = [("slump-rule-tax", v.tax), ("slump-rule-bought", v.bought)];
    let moved = |x: f64| (x * 100.0).round() != 0.0;
    if !rows.iter().any(|(_, x)| moved(*x)) {
        return;
    }
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("slump-at-work"));
    for (id, x) in rows.into_iter().filter(|(_, x)| moved(*x)) {
        let row = bf_ui_kit::stat_row_label(ui, &i18n.tr(id), &signed(i18n, x));
        row.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(&format!("{id}-tip"))));
    }
}

/// How an answer stands, in two lines, and whether the choice is made.
fn state(i18n: &I18n, s: State) -> ([String; 2], bool) {
    let two = |a: &str, b: &str| [i18n.tr(a), i18n.tr(b)];
    match s {
        State::Open => ([i18n.tr("slump-state-open"), String::new()], false),
        State::InForce(since) => {
            let since = since.map_or_else(String::new, |d| {
                let date = arg(month_year(i18n, (d.year, d.month)));
                i18n.tr_args("slump-state-since", &[("date", date)])
            });
            ([i18n.tr("slump-state-in-force"), since], true)
        }
        State::Fixed { folder: true } => (two("slump-state-fixed", "slump-state-by-folder"), false),
        State::Fixed { folder: false } => (two("slump-state-fixed", "slump-state-by-you"), true),
        State::BankDecides => (two("slump-state-locked", "slump-state-bank"), false),
        State::Asked => (two("slump-state-asked", "slump-state-next-week"), true),
        State::OffGold => (two("slump-state-off", "slump-state-off-gold"), false),
    }
}

/// Where the control of an answer is: the folder opens at it.
fn lead(ui: &Ui, a: &Answer, out: &mut Response) {
    match a.folder {
        None if a.key == "gold" => out.decide = Some(GOLD),
        None => out.decide = Some(ORDERS),
        Some(screen) => {
            match screen {
                Screen::Laws => super::laws::ask_group(ui.ctx(), BANKING_GROUP),
                Screen::Money => seek::ask(ui.ctx(), Spot::Rate),
                Screen::Budget => seek::ask(ui.ctx(), Spot::Deficit),
                _ => {}
            }
            out.open = Some(screen);
        }
    }
}

/// The folder's name, short: the arrow of the column says it opens.
fn way(screen: Screen) -> &'static str {
    match screen {
        Screen::Laws => "slump-to-laws",
        Screen::Works => "slump-to-works",
        Screen::Money => "slump-to-money",
        Screen::Trade => "slump-to-trade",
        Screen::Budget => "slump-to-budget",
        other => open_key(other),
    }
}

fn answers(
    ui: &mut Ui,
    i18n: &I18n,
    v: &SlumpView,
    tariffs: Option<&TariffView>,
    open: &mut Option<usize>,
    out: &mut Response,
) {
    bf_ui_kit::gap(ui, space::SM);
    let n = v.answers.len() as i64;
    bf_ui_kit::heading(ui, &count(i18n, "slump-answers", "n", n));
    let against = [
        "slump-against-output",
        "slump-against-run",
        "slump-against-profit",
    ];
    let written: Vec<_> = (v.answers.iter())
        .map(|a| {
            let key = |part: &str| i18n.tr(&format!("slump-answer-{}{part}", a.key));
            let said = |l: &Option<_>| l.as_ref().map_or_else(String::new, |l| text(i18n, None, l));
            let mut today = [said(&a.today), said(&a.under)];
            if let Some(t) = tariffs.filter(|_| a.folder == Some(Screen::Trade)) {
                let mean = t.mean(&t.table).to_f64_lossy();
                today[0] = pct_read(i18n, (mean * 100.0).round());
                today[1] = i18n.tr("slump-today-tariff");
            }
            // What already counts, or cannot be given, waits for nothing.
            let pace = match a.state {
                State::InForce(_) | State::BankDecides | State::OffGold => String::new(),
                _ => key("-pace"),
            };
            let (state, made) = state(i18n, a.state);
            let link = i18n.tr(a.folder.map_or("slump-answer-gold-link", way));
            let label = [key(""), i18n.tr(against[a.against])];
            let off = matches!(a.state, State::BankDecides | State::OffGold);
            (state, (made, off), label, today, pace, link)
        })
        .collect();
    let rows: Vec<Choice<'_>> = (written.iter())
        .map(|(state, made, label, today, pace, link)| Choice {
            state: [&state[0], &state[1]],
            made: made.0,
            off: made.1,
            label: [&label[0], &label[1]],
            today: [&today[0], &today[1]],
            pace: [pace, ""],
            link,
        })
        .collect();
    let heads = [
        "slump-col-state",
        "slump-col-answer",
        "slump-col-today",
        "slump-col-pace",
    ]
    .map(|id| i18n.tr(id));
    let shown = Choices {
        path: "slump",
        heads: [&heads[0], &heads[1], &heads[2], &heads[3]],
        rows: &rows,
        open: *open,
    }
    .show(ui, |ui, n| {
        let key = |part: &str| i18n.tr(&format!("slump-answer-{}{part}", v.answers[n].key));
        bf_ui_kit::small(ui, &key("-does"));
        bf_ui_kit::small(ui, &key("-costs"));
        // What may go wrong with a low rate is not the same on gold and off it.
        let on = |a: &Answer| a.key == "gold" && matches!(a.state, State::Open | State::Asked);
        let gold = v.answers.iter().any(on);
        // The works ordered buy abroad too, and gold under the legal cover holds them back.
        if v.answers[n].key == "works" && gold && v.orders.is_some() {
            bf_ui_kit::small(ui, &key("-risk-gold"));
        }
        if v.answers[n].key == "rate" {
            bf_ui_kit::small(ui, &key(if gold { "-risk-gold" } else { "-risk-float" }));
        }
    });
    let mut pressed = shown.link;
    for (n, rect) in shown.links.iter().enumerate() {
        let id = format!("journal.slump.{}", v.answers[n].key);
        let Some(rect) = *rect else { continue };
        if keys::item(ui, 'S', id, &(n + 1).to_string(), rect) {
            pressed = Some(n);
        }
    }
    if let Some(n) = pressed {
        lead(ui, &v.answers[n], out);
    }
    if let Some(n) = shown.row {
        *open = (*open != Some(n)).then_some(n);
    }
}

#[cfg(test)]
mod tests {
    use super::{FOLD_AT, causes, folds};

    #[test]
    fn the_head_folds_once_and_opens_only_at_the_top() {
        assert!(!folds(false, 0.0) && !folds(false, FOLD_AT));
        assert!(folds(false, FOLD_AT + 1.0) && folds(true, 1.0));
        assert!(!folds(true, 0.0));
    }

    #[test]
    fn a_run_opens_nothing_without_the_profit() {
        assert_eq!(causes([true, true, false]), [true, false, false]);
        assert_eq!(causes([false, true, true]), [false, true, true]);
    }
}
