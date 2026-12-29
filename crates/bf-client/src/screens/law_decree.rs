//! The chosen law by decree (switch `rule_by_decree`, `bf_sim::decrees`): what it costs and when it
//! is voted, before it is decreed and while it stands.

use bf_i18n::{Arg, I18n};
use bf_sim::bills::Emergency;
use bf_sim::decrees::{Shut, Terms, first_after};
use bf_ui_kit::Button;
use bf_ui_kit::tokens::space;
use egui::Ui;
use laplace_schelling::calendar::Date;

use crate::keys;
use crate::laws_view::LawsView;

fn points(i18n: &I18n, per_mille: u16) -> String {
    i18n.decimal(
        f64::from(per_mille) / 10.0,
        usize::from(!per_mille.is_multiple_of(10)),
    )
}

fn month(i18n: &I18n, d: Date) -> String {
    crate::text::month_year(i18n, (d.year, d.month))
}

/// Nothing with the switch off or for a law no decree can put in force.
pub fn show(ui: &mut Ui, i18n: &I18n, view: &LawsView, law: usize, date: Date) {
    let lines = match (view.decreed(law), view.decree_terms(law)) {
        (Some(s), _) => {
            let since = crate::text::date_long(i18n, s.decree.since);
            let vote = if s.decree.confirmed {
                "decree-end"
            } else {
                "decree-confirmation"
            };
            let result = if s.stays {
                "decree-stays"
            } else {
                "decree-goes"
            };
            vec![
                line(i18n, "decree-since", since),
                line(i18n, vote, month(i18n, s.due)),
                line(i18n, "decree-today", i18n.tr(result)),
                line(i18n, "decree-cost", points(i18n, s.decree.price)),
            ]
        }
        (None, Some(Ok(t))) => {
            let months = view.decrees().map_or((0, 0), |d| d.months);
            offer(i18n, t, date, months)
        }
        (None, Some(Err(shut))) => {
            let text = match shut {
                Shut::NoGrounds => i18n.tr("decree-no-grounds"),
                Shut::Standing(other) => {
                    let name = i18n.tr(&format!("law-{}", view.law_key(usize::from(*other))));
                    i18n.tr_args("decree-standing", &[("law", Arg::String(name))])
                }
                Shut::Resting(until) => {
                    let until = [("date", Arg::String(month(i18n, *until)))];
                    i18n.tr_args("decree-resting", &until)
                }
            };
            caption(ui, i18n);
            bf_ui_kit::small(ui, &text);
            bf_ui_kit::gap(ui, space::XS);
            return;
        }
        (None, None) => return,
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = space::XXS;
        caption(ui, i18n);
        for [name, value, tip] in lines {
            bf_ui_kit::stat_line(ui, &name, &value, &tip);
        }
    });
    bf_ui_kit::gap(ui, space::XS);
}

fn caption(ui: &mut Ui, i18n: &I18n) {
    bf_ui_kit::noted(ui, &i18n.tr("decree-title-tip"), |ui| {
        bf_ui_kit::caption(ui, &i18n.tr("decree-title"))
    });
}

fn line(i18n: &I18n, key: &str, value: String) -> [String; 3] {
    [i18n.tr(key), value, i18n.tr(&format!("{key}-tip"))]
}

/// What the player is told before decreeing.
fn offer(i18n: &I18n, t: &Terms, date: Date, (confirm, ends): (u8, u8)) -> Vec<[String; 3]> {
    let by = match t.emergency {
        Some(Emergency::War) => "bill-war",
        Some(Emergency::BankRun) => "bill-bank-run",
        Some(Emergency::Slump) => "bill-slump",
        Some(Emergency::NewRegime) => "bill-new-regime",
        None => "law-emergency_powers",
    };
    let mut out = vec![
        line(i18n, "decree-by", i18n.tr(by)),
        line(i18n, "decree-cost", points(i18n, t.price)),
    ];
    match t.confirmation {
        Some(c) => {
            out.push(line(
                i18n,
                "decree-confirmation",
                month(i18n, first_after(date, confirm)),
            ));
            let result = if c.stands() {
                "decree-stays"
            } else {
                "decree-goes"
            };
            let sides = [
                ("against", Arg::String(points(i18n, c.against))),
                ("for", Arg::String(points(i18n, c.for_))),
            ];
            out.push([
                i18n.tr("decree-today"),
                i18n.tr(result),
                i18n.tr_args("decree-sides-tip", &sides),
            ]);
        }
        None => out.push(line(
            i18n,
            "decree-end",
            month(i18n, first_after(date, ends)),
        )),
    }
    out
}

/// The act, with its price; whether it was asked for.
pub fn button(ui: &mut Ui, i18n: &I18n, view: &LawsView, law: usize) -> bool {
    let Some(Ok(t)) = view.decree_terms(law) else {
        return false;
    };
    let price = [("value", Arg::String(points(i18n, t.price)))];
    let label = i18n.tr_args("decree-act", &price);
    let button = (Button::secondary(&label).width(f32::INFINITY)).show(ui);
    let done = button.clicked() || keys::single(ui, "laws.decree", 'D', button.rect);
    button.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("decree-act-tip")));
    done
}
