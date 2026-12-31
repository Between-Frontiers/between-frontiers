//! The negotiation table (`docs/treaties.pt-BR.md`, section 13) for the journal: the proposals
//! that involve the player, open and closed, and the weighing of a draft on the table, by the
//! same reading the simulation's answer uses (`treaty_table::account` and `ai_answer`), the
//! cooldown of a refused proposal (`blocked`), the clauses that sleep (`dormant`), the
//! parameters outside the catalogue's limits (`treaty::limit_violations`) and the clauses that
//! recognition forbids (`treaty::recognition_conflicts`), and what a supply contract would change
//! (`supply_offer::View`). Read off the tick, in the simulation's
//! thread, when the table or the draft changes.

use std::collections::BTreeMap;

use bf_sim::game::GameWorld;
use bf_sim::supply_deal;
use bf_sim::supply_offer::{Preview, SupplyRules, View, draft_of};
use bf_sim::treaty::{
    ClauseCatalogue, ClauseKind, Front, Proposal, Side, SupplyMode, Valuation, ValueTerm,
};
use bf_sim::treaty_table::{self, Outcome, ProposalAnswer};
use laplace_schelling::Fixed;
use laplace_schelling::calendar::Date;

/// One party's account of a proposal, in real dollars (the reference units of the treaties).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub total: f64,
    /// Each term that is not zero, in the order of `ValueTerm::ALL`.
    pub terms: Vec<(ValueTerm, f64)>,
    /// The value of each clause for the party, by clause index.
    pub clauses: Vec<f64>,
}

impl Account {
    fn of(v: &Valuation, clauses: usize) -> Self {
        let f = |x: Fixed| x.to_f64_lossy();
        let mut by_clause = vec![0.0; clauses];
        for l in &v.lines {
            if let Some(c) = by_clause.get_mut(l.clause) {
                *c += f(l.value);
            }
        }
        Account {
            total: f(v.total),
            terms: ValueTerm::ALL
                .iter()
                .map(|t| (*t, f(v.term(*t))))
                .filter(|(_, x)| *x != 0.0)
                .collect(),
            clauses: by_clause,
        }
    }
}

/// The draft on the table to weigh: the other party, the proposal, and the id of the proposal
/// received that it counters.
pub type Draft = (String, Proposal, Option<u32>);

/// What the other side had proposed, when the draft counters it: it accepts what is worth to it at
/// least as much (`treaty_table::respond_to`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    /// The draft says the same as the proposal.
    pub same: bool,
    /// Its balance in its own proposal, the end of the war included, real dollars.
    pub balance: f64,
    /// What each clause of the draft moves of that balance: all of a new clause, the difference of
    /// a changed one, nothing for one left as it was.
    pub moves: Vec<f64>,
}

/// What the other side would answer, by the account it will make.
#[derive(Clone, Debug, PartialEq)]
pub enum Likely {
    Accept,
    /// It would counter with this proposal (in the orientation it was sent).
    Counter(Proposal),
    /// It would refuse, for the term that weighed most.
    Refuse(Option<ValueTerm>),
}

/// What decides the answer to a draft before the balance does, or past it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    /// It gives land that is not for sale.
    Land,
    /// It ends the country, which is at war and not defeated.
    Country,
    /// It cannot pay at sight what the draft asks of it.
    Cash,
    /// The balance suits it, and another member of its side refuses its own part.
    Member,
    /// IA14: the draft gives it what it went to war for.
    Victory,
}

/// The rules of the war that weigh in the answer to a peace.
#[derive(Clone, Copy, Debug, Default)]
pub struct Peace {
    /// FN9: `support.end_years`, 0 with `Switches::coalition_peace` off.
    pub end_years: u32,
    /// `Switches::ai_peace`: the AI accepts the peace that gives it its war's demand.
    pub own_victory: bool,
    /// The day the draft would be sent, for the cooldown of a refused one.
    pub today: Option<Date>,
    /// The proposal received that the draft counters, by its id.
    pub answers: Option<u32>,
}

/// PG1 (`Switches::payment_within_cash`): what a country that pays can pay at sight, for a payment
/// clause; there is none between countries at war with each other, where the limit does not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct AtSightNote {
    pub payer: String,
    pub cash: f64,
    pub credit: f64,
    /// What this clause asks beyond the limit, once the payments before it are paid.
    pub over: Fixed,
}

/// A good one side could promise the other today.
#[derive(Clone, Debug, PartialEq)]
pub struct GoodToSell {
    pub key: String,
    /// The most a year, and the quantity a new contract starts from.
    pub most: Fixed,
    pub start: Fixed,
    /// The world price today.
    pub price: Fixed,
}

/// What a supply contract on the table would change, signed alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupplyNote {
    /// The most the seller can promise a year besides the draft's other contracts.
    pub most: Fixed,
    /// The world price today.
    pub price: Fixed,
    /// `None` for a country without a market.
    pub preview: Option<Preview>,
}

/// What the table says of one clause of a draft.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClauseNote {
    /// The front the account waits for: it puts no price on the clause.
    pub dormant: Option<Front>,
    /// Why signing it changes nothing today (`idle-<key>` in `treaties.ftl`).
    pub idle: Option<&'static str>,
    /// Its parameters outside the catalogue's limits.
    pub limits: Vec<&'static str>,
    /// Recognition forbids it: the giver and the receiver do not recognise each other.
    pub unrecognised: bool,
    /// Who pays it at sight, and how far each can.
    pub at_sight: Vec<AtSightNote>,
    /// What of the payment would have to be a debt for every payer to be within its limit. The
    /// treaty splits both clauses equally among the payers, so the shortest one sets it.
    pub to_debt: Fixed,
    /// For a supply contract whose good is chosen.
    pub supply: Option<SupplyNote>,
}

/// A proposal weighed for the player: the draft on the table, or one the player received.
#[derive(Clone, Debug, PartialEq)]
pub struct Weighed {
    /// The other party.
    pub other: String,
    pub proposal: Proposal,
    pub me: Account,
    pub other_account: Account,
    /// What the end of the war between them is worth to the other side, on top of its account.
    pub war_end: f64,
    /// The proposal received that the draft counters, by its id, and what the other side had in
    /// it; `own` is `None` once the proposal is no longer open.
    pub answers: Option<u32>,
    pub own: Option<Own>,
    /// What decides the other side's answer whatever its balance (for a draft).
    pub bar: Option<Bar>,
    /// The clause behind [`Bar::Land`] or [`Bar::Cash`], and the states of it not for sale.
    pub veto: Option<(usize, Vec<String>)>,
    /// The other side's likely answer (for a draft the player sends).
    pub likely: Option<Likely>,
    /// An identical proposal was refused or lapsed: when, and when it may come back.
    pub blocked: Option<(Date, Date)>,
    /// The countries that cease to exist once it is signed, each with the one that takes it.
    pub gone: Vec<(String, String)>,
    /// Why, signed today, it could not be carried out
    /// (`screens::treaty_table::failed_why` says it on the screen).
    pub cannot: Option<bf_sim::borders::Why>,
    pub notes: Vec<ClauseNote>,
    /// What the player's country could sell the other, and the other to it, the best first; empty
    /// with `Switches::supply_contracts` off.
    pub goods: [Vec<GoodToSell>; 2],
    /// FN9 (`Switches::coalition_peace`): the peace of two coalitions, member by member; empty
    /// for a proposal with one country a side or with the switch off.
    pub members: Vec<MemberPart>,
    /// The war the two are on opposite sides of.
    pub war: Option<WarBetween>,
    /// With [`Bar::Country`]: how far the other side is from the fall that would make it sign.
    pub standing: Option<crate::war_view::Standing>,
}

/// What a proposal of the enemy's offers, when signing it ends the war.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyOffer {
    /// It surrenders: it joins the player's country, whole.
    Annexed,
    /// It gives, and asks for nothing but the peace.
    Yields,
    /// Any other peace.
    Peace,
}

/// The war between the two parties of a proposal: who leads each side. Any agreement signed
/// between the two leaders ends it (`war::fight::signed_peace`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WarBetween {
    pub our_leader: String,
    pub their_leader: String,
}

/// FN9: one member's part of the peace of two coalitions.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberPart {
    pub tag: String,
    /// On the player's side of the proposal.
    pub mine: bool,
    /// The clauses that name it as giver or receiver (its own part); none: the war's end alone.
    pub clauses: Vec<usize>,
    /// Its account of the proposal, and what the war's end is worth to it on top, real dollars.
    pub account: f64,
    pub war_end: f64,
    /// For a member of the player's side without a player: whether it accepts its part (the
    /// peace is signed only if every one does), and if not, the term that weighed most.
    pub accepts: Option<(bool, Option<ValueTerm>)>,
}

impl Weighed {
    /// The other side's balance, the end of the war included, over the line where it accepts: zero,
    /// or its balance in its own proposal when that is below zero.
    pub fn margin(&self) -> f64 {
        let line = self.own.as_ref().map_or(0.0, |o| o.balance.min(0.0));
        self.other_account.total + self.war_end - line
    }

    /// The draft is the other side's own proposal, unchanged.
    pub fn unchanged(&self) -> bool {
        self.own.as_ref().is_some_and(|o| o.same)
    }

    /// Whether signing it ends the war between the two; `None` when they are not at war.
    pub fn ends_war(&self, me: &str) -> Option<bool> {
        let w = self.war.as_ref()?;
        Some(w.our_leader == me && w.their_leader == self.other)
    }

    /// PG1: a treasury cannot pay at sight what the proposal asks of it, and it is not signed.
    pub fn unpaid(&self) -> bool {
        let over = |n: &ClauseNote| n.at_sight.iter().any(|a| a.over > Fixed::ZERO);
        self.notes.iter().any(over)
    }

    /// Why the draft cannot go: a clause outside its limits or forbidden by recognition, one that
    /// could not be carried out, or the cooldown of an identical refusal (the key in
    /// `treaties.ftl`).
    pub fn refusal(&self) -> Option<&'static str> {
        if self.proposal.clauses.is_empty() {
            Some("table-refusal-empty")
        } else if self.notes.iter().any(|n| n.unrecognised) {
            Some("table-refusal-recognition")
        } else if self.notes.iter().any(|n| n.limits.contains(&"good")) {
            Some("table-refusal-good")
        } else if self.notes.iter().any(|n| !n.limits.is_empty()) {
            Some("table-refusal-limits")
        } else if self.unpaid() {
            Some("table-refusal-at-sight")
        } else if self.cannot.is_some() {
            Some("table-refusal-cannot")
        } else if self.blocked.is_some() {
            Some("table-refusal-cooldown")
        } else {
            None
        }
    }
}

/// Why `kind`, signed, changes nothing today; recognition without the borders is read by no rule.
fn idle(cat: &ClauseCatalogue, kind: &ClauseKind) -> Option<&'static str> {
    match kind {
        ClauseKind::Recognition { border: false } => Some("recognition"),
        k => cat.idle(k.key()),
    }
}

/// The states of a clause `owner` does not sell; all of them when each alone has a price.
fn not_for_sale(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    kind: &ClauseKind,
    owner: &str,
) -> Vec<String> {
    let ClauseKind::CedeStates { states } = kind else {
        return Vec::new();
    };
    let kept: Vec<String> = states
        .iter()
        .filter(|k| {
            index_of(world, owner)
                .is_none_or(|o| treaty_table::land_worth(world, cat, o, k).is_none())
        })
        .cloned()
        .collect();
    if kept.is_empty() {
        states.clone()
    } else {
        kept
    }
}

fn index_of(world: &GameWorld, tag: &str) -> Option<u16> {
    world
        .countries
        .iter()
        .position(|(_, c)| c.tag == tag)
        .map(|i| i as u16)
}

/// The goods `seller` could promise `buyer`, by their keys.
fn to_sell(view: &View<'_>, rules: &SupplyRules, seller: u16, buyer: u16) -> Vec<GoodToSell> {
    (view.choices(seller, buyer).into_iter())
        .map(|c| GoodToSell {
            key: rules.goods.goods[usize::from(c.good)].key.clone(),
            most: c.most,
            start: c.start,
            price: c.price,
        })
        .collect()
}

/// What each supply contract of `p` would change, by clause.
fn supply_notes(
    world: &GameWorld,
    view: &View<'_>,
    rules: &SupplyRules,
    p: &Proposal,
) -> Vec<Option<SupplyNote>> {
    let drafts: Vec<_> = (p.clauses.iter())
        .map(|c| draft_of(world, rules, p, c))
        .collect();
    (drafts.iter().enumerate())
        .map(|(ci, d)| {
            let d = d.as_ref()?;
            let others: Fixed = (drafts.iter().enumerate())
                .filter(|(k, _)| *k != ci)
                .filter_map(|(_, o)| o.as_ref())
                .filter(|o| o.mode == SupplyMode::Firm && o.good == d.good)
                .filter(|o| o.seller == d.seller || o.buyer == d.buyer)
                .map(|o| o.quantity)
                .sum();
            let most = supply_deal::most(world, &rules.goods, d.seller, d.buyer, d.good);
            Some(SupplyNote {
                most: (most - others).max(Fixed::ZERO),
                price: supply_deal::price_of(world, &rules.goods, d.good),
                preview: view.preview(d),
            })
        })
        .collect()
}

/// Weighs `proposal` between the player `me` and `other`. `sending`: a draft the player would
/// send (side A is the player), with the other side's likely answer and the cooldown.
pub fn weigh(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    me: &str,
    other: &str,
    proposal: &Proposal,
    sending: bool,
    peace: Peace,
) -> Weighed {
    let n = proposal.clauses.len();
    let treaty_table::Inputs { gdp, live, .. } = treaty_table::Inputs::with(world, cat);
    let mut notes: Vec<ClauseNote> = proposal
        .clauses
        .iter()
        .map(|c| ClauseNote {
            dormant: cat.dormant(c.kind.key(), &live),
            idle: idle(cat, &c.kind),
            ..ClauseNote::default()
        })
        .collect();
    for (ci, param) in bf_sim::treaty::limit_violations(cat, proposal, &gdp) {
        if let Some(note) = notes.get_mut(ci) {
            note.limits.push(param);
        }
    }
    for (ci, param) in supply_deal::violations(world, cat, proposal) {
        if let Some(note) = notes.get_mut(ci) {
            note.limits.push(param);
        }
    }
    let mut goods = [Vec::new(), Vec::new()];
    if let Some(rules) = cat.supply.as_deref() {
        let view = View::new(world, rules);
        for (note, supply) in notes
            .iter_mut()
            .zip(supply_notes(world, &view, rules, proposal))
        {
            note.supply = supply;
        }
        if let (true, Some(a), Some(b)) = (sending, index_of(world, me), index_of(world, other)) {
            goods = [to_sell(&view, rules, a, b), to_sell(&view, rules, b, a)];
        }
    }
    for (ci, _, _) in
        bf_sim::treaty::recognition_conflicts(proposal, &world.treaties.recognition, cat, |t| {
            index_of(world, t)
        })
    {
        if let Some(note) = notes.get_mut(ci) {
            note.unrecognised = true;
        }
    }
    if cat.within_cash {
        for t in proposal.side_a.iter().chain(&proposal.side_b) {
            let limit = treaty_table::at_sight(world, t);
            let mut left = limit.total();
            for (ci, asked) in treaty_table::pays_at_sight(world, proposal, t) {
                let paid = asked.min(left);
                left -= paid;
                if paid < asked
                    && let ClauseKind::Payment { amount } = &proposal.clauses[ci].kind
                {
                    // A hair more, so that the split's rounding does not pass the limit again.
                    let fits = amount.mul_div(paid, asked) - Fixed::from_raw(1);
                    let rest = *amount - fits.max(Fixed::ZERO);
                    notes[ci].to_debt = notes[ci].to_debt.max(rest);
                }
                notes[ci].at_sight.push(AtSightNote {
                    payer: t.clone(),
                    cash: limit.cash.to_f64_lossy(),
                    credit: limit.credit.to_f64_lossy(),
                    over: asked - paid,
                });
            }
        }
    }
    let war_end = treaty_table::end_worth(world, cat, proposal, other, peace.end_years);
    let answered = peace.answers.filter(|_| sending).and_then(|id| {
        let open = &world.treaties.table.open;
        open.iter()
            .find(|q| q.id == id && q.from == other && q.to == me)
    });
    let own = answered.map(|q| &q.proposal);
    let mut bar = None;
    let mut veto = None;
    // The simulation's own answer of Monday, asked as if the draft were already on the table.
    let likely = (sending && n > 0).then(|| {
        let sent = treaty_table::Pending {
            id: 0,
            from: me.to_owned(),
            to: other.to_owned(),
            proposal: proposal.clone(),
            sent: Date::from_days(0),
            deadline: Date::from_days(0),
            round: answered.map_or(1, |q| q.round + 1),
        };
        let answer =
            treaty_table::ai_answer_to(world, cat, &sent, own, peace.own_victory, peace.end_years);
        let its_own = || {
            treaty_table::respond_to(world, cat, proposal, other, false, peace.end_years, own).0
                == ProposalAnswer::Accept
        };
        bar = if peace.own_victory && treaty_table::own_victory(world, &sent) {
            Some(if answer.0 == ProposalAnswer::Accept {
                Bar::Victory
            } else {
                Bar::Member
            })
        } else if answer.0 == ProposalAnswer::Accept {
            None
        } else if let Some(ci) = treaty_table::locked(world, cat, proposal, other) {
            let states = not_for_sale(world, cat, &proposal.clauses[ci].kind, other);
            veto = Some((ci, states));
            Some(Bar::Land)
        } else if treaty_table::ends_undefeated(world, cat, proposal, other) {
            Some(Bar::Country)
        } else if let Some(ci) = notes.iter().position(|n| {
            n.at_sight
                .iter()
                .any(|a| a.payer == other && a.over > Fixed::ZERO)
        }) {
            veto = Some((ci, Vec::new()));
            Some(Bar::Cash)
        } else if matches!(answer.0, ProposalAnswer::Refuse) && its_own() {
            Some(Bar::Member)
        } else {
            None
        };
        match answer {
            (ProposalAnswer::Accept, _) => Likely::Accept,
            (ProposalAnswer::Counter(q), _) => Likely::Counter(q),
            (ProposalAnswer::Refuse, why) => Likely::Refuse(why),
        }
    });
    let (gone, cannot) = match bf_sim::treaty_exec::swallowed(world, cat, proposal) {
        Ok(gone) => (gone, None),
        Err(why) => (Vec::new(), Some(why)),
    };
    let other_account = Account::of(&treaty_table::account(world, cat, proposal, other), n);
    let own = own.map(|own| {
        let had = Account::of(
            &treaty_table::account(world, cat, own, other),
            own.clauses.len(),
        );
        let end = treaty_table::end_worth(world, cat, own, other, peace.end_years);
        Own {
            same: treaty_table::same_terms(own, proposal),
            balance: had.total + end.to_f64_lossy(),
            moves: moves(
                &treaty_table::as_in(own, proposal),
                &had,
                proposal,
                &other_account,
            ),
        }
    });
    Weighed {
        other: other.to_owned(),
        gone,
        cannot,
        me: Account::of(&treaty_table::account(world, cat, proposal, me), n),
        other_account,
        answers: peace.answers,
        own,
        war_end: war_end.to_f64_lossy(),
        bar,
        veto,
        likely,
        blocked: (peace.today.filter(|_| sending))
            .and_then(|today| treaty_table::blocked(world, me, other, proposal, today)),
        notes,
        goods,
        members: Vec::new(),
        war: war_between(world, me, other),
        standing: None,
        proposal: proposal.clone(),
    }
}

/// [`Own::moves`]: the clauses of `p` against those of `own`, the same kind between the same sides.
fn moves(own: &Proposal, had: &Account, p: &Proposal, now: &Account) -> Vec<f64> {
    let mut left: Vec<usize> = (0..own.clauses.len()).collect();
    let mut was = vec![0.0; p.clauses.len()];
    // The clauses left as they were first, so that one added of the same kind is told as new.
    for exact in [true, false] {
        for (ci, c) in p.clauses.iter().enumerate() {
            let pair = left.iter().position(|k| {
                let o = &own.clauses[*k];
                if exact {
                    o == c
                } else {
                    !own.clauses.contains(c)
                        && o.kind.key() == c.kind.key()
                        && (&o.giver, &o.receiver) == (&c.giver, &c.receiver)
                }
            });
            if let Some(k) = pair {
                was[ci] = had.clauses[left.remove(k)];
            }
        }
    }
    let now = now.clauses.iter();
    now.zip(was).map(|(v, w)| v - w).collect()
}

/// The war that has `me` and `other` on opposite sides, by its leaders.
pub fn war_between(world: &GameWorld, me: &str, other: &str) -> Option<WarBetween> {
    let (m, o) = (index_of(world, me)?, index_of(world, other)?);
    let (ours, theirs) = world.war.conflicts.wars.iter().find_map(|w| {
        if w.side_a.contains(&m) && w.side_b.contains(&o) {
            Some((&w.side_a, &w.side_b))
        } else if w.side_b.contains(&m) && w.side_a.contains(&o) {
            Some((&w.side_b, &w.side_a))
        } else {
            None
        }
    })?;
    let tag = |side: &[u16]| {
        let (_, c) = world.countries.iter().nth(usize::from(*side.first()?))?;
        Some(c.tag.clone())
    };
    Some(WarBetween {
        our_leader: tag(ours)?,
        their_leader: tag(theirs)?,
    })
}

/// The parties a clause's side names in `p`.
fn named<'a>(p: &'a Proposal, s: &'a bf_sim::treaty::Side) -> &'a [String] {
    use bf_sim::treaty::Side;
    match s {
        Side::Senior => &p.side_a,
        Side::Junior => &p.side_b,
        Side::All => &[],
        Side::Parties(v) => v,
    }
}

/// FN9: each member's part of `p` as the player `me` reads it, with `end_years` (thousandths of a
/// year of the forces' cost, `support.end_years`) for the war's end; empty off or for a proposal
/// with one country a side.
pub fn members(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    me: &str,
    p: &Proposal,
    end_years: u32,
) -> Vec<MemberPart> {
    if end_years == 0 || (p.side_a.len() < 2 && p.side_b.len() < 2) {
        return Vec::new();
    }
    let mine_a = p.side_a.iter().any(|t| t == me);
    let player = world
        .player
        .and_then(|id| world.countries.get(id))
        .map(|c| c.tag.clone());
    let f = |x: Fixed| x.to_f64_lossy();
    let mut out = Vec::new();
    for (in_a, side) in [(true, &p.side_a), (false, &p.side_b)] {
        for t in side {
            let mine = in_a == mine_a;
            let clauses = p
                .clauses
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    named(p, &c.giver).contains(t) || named(p, &c.receiver).contains(t)
                })
                .map(|(i, _)| i)
                .collect();
            let bonus = treaty_table::end_worth(world, cat, p, t, end_years);
            let accepts = (mine && Some(t) != player.as_ref()).then(|| {
                let (answer, why) = treaty_table::respond_with(world, cat, p, t, false, bonus);
                (answer == ProposalAnswer::Accept, why)
            });
            out.push(MemberPart {
                tag: t.clone(),
                mine,
                clauses,
                account: f(treaty_table::account(world, cat, p, t).total),
                war_end: f(bonus),
                accepts,
            });
        }
    }
    out
}

/// A proposal waiting for an answer, sent by the player or to it.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenLine {
    pub id: u32,
    pub from: String,
    pub to: String,
    pub sent: Date,
    pub deadline: Date,
    /// 1 for a proposal, 2 and 3 for counterproposals.
    pub round: u8,
    /// Weighed for the player (no likely answer: the player answers, or the AI does next week).
    pub weighed: Weighed,
    /// The land bought or sold in peace, with its price (`Switches::land_price`).
    pub land: Option<LandSold>,
}

impl OpenLine {
    /// What the enemy that sent it to `me` offers; `None` when signing it ends no war.
    pub fn peace(&self, me: &str) -> Option<EnemyOffer> {
        self.weighed.ends_war(me).filter(|ends| *ends)?;
        let p = &self.weighed.proposal;
        let gives = |c: &bf_sim::treaty::Clause| named(p, &c.giver).contains(&self.from);
        let one_sided = |c: &&bf_sim::treaty::Clause| !matches!(c.giver, Side::All);
        let ends = self.weighed.gone.iter().any(|(gone, _)| *gone == self.from);
        let mut given = p.clauses.iter().filter(one_sided).peekable();
        Some(
            if ends || (p.clauses.iter()).any(|c| matches!(c.kind, ClauseKind::Union) && gives(c)) {
                EnemyOffer::Annexed
            } else if given.peek().is_some() && given.all(gives) {
                EnemyOffer::Yields
            } else {
                EnemyOffer::Peace
            },
        )
    }
}

impl TableView {
    /// The peace `enemy` has put before the player, waiting for the answer.
    pub fn peace_from(&self, enemy: &str) -> Option<(&OpenLine, EnemyOffer)> {
        self.incoming
            .iter()
            .filter(|l| l.from == enemy)
            .find_map(|l| Some((l, l.peace(&self.me)?)))
    }
}

/// A sale of land on the table (RV3c), in real dollars.
#[derive(Clone, Debug, PartialEq)]
pub struct LandSold {
    /// State keys.
    pub states: Vec<String>,
    /// Whoever proposed is the buyer.
    pub buys: bool,
    /// What the land is worth by the rule of the price.
    pub price: f64,
    /// The years of the land's product the price is.
    pub years: u16,
    /// What is paid at once; 0 when it is paid otherwise.
    pub cash: f64,
    /// The player's treasury now.
    pub treasury: f64,
    pub why: Option<bf_sim::land_offers::Why>,
}

/// The land for sale that `p`, sent by `from`, moves in peace; `None` without a price.
fn land_sold(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    me: &str,
    p: &treaty_table::Pending,
) -> Option<LandSold> {
    let index = |t: &str| world.countries.iter().position(|(_, c)| c.tag == t);
    let one = |s: &Side| match s {
        Side::Senior => p.proposal.side_a.first(),
        Side::Junior => p.proposal.side_b.first(),
        _ => None,
    };
    let (states, seller, buyer) = p.proposal.clauses.iter().find_map(|c| match &c.kind {
        ClauseKind::CedeStates { states } => Some((states, one(&c.giver)?, one(&c.receiver)?)),
        _ => None,
    })?;
    let (s, b) = (index(seller)? as u16, index(buyer)? as u16);
    if states.is_empty() || world.war.conflicts.at_war(s, b) {
        return None;
    }
    let price: Fixed = states
        .iter()
        .map(|k| treaty_table::land_worth(world, cat, s, k))
        .sum::<Option<Fixed>>()?;
    let cash: Fixed = p
        .proposal
        .clauses
        .iter()
        .filter_map(|c| match c.kind {
            ClauseKind::Payment { amount } if one(&c.giver) == Some(buyer) => Some(amount),
            _ => None,
        })
        .sum();
    Some(LandSold {
        states: states.clone(),
        buys: p.from == *buyer,
        price: price.to_f64_lossy(),
        years: cat.land_lock.as_ref()?.sale.as_ref()?.rule.years,
        cash: cash.to_f64_lossy(),
        treasury: world.econ.markets.get(index(me)?)?.treasury.to_f64_lossy(),
        why: bf_sim::land_offers::why(world, cat, &p.proposal, &p.from, p.sent),
    })
}

/// How long the journal lists a closed proposal: the simulation's cooldown, 30 days to the month.
const CLOSED_DAYS: i64 = treaty_table::COOLDOWN_MONTHS as i64 * 30;

/// A proposal of the player's closed in the last months.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosedLine {
    pub id: u32,
    pub from: String,
    pub to: String,
    pub date: Date,
    pub outcome: Outcome,
}

impl ClosedLine {
    /// The day the same proposal of `me` may be sent again; any other may be sent at once.
    pub fn back(&self, me: &str) -> Option<Date> {
        let held = matches!(self.outcome, Outcome::Refused(_) | Outcome::Lapsed);
        (held && self.from == me).then(|| Date::from_days(self.date.to_days() + CLOSED_DAYS))
    }
}

/// The table as the journal shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct TableView {
    /// The country the table was read for (the one played now).
    pub me: String,
    /// Proposals to the player: it accepts, refuses or counters before the deadline.
    pub incoming: Vec<OpenLine>,
    /// Proposals of the player waiting for the other side (it answers on Monday).
    pub outgoing: Vec<OpenLine>,
    /// The player's proposals closed in the last months, the newest first.
    pub closed: Vec<ClosedLine>,
    /// Each country's GDP of the last year, real dollars: the base of the parameters given as a
    /// share of GDP.
    pub gdp: BTreeMap<String, f64>,
    /// Weeks the other side has to answer.
    pub deadline_weeks: u16,
    pub signature: Signature,
}

/// What the table looked like when read: the week, the ids handed out, the open and the closed.
pub type Signature = (i64, u32, usize, usize);

pub fn signature(world: &GameWorld, date: Date) -> Signature {
    let t = &world.treaties.table;
    (
        date.to_days().div_euclid(7),
        t.next_id,
        t.open.len(),
        t.closed.len(),
    )
}

/// The table of the player's country; `None` without a player.
/// `end_years`: FN9's war's end in the account (`support.end_years`; 0 with `coalition_peace`
/// off).
pub fn read(
    world: &GameWorld,
    me: &str,
    cat: &ClauseCatalogue,
    date: Date,
    end_years: u32,
) -> Option<TableView> {
    let t = &world.treaties.table;
    let line = |p: &treaty_table::Pending, other: &str| OpenLine {
        id: p.id,
        from: p.from.clone(),
        to: p.to.clone(),
        sent: p.sent,
        deadline: p.deadline,
        round: p.round,
        weighed: Weighed {
            members: members(world, cat, me, &p.proposal, end_years),
            ..weigh(world, cat, me, other, &p.proposal, false, Peace::default())
        },
        land: land_sold(world, cat, me, p),
    };
    let incoming = t
        .open
        .iter()
        .filter(|p| p.to == me)
        .map(|p| line(p, &p.from))
        .collect();
    let outgoing = t
        .open
        .iter()
        .filter(|p| p.from == me)
        .map(|p| line(p, &p.to))
        .collect();
    let closed = t
        .closed
        .iter()
        .rev()
        .filter(|c| c.from == me || c.to == me)
        // The simulation forgets them only in a week with something on the table.
        .filter(|c| date.to_days() - c.date.to_days() <= CLOSED_DAYS)
        .map(|c| ClosedLine {
            id: c.id,
            from: c.from.clone(),
            to: c.to.clone(),
            date: c.date,
            outcome: c.outcome.clone(),
        })
        .collect();
    Some(TableView {
        me: me.to_owned(),
        incoming,
        outgoing,
        closed,
        gdp: treaty_table::Inputs::of(world)
            .gdp
            .into_iter()
            .map(|(t, g)| (t, g.to_f64_lossy()))
            .collect(),
        deadline_weeks: treaty_table::DEADLINE_WEEKS,
        signature: signature(world, date),
    })
}
