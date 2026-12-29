//! What the government orders against the open crisis (`bf_sim::slump::Orders`, switch
//! `crisis_works`): works beyond the usual money for them, and January's tax rise held. Both are
//! given and taken back at will and end with the crisis, so there is nothing to confirm.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::tokens::space;
use egui::Ui;

use super::journal::Response;
use crate::journal::{OrdersView, Screen, WORKS_STEPS};
use crate::keys::{self, Tip};
use crate::text::{money, pct_read};

/// The cover this close above the one lenders leave at is a warning. With nothing held
/// back, the largest order took about a twentieth of Great Britain's cover in a year and a half.
const NEAR: f64 = 1.1;

/// The orders given in this window that the reading does not tell yet, with the reading they were
/// given over.
#[derive(Clone, Copy, Debug, Default)]
pub struct OrdersUi {
    asked: Option<((u16, bool), (u16, bool))>,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn of_gdp(i18n: &I18n, mille: u16) -> String {
    pct_read(i18n, f64::from(mille) / 10.0)
}

/// Draws the window; gives in `out` the orders changed.
pub fn show(ui: &mut Ui, i18n: &I18n, v: &OrdersView, state: &mut OrdersUi, out: &mut Response) {
    ui.spacing_mut().item_spacing.y = space::XS;
    let read = (v.works, v.hold_taxes);
    // The reading moved: it tells the order, or that the crisis's rule took it back.
    if state.asked.is_some_and(|(_, over)| over != read) {
        state.asked = None;
    }
    let (mut works, mut hold) = state.asked.map_or(read, |(asked, _)| asked);
    bf_ui_kit::small(ui, &i18n.tr("slump-orders-end"));
    bf_ui_kit::gap(ui, space::SM);

    bf_ui_kit::noted(ui, &i18n.tr("slump-orders-works-tip"), |ui| {
        bf_ui_kit::heading(ui, &i18n.tr("slump-orders-works"))
    });
    let options: Vec<(u16, String)> = (WORKS_STEPS.iter())
        .map(|&n| match n {
            0 => (n, i18n.tr("slump-orders-none")),
            _ => (n, of_gdp(i18n, n)),
        })
        .collect();
    let tips: Vec<Tip<'_>> = (WORKS_STEPS.iter().enumerate())
        .map(|(k, n)| {
            let key = ["1", "2", "3", "4"][k];
            Tip::Item('O', format!("journal.slump.works.{n}"), key)
        })
        .collect();
    let mut changed = keys::segmented(ui, &mut works, &options, &tips);
    let room = (WORKS_STEPS.iter().position(|n| *n == works)).map_or(0.0, |k| v.room[k]);
    if works > 0 {
        // The lenders' brakes cut what was asked for.
        let asked = v.gdp * f64::from(works) / 1000.0;
        if room <= 0.0 {
            bf_ui_kit::warn(ui, &i18n.tr("slump-orders-refused"));
        } else {
            let args = [
                ("room", arg(money(i18n, room))),
                ("asked", arg(money(i18n, asked))),
            ];
            bf_ui_kit::small(ui, &i18n.tr_args("slump-orders-room", &args));
        }
    }
    let share = |x: f64| pct_read(i18n, (x * 1000.0).round() / 10.0);
    let short = v.cover.filter(|c| c.short);
    if let Some(c) = short {
        // The way out is the player's: the standard is left in the decision this leads to.
        let args = [("cover", arg(share(c.now))), ("legal", arg(share(c.legal)))];
        bf_ui_kit::warn(ui, &i18n.tr_args("slump-orders-gold", &args));
        let decide = bf_ui_kit::link(ui, &i18n.tr("slump-open-gold"));
        if decide.clicked() || keys::single(ui, "journal.slump.decide-gold", 'U', decide.rect) {
            out.decide = Some(super::journal::GOLD);
        }
    }
    if v.works > 0 || v.paid > 0.0 || v.owed > 0.0 {
        bf_ui_kit::noted(ui, &i18n.tr("slump-orders-paid-tip"), |ui| {
            let paid = money(i18n, v.paid);
            bf_ui_kit::stat_row_label(ui, &i18n.tr("slump-orders-paid"), &paid)
        });
        bf_ui_kit::stat_row(ui, &i18n.tr("slump-orders-owed"), &money(i18n, v.owed));
    }
    // What the lenders refuse, and the gold that is short, are said above.
    let told = room <= 0.0 || short.is_some();
    if let Some(why) = v.held.as_ref().filter(|_| !told && works == v.works) {
        bf_ui_kit::small(ui, &super::journal::text(i18n, None, why));
    }
    bf_ui_kit::stat_row(
        ui,
        &i18n.tr("slump-orders-debt"),
        &pct_read(i18n, (v.debt * 100.0).round()),
    );
    bf_ui_kit::stat_row(ui, &i18n.tr("slump-orders-rate"), &pct_read(i18n, v.rate));
    if let Some(c) = v.cover {
        bf_ui_kit::noted(ui, &i18n.tr("slump-orders-cover-tip"), |ui| {
            bf_ui_kit::stat_row_label(ui, &i18n.tr("slump-orders-cover"), &share(c.now))
        });
        let line = i18n.tr_args("slump-orders-leaves", &[("leaves", arg(share(c.leaves)))]);
        if c.now <= c.leaves * NEAR {
            bf_ui_kit::warn(ui, &line);
        } else {
            bf_ui_kit::small(ui, &line);
        }
    }
    let to_works = bf_ui_kit::link(ui, &i18n.tr("journal-open-works"));
    if to_works.clicked() || keys::single(ui, "journal.slump.open-works", 'W', to_works.rect) {
        out.open = Some(Screen::Works);
    }

    bf_ui_kit::gap(ui, space::MD);
    bf_ui_kit::noted(ui, &i18n.tr("slump-orders-tax-tip"), |ui| {
        bf_ui_kit::heading(ui, &i18n.tr("slump-orders-tax"))
    });
    let options = [
        (false, i18n.tr("slump-orders-tax-rule")),
        (true, i18n.tr("slump-orders-tax-hold")),
    ];
    let tips = [
        Tip::Item('T', "journal.slump.tax.rule".into(), "1"),
        Tip::Item('T', "journal.slump.tax.hold".into(), "2"),
    ];
    changed |= keys::segmented(ui, &mut hold, &options, &tips);
    if changed {
        state.asked = Some(((works, hold), read));
        out.crisis_orders = Some((works, hold));
    }
}
