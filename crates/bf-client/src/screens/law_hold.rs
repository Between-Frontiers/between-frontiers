//! How much of the country already lives under the chosen law (switch `laws_take_hold`,
//! `bf_sim::rollout`): the share today, when half of the country and all of it will, and what
//! slows it. A law not in force reads as if it came today.

use bf_i18n::{Arg, I18n};
use bf_sim::rollout::{Brake, Reach, Reading, WHOLE, first_in};
use bf_ui_kit::tokens::space;
use egui::Ui;
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

use crate::laws_view::LawsView;

/// The way of `law` into the country; nothing for one that holds at once or holds whole.
pub fn show(ui: &mut Ui, i18n: &I18n, view: &LawsView, law: usize, date: Date) {
    let Some(r) = view.holding(law).filter(|r| r.end != Reach::Done) else {
        return;
    };
    let line = |ui: &mut Ui, name: &str, value: &str, tip: &str| {
        bf_ui_kit::stat_line(ui, &i18n.tr(name), value, tip)
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = space::XXS;
        let title = if r.in_force { "hold-title" } else { "hold-if" };
        bf_ui_kit::noted(ui, &i18n.tr("hold-title-tip"), |ui| {
            bf_ui_kit::caption(ui, &i18n.tr(title))
        });
        if r.in_force {
            let share = |part: u32| f64::from(part) / f64::from(WHOLE);
            let pct = |part: u32| crate::text::pct_text(i18n, whole_pct(i18n, share(part)));
            let mut tip = Vec::new();
            if let Some(since) = r.since {
                let since = crate::text::date_long(i18n, since);
                tip.push(i18n.tr_args("hold-since", &[("date", Arg::String(since))]));
            }
            let now = part_of(r);
            bf_ui_kit::figures::meter(
                ui,
                &i18n.tr("hold-now"),
                &pct(now),
                Some(share(now)),
                &tip.join("\n"),
            );
            // Where the country still lives as before: under the former law, and under the one
            // before it when the law changed halfway.
            for (l, part) in r.parts.iter().filter(|p| usize::from(p.0) != law) {
                let other = [("law", Arg::String(name(i18n, view, *l)))];
                let label = i18n.tr_args("hold-other", &other);
                bf_ui_kit::stat_line(ui, &label, &pct(*part), &i18n.tr("hold-other-tip"));
            }
        }
        let when = i18n.tr("hold-when-tip");
        if r.half != Reach::Done {
            line(ui, "hold-half", &reach(i18n, r, r.half, date), &when);
        }
        line(ui, "hold-end", &reach(i18n, r, r.end, date), &when);
        let slow = || r.delays.iter().filter(|d| d.pace < Fixed::ONE);
        if slow().next().is_some() {
            bf_ui_kit::gap(ui, space::XXS);
            bf_ui_kit::muted(ui, &i18n.tr("hold-slowed"));
        }
        for d in slow() {
            let label = match d.brake {
                Brake::Servants => i18n.tr("hold-servants"),
                Brake::Pay => i18n.tr("hold-pay"),
                Brake::Opposition => match r.brakes.back {
                    Some((l, _)) => {
                        let back = [("law", Arg::String(name(i18n, view, l)))];
                        i18n.tr_args("hold-opposition", &back)
                    }
                    None => i18n.tr("hold-opposed"),
                },
            };
            let why = match d.brake {
                Brake::Servants => "hold-servants-tip",
                Brake::Pay => "hold-pay-tip",
                Brake::Opposition => "hold-opposition-tip",
            };
            let without = match d.end {
                Reach::In(n) => {
                    let end = [("date", Arg::String(month(i18n, date, n)))];
                    i18n.tr_args("hold-without", &end)
                }
                _ => i18n.tr("hold-without-never"),
            };
            let pace = crate::text::pct_text(i18n, whole_pct(i18n, d.pace.to_f64_lossy()));
            let pace = i18n.tr_args("hold-pace", &[("value", Arg::String(pace))]);
            bf_ui_kit::stat_line(ui, &label, &pace, &format!("{}\n{without}", i18n.tr(why)));
        }
    });
    bf_ui_kit::gap(ui, space::XS);
}

/// The part of the country under the law, in [`WHOLE`]ths: none until the first month turns.
fn part_of(r: &Reading) -> u32 {
    let mut parts = r.parts.iter();
    parts.find(|p| p.0 == r.law).map_or(0, |p| p.1)
}

/// A share as a whole percentage, never 100 before it is whole.
fn whole_pct(i18n: &I18n, share: f64) -> String {
    let pct = (share * 100.0).round();
    i18n.decimal(if share < 1.0 { pct.min(99.0) } else { pct }, 0)
}

fn name(i18n: &I18n, view: &LawsView, law: u16) -> String {
    i18n.tr(&format!("law-{}", view.law_key(usize::from(law))))
}

fn month(i18n: &I18n, date: Date, n: u32) -> String {
    let at = first_in(date, n);
    crate::text::month_year(i18n, (at.year, at.month))
}

fn reach(i18n: &I18n, r: &Reading, to: Reach, date: Date) -> String {
    match to {
        Reach::Done => i18n.tr("hold-done"),
        Reach::In(n) => month(i18n, date, n),
        Reach::Never if r.brakes.pace() == Fixed::ZERO => i18n.tr("hold-stopped"),
        Reach::Never => i18n.tr("hold-never"),
    }
}
