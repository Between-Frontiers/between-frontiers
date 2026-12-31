//! Tariff preference inside a bond (switch `tariff_offers`; docs/treaties.pt-BR.md,
//! "Preferência de tarifa entre quem tem vínculo"; the owner's OT1 to OT5).
//!
//! Two parts:
//! - **What a tariff clause is worth** ([`lines`]), the account's `ValueTerm::Trade`, for the AI's
//!   answers and the player's screen. The giver's tariff on the receiver falls, so the receiver
//!   sells it more, by the elasticity the trade itself uses (`trade.sigma`), taking the place of
//!   the giver's own plants and of other sellers. The receiver counts what it keeps of the new
//!   exports; the giver what its plants lose, and the duties it no longer collects when they are
//!   collected (`Switches::customs_duties`).
//! - **The offer** ([`offers`]): each January a subject and its overlord whose bond takes the
//!   clause (dominions, crown colonies), one of them with a high tariff, sign the same margin
//!   both ways for some years if both accounts are positive. The player is asked at the table.
//!
//! No date makes it happen: with low tariffs there is nothing to offer. Nothing new is saved: the
//! agreements are the memory. The trade moves with the inertia it already has.

use std::sync::Arc;

use laplace_schelling::Fixed;
use laplace_schelling::schedule::{Access, Cadence, System, TickCtx};
use serde::{Deserialize, Serialize};

use crate::econ::Catalogue;
use crate::econ::customs::Duties;
use crate::game::GameWorld;
use crate::scenario::Tag;
use crate::treaty::{
    Clause, ClauseCatalogue, ClauseKind, Proposal, Side, TariffLink, TariffTerm, present_value,
    side_members,
};

/// `data/diplomacy/preference.ron`. DESIGN VALUES, per mille unless said otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreferenceRules {
    pub tariff_from: u16,
    pub margin_share: u16,
    pub margin_from: u16,
    pub term_years: u16,
    pub notice_years: u16,
    pub export_worth: u16,
    pub home_worth: u16,
}

/// What prices a tariff clause (`ClauseCatalogue::trade_worth`).
#[derive(Clone, Debug)]
pub struct TradeWorth {
    pub rules: PreferenceRules,
    pub goods: Arc<Catalogue>,
    /// The 1925 gaps, when the duties are collected (`Switches::customs_duties`).
    pub duties: Option<Arc<Duties>>,
    /// `Switches::first_year_trade`: while no year has closed, the year so far at a year's pace
    /// (`Economy::exports_so_far`) is what the clause is priced by.
    pub first_year: bool,
}

fn milli(v: u16) -> Fixed {
    Fixed::from_ratio(i64::from(v), 1000)
}

/// What a cut of the giver's tariff does in a year, at base prices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shift {
    /// What the receiver sells the giver besides what it sold.
    pub more: Fixed,
    /// The part of it the giver's own plants made before.
    pub from_home: Fixed,
    /// Duties the giver collects no more.
    pub duties: Fixed,
}

/// The giver buys `sold` from the receiver, `imports` from everybody and `home` from its own
/// plants; its tariff on the receiver goes from `before` to `after`, and the others keep `before`.
pub fn shift(
    sold: Fixed,
    imports: Fixed,
    home: Fixed,
    (before, after): (Fixed, Fixed),
    sigma: u8,
) -> Shift {
    let total = imports + home;
    if sold <= Fixed::ZERO || total <= Fixed::ZERO || after >= before {
        return Shift::default();
    }
    let ratio = (Fixed::ONE + before) / (Fixed::ONE + after);
    let mut k = Fixed::ONE;
    for _ in 0..sigma {
        k *= ratio;
    }
    let share = (sold / total).min(Fixed::ONE);
    let grown = k - Fixed::ONE;
    let more = sold * (grown * (Fixed::ONE - share) / (Fixed::ONE + share * grown));
    let rest = total - sold;
    let from_home = if rest > Fixed::ZERO {
        more * (home / rest).min(Fixed::ONE)
    } else {
        Fixed::ZERO
    };
    Shift {
        more,
        from_home,
        // The receiver's goods at the new tariff, less those of others it took the place of.
        duties: sold * before - (sold + more) * after + (more - from_home) * before,
    }
}

impl TradeWorth {
    /// The tariff `buyer` charges on `seller`: its law's (with the 1925 gap when duties are
    /// collected), the points its government set for the partner, and the agreements in force.
    pub fn tariff(
        &self,
        world: &GameWorld,
        links: &[TariffLink],
        buyer: usize,
        seller: usize,
    ) -> Fixed {
        let law = world.econ.markets.get(buyer).map_or(Fixed::ZERO, |m| {
            m.laws.effects.first().map_or(Fixed::ZERO, |e| e.tariff)
        });
        let own = self.duties.as_ref().map_or(law, |d| d.rate_of(buyer, law));
        let points = world
            .tariffs
            .table(buyer)
            .map_or(Fixed::ZERO, |t| t.partner(seller));
        links
            .iter()
            .filter(|l| usize::from(l.giver) == buyer && usize::from(l.receiver) == seller)
            .fold((own + points).max(Fixed::ZERO), |t, l| l.rule.apply(t))
    }

    /// What `m` makes in a year of the goods that cross borders, at base prices.
    fn makes(&self, world: &GameWorld, m: usize) -> Fixed {
        let Some(m) = world.econ.markets.get(m) else {
            return Fixed::ZERO;
        };
        self.goods
            .goods
            .iter()
            .zip(&m.supply)
            .filter(|(g, _)| g.tradable)
            .map(|(g, s)| *s * g.base_price * 52)
            .sum()
    }

    /// The effect of `rule`, given by `giver` to `receiver`, in the trade of the last full year.
    pub fn shift(
        &self,
        world: &GameWorld,
        links: &[TariffLink],
        (giver, receiver): (usize, usize),
        rule: TariffTerm,
    ) -> Shift {
        let n = usize::from(world.econ.trade.n);
        let so_far = self.first_year && world.econ.trade.first_year();
        let sells = |from: usize, to: usize| {
            if so_far {
                world.econ.exports_so_far(from, to)
            } else {
                world.econ.trade.exports(from, to)
            }
        };
        let others =
            |f: &dyn Fn(usize) -> Fixed| -> Fixed { (0..n).filter(|&i| i != giver).map(f).sum() };
        let imports = others(&|s| sells(s, giver));
        let exports = others(&|b| sells(giver, b));
        let home = (self.makes(world, giver) - exports).max(Fixed::ZERO);
        let before = self.tariff(world, links, giver, receiver);
        shift(
            sells(receiver, giver),
            imports,
            home,
            (before, rule.apply(before)),
            self.goods.trade.sigma,
        )
    }

    /// What the cut is worth a year to the giver and to the receiver.
    fn yearly(&self, s: &Shift) -> (Fixed, Fixed) {
        let duties = if self.duties.is_some() && self.goods.trade.customs.revenue {
            s.duties
        } else {
            Fixed::ZERO
        };
        (
            -(s.from_home * milli(self.rules.home_worth) + duties),
            s.more * milli(self.rules.export_worth),
        )
    }
}

pub(crate) fn term_of(kind: &ClauseKind) -> Option<TariffTerm> {
    match kind {
        ClauseKind::CustomsUnion => Some(TariffTerm::Union),
        ClauseKind::TariffPreference { margin } => Some(TariffTerm::Margin(*margin)),
        ClauseKind::TariffCap { rate: Some(r) } => Some(TariffTerm::Cap(*r)),
        _ => None,
    }
}

/// The year in course as a date, for the clauses that have ended: the account has no day of its
/// own (as `treaty_table::locked`). A clause that ends within the year still counts.
pub(crate) fn this_year(world: &GameWorld) -> String {
    let year = world.econ.history.last().map_or(1925, |h| h.year + 1);
    format!("{year}-01-01")
}

pub(crate) fn tags_of(world: &GameWorld) -> Vec<Tag> {
    world.countries.iter().map(|(_, c)| c.tag.clone()).collect()
}

/// The trade lines of `party`'s account of `p`: (clause, present value over the term). Each clause
/// is priced alone, on the tariffs in force; what a customs union of `p` covers is worth nothing
/// besides it. Empty with the switch off.
pub fn lines(
    world: &GameWorld,
    cat: &ClauseCatalogue,
    p: &Proposal,
    party: &str,
    discount: Fixed,
) -> Vec<(usize, Fixed)> {
    let Some(worth) = &cat.trade_worth else {
        return Vec::new();
    };
    if !p.clauses.iter().any(|c| term_of(&c.kind).is_some()) {
        return Vec::new();
    }
    let tags = tags_of(world);
    let links = world.treaties.tariff_relations(&tags, &this_year(world));
    let at = |t: &str| tags.iter().position(|x| x == t);
    let years = p
        .term_years
        .unwrap_or(cat.weights.horizon_years)
        .min(cat.weights.horizon_years);
    let mut out = Vec::new();
    for (ci, c) in p.clauses.iter().enumerate() {
        let Some(rule) = term_of(&c.kind) else {
            continue;
        };
        // A union is free trade both ways, whoever gives it; each pair once.
        let mut pairs = Vec::new();
        for g in side_members(&c.giver, p) {
            for r in side_members(&c.receiver, p) {
                pairs.push((g, r));
                if rule == TariffTerm::Union {
                    pairs.push((r, g));
                }
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        let mut yearly = Fixed::ZERO;
        let mut in_it = false;
        for (g, r) in pairs {
            if g == r || (g != party && r != party) {
                continue;
            }
            let (Some(gi), Some(ri)) = (at(g), at(r)) else {
                continue;
            };
            in_it = true;
            // The union's own line already counts the tariff at zero.
            if crate::empty_clause::covered_by_union(world, Some(p), &c.kind, (g, r)).is_some() {
                continue;
            }
            let (gives, gets) = worth.yearly(&worth.shift(world, &links, (gi, ri), rule));
            yearly += if g == party { gives } else { gets };
        }
        if in_it {
            out.push((ci, present_value(yearly, discount, years)));
        }
    }
    out
}

/// What the January step reads.
pub struct OfferSetup {
    pub clauses: Arc<ClauseCatalogue>,
    pub borders: Arc<crate::borders::BorderRules>,
}

/// A preference to propose: `from` proposes to `to`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub from: Tag,
    pub to: Tag,
    pub proposal: Proposal,
    /// `to` is the player, who answers at the table; else it is signed at once.
    pub to_player: bool,
}

/// The same margin both ways between `a` and `b`.
pub fn proposal(rules: &PreferenceRules, a: &str, b: &str, margin: Fixed) -> Proposal {
    Proposal {
        side_a: vec![a.to_owned()],
        side_b: vec![b.to_owned()],
        clauses: vec![Clause {
            kind: ClauseKind::TariffPreference { margin },
            giver: Side::All,
            receiver: Side::All,
            until: None,
            note: None,
        }],
        term_years: Some(rules.term_years),
        notice_years: rules.notice_years,
    }
}

/// The margin two countries that charge each other `x` and `y` can offer, if any: a share of the
/// lower tariff, in whole points, with one of the two at `tariff_from` or more.
pub fn margin(rules: &PreferenceRules, x: Fixed, y: Fixed) -> Option<Fixed> {
    if x.max(y) < milli(rules.tariff_from) {
        return None;
    }
    let points = (x.min(y) * milli(rules.margin_share) * 100).to_int_floor();
    let m = Fixed::from_ratio(points, 100);
    (points > 0 && m >= milli(rules.margin_from)).then_some(m)
}

/// A bond that takes a tariff preference: country indices, the tariff of the subject on the lord
/// and of the lord on the subject, and the margin in force between them (zero: none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bond {
    pub subject: usize,
    pub lord: usize,
    pub tariffs: (Fixed, Fixed),
    pub margin: Fixed,
    /// A customs union between them, a war, or a tariff one of them set against the other.
    pub shut: bool,
}

/// The bonds whose grade takes the clause (`clauses.ron`, `bundles`), in the order of the
/// subjects: a subject has one overlord, so each pair comes once.
pub fn bonds(setup: &OfferSetup, world: &GameWorld) -> Vec<Bond> {
    let cat = &*setup.clauses;
    let Some(worth) = &cat.trade_worth else {
        return Vec::new();
    };
    let tags = tags_of(world);
    let links = world.treaties.tariff_relations(&tags, &this_year(world));
    let mut out = Vec::new();
    for c in 0..tags.len() {
        let Some(bond) = setup.borders.subject_of(world, c) else {
            continue;
        };
        let takes = cat
            .bundle_for(&bond.kind)
            .is_some_and(|b| b.clauses.iter().any(|x| x.clause == "tariff_preference"));
        let o = usize::from(bond.overlord);
        if !takes || o >= tags.len() {
            continue;
        }
        let mut margin = Fixed::ZERO;
        // Who presses the other with points of tariff (`pressure.rs`) does not sign it a cut.
        let against = |buyer: usize, seller: usize| {
            world
                .tariffs
                .table(buyer)
                .is_some_and(|t| t.partner(seller) > Fixed::ZERO)
        };
        let mut shut =
            world.war.conflicts.at_war(c as u16, bond.overlord) || against(c, o) || against(o, c);
        for l in &links {
            let pair = (usize::from(l.giver), usize::from(l.receiver));
            if pair == (c, o) || pair == (o, c) {
                match l.rule {
                    TariffTerm::Margin(m) => margin = margin.max(m),
                    TariffTerm::Union => shut = true,
                    TariffTerm::Cap(_) => {}
                }
            }
        }
        out.push(Bond {
            subject: c,
            lord: o,
            tariffs: (
                worth.tariff(world, &links, c, o),
                worth.tariff(world, &links, o, c),
            ),
            margin,
            shut,
        });
    }
    out
}

/// The preferences of this January, one margin at a time by bond.
pub fn offers(setup: &OfferSetup, world: &GameWorld) -> Vec<Offer> {
    let cat = &*setup.clauses;
    let Some(worth) = &cat.trade_worth else {
        return Vec::new();
    };
    let tags = tags_of(world);
    let player = world
        .countries
        .iter()
        .position(|(id, _)| Some(id) == world.player);
    let mut out = Vec::new();
    for b in bonds(setup, world) {
        if b.shut || b.margin > Fixed::ZERO {
            continue;
        }
        let Some(m) = margin(&worth.rules, b.tariffs.0, b.tariffs.1) else {
            continue;
        };
        // The subject asks, unless the player governs it.
        let (from, to) = if player == Some(b.subject) {
            (&tags[b.lord], &tags[b.subject])
        } else {
            (&tags[b.subject], &tags[b.lord])
        };
        let p = proposal(&worth.rules, from, to, m);
        let gains = |t: &str| crate::treaty_table::account(world, cat, &p, t).total > Fixed::ZERO;
        let to_player = player.is_some_and(|i| i == b.subject || i == b.lord);
        if gains(from) && (to_player || gains(to)) {
            out.push(Offer {
                from: from.clone(),
                to: to.clone(),
                proposal: p,
                to_player,
            });
        }
    }
    out
}

/// The January step (`Switches::tariff_offers`), after the table's month ended the agreements
/// whose term ran out: a preference that ends may be signed again the same month.
pub struct TariffOffers {
    pub setup: Arc<OfferSetup>,
}

impl System<GameWorld> for TariffOffers {
    type Changes = Vec<Offer>;

    fn name(&self) -> &'static str {
        "tariff_offers"
    }

    fn cadence(&self) -> Cadence {
        Cadence::Monthly { day: 7 }
    }

    fn access(&self) -> Access {
        Access::new()
            .read(crate::econ::week::ECON)
            .read(crate::polity::POLITY)
            .read(crate::war::state::WAR)
            .read(crate::treaty_system::TREATIES)
            .read(crate::borders::op::BORDERS)
            .write(crate::treaty_system::TREATIES)
            .write(crate::econ::week::ECON)
            .write(crate::borders::op::BORDERS)
    }

    fn compute(&self, ctx: &TickCtx, world: &GameWorld) -> Self::Changes {
        if ctx.date.month != 1 {
            return Vec::new();
        }
        offers(&self.setup, world)
    }

    fn apply(&self, ctx: &TickCtx, changes: Self::Changes, world: &mut GameWorld) {
        for o in changes {
            let cat = &self.setup.clauses;
            if let Some(id) =
                crate::treaty_table::put(world, cat, &o.from, &o.to, o.proposal, ctx.date)
                && !o.to_player
            {
                crate::treaty_table::sign_now(world, &self.setup.clauses, id, ctx.date);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> PreferenceRules {
        PreferenceRules {
            tariff_from: 100,
            margin_share: 500,
            margin_from: 30,
            term_years: 5,
            notice_years: 1,
            export_worth: 300,
            home_worth: 300,
        }
    }

    #[test]
    fn the_margin_is_half_the_lower_tariff_in_whole_points() {
        let r = rules();
        assert_eq!(margin(&r, milli(250), milli(250)), Some(milli(120)));
        assert_eq!(margin(&r, milli(250), milli(100)), Some(milli(50)));
        // Free trade on one side: a point is a treaty with nothing in it.
        assert_eq!(margin(&r, milli(250), milli(20)), None);
        assert_eq!(margin(&r, milli(250), milli(60)), Some(milli(30)));
        // Low tariffs on both: nothing to offer.
        assert_eq!(margin(&r, milli(90), milli(90)), None);
    }

    #[test]
    fn a_cut_sells_more_and_takes_the_place_of_home_and_others() {
        let v = Fixed::from_int;
        let s = shift(v(1000), v(4000), v(6000), (milli(250), milli(130)), 5);
        // (1.25 / 1.13)^5 = 1.656; the share of a tenth holds it a little under that.
        assert!(s.more > v(540) && s.more < v(570), "{s:?}");
        // Two thirds of the rest of the market was home's.
        let home = s.from_home / s.more;
        assert!(home > milli(660) && home < milli(670), "{home}");
        // Less is collected: the tariff fell and the goods of others left.
        assert!(s.duties > Fixed::ZERO);
        // No cut, no buyer or no trade: nothing.
        let same = (milli(250), milli(250));
        assert_eq!(shift(v(1000), v(4000), v(6000), same, 5), Shift::default());
        let cut = (milli(250), milli(130));
        assert_eq!(shift(v(0), v(4000), v(6000), cut, 5), Shift::default());
    }

    #[test]
    fn who_buys_it_all_from_one_seller_buys_no_more_from_it() {
        let v = Fixed::from_int;
        let s = shift(v(1000), v(1000), v(0), (milli(250), milli(130)), 5);
        assert_eq!((s.more, s.from_home), (Fixed::ZERO, Fixed::ZERO));
    }
}
