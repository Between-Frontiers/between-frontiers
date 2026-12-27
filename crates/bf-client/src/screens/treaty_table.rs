//! The negotiation table (`docs/treaties.pt-BR.md`, section 13), a rare decision of the
//! journal's agendas: the player drafts a proposal to another country clause by clause, each
//! side in its column, with the parameters inside the catalogue's limits; sees the account each
//! side makes, term by term, and the answer the other side will likely give; why the proposal
//! cannot go (a clause outside its limits or forbidden by recognition, an identical proposal
//! refused in the last months) and which clauses sleep. A proposal received is answered here
//! too: accept, refuse, or counter from it on the same table.
//!
//! A clause comes from the shelf, by category: dragged onto the side that gives it, or picked up
//! with a click and put down on a side with another. A clause on the table drags to the other side,
//! which then gives it, or back to the shelf, which takes it off. The scale above
//! ([`super::treaty_meter`]) follows every change.

use std::collections::BTreeSet;

use bf_i18n::{Arg, I18n};
use bf_sim::treaty::{
    Clause, ClauseCatalogue, ClauseKind, Currency, DebtTerms, LimitUnit, Proposal, Side,
};
use bf_sim::treaty_table::{Outcome, ProposalAnswer};
use bf_ui_kit::theme::sans;
use bf_ui_kit::tokens::{color, size, space};
use bf_ui_kit::{Button, ButtonSize, Icon};
use egui::{CursorIcon, DragAndDrop, Rect, RichText, Sense, Shape, Stroke, Ui, vec2};
use laplace_schelling::Fixed;

use super::budget::pct;
use super::journal::Response;
use super::map_pick::{self, CountryFor, Purpose, Request};
use super::treaty_meter;
use crate::flags::Flags;
use crate::keys;
use crate::text::{country_name, date_long, money, money_short};
use crate::treaty_view::{
    Account, AtSightNote, ClauseNote, LandSold, Likely, OpenLine, TableView, Weighed,
};
use crate::world::World;

fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// Width below which the two sides stack.
const TWO_COLUMNS: f32 = 680.0;
/// Width from which the shelf stands between the two sides; below it lies above them.
const SHELF_BETWEEN: f32 = 860.0;
/// Side of the small buttons of a clause's card, and height of a clause on the shelf.
const CARD_BUTTON: f32 = 26.0;
const CHIP_H: f32 = 28.0;

/// The clauses the table's editor can draft: the ones whose parameters it knows how to set.
/// The others (a country released, arms ceilings, a protected community, a debt revised) come
/// with the screens that know their parameters.
const DRAFTABLE: &[&str] = &[
    "payment",
    "debt",
    "assume_debt",
    "cede_states",
    "union",
    "techniques",
    "recognition",
    "non_aggression",
    "defence",
    "consultation",
    "border_guarantee",
    "demilitarized",
    "base",
    "passage",
    "occupation",
    "tariff_cap",
    "tariff_preference",
    "customs_union",
    "currency_peg",
    "monetary_union",
    "capital_protection",
    "financial_control",
    "tribute",
    "foreign_policy",
    "intervention",
    "troops_quota",
    "offence",
    "neutrality",
    "military_cooperation",
];

/// The drawers of the shelf: the clauses by what they are about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drawer {
    #[default]
    Money,
    Land,
    Security,
    Trade,
    Politics,
}

impl Drawer {
    pub const ALL: [Drawer; 5] = [
        Drawer::Money,
        Drawer::Land,
        Drawer::Security,
        Drawer::Trade,
        Drawer::Politics,
    ];

    fn key(self) -> &'static str {
        match self {
            Drawer::Money => "money",
            Drawer::Land => "land",
            Drawer::Security => "security",
            Drawer::Trade => "trade",
            Drawer::Politics => "politics",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Drawer::Money => Icon::Coins,
            Drawer::Land => Icon::Map,
            Drawer::Security => Icon::Shield,
            Drawer::Trade => Icon::Globe,
            Drawer::Politics => Icon::Crown,
        }
    }

    /// Where a kind of clause is kept.
    pub fn of(clause: &str) -> Self {
        match clause {
            "payment" | "debt" | "assume_debt" | "revise_debt" | "tribute" => Drawer::Money,
            "cede_states" | "release_country" | "demilitarized" | "occupation" | "base" => {
                Drawer::Land
            }
            "tariff_cap" | "tariff_preference" | "customs_union" | "currency_peg"
            | "monetary_union" | "capital_protection" | "techniques" => Drawer::Trade,
            "union" | "recognition" | "financial_control" | "foreign_policy" | "intervention"
            | "minorities" => Drawer::Politics,
            _ => Drawer::Security,
        }
    }
}

/// What the pointer carries: a clause from the shelf, or one already on the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Carried {
    New(String),
    Placed(usize),
}

/// Terms the editor steps through: none, then years.
const TERMS: [Option<u16>; 10] = [
    None,
    Some(1),
    Some(5),
    Some(10),
    Some(15),
    Some(20),
    Some(25),
    Some(30),
    Some(50),
    Some(99),
];

/// The table's state in the journal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableUi {
    /// The draft, with the player as side A, and the other party.
    pub draft: Option<(String, Proposal)>,
    /// The proposal received that the draft counters (its id): the draft goes as the answer.
    pub counter: Option<u32>,
    /// The clause picker is open for the player's column (`true`) or the other's.
    pub adding: Option<bool>,
    /// The drawer of the shelf that is open.
    pub drawer: Drawer,
    /// A clause picked up from the shelf with a click, waiting for the side that gives it.
    pub lifted: Option<String>,
    /// The clause that is open to be set; the others stay in one line.
    pub open: Option<usize>,
    /// The two accounts show their terms.
    pub account_open: bool,
    /// The clause whose states are being picked.
    pub states_of: Option<usize>,
    /// An answer to a proposal received waiting for its second click: (id, accept).
    pub confirm: Option<(u32, bool)>,
    /// The draft came from another screen (a debt to renegotiate): its other party stays, the
    /// country picked on the map does not replace it.
    pub fixed: bool,
    /// The title of a draft opened from another screen (`table-renegotiate-title`,
    /// `table-peace-title`).
    pub title: Option<&'static str>,
    /// The search for the other party by name (keyboard).
    pub find: super::country_find::FindUi,
    /// The other party, or a clause's states, asked for on the map.
    pub pick: Option<Request>,
}

impl TableUi {
    /// A new draft with `other`, fixed against the country selected on the map.
    pub fn with(me: &str, other: &str) -> Self {
        Self {
            draft: Some((other.to_owned(), empty(me, other))),
            fixed: true,
            ..Self::default()
        }
    }

    /// A new draft of the peace with `enemy`, the leader of the other side.
    pub fn peace(me: &str, enemy: &str) -> Self {
        Self {
            title: Some("table-peace-title"),
            ..Self::with(me, enemy)
        }
    }

    /// Puts the states chosen on the map in clause `ci`, and its list open. `offered` are the
    /// ones the map could light: a state of the clause out of them stays.
    pub fn set_states(&mut self, ci: usize, offered: &[&str], chosen: Vec<String>) {
        let clause = self.draft.as_mut().and_then(|(_, p)| p.clauses.get_mut(ci));
        if let Some(states) = clause.and_then(|c| states_mut(&mut c.kind)) {
            states.retain(|k| !offered.contains(&k.as_str()));
            states.extend(chosen);
            self.states_of = Some(ci);
            self.open = Some(ci);
        }
    }
}

/// The proposal with the sides swapped: the orientation the other party sent it in, or the
/// draft's from a proposal received.
pub fn swapped(p: &Proposal) -> Proposal {
    let flip = |s: &Side| match s {
        Side::Senior => Side::Junior,
        Side::Junior => Side::Senior,
        other => other.clone(),
    };
    Proposal {
        side_a: p.side_b.clone(),
        side_b: p.side_a.clone(),
        clauses: p
            .clauses
            .iter()
            .map(|c| Clause {
                giver: flip(&c.giver),
                receiver: flip(&c.receiver),
                ..c.clone()
            })
            .collect(),
        ..p.clone()
    }
}

fn empty(me: &str, other: &str) -> Proposal {
    Proposal {
        side_a: vec![me.to_owned()],
        side_b: vec![other.to_owned()],
        clauses: Vec::new(),
        term_years: None,
        notice_years: 0,
    }
}

/// Whether side A of `p` (the player, in a draft) gives clause `c`: the senior side, or (FN9, the
/// peace of two coalitions) named parties of side A.
fn a_gives(p: &Proposal, c: &Clause) -> bool {
    match &c.giver {
        Side::Senior => true,
        Side::Parties(v) => v.iter().any(|t| p.side_a.contains(t)),
        _ => false,
    }
}

/// Whether both sides give clause `c`: every party to every other (non-aggression, an alliance).
fn mutual(c: &Clause) -> bool {
    matches!(c.giver, Side::All)
}

fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

fn years(i18n: &I18n, n: u16) -> String {
    i18n.tr_args("table-years", &[("n", Arg::Num(f64::from(n)))])
}

/// A clause of kind `key` as the editor first puts it on the table, its parameters ten steps
/// above their minimum (a debt of twenty years); `giver_gdp` is the base of a share of GDP.
pub fn default_kind(cat: &ClauseCatalogue, key: &str, giver_gdp: f64) -> Option<ClauseKind> {
    let def = cat.get(key)?;
    let start = |param: &str| -> Fixed {
        let Some(l) = def.limits.iter().find(|l| l.param == param) else {
            return Fixed::ZERO;
        };
        let x = (l.min + l.step * Fixed::from_int(10)).min(l.max);
        match l.unit {
            LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly => {
                Fixed::from_f64_lossy(f(x) * giver_gdp)
            }
            LimitUnit::Fraction | LimitUnit::Years => x,
        }
    };
    use ClauseKind::*;
    Some(match key {
        "payment" => Payment {
            amount: start("amount"),
        },
        "tribute" => Tribute {
            yearly: start("yearly"),
        },
        "debt" => {
            let mut t = DebtTerms {
                principal: start("principal"),
                rate: start("rate"),
                annuity: Fixed::ZERO,
                years: 20,
                currency: Currency::Reference,
                deferrable: Fixed::ZERO,
                transfer_cap: None,
                pledge: None,
                contingent: Fixed::ZERO,
                grace_years: 0,
            };
            t.annuity = annuity(&t);
            Debt { terms: Some(t) }
        }
        "assume_debt" => AssumeDebt {
            share: start("share"),
        },
        "tariff_cap" => TariffCap {
            rate: Some(start("rate")),
        },
        "tariff_preference" => TariffPreference {
            margin: start("margin"),
        },
        "cede_states" => CedeStates { states: Vec::new() },
        "demilitarized" => Demilitarized { states: Vec::new() },
        "occupation" => Occupation { states: Vec::new() },
        "base" => Base { at: Vec::new() },
        // Without the borders it changes nothing yet (`idle-recognition`).
        "recognition" => Recognition { border: true },
        "offence" => Offence {
            against: Vec::new(),
        },
        "union" => Union,
        "techniques" => Techniques,
        "non_aggression" => NonAggression,
        "defence" => Defence,
        "consultation" => Consultation,
        "border_guarantee" => BorderGuarantee,
        "passage" => Passage,
        "customs_union" => CustomsUnion,
        "currency_peg" => CurrencyPeg,
        "monetary_union" => MonetaryUnion,
        "capital_protection" => CapitalProtection,
        "financial_control" => FinancialControl,
        "foreign_policy" => ForeignPolicy,
        "intervention" => Intervention,
        "troops_quota" => TroopsQuota,
        "neutrality" => Neutrality,
        "military_cooperation" => MilitaryCooperation,
        _ => return None,
    })
}

/// The yearly payment of a debt's terms (interest and amortization).
fn annuity(t: &DebtTerms) -> Fixed {
    Fixed::from_f64_lossy(bf_sim::treaty::level_annuity(
        f(t.principal),
        f(t.rate),
        t.years,
    ))
}

/// Sets parameter `name` of a clause (the names of `treaty::params`).
pub fn set_param(kind: &mut ClauseKind, name: &str, v: Fixed) {
    use ClauseKind::*;
    match (kind, name) {
        (Payment { amount }, "amount") => *amount = v,
        (Tribute { yearly }, "yearly") => *yearly = v,
        (AssumeDebt { share }, "share") => *share = v,
        (TariffCap { rate: Some(r) }, "rate") => *r = v,
        (TariffPreference { margin }, "margin") => *margin = v,
        (Debt { terms: Some(t) } | ReviseDebt { terms: t, .. }, name) => {
            match name {
                "principal" => t.principal = v,
                "rate" => t.rate = v,
                "years" => t.years = v.to_int_round().clamp(1, i64::from(u16::MAX)) as u16,
                "deferrable" => t.deferrable = v,
                "grace" => t.grace_years = v.to_int_round().clamp(0, i64::from(u16::MAX)) as u16,
                _ => return,
            }
            t.annuity = annuity(t);
        }
        _ => {}
    }
}

/// The states a clause names, when it names any.
fn states_mut(kind: &mut ClauseKind) -> Option<&mut Vec<String>> {
    match kind {
        ClauseKind::CedeStates { states }
        | ClauseKind::Demilitarized { states }
        | ClauseKind::Occupation { states } => Some(states),
        ClauseKind::Base { at } => Some(at),
        _ => None,
    }
}

/// What the table sends: a proposal (the other party, the draft) or an answer to one received.
pub enum Sent {
    Propose(String, Proposal),
    Answer(u32, ProposalAnswer),
}

/// The title of the window while the table shows: the label of the button that opens it, without
/// the mark of what is still to come.
pub fn title(i18n: &I18n, st: &TableUi) -> String {
    let key = if st.counter.is_some() {
        "table-counter-title"
    } else {
        st.title.unwrap_or("table-title")
    };
    i18n.tr(key).trim_end_matches('…').to_owned()
}

/// The title of the window while a proposal received shows.
pub fn received_title(i18n: &I18n, world: Option<&World>, line: &OpenLine) -> String {
    match &line.land {
        Some(l) => land_title(i18n, world, &line.from, l),
        None => i18n.tr_args(
            "table-received-title",
            &[("country", arg(country_name(i18n, &line.from)))],
        ),
    }
}

/// The table, drafting a proposal to `other` (or a counter to the proposal received
/// `st.counter`). Returns the draft to weigh.
#[allow(clippy::too_many_arguments)]
pub fn show_table(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    cat: Option<&ClauseCatalogue>,
    me: &str,
    other: Option<&str>,
    table: &TableView,
    weighed: Option<&Weighed>,
    flags: Option<&Flags>,
    st: &mut TableUi,
    out: &mut Response,
) -> Option<(String, Proposal)> {
    ui.spacing_mut().item_spacing.y = space::SM;
    let countering = st.counter.is_some();
    let Some(cat) = cat else {
        bf_ui_kit::muted(ui, &i18n.tr("table-off"));
        return None;
    };
    // The other party: one line once there is one, the two ways to choose it before. Found by name
    // it is a new draft, fixed against the map.
    let may_change = !countering && st.title.is_none();
    let party = st
        .draft
        .as_ref()
        .map(|(t, _)| t.clone())
        .filter(|t| countering || st.fixed || other == Some(t.as_str()))
        .or_else(|| other.filter(|o| *o != me).map(str::to_owned));
    if let Some(party) = party.filter(|_| !(may_change && st.find.open)) {
        super::country_find::chosen(
            ui,
            i18n,
            flags.zip(world),
            &party,
            may_change.then_some((&mut st.find, "treaty.table", 'C')),
        );
    } else if let Some(world) = world.filter(|_| may_change) {
        let id = "treaty.table";
        let asked = super::country_find::row(ui, i18n, world, me, &mut st.find, id, 'C', (id, "0"));
        if let Some(tag) = asked.tag {
            *st = TableUi::with(me, &tag);
        }
        if asked.on_map {
            st.pick = Some(Request::new(Purpose::Country(CountryFor::Treaty)));
        }
    }
    // A new other party starts a new draft; a counter keeps its own.
    if !countering && !st.fixed {
        match other {
            Some(o) if o != me => {
                if st.draft.as_ref().map(|(t, _)| t.as_str()) != Some(o) {
                    *st = TableUi {
                        draft: Some((o.to_owned(), empty(me, o))),
                        find: std::mem::take(&mut st.find),
                        pick: st.pick.take(),
                        ..TableUi::default()
                    };
                }
            }
            _ => {
                bf_ui_kit::muted(ui, &i18n.tr("table-pick-country"));
                return None;
            }
        }
    }
    let (other, mut p) = st.draft.clone()?;
    let gdp = |t: &str| table.gdp.get(t).copied().unwrap_or(0.0);
    // The scale keeps the last account while the new one is made, faded: it does not blink.
    if let Some(last) = weighed.filter(|w| w.other == other) {
        ui.scope(|ui| {
            if last.proposal != p {
                ui.multiply_opacity(0.55);
            }
            bf_ui_kit::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = space::XS;
                let half = treaty_meter::half(gdp(&other));
                let review = treaty_meter::show(ui, i18n, world, last, half);
                if review.is_some() && last.proposal == p {
                    st.open = review;
                }
                accounts(ui, i18n, me, last, &mut st.account_open);
            });
        });
    }
    let w = weighed.filter(|w| w.other == other && w.proposal == p);
    if let Some(Likely::Counter(q)) = w.and_then(|w| w.likely.as_ref()) {
        ui.horizontal_wrapped(|ui| {
            likely_counter(ui, i18n, &other, q);
            let b = Button::secondary(&i18n.tr("table-likely-use"))
                .size(ButtonSize::Small)
                .show(ui);
            if b.clicked() || keys::single(ui, "treaty.likely", 'U', b.rect) {
                p = q.clone();
                (st.states_of, st.open) = (None, None);
            }
        });
    }
    // The two sides and the shelf: between them with room, above them without.
    let width = ui.available_width();
    let mut edit = Edit::default();
    let mut zones = [Rect::NOTHING; 2];
    let mut shelf_at = Rect::NOTHING;
    let column = |ui: &mut Ui, mine: bool, st: &mut TableUi, edit: &mut Edit| {
        let giver = if mine { me } else { other.as_str() };
        let flag = flags.zip(world.and_then(|w| w.countries.iter().find(|c| c.tag() == giver)));
        side(
            ui,
            i18n,
            world,
            cat,
            &p,
            w,
            giver,
            flag,
            gdp(giver),
            mine,
            st,
            edit,
        )
    };
    if width >= SHELF_BETWEEN {
        bf_ui_kit::columns_by(ui, &[1.0, 0.62, 1.0], |cols| {
            zones[0] = column(&mut cols[0], true, st, &mut edit);
            shelf_at = shelf(&mut cols[1], i18n, cat, true, st, &mut edit);
            zones[1] = column(&mut cols[2], false, st, &mut edit);
        });
    } else {
        shelf_at = shelf(ui, i18n, cat, false, st, &mut edit);
        if width >= TWO_COLUMNS {
            bf_ui_kit::columns(ui, 2, |cols| {
                zones[0] = column(&mut cols[0], true, st, &mut edit);
                zones[1] = column(&mut cols[1], false, st, &mut edit);
            });
        } else {
            zones[0] = column(ui, true, st, &mut edit);
            zones[1] = column(ui, false, st, &mut edit);
        }
    }
    // Side by side, the shorter side takes a clause as far down as the longer one.
    if width >= TWO_COLUMNS {
        let foot = zones[0].bottom().max(zones[1].bottom());
        zones.iter_mut().for_each(|z| z.max.y = foot);
    }
    carry(ui, i18n, &p, zones, shelf_at, st, &mut edit);
    if edit.remove.is_some() || edit.swap.is_some() {
        st.states_of = None;
    }
    let before = p.clauses.len();
    let (added, removed, split) = (edit.add.is_some(), edit.remove, edit.to_debt.is_some());
    edit.apply(&mut p, cat, gdp(me), gdp(&other));
    st.open = match (st.open, removed) {
        // The new clause opens; the payment that went whole into a debt is no longer there.
        _ if added && p.clauses.len() > before => Some(before),
        _ if split => None,
        (Some(o), Some(r)) if o >= r => (o > r).then(|| o - 1),
        (open, _) => open,
    };
    // Term and notice.
    bf_ui_kit::gap(ui, space::SM);
    term(ui, i18n, &mut p);
    if let Some((refused, back)) = w.and_then(|w| w.blocked).filter(|_| !countering) {
        warn(
            ui,
            &i18n.tr_args(
                "table-blocked",
                &[
                    ("refused", arg(date_long(i18n, refused))),
                    ("back", arg(date_long(i18n, back))),
                ],
            ),
        );
    }
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "table-deadline",
            &[
                ("weeks", arg(table.deadline_weeks.to_string())),
                ("country", arg(country_name(i18n, &other))),
            ],
        ),
    );
    // Why it cannot go, and the button.
    let refusal = match w {
        Some(w) => w
            .refusal()
            .filter(|r| !(countering && *r == "table-refusal-cooldown")),
        None if p.clauses.is_empty() => Some("table-refusal-empty"),
        None => Some("table-weighing"),
    };
    if let Some(r) = refusal {
        bf_ui_kit::small(ui, &i18n.tr(r));
    }
    ui.horizontal(|ui| {
        let label = i18n.tr(if countering {
            "table-send-counter"
        } else {
            "table-propose"
        });
        let go = Button::primary(&label)
            .size(ButtonSize::Medium)
            .enabled(refusal.is_none())
            .show(ui);
        if refusal.is_none() && (go.clicked() || keys::single(ui, "treaty.propose", 'P', go.rect)) {
            out.treaty = Some(match st.counter {
                Some(id) => Sent::Answer(id, ProposalAnswer::Counter(swapped(&p))),
                None => Sent::Propose(other.clone(), p.clone()),
            });
            *st = TableUi::default();
        }
        if countering {
            let back = Button::ghost(&i18n.tr("table-counter-drop"))
                .size(ButtonSize::Medium)
                .show(ui);
            if back.clicked() || keys::single(ui, "treaty.counter.drop", 'N', back.rect) {
                *st = TableUi::default();
            }
        }
    });
    if let Some((_, d)) = st.draft.as_mut() {
        *d = p.clone();
    }
    st.draft.is_some().then_some((other, p))
}

/// What the columns asked to change, applied after both are drawn.
#[derive(Default)]
struct Edit {
    add: Option<(bool, String)>,
    remove: Option<usize>,
    /// The clause goes to the other side, which then gives it.
    swap: Option<usize>,
    param: Option<(usize, &'static str, Fixed)>,
    toggle_state: Option<(usize, String)>,
    border: Option<(usize, bool)>,
    /// PG1: what the clause asks beyond what its giver can pay at sight goes to a debt.
    to_debt: Option<(usize, Fixed)>,
}

/// PG1, "the rest as a debt": payment `ci` loses `over`, and a debt of `over` with the editor's
/// first terms (`default_kind`), of the same giver to the same receiver, joins the draft. A
/// payment with nothing left goes.
fn rest_as_debt(p: &mut Proposal, cat: &ClauseCatalogue, ci: usize, over: Fixed) {
    let Some(c) = p.clauses.get_mut(ci) else {
        return;
    };
    let ClauseKind::Payment { amount } = &mut c.kind else {
        return;
    };
    let Some(mut kind) = default_kind(cat, "debt", 0.0) else {
        return;
    };
    set_param(&mut kind, "principal", over);
    *amount -= over;
    let none_left = *amount <= Fixed::ZERO;
    let debt = Clause { kind, ..c.clone() };
    p.clauses.push(debt);
    if none_left {
        p.clauses.remove(ci);
    }
}

/// Whether clause `c` can change sides: one the editor drafts, given by one side to the other.
fn may_swap(c: &Clause) -> bool {
    DRAFTABLE.contains(&c.kind.key())
        && matches!(
            (&c.giver, &c.receiver),
            (Side::Senior, Side::Junior) | (Side::Junior, Side::Senior)
        )
}

/// Gives clause `c` from the other side: its states were the first giver's and go, and its amounts
/// come inside the limits of the new giver's GDP.
fn swap_side(c: &mut Clause, cat: &ClauseCatalogue, my_gdp: f64, other_gdp: f64) {
    if !may_swap(c) {
        return;
    }
    std::mem::swap(&mut c.giver, &mut c.receiver);
    if let Some(states) = states_mut(&mut c.kind) {
        states.clear();
    }
    let gdp = if c.giver == Side::Senior {
        my_gdp
    } else {
        other_gdp
    };
    let Some(def) = cat.get(c.kind.key()) else {
        return;
    };
    for (name, value) in bf_sim::treaty::params(&c.kind) {
        let Some(l) = def.limits.iter().find(|l| l.param == name) else {
            continue;
        };
        if !matches!(l.unit, LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly) {
            continue;
        }
        let (lo, hi) = (f(l.min) * gdp, f(l.max) * gdp);
        if f(value) < lo || f(value) > hi {
            let x = f(value).clamp(lo, hi.max(lo));
            set_param(&mut c.kind, name, Fixed::from_f64_lossy(x));
        }
    }
}

impl Edit {
    fn apply(self, p: &mut Proposal, cat: &ClauseCatalogue, my_gdp: f64, other_gdp: f64) {
        if let Some((mine, key)) = self.add {
            let gdp = if mine { my_gdp } else { other_gdp };
            if let Some(kind) = default_kind(cat, &key, gdp) {
                let (giver, receiver) = if mine {
                    (Side::Senior, Side::Junior)
                } else {
                    (Side::Junior, Side::Senior)
                };
                p.clauses.push(Clause {
                    kind,
                    giver,
                    receiver,
                    until: None,
                    note: None,
                });
            }
        }
        if let Some((ci, name, v)) = self.param
            && let Some(c) = p.clauses.get_mut(ci)
        {
            set_param(&mut c.kind, name, v);
        }
        if let Some((ci, key)) = self.toggle_state
            && let Some(states) = p.clauses.get_mut(ci).and_then(|c| states_mut(&mut c.kind))
        {
            match states.iter().position(|s| *s == key) {
                Some(i) => {
                    states.remove(i);
                }
                None => states.push(key),
            }
        }
        if let Some((ci, on)) = self.border
            && let Some(ClauseKind::Recognition { border }) =
                p.clauses.get_mut(ci).map(|c| &mut c.kind)
        {
            *border = on;
        }
        if let Some((ci, over)) = self.to_debt {
            rest_as_debt(p, cat, ci, over);
        }
        if let Some(c) = self.swap.and_then(|ci| p.clauses.get_mut(ci)) {
            swap_side(c, cat, my_gdp, other_gdp);
        }
        if let Some(ci) = self.remove
            && ci < p.clauses.len()
        {
            p.clauses.remove(ci);
        }
    }
}

/// One side's column: what `giver` gives, each clause with its parameters, its notes and what it
/// is worth to each party, and where one from the shelf is put. Returns the room it takes, where a
/// clause may be dropped.
#[allow(clippy::too_many_arguments)]
fn side(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    cat: &ClauseCatalogue,
    p: &Proposal,
    w: Option<&Weighed>,
    giver: &str,
    flag: Option<(&Flags, &crate::world::Country)>,
    gdp: f64,
    mine: bool,
    st: &mut TableUi,
    edit: &mut Edit,
) -> Rect {
    let top = ui.cursor().min;
    let width = ui.available_width();
    ui.horizontal(|ui| {
        if let Some((flags, country)) = flag {
            crate::flags::flag(ui, flags, country, 20.0);
        }
        bf_ui_kit::heading(
            ui,
            &i18n.tr_args(
                "table-gives",
                &[("country", arg(country_name(i18n, giver)))],
            ),
        );
    });
    let mut any = false;
    for (ci, c) in p.clauses.iter().enumerate() {
        // A mutual clause is edited in the other side's column and named in the player's.
        if mutual(c) && mine {
            any = true;
            let clause = arg(i18n.tr(&format!("clause-{}", c.kind.key())));
            bf_ui_kit::small(
                ui,
                &i18n.tr_args("table-mutual-line", &[("clause", clause)]),
            );
            continue;
        }
        if a_gives(p, c) != mine {
            continue;
        }
        any = true;
        let other: &[String] = if mine { &p.side_b } else { &p.side_a };
        let sides = (giver, other);
        clause(ui, i18n, world, cat, ci, c, w, sides, gdp, st, edit);
    }
    if !any {
        empty_slot(ui, &i18n.tr("table-drop-here"));
    }
    let family = if mine { 'A' } else { 'S' };
    if let Some(key) = st.lifted.clone() {
        // A clause is in hand: the side takes it.
        let clause = arg(i18n.tr(&format!("clause-{key}")));
        let put = Button::primary(&i18n.tr_args("table-put-here", &[("clause", clause)]))
            .size(ButtonSize::Small)
            .show(ui);
        if put.clicked() || keys::single(ui, &format!("treaty.put.{mine}"), family, put.rect) {
            edit.add = Some((mine, key));
            st.lifted = None;
        }
    } else {
        let open = st.adding == Some(mine);
        let add = Button::secondary(&i18n.tr("table-add"))
            .size(ButtonSize::Small)
            .show(ui);
        if add.clicked() || keys::single(ui, &format!("treaty.add.{mine}"), family, add.rect) {
            st.adding = (!open).then_some(mine);
        }
    }
    let foot = ui.min_rect().bottom().max(top.y + 120.0);
    Rect::from_min_max(top, egui::pos2(top.x + width, foot))
}

/// The dashed outline of a side with nothing on it yet.
fn empty_slot(ui: &mut Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
    let r = rect.shrink(1.0);
    let line = Stroke::new(1.0, color::BORDER_STRONG);
    let corners = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    ui.painter()
        .extend(Shape::dashed_line(&corners, line, 6.0, 4.0));
    let galley = ui.painter().layout(
        text.to_owned(),
        sans(size::SMALL),
        color::TEXT_MUTED,
        r.width() - 2.0 * space::SM,
    );
    let at = r.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, color::TEXT_MUTED);
}

/// Follows a clause being dragged: its slip under the pointer, the place that would take it lit,
/// and what the drop does.
fn carry(
    ui: &mut Ui,
    i18n: &I18n,
    p: &Proposal,
    zones: [Rect; 2],
    shelf: Rect,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let Some(carried) = DragAndDrop::payload::<Carried>(ui.ctx()) else {
        return;
    };
    let Some(at) = ui.ctx().pointer_latest_pos() else {
        return;
    };
    let clip = ui.clip_rect();
    let seen = |r: Rect| clip.contains(at) && r.contains(at);
    let side = zones.iter().position(|z| seen(*z)).map(|i| i == 0);
    // The clause's name, and the change this place would make.
    let (key, takes) = match &*carried {
        Carried::New(key) => (key.as_str(), side.map(|m| zones[usize::from(!m)])),
        Carried::Placed(ci) => {
            let Some(c) = p.clauses.get(*ci) else {
                return;
            };
            let from = a_gives(p, c);
            let place = match side {
                Some(m) if m != from && may_swap(c) => Some(zones[usize::from(!m)]),
                None if seen(shelf) => Some(shelf),
                _ => None,
            };
            (c.kind.key(), place)
        }
    };
    if let Some(r) = takes {
        let line = Stroke::new(2.0, color::ACCENT);
        ui.painter()
            .rect_stroke(r.expand(4.0), 0, line, egui::StrokeKind::Inside);
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    let label = i18n.tr(&format!("clause-{key}"));
    egui::Area::new(ui.scope_id().with("treaty-carried"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(at + vec2(10.0, 6.0))
        .show(ui.ctx(), |ui| {
            chip(ui, Drawer::of(key).icon(), &label, None, Slip::Held);
        });
    if ui.input(|i| i.pointer.any_released()) {
        if takes.is_some() {
            match &*carried {
                Carried::New(key) => edit.add = side.map(|m| (m, key.clone())),
                Carried::Placed(ci) if side.is_some() => edit.swap = Some(*ci),
                Carried::Placed(ci) => edit.remove = Some(*ci),
            }
        }
        st.adding = None;
        st.lifted = None;
        DragAndDrop::clear_payload(ui.ctx());
    }
}

/// How a slip of the shelf stands: ready to be taken, in hand, or off because it changes nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Slip {
    Ready,
    Held,
    Off,
}

/// A clause as a slip of paper: its drawer's icon and its name. `width`: the whole column's.
fn chip(ui: &mut Ui, icon: Icon, label: &str, width: Option<f32>, slip: Slip) -> egui::Response {
    let (ink, mark_ink) = match slip {
        Slip::Off => (color::TEXT_MUTED, color::TEXT_MUTED),
        _ => (color::TEXT, color::ACCENT),
    };
    const MARK: f32 = 16.0;
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_owned(), sans(size::BODY), ink);
    let around = MARK + 3.0 * space::SM;
    if let Some(w) = width {
        job.wrap = egui::text::TextWrapping::truncate_at_width(w - around);
    }
    let galley = ui.painter().layout_job(job);
    let w = width.unwrap_or(galley.size().x + around);
    let sense = match slip {
        Slip::Off => Sense::hover(),
        _ => Sense::click_and_drag(),
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, CHIP_H), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, slip != Slip::Off, label));
    let (fill, line) = if slip == Slip::Off {
        (color::SURFACE_SUNKEN, color::BORDER)
    } else if slip == Slip::Held {
        (color::ACCENT_SOFT, color::ACCENT)
    } else if resp.hovered() || resp.has_focus() {
        (color::SURFACE_HOVER, color::BORDER_STRONG)
    } else {
        (color::SURFACE_RAISED, color::BORDER)
    };
    ui.painter().rect(
        rect,
        0,
        fill,
        Stroke::new(1.0, line),
        egui::StrokeKind::Inside,
    );
    let mark = Rect::from_center_size(
        egui::pos2(rect.left() + space::SM + MARK / 2.0, rect.center().y),
        vec2(MARK, MARK),
    );
    bf_ui_kit::icons::paint_icon(ui, icon, mark, mark_ink);
    let y = rect.center().y - galley.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(mark.right() + space::SM, y), galley, ink);
    resp
}

/// The shelf: a drawer for each subject, and the clauses of the open one. Returns the room it
/// takes, where a clause dropped leaves the table.
fn shelf(
    ui: &mut Ui,
    i18n: &I18n,
    cat: &ClauseCatalogue,
    column: bool,
    st: &mut TableUi,
    edit: &mut Edit,
) -> Rect {
    let top = ui.cursor().min;
    let width = ui.available_width();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        for (k, d) in Drawer::ALL.into_iter().enumerate() {
            let tip = i18n.tr(&format!("table-drawer-{}", d.key()));
            let b = bf_ui_kit::icons::tool_button(ui, d.icon(), 30.0, &tip, st.drawer == d);
            let typed = keys::item(
                ui,
                'T',
                format!("treaty.drawer.{}", d.key()),
                &(k + 1).to_string(),
                b.rect,
            );
            if b.clicked() || typed {
                st.drawer = d;
            }
        }
    });
    bf_ui_kit::caption(ui, &i18n.tr(&format!("table-drawer-{}", st.drawer.key())));
    let chips = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
        let of_drawer = cat
            .clauses
            .iter()
            .filter(|d| DRAFTABLE.contains(&d.key.as_str()) && Drawer::of(&d.key) == st.drawer);
        for (k, def) in of_drawer.enumerate() {
            let held = st.lifted.as_deref() == Some(def.key.as_str());
            let name = i18n.tr(&format!("clause-{}", def.key));
            let wide = column.then_some(width);
            if let Some(why) = cat.idle(&def.key) {
                chip(ui, st.drawer.icon(), &name, wide, Slip::Off).on_hover_ui(|ui| {
                    bf_ui_kit::body(ui, &i18n.tr(&format!("clause-{}-effect", def.key)));
                    bf_ui_kit::small(ui, &i18n.tr(&format!("idle-{why}")));
                });
                continue;
            }
            let slip = if held { Slip::Held } else { Slip::Ready };
            let b = chip(ui, st.drawer.icon(), &name, wide, slip)
                .on_hover_cursor(CursorIcon::Grab)
                .on_hover_ui(|ui| {
                    bf_ui_kit::body(ui, &i18n.tr(&format!("clause-{}-effect", def.key)));
                    bf_ui_kit::small(
                        ui,
                        &i18n.tr(if def.once {
                            "table-once"
                        } else {
                            "table-in-force"
                        }),
                    );
                });
            b.dnd_set_drag_payload(Carried::New(def.key.clone()));
            let typed = keys::item(
                ui,
                'K',
                format!("treaty.pick.{}", def.key),
                &(k + 1).to_string(),
                b.rect,
            );
            if b.clicked() || typed {
                match st.adding.take() {
                    Some(mine) => edit.add = Some((mine, def.key.clone())),
                    None => st.lifted = (!held).then(|| def.key.clone()),
                }
            }
        }
    };
    if column {
        ui.vertical(chips);
    } else {
        ui.horizontal_wrapped(chips);
    }
    bf_ui_kit::small(
        ui,
        &i18n.tr(match (st.adding, &st.lifted) {
            (Some(true), _) => "table-shelf-mine",
            (Some(false), _) => "table-shelf-theirs",
            (None, Some(_)) => "table-shelf-held",
            (None, None) => "table-shelf-hint",
        }),
    );
    Rect::from_min_max(top, egui::pos2(top.x + width, ui.min_rect().bottom()))
}

/// What a parameter of a clause is called: the `rate` of a tariff ceiling is a tariff, not interest.
fn param_name(i18n: &I18n, clause: &str, param: &str) -> String {
    match (clause, param) {
        ("tariff_cap", "rate") => i18n.tr("table-param-tariff"),
        _ => i18n.tr(&format!("table-param-{param}")),
    }
}

/// Whether a clause's value is told in its line, and how: its money, its rate or its states.
fn figure(i18n: &I18n, world: Option<&World>, kind: &ClauseKind) -> Option<String> {
    use ClauseKind::*;
    let rate = |x: Fixed| pct(i18n, f(x) * 100.0, 0);
    Some(match kind {
        Payment { amount } => money_short(i18n, f(*amount)),
        Tribute { yearly } => i18n.tr_args(
            "table-per-year",
            &[("money", arg(money_short(i18n, f(*yearly))))],
        ),
        Debt { terms: Some(t) } | ReviseDebt { terms: t, .. } => money_short(i18n, f(t.principal)),
        AssumeDebt { share } => rate(*share),
        TariffCap { rate: Some(r) } => rate(*r),
        TariffPreference { margin } => rate(*margin),
        CedeStates { states } | Demilitarized { states } | Occupation { states } => {
            named_states(i18n, world, states)
        }
        Base { at } => named_states(i18n, world, at),
        _ => return None,
    })
}

/// "Alsácia", "Alsácia e mais 2", or that they are still to pick.
fn named_states(i18n: &I18n, world: Option<&World>, keys: &[String]) -> String {
    let Some(first) = keys.first() else {
        return i18n.tr("table-states-none");
    };
    let name = world
        .and_then(|w| w.states.iter().find(|s| s.def.key == *first))
        .map_or_else(|| first.clone(), |s| crate::text::state_name(i18n, &s.def));
    if keys.len() == 1 {
        return name;
    }
    let n = arg((keys.len() - 1).to_string());
    i18n.tr_args("table-states-more", &[("first", arg(name)), ("n", n)])
}

/// A clause that changes nothing says so; one the account does not price, when it is `open`.
fn standing(ui: &mut Ui, i18n: &I18n, n: &ClauseNote, open: bool) {
    if let Some(why) = n.idle {
        warn(ui, &i18n.tr(&format!("idle-{why}")));
    } else if let Some(front) = n.dormant.filter(|_| open) {
        bf_ui_kit::small(ui, &i18n.tr(&format!("front-{}", front.key())));
    }
}

/// The six dots of what can be dragged.
fn grip(ui: &mut Ui) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
    for x in [-2.5, 2.5] {
        for y in [-5.0, 0.0, 5.0] {
            let at = rect.center() + vec2(x, y);
            ui.painter().circle_filled(at, 1.2, color::TEXT_MUTED);
        }
    }
    resp
}

/// One clause on the table: a line that says who does what to whom and for how much, and, open,
/// what can be set in it. What is wrong with it shows either way.
#[allow(clippy::too_many_arguments)]
fn clause(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    cat: &ClauseCatalogue,
    ci: usize,
    c: &Clause,
    w: Option<&Weighed>,
    (giver, takers): (&str, &[String]),
    gdp: f64,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let key = c.kind.key();
    let note = w.and_then(|w| w.notes.get(ci));
    let open = st.open == Some(ci);
    // Low lines: eight a side fit the window at 1080.
    let slip = bf_ui_kit::card_frame()
        .inner_margin(egui::Margin::symmetric(space::LG as i8, space::SM as i8));
    slip.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = space::XS;
        let receiver = takers.first().map_or("", String::as_str);
        let said = i18n.tr_args(
            &format!("say-{key}"),
            &[
                ("giver", arg(country_name(i18n, giver))),
                ("receiver", arg(country_name(i18n, receiver))),
            ],
        );
        ui.horizontal(|ui| {
            let mark = grip(ui);
            let line = ui.available_rect_before_wrap();
            let after = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let tip = i18n.tr("table-remove");
                let b = bf_ui_kit::icons::tool_button(ui, Icon::Trash, CARD_BUTTON, &tip, false);
                if b.clicked()
                    || keys::item(
                        ui,
                        'R',
                        format!("treaty.remove.{ci}"),
                        &(ci + 1).to_string(),
                        b.rect,
                    )
                {
                    edit.remove = Some(ci);
                }
                let mut left = b.rect.left();
                if let Some(value) = figure(i18n, world, &c.kind) {
                    let shown = ui.label(RichText::new(value).font(sans(size::BODY)).strong());
                    left = shown.rect.left();
                    if let Some(a) = note.and_then(|n| n.at_sight.first()) {
                        shown.on_hover_text(bf_ui_kit::tooltip_text(&at_sight_tip(i18n, a)));
                    }
                }
                let name = RichText::new(&said)
                    .font(sans(size::BODY))
                    .color(color::TEXT);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(name).selectable(false).truncate());
                });
                left
            });
            // The line opens with a click and is what the pointer carries.
            let room = Rect::from_min_max(
                mark.rect.left_top().min(line.left_top()),
                egui::pos2(after.inner - space::XS, after.response.rect.bottom()),
            );
            let handle = ui
                .interact(
                    room,
                    ui.scope_id().with(("treaty-card", ci)),
                    Sense::click_and_drag(),
                )
                .on_hover_cursor(CursorIcon::Grab)
                .on_hover_ui(|ui| {
                    bf_ui_kit::body(ui, &said);
                    bf_ui_kit::small(ui, &i18n.tr(&format!("clause-{key}-effect")));
                    if let Some(n) = note.filter(|_| !open) {
                        standing(ui, i18n, n, true);
                    }
                });
            handle
                .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &said));
            handle.dnd_set_drag_payload(Carried::Placed(ci));
            let typed = keys::item(
                ui,
                'F',
                format!("treaty.open.{ci}"),
                &(ci + 1).to_string(),
                handle.rect,
            );
            if handle.clicked() || typed {
                st.open = (!open).then_some(ci);
            }
        });
        if open {
            settings(ui, i18n, world, cat, ci, c, giver, gdp, st, edit);
        }
        // What the table says of it.
        if let Some(n) = note {
            standing(ui, i18n, n, open);
            for param in &n.limits {
                warn(
                    ui,
                    &i18n.tr_args(
                        "table-out-of-limits",
                        &[("param", arg(param_name(i18n, key, param)))],
                    ),
                );
            }
            if n.unrecognised {
                warn(ui, &i18n.tr("table-unrecognised"));
            }
            at_sight(ui, i18n, n);
            if n.to_debt > Fixed::ZERO {
                let b = Button::secondary(&i18n.tr("table-rest-as-debt"))
                    .size(ButtonSize::Small)
                    .show(ui);
                if b.clicked()
                    || keys::item(
                        ui,
                        'D',
                        format!("treaty.debt.{ci}"),
                        &(ci + 1).to_string(),
                        b.rect,
                    )
                {
                    edit.to_debt = Some((ci, n.to_debt));
                }
            }
        }
    });
}

/// What can be set in the clause that is open: its parameters, its states, the side that gives it.
#[allow(clippy::too_many_arguments)]
fn settings(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    cat: &ClauseCatalogue,
    ci: usize,
    c: &Clause,
    giver: &str,
    gdp: f64,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let key = c.kind.key();
    // The numeric parameters, inside the catalogue's limits.
    let def = cat.get(key);
    for (row, (name, value)) in bf_sim::treaty::params(&c.kind).into_iter().enumerate() {
        let Some(l) = def.and_then(|d| d.limits.iter().find(|l| l.param == name)) else {
            continue;
        };
        let scale = match l.unit {
            LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly => gdp,
            LimitUnit::Fraction | LimitUnit::Years => 1.0,
        };
        let (lo, hi, step) = (f(l.min) * scale, f(l.max) * scale, f(l.step) * scale);
        let v = f(value);
        let shown = match l.unit {
            LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly => {
                if gdp > 0.0 {
                    pct(i18n, v / gdp * 100.0, 1)
                } else {
                    "—".into()
                }
            }
            LimitUnit::Fraction => pct(i18n, v * 100.0, if f(l.step) < 0.01 { 1 } else { 0 }),
            LimitUnit::Years => i18n.int(v.round() as i64),
        };
        let d = super::gov_ui::control_row(ui, &param_name(i18n, key, name), |ui| {
            super::gov_ui::stepper_typed(
                ui,
                &shown,
                super::gov_ui::STEP_VALUE_W,
                &param_name(i18n, key, name),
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
        // A number typed is in the unit shown (a share of GDP in %, a fraction in %, years),
        // and lands on the clause's steps.
        let x = match d {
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
            super::gov_ui::StepOut::None => None,
        };
        if let Some(x) = x {
            let x = x.clamp(lo, hi);
            edit.param = Some((ci, name, Fixed::from_f64_lossy(x)));
        }
        // The money is in the clause's line; here, what the share is of.
        if matches!(l.unit, LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly) {
            let country = arg(country_name(i18n, giver));
            bf_ui_kit::small(ui, &i18n.tr_args("table-of-gdp", &[("country", country)]));
        }
    }
    revision_lines(ui, i18n, &c.kind);
    if let ClauseKind::Debt { terms: Some(t) } = &c.kind {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "table-annuity",
                &[("money", arg(money(i18n, f(t.annuity))))],
            ),
        );
    }
    if let ClauseKind::Recognition { border } = &c.kind {
        let mut on = *border;
        let b = ui.checkbox(&mut on, i18n.tr("table-recognition-border"));
        if keys::item(
            ui,
            'B',
            format!("treaty.border.{ci}"),
            &(ci + 1).to_string(),
            b.rect,
        ) {
            edit.border = Some((ci, !*border));
        } else if b.changed() {
            edit.border = Some((ci, on));
        }
    }
    states(ui, i18n, world, ci, c, giver, st, edit);
    if may_swap(c) {
        let b = Button::ghost(&i18n.tr("table-swap"))
            .size(ButtonSize::Small)
            .show(ui);
        let typed = keys::item(
            ui,
            'O',
            format!("treaty.swap.{ci}"),
            &(ci + 1).to_string(),
            b.rect,
        );
        if b.clicked() || typed {
            edit.swap = Some(ci);
        }
    }
}

/// The terms a debt revision sets: of which treaty, and what the debt becomes.
fn revision_lines(ui: &mut Ui, i18n: &I18n, kind: &ClauseKind) {
    let ClauseKind::ReviseDebt { treaty, terms: t } = kind else {
        return;
    };
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "table-revise-of",
            &[("treaty", arg(super::ledger::treaty_name(i18n, treaty)))],
        ),
    );
    for (key, value) in [
        ("table-param-principal", money(i18n, f(t.principal))),
        ("table-param-rate", pct(i18n, f(t.rate) * 100.0, 1)),
        ("table-annuity-label", money(i18n, f(t.annuity))),
        ("table-param-years", years(i18n, t.years)),
    ] {
        bf_ui_kit::stat_row(ui, &i18n.tr(key), &value);
    }
    if t.grace_years > 0 {
        bf_ui_kit::stat_row(
            ui,
            &i18n.tr("table-param-grace"),
            &years(i18n, t.grace_years),
        );
    }
}

/// The states a clause names: how many, and the giver's states to pick from.
#[allow(clippy::too_many_arguments)]
fn states(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    ci: usize,
    c: &Clause,
    giver: &str,
    st: &mut TableUi,
    edit: &mut Edit,
) {
    let picked: BTreeSet<&str> = match &c.kind {
        ClauseKind::CedeStates { states }
        | ClauseKind::Demilitarized { states }
        | ClauseKind::Occupation { states } => states.iter().map(String::as_str).collect(),
        ClauseKind::Base { at } => at.iter().map(String::as_str).collect(),
        _ => return,
    };
    let n = picked.len();
    ui.horizontal(|ui| {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "table-states",
                &[
                    ("n", arg(i18n.int(n as i64))),
                    ("count", Arg::Num(n as f64)),
                ],
            ),
        );
        let open = st.states_of == Some(ci);
        let b = Button::ghost(&i18n.tr("table-states-pick"))
            .size(ButtonSize::Small)
            .show(ui);
        if b.clicked()
            || keys::item(
                ui,
                'E',
                format!("treaty.states.{ci}"),
                &(ci + 1).to_string(),
                b.rect,
            )
        {
            st.states_of = (!open).then_some(ci);
        }
    });
    if st.states_of != Some(ci) {
        return;
    }
    let Some(world) = world else {
        return;
    };
    let of_giver = world.states_of(giver);
    if of_giver.is_empty() {
        return;
    }
    if map_pick::button(
        ui,
        i18n,
        &format!("treaty.states.{ci}"),
        &(ci + 1).to_string(),
    ) {
        st.pick = Some(Request::states(
            Purpose::ClauseStates {
                clause: ci,
                kind: c.kind.key().to_owned(),
                giver: giver.to_owned(),
            },
            of_giver
                .iter()
                .filter(|s| picked.contains(s.def.key.as_str()))
                .map(|s| s.def.id),
        ));
    }
    egui::ScrollArea::vertical()
        .id_salt(("treaty-states", ci))
        .max_height(140.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (k, s) in of_giver.iter().enumerate() {
                    let mut on = picked.contains(s.def.key.as_str());
                    let b = ui.checkbox(&mut on, crate::text::state_name(i18n, &s.def));
                    let typed = keys::item(
                        ui,
                        'G',
                        format!("treaty.state.{ci}.{}", s.def.key),
                        &(k + 1).to_string(),
                        b.rect,
                    );
                    if b.changed() || typed {
                        edit.toggle_state = Some((ci, s.def.key.clone()));
                    }
                }
            });
        });
}

/// A clause's parameter typed in the unit it shows: a share of GDP or a fraction in percent,
/// years as a whole number; the limits in the same unit.
fn param_typed(
    i18n: &I18n,
    unit: LimitUnit,
    gdp: f64,
    v: f64,
    lo: f64,
    hi: f64,
) -> super::gov_ui::Typed {
    match unit {
        LimitUnit::ShareOfGdp | LimitUnit::ShareOfGdpYearly => {
            let of = |x: f64| if gdp > 0.0 { x / gdp * 100.0 } else { 0.0 };
            super::gov_ui::typed_pct(i18n, of(v), of(lo), of(hi), 1)
        }
        LimitUnit::Fraction => super::gov_ui::typed_pct(i18n, v * 100.0, lo * 100.0, hi * 100.0, 1),
        LimitUnit::Years => {
            super::gov_ui::typed_int(i18n, v.round() as i64, lo.round() as i64, hi.round() as i64)
        }
    }
}

/// The term and the notice of the draft. Both values sit in one width, the longest either can
/// show in this language ("No term", "99 years"), so the words stay clear of − and +.
fn term(ui: &mut Ui, i18n: &I18n, p: &mut Proposal) {
    let years = |n: u16| years(i18n, n);
    let term_text = |t: Option<u16>| t.map_or_else(|| i18n.tr("table-term-none"), years);
    let all: Vec<String> = TERMS.iter().map(|t| term_text(*t)).collect();
    let width = super::gov_ui::step_width(ui, &all);
    let at = TERMS.iter().position(|t| *t == p.term_years).unwrap_or(0);
    let d = super::gov_ui::control_row(ui, &i18n.tr("table-term"), |ui| {
        super::gov_ui::stepper_wide(
            ui,
            &term_text(p.term_years),
            width,
            &i18n.tr("table-term-tip"),
            at > 0,
            at + 1 < TERMS.len(),
            super::gov_ui::StepTips {
                family: 'W',
                id: "treaty.term",
                row: 0,
            },
        )
    });
    if d != 0 {
        p.term_years = TERMS[(at as i32 + d).clamp(0, TERMS.len() as i32 - 1) as usize];
    }
    let most = p.term_years.unwrap_or(10);
    p.notice_years = p.notice_years.min(most);
    let n = p.notice_years;
    let d = super::gov_ui::control_row(ui, &i18n.tr("table-notice"), |ui| {
        super::gov_ui::stepper_typed(
            ui,
            &years(n),
            width,
            &i18n.tr("table-notice-tip"),
            n > 0,
            n < most,
            super::gov_ui::StepTips {
                family: 'W',
                id: "treaty.notice",
                row: 1,
            },
            super::gov_ui::typed_int(i18n, i64::from(n), 0, i64::from(most)),
        )
    });
    if let Some(to) = super::gov_ui::step_to(d, i32::from(n), 1, 1.0, 0, i32::from(most)) {
        p.notice_years = to as u16;
    }
    bf_ui_kit::small(
        ui,
        &i18n.tr(if p.notice_years > 0 {
            "table-notice-some"
        } else {
            "table-notice-none"
        }),
    );
}

fn signed(i18n: &I18n, x: f64) -> String {
    if x > 0.0 {
        format!("+{}", money(i18n, x))
    } else if x < 0.0 {
        format!("−{}", money(i18n, -x))
    } else {
        money(i18n, 0.0)
    }
}

/// The two accounts under the scale, the other side's on the right as on the table: the totals,
/// and the terms on demand when one of them adds up more than one. A bar has the same length for
/// the same money on both.
fn accounts(ui: &mut Ui, i18n: &I18n, me: &str, w: &Weighed, open: &mut bool) {
    if w.proposal.clauses.is_empty() {
        return;
    }
    let scale =
        treaty_meter::largest(&w.me, 0.0).max(treaty_meter::largest(&w.other_account, w.war_end));
    let parts = |a: &Account, war_end: f64| a.terms.len() + usize::from(war_end != 0.0);
    let several = parts(&w.me, 0.0) > 1 || parts(&w.other_account, w.war_end) > 1;
    let detail = several && *open;
    let mine = |ui: &mut Ui| account(ui, i18n, me, &w.me, 0.0, scale, true, detail);
    let theirs = |ui: &mut Ui| {
        let a = &w.other_account;
        account(ui, i18n, &w.other, a, w.war_end, scale, false, detail);
    };
    if ui.available_width() >= TWO_COLUMNS {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = space::XL;
            bf_ui_kit::columns(ui, 2, |cols| {
                mine(&mut cols[0]);
                theirs(&mut cols[1]);
            });
        });
    } else {
        theirs(ui);
        mine(ui);
    }
    if several {
        let text = i18n.tr(if *open {
            "table-account-close"
        } else {
            "table-account-open"
        });
        let b = bf_ui_kit::link(ui, &text);
        if b.clicked() || keys::single(ui, "treaty.account", 'L', b.rect) {
            *open = !*open;
        }
    }
}

/// One party's account: the total and, with `detail`, each reason with its bar against `scale`.
/// `war_end`: what the end of the war adds to it. `mine`: the player's own, told as good or bad.
#[allow(clippy::too_many_arguments)]
fn account(
    ui: &mut Ui,
    i18n: &I18n,
    tag: &str,
    a: &Account,
    war_end: f64,
    scale: f64,
    mine: bool,
    detail: bool,
) {
    // Clauses the table does not price yet: "US$ 0" would read as worthless.
    if a.terms.is_empty() && war_end == 0.0 {
        let country = arg(country_name(i18n, tag));
        let text = if a.clauses.is_empty() {
            i18n.tr("table-account-empty")
        } else {
            i18n.tr_args("table-account-unpriced", &[("country", country)])
        };
        bf_ui_kit::small(ui, &text);
        return;
    }
    let sum = a.total + war_end;
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(i18n.tr_args(
                "table-account",
                &[("country", arg(country_name(i18n, tag)))],
            ))
            .font(sans(size::BODY))
            .strong(),
        );
        ui.label(
            RichText::new(signed(i18n, sum))
                .font(sans(size::BODY))
                .color(treaty_meter::worth_ink(sum, mine)),
        );
    });
    if !detail {
        return;
    }
    let mut reason =
        |name: &str, v: f64| treaty_meter::reason(ui, name, &signed(i18n, v), v, scale, mine);
    for (t, v) in &a.terms {
        reason(&i18n.tr(&format!("term-{}", t.key())), *v);
    }
    if war_end != 0.0 {
        reason(&i18n.tr("table-term-war-end"), war_end);
    }
}

/// What the other side would sign instead of the draft.
fn likely_counter(ui: &mut Ui, i18n: &I18n, other: &str, q: &Proposal) {
    let n = q.clauses.len();
    bf_ui_kit::body(
        ui,
        &i18n.tr_args(
            "table-likely-counter",
            &[
                ("country", arg(country_name(i18n, other))),
                ("n", arg(n.to_string())),
                ("count", Arg::Num(n as f64)),
            ],
        ),
    );
}

/// FN9: the peace of two coalitions, member by member: the clauses that name it (its own part),
/// its account with the war's end, and, for each member of the player's side without a player,
/// whether it accepts its part: the peace is signed only if every one does.
fn coalition(ui: &mut Ui, i18n: &I18n, w: &Weighed) {
    if w.members.is_empty() {
        return;
    }
    bf_ui_kit::heading(ui, &i18n.tr("table-coalition"));
    bf_ui_kit::small(ui, &i18n.tr("table-coalition-hint"));
    for mine in [true, false] {
        bf_ui_kit::caption(
            ui,
            &i18n.tr(if mine {
                "table-coalition-mine"
            } else {
                "table-coalition-theirs"
            }),
        );
        for m in w.members.iter().filter(|m| m.mine == mine) {
            let part = if m.clauses.is_empty() {
                i18n.tr("table-coalition-war-end-only")
            } else {
                let list: Vec<String> = m
                    .clauses
                    .iter()
                    .filter_map(|&ci| w.proposal.clauses.get(ci))
                    .map(|c| i18n.tr(&format!("clause-{}", c.kind.key())))
                    .collect();
                let mut list = list;
                list.dedup();
                list.join(", ")
            };
            let total = m.account + m.war_end;
            bf_ui_kit::stat_row(
                ui,
                &i18n.tr_args(
                    "table-coalition-member",
                    &[
                        ("country", arg(country_name(i18n, &m.tag))),
                        ("part", arg(part)),
                    ],
                ),
                &signed(i18n, total),
            );
            if m.war_end != 0.0 {
                bf_ui_kit::small(
                    ui,
                    &i18n.tr_args(
                        "table-coalition-war-end",
                        &[("value", arg(signed(i18n, m.war_end)))],
                    ),
                );
            }
            if let Some((yes, why)) = &m.accepts {
                let text = if *yes {
                    i18n.tr_args(
                        "table-coalition-accepts",
                        &[("country", arg(country_name(i18n, &m.tag)))],
                    )
                } else {
                    i18n.tr_args(
                        "table-coalition-refuses",
                        &[
                            ("country", arg(country_name(i18n, &m.tag))),
                            (
                                "term",
                                arg(why.map_or_else(
                                    || i18n.tr("table-term-unknown"),
                                    |t| i18n.tr(&format!("term-{}", t.key())),
                                )),
                            ),
                        ],
                    )
                };
                ui.add(
                    egui::Label::new(RichText::new(text).font(sans(size::SMALL)).color(if *yes {
                        color::POSITIVE
                    } else {
                        color::ACCENT
                    }))
                    .wrap(),
                );
            }
        }
    }
}

fn warn(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(sans(size::SMALL))
                .color(color::DANGER),
        )
        .wrap(),
    )
}

/// PG1: how far a payer can pay at sight, and where it comes from.
fn at_sight_tip(i18n: &I18n, a: &AtSightNote) -> String {
    let up_to = i18n.tr_args(
        "table-at-sight",
        &[
            ("country", arg(country_name(i18n, &a.payer))),
            ("limit", arg(money(i18n, a.cash + a.credit))),
        ],
    );
    let from = i18n.tr_args(
        "table-at-sight-credit",
        &[
            ("cash", arg(money(i18n, a.cash))),
            ("credit", arg(money(i18n, a.credit))),
        ],
    );
    format!("{up_to} {from}")
}

/// PG1: the warning of a payment past what its payer can pay at sight.
fn at_sight(ui: &mut Ui, i18n: &I18n, n: &ClauseNote) {
    for a in n.at_sight.iter().filter(|a| a.over > Fixed::ZERO) {
        let text = i18n.tr_args(
            "table-at-sight-over",
            &[
                ("country", arg(country_name(i18n, &a.payer))),
                ("limit", arg(money(i18n, a.cash + a.credit))),
            ],
        );
        warn(ui, &text).on_hover_text(bf_ui_kit::tooltip_text(&at_sight_tip(i18n, a)));
    }
}

/// A proposal received: what each side gives, the player's account, the deadline, and the three
/// answers: accept and refuse in two steps, counter on the table.
pub fn show_received(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    line: &OpenLine,
    st: &mut TableUi,
    out: &mut Response,
) {
    ui.spacing_mut().item_spacing.y = space::SM;
    let me = line.to.as_str();
    let other = line.from.as_str();
    if let Some(l) = &line.land {
        land_card(ui, i18n, world, other, l, out);
    }
    if line.round > 1 {
        bf_ui_kit::small(
            ui,
            &i18n.tr_args("table-round", &[("round", arg(line.round.to_string()))]),
        );
    }
    // The draft's orientation: the player as side A (FN9: the peace of two coalitions may
    // already have the player's side as side A).
    let p = if line.weighed.proposal.side_a.iter().any(|t| t == me) {
        line.weighed.proposal.clone()
    } else {
        swapped(&line.weighed.proposal)
    };
    let w = &line.weighed;
    let wide = ui.available_width() >= TWO_COLUMNS;
    let column = |ui: &mut Ui, mine: bool| {
        let giver = if mine { me } else { other };
        let several = if mine { &p.side_a } else { &p.side_b }.len() > 1;
        bf_ui_kit::heading(
            ui,
            &i18n.tr_args(
                if several {
                    "table-gives-side"
                } else {
                    "table-gives"
                },
                &[
                    ("country", arg(country_name(i18n, giver))),
                    ("article", arg(crate::text::country_article(i18n, giver))),
                ],
            ),
        );
        let mut any = false;
        for (ci, c) in p.clauses.iter().enumerate() {
            if a_gives(&p, c) != mine && !mutual(c) {
                continue;
            }
            any = true;
            // The worth to the player is told once, in its own column.
            let worth = mine || !mutual(c);
            read_only(ui, i18n, world, ci, c, w, worth);
        }
        if !any {
            bf_ui_kit::small(ui, &i18n.tr("table-gives-nothing"));
        }
    };
    if wide {
        bf_ui_kit::columns(ui, 2, |cols| {
            column(&mut cols[0], true);
            column(&mut cols[1], false);
        });
    } else {
        column(ui, true);
        column(ui, false);
    }
    let term = match p.term_years {
        None => i18n.tr("table-term-none"),
        Some(y) => years(i18n, y),
    };
    bf_ui_kit::stat_row(ui, &i18n.tr("table-term"), &term);
    bf_ui_kit::stat_row(ui, &i18n.tr("table-notice"), &years(i18n, p.notice_years));
    let scale = treaty_meter::largest(&w.me, 0.0);
    account(ui, i18n, me, &w.me, 0.0, scale, true, w.me.terms.len() > 1);
    coalition(ui, i18n, w);
    bf_ui_kit::small(
        ui,
        &i18n.tr_args(
            "table-answer-by",
            &[("date", arg(date_long(i18n, line.deadline)))],
        ),
    );
    // PG1: the cash went since it was sent; it cannot be signed as it is.
    let unpaid = w.unpaid();
    if let Some((id, accept)) = st
        .confirm
        .filter(|(id, accept)| *id == line.id && !(*accept && unpaid))
    {
        bf_ui_kit::body(
            ui,
            &i18n.tr(if accept {
                "table-accept-confirm"
            } else {
                "table-refuse-confirm"
            }),
        );
        ui.horizontal(|ui| {
            let yes_label = i18n.tr(if accept {
                "table-accept-yes"
            } else {
                "table-refuse-yes"
            });
            let yes = if accept {
                Button::primary(&yes_label)
            } else {
                Button::danger(&yes_label)
            }
            .size(ButtonSize::Medium)
            .show(ui);
            if yes.clicked() || keys::single(ui, "treaty.answer.yes", 'Y', yes.rect) {
                out.treaty = Some(Sent::Answer(
                    id,
                    if accept {
                        ProposalAnswer::Accept
                    } else {
                        ProposalAnswer::Refuse
                    },
                ));
                st.confirm = None;
            }
            let no = Button::ghost(&i18n.tr("table-answer-back"))
                .size(ButtonSize::Medium)
                .show(ui);
            if no.clicked() || keys::single(ui, "treaty.answer.no", 'N', no.rect) {
                st.confirm = None;
            }
        });
        return;
    }
    ui.horizontal(|ui| {
        let accept = Button::primary(&i18n.tr("table-accept"))
            .size(ButtonSize::Medium)
            .enabled(!unpaid)
            .show(ui);
        if !unpaid
            && (accept.clicked() || keys::single(ui, "treaty.answer.accept", 'A', accept.rect))
        {
            st.confirm = Some((line.id, true));
        }
        let refuse = Button::secondary(&i18n.tr("table-refuse"))
            .size(ButtonSize::Medium)
            .show(ui);
        if refuse.clicked() || keys::single(ui, "treaty.answer.refuse", 'R', refuse.rect) {
            st.confirm = Some((line.id, false));
        }
        let may_counter = line.round < bf_sim::treaty_table::MAX_ROUNDS;
        let counter = Button::secondary(&i18n.tr("table-counter"))
            .size(ButtonSize::Medium)
            .enabled(may_counter)
            .show(ui);
        if may_counter
            && (counter.clicked() || keys::single(ui, "treaty.answer.counter", 'C', counter.rect))
        {
            *st = TableUi {
                draft: Some((other.to_owned(), p.clone())),
                counter: Some(line.id),
                ..TableUi::default()
            };
        }
        // Beside the buttons, not above them: the answers stay on the first screen.
        if unpaid {
            bf_ui_kit::small(
                ui,
                &i18n.tr(if may_counter {
                    "table-accept-at-sight-counter"
                } else {
                    "table-accept-at-sight"
                }),
            );
        }
    });
    if line.round >= bf_sim::treaty_table::MAX_ROUNDS {
        bf_ui_kit::small(ui, &i18n.tr("table-last-round"));
    }
}

/// The names of the states of an offer of land.
fn land_names(i18n: &I18n, world: Option<&World>, l: &LandSold) -> String {
    let name = |k: &String| {
        world
            .and_then(|w| w.states.iter().find(|s| s.def.key == *k))
            .map_or_else(|| k.clone(), |s| crate::text::state_name(i18n, &s.def))
    };
    l.states.iter().map(name).collect::<Vec<_>>().join(", ")
}

/// "Guatemala wants to buy British Honduras".
fn land_title(i18n: &I18n, world: Option<&World>, other: &str, l: &LandSold) -> String {
    i18n.tr_args(
        if l.buys {
            "table-land-buys"
        } else {
            "table-land-sells"
        },
        &[
            ("country", arg(country_name(i18n, other))),
            ("land", arg(land_names(i18n, world, l))),
        ],
    )
}

/// What an offer of land says before the clauses: why it came, the offer beside the price of the
/// land, the treasury after it, and the land on the map.
fn land_card(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    other: &str,
    l: &LandSold,
    out: &mut Response,
) {
    use bf_sim::land_offers::Why;
    bf_ui_kit::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = space::XS;
        if let Some(why) = l.why {
            let key = match why {
                Why::History => "table-land-why-history",
                Why::Claim => "table-land-why-claim",
                Why::Arrears => "table-land-why-arrears",
            };
            bf_ui_kit::body(
                ui,
                &i18n.tr_args(key, &[("country", arg(country_name(i18n, other)))]),
            );
        }
        bf_ui_kit::stat_row(ui, &i18n.tr("table-land-price"), &money(i18n, l.price));
        if l.cash > 0.0 {
            bf_ui_kit::stat_row(ui, &i18n.tr("table-land-offer"), &money(i18n, l.cash));
            bf_ui_kit::stat_row(
                ui,
                &i18n.tr("table-land-treasury"),
                &money(i18n, l.treasury),
            );
            let after = if l.buys {
                l.treasury + l.cash
            } else {
                l.treasury - l.cash
            };
            bf_ui_kit::stat_row(
                ui,
                &i18n.tr("table-land-treasury-after"),
                &money(i18n, after),
            );
        }
        bf_ui_kit::small(
            ui,
            &i18n.tr_args(
                "table-land-price-rule",
                &[("years", Arg::Num(f64::from(l.years)))],
            ),
        );
        let at = world.and_then(|w| {
            let first = l.states.first()?;
            w.states.iter().position(|s| s.def.key == *first)
        });
        if let Some(at) = at {
            let b = bf_ui_kit::link(ui, &i18n.tr("table-land-map"));
            if b.clicked() || keys::single(ui, "treaty.land.map", 'M', b.rect) {
                out.goto_state = Some(at);
            }
        }
    });
}

/// A clause of a proposal received, without editing.
fn read_only(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    ci: usize,
    c: &Clause,
    w: &Weighed,
    worth: bool,
) {
    let key = c.kind.key();
    bf_ui_kit::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = space::XS;
        ui.strong(i18n.tr(&format!("clause-{key}")))
            .on_hover_text(bf_ui_kit::tooltip_text(
                &i18n.tr(&format!("clause-{key}-effect")),
            ));
        if mutual(c) {
            bf_ui_kit::small(ui, &i18n.tr("table-mutual"));
        }
        for (name, value) in bf_sim::treaty::params(&c.kind) {
            let shown = match name {
                "amount" | "principal" => money(i18n, f(value)),
                "yearly" => {
                    i18n.tr_args("table-per-year", &[("money", arg(money(i18n, f(value))))])
                }
                "years" | "grace" => years(i18n, f(value) as u16),
                _ => pct(i18n, f(value) * 100.0, 1),
            };
            bf_ui_kit::stat_row(ui, &param_name(i18n, key, name), &shown);
        }
        revision_lines(ui, i18n, &c.kind);
        let names: Vec<String> = match &c.kind {
            ClauseKind::CedeStates { states }
            | ClauseKind::Demilitarized { states }
            | ClauseKind::Occupation { states } => states.clone(),
            ClauseKind::Base { at } => at.clone(),
            _ => Vec::new(),
        };
        if !names.is_empty() {
            let shown: Vec<String> = names
                .iter()
                .map(|k| {
                    world
                        .and_then(|w| w.states.iter().find(|s| s.def.key == *k))
                        .map_or_else(|| k.clone(), |s| crate::text::state_name(i18n, &s.def))
                })
                .collect();
            ui.add(egui::Label::new(shown.join(", ")).wrap());
        }
        if let Some(n) = w.notes.get(ci) {
            standing(ui, i18n, n, true);
            at_sight(ui, i18n, n);
        }
        let mine = w.me.clauses.get(ci).copied().unwrap_or(0.0);
        // A payment is worth its amount, already told above.
        if worth && mine != 0.0 && !matches!(c.kind, ClauseKind::Payment { .. }) {
            bf_ui_kit::small(
                ui,
                &i18n.tr_args("table-clause-mine", &[("value", arg(signed(i18n, mine)))]),
            );
        }
    });
}

/// The line of a proposal of the player's in the journal's list: who, and where it stands.
pub fn closed_label(i18n: &I18n, me: &str, c: &crate::treaty_view::ClosedLine) -> String {
    let other = if c.from == me { &c.to } else { &c.from };
    let country = arg(country_name(i18n, other));
    let date = arg(date_long(i18n, c.date));
    match &c.outcome {
        Outcome::Signed(_) => i18n.tr_args(
            "table-closed-signed",
            &[("country", country), ("date", date)],
        ),
        Outcome::Refused(term) => {
            let who = if c.from == me {
                "table-closed-refused-them"
            } else {
                "table-closed-refused-me"
            };
            i18n.tr_args(
                who,
                &[
                    ("country", country),
                    ("date", date),
                    (
                        "term",
                        arg(term.map_or_else(
                            || i18n.tr("table-term-unknown"),
                            |t| i18n.tr(&format!("term-{}", t.key())),
                        )),
                    ),
                ],
            )
        }
        Outcome::Countered(_) => i18n.tr_args(
            "table-closed-countered",
            &[("country", country), ("date", date)],
        ),
        Outcome::Lapsed => i18n.tr_args(
            "table-closed-lapsed",
            &[("country", country), ("date", date)],
        ),
        Outcome::Failed(_) => i18n.tr_args(
            "table-closed-failed",
            &[("country", country), ("date", date)],
        ),
    }
}

/// The line of a proposal waiting for the other side.
pub fn outgoing_label(i18n: &I18n, l: &OpenLine) -> String {
    i18n.tr_args(
        "table-outgoing",
        &[
            ("country", arg(country_name(i18n, &l.to))),
            ("date", arg(date_long(i18n, l.sent))),
        ],
    )
}

/// The label of the button of a proposal received.
pub fn received_label(
    i18n: &I18n,
    l: &OpenLine,
    today: laplace_schelling::calendar::Date,
) -> String {
    let weeks = ((l.deadline.to_days() - today.to_days()).max(0) + 6) / 7;
    i18n.tr_args(
        match &l.land {
            Some(s) if s.buys => "table-land-received-buy",
            Some(_) => "table-land-received-sell",
            None => "table-received",
        },
        &[
            ("country", arg(country_name(i18n, &l.from))),
            ("weeks", arg(weeks.to_string())),
            ("count", Arg::Num(weeks as f64)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalogue() -> ClauseCatalogue {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        bf_sim::data::GameData::load(&root)
            .expect("game data")
            .clauses
            .expect("the clause catalogue")
    }

    #[test]
    fn every_draftable_clause_has_a_first_form_and_its_parameters_inside_the_limits() {
        let cat = catalogue();
        let gdp = 1.0e11;
        for key in DRAFTABLE {
            let kind = default_kind(&cat, key, gdp).unwrap_or_else(|| panic!("{key}"));
            assert_eq!(kind.key(), *key);
            let p = Proposal {
                side_a: vec!["GBR".into()],
                side_b: vec!["FRA".into()],
                clauses: vec![Clause {
                    kind,
                    giver: Side::Senior,
                    receiver: Side::Junior,
                    until: None,
                    note: None,
                }],
                term_years: None,
                notice_years: 0,
            };
            let gdps = [("GBR".to_owned(), Fixed::from_f64_lossy(gdp))]
                .into_iter()
                .collect();
            assert!(
                bf_sim::treaty::limit_violations(&cat, &p, &gdps).is_empty(),
                "{key}"
            );
        }
    }

    /// Every parameter the table steps is one `set_param` writes, by the same name: a name it
    /// does not know left the grace of a renegotiation stuck at zero.
    #[test]
    fn every_parameter_of_a_revision_can_be_set() {
        let terms = bf_sim::treaty::DebtTerms {
            principal: Fixed::from_int(100),
            rate: Fixed::ZERO,
            annuity: Fixed::from_int(10),
            years: 10,
            currency: Default::default(),
            deferrable: Fixed::ZERO,
            transfer_cap: None,
            pledge: None,
            contingent: Fixed::ZERO,
            grace_years: 0,
        };
        let kind = ClauseKind::ReviseDebt {
            treaty: "dawes-plan".into(),
            terms,
        };
        let params = bf_sim::treaty::params(&kind);
        assert!(params.iter().any(|(n, _)| *n == "grace"));
        for (name, value) in params {
            let mut k = kind.clone();
            set_param(&mut k, name, value + Fixed::ONE);
            let after = bf_sim::treaty::params(&k);
            assert!(
                after.contains(&(name, value + Fixed::ONE)),
                "{name}: {after:?}"
            );
        }
    }

    #[test]
    fn a_debt_keeps_its_annuity_with_its_terms() {
        let cat = catalogue();
        let mut kind = default_kind(&cat, "debt", 1.0e11).unwrap();
        let annuity = |k: &ClauseKind| match k {
            ClauseKind::Debt { terms: Some(t) } => f(t.annuity),
            _ => 0.0,
        };
        let before = annuity(&kind);
        assert!(before > 0.0);
        set_param(&mut kind, "years", Fixed::from_int(40));
        assert!(annuity(&kind) < before, "a longer debt pays less a year");
    }

    /// PG1: what is past the limit becomes a debt between the same two countries, and the two
    /// clauses add up to what was offered; a payment with nothing at sight goes.
    #[test]
    fn the_rest_of_a_payment_becomes_a_debt() {
        let cat = catalogue();
        let draft = Proposal {
            side_a: vec!["GBR".into()],
            side_b: vec!["FRA".into()],
            clauses: vec![Clause {
                kind: ClauseKind::Payment {
                    amount: Fixed::from_int(100),
                },
                giver: Side::Junior,
                receiver: Side::Senior,
                until: None,
                note: None,
            }],
            term_years: None,
            notice_years: 0,
        };
        let terms = |c: &Clause| match &c.kind {
            ClauseKind::Debt { terms: Some(t) } => t.clone(),
            k => panic!("not a debt: {k:?}"),
        };
        let mut p = draft.clone();
        rest_as_debt(&mut p, &cat, 0, Fixed::from_int(30));
        let ClauseKind::Payment { amount } = p.clauses[0].kind else {
            panic!("the payment went");
        };
        assert_eq!(amount, Fixed::from_int(70));
        let t = terms(&p.clauses[1]);
        assert_eq!((t.principal, t.years), (Fixed::from_int(30), 20));
        assert!(t.annuity > Fixed::ZERO);
        assert_eq!(p.clauses[1].giver, Side::Junior);
        assert_eq!(p.clauses[1].receiver, Side::Senior);

        let mut p = draft;
        rest_as_debt(&mut p, &cat, 0, Fixed::from_int(100));
        assert_eq!(p.clauses.len(), 1);
        assert_eq!(terms(&p.clauses[0]).principal, Fixed::from_int(100));
    }

    /// PG1 with two payers: the first can pay its half and the second cannot. The button moves what
    /// the second lacks, for both halves, and then nobody is past its limit.
    #[test]
    fn the_shortest_of_two_payers_sets_the_debt() {
        let data = bf_sim::data::GameData::load(
            &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        )
        .unwrap();
        let mut world = data.new_world();
        let mut cat = data.clauses.clone().unwrap();
        cat.within_cash = true;
        let limit =
            |w: &bf_sim::game::GameWorld, t: &str| bf_sim::treaty_table::at_sight(w, t).total();
        let italy = limit(&world, "ITA");
        assert!(italy > Fixed::ZERO);
        let half = italy * 2;
        let i = (world.countries.iter())
            .position(|(_, c)| c.tag == "GBR")
            .unwrap();
        world.econ.markets[i].treasury = half * 2;
        let mut p = Proposal {
            side_a: vec!["GBR".into(), "ITA".into()],
            side_b: vec!["FRA".into()],
            clauses: vec![Clause {
                kind: ClauseKind::Payment { amount: half * 2 },
                giver: Side::Senior,
                receiver: Side::Junior,
                until: None,
                note: None,
            }],
            term_years: None,
            notice_years: 0,
        };
        let w =
            crate::treaty_view::weigh(&world, &cat, "GBR", "FRA", &p, false, Default::default());
        let n = &w.notes[0];
        assert_eq!(n.at_sight[0].over, Fixed::ZERO, "Britain can pay its half");
        assert!(n.at_sight[1].over > Fixed::ZERO && w.unpaid());
        rest_as_debt(&mut p, &cat, 0, n.to_debt);
        assert_eq!(p.clauses.len(), 2);
        let w =
            crate::treaty_view::weigh(&world, &cat, "GBR", "FRA", &p, false, Default::default());
        assert!(!w.unpaid(), "{:?}", w.notes);
        assert_eq!(w.notes[0].to_debt, Fixed::ZERO);
    }

    /// Every clause the editor drafts has its place on the shelf, and no drawer is empty.
    #[test]
    fn every_drawer_has_clauses() {
        for d in Drawer::ALL {
            assert!(DRAFTABLE.iter().any(|k| Drawer::of(k) == d), "{d:?}");
        }
    }

    /// A clause that changes sides keeps inside the limits of who gives it now, and drops the
    /// states of who gave it before; a mutual one stays where it is.
    #[test]
    fn a_clause_changes_sides_inside_the_new_limits() {
        let cat = catalogue();
        let (big, small) = (1.0e12, 1.0e9);
        let clause = |kind| Clause {
            kind,
            giver: Side::Senior,
            receiver: Side::Junior,
            until: None,
            note: None,
        };
        let mut c = clause(default_kind(&cat, "payment", big).unwrap());
        swap_side(&mut c, &cat, big, small);
        assert_eq!((&c.giver, &c.receiver), (&Side::Junior, &Side::Senior));
        let p = Proposal {
            clauses: vec![c],
            ..empty("GBR", "FRA")
        };
        let gdps = [("GBR", big), ("FRA", small)]
            .map(|(t, g)| (t.to_owned(), Fixed::from_f64_lossy(g)))
            .into_iter()
            .collect();
        assert!(bf_sim::treaty::limit_violations(&cat, &p, &gdps).is_empty());

        let mut land = clause(ClauseKind::CedeStates {
            states: vec!["GBR-WALES".into()],
        });
        swap_side(&mut land, &cat, big, small);
        assert_eq!(land.kind, ClauseKind::CedeStates { states: Vec::new() });

        let mut both = Clause {
            giver: Side::All,
            receiver: Side::All,
            ..clause(ClauseKind::NonAggression)
        };
        swap_side(&mut both, &cat, big, small);
        assert_eq!(both.giver, Side::All);
    }

    #[test]
    fn swapping_twice_gives_the_proposal_back() {
        let p = Proposal {
            side_a: vec!["FRA".into()],
            side_b: vec!["GBR".into()],
            clauses: vec![Clause {
                kind: ClauseKind::NonAggression,
                giver: Side::Senior,
                receiver: Side::Junior,
                until: None,
                note: None,
            }],
            term_years: Some(20),
            notice_years: 2,
        };
        let q = swapped(&p);
        assert_eq!(q.side_a, vec!["GBR".to_owned()]);
        assert_eq!(q.clauses[0].giver, Side::Junior);
        assert_eq!(swapped(&q), p);
    }

    /// Each kind of clause has its sentence, and each reason to be off its own, in both languages.
    #[test]
    fn every_clause_is_told_with_its_two_sides() {
        let mut cat = catalogue();
        let mut wanted: Vec<String> = vec!["idle-recognition".into()];
        for live in [false, true] {
            (cat.war_live, cat.tariffs_live) = (live, live);
            for key in ClauseKind::KEYS {
                wanted.push(format!("say-{key}"));
                wanted.extend(cat.idle(key).map(|why| format!("idle-{why}")));
            }
        }
        for locale in ["pt-BR", "en"] {
            let file = format!(
                "{}/../../assets/i18n/{locale}/treaties.ftl",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(file).unwrap();
            for id in &wanted {
                let line = format!("\n{id} = ");
                assert!(text.contains(&line), "{locale}: {id}");
            }
        }
        // With everything on, what the war and the trade read is offered.
        for key in ["defence", "tariff_cap", "customs_union", "payment"] {
            assert_eq!(cat.idle(key), None, "{key}");
        }
        // Without a war, the arms rules still read theirs.
        cat.war_live = false;
        assert_eq!(cat.idle("military_cooperation"), Some("war"));
        assert_eq!(cat.idle("arms_limit"), Some("war"));
        (cat.caps_live, cat.cooperation_live) = (true, true);
        assert_eq!(cat.idle("military_cooperation"), None);
        assert_eq!(cat.idle("arms_limit"), None);
    }
}
