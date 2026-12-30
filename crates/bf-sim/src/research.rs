//! Phase 2: technologies and how far each country has taken each one.
//!
//! A technology moves, country by country, through four stages inspired by the TRL scale:
//! science (the idea is understood), prototype (it was made to work once), industrial (it is
//! made at scale, so its methods can be built) and diffused (it is everywhere, at full
//! productivity). Knowing and producing are different things: a country can buy and use what
//! it does not make. Without a buyer, from the market or from the state, a technology stalls at
//! the prototype: that is the valley of death.
//!
//! Data in `data/research/technologies.ron`; names in `assets/i18n/*/research.ftl`
//! (`tech-<key>` and `tech-<key>-desc`, `tech-field-<field>`, `tech-era-<n>`, `tech-stage-<stage>`).

use laplace_schelling::Fixed;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

/// Fields of research, in display order.
pub const FIELDS: [&str; 12] = [
    "agriculture",
    "extraction",
    "energy",
    "materials",
    "chemistry",
    "machinery",
    "electrical",
    "electronics",
    "transport",
    "medicine",
    "military",
    "society",
];

/// Eras by first year; era 0 holds what was known before the game starts.
pub const ERAS: [i32; 6] = [0, 1925, 1945, 1965, 1985, 2005];

/// Levels per era. A technology's level is the first level of its era, or one past the highest
/// level among its requirements, whichever is later: the tree reads left to right by level, each
/// level asking for more research than the one before (the cost grows along every requirement).
pub const LEVELS_PER_ERA: u8 = 2;

/// What a technology changes besides unlocking methods and goods, per mille.
pub const EFFECTS: [&str; 5] = [
    // Fewer deaths (vaccines, antibiotics, sanitation).
    "mortality",
    // Fewer births (the pill, family planning).
    "fertility",
    // Faster growth of literacy (mass schooling, printing, broadcasting).
    "literacy",
    // More research per researcher (computers, the internet).
    "research",
    // Cheaper trade between markets (containers, jet freight).
    "trade",
];

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Stage {
    #[default]
    Unknown,
    Science,
    Prototype,
    Industrial,
    Diffused,
}

impl Stage {
    pub const ALL: [Stage; 5] = [
        Stage::Unknown,
        Stage::Science,
        Stage::Prototype,
        Stage::Industrial,
        Stage::Diffused,
    ];

    /// The i18n suffix: `tech-stage-<key>`.
    pub fn key(self) -> &'static str {
        match self {
            Stage::Unknown => "unknown",
            Stage::Science => "science",
            Stage::Prototype => "prototype",
            Stage::Industrial => "industrial",
            Stage::Diffused => "diffused",
        }
    }

    /// The stage after this one. A practice (`Switches::practice_path`) has no prototype: what is
    /// understood goes straight to the first places that apply it.
    pub fn next(self, practice: bool) -> Option<Stage> {
        match self {
            Stage::Unknown => Some(Stage::Science),
            Stage::Science if practice => Some(Stage::Industrial),
            Stage::Science => Some(Stage::Prototype),
            Stage::Prototype => Some(Stage::Industrial),
            Stage::Industrial => Some(Stage::Diffused),
            Stage::Diffused => None,
        }
    }
}

/// Who takes a practice to people (`TechnologyDef::practice`, `Switches::practice_path`): the
/// service whose reach sets its pace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Practice {
    /// Its stage is read from the primary enrolment.
    PrimarySchool,
    /// Its stage is read from the higher enrolment.
    HigherEducation,
    /// Reaches whom the secondary school reaches.
    DistanceLearning,
    /// Reaches whom the hospitals reach.
    Health,
    /// Shops, firms and farms: as far as the technologies it requires have arrived.
    Business,
}

/// The enrolment, per ten thousand of the ages of a school level, that puts a practice in the
/// innovation stage and in the diffused one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnrolmentCuts {
    /// Index into the school levels: primary, secondary, tertiary.
    pub level: usize,
    pub innovation: u16,
    pub diffused: u16,
}

impl Practice {
    /// The cuts of the practices whose stage is a reading of the enrolment. Higher education: mass
    /// above 15 % of the age (Trow 2000, p. 7) and universal past a third or a half (p. 1; the half
    /// is a design value, as are the primary school's cuts).
    pub fn cuts(self) -> Option<EnrolmentCuts> {
        let (level, innovation, diffused) = match self {
            Practice::PrimarySchool => (0, 2_500, 8_000),
            Practice::HigherEducation => (2, 1_500, 5_000),
            _ => return None,
        };
        Some(EnrolmentCuts {
            level,
            innovation,
            diffused,
        })
    }
}

impl EnrolmentCuts {
    /// Stage and progress `enrolment` puts a country at, never below `stage`.
    pub fn read(self, stage: Stage, enrolment: u16) -> (Stage, Fixed) {
        let reached = if enrolment >= self.diffused {
            Stage::Diffused
        } else if enrolment >= self.innovation {
            Stage::Industrial
        } else {
            Stage::Unknown
        };
        let stage = stage.max(reached);
        let part = |from: u16, to: u16| {
            Fixed::from_ratio(
                i64::from(enrolment.clamp(from, to) - from),
                i64::from(to - from),
            )
        };
        let progress = match stage {
            Stage::Science => part(0, self.innovation),
            Stage::Industrial => part(self.innovation, self.diffused),
            _ => Fixed::ZERO,
        };
        (stage, progress)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TechnologiesFile {
    pub technologies: Vec<TechnologyDef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TechnologyDef {
    pub key: String,
    /// One of [`FIELDS`].
    pub field: String,
    /// Index into [`ERAS`]: the era the historical breakthrough belongs to.
    pub era: u8,
    /// Technologies that must be at least at the science stage first.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Year it first worked anywhere (prototype), and year it was first made at scale
    /// (industrial). Used to calibrate research speed and to check the 100-year run.
    pub demonstrated: i32,
    pub industrialized: i32,
    /// Research effort to reach the science stage. Relative units: an era-1 breakthrough is about
    /// 100, and effort grows with the era (R&D spending grew far faster than the economy).
    pub cost: u32,
    /// Methods (`building.method`) a country can build with once it reaches the industrial
    /// stage. Methods no technology lists are always available.
    #[serde(default)]
    pub methods: Vec<String>,
    /// Methods it unlocks only while a rule switch is on; off, they are free from 1925.
    #[serde(default)]
    pub under_switch: Vec<UnderSwitch>,
    /// Goods that exist in the world once some country reaches the industrial stage.
    #[serde(default)]
    pub goods: Vec<String>,
    /// Productivity gain, per mille, for plants of a building group (`economy::BUILDING_GROUPS`)
    /// in countries where the technology is diffused (half of it at the industrial stage).
    #[serde(default)]
    pub productivity: Vec<(String, u16)>,
    /// Other effects, per mille, keyed by [`EFFECTS`], at the diffused stage.
    #[serde(default)]
    pub effects: Vec<(String, u16)>,
    /// The state can carry it across the valley of death as the buyer (arms, space, nuclear).
    #[serde(default)]
    pub state_buyer: bool,
    /// A weapon's technique: it enters the research of a country only with a nuclear programme,
    /// paid and pushed by it (the production reactor); no civil research, prototype or imitation
    /// reaches it otherwise.
    #[serde(default)]
    pub programme_only: bool,
    /// A practice: a country takes it by teaching people, in the school, the clinic, the shop, the
    /// firm or the farm, to use what is already sold or made by another technology. Read with
    /// `Switches::practice_path`; without it, every technology is a product.
    #[serde(default)]
    pub practice: Option<Practice>,
    /// Stage on 1 January 1925; omitted means unknown everywhere.
    #[serde(default)]
    pub start: Option<Start>,
}

/// Methods a technology unlocks with `switch` on (`TechnologyDef::under_switch`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnderSwitch {
    pub switch: String,
    pub methods: Vec<String>,
}

/// Stage in 1925: a default and the countries (by tag) that differ from it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Start {
    pub default: Stage,
    #[serde(default)]
    pub countries: Vec<(String, Stage)>,
}

/// A technology with its references resolved to indices.
#[derive(Clone, Debug)]
pub struct Tech {
    pub key: String,
    pub field: u8,
    pub era: u8,
    pub requires: Vec<u16>,
    /// Column in the tree: see [`LEVELS_PER_ERA`].
    pub level: u8,
    pub demonstrated: i32,
    pub industrialized: i32,
    pub cost: u32,
    /// (building index, method index) pairs in the economy catalogue.
    pub methods: Vec<(u16, u8)>,
    pub goods: Vec<u16>,
    /// (building group, per mille).
    pub productivity: Vec<(String, u16)>,
    /// (index into EFFECTS, per mille).
    pub effects: Vec<(u8, u16)>,
    pub state_buyer: bool,
    /// Reached only by a country with a nuclear programme (`TechDef::programme_only`).
    pub programme_only: bool,
    /// `TechnologyDef::practice`; `None` everywhere with `Switches::practice_path` off.
    pub practice: Option<Practice>,
    /// Taken by teaching people, whatever the switch: the screens give it three stages
    /// ([`Tech::shown`]).
    pub taught: bool,
    /// The enrolment of 1925 by tag, for a practice read from it: what its gain is counted from.
    pub enrolment_1925: Vec<(String, u16)>,
    pub start: Option<Start>,
}

impl Tech {
    /// The first year its science costs no more for being ahead of history: three years before
    /// it first worked anywhere.
    pub fn science_from(&self) -> i32 {
        self.demonstrated - 3
    }

    /// Years between the first use and the use at scale in history, at least two.
    pub fn interval(&self) -> i64 {
        i64::from((self.industrialized - self.demonstrated).max(2))
    }

    /// Years a practice takes from the idea to the first places that apply it, at full reach: the
    /// interval of history and the three years the prototype took.
    pub fn practice_years(&self) -> i64 {
        self.interval() + 3
    }

    /// Weight of a stage in productivity and effects. A product gives half at the industrial stage;
    /// a practice, from a tenth to all of it, as it spreads.
    pub fn weight(&self, stage: Stage, progress: Fixed) -> Fixed {
        match stage {
            Stage::Industrial if self.practice.is_some() => {
                Fixed::from_ratio(1, 10)
                    + Fixed::from_ratio(9, 10) * progress.clamp(Fixed::ZERO, Fixed::ONE)
            }
            Stage::Industrial => Fixed::from_ratio(1, 2),
            Stage::Diffused => Fixed::ONE,
            _ => Fixed::ZERO,
        }
    }

    /// A practice has no prototype: a country at one, from before `Switches::practice_path`, goes
    /// back to the idea with the share of the longer way it had already done. Anything else stays
    /// as it is, so doing it again changes nothing.
    pub fn without_prototype(&self, stage: Stage, progress: Fixed) -> (Stage, Fixed) {
        if self.practice.is_none() || stage != Stage::Prototype {
            return (stage, progress);
        }
        (Stage::Science, self.past_prototype(progress))
    }

    /// Of the way from the idea to the first places that apply it, what is done at `progress` of a
    /// prototype.
    fn past_prototype(&self, progress: Fixed) -> Fixed {
        let left = Fixed::ONE - progress.clamp(Fixed::ZERO, Fixed::ONE);
        Fixed::ONE - left * self.interval() / self.practice_years()
    }

    /// Stage and progress as the screens tell them. What is taught goes from the idea to innovation
    /// and to everywhere, also where the simulation makes a prototype of it (`practice_path` off):
    /// that prototype is the second part of the way out of the idea.
    pub fn shown(&self, stage: Stage, progress: Fixed) -> (Stage, Fixed) {
        if !self.taught || self.practice.is_some() {
            return (stage, progress);
        }
        match stage {
            Stage::Science => {
                let whole = progress.clamp(Fixed::ZERO, Fixed::ONE);
                (stage, whole * self.past_prototype(Fixed::ZERO))
            }
            Stage::Prototype => (Stage::Science, self.past_prototype(progress)),
            _ => (stage, progress),
        }
    }

    /// Stage and progress `tag` starts 1925 at, given its stage in the data.
    pub fn opening(&self, stage: Stage, tag: &str) -> (Stage, Fixed) {
        let (stage, progress) = self.without_prototype(stage, Fixed::ZERO);
        let cuts = self.practice.and_then(Practice::cuts);
        let enrolment = self.enrolment_1925.iter().find(|(t, _)| t == tag);
        match (cuts, enrolment) {
            (Some(cuts), Some(&(_, e))) => cuts.read(stage, e),
            _ => (stage, progress),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TechTree {
    pub techs: Vec<Tech>,
    /// For each building, for each method: the technology that unlocks it, if any.
    pub method_tech: Vec<Vec<Option<u16>>>,
    /// For each good: the technologies whose industrial stage brings it into the world.
    pub good_techs: Vec<Vec<u16>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TreeError {
    Duplicate(String),
    UnknownField {
        tech: String,
        field: String,
    },
    UnknownEra {
        tech: String,
        era: u8,
    },
    UnknownRequirement {
        tech: String,
        requires: String,
    },
    UnknownMethod {
        tech: String,
        method: String,
    },
    UnknownGood {
        tech: String,
        good: String,
    },
    UnknownGroup {
        tech: String,
        group: String,
    },
    UnknownEffect {
        tech: String,
        effect: String,
    },
    /// Requirements loop back to the technology.
    Cycle(String),
    /// Two technologies unlock the same method.
    MethodTwice {
        method: String,
        first: String,
        second: String,
    },
    /// Industrialized before demonstrated.
    Dates(String),
}

impl std::fmt::Display for TreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl TechTree {
    pub fn build(file: &TechnologiesFile, cat: &crate::econ::Catalogue) -> Result<Self, TreeError> {
        let defs = &file.technologies;
        let index = |key: &str| defs.iter().position(|t| t.key == key);
        let mut techs = Vec::with_capacity(defs.len());
        let mut method_tech: Vec<Vec<Option<u16>>> = cat
            .buildings
            .iter()
            .map(|b| vec![None; b.methods.len()])
            .collect();
        let mut good_techs = vec![Vec::new(); cat.goods.len()];
        for (ti, d) in defs.iter().enumerate() {
            if index(&d.key) != Some(ti) {
                return Err(TreeError::Duplicate(d.key.clone()));
            }
            let field = FIELDS.iter().position(|f| *f == d.field).ok_or_else(|| {
                TreeError::UnknownField {
                    tech: d.key.clone(),
                    field: d.field.clone(),
                }
            })? as u8;
            if usize::from(d.era) >= ERAS.len() {
                return Err(TreeError::UnknownEra {
                    tech: d.key.clone(),
                    era: d.era,
                });
            }
            if d.industrialized < d.demonstrated {
                return Err(TreeError::Dates(d.key.clone()));
            }
            let requires = d
                .requires
                .iter()
                .map(|r| {
                    index(r)
                        .map(|i| i as u16)
                        .ok_or_else(|| TreeError::UnknownRequirement {
                            tech: d.key.clone(),
                            requires: r.clone(),
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut methods = Vec::new();
            for m in &d.methods {
                let unknown = || TreeError::UnknownMethod {
                    tech: d.key.clone(),
                    method: m.clone(),
                };
                let (b, mk) = m.split_once('.').ok_or_else(unknown)?;
                let bi = cat.building(b).ok_or_else(unknown)?;
                let mi = cat.buildings[bi]
                    .methods
                    .iter()
                    .position(|x| x.key == mk)
                    .ok_or_else(unknown)?;
                if let Some(first) = method_tech[bi][mi] {
                    return Err(TreeError::MethodTwice {
                        method: m.clone(),
                        first: defs[first as usize].key.clone(),
                        second: d.key.clone(),
                    });
                }
                method_tech[bi][mi] = Some(ti as u16);
                methods.push((bi as u16, mi as u8));
            }
            let mut goods = Vec::new();
            for g in &d.goods {
                let gi = cat.good(g).ok_or_else(|| TreeError::UnknownGood {
                    tech: d.key.clone(),
                    good: g.clone(),
                })?;
                good_techs[gi as usize].push(ti as u16);
                goods.push(gi);
            }
            for (group, _) in &d.productivity {
                if !crate::economy::BUILDING_GROUPS.contains(&group.as_str()) {
                    return Err(TreeError::UnknownGroup {
                        tech: d.key.clone(),
                        group: group.clone(),
                    });
                }
            }
            let effects = d
                .effects
                .iter()
                .map(|(e, v)| {
                    EFFECTS
                        .iter()
                        .position(|x| x == e)
                        .map(|i| (i as u8, *v))
                        .ok_or_else(|| TreeError::UnknownEffect {
                            tech: d.key.clone(),
                            effect: e.clone(),
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            techs.push(Tech {
                key: d.key.clone(),
                field,
                era: d.era,
                requires,
                level: 0,
                demonstrated: d.demonstrated,
                industrialized: d.industrialized,
                cost: d.cost,
                methods,
                goods,
                productivity: d.productivity.clone(),
                effects,
                state_buyer: d.state_buyer,
                programme_only: d.programme_only,
                practice: d.practice,
                taught: d.practice.is_some(),
                enrolment_1925: Vec::new(),
                start: d.start.clone(),
            });
        }
        // Requirements form a DAG.
        let mut state = vec![0u8; techs.len()];
        fn visit(t: usize, techs: &[Tech], state: &mut [u8]) -> Result<(), TreeError> {
            match state[t] {
                1 => return Err(TreeError::Cycle(techs[t].key.clone())),
                2 => return Ok(()),
                _ => {}
            }
            state[t] = 1;
            for &r in &techs[t].requires {
                visit(r as usize, techs, state)?;
            }
            state[t] = 2;
            Ok(())
        }
        for t in 0..techs.len() {
            visit(t, &techs, &mut state)?;
        }
        // Levels, requirements first.
        fn level(t: usize, techs: &mut [Tech], done: &mut [bool]) -> u8 {
            if !done[t] {
                let mut l = techs[t].era * LEVELS_PER_ERA;
                for r in techs[t].requires.clone() {
                    l = l.max(level(r as usize, techs, done) + 1);
                }
                techs[t].level = l;
                done[t] = true;
            }
            techs[t].level
        }
        let mut done = vec![false; techs.len()];
        for t in 0..techs.len() {
            level(t, &mut techs, &mut done);
        }
        Ok(Self {
            techs,
            method_tech,
            good_techs,
        })
    }

    /// Number of levels (columns) in the tree.
    pub fn levels(&self) -> u8 {
        self.techs.iter().map(|t| t.level + 1).max().unwrap_or(0)
    }

    pub fn tech(&self, key: &str) -> Option<usize> {
        self.techs.iter().position(|t| t.key == key)
    }

    /// The way to `goal`: every requirement of it, direct or not, still below the science stage,
    /// from the first to the last (by level), then the goal itself. Each one comes after what it
    /// requires. Empty once the goal is understood.
    pub fn way_to(&self, stages: &[Stage], goal: usize) -> Vec<usize> {
        let mut seen = std::collections::BTreeSet::new();
        let mut stack = vec![goal];
        while let Some(t) = stack.pop() {
            if stages.get(t).is_none_or(|s| *s >= Stage::Science) || !seen.insert(t) {
                continue;
            }
            stack.extend(self.techs[t].requires.iter().map(|&r| usize::from(r)));
        }
        let mut out: Vec<usize> = seen.into_iter().collect();
        out.sort_by_key(|&t| (self.techs[t].level, t));
        out
    }

    /// What a country with the goal `goal` researches this month: the first technology on the
    /// way whose requirements are met, the goal itself once nothing is missing. `None` once the
    /// goal is understood, or while only what a nuclear programme opens is left.
    pub fn next_toward(&self, stages: &[Stage], goal: usize, programme: bool) -> Option<usize> {
        self.way_to(stages, goal).into_iter().find(|&t| {
            (programme || !self.techs[t].programme_only)
                && self.techs[t]
                    .requires
                    .iter()
                    .all(|&r| stages[usize::from(r)] >= Stage::Science)
        })
    }

    /// The practices take the enrolment of 1925, by country and school level.
    pub fn with_enrolment(mut self, of_1925: &[(String, [u16; 3])]) -> Self {
        for t in &mut self.techs {
            if let Some(cuts) = t.practice.and_then(Practice::cuts) {
                t.enrolment_1925 = (of_1925.iter())
                    .map(|(tag, e)| (tag.clone(), e[cuts.level]))
                    .collect();
            }
        }
        self
    }

    /// The i18n suffix of `stage` for technology `tech`: the industrial stage of what is taught is
    /// called innovation (`tech-stage-innovation`), and it has no prototype.
    pub fn stage_key(&self, tech: usize, stage: Stage) -> &'static str {
        match stage {
            Stage::Industrial if self.is_taught(tech) => "innovation",
            Stage::Prototype if self.is_taught(tech) => Stage::Science.key(),
            _ => stage.key(),
        }
    }

    /// The stage reached by technology `tech` and the one it is on the way to, for the i18n key on
    /// its card.
    pub fn card_key(&self, tech: usize, stage: Stage) -> &'static str {
        match self.stage_key(tech, stage) {
            "science" if self.is_taught(tech) => "practice-science",
            key => key,
        }
    }

    /// Whether the screens give technology `tech` three stages, whatever the switch.
    pub fn is_taught(&self, tech: usize) -> bool {
        self.techs.get(tech).is_some_and(|t| t.taught)
    }

    /// Without `Switches::practice_path` every technology spreads as a product.
    pub fn products_only(mut self) -> Self {
        for t in &mut self.techs {
            t.practice = None;
        }
        self
    }

    /// Whether any technology spreads as a practice (`Switches::practice_path`).
    pub fn has_practices(&self) -> bool {
        self.techs.iter().any(|t| t.practice.is_some())
    }

    /// Whether technology `tech` spreads as a practice.
    pub fn is_practice(&self, tech: usize) -> bool {
        self.techs.get(tech).is_some_and(|t| t.practice.is_some())
    }

    /// Stage of `tech` on 1 January 1925 in the country `tag`.
    pub fn start_stage(&self, tech: usize, tag: &str) -> Stage {
        self.techs[tech].start.as_ref().map_or(Stage::Unknown, |s| {
            s.countries
                .iter()
                .find(|(t, _)| t == tag)
                .map_or(s.default, |(_, st)| *st)
        })
    }
}

/// Where every country stands on every technology. Indexed by country (the market index), then
/// by technology.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchState {
    pub stage: Vec<Vec<Stage>>,
    /// Progress toward the next stage, 0–1 of its requirement.
    pub progress: Vec<Vec<Fixed>>,
    /// Technology the country chose to research, open or not: while something it requires is
    /// missing, that comes first ([`TechTree::next_toward`]). `None` lets the country pick by
    /// itself.
    pub focus: Vec<Option<u16>>,
    /// Research effort produced last month, by country.
    pub points: Vec<Fixed>,
    /// Year each technology first reached each stage anywhere (0 = not yet), by technology,
    /// indexed by `Stage as usize`.
    pub firsts: Vec<[i32; 5]>,
    /// Strength of each of [`EFFECTS`] by country, 0–1 of what the whole tree gives.
    #[serde(default)]
    pub effects: Vec<[Fixed; 5]>,
}

impl ResearchState {
    /// The 1925 state for the given country tags, in market order.
    pub fn initial<'a>(tree: &TechTree, tags: impl IntoIterator<Item = &'a str>) -> Self {
        let (stage, progress): (Vec<Vec<Stage>>, Vec<Vec<Fixed>>) = tags
            .into_iter()
            .map(|tag| {
                (tree.techs.iter().enumerate())
                    .map(|(t, tech)| tech.opening(tree.start_stage(t, tag), tag))
                    .unzip()
            })
            .unzip();
        let n = stage.len();
        let mut firsts = vec![[0i32; 5]; tree.techs.len()];
        for (t, first) in firsts.iter_mut().enumerate() {
            for s in Stage::ALL.into_iter().skip(1) {
                if stage.iter().any(|c| c[t] >= s)
                    && !(s == Stage::Prototype && tree.is_practice(t))
                {
                    first[s as usize] = 1925;
                }
            }
        }
        Self {
            progress,
            focus: vec![None; n],
            points: vec![Fixed::ZERO; n],
            effects: vec![[Fixed::ZERO; 5]; n],
            stage,
            firsts,
        }
    }

    /// Whether `country` may build with `method` of `building`.
    pub fn can_build(
        &self,
        tree: &TechTree,
        country: usize,
        building: usize,
        method: usize,
    ) -> bool {
        match tree
            .method_tech
            .get(building)
            .and_then(|m| m.get(method))
            .copied()
            .flatten()
        {
            None => true,
            Some(t) => self
                .stage
                .get(country)
                .is_none_or(|c| c[t as usize] >= Stage::Industrial),
        }
    }

    /// Whether `good` exists anywhere in the world (someone can make it).
    pub fn good_exists(&self, tree: &TechTree, good: usize) -> bool {
        let techs = &tree.good_techs[good];
        techs.is_empty()
            || techs
                .iter()
                .any(|&t| self.firsts[t as usize][Stage::Industrial as usize] > 0)
    }

    pub fn is_empty(&self) -> bool {
        self.stage.is_empty()
    }
}

impl HashState for Stage {
    fn hash_state(&self, h: &mut StateHasher) {
        h.write_u8(*self as u8);
    }
}

impl HashState for ResearchState {
    fn hash_state(&self, h: &mut StateHasher) {
        self.stage.hash_state(h);
        self.progress.hash_state(h);
        h.write_len(self.focus.len());
        for f in &self.focus {
            h.write_i64(f.map_or(-1, i64::from));
        }
        self.points.hash_state(h);
        h.write_len(self.firsts.len());
        for f in &self.firsts {
            for y in f {
                h.write_i64(i64::from(*y));
            }
        }
        h.write_len(self.effects.len());
        for e in &self.effects {
            for v in e {
                v.hash_state(h);
            }
        }
    }
}
