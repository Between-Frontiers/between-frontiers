//! The agreement as two sheets of paper: what each side gives, a clause a line, with what the line
//! weighs on the other side's account. Above them the likely answer, the scale and what binds both;
//! below, the clauses to put on the table and the button that sends it. Nothing here moves when a
//! drawer is changed or a list opens: what opens, opens over the rest.
//!
//! A clause goes to the side whose sheet is active with a click, or to either by the pointer; while
//! it is carried, the answer shown is the one the drop would bring. [`super::treaty_table`] holds
//! the draft and what is done to it.

use std::collections::BTreeSet;

use bf_i18n::{Arg, I18n};
use bf_sim::empty_clause::Empty;
use bf_sim::loan::Barred;
use bf_sim::treaty::{Clause, ClauseCatalogue, ClauseKind, LimitUnit, Proposal, ValueTerm};
use bf_sim::war::will::Stance;
use bf_ui_kit::theme::{sans, sans_medium, sans_semibold, stamp, typed, typed_bold};
use bf_ui_kit::tokens::{color, control, dossier, size, space};
use bf_ui_kit::{Button, ButtonSize, Icon, paint_icon};
use egui::{
    Align, Align2, Color32, CursorIcon, DragAndDrop, FontId, Layout, Popup, PopupCloseBehavior,
    Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2,
};
use laplace_schelling::Fixed;

use super::budget::pct;
use super::list_tools::{self, ListTools};
use super::map_pick::{Purpose, Request};
use super::treaty_meter;
use super::treaty_table::{
    Carried, DRAFTABLE, Drawer, Edit, TERMS, TableUi, a_gives, arg, at_sight_tip, f, may_swap,
    mutual, named_states, nothing, param_name, param_typed, revision_lines, standing, states_of,
    years,
};
use crate::flags::Flags;
use crate::keys;
use crate::text::{country_name, date_long, money, money_short, pct_read, state_name};
use crate::treaty_view::{Bar, ClauseNote, KeptLand, Likely, Weighed, Will};
use crate::world::World;

/// What the sheets are drawn from.
pub(super) struct Cast<'a> {
    pub i18n: &'a I18n,
    pub world: Option<&'a World>,
    pub flags: Option<&'a Flags>,
    pub cat: &'a ClauseCatalogue,
    pub me: &'a str,
    pub other: &'a str,
    pub my_gdp: f64,
    pub other_gdp: f64,
    /// The last account that came back for this other side, of this draft or of the one before.
    pub weighed: Option<&'a Weighed>,
    /// The draft answers a proposal received.
    pub countering: bool,
    /// The customs union of the draft took a tariff clause out of it.
    pub dropped: bool,
    /// Of the negotiation, from 1; the third is the last.
    pub round: u8,
    pub deadline_weeks: u16,
}

/// What the player asked of the whole draft.
pub(super) enum Ask {
    Send,
    DropCounter,
    /// Put on the table what the other side would sign.
    TakeCounter,
    /// The draft is the proposal received, unchanged: sign it instead of sending it back.
    AcceptAsIs,
}

/// Rounds of a negotiation: at the last there is no counterproposal.
const ROUNDS: u8 = 3;

const OUTCOME_H: f32 = 62.0;
const DETAIL_H: f32 = 84.0;
const BAND_H: f32 = 36.0;
const FOOT_H: f32 = 46.0;
/// The states of the proposal, all by name, over the foot: more than these lines scroll.
const NAMED_LINES: f32 = 3.0;
const STRIP_H: f32 = 20.0;
/// The folder under the row of slips.
const TRAY_FOOT: f32 = 6.0;
const VALUE_W: f32 = 96.0;
const ACCOUNT_W: f32 = 116.0;
/// "round 1 of 3" and what parts it from the answer.
const ROUND_W: f32 = 116.0;
/// How long a clause that has just come in stays lit, in seconds.
const FLASH: f64 = 1.2;
/// The clauses that bind both sides whoever gives them: they have a line of their own.
const BOTH: [&str; 2] = ["customs_union", "monetary_union"];

/// The measures that change with the room.
#[derive(Clone, Copy)]
struct Dim {
    /// The clauses to pick stand beside the sheets instead of under them.
    beside: bool,
    head: f32,
    line: f32,
    tabs: f32,
    chip: f32,
    rail: f32,
}

impl Dim {
    fn of(area: egui::Vec2) -> Self {
        if area.x >= 1300.0 && area.y >= 620.0 {
            Self {
                beside: true,
                head: 40.0,
                line: 40.0,
                tabs: 36.0,
                chip: 44.0,
                rail: 560.0,
            }
        } else {
            Self {
                beside: false,
                head: 32.0,
                line: 29.0,
                tabs: 38.0,
                chip: 39.0,
                rail: (area.x * 0.28).clamp(160.0, 350.0),
            }
        }
    }

    /// The least height that leaves two lines on each sheet.
    fn least(self, detail: bool, named: f32, stake: f32) -> f32 {
        let fixed =
            OUTCOME_H + BAND_H + self.head + 2.0 * self.line + named + FOOT_H + 3.0 * space::SM;
        let tray = if self.beside {
            0.0
        } else {
            self.tabs + self.chip + TRAY_FOOT + space::SM
        };
        fixed + tray + stake + if detail { DETAIL_H } else { 0.0 }
    }
}

/// How the outcome reads at a glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// Nothing on the table, or the account still being made.
    Write,
    /// It signs, and the player gains too.
    Good,
    /// It signs, and nothing says the player gains.
    Signs,
    /// It signs, and the player gives without receiving.
    Care,
    Counter,
    No,
}

impl Mark {
    fn icon(self) -> Icon {
        match self {
            Mark::Write => Icon::Sheet,
            Mark::Good | Mark::Signs => Icon::Check,
            Mark::Care => Icon::Alert,
            Mark::Counter => Icon::Swap,
            Mark::No => Icon::Forbid,
        }
    }

    fn ink(self) -> Color32 {
        match self {
            Mark::Write | Mark::Signs | Mark::Care => color::TEXT_MUTED,
            Mark::Good => color::POSITIVE,
            Mark::Counter => color::ACCENT,
            Mark::No => color::DANGER,
        }
    }
}

/// What a button of the outcome does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Act {
    Open(usize),
    Remove(usize),
    ToDebt(usize, Fixed),
    /// The clause gives way to the two recognising each other.
    Recognise(usize),
    /// The debt takes this yearly rate, a fraction.
    Rate(usize, Fixed),
    /// The agreement lasts this long, past the one it extends.
    Extend(Option<u16>),
    /// The agreement in force that already does it.
    Agreement(u32),
}

/// The answer the other side would give, said, and what undoes what stops it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Outcome {
    pub mark: Mark,
    pub title: String,
    pub line: String,
    pub tip: Option<String>,
    pub acts: Vec<(String, Act)>,
}

fn says(i18n: &I18n, key: &str, args: &[(&str, String)]) -> String {
    let args: Vec<(&str, Arg)> = args.iter().map(|(k, v)| (*k, arg(v.clone()))).collect();
    i18n.tr_args(key, &args)
}

fn signed(i18n: &I18n, x: f64) -> String {
    let sign = if x > 0.0 {
        "+"
    } else if x < 0.0 {
        "−"
    } else {
        ""
    };
    format!("{sign}{}", money_short(i18n, x.abs()))
}

/// Whether the player receives nothing on `p`.
fn for_nothing(p: &Proposal) -> bool {
    p.clauses
        .iter()
        .all(|c| a_gives(p, c) && !BOTH.contains(&c.kind.key()))
}

/// Reads the outcome of the weighed draft: what stops the player from sending it first, then what
/// the other side refuses whatever its balance, then the answer the simulation would give.
pub(super) fn outcome(
    i18n: &I18n,
    world: Option<&World>,
    w: &Weighed,
    me: &str,
    round: u8,
    countering: bool,
) -> Outcome {
    let p = &w.proposal;
    let other = country_name(i18n, &w.other);
    let country = |key: &str| says(i18n, key, &[("country", other.clone())]);
    let plain = |mark, title: String, line: String| Outcome {
        mark,
        title,
        line,
        tip: None,
        acts: Vec::new(),
    };
    if p.clauses.is_empty() {
        return plain(Mark::Write, i18n.tr("out-write"), i18n.tr("out-write-line"));
    }
    let short = w.notes.iter().enumerate().find_map(|(ci, n)| {
        let a = n.at_sight.iter().find(|a| a.over > Fixed::ZERO)?;
        Some((ci, n, a))
    });
    if let Some((ci, n, a)) = short {
        let key = if a.payer == me {
            "out-cash-mine"
        } else {
            "out-cash-theirs"
        };
        let over = money_short(i18n, f(a.over));
        let payer = country_name(i18n, &a.payer);
        let limit = money_short(i18n, a.cash + a.credit);
        let mut acts = vec![(i18n.tr("out-adjust"), Act::Open(ci))];
        if n.to_debt > Fixed::ZERO {
            acts.push((i18n.tr("out-to-debt"), Act::ToDebt(ci, n.to_debt)));
        }
        return Outcome {
            mark: Mark::No,
            title: says(i18n, key, &[("country", payer), ("money", over)]),
            line: says(i18n, "out-cash-line", &[("money", limit)]),
            tip: Some(at_sight_tip(i18n, a)),
            acts,
        };
    }
    let wrong = |bad: &dyn Fn(&ClauseNote) -> bool, why: &str| {
        w.notes.iter().position(bad).map(|ci| Outcome {
            acts: vec![(i18n.tr("out-see"), Act::Open(ci))],
            ..plain(Mark::No, i18n.tr("out-cannot"), i18n.tr(why))
        })
    };
    if let Some(mut o) = wrong(&|n| n.unrecognised, "table-refusal-recognition") {
        let ci = w.notes.iter().position(|n| n.unrecognised);
        if let Some(ci) = ci.filter(|_| w.war.is_some()) {
            o.acts = vec![(i18n.tr("out-recognise"), Act::Recognise(ci))];
        }
        return o;
    }
    if let Some(o) = changes_nothing(i18n, w) {
        return o;
    }
    if let Some(o) = wrong(&|n| !n.limits.is_empty(), "table-refusal-limits") {
        return o;
    }
    if let Some(why) = &w.cannot {
        let why = super::treaty_table::failed_why(i18n, world, why);
        return plain(Mark::No, i18n.tr("out-cannot"), why);
    }
    if let Some((_, back)) = w.blocked.filter(|_| !countering) {
        let back = date_long(i18n, back);
        let line = says(i18n, "out-again-line", &[("back", back)]);
        return plain(Mark::No, i18n.tr("out-again"), line);
    }
    let veto = w
        .veto
        .as_ref()
        .and_then(|(ci, land)| Some((*ci, land, &p.clauses.get(*ci)?.kind)));
    match w.bar {
        Some(Bar::Land) => {
            let mut acts = Vec::new();
            let title = match veto {
                Some((ci, land, kind)) => {
                    let all = match kind {
                        ClauseKind::CedeStates { states } => states.len(),
                        _ => 0,
                    };
                    let undo = if all > 0 {
                        i18n.tr_args(
                            "out-remove-land",
                            &[("n", arg(all.to_string())), ("count", Arg::Num(all as f64))],
                        )
                    } else {
                        i18n.tr("out-remove")
                    };
                    acts.push((undo, Act::Remove(ci)));
                    if all > 1 {
                        acts.push((i18n.tr("out-edit-land"), Act::Open(ci)));
                    }
                    match kind {
                        ClauseKind::Union => country("out-no-union"),
                        ClauseKind::ReleaseCountry { .. } => country("out-no-release"),
                        ClauseKind::Recognition { .. } => country("out-no-border"),
                        _ => {
                            let land = named_states(i18n, world, land);
                            says(
                                i18n,
                                "out-no-land",
                                &[("country", other.clone()), ("land", land)],
                            )
                        }
                    }
                }
                None => country("out-refuses"),
            };
            return Outcome {
                acts,
                ..plain(Mark::No, title, country("out-veto-line"))
            };
        }
        Some(Bar::Country) => {
            // What ends the country: without it the other side weighs the rest.
            let theirs = |c: &Clause| {
                let land = matches!(c.kind, ClauseKind::Union | ClauseKind::CedeStates { .. });
                land && !a_gives(p, c)
            };
            let acts = (p.clauses.iter().position(theirs))
                .map(|ci| (i18n.tr("out-remove"), Act::Remove(ci)));
            let (line, tip) = match &w.standing {
                Some(s) => (falls_when(i18n, s), Some(holds_out(i18n, s))),
                None => (i18n.tr("out-fights-on-line"), None),
            };
            return Outcome {
                tip,
                acts: acts.into_iter().collect(),
                ..plain(Mark::No, country("out-fights-on"), line)
            };
        }
        Some(Bar::War) => {
            let undo = veto.map(|(ci, ..)| (i18n.tr("out-remove"), Act::Remove(ci)));
            return Outcome {
                tip: w.will.as_ref().map(|x| wants_out_when(i18n, &other, x)),
                acts: undo.into_iter().collect(),
                ..plain(
                    Mark::No,
                    country("out-will-land"),
                    i18n.tr("out-will-land-line"),
                )
            };
        }
        Some(Bar::Cash) => {
            return plain(Mark::No, country("table-meter-cash"), String::new());
        }
        Some(Bar::Loan) => return no_loan(i18n, w, &other),
        Some(Bar::Member) => {
            return plain(Mark::No, country("out-member"), i18n.tr("out-member-line"));
        }
        Some(Bar::Victory) | None => {}
    }
    let total = w.margin();
    if w.unchanged() {
        return plain(Mark::Signs, country("out-own"), i18n.tr("out-own-line"));
    }
    let balance = if let Some(own) = &w.own {
        says(
            i18n,
            "out-own-balance",
            &[
                ("country", other.clone()),
                ("money", signed(i18n, w.other_account.total + w.war_end)),
                ("own", signed(i18n, own.balance)),
            ],
        )
    } else if w.other_account.terms.is_empty() && w.war_end == 0.0 {
        country("out-unpriced-line")
    } else if total == 0.0 {
        i18n.tr("out-even-line")
    } else {
        says(
            i18n,
            "sheet-balance-is",
            &[("country", other.clone()), ("money", signed(i18n, total))],
        )
    };
    match &w.likely {
        None => plain(Mark::Write, i18n.tr("out-weighing"), String::new()),
        Some(Likely::Accept) => {
            let title = country("out-accepts");
            if w.bar == Some(Bar::Victory) {
                let mark = if w.me.total > 0.0 {
                    Mark::Good
                } else {
                    Mark::Signs
                };
                return plain(mark, title, country("out-victory-line"));
            }
            if for_nothing(p) {
                let pays = p.clauses.iter().any(|c| {
                    matches!(
                        c.kind,
                        ClauseKind::Payment { .. } | ClauseKind::Tribute { .. }
                    )
                });
                let key = if pays {
                    "out-pays-for-nothing"
                } else {
                    "out-gives-for-nothing"
                };
                let line = says(i18n, key, &[("country", country_name(i18n, me))]);
                return plain(Mark::Care, title, line);
            }
            let mark = if w.me.total > 0.0 {
                Mark::Good
            } else {
                Mark::Signs
            };
            // `Switches::even_peace`: the end of a war at no cost.
            let line = if total == 0.0 && w.own.is_none() {
                i18n.tr("out-even-peace-line")
            } else {
                balance
            };
            plain(mark, title, line)
        }
        Some(Likely::Counter(_) | Likely::Refuse(_)) if w.kept.is_some() => {
            let land = w.kept.as_ref().expect("checked by the guard");
            let last = !matches!(&w.likely, Some(Likely::Counter(_))) || round >= ROUNDS;
            kept_land(i18n, world, w, land, last, balance)
        }
        Some(Likely::Counter(_)) if round < ROUNDS => Outcome {
            tip: loan_says(i18n, w).is_some().then(|| balance.clone()),
            line: loan_says(i18n, w).unwrap_or(balance),
            acts: loan_acts(i18n, w),
            ..plain(Mark::Counter, country("out-counters"), String::new())
        },
        // At the last round what would be a counterproposal is a refusal.
        Some(Likely::Counter(_)) => {
            plain(Mark::No, country("out-refuses"), i18n.tr("out-last-round"))
        }
        Some(Likely::Refuse(_)) if loan_says(i18n, w).is_some() => Outcome {
            tip: Some(balance),
            acts: loan_acts(i18n, w),
            ..plain(
                Mark::No,
                country("out-refuses"),
                loan_says(i18n, w).unwrap_or_default(),
            )
        },
        Some(Likely::Refuse(why)) => {
            // `Switches::war_will`: the balance alone does not say why a peace is refused.
            let will = (w.will.as_ref()).filter(|_| w.ends_war(me) == Some(true));
            if let Some((x, key)) = will.and_then(|x| Some((x, will_line(x.reading.stance)?))) {
                let mut line = i18n.tr(key);
                if total != 0.0 {
                    line = format!("{balance} · {line}");
                }
                let mut tip = wants_out_when(i18n, &other, x);
                if let Some(t) = why {
                    let term = i18n.tr(&format!("term-{}", t.key()));
                    let weighs = says(i18n, "out-will-weighs", &[("term", term)]);
                    tip = format!("{weighs}\n\n{tip}");
                }
                return Outcome {
                    tip: Some(tip),
                    ..plain(Mark::No, country("out-refuses"), line)
                };
            }
            let line = match why {
                Some(t) => {
                    let term = i18n.tr(&format!("term-{}", t.key()));
                    format!(
                        "{balance} · {}",
                        says(i18n, "out-weighs", &[("term", term)])
                    )
                }
                // No term weighs against it: it only gains nothing.
                None => country("out-gains-nothing"),
            };
            plain(Mark::No, country("out-refuses"), line)
        }
    }
}

fn per_mille(i18n: &I18n, x: i64) -> String {
    super::budget::pct(i18n, x as f64 / 10.0, 0)
}

/// What a peace has to be for a government that still wants the war; `None` when it wants out.
fn will_line(stance: Stance) -> Option<&'static str> {
    match stance {
        Stance::Fights => Some("out-will-fights"),
        Stance::Holds | Stance::Stalled => Some("out-will-holds"),
        Stance::WantsOut => None,
    }
}

/// Why it still wants the war, what it would sign for, and what makes it want out, with the
/// numbers of the rule and of today.
fn wants_out_when(i18n: &I18n, other: &str, x: &Will) -> String {
    let r = &x.reading;
    let country = |key: &str| says(i18n, key, &[("country", other.to_owned())]);
    let mut out = Vec::new();
    if r.stance == Stance::Fights {
        out.push(country(if r.declared {
            "out-will-declared"
        } else {
            "out-will-occupies"
        }));
        if x.demand {
            out.push(country("out-will-demand"));
        }
        let weeks = [
            ("country", arg(other.to_owned())),
            ("weeks", Arg::Num(f64::from(x.still_weeks))),
        ];
        out.push(i18n.tr_args("out-will-still", &weeks));
    }
    let support = [
        ("country", other.to_owned()),
        ("floor", per_mille(i18n, i64::from(r.peace))),
        ("support", per_mille(i18n, i64::from(r.support))),
    ];
    out.push(says(i18n, "out-will-support", &support));
    if let Some((now, floor)) = x.power {
        let floor = ("floor", per_mille(i18n, i64::from(floor)));
        out.push(if now > 1000 {
            says(i18n, "out-will-power-above", &[floor])
        } else {
            let now = ("power", per_mille(i18n, i64::from(now)));
            says(i18n, "out-will-power", &[floor, now])
        });
    }
    out.join("\n\n")
}

/// What brings the enemy's government down, and how far it is.
fn falls_when(i18n: &I18n, s: &crate::war_view::Standing) -> String {
    let support = [
        ("support", per_mille(i18n, i64::from(s.support))),
        ("floor", per_mille(i18n, i64::from(s.floor))),
    ];
    let mut out = says(i18n, "out-falls-support", &support);
    let o = &s.overrun;
    if !o.colony_held && !o.ally_fights {
        let land = [
            ("share", per_mille(i18n, o.share)),
            ("threshold", per_mille(i18n, i64::from(o.threshold))),
        ];
        out = format!("{out} {}", says(i18n, "out-falls-land", &land));
    }
    out
}

/// The rest of it: the countdown that runs, the capital, and what holds the government up.
fn holds_out(i18n: &I18n, s: &crate::war_view::Standing) -> String {
    let o = &s.overrun;
    let mut out = Vec::new();
    if let Some(weeks) = s.countdown {
        let n = [("weeks", Arg::Num(f64::from(weeks)))];
        out.push(i18n.tr_args("out-falls-countdown", &n));
    }
    if o.colony_held {
        out.push(i18n.tr("out-falls-colony"));
    } else if o.ally_fights {
        out.push(i18n.tr("out-falls-ally"));
    } else if !o.capital_taken {
        let capital = per_mille(i18n, i64::from(o.capital_threshold));
        out.push(says(i18n, "out-falls-capital", &[("capital", capital)]));
    }
    out.push(i18n.tr("out-fights-on-line"));
    out.join("\n\n")
}

/// The loan nobody makes: why, and what would open it.
fn no_loan(i18n: &I18n, w: &Weighed, other: &str) -> Outcome {
    let whole = |x: Fixed| pct(i18n, f(x), 0);
    let line = match w.loan.and_then(|l| l.barred) {
        Some(Barred::Excluded { until }) => {
            says(i18n, "out-loan-excluded", &[("year", until.to_string())])
        }
        Some(Barred::Service { share, limit }) => says(
            i18n,
            "out-loan-service",
            &[("share", whole(share)), ("limit", whole(limit))],
        ),
        Some(Barred::Interest { share, limit }) => says(
            i18n,
            "out-loan-interest",
            &[("share", whole(share)), ("limit", whole(limit))],
        ),
        None => String::new(),
    };
    let see = w.veto.as_ref().map(|(ci, _)| *ci);
    Outcome {
        mark: Mark::No,
        title: says(i18n, "out-no-loan", &[("country", other.to_owned())]),
        line,
        tip: Some(i18n.tr("out-loan-tip")),
        acts: see
            .map(|ci| (i18n.tr("out-see"), Act::Open(ci)))
            .into_iter()
            .collect(),
    }
}

/// `Switches::land_price_in_war`: the states the other side does not give in the peace, why, and
/// under the pointer what would make it give them. `refuses`: it makes no counterproposal.
fn kept_land(
    i18n: &I18n,
    world: Option<&World>,
    w: &Weighed,
    land: &KeptLand,
    refuses: bool,
    balance: String,
) -> Outcome {
    let count = land.states.len();
    let country = ("country", country_name(i18n, &w.other));
    let title = if refuses {
        let named = named_states(i18n, world, &land.states);
        says(i18n, "out-keeps-land", &[country, ("land", named)])
    } else {
        says(i18n, "out-counters", &[country])
    };
    let args = [
        ("n", arg(count.to_string())),
        ("count", Arg::Num(count as f64)),
        ("land", arg(named_states(i18n, world, &land.states))),
        ("support", arg(per_mille(i18n, i64::from(land.support)))),
        ("occupied", arg(per_mille(i18n, i64::from(land.occupied)))),
    ];
    let key = if refuses {
        "out-keeps-land-why"
    } else {
        "out-keeps-land-counter"
    };
    let mut acts = Vec::new();
    if refuses {
        acts.push((i18n.tr("out-edit-land"), Act::Open(land.clause)));
    }
    let mark = if refuses { Mark::No } else { Mark::Counter };
    Outcome {
        mark,
        title,
        line: i18n.tr_args(key, &args),
        tip: Some(format!(
            "{}\n\n{balance}",
            i18n.tr_args("out-keeps-land-tip", &args)
        )),
        acts,
    }
}

/// The rate the other side asks or takes, and why, for a loan it does not sign as it is.
fn loan_says(i18n: &I18n, w: &Weighed) -> Option<String> {
    let l = w.loan.filter(|l| l.barred.is_none())?;
    let Some(rate) = l.rate else {
        let key = if l.lends {
            "out-loan-never"
        } else {
            "out-loan-no-need"
        };
        return Some(i18n.tr(key));
    };
    let args = [("rate", pct_read(i18n, f(rate) * 100.0))];
    let key = match (l.lends, l.history) {
        (true, true) => "out-loan-history",
        (true, false) => "out-loan-rate",
        (false, _) => "out-loan-at-most",
    };
    let mut line = says(i18n, key, &args);
    if !l.in_limit {
        line.push_str(&i18n.tr("out-loan-past"));
    }
    Some(line)
}

/// The rate it would sign, in a click; past the table's limit, the clause.
fn loan_acts(i18n: &I18n, w: &Weighed) -> Vec<(String, Act)> {
    let Some(l) = w.loan.filter(|l| l.barred.is_none()) else {
        return Vec::new();
    };
    match l.rate.filter(|_| l.in_limit) {
        Some(rate) => {
            let said = pct_read(i18n, f(rate) * 100.0);
            let label = says(i18n, "out-loan-use", &[("rate", said)]);
            vec![(label, Act::Rate(l.clause, rate))]
        }
        None => vec![(i18n.tr("out-see"), Act::Open(l.clause))],
    }
}

/// What would turn a refusal decided by the balance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Levers {
    /// The clause that costs the other side the most, when it is not the only one.
    drop: Option<usize>,
    /// What the player would have to pay more, real dollars.
    pay: Option<f64>,
}

/// Reads them off the account; none when something other than the balance decides.
fn levers(w: &Weighed, cat: &ClauseCatalogue, my_gdp: f64) -> Levers {
    if w.bar.is_some() || !matches!(w.likely, Some(Likely::Refuse(_))) {
        return Levers::default();
    }
    let costs = w.other_account.clauses.iter().copied().enumerate();
    let worst = costs
        .filter(|(ci, x)| *x < 0.0 && *ci < w.proposal.clauses.len())
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let total = w.margin();
    // Past the line by a twentieth of what is missing, and never by less than the least that shows.
    let least = (my_gdp * LEAST_OFFER).max(1.0);
    let pay = (-total).max(0.0) * 1.05 + least;
    let room = super::treaty_table::room_to_pay(&w.proposal, cat, my_gdp);
    Levers {
        drop: worst
            .map(|(ci, _)| ci)
            .filter(|_| w.proposal.clauses.len() > 1),
        pay: (total <= 0.0 && pay <= room).then_some(pay),
    }
}

/// The least a payment offered to turn a refusal is, as a share of the player's GDP.
const LEAST_OFFER: f64 = 0.0001;

/// The first clause that would change nothing: why, and the ways out of it.
fn changes_nothing(i18n: &I18n, w: &Weighed) -> Option<Outcome> {
    let mut found = w.notes.iter().enumerate();
    let (ci, e) = found.find_map(|(ci, n)| Some((ci, n.empty?)))?;
    let mut acts = vec![(i18n.tr("out-remove"), Act::Remove(ci))];
    if let Empty::InForce {
        ends: Some(end), ..
    } = e
        && let Some(term) = TERMS
            .into_iter()
            .find(|t| t.is_some_and(|t| w.year + i32::from(t) > end))
    {
        let last = (w.year + i32::from(term.unwrap_or(0))).to_string();
        let label = says(i18n, "out-extend", &[("year", last)]);
        acts.push((label, Act::Extend(term)));
    }
    if let Some(id) = e.agreement() {
        acts.push((i18n.tr("out-agreement"), Act::Agreement(id)));
    }
    let key = w.proposal.clauses[ci].kind.key();
    let clause = i18n.tr(&format!("clause-{key}"));
    Some(Outcome {
        mark: Mark::No,
        title: says(i18n, "out-nothing", &[("clause", clause)]),
        line: nothing(i18n, e),
        tip: None,
        acts,
    })
}

/// What signing does besides its clauses: to the war between the two, and to the tariff
/// agreements a customs union leaves without effect.
fn stake(i18n: &I18n, me: &str, w: &Weighed, dropped: bool) -> Option<String> {
    let stills = w
        .notes
        .iter()
        .any(|n| !n.stills.is_empty() && n.empty.is_none());
    let stills = stills.then(|| i18n.tr("empty-stills"));
    let dropped = dropped.then(|| i18n.tr("empty-dropped"));
    let notes = dropped.into_iter().chain(stills);
    let lines: Vec<String> = war_stake(i18n, me, w).into_iter().chain(notes).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// What signing does to the war between the two: it ends when both lead their sides.
fn war_stake(i18n: &I18n, me: &str, w: &Weighed) -> Option<String> {
    let war = w.war.as_ref()?;
    let name = |t: &str| country_name(i18n, t);
    if w.ends_war(me)? {
        return Some(says(i18n, "peace-ends-war", &[("country", name(&w.other))]));
    }
    let leaders = [
        ("ours", name(&war.our_leader)),
        ("theirs", name(&war.their_leader)),
    ];
    Some(says(i18n, "peace-not-leaders", &leaders))
}

/// What the promise of both not to attack each other holds them to, and for how long.
fn truce(i18n: &I18n, p: &Proposal) -> Option<String> {
    let held = |c: &Clause| mutual(c) && matches!(c.kind, ClauseKind::NonAggression);
    p.clauses.iter().any(held).then(|| match p.term_years {
        Some(n) => says(i18n, "peace-truce-term", &[("years", years(i18n, n))]),
        None => i18n.tr("peace-truce-open"),
    })
}

const OVER_BOTH: &str = "treaty-over-both";

/// The clause of both that the pointer was over in the tray, in the last frame.
fn over_both(ui: &Ui) -> Option<String> {
    ui.data(|d| d.get_temp::<Option<String>>(egui::Id::unique(OVER_BOTH)))
        .flatten()
}

/// Draws `add` in `rect`, without moving what comes after it.
fn cell<R>(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    rect: Rect,
    layout: Layout,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut child = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(rect).layout(layout));
    child.spacing_mut().item_spacing = vec2(space::SM, space::XS);
    add(&mut child)
}

fn row() -> Layout {
    Layout::left_to_right(Align::Center)
}

fn from_right() -> Layout {
    Layout::right_to_left(Align::Center)
}

pub(super) fn width_of(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, color::TEXT)
        .size()
        .x
}

/// One line of text, cut at the room it has.
fn line_of(ui: &mut Ui, text: &str, font: FontId, ink: Color32) -> egui::Response {
    ui.add(
        egui::Label::new(RichText::new(text).font(font).color(ink))
            .selectable(false)
            .truncate(),
    )
}

/// The note and the weight of clause `ci`, when the account that came back read this same clause;
/// in a counterproposal, what the clause moves of the proposal it counters.
fn known<'a>(w: Option<&'a Weighed>, p: &Proposal, ci: usize) -> Option<(&'a ClauseNote, f64)> {
    let w = w.filter(|w| w.proposal.clauses.get(ci) == p.clauses.get(ci))?;
    let note = w.notes.get(ci)?;
    let own = w.own.as_ref().map(|o| &o.moves);
    let weights = own.unwrap_or(&w.other_account.clauses);
    Some((note, weights.get(ci).copied().unwrap_or(0.0)))
}

/// Where a clause of kind `key` lands: a line of a sheet, or the line that binds both.
fn binds_both(key: &str) -> bool {
    BOTH.contains(&key)
}

/// The sheets, from what binds both to the button that sends them.
pub(super) fn show(
    ui: &mut Ui,
    c: &Cast<'_>,
    p: &mut Proposal,
    st: &mut TableUi,
    edit: &mut Edit,
) -> Option<Ask> {
    let area = ui.available_rect_before_wrap();
    let dim = Dim::of(area.size());
    let named = Named::of(ui, c, p, area.width() - space::LG);
    let stake = Stake::of(ui, c, area.width() - 2.0 * space::MD);
    let least = dim.least(st.account_open, named.height, stake.height);
    if area.height() >= least {
        ui.allocate_rect(area, Sense::hover());
        return cell(ui, "treaty-sheets", area, Layout::default(), |ui| {
            draw(ui, area, dim, &named, &stake, c, p, st, edit)
        });
    }
    egui::ScrollArea::vertical()
        .id_salt("treaty-sheets-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            super::scroll_keys(ui);
            let room = vec2(ui.available_width() - space::LG, least);
            let (rect, _) = ui.allocate_exact_size(room, Sense::hover());
            let dim = Dim::of(room);
            cell(ui, "treaty-sheets", rect, Layout::default(), |ui| {
                draw(ui, rect, dim, &named, &stake, c, p, st, edit)
            })
        })
        .inner
}

/// The line over the answer that says what the agreement does to the war.
struct Stake {
    text: Option<String>,
    height: f32,
}

impl Stake {
    fn of(ui: &Ui, c: &Cast<'_>, width: f32) -> Self {
        let text = c.weighed.and_then(|w| stake(c.i18n, c.me, w, c.dropped));
        let height = text.as_ref().map_or(0.0, |t| {
            let galley =
                ui.painter()
                    .layout(t.clone(), sans_medium(size::BODY), color::TEXT, width);
            galley.size().y + 2.0 * space::SM
        });
        Self { text, height }
    }

    fn show(&self, ui: &mut Ui, rect: Rect) {
        let Some(text) = &self.text else { return };
        let inside = rect.shrink2(vec2(space::MD, space::XS));
        cell(ui, "treaty-stake", inside, Layout::default(), |ui| {
            let text = RichText::new(text)
                .font(sans_medium(size::BODY))
                .color(color::TEXT);
            ui.add(egui::Label::new(text).wrap());
        });
    }
}

/// The states of the proposal, clause by clause and all by name: what is sent, whatever the search
/// of the list or the short line of the sheet leaves out.
struct Named {
    lines: Vec<String>,
    /// With what parts it from the foot; nothing where no clause names a state.
    height: f32,
}

impl Named {
    fn of(ui: &Ui, c: &Cast<'_>, p: &Proposal, width: f32) -> Self {
        let lines: Vec<String> = p
            .clauses
            .iter()
            .filter_map(|cl| Some((cl, states_of(&cl.kind).filter(|s| !s.is_empty())?)))
            .map(|(cl, keys)| list_tools::every_state(c.i18n, c.world, said(c, p, cl), keys))
            .collect();
        if lines.is_empty() {
            return Self { lines, height: 0.0 };
        }
        let font = sans(size::SMALL);
        let high = |text: &str, width: f32| {
            let text = text.to_owned();
            let galley = ui.painter().layout(text, font.clone(), color::TEXT, width);
            galley.size().y
        };
        let all: f32 = lines.iter().map(|t| high(t, width) + space::XS).sum();
        let most = high("A", f32::INFINITY) * NAMED_LINES + space::XS;
        Self {
            lines,
            height: all.min(most) + space::SM,
        }
    }

    fn show(&self, ui: &mut Ui, rect: Rect) {
        cell(ui, "treaty-named", rect, Layout::default(), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("treaty-named-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(rect.width() - space::LG);
                    for text in &self.lines {
                        let text = RichText::new(text)
                            .font(sans(size::SMALL))
                            .color(color::TEXT);
                        ui.add(egui::Label::new(text).wrap());
                    }
                });
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    ui: &mut Ui,
    area: Rect,
    dim: Dim,
    named: &Named,
    stake: &Stake,
    c: &Cast<'_>,
    p: &mut Proposal,
    st: &mut TableUi,
    edit: &mut Edit,
) -> Option<Ask> {
    let slice =
        |top: f32, h: f32| Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), h));
    // The account in hand is of the draft, or of what the drop would make of it.
    let of_draft = c.weighed.filter(|w| w.proposal == *p);
    let of_drop = c
        .weighed
        .filter(|w| st.preview.as_ref() == Some(&w.proposal));
    let now = of_drop.or(of_draft);
    let mut top = area.top();
    if stake.text.is_some() {
        stake.show(ui, slice(top, stake.height));
        top += stake.height;
    }
    let said = answer(
        ui,
        slice(top, OUTCOME_H),
        dim,
        c,
        now,
        of_drop.is_some(),
        st,
        edit,
    );
    top += OUTCOME_H;
    if st.account_open {
        if let Some(w) = c.weighed {
            detail(ui, slice(top, DETAIL_H), c, w);
        }
        top += DETAIL_H;
    }
    let band = slice(top, BAND_H);
    both(ui, band, c, p, st, edit);
    top += BAND_H + space::SM;
    let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - FOOT_H), area.max);
    // The names of the states stand between the sheets and the button that sends them.
    let floor = foot.top() - named.height;
    if !named.lines.is_empty() {
        let at = Rect::from_min_max(pos2(area.left(), floor), pos2(area.right(), foot.top()));
        named.show(ui, at);
    }
    let (sheets, tray_at) = if dim.beside {
        let side = 285.0;
        let bottom = floor - space::SM;
        (
            Rect::from_min_max(
                pos2(area.left(), top),
                pos2(area.right() - side - space::MD, bottom),
            ),
            Rect::from_min_max(pos2(area.right() - side, top), pos2(area.right(), bottom)),
        )
    } else {
        let tray_top = floor - dim.tabs - dim.chip - TRAY_FOOT - space::XS;
        (
            Rect::from_min_max(
                pos2(area.left(), top),
                pos2(area.right(), tray_top - space::SM),
            ),
            Rect::from_min_max(
                pos2(area.left(), tray_top),
                pos2(area.right(), floor - space::XS),
            ),
        )
    };
    let half = (sheets.width() - space::MD) / 2.0;
    let zones = [
        Rect::from_min_size(sheets.min, vec2(half, sheets.height())),
        Rect::from_min_size(
            pos2(sheets.right() - half, sheets.top()),
            vec2(half, sheets.height()),
        ),
    ];
    sheet(ui, zones[0], dim, c, p, true, st, edit);
    sheet(ui, zones[1], dim, c, p, false, st, edit);
    tray(ui, tray_at, dim, c, st, edit);
    let ask = send(ui, foot, c, p, of_draft, said, st, edit);
    carry(ui, c, p, zones, band, tray_at, st, edit);
    ask
}

/// The answer, the scale, and the buttons that undo what stops it. Returns how it reads.
#[allow(clippy::too_many_arguments)]
fn answer(
    ui: &mut Ui,
    rect: Rect,
    dim: Dim,
    c: &Cast<'_>,
    now: Option<&Weighed>,
    dropping: bool,
    st: &mut TableUi,
    edit: &mut Edit,
) -> Mark {
    let i18n = c.i18n;
    let read = |w: &Weighed| outcome(i18n, c.world, w, c.me, c.round, c.countering);
    // The last answer stays, faded, while the new one is made: it does not blink.
    let mut said = now.or(c.weighed).map_or_else(
        || Outcome {
            mark: Mark::Write,
            title: i18n.tr("out-weighing"),
            line: String::new(),
            tip: None,
            acts: Vec::new(),
        },
        read,
    );
    if dropping {
        said.title = says(i18n, "out-if-dropped", &[("title", said.title)]);
        said.acts.clear();
    }
    let ink = said.mark.ink();
    let painter = ui.painter();
    painter.rect(
        rect,
        0,
        color::SURFACE_RAISED,
        Stroke::new(1.0, color::BORDER),
        StrokeKind::Inside,
    );
    let bar = Rect::from_min_size(rect.min, vec2(6.0, rect.height()));
    painter.rect_filled(bar, 0, ink);
    let faded = now.is_none() && c.weighed.is_some();
    let mut inside = Rect::from_min_max(
        pos2(bar.right() + space::MD, rect.top()),
        pos2(rect.right() - space::MD, rect.bottom()),
    );
    let mark = Rect::from_center_size(
        pos2(inside.left() + 16.0, rect.center().y),
        vec2(32.0, 32.0),
    );
    paint_icon(ui, said.mark.icon(), mark, ink);
    inside.min.x = mark.right() + space::MD;
    let priced = c.weighed.filter(|w| !w.proposal.clauses.is_empty());
    let left = cell(ui, "answer-right", inside, from_right(), |ui| {
        if !said.acts.is_empty() {
            for (k, (label, act)) in said.acts.iter().enumerate() {
                let b = Button::secondary(label).size(ButtonSize::Small).show(ui);
                let (id, letter) = match act {
                    Act::Open(_) if k == 0 => ("treaty.review", 'I'),
                    Act::Open(_) => ("treaty.review.edit", 'E'),
                    Act::Remove(_) => ("treaty.veto.remove", 'I'),
                    Act::ToDebt(..) => ("treaty.debt", 'D'),
                    Act::Recognise(_) => ("treaty.recognise", 'I'),
                    Act::Rate(..) => ("treaty.rate", 'J'),
                    Act::Extend(_) => ("treaty.extend", 'E'),
                    Act::Agreement(_) => ("treaty.agreement", 'J'),
                };
                let asked = b.clicked() || keys::single(ui, id, letter, b.rect);
                // Until the new account comes the clause numbers are those of the last draft.
                if asked && now.is_some() {
                    match *act {
                        Act::Open(ci) => show_clause(ui, st, ci),
                        Act::Remove(ci) => edit.remove = Some(ci),
                        Act::ToDebt(ci, over) => edit.to_debt = Some((ci, over)),
                        Act::Recognise(ci) => edit.recognise = Some(ci),
                        Act::Rate(ci, rate) => edit.param = Some((ci, "rate", rate)),
                        Act::Extend(term) => edit.term = Some(term),
                        Act::Agreement(id) => edit.agreement = Some(id),
                    }
                }
            }
        } else if let Some(w) = priced {
            let label = i18n.tr(if st.account_open {
                "sheet-account-close"
            } else {
                "sheet-account-open"
            });
            let b = Button::secondary(&label)
                .size(ButtonSize::Small)
                .width(ACCOUNT_W)
                .show(ui);
            if b.clicked() || keys::single(ui, "treaty.account", 'L', b.rect) {
                st.account_open = !st.account_open;
            }
            ui.add_space(space::SM);
            scale(ui, dim.rail, c, w, &said.title);
            let name = says(
                i18n,
                "sheet-account",
                &[("country", country_name(i18n, c.other))],
            );
            let round = says(i18n, "sheet-round", &[("n", c.round.to_string())]);
            let small = sans_medium(size::SMALL);
            // The name of the scale gives way to the answer.
            let answer = width_of(ui, &said.title, stamp(size::HEADING)).max(width_of(
                ui,
                &said.line,
                sans(size::BODY),
            ));
            let answer = (answer + ROUND_W).max(460.0);
            if ui.available_width() > answer + width_of(ui, &name, small.clone()) {
                line_of(ui, &name, small, color::TEXT);
            }
            if ui.available_width() > 330.0 {
                line_of(ui, &round, typed_bold(size::SMALL), color::TEXT)
                    .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("sheet-round-tip")));
            }
        }
        ui.min_rect().left()
    });
    let text = Rect::from_min_max(
        pos2(inside.left(), rect.top() + 9.0),
        pos2(left.min(inside.right()) - space::MD, rect.bottom() - 7.0),
    );
    cell(
        ui,
        "answer-text",
        text,
        Layout::top_down(Align::Min),
        |ui| {
            if faded {
                ui.multiply_opacity(0.55);
            }
            ui.spacing_mut().item_spacing.y = space::XXS;
            let large = stamp(size::HEADING);
            let font = if width_of(ui, &said.title, large.clone()) <= ui.available_width() {
                large
            } else {
                stamp(dossier::size::SECTION)
            };
            let ink = match said.mark {
                Mark::No | Mark::Good | Mark::Counter => ink,
                _ => color::TEXT,
            };
            line_of(ui, &said.title, font, ink);
            let ink = if said.mark == Mark::Care {
                dossier::INK_TELEGRAM
            } else {
                color::TEXT_MUTED
            };
            let Some(tip) = &said.tip else {
                line_of(ui, &said.line, sans(size::BODY), ink);
                return;
            };
            // One balloon: what the line had no room for comes first in the account.
            let font = sans(size::BODY);
            let cut = width_of(ui, &said.line, font.clone()) > ui.available_width();
            let line = ui.add(
                egui::Label::new(RichText::new(&said.line).font(font).color(ink))
                    .selectable(false)
                    .truncate()
                    .show_tooltip_when_elided(false),
            );
            let tip = if cut {
                format!("{}\n\n{tip}", said.line)
            } else {
                tip.clone()
            };
            line.on_hover_text(bf_ui_kit::tooltip_text(&tip));
        },
    );
    said.mark
}

/// Opens clause `ci` and brings its line into view.
fn show_clause(ui: &Ui, st: &mut TableUi, ci: usize) {
    st.open = Some(ci);
    st.flash = Some((ci, ui.input(|i| i.time)));
}

/// The scale of the other side's balance: 0 in the middle, the side that accepts washed.
fn scale(ui: &mut Ui, width: f32, c: &Cast<'_>, w: &Weighed, words: &str) {
    const RAIL_H: f32 = 12.0;
    let half = treaty_meter::half(c.other_gdp);
    let at = treaty_meter::read(w, half).at;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, words));
    resp.on_hover_text(bf_ui_kit::tooltip_text(&says(
        c.i18n,
        "sheet-rail-tip",
        &[("money", money_short(c.i18n, half))],
    )));
    let rail = Rect::from_min_size(rect.min + vec2(0.0, space::SM), vec2(rect.width(), RAIL_H));
    let middle = rail.center().x;
    let painter = ui.painter();
    painter.rect_filled(rail, 0, color::SURFACE_SUNKEN);
    let accepts = Rect::from_min_max(pos2(middle, rail.top()), rail.max);
    painter.rect_filled(accepts, 0, color::POSITIVE.gamma_multiply(0.28));
    let thin = Stroke::new(1.0, color::BORDER_STRONG);
    for k in 1..20 {
        let x = rail.left() + rail.width() * k as f32 / 20.0;
        painter.vline(x, rail.y_range(), Stroke::new(1.0, color::BORDER));
    }
    painter.rect_stroke(rail, 0, thin, StrokeKind::Inside);
    painter.vline(
        middle,
        rail.expand(3.0).y_range(),
        Stroke::new(1.5, color::TEXT),
    );
    let under = rail.bottom() + space::XS;
    let small = sans(size::SMALL);
    for (x, text) in [
        (rail.left() + rail.width() / 4.0, "sheet-rail-no"),
        (rail.right() - rail.width() / 4.0, "sheet-rail-yes"),
    ] {
        let at = pos2(x, under);
        painter.text(
            at,
            Align2::CENTER_TOP,
            c.i18n.tr(text),
            small.clone(),
            color::TEXT_MUTED,
        );
    }
    painter.text(
        pos2(middle, under),
        Align2::CENTER_TOP,
        "0",
        sans_medium(size::SMALL),
        color::TEXT,
    );
    let Some(at) = at else {
        return;
    };
    let shown = ui.ctx().animate_value_with_time(
        ui.scope_id().with("treaty-scale"),
        at.clamp(-1.0, 1.0),
        0.25,
    );
    let x = middle + shown * (rail.width() / 2.0 - space::SM);
    let y = rail.center().y;
    let painter = ui.painter();
    let points = if at.abs() > 1.0 {
        // Past the end: the pointer turns outwards.
        let d = 10.0 * at.signum();
        vec![pos2(x, y - 8.0), pos2(x + d, y), pos2(x, y + 8.0)]
    } else {
        vec![
            pos2(x - 5.0, rail.top() - 5.0),
            pos2(x + 5.0, rail.top() - 5.0),
            pos2(x, rail.bottom()),
        ]
    };
    painter.add(Shape::convex_polygon(points, color::TEXT, Stroke::NONE));
}

/// What the lines of the sheets do not say of the balance: the end of the war, what exists and does
/// not weigh, and what is on the table and does nothing.
fn detail(ui: &mut Ui, rect: Rect, c: &Cast<'_>, w: &Weighed) {
    let i18n = c.i18n;
    ui.painter().rect(
        rect,
        0,
        color::SURFACE,
        Stroke::new(1.0, color::BORDER),
        StrokeKind::Inside,
    );
    let total = w.other_account.total + w.war_end;
    let lines: f64 = w.other_account.clauses.iter().sum();
    let rest = w.other_account.total - lines;
    let mut own: Vec<(String, f64)> = Vec::new();
    if w.war_end != 0.0 {
        own.push((i18n.tr("table-term-war-end"), w.war_end));
    }
    let security = |t: &&(ValueTerm, f64)| t.0 == ValueTerm::Security;
    if let Some((_, v)) = w.other_account.terms.iter().find(security) {
        own.push((i18n.tr("sheet-balance-security"), *v));
    }
    if let Some(o) = &w.own {
        own.push((i18n.tr("sheet-balance-own"), o.balance));
    }
    if rest.abs() > 1e6 {
        own.push((i18n.tr("sheet-balance-rest"), rest));
    }
    let name = |cl: &Clause| i18n.tr(&format!("clause-{}", cl.kind.key()));
    let of = |keep: &dyn Fn(&ClauseNote, f64) -> bool| -> Vec<(String, Option<&'static str>)> {
        let mut out: Vec<(String, Option<&'static str>)> = Vec::new();
        for (ci, cl) in w.proposal.clauses.iter().enumerate() {
            let Some(n) = w.notes.get(ci) else { continue };
            let v = w.other_account.clauses.get(ci).copied().unwrap_or(0.0);
            let entry = (name(cl), n.idle);
            if keep(n, v) && !out.contains(&entry) {
                out.push(entry);
            }
        }
        out
    };
    let weightless = of(&|n, v| v == 0.0 && n.idle.is_none());
    let idle = of(&|n, _| n.idle.is_some());
    let columns = 1 + usize::from(!weightless.is_empty()) + usize::from(!idle.is_empty());
    let inside = rect.shrink2(vec2(space::LG, space::SM));
    let wide = (inside.width() - space::XL * (columns - 1) as f32) / columns as f32;
    let column = |k: usize| {
        Rect::from_min_size(
            pos2(inside.left() + k as f32 * (wide + space::XL), inside.top()),
            vec2(wide, inside.height()),
        )
    };
    let mut block = |k: usize, title: &str, value: Option<f64>, lines: &[(String, Option<f64>)]| {
        let at = column(k);
        let title_h = 18.0;
        let head = Rect::from_min_size(at.min, vec2(at.width(), title_h));
        cell(ui, ("detail-head", k), head, from_right(), |ui| {
            if let Some(v) = value {
                line_of(ui, &signed(i18n, v), typed_bold(size::SMALL), color::TEXT);
            }
            ui.with_layout(row(), |ui| {
                line_of(ui, title, sans_semibold(size::SMALL), color::TEXT);
            });
        });
        let body = Rect::from_min_max(pos2(at.left(), head.bottom()), at.max);
        cell(ui, ("detail", k), body, Layout::default(), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("treaty-detail", k))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - space::MD);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (text, v) in lines {
                        let room = vec2(ui.available_width(), 18.0);
                        ui.allocate_ui_with_layout(room, from_right(), |ui| {
                            if let Some(v) = v {
                                let v = signed(i18n, *v);
                                line_of(ui, &v, typed(size::SMALL), color::TEXT);
                            }
                            ui.with_layout(row(), |ui| {
                                line_of(ui, text, sans(size::SMALL), color::TEXT_MUTED);
                            });
                        });
                    }
                });
        });
    };
    let balance = says(
        i18n,
        "sheet-balance",
        &[("country", country_name(i18n, c.other))],
    );
    let mut own: Vec<(String, Option<f64>)> = own.into_iter().map(|(t, v)| (t, Some(v))).collect();
    own.push((i18n.tr("sheet-balance-lines"), None));
    block(0, &balance, Some(total), &own);
    let mut k = 1;
    if !weightless.is_empty() {
        let lines: Vec<(String, Option<f64>)> =
            weightless.into_iter().map(|(t, _)| (t, None)).collect();
        block(k, &i18n.tr("sheet-weightless"), None, &lines);
        k += 1;
    }
    if !idle.is_empty() {
        let lines: Vec<(String, Option<f64>)> = idle
            .into_iter()
            .map(|(t, why)| {
                let why = why.map_or_else(String::new, |w| i18n.tr(&format!("idle-{w}")));
                (format!("{t}: {why}"), None)
            })
            .collect();
        block(k, &i18n.tr("sheet-idle-title"), None, &lines);
    }
}

/// What binds both: the term, the notice, and the clauses neither side gives alone.
fn both(
    ui: &mut Ui,
    rect: Rect,
    c: &Cast<'_>,
    p: &mut Proposal,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let i18n = c.i18n;
    let carried = DragAndDrop::payload::<Carried>(ui.ctx());
    let landing = match carried.as_deref() {
        Some(Carried::New(key)) if binds_both(key) => Some(key.clone()),
        Some(_) => None,
        None => over_both(ui),
    };
    let (fill, line) = if landing.is_some() {
        (color::ACCENT_SOFT, Stroke::new(2.0, color::ACCENT))
    } else {
        (color::SURFACE_SUNKEN, Stroke::new(1.0, color::BORDER))
    };
    ui.painter().rect(rect, 0, fill, line, StrokeKind::Inside);
    let inside = rect.shrink2(vec2(space::MD, 0.0));
    cell(ui, "both", inside, row(), |ui| {
        let title = i18n.tr("sheet-both");
        line_of(ui, &title, stamp(dossier::size::VALUE), color::TEXT);
        term(ui, i18n, p);
        // The clauses of both, and how many more there are when they do not all fit.
        let shared: Vec<usize> = (0..p.clauses.len())
            .filter(|&ci| mutual(&p.clauses[ci]) || binds_both(p.clauses[ci].kind.key()))
            .collect();
        let name = |ci: usize| i18n.tr(&format!("clause-{}", p.clauses[ci].kind.key()));
        let font = sans_medium(size::SMALL);
        let wide = |ui: &Ui, ci: usize| {
            width_of(ui, &name(ci), font.clone()) + 2.0 * space::MD + control::HEIGHT_SM
        };
        let more_w = 64.0;
        let mut hidden = Vec::new();
        for (k, &ci) in shared.iter().enumerate() {
            let last = k + 1 == shared.len();
            let need = wide(ui, ci) + if last { 0.0 } else { more_w };
            if !hidden.is_empty() || ui.available_width() < need {
                hidden.push(ci);
                continue;
            }
            shared_chip(ui, c, p, ci, &name(ci), st, edit);
        }
        if !hidden.is_empty() {
            let label = says(i18n, "sheet-more", &[("n", hidden.len().to_string())]);
            let b = Button::secondary(&label)
                .size(ButtonSize::Small)
                .menu()
                .show(ui);
            if keys::single(ui, "treaty.both.more", 'M', b.rect) {
                Popup::toggle_id(ui.ctx(), Popup::default_response_id(&b));
            }
            Popup::menu(&b)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    for &ci in &hidden {
                        shared_chip(ui, c, p, ci, &name(ci), st, edit);
                    }
                });
        }
        if let Some(key) = landing {
            let clause = i18n.tr(&format!("clause-{key}"));
            let text = says(i18n, "sheet-landing", &[("clause", clause)]);
            line_of(ui, &text, sans_semibold(size::SMALL), color::ACCENT);
        } else if let Some(text) = truce(i18n, p).filter(|_| ui.available_width() > 80.0) {
            line_of(ui, &text, sans(size::SMALL), color::TEXT)
                .on_hover_text(bf_ui_kit::tooltip_text(&text));
        }
    });
}

/// A clause that binds both: its name opens what it says, its mark takes it off.
fn shared_chip(
    ui: &mut Ui,
    c: &Cast<'_>,
    p: &Proposal,
    ci: usize,
    name: &str,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let i18n = c.i18n;
    let cl = &p.clauses[ci];
    let n = (ci + 1).to_string();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let b = Button::secondary(name).size(ButtonSize::Small).show(ui);
        let mut open = st.open == Some(ci);
        let was = open;
        Popup::from_response(&b)
            .open_bool(&mut open)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width(320.0)
            .show(|ui| {
                bf_ui_kit::body(ui, &said(c, p, cl));
                if let Some((note, _)) = known(c.weighed, p, ci) {
                    standing(ui, i18n, note, true);
                }
                if may_swap(cl) {
                    swap_button(ui, c, a_gives(p, cl), ci, edit);
                }
            });
        if was && !open {
            st.open = None;
        }
        if b.clicked() || keys::item(ui, 'F', format!("treaty.open.{ci}"), &n, b.rect) {
            st.open = (!was).then_some(ci);
        }
        take_off(ui, i18n, ci, edit);
    });
}

/// The mark that takes clause `ci` off the table.
fn take_off(ui: &mut Ui, i18n: &I18n, ci: usize, edit: &mut Edit) {
    let tip = i18n.tr("table-remove");
    let b = bf_ui_kit::tool_button(ui, Icon::Trash, control::HEIGHT_SM, &tip, false);
    let n = (ci + 1).to_string();
    if b.clicked() || keys::item(ui, 'R', format!("treaty.remove.{ci}"), &n, b.rect) {
        edit.remove = Some(ci);
    }
}

fn swap_button(ui: &mut Ui, c: &Cast<'_>, mine: bool, ci: usize, edit: &mut Edit) {
    let to = if mine { c.other } else { c.me };
    let label = says(
        c.i18n,
        "sheet-swap",
        &[("country", country_name(c.i18n, to))],
    );
    let b = Button::ghost(&label).size(ButtonSize::Small).show(ui);
    let n = (ci + 1).to_string();
    if b.clicked() || keys::item(ui, 'O', format!("treaty.swap.{ci}"), &n, b.rect) {
        edit.swap = Some(ci);
    }
}

/// The term, from a list, and the notice.
fn term(ui: &mut Ui, i18n: &I18n, p: &mut Proposal) {
    let text = |t: Option<u16>| t.map_or_else(|| i18n.tr("table-term-none"), |n| years(i18n, n));
    let b = Button::secondary(&text(p.term_years))
        .size(ButtonSize::Small)
        .menu()
        .show(ui)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("table-term-tip")));
    if keys::item(ui, 'W', "treaty.term".into(), "0", b.rect) {
        Popup::toggle_id(ui.ctx(), Popup::default_response_id(&b));
    }
    Popup::menu(&b).show(|ui| {
        for (k, t) in TERMS.into_iter().enumerate() {
            let label = text(t);
            let row = if t == p.term_years {
                Button::primary(&label)
            } else {
                Button::ghost(&label)
            };
            let row = row.size(ButtonSize::Small).width(120.0).show(ui);
            let letter = char::from(b'A' + k as u8).to_string();
            let id = format!("treaty.term.{k}");
            if row.clicked() || keys::item(ui, 'W', id, &letter, row.rect) {
                p.term_years = t;
                ui.close();
            }
        }
    });
    let most = p.term_years.unwrap_or(10);
    p.notice_years = p.notice_years.min(most);
    let n = p.notice_years;
    line_of(
        ui,
        &i18n.tr("sheet-notice"),
        sans(size::BODY),
        color::TEXT_MUTED,
    );
    let tip = format!(
        "{} {}",
        i18n.tr("table-notice-tip"),
        i18n.tr(if n > 0 {
            "table-notice-some"
        } else {
            "table-notice-none"
        })
    );
    let d = super::gov_ui::stepper_typed(
        ui,
        &years(i18n, n),
        super::gov_ui::STEP_VALUE_W,
        &tip,
        n > 0,
        n < most,
        super::gov_ui::StepTips {
            family: 'W',
            id: "treaty.notice",
            row: 1,
        },
        super::gov_ui::typed_int(i18n, i64::from(n), 0, i64::from(most)),
    );
    if let Some(to) = super::gov_ui::step_to(d, i32::from(n), 1, 1.0, 0, i32::from(most)) {
        p.notice_years = to as u16;
    }
}

/// The whole sentence of a clause, with who does it and to whom.
fn said(c: &Cast<'_>, p: &Proposal, cl: &Clause) -> String {
    let (giver, receiver) = if a_gives(p, cl) || mutual(cl) {
        (c.me, c.other)
    } else {
        (c.other, c.me)
    };
    sentence(c.i18n, "say", cl.kind.key(), giver, receiver, "")
}

fn sentence(i18n: &I18n, how: &str, key: &str, giver: &str, receiver: &str, value: &str) -> String {
    says(
        i18n,
        &format!("{how}-{key}"),
        &[
            ("giver", country_name(i18n, giver)),
            ("receiver", country_name(i18n, receiver)),
            ("value", value.to_owned()),
        ],
    )
}

/// The figure a line names: its money, its rate or its states.
pub(super) fn figure(i18n: &I18n, world: Option<&World>, kind: &ClauseKind) -> String {
    use ClauseKind::*;
    let rate = |x: Fixed| pct(i18n, f(x) * 100.0, 0);
    match kind {
        Payment { amount } => money_short(i18n, f(*amount)),
        Tribute { yearly } => money_short(i18n, f(*yearly)),
        Debt { terms: Some(t) } | ReviseDebt { terms: t, .. } => money_short(i18n, f(t.principal)),
        AssumeDebt { share } => rate(*share),
        TariffCap { rate: Some(r) } => rate(*r),
        TariffPreference { margin } => rate(*margin),
        Supply { good, .. } if good.is_empty() => String::new(),
        Supply { good, quantity, .. } => format!(
            "{} · {}",
            i18n.tr(&format!("good-{good}")),
            i18n.compact(f(*quantity))
        ),
        _ => match states_of(kind) {
            Some([]) => i18n.tr("sheet-states-none"),
            Some(states) => named_states(i18n, world, states),
            None => String::new(),
        },
    }
}

/// The line of a clause: what its giver does, without saying who. `open`: the controls under it
/// show the rate, and the line does not say it again.
fn phrase(c: &Cast<'_>, cl: &Clause, mine: bool, open: bool) -> (String, String) {
    let key = cl.kind.key();
    let (giver, receiver) = if mine {
        (c.me, c.other)
    } else {
        (c.other, c.me)
    };
    let value = figure(c.i18n, c.world, &cl.kind);
    let key = match &cl.kind {
        ClauseKind::Recognition { border: true } => format!("{key}-border"),
        ClauseKind::Supply { good, .. } if good.is_empty() => format!("{key}-pick"),
        ClauseKind::AssumeDebt { .. }
        | ClauseKind::TariffCap { .. }
        | ClauseKind::TariffPreference { .. }
            if open =>
        {
            format!("{key}-set")
        }
        _ => key.to_owned(),
    };
    let text = sentence(c.i18n, "sheet", &key, giver, receiver, &value);
    (text, value)
}

/// A phrase with its figure in bold, `room` wide: the name of the land gives way before its count.
fn phrase_job(ui: &Ui, text: &str, value: &str, room: f32, ink: Color32) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat, TextWrapping};
    let (plain, bold) = (sans(size::BODY), sans_semibold(size::BODY));
    let make = |text: &str, value: &str| {
        let mut job = LayoutJob::default();
        let format = |font: &FontId| TextFormat::simple(font.clone(), ink);
        match (!value.is_empty()).then(|| text.find(value)).flatten() {
            Some(at) => {
                job.append(&text[..at], 0.0, format(&plain));
                job.append(value, 0.0, format(&bold));
                job.append(&text[at + value.len()..], 0.0, format(&plain));
            }
            None => job.append(text, 0.0, format(&plain)),
        }
        job
    };
    let fits = |job: &LayoutJob| ui.painter().layout_job(job.clone()).size().x <= room;
    let mut job = make(text, value);
    // "Meurthe-et-Moselle e mais 2" loses letters of the name, never the "2".
    if !fits(&job)
        && value.ends_with(|ch: char| ch.is_ascii_digit())
        && let Some(cut) = value.char_indices().map(|(i, _)| i).nth(4)
    {
        let tail_at = value
            .char_indices()
            .rev()
            .filter(|(_, ch)| *ch == ' ')
            .nth(2)
            .map_or(value.len(), |(i, _)| i);
        let (name, tail) = value.split_at(tail_at);
        let mut end = name.len();
        while end > cut && !fits(&job) {
            end = name[..end].char_indices().next_back().map_or(0, |(i, _)| i);
            let short = format!("{}…{tail}", name[..end].trim_end());
            job = make(&text.replace(value, &short), &short);
        }
    }
    job.wrap = TextWrapping::truncate_at_width(room);
    job
}

/// One side's sheet: its name, and a line for each clause it gives.
#[allow(clippy::too_many_arguments)]
fn sheet(
    ui: &mut Ui,
    rect: Rect,
    dim: Dim,
    c: &Cast<'_>,
    p: &Proposal,
    mine: bool,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let i18n = c.i18n;
    let tag = if mine { c.me } else { c.other };
    let active = st.theirs != mine;
    let gives: Vec<usize> = (0..p.clauses.len())
        .filter(|&ci| {
            let cl = &p.clauses[ci];
            !mutual(cl) && !binds_both(cl.kind.key()) && a_gives(p, cl) == mine
        })
        .collect();
    ui.painter().rect(
        rect,
        0,
        color::SURFACE_RAISED,
        Stroke::new(1.0, color::BORDER_STRONG),
        StrokeKind::Inside,
    );
    // What of the list showed last frame: the title says it, and the foot says what is left.
    let seen_id = egui::Id::unique(("treaty-seen", mine));
    let seen: Option<(usize, usize)> = ui.data(|d| d.get_temp(seen_id)).flatten();
    let name = country_name(i18n, tag);
    let n = gives.len();
    let title = match seen {
        _ if n == 0 => says(i18n, "sheet-gives", &[("country", name)]),
        Some((from, to)) if to <= n => says(
            i18n,
            "sheet-gives-part",
            &[
                ("country", name),
                ("from", from.to_string()),
                ("to", to.to_string()),
                ("n", n.to_string()),
            ],
        ),
        _ => says(
            i18n,
            "sheet-gives-count",
            &[("country", name), ("n", n.to_string())],
        ),
    };
    head(ui, rect, dim, c, mine, active, &title, st);
    let body = Rect::from_min_max(
        pos2(rect.left() + 1.0, rect.top() + dim.head),
        rect.max - vec2(1.0, 1.0),
    );
    // The ruled lines of an empty sheet.
    let mut y = body.top() + dim.line;
    while y < body.bottom() - space::SM {
        ui.painter()
            .hline(body.x_range(), y, Stroke::new(1.0, dossier::PAPER_RULE));
        y += dim.line;
    }
    if gives.is_empty() {
        let line = Rect::from_min_size(body.min, vec2(body.width(), dim.line));
        let key = if active {
            "sheet-empty-active"
        } else {
            "sheet-empty-other"
        };
        cell(
            ui,
            ("sheet-empty", mine),
            line.shrink2(vec2(space::MD, 0.0)),
            row(),
            |ui| line_of(ui, &i18n.tr(key), sans(size::BODY), color::TEXT_MUTED),
        );
        ui.data_mut(|d| d.insert_temp::<Option<(usize, usize)>>(seen_id, None));
        return;
    }
    let list = if seen.is_some() {
        Rect::from_min_max(body.min, pos2(body.right(), body.bottom() - STRIP_H))
    } else {
        body
    };
    let mut spans: Vec<(f32, f32)> = Vec::new();
    cell(ui, ("sheet-list", mine), list, Layout::default(), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(list));
        egui::ScrollArea::vertical()
            .id_salt(("treaty-side", mine))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let gutter = if seen.is_some() { space::LG } else { 0.0 };
                for &ci in &gives {
                    let span = clause(ui, dim, c, p, ci, mine, gutter, st, edit);
                    spans.push((span.top(), span.bottom()));
                }
            });
    });
    let whole = spans.last().map_or(0.0, |s| s.1) - spans.first().map_or(0.0, |s| s.0);
    let shown: Vec<usize> = (0..spans.len())
        .filter(|&k| {
            let (top, bottom) = spans[k];
            (top + bottom) / 2.0 > list.top() && (top + bottom) / 2.0 < list.bottom()
        })
        .collect();
    let part = match (shown.first(), shown.last()) {
        _ if whole <= body.height() + 0.5 => None,
        (Some(a), Some(b)) => Some((a + 1, b + 1)),
        // An open clause taller than the list.
        _ => seen.or(Some((1, 1))),
    };
    if part != seen {
        ui.data_mut(|d| d.insert_temp(seen_id, part));
        ui.ctx().request_repaint();
    }
    if let Some((from, to)) = seen {
        let strip = Rect::from_min_max(pos2(body.left(), list.bottom()), body.max);
        ui.painter().rect_filled(strip, 0, color::SURFACE_SUNKEN);
        let mut parts = Vec::new();
        for (key, left) in [
            ("sheet-above", from.saturating_sub(1)),
            ("sheet-below", n.saturating_sub(to)),
        ] {
            if left > 0 {
                parts.push(says(i18n, key, &[("n", left.to_string())]));
            }
        }
        let layout = Layout::centered_and_justified(egui::Direction::LeftToRight);
        cell(ui, ("sheet-strip", mine), strip, layout, |ui| {
            let ink = color::TEXT_MUTED;
            line_of(ui, &parts.join(" · "), sans_semibold(size::SMALL), ink);
        });
    }
}

/// The head of a sheet: whose it is, how many lines, and, clicked, that clauses go to it.
#[allow(clippy::too_many_arguments)]
fn head(
    ui: &mut Ui,
    rect: Rect,
    dim: Dim,
    c: &Cast<'_>,
    mine: bool,
    active: bool,
    title: &str,
    st: &mut TableUi,
) {
    let i18n = c.i18n;
    let at = Rect::from_min_size(rect.min, vec2(rect.width(), dim.head));
    let resp = ui.interact(at, ui.scope_id().with(("sheet-head", mine)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, title));
    let fill = if active {
        color::ACCENT_SOFT
    } else if resp.hovered() || resp.has_focus() {
        color::SURFACE_HOVER
    } else {
        color::SURFACE_SUNKEN
    };
    ui.painter().rect(
        at,
        0,
        fill,
        Stroke::new(1.0, color::BORDER_STRONG),
        StrokeKind::Inside,
    );
    if active {
        let line = Rect::from_min_max(pos2(at.left(), at.bottom() - 3.0), at.max);
        ui.painter().rect_filled(line, 0, color::ACCENT);
    }
    let inside = at.shrink2(vec2(space::MD, 0.0));
    let left = cell(ui, ("sheet-of", mine), inside, from_right(), |ui| {
        let other = country_name(i18n, c.other);
        let text = says(i18n, "sheet-on-account", &[("country", other.clone())]);
        let tip = says(i18n, "sheet-on-account-tip", &[("country", other)]);
        // Over the clauses' figures.
        ui.add_space(control::HEIGHT_SM);
        let small = sans(size::SMALL);
        if width_of(ui, &text, small.clone()) < inside.width() * 0.36 {
            line_of(ui, &text, small, color::TEXT_MUTED)
                .on_hover_text(bf_ui_kit::tooltip_text(&tip));
        }
        ui.min_rect().left()
    });
    let mut x = inside.left();
    let flag = c.flags.zip(c.world).and_then(|(flags, w)| {
        let tag = if mine { c.me } else { c.other };
        Some((flags, w.countries.iter().find(|k| k.tag() == tag)?))
    });
    if let Some((flags, country)) = flag {
        let high = 18.0;
        let r = Rect::from_min_size(pos2(x, at.center().y - high / 2.0), vec2(high * 1.5, high));
        crate::flags::paint_flag(ui, r, flags, country, color::BORDER_STRONG);
        x = r.right() + space::SM;
    }
    let room = left - x - space::SM;
    let font = stamp(size::BODY_LG);
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), font, color::TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let galley = ui.painter().layout_job(job);
    let y = at.center().y - galley.size().y / 2.0;
    ui.painter().galley(pos2(x, y), galley, color::TEXT);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let resp = if active {
        resp
    } else {
        resp.on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("sheet-make-active")))
    };
    let letter = if mine { 'A' } else { 'S' };
    if resp.clicked() || keys::single(ui, &format!("treaty.side.{mine}"), letter, at) {
        st.theirs = !mine;
    }
}

/// What is wrong with a clause, in a few words, and whether the other side has no price for it.
fn trouble(c: &Cast<'_>, w: Option<&Weighed>, p: &Proposal, ci: usize) -> Option<(String, bool)> {
    let i18n = c.i18n;
    let (note, _) = known(w, p, ci)?;
    let w = w?;
    if note.at_sight.iter().any(|a| a.over > Fixed::ZERO) {
        return Some((i18n.tr("sheet-no-cash"), false));
    }
    if note.unrecognised {
        return Some((i18n.tr("sheet-unrecognised"), false));
    }
    if note.empty.is_some() {
        return Some((i18n.tr("sheet-nothing"), false));
    }
    if !note.limits.is_empty() {
        return Some((i18n.tr("sheet-off-limits"), false));
    }
    let (_, land) = w
        .veto
        .as_ref()
        .filter(|(k, _)| *k == ci && w.bar == Some(Bar::Land))?;
    Some((
        if land.is_empty() {
            i18n.tr("sheet-veto-other")
        } else {
            let land = named_states(i18n, c.world, land);
            // The line already names them when all it cedes is refused.
            if phrase(c, &p.clauses[ci], true, false).0.contains(&land) {
                i18n.tr("sheet-veto-all")
            } else {
                says(i18n, "sheet-veto-land", &[("land", land)])
            }
        },
        true,
    ))
}

/// A clause of a sheet: its line and, open, what can be set in it. Returns the room it took.
#[allow(clippy::too_many_arguments)]
fn clause(
    ui: &mut Ui,
    dim: Dim,
    c: &Cast<'_>,
    p: &Proposal,
    ci: usize,
    mine: bool,
    gutter: f32,
    st: &mut TableUi,
    edit: &mut Edit,
) -> Rect {
    let i18n = c.i18n;
    let cl = &p.clauses[ci];
    let open = st.open == Some(ci);
    let note = known(c.weighed, p, ci);
    let wrong = trouble(c, c.weighed, p, ci);
    let vetoed = wrong.as_ref().is_some_and(|(_, veto)| *veto);
    let (text, value) = phrase(c, cl, mine, open);
    let wide = ui.available_width() - gutter;
    let under = ui.painter().add(Shape::Noop);
    let (rect, _) = ui.allocate_exact_size(vec2(wide, dim.line), Sense::hover());
    let trash = control::HEIGHT_SM;
    let handle = Rect::from_min_max(
        rect.min,
        pos2(rect.right() - trash - space::XS, rect.bottom()),
    );
    let resp = ui.interact(
        handle,
        ui.scope_id().with(("treaty-line", ci)),
        Sense::click_and_drag(),
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &text));
    resp.dnd_set_drag_payload(Carried::Placed(ci));
    // The figure, its column; then what is wrong; the phrase has the rest.
    let right = handle.right() - space::SM;
    let (figure, ink) = match note {
        _ if vetoed => (i18n.tr("sheet-veto"), color::DANGER),
        None => ("…".to_owned(), color::TEXT_MUTED),
        Some((_, 0.0)) => ("—".to_owned(), color::TEXT_MUTED),
        Some((_, v)) => {
            let sign = if v > 0.0 { "+" } else { "−" };
            (
                format!("{sign}{}", i18n.compact_short(v.abs())),
                color::TEXT,
            )
        }
    };
    let y = rect.center().y;
    let font = if vetoed {
        sans_semibold(size::SMALL)
    } else {
        typed(size::BODY)
    };
    ui.painter()
        .text(pos2(right, y), Align2::RIGHT_CENTER, figure, font, ink);
    let left = rect.left() + space::MD;
    let mut room = right - VALUE_W - left;
    if let Some((why, _)) = &wrong {
        let font = sans_semibold(size::SMALL);
        let need = width_of(ui, why, font.clone());
        let phrase_w = width_of(ui, &text, sans_semibold(size::BODY));
        // The figure's column already says the veto: its reason shows with room for both.
        if !vetoed || phrase_w + space::LG + need <= room {
            let x = (left + phrase_w + space::LG).min(left + room - need);
            ui.painter()
                .text(pos2(x, y), Align2::LEFT_CENTER, why, font, color::DANGER);
            room = x - space::LG - left;
        }
    }
    let galley = ui
        .painter()
        .layout_job(phrase_job(ui, &text, &value, room, color::TEXT));
    let at = pos2(left, y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, color::TEXT);
    let button = Rect::from_min_max(pos2(rect.right() - trash, rect.top()), rect.max);
    cell(ui, ("treaty-off", ci), button, row(), |ui| {
        take_off(ui, i18n, ci, edit);
    });
    let hovered = resp.hovered() || resp.has_focus();
    let resp = resp.on_hover_cursor(CursorIcon::Grab).on_hover_ui(|ui| {
        let mark = if note.is_some_and(|(n, v)| v == 0.0 && n.idle.is_none()) && !vetoed {
            Some(i18n.tr(if c.weighed.is_some_and(|w| w.own.is_some()) {
                "sheet-own-clause"
            } else {
                "sheet-no-weight"
            }))
        } else {
            wrong.as_ref().map(|(why, _)| why.clone())
        };
        bf_ui_kit::body(ui, &text);
        bf_ui_kit::small(ui, &i18n.tr(&format!("clause-{}-effect", cl.kind.key())));
        if let Some(mark) = mark {
            bf_ui_kit::small(ui, &mark);
        }
        if let Some((n, _)) = note {
            if n.idle.is_some() || n.empty.is_some() || !n.stills.is_empty() {
                standing(ui, i18n, n, true);
            }
            if let Some(a) = n.at_sight.first() {
                bf_ui_kit::small(ui, &at_sight_tip(i18n, a));
            }
        }
    });
    let n = (ci + 1).to_string();
    let key = keys::item(ui, 'F', format!("treaty.open.{ci}"), &n, handle);
    let opened_id = egui::Id::unique("treaty-opened");
    if resp.clicked() || key {
        st.open = (!open).then_some(ci);
        st.states_of = None;
        ui.data_mut(|d| d.remove::<(usize, f64)>(opened_id));
    }
    let mut whole = rect;
    if open {
        let inner = ui
            .allocate_ui_with_layout(vec2(wide, 0.0), Layout::top_down(Align::Min), |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: space::MD as i8,
                        right: space::SM as i8,
                        top: 0,
                        bottom: space::SM as i8,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = space::XS;
                        settings(ui, c, p, ci, mine, st, edit);
                    });
            })
            .response
            .rect;
        whole.max.y = inner.bottom();
    }
    // The paper under the line: vetoed, just come in, open or under the pointer.
    let now = ui.input(|i| i.time);
    let lit = st
        .flash
        .filter(|(k, since)| *k == ci && now - since < FLASH)
        .map(|(_, since)| now - since);
    // Opened from anywhere, by a click, by "review" or by a drop: it comes into view.
    if open {
        let since = match ui.data(|d| d.get_temp::<(usize, f64)>(opened_id)) {
            Some((k, since)) if k == ci => since,
            _ => {
                ui.data_mut(|d| d.insert_temp(opened_id, (ci, now)));
                now
            }
        };
        if now - since < 0.3 {
            ui.scroll_to_rect(whole, None);
            ui.ctx().request_repaint();
        }
    }
    let mut fill = if vetoed {
        color::DANGER_SOFT
    } else if hovered || open {
        color::SURFACE_HOVER.gamma_multiply(if open { 0.45 } else { 1.0 })
    } else {
        Color32::TRANSPARENT
    };
    if let Some(t) = lit {
        fill = color::ACCENT_SOFT;
        if t < 0.3 && !open {
            ui.scroll_to_rect(whole, None);
        }
        ui.ctx().request_repaint();
    }
    let mut shapes = vec![Shape::rect_filled(whole, 0, fill)];
    if vetoed {
        let bar = Rect::from_min_size(whole.min, vec2(4.0, whole.height()));
        shapes.push(Shape::rect_filled(bar, 0, color::DANGER));
    }
    let rule = [whole.left_bottom(), whole.right_bottom()];
    shapes.push(Shape::line_segment(rule, Stroke::new(1.0, color::BORDER)));
    ui.painter().set(under, Shape::Vec(shapes));
    whole
}

/// One control of an open clause, kept whole when the row wraps: its name and its stepper.
pub(super) fn control<R>(ui: &mut Ui, label: &str, wide: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let font = sans(size::SMALL);
    let w = width_of(ui, label, font.clone()) + space::SM + wide;
    ui.allocate_ui_with_layout(vec2(w, control::HEIGHT_SM), row(), |ui| {
        ui.spacing_mut().item_spacing.x = space::SM;
        ui.label(RichText::new(label).font(font).color(color::TEXT_MUTED));
        add(ui)
    })
    .inner
}

/// What can be set in the open clause: its parameters, its states, the side that gives it.
fn settings(
    ui: &mut Ui,
    c: &Cast<'_>,
    p: &Proposal,
    ci: usize,
    mine: bool,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let i18n = c.i18n;
    let cl = &p.clauses[ci];
    let key = cl.kind.key();
    let gdp = if mine { c.my_gdp } else { c.other_gdp };
    let n = (ci + 1).to_string();
    let def = c.cat.get(key);
    let supply = matches!(cl.kind, ClauseKind::Supply { .. });
    let note = known(c.weighed, p, ci).map(|(n, _)| n);
    let contract = note.and_then(|n| n.supply.as_ref());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::LG, space::XS);
        super::supply_terms::controls(ui, c, cl, (ci, mine), contract, st, edit);
        for (row, (name, value)) in bf_sim::treaty::params(&cl.kind).into_iter().enumerate() {
            let limit = def.filter(|_| !supply);
            let Some(l) = limit.and_then(|d| d.limits.iter().find(|l| l.param == name)) else {
                continue;
            };
            let of_gdp = matches!(l.unit, LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly);
            let by = if of_gdp { gdp } else { 1.0 };
            let (lo, hi, step) = (f(l.min) * by, f(l.max) * by, f(l.step) * by);
            let v = f(value);
            let shown = match l.unit {
                _ if of_gdp && gdp <= 0.0 => "—".into(),
                LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly => {
                    pct(i18n, v / gdp * 100.0, 1)
                }
                LimitUnit::Fraction => pct(i18n, v * 100.0, if f(l.step) < 0.01 { 1 } else { 0 }),
                LimitUnit::Years => i18n.int(v.round() as i64),
            };
            let mut label = param_name(i18n, key, name);
            if of_gdp {
                label = says(i18n, "sheet-param-of-gdp", &[("param", label)]);
            }
            let value_w = super::gov_ui::STEP_VALUE_W;
            let wide = value_w + 2.0 * control::HEIGHT_SM + 2.0 * space::XS;
            let out = control(ui, &label, wide, |ui| {
                super::gov_ui::stepper_typed(
                    ui,
                    &shown,
                    value_w,
                    &label,
                    v > lo + step / 2.0,
                    v < hi - step / 2.0 && step > 0.0,
                    super::gov_ui::StepTips {
                        family: 'V',
                        id: &format!("treaty.param.{ci}.{name}"),
                        row,
                    },
                    param_typed(i18n, l.unit, gdp, v, lo, hi),
                )
            });
            // A number typed is in the unit shown, and lands on the clause's steps.
            let x = match out {
                super::gov_ui::StepOut::None => None,
                super::gov_ui::StepOut::Step(d) => Some(v + f64::from(d) * step),
                super::gov_ui::StepOut::Set(t) => {
                    let x = match l.unit {
                        LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly => t / 100.0 * gdp,
                        LimitUnit::Fraction => t / 100.0,
                        LimitUnit::Years => t,
                    };
                    Some(if step > 0.0 {
                        lo + ((x - lo) / step).round() * step
                    } else {
                        x
                    })
                }
            };
            if let Some(x) = x {
                edit.param = Some((ci, name, Fixed::from_f64_lossy(x.clamp(lo, hi))));
            }
        }
        if let ClauseKind::Debt { terms: Some(t) } = &cl.kind {
            let text = says(
                i18n,
                "table-annuity",
                &[("money", money(i18n, f(t.annuity)))],
            );
            let w = width_of(ui, &text, sans(size::SMALL));
            ui.allocate_ui_with_layout(vec2(w, control::HEIGHT_SM), row(), |ui| {
                bf_ui_kit::small(ui, &text);
            });
        }
        if let ClauseKind::Recognition { border } = &cl.kind {
            let mut on = *border;
            let b = ui.checkbox(&mut on, i18n.tr("table-recognition-border"));
            if keys::item(ui, 'B', format!("treaty.border.{ci}"), &n, b.rect) {
                edit.border = Some((ci, !*border));
            } else if b.changed() {
                edit.border = Some((ci, on));
            }
        }
        states(ui, c, cl, ci, mine, st, edit);
        if may_swap(cl) {
            swap_button(ui, c, mine, ci, edit);
        }
        let b = Button::ghost(&i18n.tr("sheet-remove"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() {
            edit.remove = Some(ci);
        }
    });
    revision_lines(ui, i18n, &cl.kind);
    super::supply_terms::effects(ui, c, cl, (ci, mine), p.term_years, contract, edit);
    if let Some(note) = note {
        if note.idle.is_some() || note.empty.is_some() || !note.stills.is_empty() {
            standing(ui, i18n, note, true);
        }
        // One link for each agreement: the one that already does it, or those a union stills.
        let held = note.empty.and_then(Empty::agreement);
        for id in held.into_iter().chain(note.stills.iter().copied()) {
            let b = Button::ghost(&i18n.tr("out-agreement"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() {
                edit.agreement = Some(id);
            }
        }
        // A contract says how far it can go, and how to go back.
        for param in note.limits.iter().filter(|_| !supply) {
            let param = param_name(i18n, key, param);
            bf_ui_kit::warn(ui, &says(i18n, "table-out-of-limits", &[("param", param)]));
        }
        if note.unrecognised {
            bf_ui_kit::warn(ui, &i18n.tr("table-unrecognised"));
        }
    }
}

/// The states of a clause: picked on the map, or by name from a list over the sheets.
#[allow(clippy::too_many_arguments)]
fn states(
    ui: &mut Ui,
    c: &Cast<'_>,
    cl: &Clause,
    ci: usize,
    mine: bool,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let i18n = c.i18n;
    let (Some(named), Some(world)) = (states_of(&cl.kind), c.world) else {
        return;
    };
    let giver = if mine { c.me } else { c.other };
    let of_giver = world.states_of(giver);
    if of_giver.is_empty() {
        return;
    }
    let picked: BTreeSet<&str> = named.iter().map(String::as_str).collect();
    let n = (ci + 1).to_string();
    let b = Button::secondary(&i18n.tr("sheet-states-map"))
        .size(ButtonSize::Small)
        .icon(Icon::Map)
        .show(ui)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("pick-on-map-tip")));
    if b.clicked() || keys::item(ui, 'Q', format!("pick.treaty.states.{ci}"), &n, b.rect) {
        st.pick = Some(Request::states(
            Purpose::ClauseStates {
                clause: ci,
                kind: cl.kind.key().to_owned(),
                giver: giver.to_owned(),
            },
            of_giver
                .iter()
                .filter(|s| picked.contains(s.def.key.as_str()))
                .map(|s| s.def.id),
        ));
    }
    let b = Button::secondary(&i18n.tr("sheet-states-list"))
        .size(ButtonSize::Small)
        .menu()
        .show(ui);
    let mut open = st.states_of == Some(ci);
    let was = open;
    Popup::from_response(&b)
        .open_bool(&mut open)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(280.0)
        .show(|ui| {
            let shown = ListTools::new("clause-states", of_giver.iter().enumerate().collect())
                .in_popup()
                .filter(i18n.tr("list-marked"), |(_, s)| {
                    picked.contains(s.def.key.as_str())
                })
                .show(ui, i18n, |(_, s)| state_name(i18n, &s.def));
            let in_sight = shown
                .iter()
                .filter(|(_, s)| picked.contains(s.def.key.as_str()));
            list_tools::marked_out_of_sight(ui, i18n, picked.len(), in_sight.count());
            egui::ScrollArea::vertical()
                .id_salt(("treaty-states", ci))
                .max_height(260.0)
                .show(ui, |ui| {
                    for (k, s) in shown {
                        let mut on = picked.contains(s.def.key.as_str());
                        let b = ui.checkbox(&mut on, state_name(i18n, &s.def));
                        let id = format!("treaty.state.{ci}.{}", s.def.key);
                        let typed = keys::item(ui, 'G', id, &(k + 1).to_string(), b.rect);
                        if b.changed() || typed {
                            edit.toggle_state = Some((ci, s.def.key.clone()));
                        }
                    }
                });
        });
    if was && !open {
        st.states_of = None;
    }
    if b.clicked() || keys::item(ui, 'E', format!("treaty.states.{ci}"), &n, b.rect) {
        st.states_of = (!was).then_some(ci);
        // Each opening starts from the whole list, not from what was searched for another clause.
        list_tools::clear(ui.ctx(), "clause-states");
    }
}

/// How a slip of the tray stands: ready to be taken, or off because it changes nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slip {
    Ready,
    /// Opens the list of those that change nothing.
    More,
    Off,
    /// Off because an agreement in force already does it: a click opens that agreement.
    Agreed,
}

/// Why the tray does not offer a clause.
#[derive(Clone, Copy)]
enum Off {
    /// Signing it changes nothing in the game yet (`ClauseCatalogue::idle`).
    Idle(&'static str),
    /// It would change nothing between these two today.
    Empty(Empty),
}

impl Off {
    fn agreement(self) -> Option<u32> {
        match self {
            Off::Idle(_) => None,
            Off::Empty(e) => e.agreement(),
        }
    }
}

/// A clause of the tray in `rect`: its name and, `under` it, why it does nothing.
fn slip(ui: &mut Ui, rect: Rect, label: &str, under: Option<&str>, how: Slip) -> egui::Response {
    let sense = match how {
        Slip::Off => Sense::hover(),
        Slip::More | Slip::Agreed => Sense::click(),
        Slip::Ready => Sense::click_and_drag(),
    };
    let resp = ui.interact(rect, ui.scope_id().with(("treaty-slip", label)), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, how != Slip::Off, label));
    let (fill, line, ink) = match how {
        Slip::Ready | Slip::More | Slip::Agreed if resp.hovered() || resp.has_focus() => {
            (color::SURFACE_HOVER, color::ACCENT, color::TEXT)
        }
        Slip::Off | Slip::Agreed => (color::SURFACE_SUNKEN, color::BORDER, color::TEXT_MUTED),
        Slip::Ready | Slip::More => (color::SURFACE_RAISED, color::BORDER_STRONG, color::TEXT),
    };
    ui.painter()
        .rect(rect, 0, fill, Stroke::new(1.0, line), StrokeKind::Inside);
    let mut inside = rect.shrink2(vec2(space::SM, 0.0));
    if how == Slip::Ready {
        for x in [-2.5, 2.5] {
            for y in [-5.0, 0.0, 5.0] {
                let at = pos2(inside.left() + 4.0 + x, rect.center().y + y);
                ui.painter().circle_filled(at, 1.2, color::TEXT_MUTED);
            }
        }
        inside.min.x += GRIP;
    }
    if how == Slip::More {
        let (x, y) = (inside.right() - 6.0, rect.center().y - 2.0);
        let tip = vec![pos2(x - 4.0, y), pos2(x + 4.0, y), pos2(x, y + 5.0)];
        ui.painter()
            .add(Shape::convex_polygon(tip, ink, Stroke::NONE));
        inside.max.x -= GRIP;
    }
    let cut = |text: &str, font: FontId| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(inside.width());
        ui.painter().layout_job(job)
    };
    let mut lines = vec![cut(label, sans_medium(size::BODY))];
    if let Some(under) = under {
        lines.push(cut(under, sans(size::SMALL)));
    }
    let high: f32 = lines.iter().map(|g| g.size().y).sum();
    let mut y = rect.center().y - high / 2.0;
    for g in lines {
        let x = inside.center().x - g.size().x / 2.0;
        let h = g.size().y;
        ui.painter().galley(pos2(x, y), g, ink);
        y += h;
    }
    resp
}

/// Room of the six dots of what can be dragged.
const GRIP: f32 = 16.0;

/// The clauses to put on the table, by subject: a click puts one on the active sheet. One row of
/// one height in every drawer; the clauses that do nothing yet fold into the last slip when they
/// do not fit, and open over the sheets.
fn tray(ui: &mut Ui, rect: Rect, dim: Dim, c: &Cast<'_>, st: &mut TableUi, edit: &mut Edit) {
    let i18n = c.i18n;
    ui.painter().rect(
        rect,
        0,
        dossier::FOLDER,
        Stroke::new(1.0, dossier::FOLDER_EDGE),
        StrokeKind::Inside,
    );
    let inside = rect.shrink2(vec2(space::SM, 0.0));
    let line =
        |top: f32, h: f32| Rect::from_min_size(pos2(inside.left(), top), vec2(inside.width(), h));
    let first = line(rect.top(), dim.tabs);
    let title = i18n.tr("sheet-clauses");
    if dim.beside {
        cell(ui, "tray-title", first, row(), |ui| {
            line_of(ui, &title, stamp(size::BODY_LG), color::TEXT);
        });
        let to = line(first.bottom(), control::HEIGHT_SM);
        cell(ui, "tray-to", to, row(), |ui| puts_in(ui, c, true, st));
        let tabs = line(to.bottom() + space::XS, dim.tabs);
        cell(ui, "tray-tabs", tabs, row(), |ui| {
            drawers(ui, i18n, dim, st)
        });
    } else {
        cell(ui, "tray-tabs", first, row(), |ui| {
            if inside.width() > 760.0 {
                line_of(ui, &title, stamp(size::BODY_LG), color::TEXT);
            }
            puts_in(ui, c, false, st);
            ui.add_space(space::SM);
            drawers(ui, i18n, dim, st);
        });
    }
    let mut ready = Vec::new();
    let mut off = Vec::new();
    for def in &c.cat.clauses {
        if !DRAFTABLE.contains(&def.key.as_str()) || Drawer::of(&def.key) != st.drawer {
            continue;
        }
        let shut = c.weighed.and_then(|w| {
            let found = w.shut.iter().find(|(key, _)| *key == def.key);
            Some(found?.1)
        });
        match (c.cat.idle(&def.key), shut) {
            (Some(why), _) => off.push((def, Off::Idle(why))),
            (None, Some(e)) => off.push((def, Off::Empty(e))),
            (None, None) => ready.push(def),
        }
    }
    let top = if dim.beside {
        first.bottom() + control::HEIGHT_SM + dim.tabs + space::MD
    } else {
        first.bottom()
    };
    let gap = space::XS + 2.0;
    let name = |key: &str| i18n.tr(&format!("clause-{key}"));
    let reason = |why: Off| match why {
        Off::Idle(why) => i18n.tr(&format!("sheet-idle-{why}")),
        Off::Empty(Empty::Union { .. }) => i18n.tr("sheet-shut-union"),
        Off::Empty(Empty::Tariff { .. }) => i18n.tr("sheet-shut-tariff"),
        Off::Empty(_) => i18n.tr("sheet-shut-agreed"),
    };
    // Where the slips lie: a column beside the sheets, or a row, of one width while every name fits
    // in it and otherwise each as wide as its own.
    let slots = |needs: &[f32]| -> Vec<Rect> {
        let n = needs.len();
        if dim.beside {
            return (0..n)
                .map(|k| line(top + k as f32 * (dim.chip + gap), dim.chip))
                .collect();
        }
        let room = inside.width() - gap * n.saturating_sub(1) as f32;
        let even = (room / n.max(1) as f32).min(290.0);
        let sum: f32 = needs.iter().sum();
        let mut x = inside.left();
        needs
            .iter()
            .map(|need| {
                let wide = if needs.iter().all(|w| *w <= even) {
                    even
                } else if sum <= room {
                    need + (room - sum) / n as f32
                } else {
                    need * room / sum
                };
                let at = Rect::from_min_size(pos2(x, top), vec2(wide, dim.chip));
                x += wide + gap;
                at
            })
            .collect()
    };
    let around = 2.0 * space::SM;
    let label = i18n.tr_args("sheet-idle", &[("n", Arg::Num(off.len() as f64))]);
    let mut needs: Vec<f32> = ready
        .iter()
        .map(|d| width_of(ui, &name(&d.key), sans_medium(size::BODY)) + GRIP + around)
        .collect();
    let all: Vec<f32> = {
        let of_off = off.iter().map(|(d, why)| {
            width_of(ui, &name(&d.key), sans_medium(size::BODY)).max(width_of(
                ui,
                &reason(*why),
                sans(size::SMALL),
            )) + around
        });
        needs.iter().copied().chain(of_off).collect()
    };
    let fits = slots(&all)
        .iter()
        .zip(&all)
        .all(|(r, need)| r.width() + 0.5 >= *need && r.bottom() <= rect.bottom() + 1.0);
    let places = if fits || off.is_empty() {
        slots(&all)
    } else {
        needs.push(width_of(ui, &label, sans_medium(size::BODY)) + GRIP + around);
        slots(&needs)
    };
    let mut pointed: Option<String> = None;
    for (k, (def, at)) in ready.iter().zip(&places).enumerate() {
        let b = slip(ui, *at, &name(&def.key), None, Slip::Ready)
            .on_hover_cursor(CursorIcon::Grab)
            .on_hover_ui(|ui| {
                bf_ui_kit::body(ui, &i18n.tr(&format!("clause-{}-effect", def.key)));
                let when = if def.once {
                    "table-once"
                } else {
                    "table-in-force"
                };
                bf_ui_kit::small(ui, &i18n.tr(when));
            });
        b.dnd_set_drag_payload(Carried::New(def.key.clone()));
        if binds_both(&def.key) && (b.hovered() || b.dragged()) {
            pointed = Some(def.key.clone());
        }
        let id = format!("treaty.pick.{}", def.key);
        let key = keys::item(ui, 'K', id, &(k + 1).to_string(), b.rect);
        if b.clicked() || key {
            edit.add = Some((!st.theirs, def.key.clone()));
        }
    }
    if over_both(ui) != pointed {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(OVER_BOTH), pointed));
        ui.ctx().request_repaint();
    }
    let effect = |ui: &mut Ui, key: &str, why: Off| {
        bf_ui_kit::body(ui, &i18n.tr(&format!("clause-{key}-effect")));
        bf_ui_kit::small(
            ui,
            &match why {
                Off::Idle(why) => i18n.tr(&format!("idle-{why}")),
                Off::Empty(e) => nothing(i18n, e),
            },
        );
        if why.agreement().is_some() {
            bf_ui_kit::small(ui, &i18n.tr("sheet-shut-open"));
        }
    };
    if fits {
        for (k, ((def, why), at)) in off.iter().zip(&places[ready.len()..]).enumerate() {
            let how = if why.agreement().is_some() {
                Slip::Agreed
            } else {
                Slip::Off
            };
            let b = slip(ui, *at, &name(&def.key), Some(&reason(*why)), how)
                .on_hover_ui(|ui| effect(ui, &def.key, *why));
            let Some(id) = why.agreement() else { continue };
            let n = (ready.len() + k + 1).to_string();
            let key = keys::item(ui, 'K', format!("treaty.agreed.{}", def.key), &n, b.rect);
            if b.clicked() || key {
                edit.agreement = Some(id);
            }
        }
    } else if let Some(at) = places.last().filter(|_| !off.is_empty()) {
        cell(ui, "tray-off", *at, Layout::default(), |ui| {
            let b =
                slip(ui, *at, &label, None, Slip::More).on_hover_cursor(CursorIcon::PointingHand);
            let n = (ready.len() + 1).to_string();
            if keys::item(ui, 'K', "treaty.idle".into(), &n, b.rect) {
                Popup::toggle_id(ui.ctx(), Popup::default_response_id(&b));
            }
            Popup::menu(&b)
                .align(egui::RectAlign::TOP_END)
                .width(320.0)
                .show(|ui| {
                    for (def, why) in &off {
                        line_of(ui, &name(&def.key), sans_medium(size::BODY), color::TEXT)
                            .on_hover_ui(|ui| effect(ui, &def.key, *why));
                        // The slip that opened the list already says "no effect".
                        let said = reason(*why);
                        let said = said.split_once(": ").map_or(&*said, |(_, why)| why);
                        line_of(ui, said, sans(size::SMALL), color::TEXT_MUTED);
                        if let Some(id) = why.agreement() {
                            let b = Button::ghost(&i18n.tr("out-agreement"))
                                .size(ButtonSize::Small)
                                .show(ui);
                            if b.clicked() {
                                edit.agreement = Some(id);
                                ui.close();
                            }
                        }
                    }
                });
        });
    }
}

/// Which side a clicked clause goes to; a click changes it. As wide as its longest reading, so that
/// what stands after it stays.
fn puts_in(ui: &mut Ui, c: &Cast<'_>, whole: bool, st: &mut TableUi) {
    let i18n = c.i18n;
    let to = |tag: &str| {
        says(
            i18n,
            "sheet-puts-in",
            &[("country", country_name(i18n, tag))],
        )
    };
    let labels = [to(c.me), to(c.other), i18n.tr("sheet-puts-in-both")];
    let font = sans_medium(size::SMALL);
    let widest = labels
        .iter()
        .map(|l| width_of(ui, l, font.clone()))
        .fold(0.0, f32::max);
    let label = if over_both(ui).is_some() {
        &labels[2]
    } else {
        &labels[usize::from(st.theirs)]
    };
    let wide = if whole {
        f32::INFINITY
    } else {
        widest + 2.0 * space::MD + 24.0
    };
    let b = Button::secondary(label)
        .size(ButtonSize::Small)
        .icon(Icon::Swap)
        .width(wide)
        .show(ui)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("sheet-puts-in-tip")));
    if b.clicked() {
        st.theirs = !st.theirs;
    }
}

/// The drawers: with their names when they fit, and always in the tip.
fn drawers(ui: &mut Ui, i18n: &I18n, dim: Dim, st: &mut TableUi) {
    let name = |d: Drawer| {
        i18n.tr(&match d {
            Drawer::Politics => "sheet-drawer-politics".to_owned(),
            d => format!("table-drawer-{}", d.key()),
        })
    };
    let font = sans_medium(size::SMALL);
    const MARK: f32 = 18.0;
    let pad = space::SM;
    ui.spacing_mut().item_spacing.x = space::XXS;
    let named: f32 = Drawer::ALL
        .iter()
        .map(|d| width_of(ui, &name(*d), font.clone()) + MARK + 3.0 * pad + space::XXS)
        .sum();
    let with_names = named <= ui.available_width();
    let even = ui.available_width() / Drawer::ALL.len() as f32 - space::XXS;
    let high = dim.tabs - space::SM;
    for (k, d) in Drawer::ALL.into_iter().enumerate() {
        let label = name(d);
        let wide = if with_names {
            width_of(ui, &label, font.clone()) + MARK + 3.0 * pad
        } else {
            even.min(52.0)
        };
        let (rect, resp) = ui.allocate_exact_size(vec2(wide, high), Sense::click());
        let on = st.drawer == d;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
        let fill = if on {
            color::SURFACE_RAISED
        } else if resp.hovered() || resp.has_focus() {
            dossier::FOLDER_HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 0, fill);
        if on {
            let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.max);
            ui.painter().rect_filled(foot, 0, color::ACCENT);
        }
        let ink = if on {
            color::TEXT
        } else {
            dossier::INK_MUTED_ON_FOLDER
        };
        let x = if with_names {
            rect.left() + pad + MARK / 2.0
        } else {
            rect.center().x
        };
        let mark = Rect::from_center_size(pos2(x, rect.center().y), vec2(MARK, MARK));
        paint_icon(ui, d.icon(), mark, ink);
        if with_names {
            let at = pos2(mark.right() + pad, rect.center().y);
            ui.painter()
                .text(at, Align2::LEFT_CENTER, &label, font.clone(), ink);
        }
        let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        let resp = if with_names {
            resp
        } else {
            resp.on_hover_text(bf_ui_kit::tooltip_text(&label))
        };
        let id = format!("treaty.drawer.{}", d.key());
        if resp.clicked() || keys::item(ui, 'T', id, &(k + 1).to_string(), rect) {
            st.drawer = d;
        }
    }
}

/// The foot: what holds the proposal back or what the other side would sign, what is paid at once,
/// and the button that sends it.
#[allow(clippy::too_many_arguments)]
fn send(
    ui: &mut Ui,
    rect: Rect,
    c: &Cast<'_>,
    p: &Proposal,
    w: Option<&Weighed>,
    mark: Mark,
    st: &TableUi,
    edit: &mut Edit,
) -> Option<Ask> {
    let i18n = c.i18n;
    let refusal = match w {
        Some(w) => w
            .refusal()
            .filter(|r| !(c.countering && *r == "table-refusal-cooldown")),
        None if p.clauses.is_empty() => Some("table-refusal-empty"),
        None => Some("table-weighing"),
    };
    let as_is = w.is_some_and(Weighed::unchanged);
    let mut ask = None;
    let left = cell(ui, "send", rect, from_right(), |ui| {
        let refused = mark == Mark::No && st.preview.is_none();
        let label = i18n.tr(if as_is {
            "table-accept-as-is"
        } else if c.countering {
            "table-send-counter"
        } else if refused && refusal.is_none() {
            "sheet-propose-anyway"
        } else {
            "table-propose"
        });
        let b = if refused {
            Button::secondary(&label)
        } else {
            Button::primary(&label)
        };
        let deadline = says(
            i18n,
            "table-deadline",
            &[
                ("weeks", c.deadline_weeks.to_string()),
                ("country", country_name(i18n, c.other)),
            ],
        );
        let tip = if as_is {
            i18n.tr("table-accept-confirm")
        } else {
            deadline
        };
        let go = b
            .size(ButtonSize::Medium)
            .icon(if as_is { Icon::Check } else { Icon::Letter })
            .enabled(refusal.is_none())
            .show(ui)
            .on_hover_text(bf_ui_kit::tooltip_text(&tip));
        if refusal.is_none() && (go.clicked() || keys::single(ui, "treaty.propose", 'P', go.rect)) {
            ask = Some(if as_is { Ask::AcceptAsIs } else { Ask::Send });
        }
        if c.countering {
            let back = Button::ghost(&i18n.tr("table-counter-drop"))
                .size(ButtonSize::Medium)
                .show(ui);
            if back.clicked() || keys::single(ui, "treaty.counter.drop", 'N', back.rect) {
                ask = Some(Ask::DropCounter);
            }
        }
        let paid: f64 = p
            .clauses
            .iter()
            .filter(|cl| a_gives(p, cl))
            .map(|cl| match &cl.kind {
                ClauseKind::Payment { amount } => f(*amount),
                _ => 0.0,
            })
            .sum();
        if paid > 0.0 {
            let mine = w.and_then(|w| {
                let all = w.notes.iter().flat_map(|n| &n.at_sight);
                all.clone().find(|a| a.payer == c.me)
            });
            let money = money_short(i18n, paid);
            let text = match mine {
                Some(a) => says(
                    i18n,
                    "sheet-at-sight-cash",
                    &[
                        ("money", money),
                        ("limit", money_short(i18n, a.cash + a.credit)),
                    ],
                ),
                None => says(i18n, "sheet-at-sight", &[("money", money)]),
            };
            let label = line_of(ui, &text, sans(size::BODY), color::TEXT);
            if let Some(a) = mine {
                label.on_hover_text(bf_ui_kit::tooltip_text(&at_sight_tip(i18n, a)));
            }
        }
        ui.min_rect().left()
    });
    let rest = Rect::from_min_max(rect.min, pos2(left - space::MD, rect.bottom()));
    cell(ui, "send-why", rest, row(), |ui| {
        let counters = w.is_some_and(|w| matches!(w.likely, Some(Likely::Counter(_))));
        if counters && c.round < ROUNDS && refusal.is_none() {
            let label = says(
                i18n,
                "sheet-use-counter",
                &[("country", country_name(i18n, c.other))],
            );
            let b = Button::secondary(&label).size(ButtonSize::Medium).show(ui);
            if b.clicked() || keys::single(ui, "treaty.likely", 'U', b.rect) {
                ask = Some(Ask::TakeCounter);
            }
        } else if let Some(r) = refusal.filter(|r| *r != "table-weighing") {
            line_of(ui, &i18n.tr(r), sans(size::SMALL), color::TEXT_MUTED);
        } else if let Some(w) = w.filter(|_| refusal.is_none()) {
            turn(ui, c, p, levers(w, c.cat, c.my_gdp), edit);
        }
        // A country that ends is said beside the button that ends it.
        for gone in w.iter().flat_map(|w| &w.gone) {
            let text = super::treaty_table::takes_whole(i18n, gone);
            line_of(ui, &text, sans_medium(size::BODY), dossier::INK_TELEGRAM);
        }
    });
    ask
}

/// What would change the other side's mind, one button each.
fn turn(ui: &mut Ui, c: &Cast<'_>, p: &Proposal, by: Levers, edit: &mut Edit) {
    let i18n = c.i18n;
    if let Some(more) = by.pay {
        let label = says(i18n, "peace-offer", &[("money", money_short(i18n, more))]);
        let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
        if b.clicked() || keys::single(ui, "treaty.offer", 'U', b.rect) {
            edit.offer = Some(more);
        }
    }
    if let Some((ci, cl)) = by.drop.and_then(|ci| Some((ci, p.clauses.get(ci)?))) {
        let clause = i18n.tr(&format!("clause-{}", cl.kind.key()));
        let label = says(i18n, "peace-drop", &[("clause", clause)]);
        let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
        if b.clicked() || keys::single(ui, "treaty.veto.remove", 'I', b.rect) {
            edit.remove = Some(ci);
        }
    }
}

/// What a drop would do: a clause of the tray joins the side `mine`; one of the table changes sides
/// or, off the sheets, leaves.
fn landing(carried: &Carried, side: Option<bool>) -> Edit {
    let mut edit = Edit::default();
    match (carried, side) {
        (Carried::New(key), Some(mine)) => edit.add = Some((mine, key.clone())),
        (Carried::Placed(ci), Some(_)) => edit.swap = Some(*ci),
        (Carried::Placed(ci), None) => edit.remove = Some(*ci),
        (Carried::New(_), None) => {}
    }
    edit
}

/// Follows a clause being dragged: its slip under the pointer, the one place that would take it
/// outlined, and the draft the drop would make, for the answer above to read.
#[allow(clippy::too_many_arguments)]
fn carry(
    ui: &mut Ui,
    c: &Cast<'_>,
    p: &Proposal,
    zones: [Rect; 2],
    band: Rect,
    tray: Rect,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let carried = DragAndDrop::payload::<Carried>(ui.ctx());
    let at = ui.ctx().pointer_latest_pos();
    let (Some(carried), Some(at)) = (carried, at) else {
        st.preview = None;
        return;
    };
    let clip = ui.clip_rect();
    let seen = |r: Rect| clip.contains(at) && r.contains(at);
    let side = zones.iter().position(|z| seen(*z)).map(|i| i == 0);
    let (key, side, takes) = match &*carried {
        Carried::New(key) if binds_both(key) => {
            let over = side.is_some() || seen(band);
            // On either sheet or on the line itself it binds both.
            let side = over.then(|| side.unwrap_or(!st.theirs));
            (key.as_str(), side, over.then_some(band))
        }
        Carried::New(key) => (key.as_str(), side, side.map(|m| zones[usize::from(!m)])),
        Carried::Placed(ci) => {
            let Some(cl) = p.clauses.get(*ci) else {
                DragAndDrop::clear_payload(ui.ctx());
                return;
            };
            let from = a_gives(p, cl);
            let place = match side {
                Some(m) if m != from && may_swap(cl) => Some(zones[usize::from(!m)]),
                None if seen(tray) => Some(tray),
                _ => None,
            };
            (cl.kind.key(), side, place)
        }
    };
    if let Some(r) = takes {
        let line = Stroke::new(2.0, color::ACCENT);
        ui.painter().rect_stroke(r, 0, line, StrokeKind::Outside);
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    // Over a side the slip says who would do it.
    let label = match side.filter(|_| takes.is_some()) {
        Some(true) => sentence(c.i18n, "say", key, c.me, c.other, ""),
        Some(false) => sentence(c.i18n, "say", key, c.other, c.me, ""),
        None => c.i18n.tr(&format!("clause-{key}")),
    };
    egui::Area::new(ui.scope_id().with("treaty-carried"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(at + vec2(10.0, 6.0))
        .show(ui.ctx(), |ui| {
            let w = width_of(ui, &label, sans_medium(size::BODY)) + GRIP + 2.0 * space::SM;
            let (rect, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
            slip(ui, rect, &label, None, Slip::Ready);
        });
    let released = ui.input(|i| i.pointer.any_released());
    st.preview = takes.filter(|_| !released).map(|_| {
        let mut p = p.clone();
        landing(&carried, side).apply(&mut p, c.cat, c.my_gdp, c.other_gdp, c.weighed);
        p
    });
    if released {
        if takes.is_some() {
            *edit = landing(&carried, side);
        }
        DragAndDrop::clear_payload(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::treaty_view::{Account, AtSightNote};
    use bf_sim::treaty::Side;

    fn i18n() -> I18n {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n");
        I18n::load(&root, bf_i18n::Locale::En).expect("the texts")
    }

    /// Great Britain to France: each clause with who gives it, all with nothing against them.
    fn weighed(clauses: Vec<(ClauseKind, bool)>, theirs: f64, likely: Likely) -> Weighed {
        let clauses: Vec<Clause> = clauses
            .into_iter()
            .map(|(kind, mine)| Clause {
                kind,
                giver: if mine { Side::Senior } else { Side::Junior },
                receiver: if mine { Side::Junior } else { Side::Senior },
                until: None,
                note: None,
            })
            .collect();
        Weighed {
            other: "FRA".into(),
            me: Account::default(),
            other_account: Account {
                total: theirs,
                ..Account::default()
            },
            war_end: 0.0,
            answers: None,
            own: None,
            bar: None,
            veto: None,
            likely: Some(likely),
            loan: None,
            blocked: None,
            gone: Vec::new(),
            cannot: None,
            notes: vec![ClauseNote::default(); clauses.len()],
            shut: Vec::new(),
            year: 1930,
            goods: Default::default(),
            members: Vec::new(),
            war: None,
            standing: None,
            will: None,
            kept: None,
            proposal: Proposal {
                side_a: vec!["GBR".into()],
                side_b: vec!["FRA".into()],
                clauses,
                term_years: None,
                notice_years: 0,
            },
        }
    }

    fn payment() -> ClauseKind {
        ClauseKind::Payment {
            amount: Fixed::from_f64_lossy(1.0e9),
        }
    }

    fn cession() -> ClauseKind {
        ClauseKind::CedeStates {
            states: vec!["A".into(), "B".into(), "C".into()],
        }
    }

    fn read(w: &Weighed, round: u8, countering: bool) -> Outcome {
        outcome(&i18n(), None, w, "GBR", round, countering)
    }

    #[test]
    fn a_clause_that_changes_nothing_says_why_and_the_ways_out() {
        let clauses = vec![(payment(), true), (ClauseKind::Defence, false)];
        let mut w = weighed(clauses, 1.0e9, Likely::Accept);
        let mut acts_of = |e: Empty| {
            w.notes[1].empty = Some(e);
            let o = read(&w, 1, false);
            assert_eq!(o.mark, Mark::No);
            assert_eq!(o.line, nothing(&i18n(), e));
            o.acts.into_iter().map(|(_, a)| a).collect::<Vec<_>>()
        };
        let until = |ends| Empty::InForce { agreement: 7, ends };
        // From 1930, five years do not pass 1935; ten do.
        assert_eq!(
            acts_of(until(Some(1935))),
            [Act::Remove(1), Act::Extend(Some(10)), Act::Agreement(7)]
        );
        assert_eq!(acts_of(until(None)), [Act::Remove(1), Act::Agreement(7)]);
        assert_eq!(acts_of(Empty::Twice), [Act::Remove(1)]);
        assert_eq!(w.refusal(), Some("table-refusal-nothing"));
    }

    #[test]
    fn a_yes_to_a_gift_is_not_good_news() {
        let w = weighed(vec![(payment(), true)], 1.0e9, Likely::Accept);
        assert_eq!(read(&w, 1, false).mark, Mark::Care);
        let mut w = weighed(
            vec![(payment(), true), (cession(), false)],
            1.0e9,
            Likely::Accept,
        );
        assert_eq!(read(&w, 1, false).mark, Mark::Signs);
        w.me.total = 1.0;
        assert_eq!(read(&w, 1, false).mark, Mark::Good);
    }

    /// A refusal decided by the balance is turned by a payment that covers it, or by dropping what
    /// weighs most; one decided by something else is not.
    #[test]
    fn what_would_turn_a_refusal() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/diplomacy/clauses.ron");
        let text = std::fs::read_to_string(file).expect("the catalogue");
        let catalogue: ClauseCatalogue = ron::from_str(&text).expect("the catalogue");
        let clauses = || vec![(payment(), false), (cession(), true)];
        let mut w = weighed(clauses(), -2.0e9, Likely::Refuse(None));
        w.other_account.clauses = vec![-3.0e9, 1.0e9];
        let by = levers(&w, &catalogue, 1.0e12);
        assert_eq!(by.drop, Some(0));
        assert!(by.pay.is_some_and(|p| p > 2.0e9 && p < 2.3e9), "{by:?}");
        w.likely = Some(Likely::Accept);
        assert_eq!(levers(&w, &catalogue, 1.0e12), Levers::default());
        // The only clause is not offered to be dropped: nothing would be left to send.
        let mut w = weighed(vec![(payment(), false)], -1.0e9, Likely::Refuse(None));
        w.other_account.clauses = vec![-1.0e9];
        assert_eq!(levers(&w, &catalogue, 1.0e12).drop, None);
    }

    #[test]
    fn the_answer_is_the_one_of_the_simulation_and_not_the_sign_of_the_balance() {
        let w = weighed(vec![(payment(), false)], 5.0e9, Likely::Refuse(None));
        assert_eq!(read(&w, 1, false).mark, Mark::No);
    }

    /// How France stands in its war against Britain, with the numbers of `data/military/war.ron`.
    fn at_war(w: &mut Weighed, stance: Stance, power: u32) {
        w.war = Some(crate::treaty_view::WarBetween {
            our_leader: "GBR".into(),
            their_leader: "FRA".into(),
        });
        w.will = Some(Will {
            reading: bf_sim::war::will::Reading {
                war: 1,
                stance,
                declared: stance == Stance::Fights,
                occupies: false,
                support: 620,
                peace: 300,
            },
            power: Some((power, 333)),
            still_weeks: 52,
            demand: false,
        });
    }

    /// `Switches::land_price_in_war`: the refusal names the state, that it is not occupied and the
    /// support for the war; the counterproposal says the same of what it leaves out.
    #[test]
    fn land_kept_in_a_peace_says_why() {
        let mut w = weighed(vec![(cession(), false)], -1.0e9, Likely::Refuse(None));
        w.kept = Some(KeptLand {
            clause: 0,
            states: vec!["FRA-LYON".into()],
            support: 600,
            occupied: 40,
        });
        let o = read(&w, 1, false);
        assert_eq!(o.mark, Mark::No);
        assert!(o.title.contains("FRA-LYON"), "{}", o.title);
        assert!(
            o.line.contains("neither occupied nor claimed") && o.line.contains("60"),
            "{}",
            o.line
        );
        assert!(matches!(o.acts[..], [(_, Act::Open(0))]));
        w.likely = Some(Likely::Counter(w.proposal.clone()));
        let o = read(&w, 1, false);
        assert_eq!(o.mark, Mark::Counter);
        assert!(
            o.line.contains("FRA-LYON") && o.line.contains("60"),
            "{}",
            o.line
        );
        // At the last round what would be a counterproposal is a refusal.
        assert_eq!(read(&w, ROUNDS, false).mark, Mark::No);
    }

    /// `Switches::war_will`: the refusal of a peace says what the other side would sign, and
    /// under the pointer what makes it want out, with the numbers of the rule and of today.
    #[test]
    fn a_refused_peace_says_who_still_wants_the_war() {
        let i18n = i18n();
        let mut w = weighed(Vec::new(), 0.0, Likely::Refuse(None));
        w.proposal.clauses = vec![Clause {
            kind: ClauseKind::NonAggression,
            giver: Side::All,
            receiver: Side::All,
            until: None,
            note: None,
        }];
        let nothing = says(&i18n, "out-gains-nothing", &[("country", "France".into())]);
        assert_eq!(read(&w, 1, false).line, nothing);

        at_war(&mut w, Stance::Fights, 1500);
        let said = read(&w, 1, false);
        assert_eq!(said.mark, Mark::No);
        assert_eq!(said.line, i18n.tr("out-will-fights"));
        let tip = said.tip.expect("the numbers");
        for n in ["52", "30", "62", "33"] {
            assert!(tip.contains(n), "{n} in {tip}");
        }
        assert!(!tip.contains("150"), "stronger than the enemy: {tip}");

        // Attacked, it refuses what costs it something: the balance stays on the line.
        w.other_account.total = -2.0e9;
        w.likely = Some(Likely::Refuse(Some(bf_sim::treaty::ValueTerm::Money)));
        at_war(&mut w, Stance::Holds, 800);
        let said = read(&w, 1, false);
        assert!(
            said.line.ends_with(&i18n.tr("out-will-holds")),
            "{}",
            said.line
        );
        let tip = said.tip.expect("the numbers");
        assert!(tip.contains("80") && !tip.contains("52"), "{tip}");

        // Who wants out refuses by the balance alone, and so does who cannot end the war.
        at_war(&mut w, Stance::WantsOut, 200);
        assert_eq!(read(&w, 1, false).tip, None);
        at_war(&mut w, Stance::Holds, 800);
        w.war.as_mut().unwrap().their_leader = "ITA".into();
        assert_eq!(read(&w, 1, false).tip, None);
    }

    /// Money does not buy the land of who still wants the war: the clause goes, nothing is offered.
    #[test]
    fn land_kept_by_the_war_is_taken_off_and_not_paid_for() {
        let mut w = weighed(
            vec![(payment(), true), (cession(), false)],
            1.0e9,
            Likely::Refuse(Some(bf_sim::treaty::ValueTerm::Territory)),
        );
        at_war(&mut w, Stance::Holds, 800);
        w.bar = Some(Bar::War);
        w.veto = Some((1, Vec::new()));
        let said = read(&w, 1, false);
        let acts: Vec<Act> = said.acts.into_iter().map(|a| a.1).collect();
        assert_eq!((said.mark, acts), (Mark::No, vec![Act::Remove(1)]));
        assert!(said.tip.is_some());
    }

    #[test]
    fn at_the_last_round_a_counterproposal_is_a_refusal() {
        let mut w = weighed(vec![(payment(), false)], -1.0e9, Likely::Accept);
        w.likely = Some(Likely::Counter(w.proposal.clone()));
        assert_eq!(read(&w, 2, true).mark, Mark::Counter);
        assert_eq!(read(&w, ROUNDS, true).mark, Mark::No);
    }

    #[test]
    fn a_veto_takes_the_whole_cession_back_or_opens_it() {
        let mut w = weighed(vec![(cession(), false)], 9.0e9, Likely::Refuse(None));
        w.bar = Some(Bar::Land);
        w.veto = Some((0, vec!["B".into()]));
        let acts: Vec<Act> = read(&w, 1, false).acts.into_iter().map(|a| a.1).collect();
        assert_eq!(acts, [Act::Remove(0), Act::Open(0)]);
    }

    #[test]
    fn the_treasury_stops_the_proposal_before_the_veto_does() {
        let mut w = weighed(
            vec![(payment(), true), (cession(), false)],
            1.0e9,
            Likely::Refuse(None),
        );
        w.bar = Some(Bar::Land);
        w.veto = Some((1, vec!["B".into()]));
        w.notes[0].at_sight = vec![AtSightNote {
            payer: "GBR".into(),
            cash: 1.0e8,
            credit: 0.0,
            over: Fixed::from_f64_lossy(9.0e8),
        }];
        w.notes[0].to_debt = Fixed::from_f64_lossy(9.0e8);
        let acts: Vec<Act> = read(&w, 1, false).acts.into_iter().map(|a| a.1).collect();
        assert_eq!(acts, [Act::Open(0), Act::ToDebt(0, w.notes[0].to_debt)]);
    }

    /// A loan it does not sign says the rate it would, in a click; the one nobody makes, why.
    #[test]
    fn a_loan_refused_says_the_rate_or_what_bars_it() {
        let note = crate::treaty_view::LoanNote {
            clause: 1,
            lends: true,
            barred: None,
            rate: Some(Fixed::from_ratio(14, 100)),
            in_limit: true,
            history: true,
        };
        let clauses = || vec![(payment(), false), (cession(), true)];
        let mut w = weighed(clauses(), -1.0e9, Likely::Refuse(None));
        w.likely = Some(Likely::Counter(w.proposal.clone()));
        w.loan = Some(note);
        let said = read(&w, 1, false);
        assert_eq!(said.mark, Mark::Counter);
        assert!(said.line.contains("history of defaults"), "{}", said.line);
        assert!(said.line.contains("14"), "{}", said.line);
        assert_eq!(said.acts[0].1, Act::Rate(1, Fixed::from_ratio(14, 100)));

        // Past the table's limit there is no such click.
        w.likely = Some(Likely::Refuse(None));
        w.loan = Some(crate::treaty_view::LoanNote {
            rate: Some(Fixed::from_ratio(22, 100)),
            in_limit: false,
            ..note
        });
        let said = read(&w, 1, false);
        assert_eq!((said.mark, said.acts[0].1), (Mark::No, Act::Open(1)));
        assert!(said.line.contains("22"), "{}", said.line);

        w.loan = Some(crate::treaty_view::LoanNote {
            barred: Some(Barred::Excluded { until: 1935 }),
            rate: None,
            ..note
        });
        w.bar = Some(Bar::Loan);
        w.veto = Some((1, Vec::new()));
        let said = read(&w, 1, false);
        assert_eq!((said.mark, said.acts[0].1), (Mark::No, Act::Open(1)));
        assert!(said.line.contains("1935"), "{}", said.line);
    }

    #[test]
    fn what_could_not_be_carried_out_is_not_sent_and_says_why() {
        let mut w = weighed(vec![(cession(), false)], 1.0e9, Likely::Accept);
        w.cannot = Some(bf_sim::borders::Why::NotHeld {
            state: "A".into(),
            country: "FRA".into(),
        });
        let said = read(&w, 1, false);
        assert_eq!(said.mark, Mark::No);
        assert!(said.line.contains("France"), "{}", said.line);
        assert_eq!(w.refusal(), Some("table-refusal-cannot"));
    }

    #[test]
    fn a_refused_proposal_waits_and_a_counterproposal_does_not() {
        let mut w = weighed(vec![(payment(), true)], 1.0e9, Likely::Accept);
        let day = laplace_schelling::calendar::Date::new(1925, 1, 1);
        w.blocked = Some((day, day));
        assert_eq!(read(&w, 1, false).mark, Mark::No);
        assert_eq!(read(&w, 1, true).mark, Mark::Care);
    }

    /// Two states marked, one of them out of the search: the screen says so, names both beside the
    /// button, and both are in the draft.
    #[test]
    fn a_state_the_search_hides_is_still_told_and_sent() {
        use egui_kittest::kittest::{Queryable, by};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = std::fs::read_to_string(root.join("data/diplomacy/clauses.ron"));
        let cat: ClauseCatalogue = ron::from_str(&text.expect("the file")).expect("the clauses");
        let world = World::load(
            &root.join("assets/map/provinces.ron"),
            &root.join("data/scenario/1925/countries.ron"),
        )
        .expect("the world");
        let i18n = i18n();
        let of_giver = world.states_of("USA");
        assert!(of_giver.len() > bf_ui_kit::list::LONG);
        let name = |s: &crate::world::State| state_name(&i18n, &s.def);
        let one = of_giver[0];
        let other = of_giver
            .iter()
            .find(|s| {
                let folded = bf_ui_kit::list::folded;
                !folded(&name(s)).contains(&folded(&name(one)))
            })
            .expect("another state");
        let draft = weighed(
            vec![(ClauseKind::CedeStates { states: Vec::new() }, false)],
            0.0,
            Likely::Accept,
        );
        let mut draft = draft.proposal;
        draft.side_b = vec!["USA".into()];
        let table = TableUi {
            open: Some(0),
            states_of: Some(0),
            theirs: true,
            ..TableUi::default()
        };
        let mut dressed = false;
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(1280.0, 720.0))
            .build_ui_state(
                |ui, (p, st): &mut (Proposal, TableUi)| {
                    // The fonts are there from the next frame on.
                    if !std::mem::replace(&mut dressed, true) {
                        bf_ui_kit::install(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    let cast = Cast {
                        i18n: &i18n,
                        world: Some(&world),
                        flags: None,
                        cat: &cat,
                        me: "GBR",
                        other: "USA",
                        my_gdp: 1.0e11,
                        other_gdp: 1.0e11,
                        weighed: None,
                        countering: false,
                        dropped: false,
                        round: 1,
                        deadline_weeks: 4,
                    };
                    let mut edit = Edit::default();
                    show(ui, &cast, p, st, &mut edit);
                    edit.apply(p, &cat, 1.0e11, 1.0e11, None);
                },
                (draft, table),
            );
        h.run_steps(6);
        for s in [one, *other] {
            h.get(by().role(egui::accesskit::Role::CheckBox).label(&name(s)))
                .click_accesskit();
            h.run_steps(4);
        }
        let hidden = i18n.tr_args("list-states-hidden", &[("n", Arg::Num(1.0))]);
        let told = |h: &egui_kittest::Harness<'_, _>, text: &str| {
            h.query_all(by().label_contains(text)).next().is_some()
        };
        assert!(!told(&h, &hidden));
        let field = h.get(by().role(egui::accesskit::Role::TextInput));
        field.focus();
        field.type_text(&name(one));
        h.run_steps(4);
        assert!(told(&h, &hidden), "the screen says one is hidden");
        let mut names = [name(one), name(other)];
        names.sort_by_cached_key(|n| bf_ui_kit::list::folded(n));
        let all = format!("(2): {}", names.join(", "));
        assert!(told(&h, &all), "both are named beside the button");
        let mut sent = states_of(&h.state().0.clauses[0].kind).unwrap().to_vec();
        let mut marked = vec![one.def.key.clone(), other.def.key.clone()];
        sent.sort();
        marked.sort();
        assert_eq!(sent, marked);
    }
}
