//! The Agendas' decision on the exchange regime: the one of today first and marked, the others
//! beside it, over the same rows (what it gains, what it costs, the currency's worth, the interest
//! rate, the reserves, the treasury's money, capital). Gold is one regime, and its price, the
//! day's or the one before the war, a choice inside it. What a choice means is `gold::preview`,
//! with this week's reserves and prices. Two steps, with a restore point before.

use bf_i18n::{Arg, I18n};
use bf_sim::econ::gold::{GoldChoice, Posture, Refusal, Regime};
use bf_ui_kit::sides::{Pick, Side, SideCell, SideRow, sides};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;

use super::budget::pct;
use super::gold::regime_key;
use crate::gold_view::{CHOICES, GoldView, Preview};
use crate::keys;
use crate::waiting;

/// The decision's state: the choice waiting for its confirmation (`None` inside: back to whom
/// decides without the government).
#[derive(Clone, Debug, Default)]
pub struct GoldUi {
    pub confirm: Option<Option<GoldChoice>>,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// The label of the Agendas' button.
pub fn open_label(i18n: &I18n, _: &GoldView) -> String {
    i18n.tr("gold-decision-open")
}

/// The regimes, today's first.
fn order(today: Regime) -> Vec<Regime> {
    let all = [Regime::Float, Regime::Gold, Regime::Control];
    let mut out = vec![today];
    out.extend(all.into_iter().filter(|r| *r != today));
    out
}

fn regime_of(c: GoldChoice) -> Regime {
    match c {
        GoldChoice::Prewar | GoldChoice::Market | GoldChoice::Devalue => Regime::Gold,
        GoldChoice::Float => Regime::Float,
        GoldChoice::Control => Regime::Control,
    }
}

fn preview(g: &GoldView, c: GoldChoice) -> Option<Result<Preview, Refusal>> {
    g.choices
        .get(CHOICES.iter().position(|x| *x == c)?)
        .copied()
}

/// The name of a choice as the head of its column or the foot of the sheet says it.
fn named(i18n: &I18n, g: &GoldView, c: Option<GoldChoice>) -> String {
    i18n.tr(match c {
        Some(GoldChoice::Prewar) => "regime-pick-prewar",
        Some(GoldChoice::Market) => "regime-pick-market",
        Some(GoldChoice::Float) => regime_key(Regime::Float),
        Some(GoldChoice::Control) => regime_key(Regime::Control),
        Some(GoldChoice::Devalue) => "gold-posture-devalue",
        None if g.folders => "regime-back-folder",
        None => "regime-back-bank",
    })
}

/// What a column stands on: the regime in force as it is, or a choice as it would be.
#[derive(Clone, Copy)]
struct Stand {
    regime: Regime,
    now: bool,
    rate: f64,
    cover: f64,
    /// What the currency is worth, 1 in 1925, and against today's.
    worth: f64,
    times: f64,
}

impl Stand {
    fn of(g: &GoldView, regime: Regime, picked: Option<GoldChoice>) -> Option<Self> {
        let now = regime == g.regime;
        let choice = match regime {
            Regime::Float => GoldChoice::Float,
            Regime::Control => GoldChoice::Control,
            Regime::Gold => picked
                .filter(|c| regime_of(*c) == Regime::Gold)
                .unwrap_or(GoldChoice::Market),
        };
        let today = GoldView::worth(g.today);
        if now {
            return Some(Self {
                regime,
                now,
                rate: g.rate,
                cover: g.cover,
                worth: today,
                times: 1.0,
            });
        }
        let p = preview(g, choice)?.ok()?;
        let worth = GoldView::worth(p.parity);
        Some(Self {
            regime,
            now,
            rate: g.rate_with(&p),
            cover: p.cover,
            worth,
            times: if today > 0.0 { worth / today } else { 1.0 },
        })
    }

    fn gold(&self) -> bool {
        self.regime == Regime::Gold
    }

    /// On gold with less than the least the country may have and stay.
    fn falls(&self, g: &GoldView) -> bool {
        self.gold() && self.cover < g.floor
    }
}

/// Weeks left before the country leaves gold, below the floor.
fn weeks_left(g: &GoldView, s: &Stand) -> u16 {
    if s.now {
        g.exit_weeks.saturating_sub(g.weeks_floor)
    } else {
        g.exit_weeks
    }
}

/// What a cover below the floor ends in, short; by what the government told the bank to do there.
fn end_short(i18n: &I18n, g: &GoldView, s: &Stand) -> String {
    let weeks = [("weeks", Arg::Num(f64::from(weeks_left(g, s))))];
    match g.posture {
        Posture::Rule => i18n.tr_args("regime-ends", &weeks),
        Posture::Defend => i18n.tr("regime-ends-defend"),
        Posture::Devalue => i18n.tr_args("regime-ends-devalue", &weeks),
    }
}

/// "1,0 % → ≈ 5,7 %", or one number where it stays.
fn rate_text(i18n: &I18n, g: &GoldView, s: &Stand) -> String {
    let (now, next) = (pct(i18n, g.rate, 1), pct(i18n, s.rate, 1));
    if s.now || now == next {
        now
    } else {
        i18n.tr_args("regime-rate", &[("now", arg(now)), ("next", arg(next))])
    }
}

fn worth_cell(i18n: &I18n, s: &Stand) -> SideCell {
    let id = match s.regime {
        Regime::Float => "regime-worth-float",
        Regime::Gold => "regime-worth-gold",
        Regime::Control => "regime-worth-control",
    };
    let worth = pct(i18n, s.worth * 100.0, 0);
    let mut text = i18n.tr_args(id, &[("worth", arg(worth))]);
    if (s.times - 1.0).abs() >= 0.05 {
        let times = [("times", arg(i18n.decimal(s.times, 1)))];
        text = format!("{text} · {}", i18n.tr_args("regime-worth-times", &times));
    }
    SideCell::new(text).tip(i18n.tr(&format!("{}-tip", regime_key(s.regime))))
}

fn cover_cell(i18n: &I18n, g: &GoldView, s: &Stand) -> SideCell {
    let id = if !s.gold() {
        match s.regime {
            Regime::Float => "regime-cover-float",
            _ => "regime-cover-control",
        }
    } else if s.cover < g.floor {
        "regime-cover-floor"
    } else if s.cover < g.legal {
        "regime-cover-legal"
    } else {
        "regime-cover-room"
    };
    let cover = pct(i18n, s.cover * 100.0, 1);
    SideCell::new(i18n.tr_args(id, &[("cover", arg(cover))]))
        .tip(i18n.tr("gold-cover-tip"))
        .alarm(s.falls(g))
}

fn money_cell(i18n: &I18n, g: &GoldView, s: &Stand) -> SideCell {
    SideCell::new(i18n.tr(if s.gold() && s.cover < g.legal {
        "regime-money-stopped"
    } else if g.lends {
        "regime-money-lends"
    } else {
        "regime-money-apart"
    }))
}

fn capital_cell(i18n: &I18n, g: &GoldView, s: &Stand) -> SideCell {
    SideCell::new(i18n.tr(match s.regime {
        Regime::Float => "regime-capital-float",
        Regime::Control => "regime-capital-control",
        Regime::Gold if s.falls(g) => "regime-capital-flees",
        Regime::Gold if g.flees(s.cover) => "regime-capital-leaves",
        Regime::Gold => "regime-capital-gold",
    }))
}

fn gain(s: &Stand) -> &'static str {
    match s.regime {
        Regime::Float => "regime-gain-float",
        Regime::Gold => "regime-gain-gold",
        Regime::Control => "regime-gain-control",
    }
}

fn cost(g: &GoldView, s: &Stand) -> &'static str {
    match s.regime {
        Regime::Float => "regime-cost-float",
        Regime::Gold if s.cover >= g.legal => "regime-cost-gold",
        Regime::Gold if g.rate_fixed => "regime-cost-gold-stopped",
        Regime::Gold => "regime-cost-gold-short",
        Regime::Control => "regime-cost-control",
    }
}

fn rows(i18n: &I18n, g: &GoldView, stands: &[Stand]) -> Vec<SideRow> {
    let row = |key: &str, tip: bool, cell: &dyn Fn(&Stand) -> SideCell| SideRow {
        name: i18n.tr(key),
        tip: if tip {
            i18n.tr(&format!("{key}-tip"))
        } else {
            String::new()
        },
        cells: stands.iter().map(cell).collect(),
    };
    vec![
        row("regime-row-gain", false, &|s| {
            SideCell::new(i18n.tr(gain(s)))
        }),
        row("regime-row-cost", false, &|s| {
            SideCell::new(i18n.tr(cost(g, s)))
        }),
        row("regime-row-worth", true, &|s| worth_cell(i18n, s)),
        row("regime-row-rate", true, &|s| {
            SideCell::new(rate_text(i18n, g, s)).strong()
        }),
        row("regime-row-cover", true, &|s| cover_cell(i18n, g, s)),
        row("regime-row-money", true, &|s| money_cell(i18n, g, s)),
        row("regime-row-capital", true, &|s| capital_cell(i18n, g, s)),
    ]
}

/// What the choice waiting for its confirmation brings, or what sets the regimes apart.
fn result(i18n: &I18n, g: &GoldView, picked: Option<GoldChoice>, stands: &[Stand]) -> String {
    let Some(s) = picked.and_then(|c| stands.iter().find(|s| s.regime == regime_of(c))) else {
        return i18n.tr("regime-result-none");
    };
    let pc = |x: f64, d: usize| arg(pct(i18n, x * 100.0, d));
    if !s.gold() {
        return i18n.tr(if s.regime == Regime::Control {
            "gold-choice-control-means"
        } else {
            "gold-choice-float-means"
        });
    }
    let mut out = Vec::new();
    if s.times >= 1.05 || s.times <= 0.95 {
        out.push(i18n.tr_args(
            if s.times > 1.0 {
                "regime-result-dearer"
            } else {
                "regime-result-cheaper"
            },
            &[
                ("times", arg(i18n.decimal(s.times, 1))),
                ("cover", pc(s.cover, 1)),
            ],
        ));
    }
    if s.falls(g) {
        let args = [
            ("cover", pc(s.cover, 1)),
            ("floor", pc(g.floor, 1)),
            ("weeks", Arg::Num(f64::from(g.exit_weeks))),
            ("debt", pc(g.control_debt, 0)),
            ("share", pc(g.devaluation, 0)),
        ];
        out.push(i18n.tr_args(
            match g.posture {
                Posture::Rule => "regime-result-falls",
                Posture::Defend => "regime-result-falls-defend",
                Posture::Devalue => "regime-result-falls-devalue",
            },
            &args,
        ));
    } else if s.cover < g.legal {
        out.push(i18n.tr_args(
            "regime-result-short",
            &[
                ("cover", pc(s.cover, 1)),
                ("legal", pc(g.legal, 1)),
                ("weeks", Arg::Num(f64::from(g.withdraw_weeks))),
            ],
        ));
    } else {
        out.push(i18n.tr_args(
            "regime-result-room",
            &[("cover", pc(s.cover, 1)), ("legal", pc(g.legal, 1))],
        ));
    }
    out.join(" ")
}

/// A choice in the head of its column; clicked, or its key typed, it waits for confirmation.
fn pick(ui: &mut Ui, k: usize, state: &mut GoldUi, c: GoldChoice, p: Pick<'_>) {
    let open = p.closed.is_empty();
    let r = p.show(ui);
    let key = format!("journal.gold.{k}");
    if open && (r.clicked() || keys::item(ui, 'U', key, &(k + 1).to_string(), r.rect)) {
        state.confirm = Some(Some(c));
    }
}

/// The top of a column: the regime's name and, where it is not in force, what to pick.
fn head(ui: &mut Ui, i18n: &I18n, g: &GoldView, regime: Regime, state: &mut GoldUi, ordered: bool) {
    let name = i18n.tr(regime_key(regime));
    if regime == g.regime {
        bf_ui_kit::heading(ui, &i18n.tr_args("regime-today", &[("regime", arg(name))]));
        return;
    }
    bf_ui_kit::heading(ui, &name);
    if ordered {
        return;
    }
    let confirmed = state.confirm;
    let on = |c| confirmed == Some(Some(c));
    match regime {
        Regime::Gold => {
            for (k, c, name) in [
                (0, GoldChoice::Market, "regime-price-market"),
                (1, GoldChoice::Prewar, "regime-price-prewar"),
            ] {
                let stand = Stand::of(g, regime, Some(c));
                let open = matches!(preview(g, c), Some(Ok(_)));
                let closed = if open {
                    String::new()
                } else {
                    i18n.tr("gold-decision-no-prewar")
                };
                let falls = stand.is_some_and(|s| s.falls(g));
                let line = stand.map_or_else(String::new, |s| {
                    if falls {
                        end_short(i18n, g, &s)
                    } else {
                        let rate = rate_text(i18n, g, &s);
                        i18n.tr_args("regime-price-rate", &[("rate", arg(rate))])
                    }
                });
                let p = Pick {
                    name: &i18n.tr(name),
                    line: &line,
                    alarm: falls,
                    on: on(c),
                    closed: &closed,
                };
                pick(ui, k, state, c, p);
                bf_ui_kit::gap(ui, space::XS);
            }
        }
        Regime::Float | Regime::Control => {
            let (k, c) = if regime == Regime::Float {
                (2, GoldChoice::Float)
            } else {
                (3, GoldChoice::Control)
            };
            let p = Pick {
                name: &i18n.tr("regime-choose"),
                line: "",
                alarm: false,
                on: on(c),
                closed: "",
            };
            pick(ui, k, state, c, p);
        }
    }
}

/// Who decides the regime and, where the government took it, the way to hand it back.
fn holder(ui: &mut Ui, i18n: &I18n, g: &GoldView, state: &mut GoldUi, ordered: bool) {
    if !g.chosen {
        bf_ui_kit::small(
            ui,
            &i18n.tr(if g.folders {
                "regime-by-folder"
            } else {
                "regime-by-bank"
            }),
        );
        return;
    }
    bf_ui_kit::small(ui, &i18n.tr("regime-by-government"));
    if ordered {
        return;
    }
    let back = Button::secondary(&named(i18n, g, None))
        .size(ButtonSize::Small)
        .show(ui);
    if back.clicked() || keys::single(ui, "journal.gold.rule", 'R', back.rect) {
        state.confirm = Some(None);
    }
    back.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr(if g.folders {
        "gold-choice-folder-means"
    } else {
        "gold-choice-rule-means"
    })));
}

/// The orders given that wait for their day; whether there is one.
fn given(ui: &mut Ui, i18n: &I18n, g: &GoldView) -> bool {
    let given = waiting::given(ui.ctx(), waiting::Order::GoldStandard);
    for d in &given {
        if let bf_sim::game::GameCommand::SetGoldStandard { choice, .. } = d.command {
            waiting::row(ui, i18n, "gold", d, &named(i18n, g, choice));
        }
    }
    !given.is_empty()
}

/// Draws the decision; `Some(choice)` once confirmed (`Some(None)`: handed back).
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    g: &GoldView,
    state: &mut GoldUi,
) -> Option<Option<GoldChoice>> {
    let mut out = None;
    let regime = i18n.tr(regime_key(g.regime));
    bf_ui_kit::heading(
        ui,
        &i18n.tr_args("regime-as-today", &[("regime", arg(regime))]),
    );
    bf_ui_kit::body(ui, &i18n.tr(&format!("{}-is", regime_key(g.regime))));
    let picked = state.confirm.flatten();
    let stands: Vec<Stand> = (order(g.regime).into_iter())
        .filter_map(|r| Stand::of(g, r, picked))
        .collect();
    if let Some(s) = stands.first().filter(|s| s.falls(g)) {
        bf_ui_kit::warn(ui, &end_short(i18n, g, s));
    }
    let ordered = given(ui, i18n, g);
    if ordered {
        state.confirm = None;
    } else {
        waiting::from_line(ui, i18n, waiting::Order::GoldStandard);
        if let Some(c) = g.pending {
            let choice = named(i18n, g, Some(c));
            bf_ui_kit::small(
                ui,
                &i18n.tr_args("gold-pending", &[("choice", arg(choice))]),
            );
        }
    }
    bf_ui_kit::gap(ui, space::SM);
    ui.horizontal_wrapped(|ui| holder(ui, i18n, g, state, ordered));
    bf_ui_kit::gap(ui, space::XS);
    let columns: Vec<Side> = (stands.iter())
        .map(|s| Side {
            now: s.now,
            picked: picked.is_some_and(|c| regime_of(c) == s.regime),
        })
        .collect();
    let rows = rows(i18n, g, &stands);
    sides(
        ui,
        &columns,
        |ui, k| head(ui, i18n, g, stands[k].regime, state, ordered),
        &rows,
    );
    let limits = [
        ("legal", arg(pct(i18n, g.legal * 100.0, 1))),
        ("floor", arg(pct(i18n, g.floor * 100.0, 1))),
    ];
    bf_ui_kit::small(ui, &i18n.tr_args("regime-limits", &limits));
    if ordered {
        return None;
    }
    bf_ui_kit::gap(ui, space::SM);
    // The second step: what changes, then confirm or cancel.
    let Some(choice) = state.confirm else {
        bf_ui_kit::body(ui, &result(i18n, g, None, &stands));
        return None;
    };
    // Picked in this frame, the columns above were still read without it.
    let stands: Vec<Stand> = (order(g.regime).into_iter())
        .filter_map(|r| Stand::of(g, r, choice))
        .collect();
    let falls = choice
        .is_some_and(|c| (stands.iter()).any(|s| s.regime == regime_of(c) && !s.now && s.falls(g)));
    let text = match choice {
        Some(_) => result(i18n, g, choice, &stands),
        None => i18n.tr(if g.folders {
            "gold-choice-folder-means"
        } else {
            "gold-choice-rule-means"
        }),
    };
    if falls {
        bf_ui_kit::warn(ui, &text);
    } else {
        bf_ui_kit::body(ui, &text);
    }
    bf_ui_kit::gap(ui, space::SM);
    let what = named(i18n, g, choice);
    bf_ui_kit::body(
        ui,
        &i18n.tr_args("regime-to-confirm", &[("choice", arg(what))]),
    );
    bf_ui_kit::small(ui, &i18n.tr("regime-when"));
    ui.horizontal(|ui| {
        let words = i18n.tr("gold-decision-confirm");
        // The fill is for a choice that stands: one that ends in leaving gold does not call.
        let yes = if falls {
            Button::secondary(&words)
        } else {
            Button::primary(&words)
        };
        let yes = yes.size(ButtonSize::Small).show(ui);
        if yes.clicked() || keys::single(ui, "journal.gold.yes", 'Y', yes.rect) {
            out = Some(choice);
            state.confirm = None;
        }
        let no = Button::ghost(&i18n.tr("regime-cancel"))
            .size(ButtonSize::Small)
            .show(ui);
        if no.clicked() || keys::single(ui, "journal.gold.no", 'N', no.rect) {
            state.confirm = None;
        }
    });
    out
}
