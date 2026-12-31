//! The scale of the negotiation table: where the other side stands on the draft, and why. The
//! simulation decides by a threshold, without a draw (`treaty_table::ai_answer`): the balance of
//! the other side's account above zero accepts, zero or below does not. So the scale shows the
//! distance to that line in money, never a chance.

use bf_i18n::{Arg, I18n};
use bf_sim::treaty::ClauseKind;
use bf_ui_kit::theme::{sans, sans_medium};
use bf_ui_kit::tokens::{color, size, space};
use egui::{Align2, Color32, Rect, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::keys;
use crate::text::{country_name, money, money_short};
use crate::treaty_view::{Account, Bar, Likely, Weighed};
use crate::world::World;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// What the scale reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Where the pointer stands, in halves of the scale: 0 the line it has to pass, below −1 or
    /// above 1 past the end. `None`: the balance is not what decides, and there is no pointer.
    pub at: Option<f32>,
    /// The sentence (`treaties.ftl`), and the money it names.
    pub words: &'static str,
    pub amount: f64,
    /// It would sign as it is.
    pub signs: bool,
}

/// What half the scale stands for, in real dollars: a round figure near a fifth of the other
/// side's GDP. It holds while the draft changes, so that the same money always has one length.
pub fn half(other_gdp: f64) -> f64 {
    let x = other_gdp * 0.2;
    if x <= 0.0 {
        return 1.0;
    }
    let ten = 10f64.powf(x.log10().floor());
    let round = match x / ten {
        r if r < 1.5 => 1.0,
        r if r < 3.5 => 2.0,
        r if r < 7.5 => 5.0,
        _ => 10.0,
    };
    round * ten
}

/// Reads the scale from the weighed draft; `half` is what each side of it stands for.
pub fn read(w: &Weighed, half: f64) -> Reading {
    // Zero is the line where it accepts, which its own proposal sets when the draft counters it.
    let total = w.margin();
    let says = |at, words, amount, signs| Reading {
        at,
        words,
        amount,
        signs,
    };
    if w.proposal.clauses.is_empty() {
        return says(None, "table-meter-empty", 0.0, false);
    }
    // What stops or settles it whatever the balance says.
    let vetoed = w.veto.as_ref().and_then(|(ci, _)| {
        let c = w.proposal.clauses.get(*ci)?;
        Some(&c.kind)
    });
    match w.bar {
        Some(Bar::Victory) => return says(None, "table-meter-victory", 0.0, true),
        Some(Bar::Land) => {
            let words = match vetoed {
                Some(ClauseKind::Union) => "table-meter-union",
                Some(ClauseKind::ReleaseCountry { .. }) => "table-meter-release",
                Some(ClauseKind::Recognition { .. }) => "table-meter-border",
                _ => "table-meter-land",
            };
            return says(None, words, 0.0, false);
        }
        Some(Bar::Country) => return says(None, "out-fights-on", 0.0, false),
        Some(Bar::War) => return says(None, "out-will-land", 0.0, false),
        Some(Bar::Cash) => return says(None, "table-meter-cash", 0.0, false),
        Some(Bar::Loan) => return says(None, "table-meter-loan", 0.0, false),
        Some(Bar::Member) => return says(None, "table-meter-member", 0.0, false),
        None => {}
    }
    let at = Some((total / half) as f32);
    if w.unchanged() {
        return says(at, "table-meter-own", 0.0, true);
    }
    // As good to it as its own proposal, which had nothing to spare.
    if w.own.is_some() && total == 0.0 && w.likely == Some(Likely::Accept) {
        return says(at, "table-meter-own-even", 0.0, true);
    }
    // `Switches::even_peace`: the end of a war at no cost.
    if total == 0.0 && w.likely == Some(Likely::Accept) {
        says(Some(0.0), "table-meter-even-accepts", 0.0, true)
    } else if w.other_account.terms.is_empty() && w.war_end == 0.0 {
        says(None, "table-meter-unpriced", 0.0, false)
    } else if total > 0.0 {
        says(at, "table-meter-accepts", total, true)
    } else if total < 0.0 {
        says(at, "table-meter-short", -total, false)
    } else {
        says(Some(0.0), "table-meter-even", 0.0, false)
    }
}

const RAIL_H: f32 = 12.0;
/// Width from which the ends say their money.
const ENDS_WITH_MONEY: f32 = 460.0;

/// The scale and its sentence. Returns the clause the player asks to review.
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    w: &Weighed,
    half: f64,
) -> Option<usize> {
    let r = read(w, half);
    let states: &[String] = w.veto.as_ref().map_or(&[], |(_, s)| s);
    let land: Vec<String> = states.iter().map(|k| state(i18n, world, k)).collect();
    let words = i18n.tr_args(
        r.words,
        &[
            ("country", arg(country_name(i18n, &w.other))),
            ("money", arg(money(i18n, r.amount))),
            ("land", arg(land.join(", "))),
            ("count", Arg::Num(land.len() as f64)),
        ],
    );
    // The player wants the signature: the sentence is good or bad news for whoever plays.
    let tint = if w.proposal.clauses.is_empty() {
        color::TEXT_MUTED
    } else if r.signs {
        color::POSITIVE
    } else {
        color::DANGER
    };
    let mut review = None;
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(&words)
                    .font(sans_medium(size::STAT))
                    .color(tint),
            )
            .wrap(),
        );
        if let Some((ci, _)) = &w.veto {
            let b = bf_ui_kit::link(ui, &i18n.tr("table-meter-clause"));
            if b.clicked() || keys::single(ui, "treaty.review", 'I', b.rect) {
                review = Some(*ci);
            }
        }
    });
    rail(ui, i18n, r.at, half, &words);
    review
}

pub(super) fn state(i18n: &I18n, world: Option<&World>, key: &str) -> String {
    world
        .and_then(|w| w.states.iter().find(|s| s.def.key == key))
        .map_or_else(|| key.to_owned(), |s| crate::text::state_name(i18n, &s.def))
}

/// The rail, its pointer and, under it, what the ends and the line are.
fn rail(ui: &mut Ui, i18n: &I18n, at: Option<f32>, half: f64, words: &str) {
    let small = sans(size::SMALL);
    let text_h = ui.fonts_mut(|f| f.row_height(&small));
    let high = space::SM + RAIL_H + space::XS + text_h;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, words));
    let rail = Rect::from_min_size(
        pos2(rect.left() + space::SM, rect.top() + space::SM),
        vec2(rect.width() - 2.0 * space::SM, RAIL_H),
    );
    let painter = ui.painter();
    let middle = rail.center().x;
    let edge = Stroke::new(1.0, color::BORDER_STRONG);
    painter.rect(
        rail,
        0,
        color::SURFACE_SUNKEN,
        edge,
        egui::StrokeKind::Inside,
    );
    let under = rail.bottom() + space::XS;
    let end = |sign: &str, key: &str| {
        if rail.width() < ENDS_WITH_MONEY {
            i18n.tr(key)
        } else {
            format!("{} ({sign}{})", i18n.tr(key), money_short(i18n, half))
        }
    };
    for (x, a, text) in [
        (rail.left(), Align2::LEFT_TOP, end("−", "table-meter-no")),
        (middle, Align2::CENTER_TOP, i18n.tr("table-meter-line")),
        (rail.right(), Align2::RIGHT_TOP, end("+", "table-meter-yes")),
    ] {
        painter.text(pos2(x, under), a, text, small.clone(), color::TEXT_MUTED);
    }
    painter.vline(
        middle,
        rail.expand(3.0).y_range(),
        Stroke::new(1.5, color::TEXT),
    );
    let Some(at) = at else {
        return;
    };
    let shown = ui.ctx().animate_value_with_time(
        ui.scope_id().with("treaty-scale"),
        at.clamp(-1.0, 1.0),
        0.25,
    );
    let x = middle + shown * rail.width() / 2.0;
    let run = Rect::from_x_y_ranges(
        x.min(middle)..=x.max(middle),
        rail.shrink2(vec2(0.0, 2.0)).y_range(),
    );
    // The other side's account is told in plain ink: its loss is not the player's.
    bf_ui_kit::dossier::hatched_bar(ui, run, color::TEXT_MUTED);
    painter.vline(x, rail.y_range(), Stroke::new(2.5, color::TEXT));
    let tip = if at.abs() > 1.0 {
        // Past the end of the scale: the pointer turns outwards.
        let d = 6.0 * at.signum();
        let y = rail.center().y;
        vec![pos2(x, y - 6.0), pos2(x + d, y), pos2(x, y + 6.0)]
    } else {
        vec![
            pos2(x - 6.0, rect.top()),
            pos2(x + 6.0, rect.top()),
            pos2(x, rail.top() + 1.0),
        ]
    };
    painter.add(Shape::convex_polygon(tip, color::TEXT, Stroke::NONE));
}

/// The largest term of an account: the length of a whole bar.
pub fn largest(a: &Account, war_end: f64) -> f64 {
    a.terms
        .iter()
        .map(|(_, v)| v.abs())
        .fold(war_end.abs(), f64::max)
}

/// The ink of a sum: the player's own is good or bad, the other side's is told by its sign alone.
pub fn worth_ink(v: f64, mine: bool) -> Color32 {
    if !mine {
        color::TEXT
    } else if v < 0.0 {
        color::DANGER
    } else {
        color::POSITIVE
    }
}

/// One reason of an account: its name, a bar to the left (against) or the right (for) of the
/// line, and its worth. `scale` is what a whole half stands for; `mine`: the player's own, good or
/// bad news, where the other side's is plain ink.
pub fn reason(ui: &mut Ui, name: &str, value: &str, v: f64, scale: f64, mine: bool) {
    let font = sans(size::SMALL);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::hover());
    let value_w = (rect.width() * 0.26).clamp(64.0, 110.0);
    let bars_w = (rect.width() * 0.32).clamp(40.0, 200.0);
    let name_w = rect.width() - value_w - bars_w - space::SM;
    let tint = worth_ink(v, mine);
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
            answers: None,
            own: None,
            bar,
            veto: None,
            likely: None,
            loan: None,
            gone: Vec::new(),
            cannot: None,
            blocked: None,
            notes: Vec::new(),
            shut: Vec::new(),
            year: 1925,
            goods: Default::default(),
            members: Vec::new(),
            war: None,
            standing: None,
            will: None,
            kept: None,
        }
    }

    /// The pointer passes the middle exactly when the answer turns, the same money has one length
    /// whatever else is on the table, and the sentence says how much is missing or to spare.
    #[test]
    fn the_scale_turns_at_the_line_the_answer_turns() {
        let mut even = weighed(&[], 0.0, None);
        assert!(!read(&even, 100.0).signs);
        even.likely = Some(Likely::Accept);
        let even = read(&even, 100.0);
        assert_eq!(
            (even.at, even.words),
            (Some(0.0), "table-meter-even-accepts")
        );
        assert!(even.signs);
        let short = [(ValueTerm::Money, 30.0), (ValueTerm::Territory, -90.0)];
        let short = read(&weighed(&short, 0.0, None), 100.0);
        assert_eq!((short.words, short.amount), ("table-meter-short", 60.0));
        assert!((short.at.unwrap() + 0.6).abs() < 1e-6 && !short.signs);
        let alone = read(&weighed(&[(ValueTerm::Territory, -60.0)], 0.0, None), 100.0);
        assert_eq!(alone.at, short.at);
        let yes = [(ValueTerm::Money, 190.0), (ValueTerm::Territory, -30.0)];
        let yes = read(&weighed(&yes, 0.0, None), 100.0);
        assert_eq!((yes.words, yes.amount), ("table-meter-accepts", 160.0));
        assert!(yes.at.unwrap() > 1.0 && yes.signs);
        // A balance of zero does not sign.
        let even = [(ValueTerm::Money, 30.0), (ValueTerm::Trade, -30.0)];
        let even = read(&weighed(&even, 0.0, None), 100.0);
        assert!(even.at == Some(0.0) && !even.signs);
        let none = read(&weighed(&[], 0.0, None), 100.0);
        assert_eq!((none.words, none.at), ("table-meter-unpriced", None));
    }

    /// The end of the war counts, and what stops the treaty leaves no pointer on the scale.
    #[test]
    fn the_end_of_the_war_and_what_stops_the_treaty_move_the_pointer() {
        let loses = [(ValueTerm::Territory, -30.0)];
        let peace = read(&weighed(&loses, 90.0, None), 100.0);
        assert_eq!((peace.words, peace.amount), ("table-meter-accepts", 60.0));
        let gains = [(ValueTerm::Money, 90.0)];
        for bar in [Bar::Land, Bar::Country, Bar::War, Bar::Cash, Bar::Member] {
            let r = read(&weighed(&gains, 0.0, Some(bar)), 100.0);
            assert!(r.at.is_none() && !r.signs, "{bar:?}");
        }
        assert!(read(&weighed(&loses, 0.0, Some(Bar::Victory)), 100.0).signs);
    }

    #[test]
    fn half_the_scale_is_a_round_figure() {
        for (gdp, want) in [(59e9, 1e10), (100e9, 2e10), (30e9, 5e9), (0.0, 1.0)] {
            assert!(
                (half(gdp) / want - 1.0).abs() < 1e-9,
                "{gdp}: {}",
                half(gdp)
            );
        }
    }
}
