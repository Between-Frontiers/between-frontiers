//! The player's house (`bf_sim::house`, switch `laws_need_votes`) as the Laws and the Government
//! folders read it: who sits with the government, how each group votes each law, what can be
//! promised to it and what is owed.

use bf_sim::bills::BillsSetup;
use bf_sim::game::GameWorld;
use bf_sim::governing::GoverningSetup;
use bf_sim::house::{Concession, Grudge, HouseSetup, No, Promise, Side};
use bf_sim::politics::Politics;
use laplace_schelling::calendar::Date;

/// What a group outside the government says when asked in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Join {
    /// It enters, at this price; `None` for nothing.
    At(Option<Concession>),
    Not(No),
}

/// The bill on its way and what each group may be promised for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deals {
    pub law: u16,
    /// By interest group.
    pub of: Vec<Result<Vec<Concession>, No>>,
}

/// The house of the player's country on one day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chamber {
    /// Those who govern, partners included.
    pub seated: Vec<u16>,
    pub partners: Vec<u16>,
    /// The part of the house with the government, per mille.
    pub share: i32,
    /// The share is the one of the seats of 1925, from a source.
    pub sourced: bool,
    /// By law with a term, how each group votes it.
    pub votes: Vec<(u16, Vec<Side>)>,
    pub deals: Option<Deals>,
    /// By interest group; `None` for one in the government.
    pub joins: Vec<Option<Join>>,
    pub promises: Vec<Promise>,
    pub grudges: Vec<Grudge>,
    /// Promises the country may have at a time.
    pub most: usize,
}

impl Chamber {
    /// `None` where no house votes the laws.
    pub fn read(
        world: &GameWorld,
        p: &Politics,
        (bills, governing): (&BillsSetup, &GoverningSetup),
        c: usize,
        date: Date,
    ) -> Option<Self> {
        let h = bills.house.as_ref()?;
        let state = &world.house;
        let house = state
            .of(c)
            .filter(|_| HouseSetup::holds(governing, world, c))?;
        let benches = h.benches(world, state, c);
        let kin = h.kinship(bills, p, world, state, c);
        let groups = p.interest_groups.len();
        let votes = (0..p.laws.len())
            .filter(|&l| {
                let now = world.politics.law_in_force(c, p.laws[l].group.into());
                now.is_some_and(|x| usize::from(x) != l)
                    && bills.takes_time(p, &world.politics, &world.governing, c, l)
            })
            .map(|l| {
                let given = HouseSetup::given(state, c, l);
                let calm = (false, 0);
                (
                    l as u16,
                    h.vote(bills, p, world, state, c, l, calm, &given).1,
                )
            })
            .collect();
        let deals = world.bills.of(c).map(|b| {
            let law = usize::from(b.law);
            let of = (0..groups).map(|g| {
                h.may_offer(p, world, state, c, g, law)?;
                let about = (c, g, Some(law));
                Ok(h.offers(bills, p, world, state, &kin, about, date))
            });
            Deals {
                law: b.law,
                of: of.collect(),
            }
        });
        let join = |g: usize| {
            if benches.seated.contains(&(g as u16)) {
                return None;
            }
            Some(match h.may_join(world, state, &kin, c, g) {
                Ok(()) => Join::At(h.price(bills, p, world, state, &kin, (c, g), date)),
                Err(no) => Join::Not(no),
            })
        };
        let joins = (0..groups).map(join).collect();
        let mine = |x: u16| usize::from(x) == c;
        Some(Self {
            partners: house.partners.clone(),
            share: benches.share(),
            sourced: house.seats.is_some(),
            seated: benches.seated,
            votes,
            deals,
            joins,
            promises: state.promises(c).cloned().collect(),
            grudges: (state.grudges.iter())
                .filter(|x| mine(x.country))
                .cloned()
                .collect(),
            most: h.file.concession.by_country.into(),
        })
    }

    /// How each group votes `law`.
    pub fn sides(&self, law: usize) -> Option<&[Side]> {
        let mut all = self.votes.iter();
        all.find(|(l, _)| usize::from(*l) == law)
            .map(|(_, s)| s.as_slice())
    }

    /// What was offered to `group` for the bill `law`.
    pub fn offered(&self, law: usize, group: usize) -> Option<&Promise> {
        (self.promises.iter())
            .find(|x| usize::from(x.group) == group && x.bill.map(usize::from) == Some(law))
    }

    /// What binds the government to `group`.
    pub fn owed(&self, group: usize) -> impl Iterator<Item = &Promise> {
        (self.promises.iter()).filter(move |x| usize::from(x.group) == group && x.bill.is_none())
    }

    pub fn grudge(&self, group: usize) -> Option<&Grudge> {
        (self.grudges.iter()).find(|x| usize::from(x.group) == group)
    }

    pub fn is_partner(&self, group: usize) -> bool {
        self.partners.iter().any(|&g| usize::from(g) == group)
    }
}
