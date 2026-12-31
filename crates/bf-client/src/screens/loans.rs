//! New loans between governments, from the debt folder: to lend to a country short of cash, or to
//! ask one with cash for a loan. A country picked opens the negotiation table in the Agendas with
//! the loan on it, to be changed and sent there.

use bf_i18n::{Arg, I18n};
use bf_sim::treaty::{Clause, ClauseKind, Currency, DebtTerms, Proposal, Side, level_annuity};
use bf_sim::treaty_table::{DEMAND_DEBT_RATE, DEMAND_DEBT_YEARS};
use bf_ui_kit::figures::{self, Cell, CompareRow, Head};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;
use laplace_schelling::Fixed;

use super::government::TabContext;
use super::list_tools::{self, ListTools};
use crate::keys;
use crate::ledger_view::{LedgerView, Purse};
use crate::text::{country_name, money_short};

/// Which side of a new loan the player takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loan {
    Lend,
    Borrow,
}

/// What a government without need of its own asks for: these weeks of its revenue.
const ASKED_WEEKS: f64 = 8.0;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// The two ways into a loan and, under them, the countries of the one that is open.
pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, v: &LedgerView) {
    let i18n = cx.i18n;
    let on = cx.snap.treaty_table.is_some();
    bf_ui_kit::gap(ui, space::XS);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::SM;
        for (loan, key, letter) in [(Loan::Lend, "lend", 'E'), (Loan::Borrow, "borrow", 'P')] {
            let label = i18n.tr(&format!("loan-{key}"));
            let b = Button::secondary(&label)
                .size(ButtonSize::Small)
                .enabled(on)
                .show(ui);
            let typed = on && keys::single(ui, &format!("ledger.{key}"), letter, b.rect);
            if on && (b.clicked() || typed) {
                cx.ledger.loan = (cx.ledger.loan != Some(loan)).then_some(loan);
            }
            b.on_disabled_hover_text(i18n.tr("loan-off"))
                .on_hover_text(bf_ui_kit::tooltip_text(
                    &i18n.tr(&format!("loan-{key}-tip")),
                ));
        }
    });
    let Some(loan) = cx.ledger.loan.filter(|_| on) else {
        return;
    };
    if let Some(tag) = countries(ui, i18n, v, loan) {
        *cx.renegotiate = Some((tag.clone(), draft(v, loan, &tag)));
    }
}

/// The countries of one side of a loan, those that fit it best first; the one picked.
fn countries(ui: &mut Ui, i18n: &I18n, v: &LedgerView, loan: Loan) -> Option<String> {
    let others = v.purses.iter().filter(|p| p.tag != v.tag);
    let mut all: Vec<&Purse> = match loan {
        Loan::Lend => others.filter(|p| p.lacks > 0.0).collect(),
        Loan::Borrow => others
            .filter(|p| p.lacks <= 0.0 && p.at_sight > 0.0)
            .collect(),
    };
    match loan {
        Loan::Lend => all.sort_by(|a, b| a.weeks.total_cmp(&b.weeks)),
        Loan::Borrow => all.sort_by(|a, b| b.at_sight.total_cmp(&a.at_sight)),
    }
    bf_ui_kit::gap(ui, space::XS);
    if all.is_empty() {
        bf_ui_kit::muted(ui, &i18n.tr("loan-nobody"));
        return None;
    }
    let note = i18n.tr_args(
        match loan {
            Loan::Lend => "loan-lend-note",
            Loan::Borrow => "loan-borrow-note",
        },
        &[("weeks", Arg::Num(Purse::SAFE_WEEKS))],
    );
    bf_ui_kit::small(ui, &note);
    let id = match loan {
        Loan::Lend => "loan-lend",
        Loan::Borrow => "loan-borrow",
    };
    let tools = match loan {
        Loan::Lend => ListTools::new("loan-lend", all),
        Loan::Borrow => ListTools::new("loan-borrow", all),
    };
    let shown = tools
        .code(|p| p.tag.clone())
        .filter(i18n.tr("loan-no-defaults"), |p| p.defaults == 0)
        .sort(i18n.tr("loan-col-debt"), |a, b| a.debt.total_cmp(&b.debt))
        .show(ui, i18n, |p| country_name(i18n, &p.tag));
    let lines = list_tools::paged(ui, i18n, id, shown.len(), None);
    let page = &shown[lines];
    let sum = |p: &Purse| match loan {
        Loan::Lend => p.lacks,
        Loan::Borrow => p.at_sight,
    };
    let texts: Vec<(String, [String; 4])> = page
        .iter()
        .map(|p| {
            let cells = [
                i18n.tr_args("loan-weeks", &[("n", arg(i18n.decimal(p.weeks, 1)))]),
                money_short(i18n, sum(p)),
                crate::text::share_text(i18n, p.debt, 0),
                i18n.int(i64::from(p.defaults)),
            ];
            (country_name(i18n, &p.tag), cells)
        })
        .collect();
    let heads = [
        "loan-col-cash",
        match loan {
            Loan::Lend => "loan-col-lacks",
            Loan::Borrow => "loan-col-has",
        },
        "loan-col-debt",
        "loan-col-defaults",
    ]
    .map(|k| i18n.tr(k));
    let heads: Vec<Head<'_>> = heads.iter().map(|h| Head::from(h.as_str())).collect();
    let cells: Vec<[Cell<'_>; 4]> = texts
        .iter()
        .map(|(_, c)| std::array::from_fn(|k| Cell::from(c[k].as_str())))
        .collect();
    let rows: Vec<CompareRow<'_>> = texts
        .iter()
        .zip(&cells)
        .map(|((name, _), cells)| CompareRow {
            label: name,
            cells,
            seal: None,
            asked: None,
            needs: None,
            picked: false,
            tip: "",
        })
        .collect();
    let drawn = figures::compare(ui, &heads, &rows, true);
    let mut picked = drawn.pressed;
    for (i, rect) in &drawn.rects {
        if keys::item(
            ui,
            'Z',
            format!("ledger.{id}.{}", page[*i].tag),
            &(i + 1).to_string(),
            *rect,
        ) {
            picked = Some(*i);
        }
    }
    picked.map(|i| page[i].tag.clone())
}

/// The draft of the loan with `other`: the money from the lender now, the debt of the borrower
/// after, on the terms the game gives a debt (`treaty_table::rest_as_debt`).
fn draft(v: &LedgerView, loan: Loan, other: &str) -> Proposal {
    let (mine, theirs) = (Side::Senior, Side::Junior);
    let ((lender, borrower), (from, to)) = match loan {
        Loan::Lend => ((v.tag.as_str(), other), (mine, theirs)),
        Loan::Borrow => ((other, v.tag.as_str()), (theirs, mine)),
    };
    let needs = v.purse(borrower).map_or(0.0, |p| {
        let week = if p.weeks == 0.0 {
            0.0
        } else {
            p.cash / p.weeks
        };
        if p.lacks > 0.0 {
            p.lacks
        } else {
            week * ASKED_WEEKS
        }
    });
    // No more than the lender can pay at sight: the table would refuse the rest.
    let has = v.purse(lender).map_or(0.0, |p| p.at_sight);
    let sum = Fixed::from_f64_lossy(needs.min(has));
    let rate = DEMAND_DEBT_RATE;
    let annuity = level_annuity(sum.to_f64_lossy(), rate.to_f64_lossy(), DEMAND_DEBT_YEARS);
    let clause = |kind, giver: &Side, receiver: &Side| Clause {
        kind,
        giver: giver.clone(),
        receiver: receiver.clone(),
        until: None,
        note: None,
    };
    let terms = DebtTerms {
        principal: sum,
        rate,
        annuity: Fixed::from_f64_lossy(annuity),
        years: DEMAND_DEBT_YEARS,
        currency: Currency::Reference,
        deferrable: Fixed::ZERO,
        transfer_cap: None,
        pledge: None,
        contingent: Fixed::ZERO,
        grace_years: 0,
    };
    let mut out = super::treaty_table::empty(&v.tag, other);
    out.clauses = vec![
        clause(ClauseKind::Payment { amount: sum }, &from, &to),
        clause(ClauseKind::Debt { terms: Some(terms) }, &to, &from),
    ];
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn purse(tag: &str, cash: f64, week: f64, at_sight: f64) -> Purse {
        Purse {
            tag: tag.into(),
            cash,
            weeks: cash / week,
            lacks: (week * Purse::SAFE_WEEKS - cash).max(0.0),
            at_sight,
            debt: 0.5,
            defaults: 0,
        }
    }

    /// The lender pays and the borrower owes, whichever the player is, and no more changes hands
    /// than the borrower lacks and the lender has.
    #[test]
    fn the_lender_pays_and_the_borrower_owes() {
        let v = LedgerView {
            month: (1935, 3),
            tag: "BRA".into(),
            lines: Vec::new(),
            purses: vec![
                purse("BRA", 1000.0, 10.0, 1200.0),
                purse("BOL", 10.0, 5.0, 12.0),
                purse("USA", 9000.0, 100.0, 50.0),
            ],
        };
        for (loan, other, giver, sum) in [
            (Loan::Lend, "BOL", Side::Senior, 30.0),
            (Loan::Borrow, "USA", Side::Junior, 50.0),
        ] {
            let p = draft(&v, loan, other);
            assert_eq!((&p.side_a[0][..], &p.side_b[0][..]), ("BRA", other));
            let [pays, owes] = &p.clauses[..] else {
                panic!("two clauses")
            };
            assert_eq!(pays.giver, giver);
            assert_eq!((&owes.giver, &owes.receiver), (&pays.receiver, &pays.giver));
            let ClauseKind::Payment { amount } = &pays.kind else {
                panic!("a payment")
            };
            let ClauseKind::Debt { terms: Some(t) } = &owes.kind else {
                panic!("a debt")
            };
            assert_eq!(amount.to_f64_lossy(), sum);
            assert_eq!(t.principal, *amount);
        }
    }
}
