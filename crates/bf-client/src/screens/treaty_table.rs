//! The negotiation table (`docs/treaties.pt-BR.md`, section 13), a rare decision of the
//! journal's agendas: the player drafts a proposal to another country clause by clause, each
//! side in its column, with the parameters inside the catalogue's limits; sees the account each
//! side makes, term by term, and the answer the other side will likely give; why the proposal
//! cannot go (a clause outside its limits or forbidden by recognition, an identical proposal
//! refused in the last months) and which clauses sleep. A proposal received is answered here
//! too: accept, refuse, or counter from it on the same table.
//!
//! Drafting is drawn by [`super::treaty_sheet`]: here are the draft, what is done to it, and the
//! proposal received.

use bf_i18n::{Arg, I18n};
use bf_sim::borders::Why;
use bf_sim::empty_clause::Empty;
use bf_sim::treaty::{
    Clause, ClauseCatalogue, ClauseKind, Currency, DebtTerms, LimitUnit, Proposal, Side,
    SupplyMode, SupplyPrice,
};
use bf_sim::treaty_table::{Outcome, ProposalAnswer};
use bf_ui_kit::theme::sans;
use bf_ui_kit::tokens::{color, size, space};
use bf_ui_kit::{Button, ButtonSize, Icon};
use egui::{RichText, Ui};
use laplace_schelling::Fixed;

use super::budget::pct;
use super::journal::Response;
use super::map_pick::{CountryFor, Purpose, Request};
use super::treaty_meter;
use crate::flags::Flags;
use crate::keys;
use crate::text::{country_name, date_long, money};
use crate::treaty_view::{
    Account, AtSightNote, ClauseNote, EnemyOffer, LandSold, Likely, OpenLine, Request as Peace,
    TableView, Weighed,
};
use crate::world::World;

pub(super) fn arg(s: String) -> Arg<'static> {
    Arg::String(s)
}

/// Width below which the two sides stack.
const TWO_COLUMNS: f32 = 680.0;

/// The clauses the table's editor can draft: the ones whose parameters it knows how to set.
/// The others (a country released, arms ceilings, a protected community, a debt revised) come
/// with the screens that know their parameters.
pub(super) const DRAFTABLE: &[&str] = &[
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
    "supply",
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

    pub(super) fn key(self) -> &'static str {
        match self {
            Drawer::Money => "money",
            Drawer::Land => "land",
            Drawer::Security => "security",
            Drawer::Trade => "trade",
            Drawer::Politics => "politics",
        }
    }

    pub(super) fn icon(self) -> Icon {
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
            "tariff_cap" | "tariff_preference" | "customs_union" | "supply" | "currency_peg"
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
pub(super) const TERMS: [Option<u16>; 10] = [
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
    /// The active sheet, where a clicked clause goes, is the other side's.
    pub theirs: bool,
    /// The drawer of the shelf that is open.
    pub drawer: Drawer,
    /// The clause that is open to be set; the others stay in one line.
    pub open: Option<usize>,
    /// The other side's account shows what the lines of the sheets do not say.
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
    /// The clause shown a moment after it comes in or is asked for, and since when.
    pub flash: Option<(usize, f64)>,
    /// The draft a clause being dragged would make, while it is over a place that takes it.
    pub preview: Option<Proposal>,
    /// The customs union of the draft took a tariff clause out of it when it came in.
    pub dropped: bool,
}

/// How long the promise the peace opens with lasts, in years.
const PEACE_YEARS: u16 = 5;

/// A clause every party gives to every other.
fn for_both(kind: ClauseKind) -> Clause {
    Clause {
        kind,
        giver: Side::All,
        receiver: Side::All,
        until: None,
        note: None,
    }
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

    /// A new draft with a supply contract already in it, open to be set.
    pub(super) fn supplying(me: &str, c: &super::goods_table::Contract) -> Self {
        let mut st = Self::with(me, &c.other);
        let (giver, receiver) = match c.sells {
            true => (Side::Senior, Side::Junior),
            false => (Side::Junior, Side::Senior),
        };
        if let Some((_, p)) = &mut st.draft {
            p.term_years = Some(SUPPLY_YEARS);
            p.clauses.push(Clause {
                kind: ClauseKind::Supply {
                    good: c.good.clone(),
                    quantity: c.quantity,
                    price: SupplyPrice::World {
                        discount: Fixed::ZERO,
                    },
                    mode: SupplyMode::Firm,
                },
                giver,
                receiver,
                until: None,
                note: None,
            });
        }
        st.drawer = Drawer::Trade;
        st.open = Some(0);
        st
    }

    /// A new draft of the peace with `enemy`, the leader of the other side. It opens ready to be
    /// sent, with the promise not to attack each other again: an empty table cannot be sent, and
    /// any agreement between the two leaders ends the war.
    pub fn peace(me: &str, enemy: &str) -> Self {
        let mut peace = empty(me, enemy);
        peace.term_years = Some(PEACE_YEARS);
        peace.clauses.push(for_both(ClauseKind::NonAggression));
        Self {
            title: Some("table-peace-title"),
            draft: Some((enemy.to_owned(), peace)),
            ..Self::with(me, enemy)
        }
    }

    /// Closes what is open over the sheets, one thing at a time; false when nothing is.
    pub fn fold(&mut self) -> bool {
        self.states_of.take().is_some()
            || self.open.take().is_some()
            || std::mem::take(&mut self.account_open)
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

pub use bf_sim::treaty_table::swapped;

/// A draft from `me` to `other` with no clause yet.
pub fn empty(me: &str, other: &str) -> Proposal {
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
pub(super) fn a_gives(p: &Proposal, c: &Clause) -> bool {
    match &c.giver {
        Side::Senior => true,
        Side::Parties(v) => v.iter().any(|t| p.side_a.contains(t)),
        _ => false,
    }
}

/// Whether both sides give clause `c`: every party to every other (non-aggression, an alliance).
pub(super) fn mutual(c: &Clause) -> bool {
    matches!(c.giver, Side::All)
}

pub(super) fn f(x: Fixed) -> f64 {
    x.to_f64_lossy()
}

pub(super) fn years(i18n: &I18n, n: u16) -> String {
    i18n.tr_args("table-years", &[("n", Arg::Num(f64::from(n)))])
}

/// The term of a draft that opens with a supply contract, as the AI's (`supply_offer`).
const SUPPLY_YEARS: u16 = 5;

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
        // The good is the seller's best one once the account names them (`Edit::apply`).
        "supply" => Supply {
            good: String::new(),
            quantity: Fixed::ZERO,
            price: SupplyPrice::World {
                discount: Fixed::ZERO,
            },
            mode: SupplyMode::Firm,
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
pub(super) fn states_of(kind: &ClauseKind) -> Option<&[String]> {
    match kind {
        ClauseKind::CedeStates { states }
        | ClauseKind::Demilitarized { states }
        | ClauseKind::Occupation { states } => Some(states),
        ClauseKind::Base { at } => Some(at),
        _ => None,
    }
}

/// The states a clause names, to change them.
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
    let key = match (&line.land, line.peace(&line.to)) {
        (Some(l), _) => return land_title(i18n, world, &line.from, l),
        (None, Some(EnemyOffer::Annexed)) => "table-surrender-title",
        (None, Some(_)) => "table-peace-received-title",
        (None, None) => "table-received-title",
    };
    i18n.tr_args(key, &[("country", arg(country_name(i18n, &line.from)))])
}

/// Whether the other party of `st` can still be changed from the table.
fn may_change(st: &TableUi) -> bool {
    st.counter.is_none() && st.title.is_none()
}

/// The other party, in the row of the window's title: its flag and name, the way to choose
/// another by name, and, on the right, on the map.
pub fn show_party(
    ui: &mut Ui,
    i18n: &I18n,
    world: Option<&World>,
    flags: Option<&Flags>,
    st: &mut TableUi,
) {
    let Some(party) = st.draft.as_ref().map(|(t, _)| t.clone()) else {
        return;
    };
    let may = may_change(st);
    if st.find.open && may {
        return;
    }
    super::country_find::chosen(
        ui,
        i18n,
        flags.zip(world),
        &party,
        may.then_some((&mut st.find, "treaty.table", 'C')),
    );
}

/// The button of [`show_party`] that chooses the other party on the map.
pub fn show_party_map(ui: &mut Ui, i18n: &I18n, st: &mut TableUi) {
    if !may_change(st) || st.draft.is_none() || st.find.open {
        return;
    }
    let b = Button::secondary(&i18n.tr("sheet-map"))
        .size(ButtonSize::Small)
        .icon(Icon::Map)
        .show(ui)
        .on_hover_text(bf_ui_kit::tooltip_text(&i18n.tr("pick-on-map-tip")));
    if b.clicked() || keys::item(ui, 'Q', "pick.treaty.table".into(), "0", b.rect) {
        st.pick = Some(Request::new(Purpose::Country(CountryFor::Treaty)));
    }
}

/// The table, drafting a proposal to `other` (or a counter to the proposal received
/// `st.counter`). Returns the draft to weigh: with a clause being dragged, the one its drop would
/// make.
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
) -> Option<crate::treaty_view::Draft> {
    let countering = st.counter.is_some();
    let Some(cat) = cat else {
        bf_ui_kit::muted(ui, &i18n.tr("table-off"));
        return None;
    };
    // Found by name, the other party is a new draft, fixed against the map.
    let party = st
        .draft
        .as_ref()
        .map(|(t, _)| t.clone())
        .filter(|t| countering || st.fixed || other == Some(t.as_str()))
        .or_else(|| other.filter(|o| *o != me).map(str::to_owned));
    let choosing = may_change(st) && (party.is_none() || st.find.open);
    if let Some(world) = world.filter(|_| choosing) {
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
    if st.find.open && may_change(st) {
        return Some((other, p, st.counter));
    }
    let gdp = |t: &str| table.gdp.get(t).copied().unwrap_or(0.0);
    let last = weighed.filter(|w| w.other == other);
    // What is sent is one round after what it answers.
    let answered = st
        .counter
        .and_then(|id| table.incoming.iter().find(|l| l.id == id));
    let cast = super::treaty_sheet::Cast {
        i18n,
        world,
        flags,
        cat,
        me,
        other: &other,
        my_gdp: gdp(me),
        other_gdp: gdp(&other),
        weighed: last,
        countering,
        dropped: st.dropped,
        round: answered.map_or(1, |l| l.round + 1),
        deadline_weeks: table.deadline_weeks,
    };
    let mut edit = Edit::default();
    let ask = super::treaty_sheet::show(ui, &cast, &mut p, st, &mut edit);
    if edit.remove.is_some() || edit.swap.is_some() {
        st.states_of = None;
    }
    let (removed, split) = (edit.remove, edit.to_debt.is_some());
    let added = edit.add.is_some();
    out.open_agreement = edit.agreement;
    let count = p.clauses.len();
    let dropped = edit.apply(&mut p, cat, gdp(me), gdp(&other), last);
    let union = |c: &Clause| c.kind == ClauseKind::CustomsUnion;
    st.dropped = dropped > 0 || (st.dropped && p.clauses.iter().any(union));
    // The clause that came in is the last, after what a union took out.
    if added && p.clauses.len() + dropped > count {
        let before = p.clauses.len() - 1;
        st.flash = Some((before, ui.input(|i| i.time)));
        // A clause comes in as one line; one of states asks which, and a contract, of what.
        let kind = &p.clauses[before].kind;
        let asks = states_of(kind).is_some() || matches!(kind, ClauseKind::Supply { .. });
        st.open = asks.then_some(before);
    } else if split {
        st.open = None;
    } else if let (Some(o), Some(r)) = (st.open, removed)
        && o >= r
    {
        st.open = (o > r).then(|| o - 1);
    }
    use super::treaty_sheet::Ask;
    match ask {
        Some(Ask::Send) => {
            out.treaty = Some(match st.counter {
                Some(id) => Sent::Answer(id, ProposalAnswer::Counter(swapped(&p))),
                None => Sent::Propose(other.clone(), p.clone()),
            });
            *st = TableUi::default();
        }
        // Back to the proposal received, which asks for the second click that signs.
        Some(Ask::AcceptAsIs) => {
            *st = TableUi {
                confirm: st.counter.map(|id| (id, true)),
                ..TableUi::default()
            };
        }
        Some(Ask::DropCounter) => *st = TableUi::default(),
        Some(Ask::TakeCounter) => {
            if let Some(Likely::Counter(q)) = last.and_then(|w| w.likely.as_ref()) {
                p = q.clone();
                (st.states_of, st.open) = (None, None);
            }
        }
        None => {}
    }
    let (_, draft) = st.draft.as_mut()?;
    draft.clone_from(&p);
    Some((other, st.preview.clone().unwrap_or(p), st.counter))
}

/// What the sheets asked to change, applied after both are drawn.
#[derive(Default)]
pub(super) struct Edit {
    pub(super) add: Option<(bool, String)>,
    pub(super) remove: Option<usize>,
    /// The clause goes to the other side, which then gives it.
    pub(super) swap: Option<usize>,
    pub(super) param: Option<(usize, &'static str, Fixed)>,
    /// The clause gives way to another of its kind: a supply contract with other terms.
    pub(super) kind: Option<(usize, ClauseKind)>,
    pub(super) toggle_state: Option<(usize, String)>,
    pub(super) border: Option<(usize, bool)>,
    /// PG1: what the clause asks beyond what its giver can pay at sight goes to a debt.
    pub(super) to_debt: Option<(usize, Fixed)>,
    /// The clause gives way to the two recognising each other.
    pub(super) recognise: Option<usize>,
    /// The player pays this much more at sight, real dollars.
    pub(super) offer: Option<f64>,
    /// The agreement lasts this long (`None`: with no end).
    pub(super) term: Option<Option<u16>>,
    /// The agreement in force to open in its own window.
    pub(super) agreement: Option<u32>,
}

/// The payment of the player's on the table, and its amount.
fn own_payment(p: &Proposal) -> Option<(usize, f64)> {
    p.clauses
        .iter()
        .enumerate()
        .find_map(|(ci, c)| match &c.kind {
            ClauseKind::Payment { amount } if c.giver == Side::Senior => Some((ci, f(*amount))),
            _ => None,
        })
}

/// What a payment of the player's may add to `p` inside the catalogue's limit.
pub(super) fn room_to_pay(p: &Proposal, cat: &ClauseCatalogue, my_gdp: f64) -> f64 {
    let limit = cat
        .get("payment")
        .and_then(|d| d.limits.iter().find(|l| l.param == "amount"))
        .map_or(f64::INFINITY, |l| f(l.max) * my_gdp);
    (limit - own_payment(p).map_or(0.0, |(_, paid)| paid)).max(0.0)
}

/// Adds `more` to what the player pays at sight, in the payment already there or in a new one.
fn pay_more(p: &mut Proposal, more: f64) {
    if let Some((ci, paid)) = own_payment(p) {
        let amount = Fixed::from_f64_lossy(paid + more);
        set_param(&mut p.clauses[ci].kind, "amount", amount);
        return;
    }
    p.clauses.push(Clause {
        kind: ClauseKind::Payment {
            amount: Fixed::from_f64_lossy(more),
        },
        giver: Side::Senior,
        receiver: Side::Junior,
        until: None,
        note: None,
    });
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
pub(super) fn may_swap(c: &Clause) -> bool {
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
    /// Changes the draft, and says how many tariff clauses a customs union that came in took out.
    pub(super) fn apply(
        self,
        p: &mut Proposal,
        cat: &ClauseCatalogue,
        my_gdp: f64,
        other_gdp: f64,
        weighed: Option<&Weighed>,
    ) -> usize {
        let best = |mine: bool| {
            let goods = weighed.map(|w| &w.goods[usize::from(!mine)]);
            goods
                .and_then(|g| g.first())
                .map(super::supply_terms::first)
        };
        let mut dropped = 0;
        if let Some((mine, key)) = self.add {
            let gdp = if mine { my_gdp } else { other_gdp };
            if let Some(mut kind) = default_kind(cat, &key, gdp) {
                if matches!(kind, ClauseKind::Supply { .. }) {
                    kind = best(mine).unwrap_or(kind);
                    if p.clauses.is_empty() && p.term_years.is_none() {
                        p.term_years = Some(SUPPLY_YEARS);
                    }
                }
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
                // The union takes the tariff to zero: what lowered it leaves the draft.
                if key == "customs_union" {
                    dropped = bf_sim::empty_clause::drop_covered(p);
                }
            }
        }
        if let Some((ci, name, v)) = self.param
            && let Some(c) = p.clauses.get_mut(ci)
        {
            set_param(&mut c.kind, name, v);
        }
        if let Some((ci, kind)) = self.kind
            && let Some(c) = p.clauses.get_mut(ci)
            && c.kind.key() == kind.key()
        {
            c.kind = kind;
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
        if let Some(c) = self.recognise.and_then(|ci| p.clauses.get_mut(ci)) {
            *c = for_both(ClauseKind::Recognition { border: false });
        }
        if let Some(term) = self.term {
            p.term_years = term;
        }
        if let Some(more) = self.offer {
            pay_more(p, more);
        }
        if let Some(c) = self.swap.and_then(|ci| p.clauses.get_mut(ci)) {
            let had = c.giver.clone();
            swap_side(c, cat, my_gdp, other_gdp);
            // The good was the first seller's.
            if c.giver != had
                && matches!(c.kind, ClauseKind::Supply { .. })
                && let Some(kind) =
                    best(c.giver == Side::Senior).or_else(|| default_kind(cat, "supply", 0.0))
            {
                c.kind = kind;
            }
        }
        if let Some(ci) = self.remove
            && ci < p.clauses.len()
        {
            p.clauses.remove(ci);
        }
        dropped
    }
}

/// What a parameter of a clause is called: the `rate` of a tariff ceiling is a tariff, not interest.
pub(super) fn param_name(i18n: &I18n, clause: &str, param: &str) -> String {
    match (clause, param) {
        ("tariff_cap", "rate") => i18n.tr("table-param-tariff"),
        _ => i18n.tr(&format!("table-param-{param}")),
    }
}

/// "Alsácia", "Alsácia e mais 2", or that they are still to pick.
pub(super) fn named_states(i18n: &I18n, world: Option<&World>, keys: &[String]) -> String {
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

/// Why the clause would change nothing between the two.
pub(super) fn nothing(i18n: &I18n, e: Empty) -> String {
    let with = |key: &str, name: &str, value: String| i18n.tr_args(key, &[(name, arg(value))]);
    match e {
        Empty::Union { agreement: Some(_) } => i18n.tr("empty-union"),
        Empty::Union { agreement: None } => i18n.tr("empty-union-here"),
        Empty::Tariff { today } if today <= Fixed::ZERO => i18n.tr("empty-tariff-none"),
        Empty::Tariff { today } => with(
            "empty-tariff",
            "rate",
            crate::text::pct_read(i18n, f(today) * 100.0),
        ),
        Empty::InForce { ends: Some(y), .. } => with("empty-until", "year", y.to_string()),
        Empty::InForce { ends: None, .. } => i18n.tr("empty-in-force"),
        Empty::Twice => i18n.tr("empty-twice"),
    }
}

/// A clause that changes nothing says so; one the account does not price, when it is `open`.
pub(super) fn standing(ui: &mut Ui, i18n: &I18n, n: &ClauseNote, open: bool) {
    if let Some(why) = n.idle {
        bf_ui_kit::warn(ui, &i18n.tr(&format!("idle-{why}")));
    } else if let Some(e) = n.empty {
        bf_ui_kit::warn(ui, &nothing(i18n, e));
    } else if !n.stills.is_empty() {
        bf_ui_kit::small(ui, &i18n.tr("empty-stills"));
    } else if let Some(front) = n.dormant.filter(|_| open) {
        bf_ui_kit::small(ui, &i18n.tr(&format!("front-{}", front.key())));
    }
}

/// The terms a debt revision sets: of which treaty, and what the debt becomes.
pub(super) fn revision_lines(ui: &mut Ui, i18n: &I18n, kind: &ClauseKind) {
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

/// A clause's parameter typed in the unit it shows: a share of GDP or a fraction in percent,
/// years as a whole number; the limits in the same unit.
pub(super) fn param_typed(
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

fn signed(i18n: &I18n, x: f64) -> String {
    if x > 0.0 {
        format!("+{}", money(i18n, x))
    } else if x < 0.0 {
        format!("−{}", money(i18n, -x))
    } else {
        money(i18n, 0.0)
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
                    let country = ("country", arg(country_name(i18n, &m.tag)));
                    match why {
                        Some(t) => {
                            let term = arg(i18n.tr(&format!("term-{}", t.key())));
                            i18n.tr_args("table-coalition-refuses", &[country, ("term", term)])
                        }
                        None => i18n.tr_args("table-coalition-refuses-even", &[country]),
                    }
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

/// PG1: how far a payer can pay at sight, and where it comes from.
pub(super) fn at_sight_tip(i18n: &I18n, a: &AtSightNote) -> String {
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
        bf_ui_kit::warn(ui, &text).on_hover_text(bf_ui_kit::tooltip_text(&at_sight_tip(i18n, a)));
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
    super::supply_terms::reasons(ui, i18n, me, &line.weighed);
    let peace = line.peace(me);
    if let Some(offer) = peace {
        let key = match offer {
            EnemyOffer::Annexed => "table-surrender-what",
            EnemyOffer::Yields => "table-yields-what",
            EnemyOffer::Peace => "table-peace-what",
        };
        let country = [("country", arg(country_name(i18n, other)))];
        bf_ui_kit::body(ui, &i18n.tr_args(key, &country));
    }
    // What refusing the enemy's peace costs, told before the click and again at the confirmation.
    let refusing = peace.map(|offer| {
        let key = match offer {
            EnemyOffer::Annexed => "table-surrender-refuse",
            _ => "table-peace-refuse",
        };
        let months = bf_sim::treaty_table::COOLDOWN_MONTHS;
        i18n.tr_args(
            key,
            &[
                ("country", arg(country_name(i18n, other))),
                ("months", Arg::Num(f64::from(months))),
            ],
        )
    });
    pact_card(ui, i18n, line);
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
    for gone in &w.gone {
        bf_ui_kit::warn(ui, &takes_whole(i18n, gone));
    }
    if let Some(why) = &w.cannot {
        bf_ui_kit::warn(ui, &failed_why(i18n, world, why));
    }
    let until = match line.request {
        Some(Peace::Stays) => i18n.tr("table-peace-stays"),
        Some(Peace::Doubts(day)) => {
            i18n.tr_args("table-peace-doubts", &[("date", arg(date_long(i18n, day)))])
        }
        None => i18n.tr_args(
            "table-answer-by",
            &[("date", arg(date_long(i18n, line.deadline)))],
        ),
    };
    bf_ui_kit::small(ui, &until);
    // PG1: the cash went since it was sent; it cannot be signed as it is.
    let unpaid = w.unpaid();
    let barred = unpaid || w.cannot.is_some();
    if let Some((id, accept)) = st
        .confirm
        .filter(|(id, accept)| *id == line.id && !(*accept && barred))
    {
        let text = match refusing {
            _ if accept => i18n.tr("table-accept-confirm"),
            Some(cost) => cost,
            None => i18n.tr("table-refuse-confirm"),
        };
        bf_ui_kit::body(ui, &text);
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
            .enabled(!barred)
            .show(ui);
        if !barred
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
    if let Some(cost) = &refusing {
        bf_ui_kit::small(ui, cost);
    }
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

/// Why a treaty was not carried out, with the names of the screen. A reason the player cannot mend
/// says only that a clause cannot be carried out.
pub fn failed_why(i18n: &I18n, world: Option<&World>, why: &Why) -> String {
    let of = |key: &str, tag: &str| {
        let country = arg(country_name(i18n, tag));
        i18n.tr_args(key, &[("country", country)])
    };
    match why {
        Why::CannotPay { country } => of("table-why-cash", country),
        Why::NotHeld { state, country } => i18n.tr_args(
            "table-why-not-held",
            &[
                ("country", arg(country_name(i18n, country))),
                ("state", arg(treaty_meter::state(i18n, world, state))),
            ],
        ),
        Why::Unknown { country } | Why::Gone { country } => of("table-why-gone", country),
        Why::Exists { country } => of("table-why-exists", country),
        Why::CedesAll { country } | Why::FreesAll { country } => of("table-why-whole", country),
        Why::NoState => i18n.tr("table-why-no-state"),
        Why::OutsideLimits { .. } => i18n.tr("table-why-limits"),
        Why::UnionHolds { .. } => i18n.tr("table-why-union"),
        Why::TariffAsLow { .. } => i18n.tr("table-why-tariff"),
        Why::AlreadyAgreed { .. } => i18n.tr("table-why-agreed"),
        Why::StateTwice { .. }
        | Why::UnknownState { .. }
        | Why::HeirsMiss { .. }
        | Why::Other(_) => i18n.tr("table-why-other"),
    }
}

/// "It takes the whole country: Uruguay ceases to exist and becomes part of Brazil".
pub(super) fn takes_whole(i18n: &I18n, (gone, into): &(String, String)) -> String {
    let name = |t: &str| arg(country_name(i18n, t));
    i18n.tr_args(
        "table-takes-whole",
        &[("country", name(gone)), ("into", name(into))],
    )
}

/// The line of a proposal of the player's in the journal's list: who, and where it stands.
pub fn closed_label(
    i18n: &I18n,
    world: Option<&World>,
    me: &str,
    c: &crate::treaty_view::ClosedLine,
) -> String {
    let said = closed_said(i18n, world, me, c);
    let Some(back) = c.back(me) else {
        return said;
    };
    let back = [("back", arg(date_long(i18n, back)))];
    format!("{said} {}", i18n.tr_args("table-closed-again", &back))
}

/// How a proposal ended, without when it may come back.
pub(super) fn closed_said(
    i18n: &I18n,
    world: Option<&World>,
    me: &str,
    c: &crate::treaty_view::ClosedLine,
) -> String {
    let other = if c.from == me { &c.to } else { &c.from };
    let country = arg(country_name(i18n, other));
    let date = arg(date_long(i18n, c.date));
    match &c.outcome {
        Outcome::Signed(_) => i18n.tr_args(
            "table-closed-signed",
            &[("country", country), ("date", date)],
        ),
        Outcome::Refused(term) => {
            let args = [("country", country), ("date", date)];
            match term {
                _ if c.from != me => i18n.tr_args("table-closed-refused-me", &args),
                Some(t) => {
                    let term = arg(i18n.tr(&format!("term-{}", t.key())));
                    let [country, date] = args;
                    i18n.tr_args(
                        "table-closed-refused-them",
                        &[country, date, ("term", term)],
                    )
                }
                // No term against it: it gained nothing.
                None => i18n.tr_args("table-closed-refused-nothing", &args),
            }
        }
        Outcome::Countered(_) => i18n.tr_args(
            "table-closed-countered",
            &[("country", country), ("date", date)],
        ),
        Outcome::Lapsed => i18n.tr_args(
            "table-closed-lapsed",
            &[("country", country), ("date", date)],
        ),
        Outcome::Failed(why) => i18n.tr_args(
            "table-closed-failed",
            &[
                ("country", country),
                ("date", date),
                ("why", arg(failed_why(i18n, world, why))),
            ],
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

/// A guarantee is one way, so its text says who asks and who gives: the keys of the sentence and
/// of the button. `None` for anything else, or with other clauses beside it.
pub fn guarantee_key(l: &OpenLine) -> Option<(&'static str, &'static str)> {
    let o = l.pact.as_ref()?;
    let one = l.weighed.proposal.clauses.len() == 1;
    match (o.kind, o.i_promise, o.other_promises) {
        (bf_sim::alliance::DealKind::Guarantee, true, false) if one => {
            Some(("table-asks-guarantee", "table-received-asks-guarantee"))
        }
        (bf_sim::alliance::DealKind::Guarantee, false, true) if one => {
            Some(("table-gives-guarantee", "table-received-gives-guarantee"))
        }
        _ => None,
    }
}

/// What a guarantee proposed to the player says: who guarantees whom.
pub fn guarantee_title(i18n: &I18n, l: &OpenLine) -> Option<String> {
    let (key, _) = guarantee_key(l)?;
    Some(guarantee_text(i18n, key, &l.from, &l.to))
}

/// The sentence `key` of [`guarantee_key`], `from` the one who proposes.
pub fn guarantee_text(i18n: &I18n, key: &str, from: &str, to: &str) -> String {
    i18n.tr_args(
        key,
        &[
            ("country", arg(country_name(i18n, from))),
            ("me", arg(country_name(i18n, to))),
            ("article", arg(crate::text::country_article(i18n, from))),
        ],
    )
}

/// Why the pact was proposed, against whom, and what the player could send.
fn pact_card(ui: &mut Ui, i18n: &I18n, l: &OpenLine) {
    use bf_sim::alliance::DealKind;
    use bf_sim::pact_reach::Way;
    let Some(o) = &l.pact else {
        return;
    };
    let name = |t: &str| arg(country_name(i18n, t));
    bf_ui_kit::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = space::XS;
        if let Some(t) = guarantee_title(i18n, l) {
            bf_ui_kit::body(ui, &t);
        }
        let why = match (o.kind, &o.its_enemy, &o.my_enemy) {
            (DealKind::NonAggression, Some(e), _) if *e != l.to => i18n.tr_args(
                "table-pact-why-free",
                &[("country", name(&l.from)), ("enemy", name(e))],
            ),
            (DealKind::Alliance | DealKind::Guarantee, Some(e), Some(mine)) if e == mine => i18n
                .tr_args(
                    "table-pact-why-enemy",
                    &[
                        ("country", name(&l.from)),
                        ("me", name(&l.to)),
                        ("enemy", name(e)),
                    ],
                ),
            _ => i18n.tr("table-pact-why-gone"),
        };
        bf_ui_kit::body(ui, &why);
        if o.kind == DealKind::NonAggression {
            return;
        }
        let force = |a: &bf_sim::pact_reach::Arrival| {
            let men = i18n.int((a.thousands.to_f64_lossy() * 1000.0).round() as i64);
            let key = match a.way {
                Way::Land => "table-pact-by-land",
                Way::Sea => "table-pact-by-sea",
                Way::None => "table-pact-nothing",
            };
            i18n.tr_args(key, &[("men", arg(men))])
        };
        if o.i_promise {
            bf_ui_kit::stat_row(ui, &i18n.tr("table-pact-sends"), &force(&o.sends));
        }
        if o.other_promises {
            bf_ui_kit::stat_row(ui, &i18n.tr("table-pact-receives"), &force(&o.receives));
        }
    });
}

/// A request of peace taken back: what happened, and why.
pub fn withdrawn_texts(
    i18n: &I18n,
    w: &crate::treaty_view::Withdrawn,
    country: (&str, Arg),
) -> (String, String) {
    if w.instead.is_some() {
        return (
            i18n.tr_args("outliner-peace-changed", &[country]),
            i18n.tr("outliner-peace-changed-line"),
        );
    }
    let line = match w.support {
        Some(s) => i18n.tr_args(
            "outliner-peace-gone-line",
            &[("support", arg(i18n.int(i64::from(s) / 10)))],
        ),
        None => i18n.tr("outliner-peace-gone-plain"),
    };
    (i18n.tr_args("outliner-peace-gone", &[country]), line)
}

/// The label of the button of a proposal received.
pub fn received_label(
    i18n: &I18n,
    l: &OpenLine,
    today: laplace_schelling::calendar::Date,
) -> String {
    let country = ("country", arg(country_name(i18n, &l.from)));
    match (l.request, l.peace(&l.to)) {
        (Some(Peace::Doubts(_)), _) => return i18n.tr_args("outliner-peace-doubts", &[country]),
        // It stands: no day to answer by.
        (Some(Peace::Stays), offer) => {
            let key = match offer {
                Some(EnemyOffer::Annexed) => "notices-surrender",
                Some(EnemyOffer::Yields) => "notices-yields",
                Some(EnemyOffer::Peace) | None => "notices-peace",
            };
            return i18n.tr_args(key, &[country]);
        }
        (None, Some(offer)) => {
            let key = match offer {
                EnemyOffer::Annexed => "table-surrender",
                EnemyOffer::Yields => "table-yields",
                EnemyOffer::Peace => "table-peace-received",
            };
            let date = arg(date_long(i18n, l.deadline));
            return i18n.tr_args(key, &[country, ("date", date)]);
        }
        (None, None) => {}
    }
    let weeks = ((l.deadline.to_days() - today.to_days()).max(0) + 6) / 7;
    i18n.tr_args(
        match &l.land {
            Some(s) if s.buys => "table-land-received-buy",
            Some(_) => "table-land-received-sell",
            None => guarantee_key(l).map_or("table-received", |(_, short)| short),
        },
        &[
            ("country", arg(country_name(i18n, &l.from))),
            ("me", arg(country_name(i18n, &l.to))),
            ("article", arg(crate::text::country_article(i18n, &l.from))),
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

    /// Every reason has its sentence, with the names of the screen and not the keys of the file.
    #[test]
    fn a_failure_is_said_in_the_language_of_the_screen() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n");
        for (locale, name) in [
            (bf_i18n::Locale::PtBr, "Uruguai"),
            (bf_i18n::Locale::En, "Uruguay"),
        ] {
            let i18n = I18n::load(&root, locale).expect("the texts");
            let other = i18n.tr("table-why-other");
            let mut named = 0;
            for why in Why::examples("BA", "URY") {
                let said = failed_why(&i18n, None, &why);
                assert!(
                    !said.contains("URY") && !said.contains("table-why"),
                    "{said}"
                );
                assert!(!said.contains(&why.to_string()), "{said}");
                named += usize::from(said.contains(name));
                let general = matches!(
                    why,
                    Why::StateTwice { .. } | Why::UnknownState { .. } | Why::HeirsMiss { .. }
                );
                assert_eq!(said == other, general, "{why}: {said}");
            }
            assert!(named >= 5, "{named}");
            assert_eq!(
                failed_why(&i18n, None, &Why::Other("bad tag 1".into())),
                other
            );
            let whole = takes_whole(&i18n, &("URY".into(), "BRA".into()));
            assert!(whole.contains(name), "{whole}");
        }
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

    #[test]
    fn a_union_added_takes_the_preference_out_of_the_draft() {
        let cat = catalogue();
        let mut p = empty("GBR", "FRA");
        let add = |p: &mut Proposal, mine, key: &str| {
            let edit = Edit {
                add: Some((mine, key.to_owned())),
                ..Edit::default()
            };
            edit.apply(p, &cat, 1.0e9, 1.0e9, None)
        };
        assert_eq!(add(&mut p, true, "tariff_preference"), 0);
        assert_eq!(add(&mut p, false, "non_aggression"), 0);
        assert_eq!(add(&mut p, false, "customs_union"), 1);
        let keys: Vec<_> = p.clauses.iter().map(|c| c.kind.key()).collect();
        assert_eq!(keys, ["non_aggression", "customs_union"]);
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
