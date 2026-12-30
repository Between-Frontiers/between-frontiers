//! The literacy campaign's page in the Agendas (`GameCommand::LiteracyCampaign`): what it would
//! teach and cost, or how it goes, and the decision to start or stop it, in two steps.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::budget::{pct, with_gdp};
use crate::campaign_view::{CampaignView, Ended};
use crate::forecast::{Needs, order_from};
use crate::keys;
use crate::text::money;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn years(v: &CampaignView) -> (&'static str, Arg<'static>) {
    ("years", Arg::Num(f64::from(v.years)))
}

/// `sent` holds the order given until the simulation carries it out: with the game paused nothing
/// else on the page would answer the click.
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    v: &CampaignView,
    confirm: &mut Option<String>,
    sent: &mut Option<bool>,
    out: &mut super::journal::Response,
) {
    let running = v.running();
    if *sent == Some(running) {
        *sent = None;
    }
    figures(ui, i18n, v);
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("journal-decision"));
    if let Some(from) = order_from(ui.ctx(), i18n, Needs::People) {
        (*sent, *confirm) = (None, None);
        bf_ui_kit::body(ui, &from);
        return;
    }
    if let Some(on) = *sent {
        let key = if on {
            "campaign-sent-start"
        } else {
            "campaign-sent-stop"
        };
        bf_ui_kit::body(ui, &i18n.tr(key));
        return;
    }
    if confirm.as_deref() != Some(crate::journal::LITERACY) {
        let ask = if running {
            "campaign-stop"
        } else {
            "campaign-start"
        };
        let first = Button::secondary(&i18n.tr(ask))
            .size(ButtonSize::Small)
            .show(ui);
        if first.clicked() || keys::single(ui, "journal.decision", 'D', first.rect) {
            *confirm = Some(crate::journal::LITERACY.to_owned());
        }
        return;
    }
    let (sure, yes) = if running {
        ("campaign-confirm-stop", "campaign-yes-stop")
    } else {
        ("campaign-confirm-start", "campaign-yes-start")
    };
    let cost = arg(money(i18n, v.outlook.cost_per_year));
    bf_ui_kit::body(ui, &i18n.tr_args(sure, &[("cost", cost), years(v)]));
    ui.horizontal(|ui| {
        let yes = Button::primary(&i18n.tr(yes))
            .size(ButtonSize::Small)
            .show(ui);
        if yes.clicked() || keys::single(ui, "journal.decision.yes", 'Y', yes.rect) {
            out.literacy = Some(!running);
            *sent = Some(!running);
            *confirm = None;
        }
        let no = Button::ghost(&i18n.tr("journal-decision-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        if no.clicked() || keys::single(ui, "journal.decision.no", 'N', no.rect) {
            *confirm = None;
        }
    });
}

fn figures(ui: &mut Ui, i18n: &I18n, v: &CampaignView) {
    let o = &v.outlook;
    let people = |n: f64| i18n.compact(n);
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("campaign-now"));
    let share = pct(i18n, v.cannot_read() * 100.0, 1);
    bf_ui_kit::stat_row(
        ui,
        &i18n.tr("campaign-cannot-read"),
        &i18n.tr_args(
            "campaign-people-share",
            &[
                ("people", arg(people(o.illiterate as f64))),
                ("share", arg(share)),
            ],
        ),
    );
    let kept = if o.enrolled_per_year > 0 {
        o.readers_per_year as f64 / o.enrolled_per_year as f64
    } else {
        0.0
    };
    let tip = i18n.tr_args(
        "campaign-readers-tip",
        &[
            ("enrolled", arg(i18n.compact_of(o.enrolled_per_year as f64))),
            ("kept", arg(pct(i18n, kept * 100.0, 0))),
            years(v),
        ],
    );
    bf_ui_kit::gap(ui, space::SM);
    if v.running() {
        bf_ui_kit::caption(ui, &i18n.tr("campaign-so-far"));
        if v.taught() {
            let taught = people(o.taught_last_year as f64);
            bf_ui_kit::stat_row(ui, &i18n.tr("campaign-taught"), &taught);
        } else {
            bf_ui_kit::body(ui, &i18n.tr("campaign-taught-none"));
        }
        bf_ui_kit::noted(ui, &tip, |ui| {
            let next = people(o.readers_per_year as f64);
            bf_ui_kit::stat_row_label(ui, &i18n.tr("campaign-next"), &next)
        });
        // Before the first month closes nothing was paid: the year's price then.
        let yearly = if o.cost_last_month > 0.0 {
            o.cost_last_month * 12.0
        } else {
            o.cost_per_year
        };
        let cost = with_gdp(i18n, money(i18n, yearly), yearly, v.gdp);
        bf_ui_kit::stat_row(ui, &i18n.tr("campaign-cost-year"), &cost);
        return;
    }
    bf_ui_kit::caption(ui, &i18n.tr("campaign-would"));
    let first = people(o.readers_per_year as f64);
    bf_ui_kit::stat_row(ui, &i18n.tr("campaign-readers-year"), &first);
    bf_ui_kit::noted(ui, &tip, |ui| {
        let label = i18n.tr_args("campaign-readers-all", &[years(v)]);
        bf_ui_kit::stat_row_label(ui, &label, &people(v.readers()))
    });
    let yearly = o.cost_per_year;
    let cost = with_gdp(i18n, money(i18n, yearly), yearly, v.gdp);
    bf_ui_kit::stat_row(ui, &i18n.tr("campaign-cost-year"), &cost);
    let label = i18n.tr_args("campaign-cost-all", &[years(v)]);
    bf_ui_kit::stat_row(ui, &label, &money(i18n, v.cost()));
    bf_ui_kit::small(ui, &i18n.tr("campaign-when"));
}

/// The notice of a campaign that ran its years.
pub(super) fn ended_line(i18n: &I18n, e: &Ended) -> String {
    let share = |s: f64| arg(pct(i18n, s * 100.0, 1));
    let mut args = vec![
        ("taught", arg(i18n.compact_of(e.taught as f64))),
        ("now", share(e.now)),
    ];
    let Some(before) = e.before else {
        return i18n.tr_args("campaign-ended-short", &args);
    };
    args.push(("before", share(before)));
    args.push(("since", arg(e.since.to_string())));
    i18n.tr_args("campaign-ended-line", &args)
}
