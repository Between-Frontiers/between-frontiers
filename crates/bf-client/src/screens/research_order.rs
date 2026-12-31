//! The state's order for a technology (`Switches::tech_orders`; docs/research.pt-BR.md, "Encomenda
//! tecnológica"), beside the tree: what the technology is, and under it the order or, for a
//! practice, the public programme. Before signing, what comes with the order and without it, what
//! holds it back and what it costs; under way, how far it is and the way out. What cannot be asked
//! for says why and leads to where it is solved.

use bf_i18n::{Arg, I18n};
use bf_sim::research::{Stage, TechTree};
use bf_sim::tech_orders::{Form, Limit, Refusal};
use bf_ui_kit::Button;
use bf_ui_kit::figures::{self, Cell, CompareRow, Head};
use bf_ui_kit::tokens::space;
use egui::{Rect, Ui, Vec2};

use super::gov_ui::{STEP_VALUE_W, StepTips, control_row, step_to, stepper_typed, typed_pct};
use super::research::ResearchResponse;
use crate::keys;
use crate::sim::ResearchView;
use crate::tech_orders_view::{OrdersView, Running, SHARE_UNIT, STEP, months};
use crate::text::{money_short, month_year};

/// How wide the sheet is, and the most of the tree it may take.
const WIDTH: f32 = 400.0;
const MOST: f32 = 0.45;

/// The terms on the sheet, not yet signed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub tech: usize,
    pub share: u16,
    pub priority: bool,
}

/// What the player asks of a technology: the share and the priority, or its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ask {
    pub tech: u16,
    pub terms: Option<(u16, bool)>,
}

/// Splits the room of the tree: the tree, and the sheet at its right.
pub(super) fn split(canvas: Rect) -> (Rect, Rect) {
    let width = WIDTH.min(canvas.width() * MOST);
    let (tree, sheet) = canvas.split_left_right_at_x(canvas.right() - width);
    let tree = Rect::from_min_max(tree.min, tree.max - Vec2::new(space::MD, 0.0));
    (tree, sheet)
}

struct Cx<'a> {
    i18n: &'a I18n,
    tree: &'a TechTree,
    view: &'a ResearchView,
    orders: &'a OrdersView,
    t: usize,
}

impl Cx<'_> {
    fn name(&self, t: usize) -> String {
        self.i18n.tr(&format!("tech-{}", self.tree.techs[t].key))
    }

    fn said(&self, key: &str, args: &[(&'static str, String)]) -> String {
        let args: Vec<_> = (args.iter())
            .map(|(k, v)| (*k, Arg::String(v.clone())))
            .collect();
        self.i18n.tr_args(key, &args)
    }

    fn date(&self, when: Option<(i32, u8)>) -> String {
        when.map_or_else(
            || self.i18n.tr("order-never"),
            |when| month_year(self.i18n, when),
        )
    }

    fn pct(&self, share: f64, digits: usize) -> String {
        super::budget::pct(self.i18n, share * 100.0, digits)
    }
}

/// The sheet of technology `t` in `rect`; true when it is closed.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    i18n: &I18n,
    tree: &TechTree,
    view: &ResearchView,
    orders: &OrdersView,
    t: usize,
    draft: &mut Option<Draft>,
    out: &mut ResearchResponse,
) -> bool {
    let cx = Cx {
        i18n,
        tree,
        view,
        orders,
        t,
    };
    super::sheet(ui, rect, "research-order");
    keys::cover(ui, rect);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(space::MD)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = space::SM;
    let mut closed = false;
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let label = i18n.tr("order-close");
            let close = bf_ui_kit::close_button(ui, &label, &label);
            closed = close.clicked() || keys::single(ui, "research.order.close", 'F', close.rect);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.add(egui::Label::new(heading_text(&cx.name(t))).wrap());
            });
        });
    });
    let line = &orders.techs[t];
    let stage = tree.stage_key(t, line.stage);
    let stage = i18n.tr(&format!("tech-stage-{stage}"));
    // What signs or ends the order stays in sight under what scrolls, at the height it last had.
    let foot_id = ui.scope_id().with("research-order-foot");
    let foot_h = ui.data(|d| d.get_temp::<f32>(foot_id)).unwrap_or(0.0);
    let body = ui.available_rect_before_wrap();
    let mut top = body;
    top.max.y = (body.max.y - foot_h).max(body.min.y);
    let mut sign_off = None;
    let mut above = ui.new_child(egui::UiBuilder::new().max_rect(top));
    bf_ui_kit::dossier::scroll(&mut above, "research-order-scroll", |ui| {
        // The bar keeps its room at the right.
        ui.set_max_width(ui.available_width() - space::SM);
        bf_ui_kit::small(ui, &i18n.tr(&format!("tech-{}-desc", tree.techs[t].key)));
        bf_ui_kit::stat_row(ui, &i18n.tr("order-stage"), &stage);
        let gains = super::tech_unlocks::gains(i18n, tree, t);
        if !gains.is_empty() {
            let said = cx.said("research-gains", &[("list", gains.join(", "))]);
            bf_ui_kit::small(ui, &said);
        }
        bf_ui_kit::gap(ui, space::XS);
        let programme = tree.is_practice(t);
        let title = i18n.tr(if programme {
            "order-programme-title"
        } else {
            "order-title"
        });
        let why = i18n.tr(if programme {
            "order-programme-why"
        } else {
            "order-why"
        });
        bf_ui_kit::noted_under(ui, &why, |ui| bf_ui_kit::dossier::section(ui, &title));
        match &line.may {
            Ok(Form::Order) => sign_off = order(ui, &cx, draft, out),
            Ok(Form::Programme) => sign_off = Some(practice(ui, &cx, draft)),
            Err(refusal) => refused(ui, &cx, refusal, out),
        }
    });
    let mut height = 0.0;
    if let Some(off) = sign_off {
        let foot = Rect::from_min_max(egui::pos2(body.left(), top.bottom()), body.max);
        let mut below = ui.new_child(egui::UiBuilder::new().max_rect(foot));
        bf_ui_kit::gap(&mut below, space::XS);
        sign(&mut below, &cx, draft, off, out);
        height = below.min_rect().height() + space::SM;
    }
    if (height - foot_h).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(foot_id, height));
        ui.ctx().request_repaint();
    }
    closed
}

fn heading_text(name: &str) -> egui::RichText {
    egui::RichText::new(name)
        .font(bf_ui_kit::theme::sans_semibold(
            bf_ui_kit::tokens::size::BODY_LG,
        ))
        .color(bf_ui_kit::tokens::color::TEXT)
}

/// Why the state may not ask for it, with the way to what is missing.
fn refused(ui: &mut Ui, cx: &Cx<'_>, refusal: &Refusal, out: &mut ResearchResponse) {
    let i18n = cx.i18n;
    let programme = |ui: &mut Ui, key: &str, out: &mut ResearchResponse| {
        bf_ui_kit::body(ui, &i18n.tr(key));
        let b = Button::secondary(&i18n.tr("order-to-programme")).show(ui);
        if b.clicked() || keys::item(ui, 'O', "research.order.nuclear".into(), "n", b.rect) {
            out.programme = true;
        }
    };
    match refusal {
        Refusal::Unknown(left) => {
            let names: Vec<String> = left.iter().map(|&u| cx.name(usize::from(u))).collect();
            let first = names.first().cloned().unwrap_or_default();
            let said = [
                ("n", Arg::Num(names.len() as f64)),
                ("tech", Arg::String(first)),
            ];
            let tip = names.join("\n");
            bf_ui_kit::noted_under(ui, &tip, |ui| {
                bf_ui_kit::body(ui, &i18n.tr_args("order-needs-science", &said))
            });
            let Some(&goal) = left.last() else { return };
            if cx.view.focus == Some(goal) {
                bf_ui_kit::small(ui, &i18n.tr("order-goal-set"));
                return;
            }
            // The way passes by what only a nuclear programme opens.
            let closed =
                |&u: &u16| super::research::closed_by_programme(cx.tree, cx.view, usize::from(u));
            if left.iter().any(closed) {
                return programme(ui, "order-needs-programme", out);
            }
            let goal_name = cx.name(usize::from(goal));
            let label = cx.said("order-set-goal", &[("tech", goal_name)]);
            let b = Button::primary(&label).show(ui);
            if b.clicked() || keys::item(ui, 'O', "research.order.goal".into(), "g", b.rect) {
                out.focus = Some(Some(goal));
            }
        }
        Refusal::Bomb => programme(ui, "order-bomb", out),
        Refusal::NuclearProgramme => programme(ui, "order-in-programme", out),
        Refusal::Done => {
            bf_ui_kit::body(
                ui,
                &i18n.tr(if cx.tree.is_practice(cx.t) {
                    "order-done-practice"
                } else {
                    "order-done"
                }),
            );
        }
        Refusal::School => {
            bf_ui_kit::body(ui, &i18n.tr("order-school"));
            let link = bf_ui_kit::link(ui, &i18n.tr("order-to-schools"));
            if link.clicked()
                || keys::item(ui, 'O', "research.order.schools".into(), "e", link.rect)
            {
                out.build = Some("school");
            }
        }
    }
}

/// The terms on the sheet: what the player left there, else the order under way, else `first`.
fn terms(cx: &Cx<'_>, draft: &Option<Draft>, now: Option<&Running>, first: u16) -> Draft {
    match draft {
        Some(d) if d.tech == cx.t => *d,
        _ => Draft {
            tech: cx.t,
            share: now.map_or(first, |o| o.share),
            priority: now.is_some_and(|o| o.priority),
        },
    }
}

/// A switch with its name, which clicks too.
fn priority(ui: &mut Ui, cx: &Cx<'_>, tip: &str, on: &mut bool) {
    let label = cx.i18n.tr("order-priority");
    control_row(ui, &label, |ui| {
        let was = *on;
        let b = bf_ui_kit::toggle(ui, on);
        b.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, was, &label));
        let b = b.on_hover_text(bf_ui_kit::tooltip_text(tip));
        if keys::item(ui, 'O', "research.order.priority".into(), "p", b.rect) {
            *on = !was;
        }
    });
}

/// The order it takes the place of, which stops.
fn replaces(ui: &mut Ui, cx: &Cx<'_>, other: Option<&Running>) {
    let Some(o) = other else { return };
    let said = [
        ("tech", cx.name(usize::from(o.tech))),
        ("spent", money_short(cx.i18n, o.spent.to_f64_lossy())),
    ];
    bf_ui_kit::orders::notice(ui, false, |ui| {
        bf_ui_kit::small(ui, &cx.said("order-replaces", &said));
    });
}

/// What the foot of the sheet asks to be signed: the terms, what runs already, and the words to
/// open it, to end it and to say what ending keeps.
struct SignOff<'a> {
    now: Option<&'a Running>,
    d: Draft,
    words: [&'static str; 3],
}

const ORDER_WORDS: [&str; 3] = ["order-sign", "order-cancel", "order-cancel-keeps"];

/// Signs, changes or ends: the button of what the sheet proposes, and the way out of what runs.
fn sign(
    ui: &mut Ui,
    cx: &Cx<'_>,
    draft: &mut Option<Draft>,
    SignOff { now, d, words }: SignOff<'_>,
    out: &mut ResearchResponse,
) {
    let [open, close, keeps] = words;
    let i18n = cx.i18n;
    let tech = cx.t as u16;
    let same = now.is_some_and(|o| o.share == d.share && o.priority == d.priority);
    ui.horizontal_wrapped(|ui| {
        if !same {
            let label = i18n.tr(if now.is_some() { "order-change" } else { open });
            let b = Button::primary(&label).show(ui);
            if b.clicked() || keys::item(ui, 'O', "research.order.sign".into(), "s", b.rect) {
                out.order = Some(Ask {
                    tech,
                    terms: Some((d.share, d.priority)),
                });
            }
        }
        if now.is_some() {
            let b = Button::danger(&i18n.tr(close)).show(ui);
            if b.clicked() || keys::item(ui, 'O', "research.order.stop".into(), "x", b.rect) {
                out.order = Some(Ask { tech, terms: None });
                *draft = None;
            }
        }
    });
    if now.is_some() {
        bf_ui_kit::small(ui, &i18n.tr(keeps));
    }
}

/// What an order under way has done so far.
fn so_far(ui: &mut Ui, cx: &Cx<'_>, o: &Running) {
    let i18n = cx.i18n;
    let (at, done) = cx.orders.shown(cx.tree, cx.t);
    let next = (at.next(cx.tree.is_taught(cx.t))).unwrap_or(at);
    let next = cx.tree.stage_key(cx.t, next);
    let next = i18n.tr(&format!("tech-stage-{next}"));
    let done = done.to_f64_lossy();
    let name = cx.said("order-toward", &[("stage", next)]);
    figures::meter(ui, &name, &cx.pct(done, 0), Some(done), "");
    let since = month_year(i18n, o.since);
    bf_ui_kit::stat_row(ui, &i18n.tr("order-since"), &since);
    let spent = money_short(i18n, o.spent.to_f64_lossy());
    bf_ui_kit::stat_row(ui, &i18n.tr("order-spent"), &spent);
}

/// An order for a product: on the table, or under way.
fn order<'a>(
    ui: &mut Ui,
    cx: &Cx<'a>,
    draft: &mut Option<Draft>,
    out: &mut ResearchResponse,
) -> Option<SignOff<'a>> {
    let (i18n, v) = (cx.i18n, cx.orders);
    let tech = cx.t as u16;
    let now = v.order.as_ref().filter(|o| o.tech == tech);
    if v.ceiling == 0 {
        let b = {
            bf_ui_kit::body(ui, &i18n.tr("order-no-room"));
            Button::secondary(&i18n.tr("order-to-programme")).show(ui)
        };
        out.programme |=
            b.clicked() || keys::item(ui, 'O', "research.order.nuclear".into(), "n", b.rect);
        // What runs waits for room and spends again when it has it: the way out stays.
        let now = now?;
        so_far(ui, cx, now);
        *draft = None;
        return Some(SignOff {
            now: Some(now),
            d: terms(cx, draft, Some(now), now.share),
            words: ORDER_WORDS,
        });
    }
    if let Some(o) = now {
        so_far(ui, cx, o);
    }
    let first = match draft {
        Some(d) if d.tech == cx.t => d.share,
        _ => now.map_or_else(|| v.first_share(cx.tree, cx.t), |o| o.share),
    };
    let mut d = terms(cx, draft, now, first);
    // Under a step the share would read as nothing.
    let least = STEP.min(v.ceiling);
    d.share = d.share.clamp(least, v.ceiling);

    let unit = SHARE_UNIT / 100.0;
    let shown = f64::from(d.share) / unit;
    let step = control_row(ui, &i18n.tr("order-share"), |ui| {
        stepper_typed(
            ui,
            &super::budget::pct(i18n, shown, 2),
            STEP_VALUE_W,
            &i18n.tr("order-share-tip"),
            d.share > least,
            d.share < v.ceiling,
            StepTips {
                family: 'O',
                id: "research.order.share",
                row: 0,
            },
            typed_pct(
                i18n,
                shown,
                f64::from(least) / unit,
                f64::from(v.ceiling) / unit,
                2,
            ),
        )
    });
    let (share, most) = (i32::from(d.share), i32::from(v.ceiling));
    if let Some(to) = step_to(step, share, i32::from(STEP), unit, i32::from(least), most) {
        d.share = to as u16;
    }
    let yearly = v.yearly(d.share);
    let f = v.forecast(cx.tree, cx.t, d.share, d.priority);
    let ceiling = money_short(i18n, yearly);
    // Where the work, not the money, holds it, a year takes less than the share allows.
    let line = match f.industry.map(|end| months(v.from, end) + 1) {
        Some(left) if left > 0 => {
            let mean = (f.spent.to_f64_lossy() * 12.0 / f64::from(left)).min(yearly);
            let said = [("mean", money_short(i18n, mean)), ("money", ceiling)];
            cx.said("order-yearly-mean", &said)
        }
        _ => cx.said("order-yearly", &[("money", ceiling)]),
    };
    bf_ui_kit::noted_under(ui, &i18n.tr("order-share-tip"), |ui| {
        bf_ui_kit::small(ui, &line)
    });
    let held = |priority: bool| {
        let r = &v.setup.rule;
        let held = if priority { r.held_priority } else { r.held };
        cx.pct(f64::from(held) / 1000.0, 0)
    };
    let tip = [("low", held(false)), ("high", held(true))];
    priority(
        ui,
        cx,
        &cx.said("order-priority-tip", &tip),
        &mut d.priority,
    );
    *draft = Some(d);

    let f = v.forecast(cx.tree, cx.t, d.share, d.priority);
    bf_ui_kit::gap(ui, space::XS);
    let spent = now.map_or(0.0, |o| o.spent.to_f64_lossy()) + f.spent.to_f64_lossy();
    let rows = [
        (
            v.techs[cx.t].stage == Stage::Science && !cx.tree.is_taught(cx.t),
            "order-prototype",
            [cx.date(f.without), cx.date(f.prototype)],
        ),
        (
            true,
            "order-industry",
            [cx.date(f.without_industry), cx.date(f.industry)],
        ),
        (
            true,
            "order-total",
            [
                now.map_or_else(
                    || i18n.tr("order-nothing"),
                    |o| money_short(i18n, o.spent.to_f64_lossy()),
                ),
                money_short(i18n, spent),
            ],
        ),
    ];
    let labels = rows.each_ref().map(|(_, key, _)| i18n.tr(key));
    let cells = (rows.each_ref()).map(|(.., c)| c.each_ref().map(|c| Cell::from(c.as_str())));
    let tip = i18n.tr("order-forecast-tip");
    let table: Vec<CompareRow<'_>> = (rows.iter().zip(&labels).zip(&cells))
        .filter(|((r, _), _)| r.0)
        .map(|((_, label), cells)| CompareRow {
            label,
            cells,
            seal: None,
            asked: None,
            needs: None,
            picked: false,
            tip: &tip,
        })
        .collect();
    // Under way, the other column is what giving it up today comes to.
    let without = i18n.tr(if now.is_some() {
        "order-if-cancelled"
    } else {
        "order-without"
    });
    let with = i18n.tr("order-with");
    let heads = [Head::from(without.as_str()), Head::from(with.as_str())];
    figures::compare(ui, &heads, &table, false);
    if let (Some(with), Some(without)) = (f.industry, f.without_industry)
        && months(with, without) > 0
    {
        let time = super::monuments::months_text(i18n, i64::from(months(with, without)));
        bf_ui_kit::stat_row(ui, &i18n.tr("order-sooner"), &format!("−{time}"));
    }

    let points = v.points.to_f64_lossy();
    if points > 0.0 {
        let share = cx.pct(f.held.to_f64_lossy() / points, 0);
        let said = cx.said("order-held-value", &[("share", share)]);
        bf_ui_kit::stat_row(ui, &i18n.tr("order-held"), &said);
    }
    bf_ui_kit::orders::notice(ui, !f.helps(), |ui| {
        if !f.helps() {
            bf_ui_kit::body(ui, &i18n.tr("order-no-use"));
        }
        if let Some(limit) = f.limit {
            bf_ui_kit::small(
                ui,
                &i18n.tr(limit_key(limit, d.share, v.ceiling, d.priority)),
            );
        }
    });
    if f.limit == Some(Limit::People) && d.priority {
        let link = bf_ui_kit::link(ui, &i18n.tr("order-to-universities"));
        if link.clicked() || keys::item(ui, 'O', "research.order.people".into(), "u", link.rect) {
            out.build = Some("university");
        }
    }
    let purchases = v.purchases.to_f64_lossy();
    if yearly > purchases {
        let said = cx.said(
            "order-over-purchases",
            &[("money", money_short(i18n, purchases))],
        );
        let link = bf_ui_kit::warn_link(ui, &said);
        out.budget |=
            link.clicked() || keys::item(ui, 'O', "research.order.budget".into(), "b", link.rect);
    }
    replaces(ui, cx, v.order.as_ref().filter(|o| o.tech != tech));
    Some(SignOff {
        now,
        d,
        words: ORDER_WORDS,
    })
}

/// What holds the order back, and what the player may still do about it.
fn limit_key(limit: Limit, share: u16, ceiling: u16, priority: bool) -> &'static str {
    match limit {
        Limit::Money if share >= ceiling => "order-limit-money-most",
        Limit::Money => "order-limit-money",
        Limit::People if priority => "order-limit-people-most",
        Limit::People => "order-limit-people",
        Limit::Time => "order-limit-time",
    }
}

/// The public programme for a practice: its price is the rule's, and only the reach is chosen.
fn practice<'a>(ui: &mut Ui, cx: &Cx<'a>, draft: &mut Option<Draft>) -> SignOff<'a> {
    let (i18n, v) = (cx.i18n, cx.orders);
    let tech = cx.t as u16;
    let now = v.programme.as_ref().filter(|o| o.tech == tech);
    if let Some(o) = now {
        so_far(ui, cx, o);
    }
    let mut d = terms(cx, draft, now, 0);
    let reach = |priority| cx.pct(v.setup.practice(priority).1.to_f64_lossy(), 0);
    let tip = [("low", reach(false)), ("high", reach(true))];
    let tip = cx.said("order-programme-priority-tip", &tip);
    priority(ui, cx, &tip, &mut d.priority);
    *draft = Some(d);
    let (cost, _) = v.setup.practice(d.priority);
    let share = cx.pct(f64::from(cost) / SHARE_UNIT, 2);
    let said = [
        ("money", money_short(i18n, v.yearly(cost))),
        ("share", share),
    ];
    let yearly = cx.said("order-programme-yearly", &said);
    bf_ui_kit::stat_row(ui, &i18n.tr("order-programme-cost"), &yearly);
    bf_ui_kit::stat_row(ui, &i18n.tr("order-programme-reach"), &reach(d.priority));
    let line = &v.techs[cx.t];
    if let Some(next) = line.stage.next(true) {
        let next = i18n.tr(&format!("tech-stage-{}", cx.tree.stage_key(cx.t, next)));
        let said = [("stage", next), ("when", cx.date(v.at_this_pace(cx.t)))];
        let key = if now.is_some() {
            "order-programme-pace"
        } else {
            "order-programme-pace-alone"
        };
        bf_ui_kit::small(ui, &cx.said(key, &said));
    }
    replaces(ui, cx, v.programme.as_ref().filter(|o| o.tech != tech));
    let words = [
        "order-programme-sign",
        "order-programme-end",
        "order-programme-keeps",
    ];
    SignOff { now, d, words }
}

/// The line on the tip of a card that says the state may ask for it, or could later.
pub(super) fn hint(i18n: &I18n, orders: &OrdersView, t: usize, ui: &mut Ui) {
    let key = match &orders.techs[t].may {
        Ok(Form::Order) => "order-hint",
        Ok(Form::Programme) => "order-hint-programme",
        Err(Refusal::Unknown(_)) => "order-hint-later",
        Err(_) => return,
    };
    bf_ui_kit::small(ui, &i18n.tr(key));
}
