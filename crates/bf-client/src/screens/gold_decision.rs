//! The Agendas' decision on the gold standard (slice 5): adhere (at the prewar parity or the
//! day's rate), leave (to float or behind exchange control), or hand the regime back to the
//! historical rule. Each choice says what it would mean this week (`gold::preview`): the interest
//! rate today and after, the cover it would give against the legal cover and the floor, and the
//! parity where it is not the one of today, with how far it sits from the market. A choice the rule
//! refuses shows disabled with why. Two steps, with a restore point before.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::gold::{GoldChoice, Refusal, Regime};
use bf_ui_kit::tokens::{color, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::budget::pct;
use super::gold::{choice_key, regime_key};
use crate::gold_view::{CHOICES, GoldView, Preview};
use crate::keys;
use crate::waiting;

/// The decision's state: the choice waiting for its confirmation (`None` inside: back to the
/// rule).
#[derive(Clone, Debug, Default)]
pub struct GoldUi {
    pub confirm: Option<Option<GoldChoice>>,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// The label of the Agendas' button.
pub fn open_label(i18n: &I18n, g: &GoldView) -> String {
    i18n.tr(if g.regime == Regime::Gold {
        "gold-decision-open-leave"
    } else {
        "gold-decision-open-join"
    })
}

/// The choices that change something from `regime`.
fn offered(regime: Regime) -> Vec<GoldChoice> {
    CHOICES
        .iter()
        .copied()
        .filter(|c| match regime {
            Regime::Gold => matches!(c, GoldChoice::Float | GoldChoice::Control),
            Regime::Float => !matches!(c, GoldChoice::Float),
            Regime::Control => !matches!(c, GoldChoice::Control),
        })
        .collect()
}

/// The interest rate today and with the choice.
fn rate_line(i18n: &I18n, g: &GoldView, p: &Preview) -> String {
    let written = |x: f64| pct(i18n, x, 1);
    let (now, next) = (written(g.rate), written(g.rate_with(p)));
    let id = if g.rate_fixed {
        "gold-decision-rate-fixed"
    } else if now == next {
        "gold-decision-rate-same"
    } else {
        "gold-decision-rate"
    };
    i18n.tr_args(id, &[("now", arg(now)), ("next", arg(next))])
}

/// The parity of a choice and how far it sets the currency from the market; `None` where it is
/// the rate of today. The rate counts what the reference unit costs, so the currency is worth
/// its inverse: a third of the rate is three times the value. `gold::Preview::gap` is the fall of
/// the rate, another number.
fn parity_line(i18n: &I18n, today: f64, parity: f64) -> Option<String> {
    if parity <= 0.0 || (parity - today).abs() < 0.05 {
        return None;
    }
    let above = today / parity - 1.0;
    let id = if above >= 0.0 {
        "gold-decision-parity-above"
    } else {
        "gold-decision-parity-below"
    };
    Some(i18n.tr_args(
        id,
        &[
            ("parity", arg(i18n.decimal(parity, 1))),
            ("gap", arg(pct(i18n, above.abs() * 100.0, 0))),
        ],
    ))
}

/// What a choice would give; `rate`: with its own interest rate, not the same in all of them.
fn preview_lines(
    i18n: &I18n,
    g: &GoldView,
    c: GoldChoice,
    p: &Preview,
    rate: bool,
) -> Vec<(String, egui::Color32)> {
    let pc = |x: f64| pct(i18n, x * 100.0, 0);
    let mut out = Vec::new();
    if rate {
        out.push((rate_line(i18n, g, p), color::TEXT));
    }
    // The one of today is written once, above the choices.
    if let Some(line) = parity_line(i18n, g.today, p.parity) {
        out.push((line, color::TEXT_MUTED));
    }
    if matches!(c, GoldChoice::Prewar | GoldChoice::Market) {
        let slack = (p.cover - p.legal) * 100.0;
        let tone = if p.cover >= p.legal {
            color::POSITIVE
        } else if p.cover >= p.floor {
            color::ACCENT
        } else {
            color::DANGER
        };
        out.push((
            i18n.tr_args(
                "gold-decision-cover",
                &[
                    ("cover", arg(pc(p.cover))),
                    ("legal", arg(pc(p.legal))),
                    ("floor", arg(pc(p.floor))),
                    (
                        "margin",
                        arg(i18n.tr_args(
                            if slack >= 0.0 {
                                "gold-margin-over"
                            } else {
                                "gold-margin-short"
                            },
                            &[("value", arg(super::gold::points_text(i18n, slack.abs())))],
                        )),
                    ),
                ],
            ),
            tone,
        ));
        if p.defense > 0.0 && !g.rate_fixed {
            out.push((
                i18n.tr_args(
                    "gold-decision-defense",
                    &[("points", arg(super::gold::points_text(i18n, p.defense)))],
                ),
                color::DANGER,
            ));
        }
    }
    out.push((
        i18n.tr(&format!("{}-means", choice_key(c))),
        color::TEXT_MUTED,
    ));
    out
}

fn plain(ui: &mut Ui, line: &str, tone: egui::Color32) {
    let font = bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::SMALL);
    let text = egui::RichText::new(line).font(font).color(tone);
    ui.add(egui::Label::new(text).wrap());
}

/// Draws the decision; `Some(choice)` once confirmed (`Some(None)`: back to the rule).
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    g: &GoldView,
    state: &mut GoldUi,
) -> Option<Option<GoldChoice>> {
    let mut out = None;
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "gold-decision-now",
            &[
                ("regime", arg(i18n.tr(regime_key(g.regime)))),
                ("by", arg(i18n.tr(super::gold::by_key(g.chosen, g.folders)))),
            ],
        ),
    );
    if let Some(c) = g.pending {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args("gold-pending", &[("choice", arg(i18n.tr(choice_key(c))))]),
        );
    }
    let today = if g.regime == Regime::Float {
        "gold-decision-float-today"
    } else {
        "gold-decision-parity-today"
    };
    let parity = [("parity", arg(i18n.decimal(g.today, 1)))];
    bf_ui_kit::small(ui, &i18n.tr_args(today, &parity));
    let given = waiting::given(ui.ctx(), waiting::Order::GoldStandard);
    if !given.is_empty() {
        state.confirm = None;
        for d in &given {
            if let bf_sim::game::GameCommand::SetGoldStandard { choice, .. } = d.command {
                let what = match choice {
                    Some(c) => format!("{}-title", choice_key(c)),
                    None if g.folders => "gold-choice-folder-title".to_owned(),
                    None => "gold-choice-rule-title".to_owned(),
                };
                waiting::row(ui, i18n, "gold", d, &i18n.tr(&what));
            }
        }
        return None;
    }
    waiting::from_line(ui, i18n, waiting::Order::GoldStandard);
    let of = |c: &GoldChoice| CHOICES.iter().position(|x| x == c).unwrap_or(0);
    // The interest rate is written once, above the choices, where they all give the same.
    let mut rates: Vec<String> = (offered(g.regime).iter())
        .filter_map(|c| g.choices.get(of(c))?.as_ref().ok())
        .map(|p| rate_line(i18n, g, p))
        .collect();
    rates.dedup();
    let one = rates.len() == 1;
    if one {
        plain(ui, &rates[0], color::TEXT);
    }
    bf_ui_kit::gap(ui, space::SM);
    let width = ui.available_width();
    for (k, c) in offered(g.regime).into_iter().enumerate() {
        let preview = g.choices.get(of(&c)).copied();
        ui.group(|ui| {
            ui.set_width(width - space::LG);
            let title = i18n.tr(&format!("{}-title", choice_key(c)));
            match preview {
                Some(Ok(p)) => {
                    let pick = Button::secondary(&title).size(ButtonSize::Small).show(ui);
                    if pick.clicked()
                        || keys::item(
                            ui,
                            'U',
                            format!("journal.gold.{k}"),
                            &(k + 1).to_string(),
                            pick.rect,
                        )
                    {
                        state.confirm = Some(Some(c));
                    }
                    for (line, tone) in preview_lines(i18n, g, c, &p, !one) {
                        plain(ui, &line, tone);
                    }
                }
                Some(Err(Refusal::NoPrewarParity)) | None => {
                    Button::secondary(&title)
                        .size(ButtonSize::Small)
                        .enabled(false)
                        .show(ui);
                    bf_ui_kit::small(ui, &i18n.tr("gold-decision-no-prewar"));
                }
            }
        });
    }
    if g.chosen {
        let back = Button::ghost(&i18n.tr(if g.folders {
            "gold-choice-folder-title"
        } else {
            "gold-choice-rule-title"
        }))
        .size(ButtonSize::Small)
        .show(ui);
        if back.clicked() || keys::single(ui, "journal.gold.rule", 'R', back.rect) {
            state.confirm = Some(None);
        }
        bf_ui_kit::small(
            ui,
            &i18n.tr(if g.folders {
                "gold-choice-folder-means"
            } else {
                "gold-choice-rule-means"
            }),
        );
    }
    // The second step: what changes, then confirm or keep.
    if let Some(choice) = state.confirm {
        bf_ui_kit::gap(ui, space::SM);
        let key = match choice {
            Some(c) => format!("{}-confirm", choice_key(c)),
            None if g.folders => "gold-choice-folder-confirm".to_owned(),
            None => "gold-choice-rule-confirm".to_owned(),
        };
        ui.add(
            egui::Label::new(
                egui::RichText::new(i18n.tr(&key))
                    .font(bf_ui_kit::theme::sans(bf_ui_kit::tokens::size::SMALL))
                    .color(color::DANGER),
            )
            .wrap(),
        );
        ui.horizontal(|ui| {
            let yes = Button::danger(&i18n.tr("gold-decision-confirm"))
                .size(ButtonSize::Small)
                .show(ui);
            if yes.clicked() || keys::single(ui, "journal.gold.yes", 'Y', yes.rect) {
                out = Some(choice);
                state.confirm = None;
            }
            let no = Button::ghost(&i18n.tr("forces-keep"))
                .size(ButtonSize::Small)
                .show(ui);
            if no.clicked() || keys::single(ui, "journal.gold.no", 'N', no.rect) {
                state.confirm = None;
            }
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Brazil's prewar parity, 33.7 against 100 today: the currency would be worth 2.97 times
    /// what it is, 197 % above the market. The fall of the rate, 66.3 %, is not that number.
    #[test]
    fn a_parity_says_how_much_more_the_currency_is_worth() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n");
        for locale in [bf_i18n::Locale::En, bf_i18n::Locale::PtBr] {
            let i18n = I18n::load(&root, locale).expect("texts");
            let line = |today, parity| parity_line(&i18n, today, parity);
            let (strong, weak) = match locale {
                bf_i18n::Locale::PtBr => ("acima", "abaixo"),
                _ => ("above", "below"),
            };
            let up = line(100.0, 33.7).expect("not the rate of today");
            assert!(up.contains("197") && up.contains(strong), "{up}");
            assert!(!up.contains("66"), "{up}");
            let down = line(100.0, 125.0).expect("not the rate of today");
            assert!(down.contains("20") && down.contains(weak), "{down}");
            assert_eq!(line(100.0, 100.0), None);
            assert_eq!(line(100.0, 0.0), None);
        }
    }
}
