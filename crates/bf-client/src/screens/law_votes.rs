//! The vote of a law by the house (switch `laws_need_votes`, `bf_sim::house`): how it stands today
//! against what the law needs, how each group votes, and what may be promised to those not yet in
//! favour.

use bf_i18n::{Arg, I18n};
use bf_sim::bills::Reading;
use bf_sim::econ::state::TAX_CLASSES;
use bf_sim::game::GameCommand;
use bf_sim::house::{Concession, No, Promise, Vote};
use bf_ui_kit::figures::{Part, collapse, sides};
use bf_ui_kit::tokens::space;
use bf_ui_kit::{Button, ButtonSize};
use egui::Ui;
use laplace_schelling::calendar::Date;

use crate::house_view::Chamber;
use crate::keys;
use crate::laws_view::LawsView;

/// A group with less of the house than this, per mille, is told with the others.
const SMALL: i32 = 30;

/// The vote of `law`; the promise the player made or took back, if any.
pub fn show(
    ui: &mut Ui,
    i18n: &I18n,
    view: &LawsView,
    law: usize,
    r: &Reading,
) -> Option<GameCommand> {
    let (vote, house) = (r.vote?, view.house()?);
    let mut asked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = space::XXS;
        let result = if vote.passes() {
            i18n.tr("bill-would-pass")
        } else {
            let short = percent(i18n, vote.needed() - vote.yes);
            i18n.tr_args("bill-would-fall", &[("value", Arg::String(short))])
        };
        bf_ui_kit::stat_line(ui, &i18n.tr("bill-majority"), &result, &needs(i18n, &vote));
        let street = percent(i18n, vote.street);
        let tip = i18n.tr_args("bill-votes-tip", &[("street", Arg::String(street))]);
        let abstain = (1000 - vote.yes - vote.no).max(0);
        let words = [
            ("bill-votes-no", vote.no),
            ("bill-votes-abstain", abstain),
            ("bill-votes-yes", vote.yes),
        ]
        .map(|(key, v)| (i18n.tr(key), percent(i18n, v), f64::from(v)));
        let part = |k: usize| Part {
            label: &words[k].0,
            value: &words[k].1,
            amount: words[k].2,
            tip: &tip,
        };
        sides(ui, &[part(0), part(1), part(2)]);
        asked = groups(ui, i18n, view, house, law);
    });
    asked
}

/// What the law needs, in words.
fn needs(i18n: &I18n, vote: &Vote) -> String {
    let args = [
        ("cast", Arg::String(percent(i18n, vote.mark.cast.into()))),
        ("house", Arg::String(percent(i18n, vote.mark.house.into()))),
        ("needed", Arg::String(percent(i18n, vote.needed()))),
    ];
    let key = match (vote.deep, vote.mark.house) {
        // An emergency asks for no part of the house, and for the common mark.
        (_, 0) => "bill-needs-emergency",
        (true, _) => "bill-needs-deep",
        (false, _) => "bill-needs-common",
    };
    i18n.tr_args(key, &args)
}

/// The groups that do not vote for `law` whole, the largest first, each with what it may be
/// promised.
fn groups(
    ui: &mut Ui,
    i18n: &I18n,
    view: &LawsView,
    house: &Chamber,
    law: usize,
) -> Option<GameCommand> {
    let votes = house.sides(law)?;
    let open = house.deals.as_ref().filter(|d| usize::from(d.law) == law);
    let missing = |g: &usize| votes[*g].no + votes[*g].abstain;
    let mut left: Vec<usize> = (0..votes.len())
        .filter(|g| missing(g) >= SMALL || house.offered(law, *g).is_some())
        .collect();
    left.sort_by_key(|g| (std::cmp::Reverse(missing(g)), *g));
    if left.is_empty() {
        return None;
    }
    bf_ui_kit::gap(ui, space::XS);
    let title = i18n.tr("bill-to-win");
    let tip = i18n.tr(if open.is_some() {
        "bill-to-win-tip"
    } else {
        "bill-to-win-first-tip"
    });
    bf_ui_kit::noted(ui, &tip, |ui| bf_ui_kit::small(ui, &title));
    let mut asked = None;
    for g in left {
        let key = view.interest_group_key(g);
        let name = i18n.tr(&format!("ig-{key}"));
        let side = &votes[g];
        let args = [
            ("no", Arg::String(percent(i18n, side.no))),
            ("abstain", Arg::String(percent(i18n, side.abstain))),
        ];
        let value = i18n.tr_args("bill-group-missing", &args);
        let Some(deals) = open else {
            bf_ui_kit::stat_line(ui, &name, &value, "");
            continue;
        };
        let path = format!("laws.deal.{key}");
        let mut fold = collapse(ui, &path, &format!("{name} · {value}"));
        if keys::item(ui, 'N', path, key, fold.rect) {
            fold.toggle(ui.ctx());
        }
        if !fold.open {
            continue;
        }
        ui.indent(("deal", g), |ui| {
            if let Some(p) = house.offered(law, g) {
                let what = [("what", Arg::String(offer_name(i18n, view, p.offer)))];
                bf_ui_kit::small(ui, &i18n.tr_args("bill-offered", &what));
                let back = i18n.tr("bill-offer-back");
                let button = Button::ghost(&back).size(ButtonSize::Small).show(ui);
                if button.clicked() {
                    asked = Some(negotiate(view, g, None));
                }
                return;
            }
            match &deals.of[g] {
                Err(no) => {
                    bf_ui_kit::small(ui, &refusal(i18n, *no));
                }
                Ok(offers) if offers.is_empty() => {
                    bf_ui_kit::small(ui, &i18n.tr("bill-nothing-to-offer"));
                }
                Ok(offers) => {
                    for o in offers {
                        let label = offer_name(i18n, view, *o);
                        let button = Button::secondary(&label)
                            .size(ButtonSize::Small)
                            .width(f32::INFINITY)
                            .show(ui);
                        if button.clicked() {
                            asked = Some(negotiate(view, g, Some(*o)));
                        }
                        button.on_hover_text(bf_ui_kit::tooltip_text(&offer_tip(i18n, *o)));
                    }
                }
            }
        });
    }
    asked
}

fn negotiate(view: &LawsView, group: usize, offer: Option<Concession>) -> GameCommand {
    GameCommand::NegotiateLaw {
        tag: view.tag.clone(),
        group: group as u16,
        offer,
    }
}

/// The i18n key of a category of public works.
const WORKS: [&str; 5] = [
    "house-works-0",
    "house-works-1",
    "house-works-2",
    "house-works-3",
    "house-works-4",
];

/// What is promised, in a few words.
pub fn offer_name(i18n: &I18n, view: &LawsView, offer: Concession) -> String {
    match offer {
        Concession::Works(w) => {
            let what = [("what", Arg::String(i18n.tr(WORKS[w as usize])))];
            i18n.tr_args("house-offer-works", &what)
        }
        Concession::Tax(k) => {
            debug_assert!(usize::from(k) < TAX_CLASSES);
            i18n.tr(&format!("house-offer-tax-{k}"))
        }
        Concession::Law(l) => {
            let name = i18n.tr(&format!("law-{}", view.law_key(l.into())));
            i18n.tr_args("house-offer-law", &[("law", Arg::String(name))])
        }
        Concession::Seat => i18n.tr("house-offer-seat"),
    }
}

/// What the promise binds the government to.
fn offer_tip(i18n: &I18n, offer: Concession) -> String {
    let key = match offer {
        Concession::Works(_) => "house-offer-works-tip",
        Concession::Tax(_) => "house-offer-tax-tip",
        Concession::Law(_) => "house-offer-law-tip",
        Concession::Seat => "house-offer-seat-tip",
    };
    format!("{}\n{}", i18n.tr(key), i18n.tr("house-broken-tip"))
}

/// A promise that binds, with the day it ends.
pub fn owed(i18n: &I18n, view: &LawsView, p: &Promise) -> String {
    let until = crate::text::month_year(i18n, (p.until.year, p.until.month));
    let args = [
        ("what", Arg::String(offer_name(i18n, view, p.offer))),
        ("date", Arg::String(until)),
    ];
    i18n.tr_args("house-owed", &args)
}

/// Why a group takes no promise, or does not enter the government.
pub fn refusal(i18n: &I18n, no: No) -> String {
    let month = |d: Date| crate::text::month_year(i18n, (d.year, d.month));
    let key = match no {
        No::Grudge(until) => {
            return i18n.tr_args("house-no-grudge", &[("date", Arg::String(month(until)))]);
        }
        No::InFavour => "house-no-in-favour",
        No::Principle => "house-no-principle",
        No::TooMany => "house-no-too-many",
        No::Offered => "house-no-offered",
        No::Small => "house-no-small",
        No::Apart => "house-no-apart",
        No::Full => "house-no-full",
    };
    i18n.tr(key)
}

/// Per mille of the house as a percentage.
pub fn percent(i18n: &I18n, per_mille: i32) -> String {
    let n = i18n.decimal(f64::from(per_mille) / 10.0, 0);
    crate::text::pct_text(i18n, n)
}
