//! The money tab's "Exchange and reserves" (gold standard slice 5): the regime and its parity,
//! the cover against the legal cover and the floor, what the rule does below them, the posture
//! on gold (the historical rule or one the government fixes), the reserves by currency, and
//! the state of the capital controls. Shown only with the gold standard on; changing the regime
//! and turning the controls on or off are decisions of the Agendas.

use bf_i18n::{Arg, I18n};
use bf_sim::delegation::Lever;
use bf_sim::econ::gold::{GoldChoice, Posture, Regime};
use bf_sim::game::GameCommand;
use bf_ui_kit::ink;
use bf_ui_kit::tokens::space;
use egui::{Rect, Stroke, Ui, Vec2};

use super::budget::pct;
use super::gov_ui::Account;
use super::government::TabContext;
use super::money_folder::{self, Holder};
use crate::forecast::{self, Closes};
use crate::gold_view::GoldView;
use crate::gold_weeks::GoldWeek;
use crate::keys::{self, Tip};
use crate::text::{country_name, date_short, money};
use crate::waiting::{self, Order};

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// Who chose: the government, or else its folder (the rule, with `folder_delegation` off).
pub fn by_key(by_government: bool, folders: bool) -> &'static str {
    match (by_government, folders) {
        (true, _) => "gold-by-government",
        (false, true) => "gold-by-folder",
        (false, false) => "gold-by-rule",
    }
}

/// Points, written out: "1,5 pontos percentuais".
pub fn points_text(i18n: &I18n, x: f64) -> String {
    let n = (x * 10.0).round() / 10.0;
    i18n.tr_args(
        "gold-points",
        &[("n", Arg::Num(n)), ("value", arg(i18n.decimal(n, 1)))],
    )
}

pub fn regime_key(r: Regime) -> &'static str {
    match r {
        Regime::Float => "gold-regime-float",
        Regime::Gold => "gold-regime-gold",
        Regime::Control => "gold-regime-control",
    }
}

pub fn choice_key(c: GoldChoice) -> &'static str {
    match c {
        GoldChoice::Prewar => "gold-choice-prewar",
        GoldChoice::Market => "gold-choice-market",
        GoldChoice::Float => "gold-choice-float",
        GoldChoice::Control => "gold-choice-control",
        GoldChoice::Devalue => "gold-choice-devalue",
    }
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>, g: &GoldView) {
    let i18n = cx.i18n;
    let p = |x: f64| pct(i18n, x * 100.0, 0);
    bf_ui_kit::heading(ui, &i18n.tr("gold-title"));
    waiting::from_line(ui, i18n, Order::GoldPosture);
    summary(ui, cx, g);
    // With the folders on the levers come first; what they are judged by follows.
    if g.folders {
        if g.regime == Regime::Gold {
            floor_warning(ui, i18n, g);
            if !posture_given(ui, i18n, g) {
                posture_lever(ui, cx, g);
            }
        }
        if let Some(c) = &g.capital {
            controls(ui, cx, c, g);
            bf_ui_kit::gap(ui, space::SM);
        }
    }
    // The cover, against the legal cover and the floor.
    cover_bar(ui, i18n, g);
    if g.regime == Regime::Gold && !g.folders {
        floor_warning(ui, i18n, g);
        if !posture_given(ui, i18n, g) {
            posture(ui, cx, g);
        }
    }
    if g.premium > 0.0 {
        Account::new(
            &i18n.tr("gold-premium"),
            &points_text(i18n, g.premium),
            &i18n.tr("gold-premium-tip"),
        )
        .show(ui);
    }

    // The reserves, by currency, and our currency in the others' reserves.
    bf_ui_kit::gap(ui, space::SM);
    let total = g.gold + g.fx.iter().map(|x| x.1).sum::<f64>();
    Account::new(
        &i18n.tr("gold-reserves"),
        &money(i18n, total),
        &i18n.tr("gold-reserves-tip"),
    )
    .show(ui);
    let share = |x: f64| (total > 0.0).then_some((x / total) as f32);
    let gold_label = i18n.tr("gold-reserves-gold");
    let gold_value = money(i18n, g.gold);
    let mut a = Account::new(&gold_label, &gold_value, &gold_label);
    a.share = share(g.gold);
    a.show(ui);
    // The largest currencies one by one; the rest in one line.
    const SHOWN: usize = 5;
    for (tag, x) in g.fx.iter().take(SHOWN) {
        let label = i18n.tr_args(
            "gold-reserves-fx",
            &[("country", arg(country_name(i18n, tag)))],
        );
        let tip = i18n.tr_args(
            "gold-reserves-fx-tip",
            &[
                ("country", arg(country_name(i18n, tag))),
                ("share", arg(p(g.devaluation))),
                // A parity raised by d loses x·d/(1+d) of these holdings.
                (
                    "loss",
                    arg(money(i18n, x * g.devaluation / (1.0 + g.devaluation))),
                ),
            ],
        );
        let value = money(i18n, *x);
        let mut a = Account::new(&label, &value, &tip);
        a.share = share(*x);
        a.show(ui);
    }
    if g.fx.len() > SHOWN {
        let rest: f64 = g.fx[SHOWN..].iter().map(|x| x.1).sum();
        let label = i18n.tr_args(
            "gold-reserves-rest",
            &[("n", Arg::Num((g.fx.len() - SHOWN) as f64))],
        );
        let value = money(i18n, rest);
        let mut a = Account::new(&label, &value, &label);
        a.share = share(rest);
        a.show(ui);
    }
    Account::new(
        &i18n.tr("gold-owed"),
        &money(i18n, g.owed),
        &i18n.tr("gold-owed-tip"),
    )
    .show(ui);
    // The reserves less our currency held abroad: what is left if others cashed it (the cover
    // counts the gross reserves).
    let net = total - g.owed;
    Account::new(
        &i18n.tr("gold-reserves-net"),
        &money(i18n, net),
        &i18n.tr("gold-reserves-net-tip"),
    )
    .tone(if net < 0.0 {
        ink(ui).danger
    } else {
        ink(ui).text
    })
    .show(ui);

    if let Some(c) = &g.capital {
        capital(ui, i18n, c);
        if !g.folders {
            controls(ui, cx, c, g);
        }
    }
}

/// The regime of today in one sentence, whose decision it is and the way to change it; what the
/// currency is worth, and how that and the reserves went since this game was opened.
fn summary(ui: &mut Ui, cx: &mut TabContext<'_>, g: &GoldView) {
    let i18n = cx.i18n;
    let regime = i18n.tr(regime_key(g.regime));
    let line = ui.label(
        egui::RichText::new(i18n.tr_args("regime-as-today", &[("regime", arg(regime))]))
            .font(bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::BODY))
            .strong(),
    );
    line.on_hover_text(bf_ui_kit::tooltip_text(
        &i18n.tr(&format!("{}-tip", regime_key(g.regime))),
    ));
    bf_ui_kit::small(ui, &i18n.tr(&format!("{}-is", regime_key(g.regime))));
    let by = i18n.tr(by_key(g.chosen, g.folders));
    bf_ui_kit::small(ui, &i18n.tr_args("gold-regime-by", &[("by", arg(by))]));
    if let Some(c) = g.pending {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args("gold-pending", &[("choice", arg(i18n.tr(choice_key(c))))]),
        );
    }
    let open = bf_ui_kit::link(ui, &format!("{} ›", i18n.tr("gold-decision-title")));
    if open.clicked() || keys::single(ui, "gov.gold.regime", 'R', open.rect) {
        *cx.open_agenda = Some(super::journal::GOLD);
    }
    bf_ui_kit::gap(ui, space::XS);
    let share = pct(i18n, GoldView::worth(g.today) * 100.0, 0);
    Account::new(
        &i18n.tr("regime-row-worth"),
        &i18n.tr_args("gold-worth-value", &[("share", arg(share))]),
        &i18n.tr("regime-row-worth-tip"),
    )
    .show(ui);
    history(ui, i18n, g);
}

/// The two charts since the session opened; before a second week there is nothing to draw.
fn history(ui: &mut Ui, i18n: &I18n, g: &GoldView) {
    // More points than these fall on the same pixels.
    const DRAWN: usize = 260;
    if g.weeks.len() < 2 {
        return;
    }
    let weeks = crate::gold_weeks::thinned(&g.weeks, DRAWN);
    let names: Vec<String> = weeks.iter().map(|w| date_short(i18n, w.day)).collect();
    let mut chart =
        |title: &str, read: &dyn Fn(&GoldWeek) -> f64, write: &dyn Fn(f64) -> String| {
            let points: Vec<(i32, f64)> = weeks
                .iter()
                .map(|w| (w.day.to_days() as i32, read(w)))
                .collect();
            // At least a twentieth of the figure: a small change does not fill the height.
            let floor = points.iter().map(|p| p.1.abs()).fold(0.0, f64::max) * 0.05;
            bf_ui_kit::small(ui, &i18n.tr(title));
            bf_ui_kit::Trend::dated(points, names.clone(), floor, write).show(ui);
        };
    chart("gold-chart-worth", &|w| w.worth * 100.0, &|v| {
        pct(i18n, v, 0)
    });
    chart("gold-chart-reserves", &|w| w.reserves, &|v| money(i18n, v));
}

/// The cover as a bar, with marks at the floor and the legal cover; the numbers below.
fn cover_bar(ui: &mut Ui, i18n: &I18n, g: &GoldView) {
    let p = |x: f64| pct(i18n, x * 100.0, 0);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 14.0), egui::Sense::hover());
    let top = (g.legal * 1.6).max(g.cover * 1.1).max(0.01);
    let x = |v: f64| rect.left() + (v / top).clamp(0.0, 1.0) as f32 * rect.width();
    let track = Rect::from_min_max(
        egui::pos2(rect.left(), rect.center().y - 4.0),
        egui::pos2(rect.right(), rect.center().y + 4.0),
    );
    // Off gold the cover obliges nothing.
    let tone = if g.regime != Regime::Gold {
        ink(ui).text
    } else if g.cover >= g.legal {
        ink(ui).positive
    } else if g.cover >= g.floor {
        ink(ui).accent
    } else {
        ink(ui).danger
    };
    let share = ((x(g.cover) - track.left()) / track.width()).clamp(0.0, 1.0);
    super::gov_ui::share_bar(ui, track, share, tone, true);
    let painter = ui.painter();
    for (v, c) in [(g.floor, ink(ui).danger), (g.legal, ink(ui).text)] {
        painter.line_segment(
            [
                egui::pos2(x(v), rect.top()),
                egui::pos2(x(v), rect.bottom()),
            ],
            Stroke::new(2.0, c),
        );
    }
    response.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("gold-cover-tip")));
    // The regime, the reserves and the capital are those of the opening; the cover is the week's.
    let line = ui.label(
        egui::RichText::new(i18n.tr_args(
            if g.regime == Regime::Gold {
                "gold-cover-line"
            } else {
                "gold-cover-line-off"
            },
            &[
                ("cover", arg(p(g.cover))),
                ("legal", arg(p(g.legal))),
                ("floor", arg(p(g.floor))),
            ],
        ))
        .font(bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::SMALL))
        .color(tone),
    );
    forecast::noted(line, i18n, Closes::Week);
}

/// What the cover below the floor, or below the legal cover, brings on.
fn floor_warning(ui: &mut Ui, i18n: &I18n, g: &GoldView) {
    let p = |x: f64| pct(i18n, x * 100.0, 0);
    let weeks = |n: u16| Arg::Num(f64::from(n));
    if g.weeks_floor > 0 {
        let left = weeks(g.exit_weeks.saturating_sub(g.weeks_floor));
        let line = match g.posture {
            Posture::Rule => i18n.tr_args(
                if g.folders {
                    "gold-below-floor-folder"
                } else {
                    "gold-below-floor-rule"
                },
                &[("weeks", weeks(g.weeks_floor)), ("left", left)],
            ),
            Posture::Defend => i18n.tr_args(
                "gold-below-floor-defend",
                &[("weeks", weeks(g.weeks_floor))],
            ),
            Posture::Devalue => i18n.tr_args(
                "gold-below-floor-devalue",
                &[
                    ("weeks", weeks(g.weeks_floor)),
                    ("left", left),
                    ("share", arg(p(g.devaluation))),
                ],
            ),
        };
        bf_ui_kit::warn(ui, &line);
    } else if g.weeks_short > 0 {
        // The rate's part holds only without a rate the government fixed; the money's part
        // says whether the bank already withdraws.
        let mut parts = vec![i18n.tr_args("gold-below-legal", &[("weeks", weeks(g.weeks_short))])];
        parts.push(if g.rate_fixed {
            i18n.tr("gold-below-legal-rate-fixed")
        } else {
            i18n.tr_args(
                "gold-below-legal-rate",
                &[("points", arg(points_text(i18n, g.defense)))],
            )
        });
        parts.push(if g.weeks_short >= g.withdraw_weeks {
            i18n.tr_args(
                "gold-below-legal-withdrawing",
                &[("share", arg(pct(i18n, g.withdraw, 1)))],
            )
        } else {
            i18n.tr_args(
                "gold-below-legal-stop",
                &[("left", weeks(g.withdraw_weeks - g.weeks_short))],
            )
        });
        bf_ui_kit::warn(ui, &parts.join(" "));
    }
}

/// On gold, how the country meets a cover below the floor: the historical rule, or a posture
/// the government fixes (defend or devalue), each with what it does.
fn posture(ui: &mut Ui, cx: &mut TabContext<'_>, g: &GoldView) {
    let i18n = cx.i18n;
    let now = cx.drafts.posture.unwrap_or(g.posture);
    bf_ui_kit::gap(ui, space::XS);
    bf_ui_kit::caption(ui, &i18n.tr("gold-posture"));
    let mut fixed = now != Posture::Rule;
    let options = [
        (false, i18n.tr("gold-posture-rule")),
        (true, i18n.tr("gold-posture-fixed")),
    ];
    let tips = [
        Tip::Item('O', "gov.gold.posture.rule".into(), "rule"),
        Tip::Item('O', "gov.gold.posture.fixed".into(), "fixed"),
    ];
    let mut send = None;
    if keys::segmented(ui, &mut fixed, &options, &tips) {
        send = Some(if fixed {
            Posture::Defend
        } else {
            Posture::Rule
        });
    }
    if fixed {
        let mut which = if now == Posture::Rule {
            Posture::Defend
        } else {
            now
        };
        let options = [
            (Posture::Defend, i18n.tr("gold-posture-defend")),
            (Posture::Devalue, i18n.tr("gold-posture-devalue")),
        ];
        let tips = [
            Tip::Item('O', "gov.gold.posture.defend".into(), "defend"),
            Tip::Item('O', "gov.gold.posture.devalue".into(), "devalue"),
        ];
        if keys::segmented(ui, &mut which, &options, &tips) {
            send = Some(which);
        }
    }
    let shown = send.unwrap_or(now);
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            match shown {
                Posture::Rule => "gold-posture-rule-means",
                Posture::Defend => "gold-posture-defend-means",
                Posture::Devalue => "gold-posture-devalue-means",
            },
            &[("share", arg(pct(i18n, g.devaluation * 100.0, 0)))],
        ),
    );
    if let Some(posture) = send {
        cx.commands.push(GameCommand::SetGoldPosture {
            tag: cx.tag.to_owned(),
            posture,
        });
        cx.drafts.touch(cx.snap.tick);
        cx.draft_posture(posture);
    }
}

/// The posture as it stands, while no order about it counts yet.
fn posture_text(i18n: &I18n, posture: Posture, folders: bool) -> String {
    i18n.tr(match (posture, folders) {
        (Posture::Rule, true) => "folder-posture-leave",
        (Posture::Rule, false) => "gold-posture-rule",
        (Posture::Defend, _) => "gold-posture-defend",
        (Posture::Devalue, _) => "gold-posture-devalue",
    })
}

/// The posture in force and, in place of its lever, the one ordered that waits for its day; `false`
/// without one.
fn posture_given(ui: &mut Ui, i18n: &I18n, g: &GoldView) -> bool {
    let given = waiting::given(ui.ctx(), Order::GoldPosture);
    if given.is_empty() {
        return false;
    }
    posture_line(ui, i18n, g);
    for d in &given {
        if let GameCommand::SetGoldPosture { posture, .. } = d.command {
            let to = posture_text(i18n, posture, g.folders);
            waiting::row(
                ui,
                i18n,
                "posture",
                d,
                &format!("{}: {to}", i18n.tr("gold-posture")),
            );
        }
    }
    true
}

/// The capital controls ordered that wait for their day; `false` without one.
pub(super) fn controls_given(ui: &mut Ui, i18n: &I18n) -> bool {
    let given = waiting::given(ui.ctx(), Order::CapitalControls);
    for d in &given {
        if let GameCommand::SetCapitalControls { on, .. } = d.command {
            let to = i18n.tr(if on {
                "gold-controls-on"
            } else {
                "gold-controls-off"
            });
            waiting::row(
                ui,
                i18n,
                "controls",
                d,
                &format!("{}: {to}", i18n.tr("gold-controls")),
            );
        }
    }
    !given.is_empty()
}

fn posture_line(ui: &mut Ui, i18n: &I18n, g: &GoldView) {
    let value = posture_text(i18n, g.posture, g.folders);
    let by = i18n.tr(by_key(g.posture != Posture::Rule, g.folders));
    let tip = i18n.tr("folder-posture-tip");
    Account::new(&i18n.tr("gold-posture"), &format!("{value} · {by}"), &tip).show(ui);
}

/// [`posture`] with the folders on: whose the lever is and, once the government's, what it does.
fn posture_lever(ui: &mut Ui, cx: &mut TabContext<'_>, g: &GoldView) {
    let (i18n, Some(v)) = (cx.i18n, cx.view) else {
        return;
    };
    let now = cx.drafts.posture.unwrap_or(g.posture);
    let (holder, value, means) = match now {
        Posture::Rule => (
            Holder::Folder,
            "folder-posture-leave",
            "gold-posture-rule-means",
        ),
        Posture::Defend => (
            Holder::Player,
            "gold-posture-defend",
            "gold-posture-defend-means",
        ),
        Posture::Devalue => (
            Holder::Player,
            "gold-posture-devalue",
            "gold-posture-devalue-means",
        ),
    };
    bf_ui_kit::gap(ui, space::SM);
    let name = i18n.tr("gold-posture");
    let why = i18n.tr_args(
        means,
        &[("share", arg(pct(i18n, g.devaluation * 100.0, 0)))],
    );
    let asked = money_folder::head(
        ui,
        i18n,
        Lever::GoldPosture,
        (&name, &i18n.tr(value), &i18n.tr("folder-posture-tip")),
        holder,
        &why,
    );
    if holder == Holder::Player {
        let mut which = now;
        let options = [
            (Posture::Defend, i18n.tr("gold-posture-defend")),
            (Posture::Devalue, i18n.tr("gold-posture-devalue")),
        ];
        let tips = [
            Tip::Item('O', "gov.gold.posture.defend".into(), "defend"),
            Tip::Item('O', "gov.gold.posture.devalue".into(), "devalue"),
        ];
        if keys::segmented(ui, &mut which, &options, &tips) {
            cx.commands.push(GameCommand::SetGoldPosture {
                tag: cx.tag.to_owned(),
                posture: which,
            });
            cx.drafts.touch(cx.snap.tick);
            cx.draft_posture(which);
        }
    }
    money_folder::act(cx, v, Lever::GoldPosture, asked);
    bf_ui_kit::gap(ui, space::SM);
}

/// Private capital across the border.
pub(super) fn capital(ui: &mut Ui, i18n: &I18n, c: &crate::gold_view::CapitalView) {
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::caption(ui, &i18n.tr("gold-capital"));
    let tip = i18n.tr("gold-capital-tip");
    for (key, x) in [
        ("gold-capital-abroad-long", c.abroad.0),
        ("gold-capital-abroad-short", c.abroad.1),
        ("gold-capital-here-long", c.from_abroad.0),
        ("gold-capital-here-short", c.from_abroad.1),
    ] {
        let value = money(i18n, x);
        Account::new(&i18n.tr(key), &value, &tip).show(ui);
    }
}

/// Capital controls: their state and whose they are; turning them on or off is a decision of the
/// Agendas.
fn controls(ui: &mut Ui, cx: &mut TabContext<'_>, c: &crate::gold_view::CapitalView, g: &GoldView) {
    let i18n = cx.i18n;
    let chosen = cx.drafts.controls.unwrap_or(c.chosen);
    // Handed back this tick: the folder closes the border only behind exchange control.
    let on = match (cx.drafts.controls, chosen) {
        (_, Some(on)) => on,
        (Some(None), None) => g.regime == Regime::Control,
        _ => c.controls,
    };
    let state = i18n.tr(if on {
        "gold-controls-on"
    } else {
        "gold-controls-off"
    });
    let name = i18n.tr("gold-controls");
    let tip = i18n.tr("gold-controls-tip");
    let waits = cx.snap.waiting.of(Order::CapitalControls).next().is_some();
    let folder_view = cx.view.filter(|_| g.folders && !waits);
    if let Some(v) = folder_view {
        let (holder, why) = if chosen.is_some() {
            (Holder::Player, "folder-controls-means")
        } else {
            (Holder::Folder, "folder-controls-why")
        };
        bf_ui_kit::gap(ui, space::SM);
        let asked = money_folder::head(
            ui,
            i18n,
            Lever::CapitalControls,
            (&name, &state, &tip),
            holder,
            &i18n.tr(why),
        );
        money_folder::act(cx, v, Lever::CapitalControls, asked);
    } else {
        let by = i18n.tr(by_key(c.chosen.is_some(), g.folders));
        Account::new(&name, &format!("{state} · {by}"), &tip).show(ui);
    }
    if controls_given(ui, i18n) {
        return;
    }
    let open = bf_ui_kit::link(ui, &format!("{} ›", i18n.tr("decide-in-agendas")));
    // With the folders on the lever's own button shares the letter.
    let typed = if folder_view.is_some() {
        keys::item(ui, 'K', "gov.gold.controls".into(), "turn", open.rect)
    } else {
        keys::single(ui, "gov.gold.controls", 'K', open.rect)
    };
    if open.clicked() || typed {
        *cx.open_agenda = Some(super::journal::CONTROLS);
    }
}
