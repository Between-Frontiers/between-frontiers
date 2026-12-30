//! The state's payroll, a page of the budget tab: whether the treasury pays it, who is on it and
//! what they cost, the servants the taxes need, and what another payroll or another pay would do
//! in a month, three and twelve, before it is asked for. It opens from the budget's own line
//! (`levers`). What is moved here waits for "Confirm": nothing is sent before. The numbers ahead
//! are the simulation's (`crate::payroll_view`).

use std::sync::Arc;

use bf_i18n::{Arg, I18n};
use bf_sim::econ::levers::{Levers, LeversView};
use bf_sim::econ::payroll::Payroll;
use bf_sim::econ::prof;
use bf_sim::econ::public::PAY_RESERVE_WEEKS;
use bf_sim::rollout::{Reach, first_in};
use bf_ui_kit::figures::{Cell, CompareRow, Head, compare_together};
use bf_ui_kit::theme::{sans, sans_medium};
use bf_ui_kit::tokens::{size, space};
use bf_ui_kit::{Button, figure, ink};
use egui::{Align2, Color32, Rect, Sense, Ui, Vec2};
use laplace_schelling::Fixed;

use super::gov_ui::{
    STEP_VALUE_W, StepTips, control_row, share_bar, step_to, stepper_typed, typed_int, typed_pct,
};
use super::government::{Tab, TabContext};
use super::levers::{levers_of, pct_of_milli, send};
use super::seek::{self, Spot};
use crate::government::GovernmentView;
use crate::keys::{self, Tip};
use crate::laws_view::Catalogue;
use crate::payroll_view::{HORIZON, Plan, TOLD};
use crate::text::{money, month_year, pct_read};

/// The height the decision keeps at the bottom, out of what scrolls.
pub const FOOT_H: f32 = 44.0;
/// From this width on, the controls stand beside the forecast.
const SIDE_W: f32 = 820.0;
const ROW_H: f32 = 24.0;
/// One step of the pay, in thousandths of the private wage.
const PAY_STEP: i32 = 25;

/// Who decides the payroll and the pay, and at what: `None` is the government.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choice {
    /// Servants and clergy, per thousand people: one rule holds both.
    staff: Option<[u16; 2]>,
    /// Thousandths of the private wage.
    pay: Option<u16>,
}

impl Choice {
    fn of(l: &Levers) -> Self {
        Self {
            staff: l.payroll,
            pay: l.public_pay,
        }
    }

    fn over(self, l: &Levers) -> Levers {
        Levers {
            payroll: self.staff,
            public_pay: self.pay,
            ..*l
        }
    }
}

/// The page: open or not, and what was moved and not confirmed.
#[derive(Clone, Debug, Default)]
pub struct PayrollUi {
    pub open: bool,
    asked: Option<Choice>,
    /// The months ahead of the last payrolls looked at, by the tick and the taxes they read.
    plans: Vec<(u64, u64, Arc<Plan>)>,
}

impl PayrollUi {
    fn plan(&mut self, tick: u64, p: &Payroll, l: Levers, due: Option<f64>) -> Arc<Plan> {
        let taxes = due.map_or(u64::MAX, f64::to_bits);
        let same = |x: &&(u64, u64, Arc<Plan>)| (x.0, x.1, x.2.levers) == (tick, taxes, l);
        if let Some(kept) = self.plans.iter().find(same) {
            return Arc::clone(&kept.2);
        }
        let plan = Arc::new(Plan::read(p, l, due));
        self.plans.retain(|x| (x.0, x.1) == (tick, taxes));
        if self.plans.len() > 3 {
            self.plans.remove(0);
        }
        self.plans.push((tick, taxes, Arc::clone(&plan)));
        plan
    }
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// A sum of a few dollars keeps its cents.
fn coin(i18n: &I18n, x: f64) -> String {
    if x.abs() < 100.0 {
        i18n.tr_args("money-intl-dollars", &[("value", arg(i18n.decimal(x, 2)))])
    } else {
        money(i18n, x)
    }
}

/// "+US$ 28 mil", "−US$ 28 mil"; "0" for nothing.
fn signed(i18n: &I18n, x: f64) -> String {
    match x {
        x if x >= 0.5 => format!("+{}", money(i18n, x)),
        x if x <= -0.5 => format!("−{}", money(i18n, -x)),
        _ => i18n.int(0),
    }
}

/// "in 7 months", "in about 7 years", "more than 20 years".
fn term(i18n: &I18n, months: Option<u16>) -> String {
    match months {
        Some(m) if m < 24 => i18n.tr_args("payroll-months", &[("n", Arg::Num(m.into()))]),
        Some(m) if m <= TOLD => {
            let years = (f64::from(m) / 12.0).round();
            i18n.tr_args("payroll-years", &[("n", Arg::Num(years))])
        }
        _ => i18n.tr("payroll-long"),
    }
}

/// A week's taxes the servants would collect if there were enough of them; `None` without the
/// rule that ties the taxes to them.
fn due(v: &GovernmentView, view: &LeversView) -> Option<f64> {
    let share = view.uncollected.filter(|u| *u < 1.0)?;
    let missed = v.budget.revenue.to_f64_lossy() * share / (1.0 - share);
    let [income, indirect, ..] = v.revenue_sources();
    Some(income + indirect + missed).filter(|d| *d > 0.0)
}

/// The payroll the player starts from when taking it: today's staff, rounded up to the whole number
/// per thousand people, so that the click alone sets nothing below what there is.
pub(super) fn taken(view: &LeversView, p: &Payroll) -> [u16; 2] {
    let people = p.people().max(1);
    let today = p.ahead(&Levers::default(), &[0]);
    let have = (today.first()).map_or([0; 2], |a| [a.servants, a.clergy]);
    let lines = [&view.servants, &view.clergy];
    std::array::from_fn(|k| {
        let there = (have[k] * 1000 + people - 1) / people;
        there.clamp(lines[k].floor as i64, lines[k].ceiling as i64) as u16
    })
}

/// What the page reads: the payroll as it is, what holds it, and what was moved.
struct Page<'a> {
    i18n: &'a I18n,
    v: &'a GovernmentView,
    view: &'a LeversView,
    p: &'a Payroll,
    /// The levers in force, or just sent.
    now: Levers,
    kept: Choice,
    asked: Choice,
    /// The months ahead as things stand, and with what was moved.
    base: Arc<Plan>,
    plan: Arc<Plan>,
}

impl<'a> Page<'a> {
    fn read(cx: &mut TabContext<'a>) -> Option<Self> {
        let v = cx.view?;
        let (view, p) = (v.levers.as_ref()?, v.payroll.as_deref()?);
        let now = (cx.drafts.levers).unwrap_or_else(|| levers_of(view, v.purchases.as_ref()));
        let kept = Choice::of(&now);
        let asked = cx.payroll.asked.unwrap_or(kept);
        let (due, tick) = (due(v, view), cx.snap.tick);
        Some(Self {
            i18n: cx.i18n,
            v,
            view,
            p,
            now,
            kept,
            asked,
            base: cx.payroll.plan(tick, p, now, due),
            plan: cx.payroll.plan(tick, p, asked.over(&now), due),
        })
    }

    fn tr(&self, key: &str) -> String {
        self.i18n.tr(key)
    }

    fn say(&self, key: &str, args: &[(&'static str, String)]) -> String {
        let args: Vec<_> = args.iter().map(|(k, v)| (*k, arg(v.clone()))).collect();
        self.i18n.tr_args(key, &args)
    }

    fn people(&self, n: i64) -> String {
        self.i18n.compact(n as f64)
    }

    fn month(&self, months: u16) -> String {
        let d = first_in(self.v.date, months.into());
        month_year(self.i18n, (d.year, d.month))
    }

    fn revenue(&self) -> f64 {
        self.v.budget.revenue_avg.to_f64_lossy()
    }

    /// The treasury's cash, in weeks of revenue.
    fn weeks(&self) -> Option<f64> {
        let revenue = self.revenue();
        (revenue > 0.0).then(|| self.v.treasury / revenue)
    }

    fn late(&self) -> bool {
        self.p.paid < Fixed::ONE
    }

    fn paid(&self) -> f64 {
        self.p.paid.to_f64_lossy()
    }

    fn of_revenue(&self, x: f64) -> String {
        let revenue = self.revenue();
        if revenue > 0.0 {
            pct_read(self.i18n, x / revenue * 100.0)
        } else {
            bf_ui_kit::figures::NONE.into()
        }
    }

    /// Where the servants and the clergy of `c` are heading.
    fn target(&self, c: Choice) -> [i64; 2] {
        match c.staff {
            Some(staff) => staff.map(|n| self.p.target(n)),
            // The government fills what is missing and dismisses nobody.
            None => {
                let end = self.base_of(c).at(HORIZON);
                [end.servants, end.clergy]
            }
        }
    }

    fn base_of(&self, c: Choice) -> &Plan {
        if c == self.asked {
            &self.plan
        } else {
            &self.base
        }
    }

    // -----------------------------------------------------------------------------------------
    // How it stands

    /// Whether the payroll is paid, in one line.
    fn standing(&self, ui: &mut Ui) {
        let full = self.base.full(0);
        if self.late() {
            let line = self.say(
                "payroll-late",
                &[
                    ("share", pct_read(self.i18n, self.paid() * 100.0)),
                    ("paid", money(self.i18n, full * self.paid())),
                    ("due", money(self.i18n, full)),
                ],
            );
            bf_ui_kit::warn(ui, &line).on_hover_text(self.tr("payroll-late-tip"));
        } else {
            let line = self.say(
                "payroll-paid",
                &[
                    ("sum", money(self.i18n, full)),
                    ("share", self.of_revenue(full)),
                ],
            );
            bf_ui_kit::body(ui, &line);
        }
    }

    /// The cash behind the pay and, when it falls short, the ways out.
    fn cash(&self, ui: &mut Ui, leads: &mut Option<Lead>) {
        let Some(weeks) = self.weeks() else {
            return;
        };
        let needed = PAY_RESERVE_WEEKS as f64;
        let n = |x: f64| self.i18n.decimal(x, 1);
        let line = self.say(
            "payroll-cash",
            &[
                ("weeks", n(weeks)),
                ("needed", self.i18n.decimal(needed, 0)),
            ],
        );
        bf_ui_kit::small(ui, &line);
        if !self.late() {
            return;
        }
        let short = needed - weeks;
        let line = self.say(
            "payroll-short",
            &[
                ("weeks", n(short)),
                ("sum", money(self.i18n, short * self.revenue())),
            ],
        );
        bf_ui_kit::body(ui, &line);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::LG;
            let mut to = |ui: &mut Ui, key: &str, letter: char, lead: Lead| {
                let link = bf_ui_kit::link(ui, &self.tr(key));
                let id = format!("gov.payroll.{key}");
                if link.clicked() || keys::item(ui, letter, id, key, link.rect) {
                    *leads = Some(lead);
                }
            };
            to(ui, "payroll-to-tax", 'S', Lead::Spot(Spot::Tax));
            if self.v.purchases.is_some() {
                let lead = Lead::Spot(Spot::Purchases);
                to(ui, "payroll-to-purchases", 'S', lead);
            }
            // The treasury sells bonds by itself up to its reserve: one fixed under what the pay
            // needs is what holds it back; otherwise buyers are what is missing.
            let kept = self.now.reserve_weeks.map(i64::from);
            if kept.is_some_and(|w| w < PAY_RESERVE_WEEKS) {
                let lead = Lead::Spot(Spot::Reserve);
                to(ui, "payroll-to-reserve", 'S', lead);
            } else if self.v.issuance.is_some() {
                to(ui, "payroll-to-bonds", 'S', Lead::Bonds);
            }
        });
        if self
            .now
            .reserve_weeks
            .is_none_or(|w| i64::from(w) >= PAY_RESERVE_WEEKS)
        {
            let weeks = self.now.reserve_weeks().to_string();
            bf_ui_kit::small(ui, &self.say("payroll-bonds", &[("weeks", weeks)]));
        }
    }

    /// Whether the servants are enough for the taxes, and what is already on its way.
    fn verdict(&self, ui: &mut Ui) {
        let (today, next) = (self.base.at(0), self.base.at(1));
        let moved = next.servants - today.servants;
        let needed = self.p.needed();
        let target = self.kept.staff.map(|s| self.p.target(s[0]));
        let low = target.is_some_and(|t| t < needed);
        let mut parts = Vec::new();
        let short = !self.base.enough(0);
        if short {
            let n = ("n", self.people(today.missing));
            parts.push(match self.base.due.zip(self.base.collected(0)) {
                Some((due, got)) => {
                    let lost = ("sum", money(self.i18n, due - got));
                    self.say("payroll-missing", &[n, lost])
                }
                None => self.say("payroll-missing-free", &[n]),
            });
            if moved > 0 {
                parts.push(self.say("payroll-coming", &[("n", self.people(moved))]));
                if !low {
                    parts.push(self.tr("payroll-coming-enough"));
                }
            }
        } else {
            let spare = today.servants - needed;
            // A few more than needed is no surplus: the births of a few months take them.
            if spare * 50 > needed {
                let key = if moved < 0 {
                    "payroll-spare"
                } else {
                    "payroll-spare-idle"
                };
                parts.push(self.say(key, &[("n", self.people(spare))]));
            } else {
                parts.push(self.tr(if self.base.due.is_some() {
                    "payroll-enough"
                } else {
                    "payroll-enough-free"
                }));
            }
            if moved < 0 {
                parts.push(self.say("payroll-leaving", &[("n", self.people(-moved))]));
            }
        }
        if low && self.base.due.is_some() {
            let target = self.people(target.unwrap_or(0));
            parts.push(match self.base.lacks().filter(|m| *m > 0) {
                Some(m) => self.say(
                    "payroll-low-from",
                    &[("target", target), ("date", self.month(m))],
                ),
                None => self.say("payroll-low", &[("target", target)]),
            });
        }
        let line = parts.join(" ");
        if short && self.base.due.is_some() {
            bf_ui_kit::warn(ui, &line);
        } else {
            bf_ui_kit::body(ui, &line);
        }
    }

    /// The laws coming in little by little that this page slows down.
    fn laws(&self, ui: &mut Ui, cx: &TabContext<'_>, leads: &mut Option<Lead>) {
        let Some(live) = cx.snap.laws.as_deref() else {
            return;
        };
        let Some(holding) = live.holding.as_deref() else {
            return;
        };
        let Some(view) = Catalogue::shared().and_then(|c| c.country(cx.tag, Some(live))) else {
            return;
        };
        for r in &holding.readings {
            let pace = r.brakes.servants * r.brakes.pay;
            if !r.in_force || r.end == Reach::Done || pace >= Fixed::ONE {
                continue;
            }
            let law = usize::from(r.law);
            let line = self.say(
                "payroll-law",
                &[
                    ("law", self.tr(&format!("law-{}", view.law_key(law)))),
                    ("share", pct_read(self.i18n, pace.to_f64_lossy() * 100.0)),
                ],
            );
            let group = view.group_key(view.law_group(law)).to_owned();
            let open = self.tr("payroll-to-laws");
            let b = control_row(ui, &line, |ui| bf_ui_kit::link(ui, &open));
            let id = format!("gov.payroll.law.{group}");
            if b.clicked() || keys::item(ui, 'L', id, &group, b.rect) {
                *leads = Some(Lead::Law(group));
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Who is on it

    fn ledger(&self, ui: &mut Ui, leads: &mut Option<Lead>) {
        let today = self.base.at(0);
        let full = self.base.full(0);
        let cost = |pi, n| self.p.pay(pi, n, &self.now).to_f64_lossy();
        let per = |line: &bf_sim::econ::levers::LeverLine| {
            super::levers::per_mille_people(self.i18n, line.rule)
        };
        let needed = [
            ("needed", self.people(self.p.needed())),
            ("rule", per(&self.view.servants)),
        ];
        let rows = [
            (
                "payroll-servants",
                today.servants,
                cost(prof::CIVIL_SERVANT, today.servants),
                self.say("payroll-servants-tip", &needed),
            ),
            (
                "payroll-clergy",
                today.clergy,
                cost(prof::CLERGY, today.clergy),
                self.say("payroll-clergy-tip", &[("rule", per(&self.view.clergy))]),
            ),
            (
                "payroll-soldiers",
                self.p.soldiers.iter().sum(),
                self.base.soldiers,
                self.tr("payroll-soldiers-tip"),
            ),
        ];
        let heads = [
            "payroll-group",
            "payroll-people",
            "payroll-cost",
            "payroll-share",
        ];
        let texts = heads.map(|k| self.tr(k));
        line(ui, &texts, None, Style::Head, "");
        for (key, n, due, tip) in rows {
            let bar = (full > 0.0).then(|| (due / full, self.paid()));
            line(ui, &self.cells(key, n, due), bar, Style::Row, &tip);
        }
        let all = today.servants + today.clergy + self.p.soldiers.iter().sum::<i64>();
        let tip = self.tr("payroll-bar-tip");
        let total = self.cells("payroll-total", all, full);
        line(ui, &total, None, Style::Total, &tip);
        let (text, open) = (
            self.tr("payroll-soldiers-line"),
            self.tr("payroll-to-forces"),
        );
        if super::budget::elsewhere(ui, &text, &open, 'E', "gov.payroll.forces") {
            *leads = Some(Lead::Forces);
        }
    }

    /// A group's name, its people, its pay in a week (and what of it is paid), and its share of
    /// the revenue.
    fn cells(&self, key: &str, n: i64, due: f64) -> [String; 4] {
        let cost = if self.late() {
            let of = [
                ("paid", money(self.i18n, due * self.paid())),
                ("due", money(self.i18n, due)),
            ];
            self.say("payroll-paid-of", &of)
        } else {
            money(self.i18n, due)
        };
        [self.tr(key), self.people(n), cost, self.of_revenue(due)]
    }

    // -----------------------------------------------------------------------------------------
    // The controls

    /// The new choice, when something was moved.
    fn controls(&self, ui: &mut Ui) -> Choice {
        let mut c = self.asked;
        bf_ui_kit::heading(ui, &self.tr("payroll-staff"));
        if let Some(mine) = self.holder(ui, "staff", c.staff.is_some()) {
            c.staff = mine.then(|| self.kept.staff.unwrap_or_else(|| taken(self.view, self.p)));
        }
        let was = self.kept.staff;
        let today = self.base.at(0);
        match &mut c.staff {
            Some(staff) => {
                let lines = [&self.view.servants, &self.view.clergy];
                for (k, key) in ["payroll-servants", "payroll-clergy"]
                    .into_iter()
                    .enumerate()
                {
                    self.per_mille(ui, key, k, lines[k], &mut staff[k]);
                    let mut notes = vec![self.say(
                        "payroll-equals",
                        &[("n", self.people(self.p.target(staff[k])))],
                    )];
                    if let Some(was) = was.map(|w| w[k]).filter(|w| *w != staff[k]) {
                        notes.push(self.say("payroll-was", &[("n", was.to_string())]));
                    }
                    if let Some(effect) = self.effect(k) {
                        notes.push(effect);
                    }
                    bf_ui_kit::small(ui, &notes.join(" · "));
                    if k == 0 {
                        // The line keeps its place: a warning that comes moves nothing.
                        self.one_line(ui, |ui| self.too_low(ui));
                    }
                }
            }
            None => {
                let line = self.say(
                    "payroll-government",
                    &[
                        ("servants", self.people(today.servants)),
                        ("clergy", self.people(today.clergy)),
                    ],
                );
                bf_ui_kit::small(ui, &line);
                self.one_line(ui, |ui| {
                    if today.servants > self.p.needed() {
                        bf_ui_kit::small(ui, &self.tr("payroll-government-keeps"));
                    }
                });
            }
        }
        bf_ui_kit::gap(ui, space::SM);

        bf_ui_kit::heading(ui, &self.tr("payroll-pay"));
        let rule = super::levers::start(&self.view.public_pay);
        if let Some(mine) = self.holder(ui, "pay", c.pay.is_some()) {
            c.pay = mine.then(|| self.kept.pay.unwrap_or(rule));
        }
        if let Some(pay) = &mut c.pay {
            let line = &self.view.public_pay;
            let [lo, hi] = [line.floor, line.ceiling].map(|x| x.round() as i32);
            let now = i32::from(*pay);
            let out = control_row(ui, &self.tr("payroll-pay-of"), |ui| {
                stepper_typed(
                    ui,
                    &pct_of_milli(self.i18n, now.into()),
                    STEP_VALUE_W,
                    &self.tr("payroll-pay-tip"),
                    now > lo,
                    now < hi,
                    StepTips {
                        family: 'F',
                        id: "gov.lever.pay",
                        row: 2,
                    },
                    typed_pct(
                        self.i18n,
                        f64::from(now) / 10.0,
                        f64::from(lo) / 10.0,
                        f64::from(hi) / 10.0,
                        1,
                    ),
                )
            });
            if let Some(to) = step_to(out, now, PAY_STEP, 10.0, lo, hi) {
                *pay = to as u16;
            }
        } else {
            let share = pct_of_milli(self.i18n, self.view.public_pay.rule);
            let line = self.say("payroll-pay-government", &[("share", share)]);
            bf_ui_kit::small(ui, &line);
        }
        let mut notes = vec![self.tr("payroll-pay-effect")];
        if self.asked.pay != self.kept.pay {
            let was = f64::from(self.kept.pay.unwrap_or(rule));
            let was = ("n", pct_of_milli(self.i18n, was));
            notes.insert(0, self.say("payroll-was", &[was]));
            let more = self.plan.spent(0) - self.base.spent(0);
            notes.insert(0, self.leaves(more));
        }
        bf_ui_kit::small(ui, &notes.join(" · "));
        c
    }

    /// Whose the block is: `Some` with the new one when it changed.
    fn holder(&self, ui: &mut Ui, part: &str, mine: bool) -> Option<bool> {
        let mut now = mine;
        // Added from the right inside the row: listed backwards so it reads you, government.
        let options = [
            (false, self.tr("payroll-by-government")),
            (true, self.tr("payroll-by-you")),
        ];
        let id = |who: &str| format!("gov.payroll.{part}.{who}");
        let tips = [
            Tip::Item('Q', id("government"), "government"),
            Tip::Item('Q', id("you"), "you"),
        ];
        control_row(ui, &self.tr("payroll-who"), |ui| {
            keys::segmented(ui, &mut now, &options, &tips)
        });
        (now != mine).then_some(now)
    }

    fn per_mille(
        &self,
        ui: &mut Ui,
        key: &str,
        row: usize,
        line: &bf_sim::econ::levers::LeverLine,
        value: &mut u16,
    ) {
        let [lo, hi] = [line.floor, line.ceiling].map(|x| x.round() as i32);
        let now = i32::from(*value);
        let label = self.say("payroll-per-mille", &[("group", self.tr(key))]);
        let out = control_row(ui, &label, |ui| {
            stepper_typed(
                ui,
                &now.to_string(),
                STEP_VALUE_W,
                &self.tr("payroll-per-mille-tip"),
                now > lo,
                now < hi,
                StepTips {
                    family: 'F',
                    id: &format!("gov.lever.payroll.{row}"),
                    row,
                },
                typed_int(self.i18n, now.into(), lo.into(), hi.into()),
            )
        });
        if let Some(to) = step_to(out, now, 1, 1.0, lo, hi) {
            *value = to as u16;
        }
    }

    /// What a new number of servants (0) or clergy (1) takes from the cash once all came or left,
    /// against the number it takes the place of.
    fn effect(&self, k: usize) -> Option<String> {
        if self.asked.staff == self.kept.staff {
            return None;
        }
        let [to, from] = [self.asked, self.kept].map(|c| self.target(c)[k]);
        let pi = [prof::CIVIL_SERVANT, prof::CLERGY][k];
        let pay = |n| self.p.pay(pi, n, &self.plan.levers).to_f64_lossy();
        let more = (pay(to) - pay(from)) * self.paid();
        (more.abs() >= 0.5).then(|| self.leaves(more))
    }

    /// "+US$ 28 mil por semana", and, while the treasury pays a part, that it is a part.
    fn leaves(&self, more: f64) -> String {
        let sum = ("sum", signed(self.i18n, more));
        if self.late() {
            let share = pct_read(self.i18n, self.paid() * 100.0);
            self.say("payroll-week-late", &[sum, ("share", share)])
        } else {
            self.say("payroll-week", &[sum])
        }
    }

    /// The servants asked for are too few for the taxes: what one of them saves and loses.
    fn too_low(&self, ui: &mut Ui) {
        let needed = self.p.needed();
        let low = (self.asked.staff).is_some_and(|s| self.p.target(s[0]) < needed);
        let Some(due) = self.plan.due.filter(|_| low && needed > 0) else {
            return;
        };
        // By the thousand: one alone is lost in the rounding.
        let pay = self
            .p
            .pay(prof::CIVIL_SERVANT, 1_000_000, &self.plan.levers);
        let saves = pay.to_f64_lossy() / 1e6 * self.paid();
        let loses = due / needed as f64;
        let args = [
            ("saves", coin(self.i18n, saves)),
            ("loses", coin(self.i18n, loses)),
        ];
        if loses > saves {
            bf_ui_kit::warn(ui, &self.say("payroll-too-low", &args));
        } else {
            bf_ui_kit::small(ui, &self.say("payroll-below", &args));
        }
    }

    /// At least the height of a line of small text.
    fn one_line(&self, ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
        ui.scope(|ui| {
            ui.set_min_height(size::SMALL + space::SM);
            add(ui);
        });
    }

    // -----------------------------------------------------------------------------------------
    // The months ahead

    fn forecast(&self, ui: &mut Ui) {
        bf_ui_kit::heading(ui, &self.tr("payroll-ahead"));
        let plan = &self.plan;
        let moved = self.asked != self.kept;
        if plan.still() && !moved {
            bf_ui_kit::body(ui, &self.tr("payroll-ahead-still"));
            bf_ui_kit::small(ui, &self.tr(self.basis()));
            return;
        }
        let needed = self.p.needed();
        let [target, clergy] = self.target(self.asked);
        let lacks = plan.lacks().filter(|m| *m > 0 && target < needed);
        // A turn inside the year is said under the table: here it would stand out of order.
        let turn = match lacks {
            Some(m) => Some((m, "payroll-turn-lacks")),
            None => plan.half(target).map(|m| (m, "payroll-turn-half")),
        }
        .filter(|(m, _)| *m > 12);
        let mut months = vec![0, 1, 3, 12];
        let mut heads = ["payroll-m0", "payroll-m1", "payroll-m3", "payroll-m12"]
            .map(|k| self.tr(k))
            .to_vec();
        if let Some((m, key)) = turn {
            months.push(m);
            heads.push(self.say(key, &[("date", self.month(m))]));
        }
        let heads: Vec<Head<'_>> = heads.iter().map(|h| h.as_str().into()).collect();

        let count = |of: fn(&bf_sim::econ::payroll::Ahead) -> i64| -> Vec<(String, bool)> {
            let one = |m: &u16| (self.people(of(plan.at(*m))), false);
            months.iter().map(one).collect()
        };
        let change = |of: &dyn Fn(u16) -> f64, bad: bool| -> Vec<(String, bool)> {
            let one = |m: &u16| {
                let x = of(*m);
                (signed(self.i18n, x), bad && x <= -0.5)
            };
            months.iter().map(one).collect()
        };
        let base = &self.base;
        let mut rows = vec![("payroll-servants", count(|a| a.servants))];
        if plan.at(0).clergy != plan.at(12).clergy {
            rows.push(("payroll-clergy", count(|a| a.clergy)));
        }
        // The first column is today, before anything asked for here.
        let from_today = |m: u16, x: f64| if m == 0 { 0.0 } else { x };
        let pay = |m| from_today(m, plan.spent(m) - base.spent(0));
        rows.push(("payroll-ahead-pay", change(&pay, false)));
        if let Some(today) = base.collected(0) {
            let taxes = |m| from_today(m, plan.collected(m).unwrap_or(today) - today);
            rows.push(("payroll-ahead-taxes", change(&taxes, true)));
            let cash = |m| from_today(m, plan.over(base, m));
            rows.push(("payroll-ahead-cash", change(&cash, true)));
        }
        let note = self.tr(if self.late() {
            "payroll-ahead-note-late"
        } else {
            "payroll-ahead-note"
        });
        self.table(ui, &heads, &rows, &note);

        // The same year without what was moved.
        if moved && self.asked.staff != self.kept.staff {
            bf_ui_kit::gap(ui, space::SM);
            let heads = ["payroll-as-is", "payroll-as-asked", "payroll-difference"];
            let heads = heads.map(|k| self.tr(k));
            let heads: Vec<Head<'_>> = heads.iter().map(|h| h.as_str().into()).collect();
            let of = |x: i64| (self.people(x), false);
            let staff = |of_: fn(&bf_sim::econ::payroll::Ahead) -> i64| {
                let (a, b) = (of_(base.at(12)), of_(plan.at(12)));
                let sign = if b > a { "+" } else { "−" };
                let diff = match (b - a).abs() {
                    0 => self.i18n.int(0),
                    d => format!("{sign}{}", self.people(d)),
                };
                vec![of(a), of(b), (diff, false)]
            };
            let mut rows = vec![("payroll-servants", staff(|a| a.servants))];
            if base.at(12).clergy != plan.at(12).clergy {
                rows.push(("payroll-clergy", staff(|a| a.clergy)));
            }
            let (a, b) = (base.over(base, 12), plan.over(base, 12));
            let cash = [a, b, b - a].map(|x| (signed(self.i18n, x), x <= -0.5));
            rows.push(("payroll-ahead-cash", cash.to_vec()));
            self.table(ui, &heads, &rows, &self.tr("payroll-in-a-year"));
        }

        bf_ui_kit::gap(ui, space::XS);
        let end = |now: i64, to: i64, key: &str| {
            let args = [
                ("n", self.people(to)),
                ("term", term(self.i18n, plan.settles())),
            ];
            (now != to).then(|| self.say(key, &args))
        };
        let today = plan.at(0);
        let arrives = end(today.servants, target, "payroll-arrives")
            .or_else(|| end(today.clergy, clergy, "payroll-arrives-clergy"));
        if let Some(line) = arrives {
            bf_ui_kit::small(ui, &line).on_hover_text(self.tr("payroll-pace-tip"));
        }
        if let (Some(m), Some(_)) = (lacks, plan.due) {
            let date = ("date", self.month(m));
            let line = match plan.loses() {
                Some(l) => self.say("payroll-turns", &[date, ("loses", self.month(l))]),
                None => self.say("payroll-turns-lacks", &[date]),
            };
            bf_ui_kit::warn(ui, &line);
        }
        bf_ui_kit::small(ui, &self.tr(self.basis()));
    }

    fn basis(&self) -> &'static str {
        if self.late() {
            "payroll-basis-late"
        } else {
            "payroll-basis"
        }
    }

    fn table(
        &self,
        ui: &mut Ui,
        heads: &[Head<'_>],
        rows: &[(&str, Vec<(String, bool)>)],
        note: &str,
    ) {
        let labels: Vec<String> = rows.iter().map(|(key, _)| self.tr(key)).collect();
        let cells: Vec<Vec<Cell<'_>>> = rows
            .iter()
            .map(|(_, cells)| {
                cells
                    .iter()
                    .map(|(text, bad)| Cell {
                        text: text.as_str(),
                        good: bad.then_some(false),
                    })
                    .collect()
            })
            .collect();
        let lines: Vec<CompareRow<'_>> = labels
            .iter()
            .zip(&cells)
            .map(|(label, cells)| CompareRow {
                label,
                cells,
                seal: None,
                asked: None,
                needs: None,
                picked: false,
                tip: "",
            })
            .collect();
        compare_together(ui, heads, &lines, false, heads.len(), note);
    }

    // -----------------------------------------------------------------------------------------
    // The decision

    /// What the foot says of what was moved.
    fn pending(&self) -> String {
        if self.asked == self.kept {
            return self.tr("payroll-nothing");
        }
        let who = |mine: bool| {
            self.tr(if mine {
                "payroll-by-you"
            } else {
                "payroll-by-government"
            })
        };
        let hands = [
            (
                "payroll-staff",
                self.kept.staff.is_some(),
                self.asked.staff.is_some(),
            ),
            (
                "payroll-pay",
                self.kept.pay.is_some(),
                self.asked.pay.is_some(),
            ),
        ];
        let mut parts = vec![self.tr("payroll-pending")];
        for (key, from, to) in hands {
            if from != to {
                parts.push(format!("{}: {} → {}", self.tr(key), who(from), who(to)));
            }
        }
        parts.join(" · ")
    }
}

/// Where a link of the page leads.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Lead {
    /// A control of the budget itself.
    Spot(Spot),
    /// Where the treasury sells its bonds.
    Bonds,
    Forces,
    /// The group of laws of this key.
    Law(String),
}

fn follow(ui: &Ui, cx: &mut TabContext<'_>, lead: Lead) {
    // What was moved stays on the page, to be confirmed on the way back.
    cx.payroll.open = false;
    match lead {
        Lead::Spot(spot) => seek::ask(ui.ctx(), spot),
        Lead::Bonds => {
            seek::ask(ui.ctx(), Spot::Bonds);
            *cx.goto = Some(Tab::Money);
        }
        Lead::Forces => *cx.goto = Some(Tab::Forces),
        Lead::Law(group) => {
            super::laws::open_group(ui.ctx(), cx, &group);
            *cx.goto = Some(Tab::Laws);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Head,
    Row,
    Total,
}

/// A line of the table of who is on the payroll: the group, its people, its pay after a bar as
/// wide as its part of the whole and filled as far as it is paid, and its share of the revenue.
fn line(ui: &mut Ui, cells: &[String; 4], bar: Option<(f64, f64)>, style: Style, tip: &str) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROW_H), Sense::hover());
    let i = ink(ui);
    let painter = ui.painter().clone();
    if response.hovered() && style != Style::Head {
        painter.rect_filled(rect.expand2(Vec2::new(4.0, 0.0)), 0, i.hover);
    }
    let (font, number, color): (_, _, Color32) = match style {
        Style::Head => (sans(size::SMALL), sans(size::SMALL), i.text_muted),
        Style::Row => (sans(size::BODY), figure(ui, sans(size::BODY)), i.text),
        Style::Total => (
            sans_medium(size::BODY),
            figure(ui, sans_medium(size::BODY)),
            i.text,
        ),
    };
    let x = |part: f32| rect.left() + width * part;
    let put = |at: f32, align, text: &str, font| {
        painter.text(egui::pos2(at, rect.center().y), align, text, font, color)
    };
    put(rect.left(), Align2::LEFT_CENTER, &cells[0], font);
    put(x(0.34), Align2::RIGHT_CENTER, &cells[1], number.clone());
    let cost = put(x(0.86), Align2::RIGHT_CENTER, &cells[2], number.clone());
    put(rect.right(), Align2::RIGHT_CENTER, &cells[3], number);
    if let Some((part, paid)) = bar {
        let from = x(0.36);
        let room = x(0.60).min(cost.left() - space::SM) - from;
        let long = room * part.clamp(0.0, 1.0) as f32;
        if long >= 1.0 {
            let track = Rect::from_min_size(
                egui::pos2(from, rect.center().y - 4.0),
                Vec2::new(long, 8.0),
            );
            share_bar(ui, track, paid as f32, i.accent, true);
        }
    }
    let edge = match style {
        Style::Head => Some(rect.bottom()),
        Style::Total => Some(rect.top()),
        Style::Row => None,
    };
    if let Some(y) = edge {
        painter.hline(rect.x_range(), y, egui::Stroke::new(1.0, i.border));
    }
    let said = cells.join(" · ");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
    if !tip.is_empty() {
        response.on_hover_text(bf_ui_kit::tooltip_text(tip));
    }
}

/// Whether the budget tab shows this page.
pub fn is_open(cx: &TabContext<'_>) -> bool {
    cx.payroll.open
        && cx
            .view
            .is_some_and(|v| v.payroll.is_some() && v.levers.is_some())
}

/// The way back to the budget and whether the payroll is paid, over what scrolls.
pub fn head(ui: &mut Ui, cx: &mut TabContext<'_>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        let back = bf_ui_kit::link(ui, &cx.i18n.tr("payroll-back"));
        if back.clicked() || keys::single(ui, "gov.payroll.back", 'B', back.rect) {
            cx.payroll.open = false;
        }
        bf_ui_kit::body(ui, &cx.i18n.tr("payroll-title"));
    });
    if let Some(page) = Page::read(cx) {
        page.standing(ui);
    }
    bf_ui_kit::gap(ui, space::XS);
}

pub fn show(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let Some(page) = Page::read(cx) else {
        return;
    };
    ui.spacing_mut().item_spacing = Vec2::new(space::SM, space::XS);
    let mut lead = None;
    page.cash(ui, &mut lead);
    page.verdict(ui);
    page.laws(ui, cx, &mut lead);
    bf_ui_kit::gap(ui, space::SM);
    page.ledger(ui, &mut lead);
    if let Some(a) = &page.v.admin {
        super::levers::offices(ui, page.i18n, a);
    }
    bf_ui_kit::gap(ui, space::MD);
    let choice = if ui.available_width() >= SIDE_W {
        ui.spacing_mut().item_spacing.x = space::XL;
        bf_ui_kit::columns_by(ui, &[0.44, 0.56], |cols| {
            for c in cols.iter_mut() {
                c.spacing_mut().item_spacing = Vec2::new(space::SM, space::XS);
            }
            page.forecast(&mut cols[1]);
            page.controls(&mut cols[0])
        })
    } else {
        let choice = page.controls(ui);
        bf_ui_kit::gap(ui, space::MD);
        page.forecast(ui);
        choice
    };
    if choice != page.asked {
        cx.payroll.asked = (choice != page.kept).then_some(choice);
        ui.ctx().request_repaint();
    }
    super::budget::pending_note(ui, cx);
    if let Some(lead) = lead {
        follow(ui, cx, lead);
    }
}

/// Undo and confirm, always in sight.
pub fn foot(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let Some(page) = Page::read(cx) else {
        return;
    };
    let area = ui.max_rect();
    let rule = egui::Stroke::new(1.0, ink(ui).border);
    ui.painter().hline(area.x_range(), area.top(), rule);
    ui.add_space(space::SM);
    let moved = page.asked != page.kept;
    let mut undo = false;
    let mut confirm = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let press = |ui: &mut Ui, button: Button<'_>, id: &str, letter: char| {
            let b = button.enabled(moved).show(ui);
            moved && (b.clicked() || keys::single(ui, id, letter, b.rect))
        };
        let (yes, no) = (page.tr("payroll-confirm"), page.tr("payroll-undo"));
        confirm = press(ui, Button::primary(&yes), "gov.payroll.confirm", 'C');
        undo = press(ui, Button::secondary(&no), "gov.payroll.undo", 'D');
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            bf_ui_kit::small(ui, &page.pending());
        });
    });
    if confirm {
        send(cx, &page.now, page.asked.over(&page.now), &[]);
    }
    if confirm || undo {
        cx.payroll.asked = None;
    }
}

/// The payroll's line among the budget's levers: what it costs, whether it is paid, whose it is,
/// and the way to its page.
pub fn summary(ui: &mut Ui, cx: &mut TabContext<'_>) {
    let Some(page) = Page::read(cx) else {
        return;
    };
    let i18n = page.i18n;
    let full = page.base.full(0);
    let value = page.say("payroll-a-week", &[("sum", money(i18n, full))]);
    let tip = page.tr("payroll-summary-tip");
    let name = page.tr("payroll-title");
    super::gov_ui::Account::new(&name, &value, &tip)
        .strong()
        .show(ui);
    let who = |mine: bool| {
        page.tr(if mine {
            "payroll-by-you"
        } else {
            "payroll-by-government"
        })
    };
    let pay = page.kept.pay.map_or(page.view.public_pay.rule, f64::from);
    let line = page.say(
        "payroll-summary",
        &[
            ("servants", page.people(page.base.at(0).servants)),
            ("staff", who(page.kept.staff.is_some())),
            ("pay", pct_of_milli(i18n, pay)),
            ("payer", who(page.kept.pay.is_some())),
        ],
    );
    bf_ui_kit::small(ui, &line);
    if page.late() {
        page.standing(ui);
    }
    if !page.base.enough(0) {
        page.verdict(ui);
    }
    let waiting = page.asked != page.kept;
    let line = page.tr(if waiting {
        "payroll-pending"
    } else {
        "payroll-open-line"
    });
    let open = page.tr("payroll-open");
    if super::budget::elsewhere(ui, &line, &open, 'F', "gov.payroll.open") {
        cx.payroll.open = true;
    }
}
