//! What the map's tip, the state panel and the notices say of an occupied state: who holds it and
//! since when, its garrison against the need, the resistance and what the occupier takes; and
//! from the panel, the ways to act on it.

use bf_i18n::{Arg, I18n};
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;
use laplace_schelling::calendar::Date;

use crate::keys;
use crate::occupation_view::{Garrisoned, OccupationView, StateOccupation};
use crate::text::{country_name, date_short, money, pct_text};
use crate::treaty_view::TableView;
use crate::war_view::{WarLine, WarView};

/// The most elements one order takes on the orders' sheet.
const MOST: u32 = super::orders::MAX_COUNT;

/// What the panel of an occupied state leads to. Nothing is ordered from here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// The order of a garrison, filled in: the unit and its elements.
    Order(String, u32),
    /// The orders already given.
    Queue,
    War,
    /// The peace with this enemy, at the negotiation table.
    Peace(String),
}

/// What the panel needs to tell of a state and to act on it.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub view: &'a OccupationView,
    pub at: &'a StateOccupation,
    pub date: Date,
    pub me: Option<&'a str>,
    pub war: Option<&'a WarView>,
    pub table: Option<&'a TableView>,
    /// The forces can be ordered.
    pub orders: bool,
}

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

pub fn men(i18n: &I18n, n: u64) -> String {
    i18n.compact_short(n as f64)
}

/// Who holds it and since when.
fn held(i18n: &I18n, s: &StateOccupation, today: Date) -> String {
    let since = Date::from_days(today.to_days() - i64::from(s.weeks) * 7);
    i18n.tr_args(
        "occupation-by",
        &[
            ("by", arg(country_name(i18n, &s.by))),
            ("weeks", Arg::Num(f64::from(s.weeks))),
            ("date", arg(date_short(i18n, since))),
        ],
    )
}

fn how(i18n: &I18n, g: Garrisoned) -> String {
    i18n.tr(match g {
        Garrisoned::Coming => "occupation-how-coming",
        Garrisoned::Whole => "occupation-how-whole",
        Garrisoned::Short => "occupation-how-short",
        Garrisoned::VeryShort => "occupation-how-very-short",
    })
}

/// "4,2 mil de 6 mil".
fn kept(i18n: &I18n, s: &StateOccupation) -> String {
    let need = ("need", arg(men(i18n, s.need)));
    if s.garrisoned() == Garrisoned::Coming {
        return i18n.tr_args("occupation-need", &[need]);
    }
    i18n.tr_args("occupation-kept", &[("kept", arg(men(i18n, s.kept))), need])
}

/// Whether a step of so many tenths of a point is said in the plural: in Portuguese, from two on.
pub(super) fn many_points(tenths: i32) -> Arg<'static> {
    arg(if tenths.abs() >= 20 { "yes" } else { "no" }.into())
}

/// "23 %, subindo 1,2 ponto por semana".
fn resistance(i18n: &I18n, s: &StateOccupation) -> String {
    let level = arg(pct_text(
        i18n,
        i18n.decimal(f64::from(s.resistance) / 10.0, 0),
    ));
    // At either end of its scale it goes no further.
    let way = match s.trend {
        x if x > 0 && s.resistance < 1000 => "up",
        x if x < 0 && s.resistance > 0 => "down",
        _ => "flat",
    };
    let step = f64::from(s.trend.abs()) / 10.0;
    i18n.tr_args(
        "occupation-resistance",
        &[
            ("level", level),
            ("way", arg(way.into())),
            ("step", arg(i18n.decimal(step, 1))),
            ("many", many_points(s.trend)),
        ],
    )
}

/// The lines of the map's tip.
pub fn tip(i18n: &I18n, s: &StateOccupation, today: Date) -> String {
    let row = |key: &str, value: String| {
        let name = arg(i18n.tr(key));
        i18n.tr_args("occupation-row", &[("name", name), ("value", arg(value))])
    };
    let mut lines = vec![
        held(i18n, s, today),
        row(
            "occupation-garrison",
            format!("{} ({})", kept(i18n, s), how(i18n, s.garrisoned())),
        ),
    ];
    if s.garrisoned() != Garrisoned::Coming {
        lines.push(i18n.tr_args(
            "occupation-from",
            &[
                ("posts", arg(men(i18n, s.posts))),
                ("field", arg(men(i18n, s.field()))),
            ],
        ));
    }
    lines.push(row("occupation-resistance-name", resistance(i18n, s)));
    if s.taken > 0.0 {
        lines.push(row("occupation-taken", money(i18n, s.taken)));
    }
    lines.push(i18n.tr("occupation-split"));
    lines.join("\n")
}

/// The war in which `state` is held, among the player's.
fn war_of(war: Option<&WarView>, state: u16) -> Option<&WarLine> {
    let mut wars = war?.wars.iter();
    wars.find(|w| w.taken.contains(&state) || w.lost.contains(&state))
}

/// The section of the state panel.
pub fn section(ui: &mut Ui, i18n: &I18n, h: &Here<'_>) -> Option<Act> {
    let s = h.at;
    let mut act = None;
    ui.horizontal_wrapped(|ui| {
        bf_ui_kit::caption(ui, &i18n.tr("occupation-title"));
        let tone = match s.garrisoned() {
            Garrisoned::Coming | Garrisoned::Whole => bf_ui_kit::Tone::Neutral,
            Garrisoned::Short => bf_ui_kit::Tone::Accent,
            Garrisoned::VeryShort => bf_ui_kit::Tone::Danger,
        };
        let badge = i18n.tr_args(
            "occupation-badge",
            &[("how", arg(how(i18n, s.garrisoned())))],
        );
        bf_ui_kit::badge(ui, &badge, tone);
    });
    bf_ui_kit::body(ui, &held(i18n, s, h.date));
    bf_ui_kit::noted(ui, &i18n.tr("occupation-garrison-tip"), |ui| {
        bf_ui_kit::stat_row_label(ui, &i18n.tr("occupation-garrison"), &kept(i18n, s))
    });
    if s.garrisoned() != Garrisoned::Coming {
        for (key, n) in [
            ("occupation-posts", s.posts),
            ("occupation-field", s.field()),
        ] {
            bf_ui_kit::stat_row(ui, &i18n.tr(key), &men(i18n, n));
        }
    }
    let name = i18n.tr("occupation-resistance-name");
    bf_ui_kit::stat_row(ui, &name, &resistance(i18n, s));
    bf_ui_kit::stat_row(ui, &i18n.tr("occupation-taken"), &money(i18n, s.taken));
    bf_ui_kit::small(ui, &i18n.tr("occupation-split"));

    let me = h.me?;
    let mine = s.by == me;
    if mine && h.orders {
        act = order(ui, i18n, h).or(act);
    }
    let Some(w) = war_of(h.war, s.state) else {
        return act;
    };
    ui.horizontal_wrapped(|ui| {
        let b = Button::secondary(&i18n.tr("occupation-war"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked() || keys::single(ui, "state.occupation.war", 'W', b.rect) {
            act = Some(Act::War);
        }
        // Who leads the side makes its peace.
        let led = w.ours.first().is_some_and(|l| l == me);
        if let (true, Some(enemy)) = (led, w.theirs.first()) {
            let offered = h.table.is_some_and(|t| t.peace_from(enemy).is_some());
            let label = i18n.tr(if offered {
                "occupation-peace-offered"
            } else {
                "occupation-peace"
            });
            let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
            if b.clicked() || keys::single(ui, "state.occupation.peace", 'Q', b.rect) {
                act = Some(Act::Peace(enemy.clone()));
            }
        }
    });
    if let Some(leader) = w.ours.first().filter(|l| *l != me) {
        let leader = [("leader", arg(country_name(i18n, leader)))];
        bf_ui_kit::small(ui, &i18n.tr_args("occupation-led", &leader));
    }
    act
}

/// The order of what the garrison formations lack to cover all the land held, or the way to the
/// orders given.
fn order(ui: &mut Ui, i18n: &I18n, h: &Here<'_>) -> Option<Act> {
    let o = h.view.occupier(&h.at.by)?;
    let unit = o.unit.clone()?;
    let missing = o.missing();
    let of = |elements: u32| u64::from(elements) * u64::from(o.per_element);
    if missing == 0 {
        if o.ordered <= 0.0 {
            return None;
        }
        let coming = (o.ordered * f64::from(o.per_element)).round() as u64;
        let label = i18n.tr_args("occupation-queue", &[("men", arg(men(i18n, coming)))]);
        let b = Button::secondary(&label).size(ButtonSize::Small).show(ui);
        let go = b.clicked() || keys::single(ui, "state.occupation.order", 'E', b.rect);
        return go.then_some(Act::Queue);
    }
    let now = missing.min(MOST);
    let label = i18n.tr_args("occupation-order", &[("men", arg(men(i18n, of(now))))]);
    let b = Button::primary(&label).size(ButtonSize::Small).show(ui);
    let tip = i18n.tr_args(
        "occupation-order-tip",
        &[("men", arg(men(i18n, of(missing))))],
    );
    let b = b.on_hover_text(bf_ui_kit::tooltip_text(&tip));
    let go = b.clicked() || keys::single(ui, "state.occupation.order", 'E', b.rect);
    go.then_some(Act::Order(unit, now))
}
