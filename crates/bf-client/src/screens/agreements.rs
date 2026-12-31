//! The agreements of the player's country, in the journal (`docs/treaties.pt-BR.md`, sections 9
//! and 13): those in force, each with its parties, year, term, notice and the clauses each side
//! gives; the breaches that touch the country and the causes it holds or faces; those ended;
//! and the two reputations of every country. Denouncing starts here: with notice the agreement
//! ends when the notice runs out, without a breach; without notice it is a breach of every
//! clause the country gives, asked in two steps. A restore point is written before either.

use bf_i18n::{Arg, I18n};
use bf_sim::treaty::BreachCause;
use bf_ui_kit::theme::sans;
use bf_ui_kit::tokens::{color, size, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::{RichText, Ui};

use super::budget::pct;
use super::journal::Response;
use super::list_tools::{self, ListTools};
use crate::agreements_view::{AgreementLine, AgreementsView, OnceLine};
use crate::keys;
use crate::text::{country_name, date_long, money};
use crate::world::World;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// The denunciation being weighed: the agreement, and whether its last step (the breach) is
/// asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgreementsUi {
    pub denounce: Option<(u32, bool)>,
    /// The denunciation of an agreement's caps by type (AL6) waiting for its second click.
    pub arms: Option<u32>,
    /// The agreement another window led to, still to be scrolled to.
    pub sought: Option<u32>,
}

fn names(i18n: &I18n, tags: &[String]) -> String {
    tags.iter()
        .map(|t| country_name(i18n, t))
        .collect::<Vec<_>>()
        .join(", ")
}

/// An agreement's name: the treaty's, or "Agreement of {year}" for one signed in play.
pub fn name(i18n: &I18n, a: &AgreementLine) -> String {
    if a.key.starts_with("agreement-") {
        i18n.tr_args("agreements-in-play", &[("year", arg(a.signed.to_string()))])
    } else {
        super::ledger::treaty_name(i18n, &a.key)
    }
}

/// What the search of the agreements looks in: the name and the parties.
fn found_by(i18n: &I18n, a: &AgreementLine) -> String {
    let parties = [a.side_a.clone(), a.side_b.clone()].concat();
    format!("{} {}", name(i18n, a), names(i18n, &parties))
}

pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    view: &AgreementsView,
    st: &mut AgreementsUi,
    out: &mut Response,
) {
    ui.spacing_mut().item_spacing.y = space::SM;
    bf_ui_kit::small(ui, &i18n.tr("agreements-basis"));
    // AL9: secret rearmament suspected, either way.
    if !view.suspects.is_empty() {
        bf_ui_kit::warn(
            ui,
            &i18n.tr_args(
                "agreements-suspects",
                &[("countries", arg(names(i18n, &view.suspects)))],
            ),
        );
    }
    if !view.suspected_by.is_empty() {
        bf_ui_kit::warn(
            ui,
            &i18n.tr_args(
                "agreements-suspected-by",
                &[("countries", arg(names(i18n, &view.suspected_by)))],
            ),
        );
    }
    // Accepted by both and not carried out: nothing of them happened.
    if !view.failed.is_empty() {
        bf_ui_kit::heading(ui, &i18n.tr("agreements-failed"));
        for x in &view.failed {
            bf_ui_kit::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = space::XS;
                ui.strong(i18n.tr_args(
                    "agreements-failed-line",
                    &[
                        ("country", arg(country_name(i18n, &x.other))),
                        ("date", arg(date_long(i18n, x.date))),
                    ],
                ));
                bf_ui_kit::warn(ui, &super::treaty_table::failed_why(i18n, world, &x.why));
                for c in &x.clauses {
                    once(ui, i18n, world, c, "agreements-not-done");
                }
            });
        }
        bf_ui_kit::gap(ui, space::SM);
    }
    // In force.
    bf_ui_kit::heading(
        ui,
        &i18n.tr_args(
            "agreements-in-force",
            &[("n", arg(view.in_force.len().to_string()))],
        ),
    );
    if view.in_force.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("agreements-none"));
    }
    // Another window led to an agreement: no filter may hide it.
    if st.sought.is_some() {
        list_tools::clear(ui.ctx(), "agreements");
    }
    let shown = ListTools::new("agreements", view.in_force.iter().enumerate().collect())
        .filter(i18n.tr("list-agreements-with-end"), |(_, a)| {
            a.ends.is_some()
        })
        .filter(i18n.tr("list-agreements-no-end"), |(_, a)| a.ends.is_none())
        .sort(i18n.tr("list-newest"), |(_, a), (_, b)| {
            b.signed.cmp(&a.signed)
        })
        .sort(i18n.tr("list-agreements-ending"), |(_, a), (_, b)| {
            let end = |a: &AgreementLine| a.ends.unwrap_or(i32::MAX);
            end(a).cmp(&end(b))
        })
        .show(ui, i18n, |(_, a)| found_by(i18n, a));
    for (k, a) in shown {
        if st.sought == Some(a.id) {
            st.sought = None;
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        agreement(ui, i18n, world, view, a, k, st, out);
    }
    // Ended, each with who left it.
    if !view.ended.is_empty() {
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::heading(ui, &i18n.tr("agreements-ended"));
        let shown = ListTools::new("agreements-ended", view.ended.iter().collect())
            .filter(i18n.tr("list-agreements-left"), |a| !a.left.is_empty())
            .sort(i18n.tr("list-newest"), |a, b| b.signed.cmp(&a.signed))
            .show(ui, i18n, |a| found_by(i18n, a));
        for a in shown {
            bf_ui_kit::small(
                ui,
                &i18n.tr_args(
                    "agreements-ended-line",
                    &[
                        ("name", arg(name(i18n, a))),
                        (
                            "parties",
                            arg(names(i18n, &[a.side_a.clone(), a.side_b.clone()].concat())),
                        ),
                        ("signed", arg(a.signed.to_string())),
                        (
                            "ended",
                            arg(a.ends.map_or_else(String::new, |y| y.to_string())),
                        ),
                    ],
                ),
            );
            for s in a.clauses.iter().filter_map(|c| c.supply.as_ref()) {
                super::supply_terms::outcome(ui, i18n, s);
            }
            for x in &a.left {
                left(ui, i18n, x);
            }
            // 3: the pair still held, until the month the hold runs out.
            if let Some(months) = view.peace_holds {
                let others = a.held_by_peace(&view.me);
                if let Some((year, month)) = a.still_held(months, view.signature.5)
                    && !others.is_empty()
                {
                    bf_ui_kit::small(
                        ui,
                        &i18n.tr_args(
                            "agreements-peace-held-until",
                            &[
                                ("countries", arg(names(i18n, others))),
                                (
                                    "until",
                                    arg(i18n.tr_args(
                                        "date-month-year",
                                        &[
                                            (
                                                "month",
                                                arg(i18n.tr(&format!("month-short-{month}"))),
                                            ),
                                            ("year", arg(year.to_string())),
                                        ],
                                    )),
                                ),
                            ],
                        ),
                    );
                }
            }
        }
    }
    // Breaches and causes.
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("agreements-breaches"));
    if view.breaches.is_empty() {
        let left = view.ended.iter().any(|a| !a.left.is_empty());
        bf_ui_kit::small(
            ui,
            &i18n.tr(if left {
                "agreements-breaches-only-exits"
            } else {
                "agreements-breaches-none"
            }),
        );
    }
    let shown = ListTools::new("breaches", view.breaches.iter().collect())
        .filter(i18n.tr("list-breaches-ours"), |b| b.by == view.me)
        .filter(i18n.tr("list-breaches-others"), |b| b.by != view.me)
        .sort(i18n.tr("list-newest"), |a, b| {
            b.date.to_days().cmp(&a.date.to_days())
        })
        .sort(i18n.tr("list-dearest"), |a, b| b.value.total_cmp(&a.value))
        .show(ui, i18n, |b| {
            let treaty = super::ledger::treaty_name(i18n, &b.agreement);
            let by = country_name(i18n, &b.by);
            format!("{by} {treaty} {}", names(i18n, &b.harmed))
        });
    for b in shown {
        let clause = b
            .clause
            .map_or_else(String::new, |c| i18n.tr(&format!("clause-{c}")));
        let line = i18n.tr_args(
            if b.times > 1 {
                "agreements-breach-repeated"
            } else {
                "agreements-breach"
            },
            &[
                ("since", arg(date_long(i18n, b.since))),
                ("times", Arg::Num(f64::from(b.times))),
                ("date", arg(date_long(i18n, b.date))),
                ("by", arg(country_name(i18n, &b.by))),
                ("clause", arg(clause)),
                (
                    "treaty",
                    arg(super::ledger::treaty_name(i18n, &b.agreement)),
                ),
                ("harmed", arg(names(i18n, &b.harmed))),
                ("cause", arg(i18n.tr(cause_key(b.cause)))),
                ("value", arg(value(i18n, b.value))),
            ],
        );
        ui.add(egui::Label::new(RichText::new(line).font(sans(size::SMALL))).wrap());
    }
    for (other, worth, held) in &view.causes {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                if *held {
                    "agreements-cause-held"
                } else {
                    "agreements-cause-faced"
                },
                &[
                    ("country", arg(country_name(i18n, other))),
                    ("value", arg(value(i18n, *worth))),
                ],
            ),
        );
    }
    // FN16: the pacts between other countries; one with the player's is on its line above.
    if let Some(exits) = &view.exits {
        let mut others = exits.iter().filter(|x| !x.ours).peekable();
        bf_ui_kit::gap(ui, space::SM);
        bf_ui_kit::heading(ui, &i18n.tr("agreements-exits"));
        bf_ui_kit::small(ui, &i18n.tr("agreements-exits-basis"));
        if others.peek().is_none() {
            bf_ui_kit::small(ui, &i18n.tr("agreements-exits-none"));
        }
        let shown = ListTools::new("agreements-exits", others.collect())
            .sort(i18n.tr("list-newest"), |a, b| {
                b.date.to_days().cmp(&a.date.to_days())
            })
            .sort(i18n.tr("list-dearest"), |a, b| b.value.total_cmp(&a.value))
            .show(ui, i18n, |x| {
                let treaty = super::ledger::treaty_name(i18n, &x.agreement);
                let by = country_name(i18n, &x.by);
                format!("{by} {treaty} {}", names(i18n, &x.partners))
            });
        for x in shown {
            let line = i18n.tr_args(
                "agreements-exit",
                &[
                    ("date", arg(date_long(i18n, x.date))),
                    ("by", arg(country_name(i18n, &x.by))),
                    (
                        "treaty",
                        arg(super::ledger::treaty_name(i18n, &x.agreement)),
                    ),
                    ("partners", arg(names(i18n, &x.partners))),
                    ("value", arg(value(i18n, x.value))),
                ],
            );
            ui.add(egui::Label::new(RichText::new(line).font(sans(size::SMALL))).wrap());
        }
    }
    // Reputation.
    bf_ui_kit::gap(ui, space::SM);
    bf_ui_kit::heading(ui, &i18n.tr("agreements-reputation"));
    if !view.reputation_on {
        bf_ui_kit::small(ui, &i18n.tr("agreements-reputation-off"));
    } else {
        bf_ui_kit::small(ui, &i18n.tr("agreements-reputation-basis"));
        let shown = ListTools::new("reputations", view.reputation.iter().collect())
            .filter(i18n.tr("list-reputation-stained"), |r| {
                r.general > 0.0 || r.security > 0.0
            })
            .sort(i18n.tr("agreements-col-general"), |a, b| {
                b.general.total_cmp(&a.general)
            })
            .sort(i18n.tr("agreements-col-security"), |a, b| {
                b.security.total_cmp(&a.security)
            })
            .show(ui, i18n, |r| country_name(i18n, &r.tag));
        egui::Grid::new("agreements-reputation")
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                for k in [
                    "agreements-col-country",
                    "agreements-col-general",
                    "agreements-col-security",
                ] {
                    ui.strong(i18n.tr(k));
                }
                ui.end_row();
                let share = |x: f64, gdp: f64| {
                    if gdp > 0.0 {
                        i18n.tr_args(
                            "agreements-reputation-value",
                            &[
                                ("money", arg(money(i18n, x))),
                                ("share", arg(pct(i18n, x / gdp * 100.0, 1))),
                            ],
                        )
                    } else {
                        money(i18n, x)
                    }
                };
                for r in shown {
                    let mut name = country_name(i18n, &r.tag);
                    if r.tag == view.me {
                        name = i18n.tr_args("agreements-us", &[("country", arg(name))]);
                    }
                    ui.label(name);
                    ui.label(share(r.general, r.gdp));
                    ui.label(share(r.security, r.gdp));
                    ui.end_row();
                }
            });
    }
}

/// Who left an ended agreement without notice, whom it harmed and what the breach is worth; the
/// clauses broken in the tip.
fn left(ui: &mut Ui, i18n: &I18n, x: &crate::agreements_view::ExitLine) {
    let line = i18n.tr_args(
        "agreements-left",
        &[
            ("date", arg(date_long(i18n, x.date))),
            ("by", arg(country_name(i18n, &x.by))),
            ("harmed", arg(names(i18n, &x.partners))),
            ("value", arg(value(i18n, x.value))),
        ],
    );
    let clauses: Vec<String> = x
        .clauses
        .iter()
        .map(|c| i18n.tr(&format!("clause-{c}")))
        .collect();
    bf_ui_kit::warn(ui, &line).on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr_args(
        "agreements-left-clauses",
        &[("clauses", arg(clauses.join(", ")))],
    )));
}

/// A clause's own end, written as a date (the data keeps it as "1929-08-06").
fn until(i18n: &I18n, iso: &str) -> String {
    let mut n = iso.splitn(3, '-').map(str::parse::<u16>);
    match (n.next(), n.next(), n.next()) {
        (Some(Ok(year)), Some(Ok(month @ 1..=12)), Some(Ok(day @ 1..=31))) => date_long(
            i18n,
            laplace_schelling::calendar::Date::new(i32::from(year), month as u8, day as u8),
        ),
        _ => iso.to_owned(),
    }
}

/// A breach's or a cause's value; the table prices clauses for the harmed later, until then it
/// is zero and says so.
fn value(i18n: &I18n, x: f64) -> String {
    if x > 0.0 {
        money(i18n, x)
    } else {
        i18n.tr("agreements-value-unmeasured")
    }
}

fn cause_key(c: BreachCause) -> &'static str {
    match c {
        BreachCause::CallUnanswered { .. } => "breach-call-unanswered",
        BreachCause::ServiceUnpaid => "breach-service-unpaid",
        BreachCause::TestFailed => "breach-test-failed",
        BreachCause::Repudiated => "breach-repudiated",
        BreachCause::Attacked { .. } => "breach-attacked",
        BreachCause::Denounced => "breach-denounced",
        BreachCause::Undelivered => "breach-undelivered",
    }
}

/// A clause carried out once, with its figure: the states ceded, the money paid.
fn once(ui: &mut Ui, i18n: &I18n, world: Option<&World>, c: &OnceLine, key: &str) {
    let clause = i18n.tr(&format!("clause-{}", c.kind.key()));
    let figure = super::treaty_sheet::figure(i18n, world, &c.kind);
    let clause = if figure.is_empty() {
        clause
    } else {
        format!("{clause}, {figure}")
    };
    let line = i18n.tr_args(
        "agreements-clause",
        &[
            ("clause", arg(clause)),
            ("givers", arg(names(i18n, &c.givers))),
            ("receivers", arg(names(i18n, &c.receivers))),
        ],
    );
    let text = RichText::new(i18n.tr_args(key, &[("line", arg(line))])).font(sans(size::SMALL));
    let ink = if c.mine {
        color::TEXT
    } else {
        color::TEXT_MUTED
    };
    ui.add(egui::Label::new(text.color(ink)).wrap());
}

#[allow(clippy::too_many_arguments)]
fn agreement(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    view: &AgreementsView,
    a: &AgreementLine,
    k: usize,
    st: &mut AgreementsUi,
    out: &mut Response,
) {
    bf_ui_kit::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = space::XS;
        ui.strong(name(i18n, a));
        // A multilateral agreement of equals has every party on one side.
        let parties = if a.side_b.is_empty() {
            i18n.tr_args(
                "agreements-parties-all",
                &[
                    ("a", arg(names(i18n, &a.side_a))),
                    ("year", arg(a.signed.to_string())),
                ],
            )
        } else {
            i18n.tr_args(
                "agreements-parties",
                &[
                    ("a", arg(names(i18n, &a.side_a))),
                    ("b", arg(names(i18n, &a.side_b))),
                    ("year", arg(a.signed.to_string())),
                ],
            )
        };
        bf_ui_kit::small(ui, &parties);
        let term = match (a.term_years, a.ends) {
            (Some(t), Some(end)) => i18n.tr_args(
                "agreements-term",
                &[("years", arg(t.to_string())), ("end", arg(end.to_string()))],
            ),
            // Without a term of its own, it may still end with its clauses.
            _ => match a.clauses_until() {
                Some(end) => {
                    i18n.tr_args("agreements-term-clauses", &[("end", arg(until(i18n, end)))])
                }
                None => i18n.tr("agreements-term-none"),
            },
        };
        let notice = if a.notice_years > 0 {
            i18n.tr_args(
                "agreements-notice",
                &[("years", arg(a.notice_years.to_string()))],
            )
        } else {
            i18n.tr("agreements-notice-none")
        };
        bf_ui_kit::small(ui, &format!("{term} · {notice}"));
        // 3: a treaty signed at the table holds the pair against the AI's crises.
        if let Some(months) = view.peace_holds {
            let others = a.held_by_peace(&view.me);
            if !others.is_empty() {
                bf_ui_kit::small(
                    ui,
                    &i18n.tr_args(
                        if months % 12 == 0 {
                            "agreements-peace-holds-years"
                        } else {
                            "agreements-peace-holds"
                        },
                        &[
                            ("countries", arg(names(i18n, others))),
                            ("months", Arg::Num(f64::from(months))),
                            ("years", Arg::Num(f64::from(months / 12))),
                        ],
                    ),
                );
            }
        }
        // What it did at once, then the clauses it keeps, by who gives them.
        for c in &a.once {
            once(ui, i18n, world, c, "agreements-done");
        }
        for c in &a.clauses {
            let clause = arg(i18n.tr(&format!("clause-{}", c.key)));
            // Every party to every other: said once.
            let mut line = if c.givers == c.receivers {
                i18n.tr_args("agreements-clause-mutual", &[("clause", clause)])
            } else {
                i18n.tr_args(
                    "agreements-clause",
                    &[
                        ("clause", clause),
                        ("givers", arg(names(i18n, &c.givers))),
                        ("receivers", arg(names(i18n, &c.receivers))),
                    ],
                )
            };
            if let Some(u) = &c.until {
                line = i18n.tr_args(
                    "agreements-clause-until",
                    &[("line", arg(line)), ("until", arg(until(i18n, u)))],
                );
            }
            ui.add(
                egui::Label::new(
                    RichText::new(line)
                        .font(sans(size::SMALL))
                        .color(if c.mine {
                            color::TEXT
                        } else {
                            color::TEXT_MUTED
                        }),
                )
                .wrap(),
            )
            .on_hover_text(bf_ui_kit::tooltip_text(
                &i18n.tr(&format!("clause-{}-effect", c.key)),
            ));
            if let Some(s) = &c.supply {
                super::supply_terms::progress(ui, i18n, s, [&c.givers, &c.receivers]);
            }
        }
        denounce(ui, i18n, view, a, k, st, out);
        denounce_arms(ui, i18n, view, a, k, st, out);
    });
}

/// AL6: the caps by type the agreement puts on the player's country, and "Denunciar os limites
/// de armas…" in two steps: the caps fall at once, each clause a breach worth a year above the
/// cap; the cap on men stays.
fn denounce_arms(
    ui: &mut Ui,
    i18n: &I18n,
    view: &AgreementsView,
    a: &AgreementLine,
    k: usize,
    st: &mut AgreementsUi,
    out: &mut Response,
) {
    let Some(value) = view.arms_value.filter(|_| !a.arms.is_empty()) else {
        return;
    };
    let caps: Vec<String> = a
        .arms
        .iter()
        .map(|&(cat, max)| super::forces::arms_units(i18n, cat, i64::from(max)))
        .collect();
    bf_ui_kit::small(
        ui,
        &i18n.tr_args("agreements-arms-caps", &[("caps", arg(caps.join(", ")))]),
    );
    if st.arms != Some(a.id) {
        let b = Button::ghost(&i18n.tr("agreements-arms-denounce"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked()
            || keys::item(
                ui,
                'L',
                format!("agreements.arms.{}", a.id),
                &(k + 1).to_string(),
                b.rect,
            )
        {
            st.arms = Some(a.id);
        }
        return;
    }
    bf_ui_kit::warn(
        ui,
        &i18n.tr_args(
            "agreements-arms-explain",
            &[
                ("cost", arg(money(i18n, value * a.arms_clauses as f64))),
                ("clauses", Arg::Num(a.arms_clauses as f64)),
            ],
        ),
    );
    ui.horizontal(|ui| {
        let yes = Button::danger(&i18n.tr("agreements-arms-yes"))
            .size(ButtonSize::Medium)
            .show(ui);
        if yes.clicked() || keys::single(ui, "agreements.arms.yes", 'Y', yes.rect) {
            out.denounce_arms = Some(a.id);
            st.arms = None;
        }
        let no = Button::ghost(&i18n.tr("agreements-keep"))
            .size(ButtonSize::Medium)
            .show(ui);
        if no.clicked() || keys::single(ui, "agreements.arms.no", 'N', no.rect) {
            st.arms = None;
        }
    });
}

/// "Denunciar…": with notice, one confirmation; without, the breach said and asked again.
fn denounce(
    ui: &mut Ui,
    i18n: &I18n,
    view: &AgreementsView,
    a: &AgreementLine,
    k: usize,
    st: &mut AgreementsUi,
    out: &mut Response,
) {
    if view.pending.contains(&a.id) {
        bf_ui_kit::small(ui, &i18n.tr("agreements-denounce-sent"));
        return;
    }
    if !view.can_denounce {
        Button::ghost(&i18n.tr("agreements-denounce"))
            .size(ButtonSize::Small)
            .enabled(false)
            .show(ui)
            .on_disabled_hover_text(i18n.tr("agreements-denounce-off"));
        return;
    }
    let asked = st.denounce.filter(|(id, _)| *id == a.id);
    let Some((_, last)) = asked else {
        let b = Button::ghost(&i18n.tr("agreements-denounce"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked()
            || keys::item(
                ui,
                'U',
                format!("agreements.denounce.{}", a.id),
                &(k + 1).to_string(),
                b.rect,
            )
        {
            st.denounce = Some((a.id, false));
        }
        return;
    };
    let given: Vec<String> = a
        .given()
        .map(|c| i18n.tr(&format!("clause-{}", c.key)))
        .collect();
    if a.notice_years > 0 {
        // With notice: it ends when the notice runs out, without a breach.
        let year = view_year(view) + i32::from(a.notice_years);
        bf_ui_kit::body(
            ui,
            &i18n.tr_args(
                "agreements-denounce-notice",
                &[
                    ("years", arg(a.notice_years.to_string())),
                    ("year", arg(year.to_string())),
                ],
            ),
        );
    } else if !last {
        bf_ui_kit::warn(
            ui,
            &i18n.tr_args(
                "agreements-denounce-breach",
                &[(
                    "clauses",
                    arg(if given.is_empty() {
                        i18n.tr("agreements-denounce-nothing-given")
                    } else {
                        given.join(", ")
                    }),
                )],
            ),
        );
    } else {
        bf_ui_kit::warn(ui, &i18n.tr("agreements-denounce-breach-last"));
    }
    ui.horizontal(|ui| {
        let (label, final_step) = if a.notice_years > 0 {
            (i18n.tr("agreements-denounce-yes"), true)
        } else if !last {
            (i18n.tr("agreements-denounce-breach-next"), false)
        } else {
            (i18n.tr("agreements-denounce-breach-yes"), true)
        };
        let yes = Button::danger(&label).size(ButtonSize::Medium).show(ui);
        if yes.clicked() || keys::single(ui, "agreements.denounce.yes", 'Y', yes.rect) {
            if final_step {
                out.denounce = Some(a.id);
                st.denounce = None;
            } else {
                st.denounce = Some((a.id, true));
            }
        }
        let no = Button::ghost(&i18n.tr("agreements-keep"))
            .size(ButtonSize::Medium)
            .show(ui);
        if no.clicked() || keys::single(ui, "agreements.denounce.no", 'N', no.rect) {
            st.denounce = None;
        }
    });
}

/// The year the view was read in.
fn view_year(view: &AgreementsView) -> i32 {
    view.signature.5.0
}
