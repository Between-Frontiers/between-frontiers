//! The income tax as a lever of the treasury folder (`folder_delegation`): the year's base, the
//! fiscal correction that multiplies it and the rate of each class; what moves the correction next
//! January; the ceilings of the tax law; and, while the rates are the player's, what handing them
//! back changes at once. `GameCommand::SetTaxRates`.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::public::{MAX_TAX, capped_rates, historical_rates};
use bf_sim::econ::state::TAX_CLASSES;
use bf_sim::game::GameCommand;
use bf_ui_kit::tokens::space;
use egui::Ui;
use laplace_schelling::Fixed;

use super::budget::{milli, pct, tax_steps};
use super::gov_ui::Account;
use super::government::TabContext;
use super::money_folder::{self, Act};
use crate::government::{Accounts, GovernmentView};
use crate::laws_view::Catalogue;
use crate::tax_view::Case;

type Rates = [u16; TAX_CLASSES];

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// The folder's account for the year: the base times the correction, before the law's ceilings.
fn account(v: &GovernmentView) -> [Fixed; TAX_CLASSES] {
    historical_rates(v.date.year).map(|r| (r * v.budget.adjust).min(MAX_TAX))
}

/// The rates handing the lever back gives.
fn folders(v: &GovernmentView) -> Rates {
    capped_rates(v.laws.effects[0].tax_caps, account(v))
        .0
        .map(milli)
}

/// Whether the rates are the player's, and the rates in force.
fn now(cx: &TabContext<'_>, v: &GovernmentView) -> (bool, Rates) {
    let caps = v.laws.effects[0].tax_caps;
    match cx.drafts.tax {
        Some(Some(r)) => {
            let r = r.map(|x| Fixed::from_raw(i64::from(x)));
            (true, capped_rates(caps, r).0.map(milli))
        }
        Some(None) => (false, folders(v)),
        None => (!v.budget.tax_auto, v.budget.tax_rates.map(milli)),
    }
}

/// The rates as the player asked for them: where a ceiling of the law cuts them, what is charged
/// is less ([`now`]).
fn asked(cx: &TabContext<'_>, v: &GovernmentView) -> Rates {
    match cx.drafts.tax {
        Some(Some(r)) => r,
        Some(None) => folders(v),
        None => v.tax_asked.unwrap_or_else(|| now(cx, v).1),
    }
}

/// The tax on consumption that takes what the ceilings cut: with the order on its way, what it
/// will be.
fn consumption(cx: &TabContext<'_>, v: &GovernmentView) -> Fixed {
    let caps = v.laws.effects[0].tax_caps;
    match cx.drafts.tax {
        Some(Some(r)) => capped_rates(caps, r.map(|x| Fixed::from_raw(i64::from(x)))).1,
        Some(None) => capped_rates(caps, account(v)).1,
        None => v.budget.indirect_rate,
    }
}

/// The law that sets the ceilings, by its name.
fn law(cx: &TabContext<'_>) -> Option<String> {
    let view = Catalogue::shared()?.country(cx.tag, cx.snap.laws.as_deref())?;
    let group = (0..view.group_count()).find(|&g| view.group_key(g) == "taxation")?;
    let law = view.in_force(group)?;
    Some(cx.i18n.tr(&format!("law-{}", view.law_key(law))))
}

/// Under the steps of class `c`: what is asked, what is charged and the ceiling of the law
/// between them; or, at the ceiling, that more goes to consumption.
pub(super) fn over(ui: &mut Ui, cx: &TabContext<'_>, v: &GovernmentView, asked: Rates, c: usize) {
    let cap = v.laws.effects[0].tax_caps[c];
    if cap >= MAX_TAX || asked[c] < milli(cap) {
        return;
    }
    let i18n = cx.i18n;
    let rate = |r: u16| arg(pct(i18n, f64::from(r) / 10.0, 1));
    let key = if asked[c] > milli(cap) {
        "folder-tax-over"
    } else {
        "folder-tax-at"
    };
    let args = [
        ("asked", rate(asked[c])),
        ("now", rate(milli(cap))),
        (
            "law",
            arg(law(cx).unwrap_or_else(|| i18n.tr("law-group-taxation"))),
        ),
    ];
    bf_ui_kit::small(ui, &i18n.tr_args(key, &args));
}

/// Whether the rates are the player's.
pub fn held(cx: &TabContext<'_>, v: &GovernmentView) -> bool {
    now(cx, v).0
}

/// Takes the lever at the rates in force, or hands it back.
pub fn set(cx: &mut TabContext<'_>, v: &GovernmentView, take: bool) {
    let (_, rates) = now(cx, v);
    // What the law's ceilings cut is a tax on consumption: the account goes whole, so that taking
    // the lever does not end it.
    let start = if rates == folders(v) {
        account(v).map(milli)
    } else {
        rates
    };
    let rates = take.then_some(start);
    cx.commands.push(GameCommand::SetTaxRates {
        tag: cx.tag.to_owned(),
        rates,
    });
    cx.drafts.touch(cx.snap.tick);
    cx.drafts.tax = Some(rates);
}

fn list(i18n: &I18n, rates: Rates) -> String {
    rates.map(|r| pct(i18n, f64::from(r) / 10.0, 1)).join(" · ")
}

/// What handing the player's rates back does, today; `None` while they are the folder's.
pub fn back(cx: &TabContext<'_>, v: &GovernmentView) -> Option<String> {
    let (own, rates) = now(cx, v);
    let to = folders(v);
    own.then(|| {
        if rates == to {
            return cx.i18n.tr("folder-tax-back-same");
        }
        let rate = |r: u16| arg(pct(cx.i18n, f64::from(r) / 10.0, 1));
        let mut lines = vec![cx.i18n.tr("folder-tax-back")];
        lines.extend((0..TAX_CLASSES).map(|c| {
            let args = [
                ("class", arg(cx.i18n.tr(&format!("gov-class-{c}")))),
                ("from", rate(rates[c])),
                ("to", rate(to[c])),
            ];
            cx.i18n.tr_args("folder-tax-back-class", &args)
        }));
        lines.join("\n")
    })
}

/// What the folder does to the correction next January, with today's accounts.
fn why(i18n: &I18n, v: &GovernmentView) -> String {
    let Some(o) = v
        .tax
        .filter(|_| matches!(v.accounts, Accounts::Settled | Accounts::Foreseen))
    else {
        return i18n.tr("folder-tax-why");
    };
    let key = match o.case {
        Case::Empty => "folder-tax-empty",
        Case::Dear => "folder-tax-dear",
        Case::ClimbBack => "folder-tax-climb",
        Case::Surplus => "folder-tax-surplus",
        Case::ComeDown => "folder-tax-down",
        Case::Held => "folder-tax-held",
        Case::Still => "folder-tax-still",
    };
    let args = [
        ("from", arg(i18n.decimal(v.budget.adjust.to_f64_lossy(), 2))),
        ("to", arg(i18n.decimal(o.adjust, 2))),
        ("interest", arg(pct(i18n, o.interest * 100.0, 0))),
    ];
    i18n.tr_args(key, &args)
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, v: &GovernmentView) {
    let i18n = cx.i18n;
    let (own, rates) = now(cx, v);
    let value = list(i18n, rates);
    // What the click does is the button's tip; the line is for what the folder will do.
    let (does, why) = match back(cx, v) {
        Some(does) => (does, String::new()),
        None => (String::new(), why(i18n, v)),
    };
    let (name, tip) = (i18n.tr("gov-taxes"), i18n.tr("folder-tax-tip"));
    let texts = (&*name, &*value, &*tip);
    let who = money_folder::by_value(own);
    match money_folder::head_does(ui, i18n, money_folder::INCOME_TAX, texts, who, &why, &does) {
        Some(a) => set(cx, v, a == Act::Take),
        None => {
            let adjust = i18n.decimal(v.budget.adjust.to_f64_lossy(), 2);
            let (base, whole) = (historical_rates(v.date.year), account(v));
            let class = |c: usize| {
                [
                    ("year", arg(v.date.year.to_string())),
                    ("base", arg(pct(i18n, base[c].to_f64_lossy() * 100.0, 1))),
                    ("adjust", arg(adjust.clone())),
                    ("rule", arg(pct(i18n, whole[c].to_f64_lossy() * 100.0, 1))),
                    ("now", arg(pct(i18n, f64::from(rates[c]) / 10.0, 1))),
                    ("max", arg(pct(i18n, MAX_TAX.to_f64_lossy() * 100.0, 0))),
                ]
            };
            if own {
                let tip = |c: usize| i18n.tr_args("folder-tax-class-tip", &class(c));
                let asked = asked(cx, v);
                tax_steps(ui, cx, v, asked, tip);
            } else {
                for c in 0..TAX_CLASSES {
                    // The rate in force is not the account where a ceiling or January cut it.
                    let key = if rates[c] == milli(whole[c]) {
                        "folder-tax-class"
                    } else {
                        "folder-tax-class-cut"
                    };
                    let value = i18n.tr_args(key, &class(c));
                    let tip = i18n.tr_args("folder-tax-class-tip", &class(c));
                    Account::new(&i18n.tr(&format!("gov-class-{c}")), &value, &tip).show(ui);
                }
            }
        }
    }
    bf_ui_kit::small(ui, &i18n.tr("folder-tax-base"));
    if !own && rates.iter().zip(folders(v)).any(|(r, f)| *r < f) {
        bf_ui_kit::small(ui, &i18n.tr("folder-tax-below"));
    }
    ceilings(ui, cx, v, own);
    bf_ui_kit::gap(ui, space::SM);
}

/// The ceilings of the tax law, while what they cut is a tax on consumption.
fn ceilings(ui: &mut Ui, cx: &TabContext<'_>, v: &GovernmentView, own: bool) {
    let i18n = cx.i18n;
    let indirect = consumption(cx, v);
    if indirect <= Fixed::ZERO {
        // January, or a step under a ceiling, ended it: what is over is charged to nobody.
        if own && asked(cx, v) != now(cx, v).1 {
            bf_ui_kit::small(ui, &i18n.tr("folder-tax-over-lost"));
        }
        return;
    }
    let caps: Vec<String> = v.laws.effects[0]
        .tax_caps
        .iter()
        .enumerate()
        .filter(|(_, cap)| **cap < MAX_TAX)
        .map(|(c, cap)| {
            let class = i18n.tr(&format!("gov-class-{c}"));
            format!("{class}: {}", pct(i18n, cap.to_f64_lossy() * 100.0, 0))
        })
        .collect();
    let args = [
        ("caps", arg(caps.join(" · "))),
        ("rate", arg(pct(i18n, indirect.to_f64_lossy() * 100.0, 1))),
    ];
    bf_ui_kit::small(ui, &i18n.tr_args("folder-tax-ceiling", &args));
    if own {
        bf_ui_kit::small(ui, &i18n.tr("folder-tax-ceiling-own"));
    }
}
