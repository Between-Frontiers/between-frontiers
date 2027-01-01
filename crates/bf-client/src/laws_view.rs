//! What the laws screen reads: the laws a country holds, the clout of its interest groups, its
//! legitimacy and movements, and how each interest group weighs each law, effect by effect. A
//! thin layer over `bf_sim::politics` and `bf_sim::polity`, so that the screen never touches the
//! simulation's types.
//!
//! Two sources: the catalogue (`data/politics/*.ron`, with the scenario's legal sources), read
//! once from disk, and the player's politics as the simulation holds them ([`Live`]), copied
//! into each snapshot.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use bf_sim::bills::{Bill, BillsSetup, Reading as TermReading, Rest};
use bf_sim::decrees::{Decree, DecreesSetup, Shut, Terms as DecreeTerms};
use bf_sim::game::{GameCommand, GameWorld, Rules};
use bf_sim::governing::GoverningSetup;
use bf_sim::politics::{
    Bound, CATEGORIES, Combine, EFFECTS, GoalRef, InterestGroupsFile, LawsFile, LawsInForce,
    Measure, MovementsFile, Politics, ScenarioLawsFile, Scope,
};
use bf_sim::polity::{self, Enactor, LawChangeRecord, MovementState, PoliticsState, TaxContext};
use bf_sim::research::TechTree;
use bf_sim::rollout::Reading as HoldReading;
use bf_sim::scenario::CountriesFile;
use laplace_schelling::calendar::Date;

use crate::governing_view::{self, Board};
use crate::house_view::Chamber;

/// The player's politics, copied out of the world for the interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub tag: String,
    /// Law in force per law group (`None`: a colonial group the country does not hold).
    pub laws: Vec<Option<u16>>,
    /// Political weight of each interest group, per mille.
    pub clout: Vec<u16>,
    /// Consent to the laws in force, per mille.
    pub legitimacy: u16,
    /// The seated head of government, who adds to the legitimacy (`characters`, [`Live::on`]).
    pub head: Option<String>,
    /// What the monuments add to the legitimacy, per mille ([`Live::on`]).
    pub monuments: i32,
    /// Movements with any support: (movement kind, state).
    pub movements: Vec<(u16, MovementState)>,
    /// Laws asked for and not yet enacted.
    pub pending: Vec<u16>,
    /// Law changes of the campaign, oldest first.
    pub changes: Vec<LawChangeRecord>,
    /// Laws the country lacks the technology to enter, with the technology's key and the i18n
    /// key of the stage asked for (`law_needs_tech`, [`Live::locks`]).
    pub locked: Vec<(u16, String, &'static str)>,
    /// The laws that take time (`law_takes_time`, [`Live::terms`]); `None` with the switch off.
    pub bills: Option<Bills>,
    /// The house that votes them (`laws_need_votes`, [`Live::terms`]); `None` where there is none.
    pub house: Option<Chamber>,
    /// Ruling by decree (`rule_by_decree`, [`Live::by_decree`]); `None` with the switch off.
    pub decrees: Option<Decrees>,
    /// How each law takes hold (`laws_take_hold`, [`Live::held`]); `None` with the switch off.
    pub holding: Option<Arc<Holding>>,
    /// The tax the budget asks for and each class's income: a ceiling above what is asked for
    /// moves nobody. `None` before the simulation measured them.
    pub taxes: Option<TaxContext>,
    /// What the Government folder shows ([`Live::board`]).
    pub board: Option<Board>,
}

/// How the laws of the player's country that take hold little by little do. Each reading walks up
/// to a century month by month, so it is read when a month turned or a law changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holding {
    tag: String,
    /// Year, month, and whether its first day, when the laws move, is over.
    turn: (i32, u8, bool),
    laws: Vec<Option<u16>>,
    pub readings: Vec<HoldReading>,
}

impl Holding {
    /// `last` while nothing moved; `None` with the switch off or without a player.
    pub fn read(
        world: &GameWorld,
        rules: Option<&Rules>,
        tag: Option<&str>,
        date: Date,
        last: Option<&Arc<Self>>,
    ) -> Option<Arc<Self>> {
        let r = rules?;
        let (rollout, politics) = (r.rollout.as_deref()?, r.politics.as_deref()?);
        let tag = tag?;
        let c = world.countries.iter().position(|(_, c)| c.tag == tag)?;
        if c >= world.politics.laws.len() {
            return None;
        }
        let turn = (date.year, date.month, date.day > 1);
        let laws = world.politics.laws_in_force(c);
        if let Some(l) = last
            && (l.turn, l.tag.as_str()) == (turn, tag)
            && l.laws == laws
        {
            return Some(Arc::clone(l));
        }
        let of = |l| rollout.read(politics, world, c, l as u16, Scope::Metropole);
        Some(Arc::new(Self {
            tag: tag.to_owned(),
            turn,
            laws: laws.to_vec(),
            readings: (0..politics.laws.len()).filter_map(of).collect(),
        }))
    }
}

/// The country's bill and what each law would meet if it were proposed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bills {
    /// By law, those that wait for a term.
    pub terms: Vec<(u16, TermReading)>,
    pub open: Option<Bill>,
    /// The laws that fell and keep their subject at rest.
    pub rests: Vec<Rest>,
}

/// The country's decree and what each law would meet if it were decreed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decrees {
    pub terms: Vec<(u16, Result<DecreeTerms, Shut>)>,
    pub standing: Option<StandingDecree>,
    /// Months to the confirmation and to the end.
    pub months: (u8, u8),
}

/// A law in force by decree and its next vote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingDecree {
    pub decree: Decree,
    pub due: Date,
    /// Whether it would survive that vote if it were today.
    pub stays: bool,
}

impl Live {
    /// The player's politics; `None` without a player or without the politics data.
    pub fn read(world: &GameWorld, tag: Option<&str>) -> Option<Self> {
        let tag = tag?;
        let c = world.countries.iter().position(|(_, c)| c.tag == tag)?;
        let p = &world.politics;
        if c >= p.laws.len() {
            return None;
        }
        Some(Self {
            tag: tag.to_owned(),
            laws: p.laws_in_force(c).to_vec(),
            clout: governing_view::whole(p.clout(c)),
            legitimacy: p.legitimacy(c),
            head: None,
            monuments: 0,
            movements: p.active_movements(c).map(|(k, m)| (k, *m)).collect(),
            pending: p.pending_laws(c).collect(),
            changes: p.law_changes(c).cloned().collect(),
            locked: Vec::new(),
            bills: None,
            house: None,
            decrees: None,
            holding: None,
            taxes: p.taxes.get(c).copied(),
            board: None,
        })
    }

    /// The same politics with the laws a technology keeps closed (`law_needs_tech`).
    #[must_use]
    pub fn locks(mut self, world: &GameWorld, politics: &Politics, tree: &TechTree) -> Self {
        let Some(c) = world.countries.iter().position(|(_, c)| c.tag == self.tag) else {
            return self;
        };
        self.locked = (0..politics.laws.len())
            .filter_map(|l| {
                let (t, stage) = politics.law_needs(&world.research, c, l)?;
                let t = usize::from(t);
                let stage = tree.stage_key(t, stage);
                Some((l as u16, tree.techs[t].key.clone(), stage))
            })
            .collect();
        self
    }

    /// The same politics with the bill of the country and the term of each law (`law_takes_time`).
    #[must_use]
    pub fn terms(
        mut self,
        world: &GameWorld,
        politics: &Politics,
        (bills, governing): (&BillsSetup, &GoverningSetup),
        date: Date,
    ) -> Self {
        let Some(c) = world.countries.iter().position(|(_, c)| c.tag == self.tag) else {
            return self;
        };
        let of = |l: usize| {
            let now = (*self.laws.get(usize::from(politics.laws[l].group))?)?;
            (usize::from(now) != l).then_some(())?;
            let r = bills.read(governing, politics, world, c, l, date)?;
            Some((l as u16, r))
        };
        let resting = |r: &&Rest| usize::from(r.country) == c && date < r.until;
        self.bills = Some(Bills {
            terms: (0..politics.laws.len()).filter_map(of).collect(),
            open: world.bills.of(c).cloned(),
            rests: world.bills.rests.iter().filter(resting).cloned().collect(),
        });
        self.house = Chamber::read(world, politics, (bills, governing), c, date);
        self
    }

    /// The same politics with what a decree of each law would meet (`rule_by_decree`).
    #[must_use]
    pub fn by_decree(
        mut self,
        world: &GameWorld,
        politics: &Politics,
        (decrees, bills, governing): (&DecreesSetup, &BillsSetup, &GoverningSetup),
        date: Date,
    ) -> Self {
        let Some(c) = world.countries.iter().position(|(_, c)| c.tag == self.tag) else {
            return self;
        };
        let of = |l: usize| {
            let r = decrees.read(bills, governing, politics, world, c, l, date)?;
            Some((l as u16, r))
        };
        let standing = world.decrees.of(c).map(|d| StandingDecree {
            due: decrees.due(d),
            stays: if d.confirmed {
                decrees.stays(bills, governing, politics, world, d, date)
            } else {
                (decrees.confirmation(politics, world, d)).is_none_or(|x| x.stands())
            },
            decree: d.clone(),
        });
        self.decrees = Some(Decrees {
            terms: (0..politics.laws.len()).filter_map(of).collect(),
            standing,
            months: (decrees.file.confirm, decrees.file.ends),
        });
        self
    }

    /// The same politics with how its laws take hold (`laws_take_hold`).
    #[must_use]
    pub fn held(mut self, holding: Option<Arc<Holding>>) -> Self {
        self.holding = holding;
        self
    }

    /// The same politics with what added to the legitimacy when it was measured, on 1 January of
    /// the year of `date`: a head who came since, or a monument finished since, adds from the next.
    #[must_use]
    pub fn on(mut self, world: &GameWorld, date: Date) -> Self {
        let c = world.countries.iter().position(|(_, c)| c.tag == self.tag);
        self.head = governing_view::january_head(world, &self.tag, date.year)
            .and_then(|i| crate::characters_view::name_of(i as u32));
        self.monuments = c.map_or(0, |c| {
            governing_view::january_monuments(world, c, date.year)
        });
        self
    }

    /// The same politics with the government behind them ([`Board`]).
    #[must_use]
    pub fn board(mut self, world: &GameWorld, rules: &Rules, date: Date) -> Self {
        self.board = Board::read(world, rules, &self.tag, date);
        self
    }
}

/// One effect a law declares, per mille.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectValue {
    pub effect: usize,
    pub value: i32,
}

/// An effect whose combined value changes if a law replaces the one in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectChange {
    pub effect: usize,
    pub from: i32,
    pub to: i32,
}

/// One term of a stance: the group's weight on an effect times how far the effect moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Term {
    pub effect: usize,
    /// −3 to 3; 0 when the term is not a weight times a change.
    pub weight: i8,
    /// Per mille: the change of the combined effect for a law not in force, the law's distance
    /// from neutral for the law in force.
    pub delta: i32,
    /// `weight × delta`.
    pub value: i64,
}

/// How one interest group stands on a law.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stance {
    pub group: usize,
    /// Political weight, per mille; `None` before the simulation measured it.
    pub clout: Option<u16>,
    /// Sum of the terms.
    pub total: i64,
    /// True for the law in force: the stance is against no law at all, not a change.
    pub in_force: bool,
    pub terms: Vec<Term>,
}

/// Clout on each side of a change (who gains, who loses), per mille of the country's political weight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Balance {
    pub for_: u32,
    pub against: u32,
    pub indifferent: u32,
}

/// Why a law cannot be proposed now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocked<'a> {
    InForce,
    /// A colonial law for a country without colonies.
    NotHeld,
    /// Already asked for.
    Pending,
    /// On its way to the vote.
    Underway,
    /// Another law is: one at a time.
    Busy(usize),
    /// A law of the group fell, and nobody brings the subject back before this day.
    Resting(Date),
    /// The country lacks a technology (its key) at the stage the law asks for.
    NeedsTech(&'a str, &'static str),
}

/// The politics catalogue and the scenario's laws, read once from `data/`.
pub struct Catalogue {
    politics: Arc<Politics>,
    in_force: LawsInForce,
    /// Country tags in the order of `in_force`, with each country's legal source.
    countries: Vec<(String, String)>,
}

impl Catalogue {
    /// Reads `data/politics/*.ron` and `data/scenario/<scenario>/{countries,laws}.ron`.
    pub fn load(data_dir: &Path, scenario: &str) -> Result<Self, String> {
        fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
        }
        let politics = data_dir.join("politics");
        // The catalogue the game runs with: the switches leave groups and movements out
        // (`politics::switched_catalogue`), as when the game's data load.
        let switches = bf_sim::data::GameData::switches_in(data_dir)?;
        let mut laws = read::<LawsFile>(&politics.join("laws.ron"))?;
        let mut movements = read::<MovementsFile>(&politics.join("movements.ron"))?;
        bf_sim::politics::switched_catalogue(
            &mut laws,
            &mut movements,
            switches.banking_law,
            switches.unemployment_law_apart,
            switches.anti_war,
            switches.regime_contrast,
            switches.cause_full_mark,
        );
        let politics = Politics::build(
            &laws,
            &read::<InterestGroupsFile>(&politics.join("interest_groups.ron"))?,
            &movements,
        )
        .map_err(|e| e.to_string())?;
        let scenario = data_dir.join("scenario").join(scenario);
        let countries: CountriesFile = read(&scenario.join("countries.ron"))?;
        let laws: ScenarioLawsFile = read(&scenario.join("laws.ron"))?;
        let in_force = politics
            .resolve(&laws, &countries.countries)
            .map_err(|e| e.to_string())?;
        let countries = countries
            .countries
            .iter()
            .map(|c| {
                let source = laws
                    .countries
                    .iter()
                    .find(|l| l.tag == c.tag)
                    .map(|l| l.source.clone())
                    .unwrap_or_default();
                (c.tag.clone(), source)
            })
            .collect();
        Ok(Self {
            politics: Arc::new(politics),
            in_force,
            countries,
        })
    }

    /// The game's catalogue, read on first use from the game's `data/` folder; `None` when the
    /// files are missing or do not check.
    pub fn shared() -> Option<&'static Catalogue> {
        static CATALOGUE: OnceLock<Option<Catalogue>> = OnceLock::new();
        CATALOGUE
            .get_or_init(|| Catalogue::load(&crate::paths::Paths::discover().data, "1925").ok())
            .as_ref()
    }

    /// The key of a law by its index, the name of its messages (`law-<key>`).
    pub fn law_name_key(&self, law: u16) -> Option<&str> {
        (self.politics.laws.get(usize::from(law))).map(|l| l.key.as_str())
    }

    /// One country's laws: the simulation's when `live` is that country's, else the scenario's.
    pub fn country(&self, tag: &str, live: Option<&Live>) -> Option<LawsView> {
        let index = self.countries.iter().position(|(t, _)| t == tag)?;
        let live = live.filter(|l| l.tag == tag && l.laws.len() == self.politics.groups.len());
        let in_force = match live {
            Some(l) => l.laws.clone(),
            None => self.in_force.laws.get(index)?.clone(),
        };
        Some(LawsView {
            politics: Arc::clone(&self.politics),
            tag: tag.to_owned(),
            in_force,
            live: live.cloned(),
            source: Some(self.countries[index].1.clone()).filter(|s| !s.is_empty()),
            sent: Vec::new(),
        })
    }
}

/// The laws of one country, as the laws screen reads them.
pub struct LawsView {
    politics: Arc<Politics>,
    pub tag: String,
    /// Law in force per law group; `None` for a group the country does not hold.
    in_force: Vec<Option<u16>>,
    /// What the simulation holds; `None` outside a campaign with politics.
    live: Option<Live>,
    /// The acts and constitutions behind the laws in force on the start date.
    pub source: Option<String>,
    /// Laws the interface asked for that the snapshot does not show yet.
    sent: Vec<usize>,
}

impl LawsView {
    /// Counts `laws` as pending: commands sent that the simulation has not taken in yet.
    pub fn with_sent(mut self, laws: impl IntoIterator<Item = usize>) -> Self {
        self.sent.extend(laws);
        self
    }

    pub fn politics(&self) -> &Politics {
        &self.politics
    }

    pub fn group_count(&self) -> usize {
        self.politics.groups.len()
    }

    pub fn interest_group_count(&self) -> usize {
        self.politics.interest_groups.len()
    }

    /// Law groups by category, in display order.
    pub fn categories(&self) -> Vec<(&'static str, Vec<usize>)> {
        CATEGORIES
            .iter()
            .enumerate()
            .map(|(c, key)| {
                let groups = self
                    .politics
                    .groups
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| usize::from(g.category) == c)
                    .map(|(i, _)| i)
                    .collect();
                (*key, groups)
            })
            .collect()
    }

    pub fn group_key(&self, group: usize) -> &str {
        &self.politics.groups[group].key
    }

    /// The area a group belongs to.
    pub fn category_of(&self, group: usize) -> &'static str {
        CATEGORIES[usize::from(self.politics.groups[group].category)]
    }

    pub fn law_key(&self, law: usize) -> &str {
        &self.politics.laws[law].key
    }

    pub fn interest_group_key(&self, group: usize) -> &str {
        &self.politics.interest_groups[group].key
    }

    pub fn movement_key(&self, kind: usize) -> &str {
        &self.politics.movements[kind].key
    }

    /// Political weight of the armed forces, per mille; `None` before it was measured.
    pub fn military_clout(&self) -> Option<u16> {
        let groups = &self.politics.interest_groups;
        self.clout(groups.iter().position(|g| g.key == "military")?)
    }

    /// Support of the movement that wants the lost lands back, per mille; `None` when the
    /// campaign has no such movement.
    pub fn revisionism(&self) -> Option<u16> {
        let live = self.live.as_ref()?;
        let movements = &self.politics.movements;
        let kind = movements.iter().position(|k| k.key == "revisionism")?;
        let mut all = live.movements.iter();
        let support = all.find(|(k, _)| usize::from(*k) == kind);
        Some(support.map_or(0, |(_, m)| m.support))
    }

    /// The movement that asks for the law `law` when `indicator` passes a bound: its kind, that
    /// bound and its support, per mille. `None` when the catalogue has none or outside a campaign.
    pub fn movement_for(&self, law: &str, indicator: usize) -> Option<(usize, i32, u16)> {
        let live = self.live.as_ref()?;
        let asks =
            |g: &GoalRef| matches!(g, GoalRef::Law(l) if self.law_key(usize::from(*l)) == law);
        let kind = self.politics.movements.iter().position(|k| asks(&k.goal))?;
        let bound = self.politics.movements[kind]
            .cause
            .iter()
            .find_map(|c| match c {
                (Measure::Indicator(i), Bound::AtLeast(b)) if usize::from(*i) == indicator => {
                    Some(*b)
                }
                _ => None,
            })?;
        let mut all = live.movements.iter();
        let support = all.find(|(k, _)| usize::from(*k) == kind);
        Some((kind, bound, support.map_or(0, |(_, m)| m.support)))
    }

    /// The law a kind of movement asks for; `None` for those that want something else (peace,
    /// independence, the lost lands).
    pub fn asked_by(&self, kind: usize) -> Option<usize> {
        match self.politics.movements[kind].goal {
            GoalRef::Law(l) => Some(usize::from(l)),
            _ => None,
        }
    }

    pub fn law_group(&self, law: usize) -> usize {
        usize::from(self.politics.laws[law].group)
    }

    pub fn is_targeted(&self, law: usize) -> bool {
        self.politics.laws[law].targeted
    }

    /// The laws of a group, in catalogue order.
    pub fn laws_of(&self, group: usize) -> Vec<usize> {
        self.politics.groups[group]
            .laws
            .iter()
            .map(|&l| usize::from(l))
            .collect()
    }

    pub fn in_force(&self, group: usize) -> Option<usize> {
        self.in_force.get(group).copied().flatten().map(usize::from)
    }

    pub fn live(&self) -> Option<&Live> {
        self.live.as_ref()
    }

    pub fn is_pending(&self, law: usize) -> bool {
        self.sent.contains(&law)
            || self.underway(law).is_some()
            || self
                .live
                .as_ref()
                .is_some_and(|l| l.pending.iter().any(|&p| usize::from(p) == law))
    }

    /// Law changes of the campaign in one group, newest first: (date, from, to, who).
    pub fn changes_in(&self, group: usize) -> Vec<(Date, usize, usize, Enactor)> {
        let Some(live) = &self.live else {
            return Vec::new();
        };
        live.changes
            .iter()
            .rev()
            .filter(|r| self.law_group(usize::from(r.to)) == group)
            .map(|r| (r.date, usize::from(r.from), usize::from(r.to), r.by))
            .collect()
    }

    /// Whether every law of the group is still the one of the start date.
    pub fn unchanged_since_start(&self, group: usize) -> bool {
        self.changes_in(group).is_empty()
    }

    /// Whom the law acts on: metropole, communities it targets, colonies (where there are any).
    pub fn scopes(&self, law: usize) -> Vec<Scope> {
        let mut out = Vec::new();
        if self.politics.applies(law, Scope::Metropole) {
            out.push(Scope::Metropole);
        } else if self.politics.applies(law, Scope::Targeted) {
            out.push(Scope::Targeted);
        }
        // A country without colonies has a group with no law: the colonial one.
        let colonies = self.in_force.iter().all(Option::is_some);
        if colonies && self.politics.applies(law, Scope::Colonies) {
            out.push(Scope::Colonies);
        }
        out
    }

    /// The effects a law declares, in the order of [`EFFECTS`].
    pub fn effects(&self, law: usize) -> Vec<EffectValue> {
        let mut out: Vec<EffectValue> = self.politics.laws[law]
            .effects
            .iter()
            .map(|&(e, value)| EffectValue {
                effect: usize::from(e),
                value,
            })
            .collect();
        out.sort_by_key(|e| e.effect);
        out
    }

    /// The effects that tell the laws of a group apart, with the value of each law in the order of
    /// [`Self::laws_of`], neutral where the law sets none: those that most laws set first.
    pub fn effects_apart(&self, group: usize) -> Vec<(usize, Vec<i32>)> {
        let laws = self.laws_of(group);
        let set = |e: usize| {
            let sets = |l: &&usize| {
                let mut all = self.politics.laws[**l].effects.iter();
                all.any(|(x, _)| usize::from(*x) == e)
            };
            laws.iter().filter(sets).count()
        };
        let mut out: Vec<(usize, Vec<i32>)> = (0..EFFECTS.len())
            .map(|e| {
                let of = |&l: &usize| self.politics.law_effect(l, e);
                (e, laws.iter().map(of).collect())
            })
            .filter(|(_, v): &(usize, Vec<i32>)| v.iter().any(|x| *x != v[0]))
            .collect();
        out.sort_by_key(|(e, _)| std::cmp::Reverse(set(*e)));
        out
    }

    /// Whether other laws in force move `effect` too: what a law of the group sets is not all there
    /// is of it.
    pub fn shared(&self, group: usize, effect: usize) -> bool {
        self.laws_of(group).into_iter().any(|law| {
            let mut all = self.in_force.clone();
            all[group] = Some(law as u16);
            let scope = polity::scope_of(&self.politics, law);
            self.politics.effects(&all, scope)[effect] != self.politics.law_effect(law, effect)
        })
    }

    /// A state holding only this country's laws and taxes, for the simulation's stance function.
    fn state(&self) -> PoliticsState {
        let taxes = self.live.as_ref().and_then(|l| l.taxes);
        PoliticsState {
            laws: vec![self.in_force.clone()],
            taxes: taxes.into_iter().collect(),
            ..Default::default()
        }
    }

    /// What changes, effect by effect, for the people the law falls on, if `law` replaces the
    /// law in force in its group: the combined value of each effect under the whole set of
    /// laws, as the simulation reads it. Empty for the law in force.
    pub fn changes(&self, law: usize) -> Vec<EffectChange> {
        let group = self.law_group(law);
        if self.in_force(group).is_none_or(|c| c == law) {
            return Vec::new();
        }
        let scope = polity::scope_of(&self.politics, law);
        let before = self.politics.effects(&self.in_force, scope);
        let mut proposed = self.in_force.clone();
        proposed[group] = Some(law as u16);
        let after = self.politics.effects(&proposed, scope);
        (0..EFFECTS.len())
            .filter(|&e| before[e] != after[e])
            .map(|effect| EffectChange {
                effect,
                from: before[effect],
                to: after[effect],
            })
            .collect()
    }

    /// Every interest group's stance on `law`: those that care first, each part from the group with
    /// the most clout to the one with the least, with the sums open term by term. For a law not in
    /// force it is the simulation's stance on the change (`polity::stance`), already the difference
    /// from the law in force; for the law in force, what it gives the group against no law.
    pub fn stances(&self, law: usize) -> Vec<Stance> {
        let p = &self.politics;
        let in_force = self.in_force(self.law_group(law)) == Some(law);
        let state = self.state();
        let mut out: Vec<Stance> = p
            .interest_groups
            .iter()
            .enumerate()
            .map(|(g, group)| {
                let raw: Vec<(u8, i64)> = if in_force {
                    p.terms(g, law)
                } else {
                    polity::stance(p, &state, 0, g, law).terms
                };
                let terms: Vec<Term> = raw
                    .into_iter()
                    .map(|(e, value)| {
                        let weight = group
                            .interests
                            .iter()
                            .find(|(x, _)| *x == e)
                            .map_or(0, |(_, w)| *w);
                        // A term the simulation does not build as weight × change (none
                        // today) keeps only its value: weight 0 says so.
                        let (weight, delta) = if weight != 0 && value % i64::from(weight) == 0 {
                            (weight, (value / i64::from(weight)) as i32)
                        } else {
                            (0, 0)
                        };
                        Term {
                            effect: usize::from(e),
                            weight,
                            delta,
                            value,
                        }
                    })
                    .collect();
                Stance {
                    group: g,
                    clout: self.clout(g),
                    total: terms.iter().map(|t| t.value).sum(),
                    in_force,
                    terms,
                }
            })
            .collect();
        out.sort_by_key(|s| (s.total == 0, std::cmp::Reverse(s.clout), s.group));
        out
    }

    /// The laws an interest group would gain the most from and lose the most to, in place of those
    /// in force: up to `n` of each, one by law group, with its stance.
    pub fn wants(&self, group: usize, n: usize) -> [Vec<(usize, i64)>; 2] {
        let state = self.state();
        let mut best: Vec<(usize, i64)> = Vec::new();
        let mut worst: Vec<(usize, i64)> = Vec::new();
        for g in (0..self.group_count()).filter(|&g| self.in_force(g).is_some()) {
            let stands = (self.laws_of(g).into_iter())
                .filter(|&l| self.in_force(g) != Some(l) && !self.is_targeted(l))
                .map(|l| (l, polity::stance(&self.politics, &state, 0, group, l).total));
            let stands: Vec<(usize, i64)> = stands.collect();
            best.extend(stands.iter().max_by_key(|s| (s.1, std::cmp::Reverse(s.0))));
            worst.extend(stands.iter().min_by_key(|s| *s));
        }
        best.retain(|s| s.1 > 0);
        worst.retain(|s| s.1 < 0);
        best.sort_by_key(|&(l, v)| (std::cmp::Reverse(v), l));
        worst.sort_by_key(|&(l, v)| (v, l));
        best.truncate(n);
        worst.truncate(n);
        [best, worst]
    }

    /// Political weight of an interest group, per mille; `None` before it was measured.
    pub fn clout(&self, group: usize) -> Option<u16> {
        let live = self.live.as_ref()?;
        if live.clout.iter().all(|&c| c == 0) {
            return None;
        }
        live.clout.get(group).copied()
    }

    /// How the country's political weight splits on a set of stances.
    pub fn balance(stances: &[Stance]) -> Option<Balance> {
        let mut b = Balance::default();
        for s in stances {
            let c = u32::from(s.clout?);
            match s.total.signum() {
                1 => b.for_ += c,
                -1 => b.against += c,
                _ => b.indifferent += c,
            }
        }
        Some(b)
    }

    /// The technology (its key) and the stage the country lacks to enter `law`.
    pub fn lock(&self, law: usize) -> Option<(&str, &'static str)> {
        let mut all = self.live.as_ref()?.locked.iter();
        let found = all.find(|(l, ..)| usize::from(*l) == law);
        found.map(|(_, tech, stage)| (tech.as_str(), *stage))
    }

    fn bills(&self) -> Option<&Bills> {
        self.live.as_ref()?.bills.as_ref()
    }

    /// The house that votes the laws of the country.
    pub fn house(&self) -> Option<&Chamber> {
        self.live.as_ref()?.house.as_ref()
    }

    /// The bill for `law`, on its way.
    pub fn underway(&self, law: usize) -> Option<&Bill> {
        let bill = self.bills()?.open.as_ref();
        bill.filter(|b| usize::from(b.law) == law)
    }

    /// What `law` meets on its way to a vote; `None` for one in force the next day.
    pub fn term(&self, law: usize) -> Option<&TermReading> {
        let mut all = self.bills()?.terms.iter();
        all.find(|(l, _)| usize::from(*l) == law).map(|(_, r)| r)
    }

    /// The month `law` would be voted in, as things stand: proposed on `date`, or on its way.
    pub fn vote(&self, law: usize, date: Date) -> Option<(i32, u8)> {
        let months = self.term(law)?;
        let bill = self.underway(law);
        let left = months.months_left(bill.map_or(0, |b| b.done));
        // On the 1st, a bill already open still moves today; one proposed today does not.
        let first = u32::from(bill.is_none() || date.day != 1);
        let at = u32::from(date.month) - 1 + first + left - 1;
        Some((date.year + (at / 12) as i32, (at % 12) as u8 + 1))
    }

    /// How `law` takes hold of the country; `None` for one that holds at once.
    pub fn holding(&self, law: usize) -> Option<&HoldReading> {
        let mut all = self.live.as_ref()?.holding.as_ref()?.readings.iter();
        all.find(|r| usize::from(r.law) == law)
    }

    pub fn decrees(&self) -> Option<&Decrees> {
        self.live.as_ref()?.decrees.as_ref()
    }

    /// What decreeing `law` meets; `None` where no decree can put it in force.
    pub fn decree_terms(&self, law: usize) -> Option<&Result<DecreeTerms, Shut>> {
        let mut all = self.decrees()?.terms.iter();
        all.find(|(l, _)| usize::from(*l) == law).map(|(_, r)| r)
    }

    /// The decree that keeps `law` in force.
    pub fn decreed(&self, law: usize) -> Option<&StandingDecree> {
        let standing = self.decrees()?.standing.as_ref();
        standing.filter(|s| usize::from(s.decree.law) == law)
    }

    /// The command that decrees `law`, where it can be decreed now.
    pub fn decree(&self, law: usize) -> Option<GameCommand> {
        let open = matches!(self.decree_terms(law), Some(Ok(_))) && !self.sent.contains(&law);
        open.then(|| GameCommand::DecreeLaw {
            tag: self.tag.clone(),
            law: law as u16,
        })
    }

    /// The command that asks for `law`, or why it cannot be asked for now.
    pub fn propose(&self, law: usize) -> Result<GameCommand, Blocked<'_>> {
        match self.in_force(self.law_group(law)) {
            None => Err(Blocked::NotHeld),
            Some(c) if c == law => Err(Blocked::InForce),
            Some(_) if self.underway(law).is_some() => Err(Blocked::Underway),
            Some(_) if self.is_pending(law) => Err(Blocked::Pending),
            Some(_) => match self.lock(law) {
                Some((tech, stage)) => Err(Blocked::NeedsTech(tech, stage)),
                None => match self.waits(law) {
                    Some(why) => Err(why),
                    None => Ok(GameCommand::SetLaw {
                        tag: self.tag.clone(),
                        law: law as u16,
                    }),
                },
            },
        }
    }

    /// The bill in the way of `law`, one open or one that fell. A law with no term waits for none.
    fn waits(&self, law: usize) -> Option<Blocked<'_>> {
        self.term(law)?;
        if let Some(Err(Shut::Resting(until))) = self.decree_terms(law) {
            return Some(Blocked::Resting(*until));
        }
        let bills = self.bills()?;
        if let Some(b) = &bills.open {
            return Some(Blocked::Busy(b.law.into()));
        }
        let group = self.law_group(law);
        let mut rests = bills.rests.iter();
        rests
            .find(|r| self.law_group(r.law.into()) == group)
            .map(|r| Blocked::Resting(r.until))
    }
}

/// Whether no rule of the simulation reads `effect` yet: it only counts for what the groups and the
/// movements want. The list comes from the simulation's source (`build.rs`).
pub fn unread(effect: usize) -> bool {
    const UNREAD: &[&str] = include!(concat!(env!("OUT_DIR"), "/unread_effects.rs"));
    UNREAD.contains(&EFFECTS[effect].key)
}

/// How an effect's value reads: a ceiling, a share or a multiplier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Per mille ceiling below 1000.
    Cap(i32),
    NoCap,
    /// Per mille share, signed.
    Share(i32),
    /// Per mille multiplier.
    Multiplier(i32),
}

pub fn reading(effect: usize, value: i32) -> Reading {
    match EFFECTS[effect].combine {
        Combine::Cap if value >= 1000 => Reading::NoCap,
        Combine::Cap => Reading::Cap(value),
        Combine::Add => Reading::Share(value),
        Combine::Multiply => Reading::Multiplier(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalogue() -> Catalogue {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        Catalogue::load(&root.join("data"), "1925").expect("politics data")
    }

    #[test]
    fn only_what_tells_the_laws_apart_makes_a_column() {
        let c = catalogue();
        let view = c.country("FRA", None).expect("France");
        for g in 0..view.group_count() {
            for (_, values) in view.effects_apart(g) {
                assert_eq!(values.len(), view.laws_of(g).len());
                assert!(values.iter().any(|v| *v != values[0]));
            }
        }
        let tax = (0..view.group_count())
            .find(|g| view.group_key(*g) == "taxation")
            .expect("taxation");
        assert!(!view.effects_apart(tax).is_empty());
        assert_eq!(view.category_of(tax), "economy");
    }

    /// The mark is on effects of the catalogue, and not on those a rule reads by its key.
    #[test]
    fn the_effects_no_rule_reads_come_from_the_source() {
        let of = |key: &str| unread(bf_sim::politics::effect_index(key).expect(key));
        for key in [
            "tariff",
            "tax_cap_lower",
            "conscription",
            "censorship",
            "deposit_insurance",
            "research_priority",
            "secondary_enrolment_target",
            "state_ownership",
        ] {
            assert!(!of(key), "{key} is read by the simulation");
        }
    }

    #[test]
    fn every_held_group_has_a_law_and_colonies_only_with_colonies() {
        let cat = catalogue();
        let bra = cat.country("BRA", None).unwrap();
        let fra = cat.country("FRA", None).unwrap();
        for g in 0..bra.group_count() {
            let colonial = bra.politics().groups[g].colonial;
            assert_eq!(bra.in_force(g).is_none(), colonial, "{}", bra.group_key(g));
            assert!(fra.in_force(g).is_some(), "{}", fra.group_key(g));
        }
        let colonial = |v: &LawsView| {
            (0..v.politics().laws.len()).any(|l| v.scopes(l).contains(&Scope::Colonies))
        };
        assert!(!colonial(&bra) && colonial(&fra));
        assert!(bra.source.as_deref().is_some_and(|s| s.contains("1891")));
        assert_eq!(bra.categories().len(), 7);
    }

    #[test]
    fn stances_add_up_term_by_term_and_match_the_simulation() {
        let cat = catalogue();
        let bra = cat.country("BRA", None).unwrap();
        let p = bra.politics();
        let taxation = p.group("taxation").unwrap();
        let current = bra.in_force(taxation).unwrap();
        let other = bra
            .laws_of(taxation)
            .into_iter()
            .find(|&l| l != current)
            .unwrap();
        let state = bra.state();
        for s in bra.stances(other) {
            assert!(!s.in_force);
            assert_eq!(s.total, polity::stance(p, &state, 0, s.group, other).total);
            for t in s.terms.iter().filter(|t| t.weight != 0) {
                assert_eq!(t.value, i64::from(t.weight) * i64::from(t.delta));
            }
        }
        for s in bra.stances(current) {
            assert!(s.in_force);
            assert_eq!(s.total, p.score(s.group, current));
        }
        assert_eq!(bra.stances(current).len(), bra.interest_group_count());
        assert!(!bra.changes(other).is_empty());
        assert!(bra.changes(current).is_empty());
        assert_eq!(bra.propose(current), Err(Blocked::InForce));
        assert_eq!(
            bra.propose(other),
            Ok(GameCommand::SetLaw {
                tag: "BRA".into(),
                law: other as u16
            })
        );
        let colonial = p.group("colonial_rule").unwrap();
        assert_eq!(bra.propose(bra.laws_of(colonial)[0]), Err(Blocked::NotHeld));
    }

    #[test]
    fn a_ceiling_above_what_is_asked_for_moves_nobody() {
        let cat = catalogue();
        let mut view = cat.country("BRA", None).unwrap();
        let p = Arc::clone(&view.politics);
        let taxation = p.group("taxation").unwrap();
        let law = |key: &str| p.laws.iter().position(|l| l.key == key).unwrap();
        view.in_force[taxation] = Some(law("progressive_income_tax") as u16);
        let steep = law("steep_progressive_tax");
        assert!(view.stances(steep).iter().any(|s| s.total != 0));
        let mut live = Live {
            tag: "BRA".into(),
            laws: view.in_force.clone(),
            clout: vec![125; view.interest_group_count()],
            legitimacy: 900,
            head: None,
            monuments: 0,
            movements: Vec::new(),
            pending: Vec::new(),
            changes: Vec::new(),
            locked: Vec::new(),
            bills: None,
            house: None,
            decrees: None,
            holding: None,
            taxes: None,
            board: None,
        };
        // Every class is asked for less than both laws allow.
        live.taxes = Some(TaxContext {
            wanted: [50, 90, 150],
            income: [300, 300, 400],
            stress: 0,
        });
        view.live = Some(live);
        assert!(view.stances(steep).iter().all(|s| s.total == 0));
    }

    /// The date on the button: with the clock on a day, the law asked for that day is the one in
    /// force when the clock shows the next.
    #[test]
    fn a_law_that_waits_for_a_technology_cannot_be_proposed() {
        let cat = catalogue();
        let mut view = cat.country("BRA", None).unwrap();
        let taxation = view.politics().group("taxation").unwrap();
        let current = view.in_force(taxation).unwrap();
        let laws = view.laws_of(taxation);
        let other = laws.into_iter().find(|&l| l != current).unwrap();
        assert!(view.lock(other).is_none() && view.propose(other).is_ok());
        view.live = Some(Live {
            tag: "BRA".into(),
            laws: view.in_force.clone(),
            clout: vec![125; view.interest_group_count()],
            legitimacy: 900,
            head: None,
            monuments: 0,
            movements: Vec::new(),
            pending: Vec::new(),
            changes: Vec::new(),
            locked: vec![(other as u16, "radio".into(), "prototype")],
            bills: None,
            house: None,
            decrees: None,
            holding: None,
            taxes: None,
            board: None,
        });
        let waits = Blocked::NeedsTech("radio", "prototype");
        assert_eq!(view.propose(other).err(), Some(waits));
        // The law in force is in force, whatever the country knows.
        assert_eq!(view.propose(current).err(), Some(Blocked::InForce));
    }

    /// With the laws that take time, the month of the vote and what holds a second bill back.
    #[test]
    fn a_bill_holds_the_place_of_the_others() {
        use bf_sim::game::{GameCommand, Session};
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = bf_sim::data::GameData::load_with(&root, "who_governs,law_takes_time")
            .expect("game data");
        let start = Date::new(1925, 1, 1);
        let mut s = Session::new(data.new_world(), 1925, start, 7, Some(data.rules()));
        s.submit(GameCommand::ChoosePlayer { tag: "USA".into() });
        s.sim.run_until(Date::new(1925, 1, 4));
        let rules = data.rules();
        let setups = (
            rules.bills.as_deref().unwrap(),
            rules.governing.as_deref().unwrap(),
        );
        let politics = rules.politics.as_deref().unwrap();
        let read = |s: &Session| {
            let date = s.clock().date;
            let clock = std::time::Instant::now();
            let live = Live::read(s.world(), Some("USA")).unwrap();
            let live = live.terms(s.world(), politics, setups, date);
            println!("every term read in {:?}", clock.elapsed());
            (catalogue().country("USA", Some(&live)).unwrap(), date)
        };
        let (view, date) = read(&s);
        let taxation = view.politics().group("taxation").unwrap();
        let current = view.in_force(taxation);
        let other = |v: &LawsView, group: usize| {
            let now = v.in_force(group);
            v.laws_of(group)
                .into_iter()
                .find(|&l| Some(l) != now)
                .unwrap()
        };
        let law = other(&view, taxation);
        assert_eq!(view.term(current.unwrap()), None);
        let left = view.term(law).unwrap().months_left(0);
        let at = 1925 * 12 + left;
        assert_eq!(
            view.vote(law, date),
            Some(((at / 12) as i32, (at % 12) as u8 + 1))
        );
        let government = view.politics().group("government").unwrap();
        assert_eq!(view.vote(other(&view, government), date), None);
        s.submit(view.propose(law).unwrap());
        s.sim.run_until(Date::new(1925, 1, 6));

        let (view, _) = read(&s);
        assert_eq!(view.propose(law), Err(Blocked::Underway));
        assert!(view.is_pending(law) && view.in_force(taxation) == current);
        let press = other(&view, view.politics().group("press").unwrap());
        assert_eq!(view.propose(press), Err(Blocked::Busy(law)));
        assert!(view.propose(other(&view, government)).is_ok());
        // The 1st moves the open bill that same day: the month does not change by waiting.
        let vote = view.vote(law, Date::new(1925, 1, 31));
        assert_eq!(view.vote(law, Date::new(1925, 2, 1)), vote);
    }

    #[test]
    fn a_law_asked_for_is_in_force_on_the_next_day() {
        use bf_sim::game::GameCommand;
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = bf_sim::data::GameData::load(&root).expect("game data");
        let start = Date::new(1925, 1, 1);
        let rules = Some(data.rules());
        let mut s = bf_sim::game::Session::new(data.new_world(), 1925, start, 7, rules);
        s.submit(GameCommand::ChoosePlayer { tag: "BRA".into() });
        s.sim.step();
        let live = Live::read(s.world(), Some("BRA")).unwrap();
        let view = catalogue().country("BRA", Some(&live)).unwrap();
        let taxation = view.politics().group("taxation").unwrap();
        let current = view.in_force(taxation);
        let laws = view.laws_of(taxation);
        let other = laws.into_iter().find(|&l| Some(l) != current).unwrap();
        s.submit(view.propose(other).unwrap());
        let day = s.clock().date;
        s.sim.step();
        assert_eq!(s.clock().date, day.next_day());
        let live = Live::read(s.world(), Some("BRA")).unwrap();
        assert_eq!(live.laws[taxation], Some(other as u16));
        assert!(live.pending.is_empty());
    }

    #[test]
    fn live_laws_replace_the_scenario() {
        let cat = catalogue();
        let base = cat.country("BRA", None).unwrap();
        let taxation = base.politics().group("taxation").unwrap();
        let other = base
            .laws_of(taxation)
            .into_iter()
            .find(|&l| Some(l) != base.in_force(taxation))
            .unwrap();
        let mut laws: Vec<Option<u16>> = (0..base.group_count())
            .map(|g| base.in_force(g).map(|l| l as u16))
            .collect();
        laws[taxation] = Some(other as u16);
        let live = Live {
            tag: "BRA".into(),
            laws,
            clout: vec![125; base.interest_group_count()],
            legitimacy: 900,
            head: None,
            monuments: 0,
            movements: Vec::new(),
            pending: Vec::new(),
            changes: Vec::new(),
            locked: vec![(other as u16, "radio".into(), "prototype")],
            bills: None,
            house: None,
            decrees: None,
            holding: None,
            taxes: None,
            board: None,
        };
        let view = cat.country("BRA", Some(&live)).unwrap();
        assert_eq!(view.in_force(taxation), Some(other));
        // A law in force is held whatever it asks for; the way back to it would be closed.
        assert_eq!(view.propose(other), Err(Blocked::InForce));
        assert_eq!(view.lock(other), Some(("radio", "prototype")));
        let first = base.in_force(taxation).unwrap();
        assert!(view.lock(first).is_none() && view.propose(first).is_ok());
        let stances = view.stances(base.in_force(taxation).unwrap());
        let b = LawsView::balance(&stances).unwrap();
        assert_eq!(b.for_ + b.against + b.indifferent, 1000);
        // Another country's figures are not this one's.
        assert_eq!(cat.country("ARG", Some(&live)).unwrap().live(), None);
    }

    #[test]
    fn readings_follow_the_way_effects_combine() {
        let cap = bf_sim::politics::effect_index("tax_cap_lower").unwrap();
        assert_eq!(reading(cap, 150), Reading::Cap(150));
        assert_eq!(reading(cap, 1000), Reading::NoCap);
        let mig = bf_sim::politics::effect_index("migration_within_state").unwrap();
        assert_eq!(reading(mig, 250), Reading::Multiplier(250));
    }
}
