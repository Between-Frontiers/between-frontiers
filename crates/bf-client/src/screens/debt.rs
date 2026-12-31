//! Debt folder: what the state owes, what it costs, what the rule still lets it borrow and how far
//! it stands from a default, on top; who holds the debt, where new bonds are sold, the interest,
//! the defaults and the private debt under it; the debts between governments last
//! ([`super::ledger`]).

use bf_i18n::{Arg, I18n};
use bf_sim::econ::levers::Levers;
use bf_sim::econ::money::{DEBT_LIMIT, DEFAULT_LIMIT, DEFICIT_TARGET, deficit_room_of};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Stat, ink};
use egui::Ui;
use laplace_schelling::Fixed;

use super::budget::{WEEKS, of_gdp, pct, pending_note};
use super::gov_ui::Account;
use super::government::TabContext;
use crate::government::{Accounts, GovernmentView};
use crate::private_debt_view::PrivateDebtView;
use crate::text::{money, money_short};

/// The rules of the default the simulation keeps to itself (`econ::money`), in percent of the
/// year's revenue; `the_rules_of_the_default_are_the_simulation_s` holds them to it.
const INTEREST_LIMIT: f64 = 50.0;
const ARREARS_LIMIT: f64 = 25.0;
/// Share of the debt in foreign currency its yearly service counts as paid back.
const AMORTIZATION: f64 = 10.0;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

fn fx(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

/// One way into a default: where the country stands and where it happens, in percent of a year's
/// revenue.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    key: &'static str,
    now: f64,
    limit: f64,
}

impl Way {
    /// How much of the way to the default is gone, 0 to 1 and past it.
    fn gone(self) -> f64 {
        self.now / self.limit
    }
}

/// The ways into a default, as the rule reads them each week; empty before the first accounts.
fn ways(v: &GovernmentView) -> Vec<Way> {
    let (m, b) = (&v.money, &v.budget);
    let revenue = fx(b.revenue_avg) * WEEKS;
    if revenue <= 0.0 || v.accounts == Accounts::Empty {
        return Vec::new();
    }
    let of = |x: f64| x / revenue * 100.0;
    let governments = v.between_governments[1] * WEEKS;
    let abroad = fx(m.debt_fx_local()) * (fx(m.cost_fx) + AMORTIZATION) / 100.0;
    let mut out = vec![
        Way {
            key: "interest",
            now: of(fx(b.interest) * WEEKS),
            limit: INTEREST_LIMIT,
        },
        Way {
            key: "abroad",
            now: of(abroad + governments),
            limit: fx(DEFAULT_LIMIT),
        },
    ];
    // Bills unpaid end in a default only for who owes abroad.
    if fx(m.debt_fx) + fx(m.debt_abroad) + v.owed_governments > 0.0 {
        out.push(Way {
            key: "arrears",
            now: of((-v.treasury).max(0.0)),
            limit: ARREARS_LIMIT,
        });
    }
    out
}

/// What the rule lets the state borrow for its purchases in a year, at today's debt and rate.
fn room(v: &GovernmentView) -> f64 {
    let fixed = v.levers.as_ref().and_then(|l| l.deficit_cap.fixed);
    let levers = Levers {
        deficit_cap: fixed.map(|c| c.round() as u16),
        ..Default::default()
    };
    let gdp = Fixed::from_f64_lossy(v.gdp_last_year);
    fx(deficit_room_of(gdp, &v.money, &levers)) * WEEKS
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let i18n = cx.i18n;
    let Some(v) = cx.view else {
        bf_ui_kit::muted(ui, &i18n.tr(super::government::waiting_key(cx.snap)));
        return;
    };
    ui.spacing_mut().item_spacing.y = space::XS;
    let ways = ways(v);
    top(ui, i18n, v, &ways);
    bf_ui_kit::gap(ui, space::SM);
    super::budget::basis(ui, cx, &i18n.tr("gov-money-basis"), v.gdp_last_year);
    bf_ui_kit::gap(ui, space::SM);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = space::XXL;
        bf_ui_kit::columns(ui, 2, |cols| {
            for c in cols.iter_mut() {
                c.spacing_mut().item_spacing = egui::vec2(space::SM, space::XS);
            }
            holders(&mut cols[0], i18n, v);
            if let Some(issue) = v.issuance {
                bf_ui_kit::gap(&mut cols[0], space::MD);
                super::issuance::show(&mut cols[0], cx, &issue);
                pending_note(&mut cols[0], cx);
            }
            credit(&mut cols[1], i18n, v, &ways);
            bf_ui_kit::gap(&mut cols[1], space::MD);
            interest(&mut cols[1], i18n, v);
            if let Some(d) = &v.private_debt {
                bf_ui_kit::gap(&mut cols[1], space::MD);
                private_debt(&mut cols[1], i18n, d, v.gdp_last_year);
            }
        });
    });
    bf_ui_kit::gap(ui, space::MD);
    super::ledger::show(ui, cx);
}

fn detailed<'a>(stat: Stat<'a>, detail: &'a Option<String>) -> Stat<'a> {
    match detail {
        Some(d) => stat.detail(d),
        None => stat,
    }
}

/// What rules the folder: how much is owed, what it costs, what may still be borrowed and the
/// nearest way into a default.
fn top(ui: &mut Ui, i18n: &I18n, v: &GovernmentView, ways: &[Way]) {
    let gdp = v.gdp_last_year;
    let p = |x: f64, d: usize| pct(i18n, x, d);
    let total = fx(v.money.total_debt());
    let owed = money_short(i18n, total);
    let owed_of = i18n.tr_args(
        "debt-top-of-gdp",
        &[("share", arg(of_gdp(i18n, total, gdp)))],
    );
    let owed_tip = i18n.tr_args(
        "gov-tip-debt-total",
        &[
            ("gdp", arg(of_gdp(i18n, total, gdp))),
            ("gdp_value", arg(money(i18n, gdp))),
        ],
    );

    // With what is paid to other governments: it leaves the same treasury.
    let known = v.accounts != Accounts::Empty;
    let yearly = fx(v.budget.interest) * WEEKS;
    let cost = if known {
        money_short(i18n, yearly)
    } else {
        "—".into()
    };
    let interest = ways.iter().find(|w| w.key == "interest");
    let cost_of =
        interest.map(|w| i18n.tr_args("debt-top-of-revenue", &[("share", arg(p(w.now, 1)))]));
    let cost_tip = if known {
        i18n.tr_args(
            "debt-top-cost-tip",
            &[
                ("interest", arg(money(i18n, v.debt_interest() * WEEKS))),
                (
                    "governments",
                    arg(money(i18n, v.between_governments[1] * WEEKS)),
                ),
            ],
        )
    } else {
        v.first_week(i18n, "gov-first-week")
    };

    let room = room(v);
    let left = money_short(i18n, room);
    let left_of = i18n.tr_args(
        "debt-top-of-gdp",
        &[("share", arg(of_gdp(i18n, room, gdp)))],
    );
    let cap = (v.levers.as_ref()).map_or(fx(DEFICIT_TARGET) * 1000.0, |l| {
        l.deficit_cap.fixed.unwrap_or(l.deficit_cap.rule)
    });
    let left_tip = i18n.tr_args(
        "debt-top-room-tip",
        &[
            ("cap", arg(p(cap / 10.0, 1))),
            ("limit", arg(p(fx(DEBT_LIMIT) * 100.0, 0))),
            ("debt", arg(of_gdp(i18n, total, gdp))),
            ("rate", arg(p(fx(v.money.bond_rate), 1))),
        ],
    );

    let nearest = ways.iter().max_by(|a, b| a.gone().total_cmp(&b.gone()));
    let (risk, risk_of) = nearest.map_or_else(
        || ("—".to_owned(), None),
        |w| {
            let of = i18n.tr_args(
                "debt-top-risk-of",
                &[
                    ("what", arg(i18n.tr(&format!("debt-way-{}", w.key)))),
                    ("now", arg(p(w.now, 0))),
                    ("limit", arg(p(w.limit, 0))),
                ],
            );
            let gone = p(w.gone() * 100.0, 0);
            (
                i18n.tr_args("debt-top-risk-value", &[("share", arg(gone))]),
                Some(of),
            )
        },
    );
    let names = ["owed", "cost", "room", "risk"].map(|k| i18n.tr(&format!("debt-top-{k}")));
    let risk_tip = i18n.tr("debt-top-risk-tip");
    let stats = [
        Stat::new(&names[0], &owed).detail(&owed_of).tip(&owed_tip),
        detailed(Stat::new(&names[1], &cost).tip(&cost_tip), &cost_of),
        Stat::new(&names[2], &left).detail(&left_of).tip(&left_tip),
        detailed(Stat::new(&names[3], &risk).tip(&risk_tip), &risk_of),
    ];
    bf_ui_kit::figures::summary(ui, &stats);
}

/// What is owed, by who holds it.
fn holders(ui: &mut Ui, i18n: &I18n, v: &GovernmentView) {
    let m = &v.money;
    let gdp = v.gdp_last_year;
    let p = |x: f64, d: usize| pct(i18n, x, d);

    bf_ui_kit::heading(ui, &i18n.tr("gov-debt"));
    let total = fx(m.total_debt());
    let holders = [
        (fx(m.debt_home), "gov-debt-home", "gov-tip-debt-home"),
        (fx(m.debt_bank), "gov-debt-bank", "gov-tip-debt-bank"),
        (fx(m.debt_abroad), "gov-debt-abroad", "gov-tip-debt-abroad"),
        (fx(m.debt_fx_local()), "gov-debt-fx", "gov-tip-debt-fx"),
    ];
    for (amount, label, tip) in holders {
        let tip = i18n.tr_args(
            tip,
            &[
                ("amount", arg(money(i18n, amount))),
                ("gdp", arg(of_gdp(i18n, amount, gdp))),
                (
                    "share",
                    arg(p(
                        if total > 0.0 {
                            amount / total * 100.0
                        } else {
                            0.0
                        },
                        0,
                    )),
                ),
                ("fx", arg(money(i18n, fx(m.debt_fx)))),
                ("real", arg(i18n.decimal(fx(m.real_exchange()), 1))),
            ],
        );
        let value = money(i18n, amount);
        Account::new(&i18n.tr(label), &value, &tip)
            .share(if total > 0.0 { amount / total } else { 0.0 })
            .show(ui);
    }
    let tip = i18n.tr_args(
        "gov-tip-debt-total",
        &[
            ("gdp", arg(of_gdp(i18n, total, gdp))),
            ("gdp_value", arg(money(i18n, gdp))),
        ],
    );
    let value = i18n.tr_args(
        "gov-debt-total-value",
        &[
            ("amount", arg(money(i18n, total))),
            ("gdp", arg(of_gdp(i18n, total, gdp))),
        ],
    );
    Account::new(&i18n.tr("gov-debt-total"), &value, &tip)
        .total()
        .show(ui);
    if v.owed_governments > 0.0 {
        let owed = v.owed_governments;
        let value = i18n.tr_args(
            "gov-debt-total-value",
            &[
                ("amount", arg(money(i18n, owed))),
                ("gdp", arg(of_gdp(i18n, owed, gdp))),
            ],
        );
        let tip = i18n.tr("gov-debt-governments-tip");
        Account::new(&i18n.tr("gov-debt-governments"), &value, &tip).show(ui);
    }
}

/// What the debt costs, and at what rate it would cost more.
fn interest(ui: &mut Ui, i18n: &I18n, v: &GovernmentView) {
    let (m, b) = (&v.money, &v.budget);
    let gdp = v.gdp_last_year;
    let p = |x: f64, d: usize| pct(i18n, x, d);
    bf_ui_kit::heading(ui, &i18n.tr("gov-interest"));
    let interest = v.debt_interest() * WEEKS;
    let revenue = fx(b.revenue) * WEEKS;
    let tip = i18n.tr_args(
        "gov-tip-interest-paid",
        &[
            ("week", arg(money(i18n, v.debt_interest()))),
            (
                "revenue",
                arg(if revenue > 0.0 {
                    p(interest / revenue * 100.0, 1)
                } else {
                    "—".into()
                }),
            ),
            ("gdp", arg(of_gdp(i18n, interest, gdp))),
        ],
    );
    let (value, tip) = match v.accounts {
        Accounts::Settled | Accounts::Foreseen => (money(i18n, interest), tip),
        Accounts::Expected => (
            money(i18n, interest),
            v.first_week(i18n, "gov-expected-tip"),
        ),
        Accounts::Empty => ("—".into(), v.first_week(i18n, "gov-first-week")),
    };
    Account::new(&i18n.tr("gov-interest-paid"), &value, &tip).show(ui);
    let rows = [
        ("gov-bond-rate", fx(m.bond_rate), "gov-tip-bond-rate"),
        ("gov-fx-rate", fx(m.fx_rate), "gov-tip-fx-rate"),
        ("gov-cost-local", fx(m.cost_local), "gov-tip-cost"),
        ("gov-cost-fx", fx(m.cost_fx), "gov-tip-cost"),
    ];
    for (label, rate, tip) in rows {
        let value = p(rate, 2);
        Account::new(&i18n.tr(label), &value, &i18n.tr(tip)).show(ui);
    }
}

/// How near a default is by each way into it, the defaults behind and the credit abroad.
fn credit(ui: &mut Ui, i18n: &I18n, v: &GovernmentView, ways: &[Way]) {
    let m = &v.money;
    let p = |x: f64, d: usize| pct(i18n, x, d);
    bf_ui_kit::heading(ui, &i18n.tr("debt-credit"));
    for w in ways {
        let value = i18n.tr_args(
            "debt-way-value",
            &[("now", arg(p(w.now, 0))), ("limit", arg(p(w.limit, 0)))],
        );
        let tip = i18n.tr(&format!("debt-way-{}-tip", w.key));
        let row = i18n.tr(&format!("debt-way-{}-row", w.key));
        Account::new(&row, &value, &tip)
            .share(w.gone().clamp(0.0, 1.0))
            .tone(if w.gone() >= 1.0 {
                ink(ui).danger
            } else {
                ink(ui).text
            })
            .show(ui);
    }
    let year = v.date.year;
    let tip = i18n.tr_args(
        "gov-tip-defaults",
        &[("history", arg(i18n.decimal(fx(m.default_history), 2)))],
    );
    let value = i18n.int(i64::from(m.defaults));
    Account::new(&i18n.tr("gov-defaults-count"), &value, &tip)
        .tone(if m.defaults > 0 {
            ink(ui).danger
        } else {
            ink(ui).text
        })
        .show(ui);
    let (value, tip) = if m.excluded_until > year {
        (
            i18n.tr_args(
                "gov-excluded-until",
                &[("year", arg(m.excluded_until.to_string()))],
            ),
            i18n.tr("gov-tip-excluded"),
        )
    } else {
        (i18n.tr("gov-credit-open"), i18n.tr("gov-tip-credit-open"))
    };
    Account::new(&i18n.tr("gov-foreign-credit"), &value, &tip).show(ui);
    let value = money(i18n, fx(m.foreign_assets));
    Account::new(
        &i18n.tr("gov-foreign-assets"),
        &value,
        &i18n.tr("gov-tip-foreign-assets"),
    )
    .show(ui);
}

/// C2: what the investment fund owes the savers, and its last week of service.
fn private_debt(ui: &mut Ui, i18n: &I18n, d: &PrivateDebtView, gdp: f64) {
    let p = |x: f64, d: usize| pct(i18n, x, d);
    bf_ui_kit::heading(ui, &i18n.tr("gov-private-debt"));
    let tip = i18n.tr_args(
        "gov-tip-private-debt-stock",
        &[("gdp_value", arg(money(i18n, gdp)))],
    );
    let value = i18n.tr_args(
        "gov-debt-total-value",
        &[
            ("amount", arg(money(i18n, d.stock))),
            ("gdp", arg(of_gdp(i18n, d.stock, gdp))),
        ],
    );
    Account::new(&i18n.tr("gov-private-debt-stock"), &value, &tip)
        .strong()
        .show(ui);
    let tip = i18n.tr_args(
        "gov-tip-private-debt-rate",
        &[
            ("premium", arg(p(d.premium, 1))),
            ("weeks", arg(i18n.int(d.term_weeks))),
        ],
    );
    let value = p(d.rate, 2);
    Account::new(&i18n.tr("gov-private-debt-rate"), &value, &tip).show(ui);
    let rows = [
        (
            d.interest,
            "gov-private-debt-interest",
            "gov-tip-private-debt-interest",
        ),
        (
            d.principal,
            "gov-private-debt-principal",
            "gov-tip-private-debt-principal",
        ),
        (
            d.arrears,
            "gov-private-debt-arrears",
            "gov-tip-private-debt-arrears",
        ),
    ];
    for (amount, label, tip) in rows {
        let (value, label_text, tip) = (money(i18n, amount), i18n.tr(label), i18n.tr(tip));
        let late = label == "gov-private-debt-arrears" && amount > 0.0;
        Account::new(&label_text, &value, &tip)
            .tone(if late { ink(ui).danger } else { ink(ui).text })
            .show(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The simulation keeps these to itself; a change there has to come here.
    #[test]
    fn the_rules_of_the_default_are_the_simulation_s() {
        let rules = include_str!("../../../bf-sim/src/econ/money.rs");
        for (says, ours, line) in [
            (
                50.0,
                INTEREST_LIMIT,
                "const INTEREST_LIMIT: Fixed = milli(500);",
            ),
            (10.0, AMORTIZATION, "const AMORTIZATION: Fixed = pct(100);"),
            (
                25.0,
                ARREARS_LIMIT,
                "let arrears = m.treasury < -yearly_revenue.mul_ratio(1, 4)",
            ),
        ] {
            assert!(rules.contains(line), "the rule changed: {line}");
            assert_eq!(says, ours, "{line}");
        }
    }
}
