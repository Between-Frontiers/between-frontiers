//! What can be set in a supply contract on the negotiation table: the good, the quantity a year,
//! the price and whether it must be delivered; and, under them, what it would change at home for
//! the two countries (`supply_offer::View::preview`).

use bf_i18n::{Arg, I18n};
use bf_sim::supply_offer::Home;
use bf_sim::treaty::{Clause, ClauseKind, Side, SupplyMode, SupplyPrice};
use bf_ui_kit::theme::sans_medium;
use bf_ui_kit::tokens::{control, size, space};
use bf_ui_kit::{Button, ButtonSize};
use egui::{Align, Layout, Popup, PopupCloseBehavior, Rect, Ui, vec2};
use laplace_schelling::Fixed;

use super::budget::pct;
use super::gov_ui::{STEP_VALUE_W, StepOut, StepTips, Typed, step_width, stepper_typed, typed_pct};
use super::list_tools::{self, ListTools};
use super::treaty_sheet::{Cast, control, width_of};
use super::treaty_table::{Edit, TableUi, f, years};
use crate::agreements_view::SupplyLine;
use crate::keys;
use crate::text::{country_name, money};
use crate::treaty_view::{GoodToSell, SupplyNote, Weighed};

/// The highest price agreed, in world prices of today.
const DEAREST: f64 = 5.0;
/// The largest intention, in the most a firm contract could promise today.
const FARTHEST: f64 = 20.0;

fn says(i18n: &I18n, key: &str, args: &[(&str, String)]) -> String {
    let args: Vec<(&str, Arg)> = args
        .iter()
        .map(|(k, v)| (*k, Arg::String(v.clone())))
        .collect();
    i18n.tr_args(key, &args)
}

fn good_name(i18n: &I18n, key: &str) -> String {
    i18n.tr(&format!("good-{key}"))
}

/// A first contract of `good`: its first quantity, firm, at the world price.
pub(super) fn first(good: &GoodToSell) -> ClauseKind {
    ClauseKind::Supply {
        good: good.key.clone(),
        quantity: good.start,
        price: SupplyPrice::World {
            discount: Fixed::ZERO,
        },
        mode: SupplyMode::Firm,
    }
}

/// The margin and the line around a choice, both sides together.
const CHOICE_EDGE: f32 = 8.0;

/// 1, 2 or 5 of a power of ten, near `x`: what the − and + of a number that has no limits of its
/// own move.
fn round_step(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    let ten = 10f64.powf(x.log10().floor());
    match x / ten {
        r if r < 2.0 => ten,
        r if r < 5.0 => 2.0 * ten,
        _ => 5.0 * ten,
    }
}

/// Where a stepper that moves by `step` goes from `now`: to the next whole step.
fn stepped(out: StepOut, now: f64, step: f64, min: f64, max: f64) -> Option<f64> {
    let to = match out {
        StepOut::None => return None,
        StepOut::Step(d) if d > 0 => ((now / step + 1e-6).floor() + 1.0) * step,
        StepOut::Step(_) => ((now / step - 1e-6).ceil() - 1.0) * step,
        StepOut::Set(v) => v,
    };
    Some(to.clamp(min, max))
}

fn typed(i18n: &I18n, current: f64, min: f64, max: f64, decimals: i32) -> Typed {
    Typed {
        current,
        min,
        max,
        decimals,
        range: super::gov_ui::typed_range(i18n, &i18n.compact(min), &i18n.compact(max)),
        hint: i18n.tr("step-typed-hint"),
    }
}

/// The controls of clause `ci`, in the row of its settings.
pub(super) fn controls(
    ui: &mut Ui,
    c: &Cast<'_>,
    cl: &Clause,
    (ci, mine): (usize, bool),
    note: Option<&SupplyNote>,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let ClauseKind::Supply {
        good,
        quantity,
        price,
        mode,
    } = &cl.kind
    else {
        return;
    };
    let i18n = c.i18n;
    let sold: &[GoodToSell] = c.weighed.map_or(&[], |w| &w.goods[usize::from(!mine)]);
    pick_good(ui, c, cl, (ci, mine), sold, st, edit);
    if good.is_empty() {
        return;
    }
    let of_good = sold.iter().find(|g| g.key == *good);
    let world = note
        .map(|n| f(n.price))
        .or(of_good.map(|g| f(g.price)))
        .unwrap_or(0.0);
    let most = note
        .map(|n| f(n.most))
        .or(of_good.map(|g| f(g.most)))
        .unwrap_or(0.0);
    let mut set = |kind: ClauseKind| edit.kind = Some((ci, kind));
    let with = |quantity: Fixed, price: SupplyPrice, mode: SupplyMode| ClauseKind::Supply {
        good: good.clone(),
        quantity,
        price,
        mode,
    };
    let wide = STEP_VALUE_W + 2.0 * control::HEIGHT_SM + 2.0 * space::XS;

    let now = f(*quantity);
    let max = match mode {
        SupplyMode::Firm => most.floor(),
        SupplyMode::Intention => (most * FARTHEST).floor(),
    }
    .max(now)
    .max(1.0);
    let label = i18n.tr("table-param-quantity");
    // "13,5 milhões" is wider than the figures the stepper was made for.
    let shown = i18n.compact(now);
    let value_w = step_width(ui, std::slice::from_ref(&shown));
    let out = control(ui, &label, wide - STEP_VALUE_W + value_w, |ui| {
        stepper_typed(
            ui,
            &shown,
            value_w,
            &label,
            now > 1.0,
            now < max,
            StepTips {
                family: 'V',
                id: &format!("treaty.param.{ci}.quantity"),
                row: 0,
            },
            typed(i18n, now, 1.0, max, 0),
        )
    });
    if let Some(q) = stepped(out, now, round_step(max / 20.0).max(1.0), 1.0, max) {
        set(with(Fixed::from_f64_lossy(q.round()), *price, *mode));
    }

    // The price: the world's, so much under or over it, or one agreed for the whole term.
    let agreed = matches!(price, SupplyPrice::Agreed { .. });
    let mut to = agreed;
    let options = [
        (false, i18n.tr("supply-price-world")),
        (true, i18n.tr("supply-price-agreed")),
    ];
    let (changed, rects) = choose(ui, &mut to, &options);
    for (k, rect) in rects.into_iter().enumerate() {
        let id = format!("treaty.supply.price.{ci}.{k}");
        if keys::item(ui, 'N', id, &(2 * ci + k + 1).to_string(), rect) {
            to = k == 1;
        }
    }
    if changed || to != agreed {
        let price = match to {
            true => SupplyPrice::Agreed {
                price: Fixed::from_f64_lossy(world.max(0.01)),
            },
            false => SupplyPrice::World {
                discount: Fixed::ZERO,
            },
        };
        set(with(*quantity, price, *mode));
    }
    let tips = |id| StepTips {
        family: 'V',
        id,
        row: 1,
    };
    match price {
        SupplyPrice::World { discount } => {
            let limit = (c.cat.get("supply"))
                .and_then(|d| d.limits.iter().find(|l| l.param == "discount"))
                .map_or(0.5, |l| f(l.max))
                * 100.0;
            // The screen says how far from the world price, over it above zero; the clause keeps a
            // discount.
            let now = 0.0 - f(*discount) * 100.0;
            let shown = match now > 0.0 {
                true => format!("+{}", pct(i18n, now, 0)),
                false => pct(i18n, now, 0),
            };
            let label = i18n.tr("table-param-discount");
            let id = format!("treaty.param.{ci}.discount");
            let out = control(ui, &label, wide, |ui| {
                stepper_typed(
                    ui,
                    &shown,
                    STEP_VALUE_W,
                    &label,
                    now > -limit,
                    now < limit,
                    tips(&id),
                    typed_pct(i18n, now, -limit, limit, 0),
                )
            });
            if let Some(d) = stepped(out, now, 1.0, -limit, limit) {
                let discount = Fixed::from_f64_lossy(0.0 - d.round() / 100.0);
                set(with(*quantity, SupplyPrice::World { discount }, *mode));
            }
        }
        SupplyPrice::Agreed { price } => {
            let now = f(*price);
            let step = round_step(world.max(now) / 100.0).max(0.01);
            let max = (world * DEAREST).max(now).max(step);
            let label = i18n.tr("table-param-price");
            let id = format!("treaty.param.{ci}.price");
            let shown = money(i18n, now);
            let value_w = step_width(ui, std::slice::from_ref(&shown));
            let out = control(ui, &label, wide - STEP_VALUE_W + value_w, |ui| {
                stepper_typed(
                    ui,
                    &shown,
                    value_w,
                    &label,
                    now > step,
                    now < max,
                    tips(&id),
                    typed(i18n, now, step, max, 2),
                )
            });
            if let Some(x) = stepped(out, now, step, step, max) {
                let price = Fixed::from_f64_lossy(x);
                set(with(*quantity, SupplyPrice::Agreed { price }, *mode));
            }
        }
    }

    let mut to = *mode;
    let modes = [SupplyMode::Firm, SupplyMode::Intention];
    let options = [
        (SupplyMode::Firm, i18n.tr("supply-firm")),
        (SupplyMode::Intention, i18n.tr("supply-intention")),
    ];
    let (changed, rects) = choose(ui, &mut to, &options);
    for (k, rect) in rects.into_iter().enumerate() {
        let id = format!("treaty.supply.mode.{ci}.{k}");
        if keys::item(ui, 'M', id, &(2 * ci + k + 1).to_string(), rect) {
            to = modes[k];
        }
    }
    if changed || to != *mode {
        // A goal may pass what can be promised firm: back to firm, it comes inside it.
        let quantity = match to {
            SupplyMode::Firm if most >= 1.0 => (*quantity).min(Fixed::from_f64_lossy(most.floor())),
            _ => *quantity,
        };
        set(with(quantity, *price, to));
    }
}

/// The good, from the list of those the seller can promise today.
fn pick_good(
    ui: &mut Ui,
    c: &Cast<'_>,
    cl: &Clause,
    (ci, mine): (usize, bool),
    sold: &[GoodToSell],
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let ClauseKind::Supply { good: now, .. } = &cl.kind else {
        return;
    };
    let i18n = c.i18n;
    let label = match now.is_empty() {
        true => i18n.tr("supply-pick-good"),
        false => good_name(i18n, now),
    };
    let b = Button::secondary(&label)
        .size(ButtonSize::Small)
        .menu()
        .show(ui)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("supply-pick-good-tip")));
    let mut open = st.states_of == Some(ci);
    let was = open;
    let mut chosen = false;
    Popup::from_response(&b)
        .open_bool(&mut open)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .width(320.0)
        .show(|ui| {
            if sold.is_empty() {
                let (seller, buyer) = match mine {
                    true => (c.me, c.other),
                    false => (c.other, c.me),
                };
                let args = [
                    ("seller", country_name(i18n, seller)),
                    ("buyer", country_name(i18n, buyer)),
                ];
                bf_ui_kit::small(ui, &says(i18n, "supply-no-good", &args));
                return;
            }
            let shown = ListTools::new("supply-goods", sold.iter().collect())
                .in_popup()
                .own(i18n.tr("supply-sort-fits"))
                .sort(i18n.tr("supply-sort-money"), |a, b| {
                    (f(b.most) * f(b.price)).total_cmp(&(f(a.most) * f(a.price)))
                })
                .show(ui, i18n, |g| good_name(i18n, &g.key));
            egui::ScrollArea::vertical()
                .id_salt(("supply-goods", ci))
                .max_height(260.0)
                .show(ui, |ui| {
                    for (k, g) in shown.into_iter().enumerate() {
                        let name = good_name(i18n, &g.key);
                        let detail = says(
                            i18n,
                            "supply-good-line",
                            &[
                                ("most", i18n.compact(f(g.most))),
                                ("price", money(i18n, f(g.price))),
                            ],
                        );
                        let row = match g.key == *now {
                            true => Button::primary(&name),
                            false => Button::ghost(&name),
                        };
                        let row = row
                            .detail(Some(&detail))
                            .size(ButtonSize::Small)
                            .width(ui.available_width())
                            .show(ui);
                        let id = format!("treaty.supply.good.{ci}.{}", g.key);
                        if row.clicked() || keys::item(ui, 'G', id, &(k + 1).to_string(), row.rect)
                        {
                            edit.kind = Some((ci, first(g)));
                            chosen = true;
                        }
                    }
                });
        });
    if (was && !open) || chosen {
        st.states_of = None;
    }
    let n = (ci + 1).to_string();
    if b.clicked() || keys::item(ui, 'E', format!("treaty.supply.goods.{ci}"), &n, b.rect) {
        st.states_of = (!was).then_some(ci);
        list_tools::clear(ui.ctx(), "supply-goods");
    }
}

/// The options of a choice side by side, kept whole when the row wraps: the row has to know the
/// width before it draws them, or they run past the sheet.
fn choose<T: PartialEq + Clone>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, String)],
) -> (bool, Vec<Rect>) {
    let gaps = space::XXS * options.len().saturating_sub(1) as f32;
    let w = (options.iter())
        .map(|(_, text)| width_of(ui, text, sans_medium(size::LABEL)) + space::LG * 2.0)
        .sum::<f32>()
        + gaps
        + CHOICE_EDGE;
    let tall = control::HEIGHT_SM + CHOICE_EDGE;
    ui.allocate_ui_with_layout(vec2(w, tall), Layout::left_to_right(Align::Center), |ui| {
        bf_ui_kit::segmented_rects(ui, value, options)
    })
    .inner
}

/// Under the controls: what the goods are worth, what the two treasuries settle, what changes in
/// each country, and the way back inside what can be promised.
pub(super) fn effects(
    ui: &mut Ui,
    c: &Cast<'_>,
    cl: &Clause,
    (ci, mine): (usize, bool),
    term: Option<u16>,
    note: Option<&SupplyNote>,
    edit: &mut Edit,
) {
    let ClauseKind::Supply {
        good,
        quantity,
        price,
        mode,
    } = &cl.kind
    else {
        return;
    };
    let i18n = c.i18n;
    if good.is_empty() {
        bf_ui_kit::warn(ui, &i18n.tr("supply-good-missing"));
        return;
    }
    let Some(note) = note else {
        return;
    };
    let (seller, buyer) = match mine {
        true => (c.me, c.other),
        false => (c.other, c.me),
    };
    let (seller, buyer) = (country_name(i18n, seller), country_name(i18n, buyer));
    let of_world = f(note.price);
    let unit = match price {
        SupplyPrice::Agreed { price } => f(*price),
        SupplyPrice::World { discount } => of_world * (1.0 - f(*discount)),
    };
    let yearly = f(*quantity) * unit;
    let mut args = vec![
        ("quantity", i18n.compact(f(*quantity))),
        ("price", money(i18n, unit)),
        ("money", money(i18n, yearly)),
    ];
    let key = match term {
        Some(t) => {
            args.push(("whole", money(i18n, yearly * f64::from(t))));
            args.push(("term", years(i18n, t)));
            "supply-worth-term"
        }
        None => "supply-worth",
    };
    bf_ui_kit::small(ui, &says(i18n, key, &args));
    if *mode == SupplyMode::Firm && *quantity > note.most {
        let most = note.most.to_f64_lossy().floor();
        let args = [
            ("most", i18n.compact(most)),
            ("seller", seller.clone()),
            ("buyer", buyer.clone()),
        ];
        bf_ui_kit::warn(ui, &says(i18n, "supply-over", &args));
        if most >= 1.0 {
            let label = says(i18n, "supply-lower", &[("most", i18n.compact(most))]);
            if Button::secondary(&label)
                .size(ButtonSize::Small)
                .show(ui)
                .clicked()
            {
                edit.kind = Some((
                    ci,
                    ClauseKind::Supply {
                        good: good.clone(),
                        quantity: Fixed::from_f64_lossy(most),
                        price: *price,
                        mode: *mode,
                    },
                ));
            }
        }
        return;
    }
    let Some(p) = note.preview else {
        return;
    };
    match mode {
        SupplyMode::Intention => {
            let args = [("buyer", buyer.clone()), ("seller", seller.clone())];
            bf_ui_kit::small(ui, &says(i18n, "supply-intention-line", &args));
        }
        SupplyMode::Firm => {
            let settled = f(p.settled);
            let (payer, paid) = match settled > 0.0 {
                true => (&buyer, &seller),
                false => (&seller, &buyer),
            };
            // Less than a thousandth of the goods' worth is the rounding of the price.
            if settled.abs() < yearly.abs() / 1000.0 {
                bf_ui_kit::small(ui, &i18n.tr("supply-settled-none"));
            } else {
                let args = [
                    ("payer", payer.clone()),
                    ("paid", paid.clone()),
                    ("money", money(i18n, settled.abs())),
                ];
                bf_ui_kit::small(ui, &says(i18n, "supply-settled", &args));
            }
        }
    }
    let between = [
        ("seller", seller.clone()),
        ("buyer", buyer.clone()),
        ("before", i18n.compact(f(p.between.0))),
        ("after", i18n.compact(f(p.between.1))),
    ];
    bf_ui_kit::small(ui, &says(i18n, "supply-between", &between));
    for (country, (before, after)) in [(seller, p.seller), (buyer, p.buyer)] {
        home(ui, i18n, country, before, after);
    }
}

/// One country's market without the contract and with it; in red when its home finds less.
fn home(ui: &mut Ui, i18n: &I18n, country: String, before: Home, after: Home) {
    let share = |x: Fixed| pct(i18n, f(x) * 100.0, 0);
    let args = [
        ("country", country),
        ("price", money(i18n, f(before.price))),
        ("new", money(i18n, f(after.price))),
        ("met", share(before.met)),
        ("found", share(after.met)),
    ];
    let line = says(i18n, "supply-home", &args);
    if f(before.met) - f(after.met) >= 0.01 {
        bf_ui_kit::warn(ui, &line);
    } else {
        bf_ui_kit::small(ui, &line);
    }
}

/// The years of a contract told one by one; the whole record is in the tip.
const YEARS_TOLD: usize = 3;

/// What a contract in force promises, what the year in course sent of it, what is late and what
/// the treasuries settled.
pub(super) fn progress(ui: &mut Ui, i18n: &I18n, s: &SupplyLine, sides: [&[String]; 2]) {
    let good = good_name(i18n, &s.good);
    let quantity = i18n.compact(f(s.quantity));
    let mut args = vec![("good", good), ("quantity", quantity)];
    if s.mode == SupplyMode::Intention {
        bf_ui_kit::small(ui, &says(i18n, "supply-force-intention", &args));
        return;
    }
    let key = match s.price {
        SupplyPrice::Agreed { price } => {
            args.push(("price", money(i18n, f(price))));
            "supply-force-agreed"
        }
        SupplyPrice::World { discount } if discount == Fixed::ZERO => "supply-force-world",
        SupplyPrice::World { discount } => {
            let share = f(discount).abs() * 100.0;
            let digits = usize::from((share - share.round()).abs() > 0.05);
            args.push(("share", pct(i18n, share, digits)));
            match discount > Fixed::ZERO {
                true => "supply-force-under",
                false => "supply-force-over",
            }
        }
    };
    bf_ui_kit::small(ui, &says(i18n, key, &args));
    let Some(r) = &s.record else {
        bf_ui_kit::small(ui, &i18n.tr("supply-force-starts"));
        return;
    };
    let count = |x: Fixed| i18n.compact(f(x));
    let args = [
        ("year", r.year.to_string()),
        ("sent", count(r.sent)),
        ("owed", count(r.owed + r.late)),
    ];
    bf_ui_kit::small(ui, &says(i18n, "supply-year", &args));
    if r.late > Fixed::ZERO {
        let args = [("late", count(r.late)), ("year", (r.year - 1).to_string())];
        bf_ui_kit::warn(ui, &says(i18n, "supply-late", &args));
    }
    let settled = f(r.settled);
    if settled.abs() >= 1.0 {
        let [seller, buyer] = sides
            .map(|side| (side.first()).map_or_else(String::new, |tag| country_name(i18n, tag)));
        let (payer, paid) = match settled > 0.0 {
            true => (buyer, seller),
            false => (seller, buyer),
        };
        let args = [
            ("year", r.year.to_string()),
            ("payer", payer),
            ("paid", paid),
            ("money", money(i18n, settled.abs())),
        ];
        bf_ui_kit::small(ui, &says(i18n, "supply-year-settled", &args));
    }
    if r.unpaid {
        bf_ui_kit::warn(ui, &i18n.tr("supply-unpaid"));
    }
    let years = s.years();
    let before = &years[..years.len() - 1];
    if !before.is_empty() {
        let tell = |y: &[(i32, Fixed, Fixed)], between: &str| {
            let told = y.iter().map(|&(year, owed, sent)| {
                let args = [
                    ("year", year.to_string()),
                    ("sent", count(sent)),
                    ("owed", count(owed)),
                ];
                says(i18n, "supply-year-short", &args)
            });
            told.collect::<Vec<_>>().join(between)
        };
        let last = &before[before.len().saturating_sub(YEARS_TOLD)..];
        let line = says(i18n, "supply-years", &[("years", tell(last, "; "))]);
        bf_ui_kit::small(ui, &line).on_hover_text(bf_ui_kit::tooltip_text(&tell(before, "\n")));
    }
}

/// What a contract that ended sent of what it owed, all its years together.
pub(super) fn outcome(ui: &mut Ui, i18n: &I18n, s: &SupplyLine) {
    let Some(r) = &s.record else {
        return;
    };
    let sent: Fixed = r.years.iter().map(|y| y.sent).sum::<Fixed>() + r.sent;
    let owed: Fixed = r.years.iter().map(|y| y.owed).sum::<Fixed>() + r.owed;
    let args = [
        ("good", good_name(i18n, &s.good)),
        ("sent", i18n.compact(f(sent))),
        ("owed", i18n.compact(f(owed))),
    ];
    bf_ui_kit::small(ui, &says(i18n, "supply-outcome", &args));
}

/// Why a contract was proposed: what its buyer finds today of what it asks of the good.
pub(super) fn reasons(ui: &mut Ui, i18n: &I18n, me: &str, w: &Weighed) {
    for (c, note) in w.proposal.clauses.iter().zip(&w.notes) {
        let ClauseKind::Supply { good, .. } = &c.kind else {
            continue;
        };
        let Some(p) = note.supply.and_then(|n| n.preview) else {
            continue;
        };
        if f(p.buyer.0.met) >= 0.995 {
            continue;
        }
        let gives = match &c.giver {
            Side::Senior => &w.proposal.side_a,
            _ => &w.proposal.side_b,
        };
        let buyer = match gives.iter().any(|t| t == me) {
            true => w.other.as_str(),
            false => me,
        };
        let args = [
            ("country", country_name(i18n, buyer)),
            ("good", good_name(i18n, good)),
            ("met", pct(i18n, f(p.buyer.0.met) * 100.0, 0)),
        ];
        bf_ui_kit::body(ui, &says(i18n, "supply-why", &args));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_a_round_number_and_lands_on_whole_steps() {
        assert_eq!(round_step(0.0), 1.0);
        assert_eq!(round_step(130.0), 100.0);
        assert_eq!(round_step(420.0), 200.0);
        assert_eq!(round_step(7_300.0), 5_000.0);
        let go = |out, now| stepped(out, now, 100.0, 1.0, 1_050.0);
        assert_eq!(go(StepOut::Step(1), 430.0), Some(500.0));
        assert_eq!(go(StepOut::Step(-1), 430.0), Some(400.0));
        assert_eq!(go(StepOut::Step(1), 500.0), Some(600.0));
        assert_eq!(go(StepOut::Step(-1), 100.0), Some(1.0));
        assert_eq!(go(StepOut::Step(1), 1_000.0), Some(1_050.0));
        assert_eq!(go(StepOut::Set(437.0), 1.0), Some(437.0));
        assert_eq!(go(StepOut::None, 1.0), None);
    }
}
