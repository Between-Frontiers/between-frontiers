//! Clauses that would change nothing between the parties today (docs/treaties.pt-BR.md, "Cláusula
//! que não muda nada"): a tariff clause under a customs union, one that does not lower the tariff
//! in force, a promise an agreement in force already makes for as long. They do not come to the
//! table, whoever proposes: the player's proposal is refused with the reason, the AI's goes
//! without them. Agreements already signed stay as they are.
//!
//! Between two countries at war only what the proposal says twice counts: the peace writes its
//! terms anew.

use laplace_schelling::Fixed;

use crate::borders::Why;
use crate::game::GameWorld;
use crate::preference::{tags_of, term_of, this_year};
use crate::scenario::Tag;
use crate::treaty::{
    Agreement, Clause, ClauseCatalogue, ClauseKind, Proposal, Side, SupplyMode, TariffTerm,
    side_members,
};

/// Why a clause changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    /// A customs union already took the tariff to zero: that of an agreement in force, or
    /// (`None`) of the same proposal.
    Union { agreement: Option<u32> },
    /// The tariff in force, a fraction, is not above what the clause would leave.
    Tariff { today: Fixed },
    /// Agreement `agreement` already says it, until the year `ends` (`None`: with no end), and the
    /// clause would not outlast it.
    InForce { agreement: u32, ends: Option<i32> },
    /// Another clause of the proposal already says it.
    Twice,
}

impl Empty {
    /// The agreement that already does what the clause would.
    pub fn agreement(self) -> Option<u32> {
        match self {
            Empty::Union { agreement } => agreement,
            Empty::InForce { agreement, .. } => Some(agreement),
            Empty::Tariff { .. } | Empty::Twice => None,
        }
    }

    /// The reason a proposal is refused for its clause `clause`.
    pub fn why(self, clause: usize) -> Why {
        match self {
            Empty::Union { .. } => Why::UnionHolds { clause },
            Empty::Tariff { .. } => Why::TariffAsLow { clause },
            Empty::InForce { .. } | Empty::Twice => Why::AlreadyAgreed { clause },
        }
    }
}

/// The year a clause of `a` ends: the sooner of its own end and the agreement's.
fn ends(a: &Agreement, c: &Clause) -> Option<i32> {
    let whole = a.term_years.map(|t| a.signed + i32::from(t));
    let own = c.until.as_deref().and_then(|u| u.get(..4)?.parse().ok());
    match (whole, own) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, y) => x.or(y),
    }
}

/// The clauses whose second copy adds nothing. The one-off ones act again, two tributes are paid
/// twice, two margins of tariff add up, and two equal supply contracts send twice as much.
fn repeats(kind: &ClauseKind, cat: &ClauseCatalogue) -> bool {
    !matches!(
        kind,
        ClauseKind::Tribute { .. }
            | ClauseKind::TariffPreference { .. }
            | ClauseKind::Supply {
                mode: SupplyMode::Firm,
                ..
            }
    ) && cat.get(kind.key()).is_some_and(|d| !d.once)
}

/// Whether a clause of these binds both ways whoever gives it.
fn mutual(kind: &ClauseKind) -> bool {
    matches!(kind, ClauseKind::CustomsUnion | ClauseKind::MonetaryUnion)
}

/// Whether `p` makes a customs union of the two.
fn union_in(p: &Proposal, (a, b): (&str, &str)) -> bool {
    p.clauses.iter().any(|c| {
        let covers = |x: &str, y: &str| {
            side_members(&c.giver, p).contains(&x) && side_members(&c.receiver, p).contains(&y)
        };
        c.kind == ClauseKind::CustomsUnion && (covers(a, b) || covers(b, a))
    })
}

/// Whether a clause of these only lowers a tariff, which a union takes to zero.
fn lowers(kind: &ClauseKind) -> bool {
    term_of(kind).is_some_and(|t| t != TariffTerm::Union)
}

/// The customs union between `a` and `b` that leaves a clause `kind` between them without effect:
/// that of an agreement in force, or the one proposal `with` would make ([`Empty::Union`]).
/// `None`: no union covers it. A union is covered only by one in force. The table, the account
/// and the screens all ask here. Nothing is written in the agreements: when the union ends, what
/// it covered counts again.
pub fn covered_by_union(
    world: &GameWorld,
    with: Option<&Proposal>,
    kind: &ClauseKind,
    (a, b): (&str, &str),
) -> Option<Empty> {
    let lowers = lowers(kind);
    if !lowers && *kind != ClauseKind::CustomsUnion {
        return None;
    }
    if let Some((id, _)) = held(world, &this_year(world), (a, b), is_union).next() {
        let agreement = Some(id);
        return Some(Empty::Union { agreement });
    }
    let here = lowers && with.is_some_and(|p| union_in(p, (a, b)));
    here.then_some(Empty::Union { agreement: None })
}

fn is_union(kind: &ClauseKind) -> bool {
    *kind == ClauseKind::CustomsUnion
}

/// Takes out of `p` the tariff clauses that a customs union of `p` itself covers between every two
/// they bind, and says how many went.
pub fn drop_covered(p: &mut Proposal) -> usize {
    let covered = |c: &Clause| {
        lowers(&c.kind)
            && side_members(&c.giver, p).into_iter().all(|g| {
                let mut to = side_members(&c.receiver, p).into_iter();
                to.all(|r| g == r || union_in(p, (g, r)))
            })
    };
    let out: Vec<usize> = (0..p.clauses.len())
        .filter(|&ci| covered(&p.clauses[ci]))
        .collect();
    for ci in out.iter().rev() {
        p.clauses.remove(*ci);
    }
    out.len()
}

/// The agreements in force on `today` with a clause `like` that `g` gives `r`, each with its end.
fn held<'b>(
    world: &'b GameWorld,
    today: &'b str,
    (g, r): (&'b str, &'b str),
    like: impl Fn(&ClauseKind) -> bool + 'b,
) -> impl Iterator<Item = (u32, Option<i32>)> + 'b {
    let treaties = &world.treaties;
    treaties.agreements.iter().flat_map(move |a| {
        let found: Vec<_> = a
            .kept
            .iter()
            .filter(|c| like(&c.kind) && c.until.as_deref().is_none_or(|u| u > today))
            .filter(|c| {
                let gives = |x: &str, y: &str| {
                    a.side(&c.giver).contains(&x) && a.side(&c.receiver).contains(&y)
                };
                gives(g, r) || (mutual(&c.kind) && gives(r, g))
            })
            .filter(|_| !treaties.broken_between(a.id, g, r))
            .map(|c| (a.id, ends(a, c)))
            .collect();
        found
    })
}

struct Reader<'a> {
    world: &'a GameWorld,
    cat: &'a ClauseCatalogue,
    tags: Vec<Tag>,
    today: String,
    year: i32,
}

impl<'a> Reader<'a> {
    fn new(world: &'a GameWorld, cat: &'a ClauseCatalogue) -> Self {
        let today = this_year(world);
        Self {
            world,
            cat,
            tags: tags_of(world),
            year: year(world),
            today,
        }
    }

    fn at(&self, t: &str) -> Option<usize> {
        self.tags.iter().position(|x| x == t)
    }

    fn at_war(&self, a: &str, b: &str) -> bool {
        let (Some(a), Some(b)) = (self.at(a), self.at(b)) else {
            return false;
        };
        self.world.war.conflicts.at_war(a as u16, b as u16)
    }

    fn held<'b>(
        &'b self,
        pair: (&'b str, &'b str),
        like: impl Fn(&ClauseKind) -> bool + 'b,
    ) -> impl Iterator<Item = (u32, Option<i32>)> + 'b {
        held(self.world, &self.today, pair, like)
    }

    /// The longest agreement in force that already makes `kind` between `pair`, and whether a
    /// clause that ends in `until` outlasts it: it would extend it.
    fn in_force(
        &self,
        pair: (&str, &str),
        kind: &ClauseKind,
        until: Option<i32>,
    ) -> Option<(Empty, bool)> {
        let (agreement, ends) = self
            .held(pair, |k| k == kind)
            .max_by_key(|(id, ends)| (ends.unwrap_or(i32::MAX), std::cmp::Reverse(*id)))?;
        let outlasts = until.unwrap_or(i32::MAX) > ends.unwrap_or(i32::MAX);
        Some((Empty::InForce { agreement, ends }, outlasts))
    }

    /// Why clause `ci` of `p` changes nothing in what `g` gives `r`; `None`: it changes something.
    fn between(&self, p: &Proposal, ci: usize, (g, r): (&str, &str)) -> Option<Empty> {
        let c = &p.clauses[ci];
        if self.at_war(g, r) {
            let here = self.cat.tariffs_live && lowers(&c.kind) && union_in(p, (g, r));
            return here.then_some(Empty::Union { agreement: None });
        }
        let own = c.until.as_deref().and_then(|u| u.get(..4)?.parse().ok());
        let term = p.term_years.map(|t| self.year + i32::from(t));
        let until = match (own, term) {
            (Some(x), Some(y)) => Some(i32::min(x, y)),
            (x, y) => x.or(y),
        };
        let repeats = repeats(&c.kind, self.cat);
        let held = repeats.then(|| self.in_force((g, r), &c.kind, until));
        let held = held.flatten();
        let tariff = term_of(&c.kind).filter(|_| lowers(&c.kind));
        let tariff = tariff.filter(|_| self.cat.tariffs_live);
        if tariff.is_some()
            && let Some(union) = covered_by_union(self.world, Some(p), &c.kind, (g, r))
        {
            return Some(union);
        }
        match held {
            Some((e, false)) => return Some(e),
            // The same promise for longer: it extends the one in force.
            Some((_, true)) => return None,
            None => {}
        }
        if let (Some(rule), Some(worth), Some(gi), Some(ri)) =
            (tariff, &self.cat.trade_worth, self.at(g), self.at(r))
        {
            let treaties = &self.world.treaties;
            let links = treaties.tariff_relations(&self.tags, &self.today);
            let today = worth.tariff(self.world, &links, gi, ri);
            if rule.apply(today) >= today {
                return Some(Empty::Tariff { today });
            }
        }
        if !repeats {
            return None;
        }
        let before = p.clauses[..ci].iter().any(|b| {
            let gives = |x: &str, y: &str| {
                side_members(&b.giver, p).contains(&x) && side_members(&b.receiver, p).contains(&y)
            };
            b.kind == c.kind && (gives(g, r) || (mutual(&c.kind) && gives(r, g)))
        });
        before.then_some(Empty::Twice)
    }

    /// Why clause `ci` of `p` changes nothing between any two it binds.
    fn clause(&self, p: &Proposal, ci: usize) -> Option<Empty> {
        let c = &p.clauses[ci];
        let mut found: Option<Empty> = None;
        for g in side_members(&c.giver, p) {
            for r in side_members(&c.receiver, p) {
                if g == r {
                    continue;
                }
                let e = self.between(p, ci, (g, r))?;
                found = Some(match (found, e) {
                    // Of two tariffs, the higher one: the clause lowers neither.
                    (Some(Empty::Tariff { today: x }), Empty::Tariff { today: y }) => {
                        Empty::Tariff { today: x.max(y) }
                    }
                    (Some(first), _) => first,
                    (None, e) => e,
                });
            }
        }
        found
    }
}

/// The year an agreement signed now would count its term from.
pub fn year(world: &GameWorld) -> i32 {
    this_year(world)[..4].parse().unwrap_or(1925)
}

/// The clauses of `p` that would change nothing, by their place in it.
pub fn empty(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal) -> Vec<(usize, Empty)> {
    let read = Reader::new(world, cat);
    (0..p.clauses.len())
        .filter_map(|ci| Some((ci, read.clause(p, ci)?)))
        .collect()
}

/// `p` without the clauses that would change nothing; the reason of the first when none is left.
pub fn strip(world: &GameWorld, cat: &ClauseCatalogue, mut p: Proposal) -> Result<Proposal, Why> {
    let out = empty(world, cat, &p);
    let Some((first, why)) = out.first() else {
        return Ok(p);
    };
    if out.len() == p.clauses.len() {
        return Err(why.why(*first));
    }
    for (ci, _) in out.iter().rev() {
        p.clauses.remove(*ci);
    }
    Ok(p)
}

/// The tariff agreements in force that a customs union signed by clause `ci` of `p` leaves without
/// effect while it lasts, by their ids.
pub fn stilled(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal) -> Vec<(usize, Vec<u32>)> {
    let read = Reader::new(world, cat);
    let mut out = Vec::new();
    for (ci, c) in p.clauses.iter().enumerate() {
        if c.kind != ClauseKind::CustomsUnion || !cat.tariffs_live {
            continue;
        }
        let mut ids = Vec::new();
        for g in side_members(&c.giver, p) {
            for r in side_members(&c.receiver, p) {
                for pair in [(g, r), (r, g)] {
                    ids.extend(read.held(pair, lowers).map(|(id, _)| id));
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        if !ids.is_empty() {
            out.push((ci, ids));
        }
    }
    out
}

/// The clauses that, added to `p` by either side with no end, would change nothing, whatever their
/// figures: what the table has no reason to offer.
pub fn shut(world: &GameWorld, cat: &ClauseCatalogue, p: &Proposal) -> Vec<(&'static str, Empty)> {
    let read = Reader::new(world, cat);
    let mut p = p.clone();
    p.term_years = None;
    let ci = p.clauses.len();
    [
        ClauseKind::NonAggression,
        ClauseKind::Defence,
        ClauseKind::BorderGuarantee,
        ClauseKind::Neutrality,
        ClauseKind::MilitaryCooperation,
        ClauseKind::Recognition { border: true },
        ClauseKind::CustomsUnion,
        ClauseKind::TariffPreference { margin: Fixed::ONE },
        ClauseKind::TariffCap {
            rate: Some(Fixed::ZERO),
        },
    ]
    .into_iter()
    .filter_map(|kind| {
        let key = kind.key();
        p.clauses.truncate(ci);
        p.clauses.push(Clause {
            kind,
            giver: Side::All,
            receiver: Side::All,
            until: None,
            note: None,
        });
        match read.clause(&p, ci)? {
            // It is on the table already: its own line says so.
            Empty::Twice => None,
            e => Some((key, e)),
        }
    })
    .collect()
}
