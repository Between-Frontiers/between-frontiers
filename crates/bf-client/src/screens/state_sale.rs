//! The sale of the state's levels of a building, under its line in the state panel (switch
//! `state_sales`): what a level cost and is worth, how many go and how cheap, who buys, what the
//! treasury gives up and what the groups make of it, before the order; then how the order goes.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::state_sales::{DEFAULT_FLOOR, Hold};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::budget::pct;
use super::gov_ui::{
    STEP_VALUE_W, StepTips, TwoSteps, control_row, step_to, stepper_two, stepper_typed, typed_int,
    typed_pct,
};
use crate::keys;
use crate::sales_view::{Quote, Row, SalesView};
use crate::text::{country_name, money};

/// Buyers named one by one; the rest are counted.
const BUYERS: usize = 3;
/// A tenth of a percentage point, and how many of them the coarse step makes.
const FLOOR_STEP: i32 = 1;
const FLOOR_STEPS: i32 = 10;

/// What the player asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Levels left to sell and the floor, per mille of their cost; no level stops the sale.
    Sell {
        region: u32,
        kind: u16,
        levels: u16,
        floor: u16,
    },
    /// The law on ownership.
    Law(u16),
}

/// The order being drafted.
#[derive(Clone, Copy, Debug)]
struct Draft {
    levels: i64,
    floor: u16,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn milli(i18n: &I18n, v: i32) -> String {
    pct(i18n, f64::from(v) / 10.0, 1)
}

pub fn show(ui: &mut Ui, i18n: &I18n, v: &SalesView, row: &Row, key: &str) -> Option<Act> {
    let id = ui.make_persistent_id(("state-sale", row.region, row.kind));
    let mut draft: Option<Draft> = ui.data(|d| d.get_temp(id)).flatten();
    let mut out = None;
    let sell = |levels: i64, floor: u16| Act::Sell {
        region: row.region,
        kind: row.kind,
        levels: levels.clamp(0, i64::from(u16::MAX)) as u16,
        floor,
    };
    if let Some(mut d) = draft.take() {
        out = drafting(ui, i18n, v, row, key, &mut d);
        ui.horizontal_wrapped(|ui| {
            let ready = d.levels > 0 && row.reading.hold != Some(Hold::Planned);
            let yes = Button::primary(&i18n.tr("state-sale-yes"))
                .size(ButtonSize::Small)
                .enabled(ready)
                .show(ui);
            let typed = keys::single(ui, "state.sale.yes", 'Y', yes.rect);
            if ready && (yes.clicked() || typed) {
                out = Some(sell(d.levels, d.floor));
            }
            let no = Button::ghost(&i18n.tr("state-sale-no"))
                .size(ButtonSize::Small)
                .show(ui);
            let no = no.clicked() || keys::single(ui, "state.sale.no", 'N', no.rect);
            if !no && out.is_none() {
                draft = Some(d);
            }
        });
    } else {
        if let Some(s) = &row.order {
            let args = [
                ("sold", arg(i18n.int(s.sold))),
                ("asked", arg(i18n.int(s.asked))),
                ("money", arg(money(i18n, s.received.to_f64_lossy()))),
                ("floor", arg(milli(i18n, s.floor.into()))),
            ];
            bf_ui_kit::small(ui, &i18n.tr_args("state-sale-open", &args));
            let q = row.quote(v.country, s);
            match held(i18n, row, &q, s.floor) {
                Some(why) => {
                    bf_ui_kit::warn(ui, &why);
                }
                None => pace(ui, i18n, &q),
            }
        }
        ui.horizontal_wrapped(|ui| {
            let word = match row.order {
                Some(_) => "state-sale-change",
                None => "state-sale-start",
            };
            let b = Button::ghost(&i18n.tr(word))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::single(ui, &format!("state.sale.{key}"), 'V', b.rect) {
                let own = row.reading.own.max(1);
                draft = Some(match &row.order {
                    Some(s) => Draft {
                        levels: s.left().min(own),
                        floor: s.floor,
                    },
                    None => Draft {
                        levels: own,
                        floor: DEFAULT_FLOOR,
                    },
                });
            }
            if row.order.is_some() {
                let stop = Button::ghost(&i18n.tr("state-sale-stop"))
                    .size(ButtonSize::Small)
                    .show(ui);
                let id = format!("state.sale.stop.{key}");
                if stop.clicked() || keys::single(ui, &id, 'X', stop.rect) {
                    out = Some(sell(0, DEFAULT_FLOOR));
                }
            }
        });
    }
    ui.data_mut(|d| d.insert_temp(id, draft));
    out
}

/// The draft: its two numbers and what comes of them.
fn drafting(
    ui: &mut Ui,
    i18n: &I18n,
    v: &SalesView,
    row: &Row,
    key: &str,
    d: &mut Draft,
) -> Option<Act> {
    let mut out = None;
    let r = &row.reading;
    let own = r.own.max(1);
    d.levels = d.levels.clamp(1, own);
    if r.hold == Some(Hold::Planned) {
        bf_ui_kit::warn(ui, &i18n.tr("state-sale-planned"));
        if let Some(law) = v.law {
            let b = bf_ui_kit::link(ui, &i18n.tr("state-sale-law"));
            if b.clicked() || keys::single(ui, "state.sale.law", 'P', b.rect) {
                out = Some(Act::Law(law));
            }
        }
        return out;
    }
    let step = control_row(ui, &i18n.tr("state-sale-levels"), |ui| {
        stepper_typed(
            ui,
            &i18n.int(d.levels),
            STEP_VALUE_W,
            &i18n.tr("state-sale-levels-tip"),
            d.levels > 1,
            d.levels < own,
            StepTips {
                family: 'Q',
                id: &format!("state.sale.levels.{key}"),
                row: 0,
            },
            typed_int(i18n, d.levels, 1, own),
        )
    });
    if let Some(to) = step_to(step, d.levels as i32, 1, 1.0, 1, own as i32) {
        d.levels = to.into();
    }
    let steps = TwoSteps {
        fine: i18n.decimal(f64::from(FLOOR_STEP) / 10.0, 1),
        coarse: i18n.decimal(f64::from(FLOOR_STEP * FLOOR_STEPS) / 10.0, 0),
        by: FLOOR_STEPS,
    };
    // The row's label over it: with two steps on each side it takes the panel's width.
    bf_ui_kit::small(ui, &i18n.tr("state-sale-floor"));
    let step = stepper_two(
        ui,
        &milli(i18n, d.floor.into()),
        STEP_VALUE_W,
        &i18n.tr("state-sale-floor-tip"),
        d.floor > 0,
        d.floor < 1000,
        StepTips {
            family: 'Q',
            id: &format!("state.sale.floor.{key}"),
            row: 1,
        },
        typed_pct(i18n, f64::from(d.floor) / 10.0, 0.0, 100.0, 1),
        &steps,
    );
    if let Some(to) = step_to(step, d.floor.into(), FLOOR_STEP, 10.0, 0, 1000) {
        d.floor = to as u16;
    }
    let q = row.quote(v.country, &row.draft(d.levels, d.floor));
    if r.hold != Some(Hold::NoLevel) {
        let w = &r.worth;
        let args = [
            ("cost", arg(money(i18n, w.new.to_f64_lossy()))),
            ("worth", arg(money(i18n, w.price.to_f64_lossy()))),
            ("yearly", arg(money(i18n, w.yearly.to_f64_lossy()))),
            (
                "least",
                arg(pct(i18n, w.least_return.to_f64_lossy() * 100.0, 1)),
            ),
        ];
        bf_ui_kit::noted(ui, &i18n.tr_args("state-sale-worth-tip", &args), |ui| {
            bf_ui_kit::small(ui, &i18n.tr_args("state-sale-worth", &args))
        });
    }
    match held(i18n, row, &q, d.floor) {
        Some(why) => {
            bf_ui_kit::warn(ui, &why);
        }
        None => {
            pace(ui, i18n, &q);
            buyers(ui, i18n, v, &q);
        }
    }
    gives_up(ui, i18n, row, &q);
    politics(ui, i18n, v, row, q.left);
    ui.add_space(space::XS);
    out
}

/// Why no level goes this month, and what would change it.
fn held(i18n: &I18n, row: &Row, q: &Quote, floor: u16) -> Option<String> {
    let w = &row.reading.worth;
    Some(match q.hold? {
        Hold::Planned => i18n.tr("state-sale-planned"),
        Hold::Occupied => i18n.tr("state-sale-occupied"),
        Hold::NoLevel => i18n.tr("state-sale-no-level"),
        Hold::Loss => i18n.tr("state-sale-loss"),
        Hold::NoMoney => i18n.tr("state-sale-no-money"),
        Hold::BelowFloor => {
            // The best offer, over the cost of the level as it is.
            let best = row.reading.bids.iter().map(|b| b.price).max()?;
            let share = best.to_f64_lossy() / w.rebuild.to_f64_lossy().max(1e-9);
            i18n.tr_args(
                "state-sale-below",
                &[
                    ("worth", arg(pct(i18n, share * 100.0, 1))),
                    ("floor", arg(milli(i18n, floor.into()))),
                ],
            )
        }
    })
}

/// How many levels go a month, for how long, and the money they bring.
fn pace(ui: &mut Ui, i18n: &I18n, q: &Quote) {
    let Some(months) = q.months else {
        return;
    };
    let args = [
        ("n", Arg::Num(q.goes as f64)),
        ("months", Arg::Num(months as f64)),
        ("total", arg(money(i18n, q.total.to_f64_lossy()))),
    ];
    bf_ui_kit::small(ui, &i18n.tr_args("state-sale-pace", &args));
}

/// Who buys the month's lot, and the works the country's fund has less money for.
fn buyers(ui: &mut Ui, i18n: &I18n, v: &SalesView, q: &Quote) {
    let buying: Vec<_> = q.bids.iter().filter(|b| b.levels > 0).collect();
    for b in buying.iter().take(BUYERS) {
        let who = if b.buyer == v.country {
            i18n.tr("state-sale-own-fund")
        } else {
            let tag = v.tags.get(usize::from(b.buyer)).map_or("", String::as_str);
            i18n.tr_args(
                "state-sale-abroad",
                &[("country", arg(country_name(i18n, tag)))],
            )
        };
        let args = [
            ("who", arg(who)),
            ("n", Arg::Num(b.levels as f64)),
            ("price", arg(money(i18n, b.price.to_f64_lossy()))),
        ];
        bf_ui_kit::small(ui, &i18n.tr_args("state-sale-buyer", &args));
    }
    if buying.len() > BUYERS {
        let n = (buying.len() - BUYERS) as f64;
        bf_ui_kit::small(
            ui,
            &i18n.tr_args("state-sale-buyers-more", &[("n", Arg::Num(n))]),
        );
    }
}

/// What the treasury stops earning or losing, and the new works the fund puts off.
fn gives_up(ui: &mut Ui, i18n: &I18n, row: &Row, q: &Quote) {
    let yearly = q.yearly.to_f64_lossy();
    if yearly < 0.0 {
        let args = [("money", arg(money(i18n, -yearly)))];
        bf_ui_kit::small(ui, &i18n.tr_args("state-sale-rid-of", &args));
    } else if yearly > 0.0 {
        let args = [("money", arg(money(i18n, yearly)))];
        bf_ui_kit::small(ui, &i18n.tr_args("state-sale-gives-up", &args));
        let total = q.total.to_f64_lossy();
        if total > 0.0 {
            let args = [("years", arg(i18n.decimal(total / yearly, 1)))];
            bf_ui_kit::small(ui, &i18n.tr_args("state-sale-years", &args));
        }
    }
    let (fund, new) = (
        q.from_fund.to_f64_lossy(),
        row.reading.worth.new.to_f64_lossy(),
    );
    if fund > 0.0 && new > 0.0 {
        let args = [
            ("money", arg(money(i18n, fund))),
            ("works", arg(i18n.decimal(fund / new, 1))),
        ];
        bf_ui_kit::small(ui, &i18n.tr_args("state-sale-works", &args));
    }
}

/// Who is for it and who against, what January makes of it, and the movement it feeds.
fn politics(ui: &mut Ui, i18n: &I18n, v: &SalesView, row: &Row, levels: i64) {
    let side = |sign: i64| -> String {
        let names: Vec<String> = (v.minds.iter())
            .filter(|(_, m)| m.signum() == sign)
            .map(|(key, _)| i18n.tr(&format!("ig-{key}")))
            .collect();
        if names.is_empty() {
            i18n.tr("state-sale-nobody")
        } else {
            names.join(", ")
        }
    };
    let effect = v.reaction(row, levels);
    let sign = if effect > 0 { "+" } else { "" };
    let args = [
        ("part", arg(milli(i18n, v.part(row, levels)))),
        ("for", arg(side(1))),
        ("against", arg(side(-1))),
        ("effect", arg(format!("{sign}{}", milli(i18n, effect)))),
    ];
    bf_ui_kit::noted(ui, &i18n.tr("state-sale-groups-tip"), |ui| {
        bf_ui_kit::small(ui, &i18n.tr_args("state-sale-groups", &args))
    });
    if v.movement {
        bf_ui_kit::warn(ui, &i18n.tr("state-sale-movement"));
    }
}
