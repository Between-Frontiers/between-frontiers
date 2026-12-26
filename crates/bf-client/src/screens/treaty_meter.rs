//! The scale of the negotiation table: where the other side stands on the draft, and why. The
//! simulation decides by a threshold, without a draw (`treaty_table::ai_answer`): the balance of
//! the other side's account above zero accepts, zero or below does not. So the scale shows the
//! distance to that line in money, never a chance.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::theme::{sans, sans_medium};
use bf_ui_kit::tokens::{color, size, space};
use egui::{Align2, Color32, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::text::{country_name, money};
use crate::treaty_view::{Account, Bar, Weighed};

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// What the scale reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Where the pointer stands: −1 all losses, 0 the line it has to pass, 1 all gains.
    pub at: f32,
    /// The sentence (`treaties.ftl`), and the money it names.
    pub words: &'static str,
    pub amount: f64,
    /// It would sign as it is.
    pub signs: bool,
}

/// Reads the scale from the weighed draft.
pub fn read(w: &Weighed) -> Reading {
    let total = w.other_account.total + w.war_end;
    let (mut gains, mut losses) = (w.war_end.max(0.0), 0.0f64);
    for (_, v) in &w.other_account.terms {
        gains += v.max(0.0);
        losses += (-v).max(0.0);
    }
    let all = gains + losses;
    let at = if all > 0.0 {
        (total / all).clamp(-1.0, 1.0) as f32
    } else {
        0.0
    };
    let says = |at, words, amount, signs| Reading {
        at,
        words,
        amount,
        signs,
    };
    if w.proposal.clauses.is_empty() {
        return says(0.0, "table-meter-empty", 0.0, false);
    }
    // What stops or settles it whatever the balance says: the pointer stays on that side.
    match w.bar {
        Some(Bar::Victory) => return says(1.0, "table-meter-victory", 0.0, true),
        Some(Bar::Land) => return says(at.min(0.0), "table-meter-land", 0.0, false),
        Some(Bar::Cash) => return says(at.min(0.0), "table-meter-cash", 0.0, false),
        Some(Bar::Member) => return says(at.min(0.0), "table-meter-member", 0.0, false),
        None => {}
    }
    if all <= 0.0 {
        says(0.0, "table-meter-unpriced", 0.0, false)
    } else if total > 0.0 {
        says(at, "table-meter-accepts", total, true)
    } else if total < 0.0 {
        says(at, "table-meter-short", -total, false)
    } else {
        says(0.0, "table-meter-even", 0.0, false)
    }
}

const RAIL_H: f32 = 16.0;

/// The scale and its sentence.
pub fn show(ui: &mut Ui, i18n: &I18n, w: &Weighed) {
    let r = read(w);
    let name = country_name(i18n, &w.other);
    let tint = if r.signs {
        color::POSITIVE
    } else {
        color::DANGER
    };
    let words = i18n.tr_args(
        r.words,
        &[
            ("country", arg(name)),
            ("money", arg(money(i18n, r.amount))),
        ],
    );
    ui.add(
        egui::Label::new(
            RichText::new(&words)
                .font(sans_medium(size::STAT))
                .color(if w.proposal.clauses.is_empty() {
                    color::TEXT_MUTED
                } else {
                    tint
                }),
        )
        .wrap(),
    );
    let (rect, resp) = ui.allocate_exact_size(
        vec2(ui.available_width(), RAIL_H + 2.0 * space::SM),
        Sense::hover(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, &words));
    let rail = rect.shrink2(vec2(space::SM, space::SM));
    let at = ui
        .ctx()
        .animate_value_with_time(ui.scope_id().with("treaty-scale"), r.at, 0.25);
    let painter = ui.painter();
    let (left, right) = (
        Rect::from_min_max(rail.min, pos2(rail.center().x, rail.bottom())),
        Rect::from_min_max(pos2(rail.center().x, rail.top()), rail.max),
    );
    painter.rect_filled(left, 0, color::DANGER_SOFT);
    painter.rect_filled(right, 0, color::ACCENT_SOFT);
    let x = rail.center().x + at * rail.width() / 2.0;
    let run = Rect::from_x_y_ranges(
        x.min(rail.center().x)..=x.max(rail.center().x),
        rail.shrink2(vec2(0.0, 3.0)).y_range(),
    );
    bf_ui_kit::dossier::hatched_bar(ui, run, tint);
    let ends = |x: f32, a: Align2, key: &str| {
        painter.text(
            pos2(x, rail.center().y),
            a,
            i18n.tr(key),
            sans(size::SMALL),
            color::TEXT,
        );
    };
    // An end's word gives way to the bar that comes over it.
    if at > -0.6 {
        ends(
            rail.left() + space::SM,
            Align2::LEFT_CENTER,
            "table-meter-no",
        );
    }
    if at < 0.6 {
        ends(
            rail.right() - space::SM,
            Align2::RIGHT_CENTER,
            "table-meter-yes",
        );
    }
    let line = Stroke::new(1.5, color::TEXT);
    painter.vline(rail.center().x, rail.expand(3.0).y_range(), line);
    painter.vline(x, rail.y_range(), Stroke::new(2.5, color::TEXT));
    painter.add(Shape::convex_polygon(
        vec![
            pos2(x - 6.0, rect.top()),
            pos2(x + 6.0, rect.top()),
            pos2(x, rail.top() + 1.0),
        ],
        color::TEXT,
        Stroke::NONE,
    ));
}

/// The largest term of an account: the length of a whole bar.
pub fn largest(a: &Account, war_end: f64) -> f64 {
    a.terms
        .iter()
        .map(|(_, v)| v.abs())
        .fold(war_end.abs(), f64::max)
}

/// One reason of an account: its name, a bar to the left (against) or the right (for) of the
/// line, and its worth. `scale` is what a whole half stands for.
pub fn reason(ui: &mut Ui, name: &str, value: &str, v: f64, scale: f64) {
    let font = sans(size::SMALL);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let value_w = (rect.width() * 0.26).clamp(64.0, 110.0);
    let bars_w = (rect.width() * 0.32).clamp(40.0, 200.0);
    let name_w = rect.width() - value_w - bars_w - space::SM;
    let tint: Color32 = if v < 0.0 {
        color::DANGER
    } else {
        color::POSITIVE
    };
    let mut job =
        egui::text::LayoutJob::simple_singleline(name.to_owned(), font.clone(), color::TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width(name_w);
    let galley = ui.painter().layout_job(job);
    let y = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(pos2(rect.left(), y), galley, color::TEXT);
    ui.painter()
        .text(rect.right_center(), Align2::RIGHT_CENTER, value, font, tint);
    let bars = Rect::from_min_size(
        pos2(rect.left() + name_w, rect.top() + 4.0),
        vec2(bars_w, 10.0),
    );
    let x = bars.center().x;
    let len = if scale > 0.0 {
        (v.abs() / scale).min(1.0) as f32 * bars_w / 2.0
    } else {
        0.0
    };
    // The smallest reason still shows a mark.
    let len = len.max(1.5);
    let run = if v < 0.0 { x - len..=x } else { x..=x + len };
    bf_ui_kit::dossier::hatched_bar(ui, Rect::from_x_y_ranges(run, bars.y_range()), tint);
    ui.painter()
        .vline(x, rect.y_range(), Stroke::new(1.0, color::BORDER_STRONG));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bf_sim::treaty::{Clause, ClauseKind, Proposal, Side, ValueTerm};

    fn weighed(terms: &[(ValueTerm, f64)], war_end: f64, bar: Option<Bar>) -> Weighed {
        Weighed {
            other: "FRA".into(),
            proposal: Proposal {
                side_a: vec!["GBR".into()],
                side_b: vec!["FRA".into()],
                clauses: vec![Clause {
                    kind: ClauseKind::NonAggression,
                    giver: Side::Senior,
                    receiver: Side::Junior,
                    until: None,
                    note: None,
                }],
                term_years: None,
                notice_years: 0,
            },
            me: Account::default(),
            other_account: Account {
                total: terms.iter().map(|(_, v)| v).sum(),
                terms: terms.to_vec(),
                clauses: vec![0.0],
            },
            war_end,
            bar,
            likely: None,
            blocked: None,
            notes: Vec::new(),
            members: Vec::new(),
        }
    }

    /// The pointer passes the middle exactly when the answer turns, and the sentence says how
    /// much is missing or to spare.
    #[test]
    fn the_scale_turns_at_the_line_the_answer_turns() {
        let short = read(&weighed(
            &[(ValueTerm::Money, 30.0), (ValueTerm::Territory, -90.0)],
            0.0,
            None,
        ));
        assert_eq!((short.words, short.amount), ("table-meter-short", 60.0));
        assert!((short.at + 0.5).abs() < 1e-6 && !short.signs);
        let yes = read(&weighed(
            &[(ValueTerm::Money, 90.0), (ValueTerm::Territory, -30.0)],
            0.0,
            None,
        ));
        assert_eq!((yes.words, yes.amount), ("table-meter-accepts", 60.0));
        assert!(yes.at > 0.0 && yes.signs);
        // A balance of zero does not sign.
        let even = read(&weighed(
            &[(ValueTerm::Money, 30.0), (ValueTerm::Trade, -30.0)],
            0.0,
            None,
        ));
        assert!(even.at == 0.0 && !even.signs);
        assert_eq!(read(&weighed(&[], 0.0, None)).words, "table-meter-unpriced");
    }

    /// The end of the war counts, and what stops the treaty keeps the pointer off the good side.
    #[test]
    fn the_end_of_the_war_and_what_stops_the_treaty_move_the_pointer() {
        let loses = [(ValueTerm::Territory, -30.0)];
        let peace = read(&weighed(&loses, 90.0, None));
        assert_eq!((peace.words, peace.amount), ("table-meter-accepts", 60.0));
        let gains = [(ValueTerm::Money, 90.0)];
        for bar in [Bar::Land, Bar::Cash, Bar::Member] {
            let r = read(&weighed(&gains, 0.0, Some(bar)));
            assert!(r.at <= 0.0 && !r.signs, "{bar:?}");
        }
        assert!(read(&weighed(&loses, 0.0, Some(Bar::Victory))).signs);
    }
}
