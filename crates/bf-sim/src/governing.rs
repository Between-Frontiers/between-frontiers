//! Who governs (`Switches::who_governs`, off; docs/politics.pt-BR.md, "Quem governa"). Each country
//! keeps the interest groups its government rests on and the laws in force the day it was formed.
//! The list changes only when the form of government does, when a new country appears or when the
//! cabinet falls in a war; an ordinary law never moves it. In the choice of laws a country without
//! a player makes each January, a group outside the government, or one of the government that the
//! laws since then have let down, weighs less.
//!
//! The table by form of government and vote is in `data/politics/governing.ron`; the countries
//! whose government of 1925 comes from a source, in `data/scenario/1925/governing.ron`.

use laplace_schelling::Date;
use laplace_schelling::hash::{HashState, StateHasher};
use serde::{Deserialize, Serialize};

use crate::game::GameWorld;
use crate::politics::{GOVERNMENT_GROUP, Politics};
use crate::polity::{PoliticsState, STANCE_UNIT};

/// The law group of the vote.
const FRANCHISE_GROUP: &str = "franchise";

/// The groups that govern under some laws.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RowDef {
    /// Forms of government, or laws of the vote.
    pub laws: Vec<String>,
    pub groups: Vec<String>,
}

/// `data/politics/governing.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoverningFile {
    /// The forms of government that settle it whatever the vote.
    pub by_form: Vec<RowDef>,
    /// Every other form, by the law of the vote; each of them has a row.
    pub by_vote: Vec<RowDef>,
    /// Laws of the vote under which nobody votes a cabinet out.
    pub no_vote: Vec<String>,
    /// The groups a change of cabinet leaves in the government, by form of government.
    pub fixed: Vec<RowDef>,
    /// Per mille of its clout a group outside the government weighs, and a discontented one.
    pub outside: u16,
    /// A group of the government whose satisfaction is under this is discontented.
    pub discontent: i32,
}

/// `data/scenario/1925/governing.ron`: the government of one country on the start date.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatedDef {
    pub tag: String,
    pub groups: Vec<String>,
    /// The page, its revision and the fact read there.
    pub source: String,
    /// Still to be checked against a document before the switch may go on in a profile.
    pub to_confirm: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeatedFile {
    pub countries: Vec<SeatedDef>,
}

/// The two files resolved against the catalogue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoverningSetup {
    government: usize,
    franchise: usize,
    groups: usize,
    /// By law: the groups that govern under it, forms of government first, then the vote.
    table: Vec<Option<Vec<u16>>>,
    no_vote: Vec<u16>,
    fixed: Vec<(u16, Vec<u16>)>,
    seated: Vec<(String, Vec<u16>)>,
    outside: i64,
    discontent: i32,
}

/// The government of one country.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Government {
    /// The form of government it was formed under; `None` until there is one.
    pub form: Option<u16>,
    /// The interest groups that govern, in catalogue order.
    pub groups: Vec<u16>,
    /// The day it was formed.
    pub since: Date,
    /// The law in force of each law group that day: what satisfaction is measured from.
    pub laws: Vec<Option<u16>>,
    /// The cabinet fell in a war and the next one is not formed yet.
    pub fell: bool,
}

impl Default for Government {
    /// None yet: the day means nothing until there is a form.
    fn default() -> Self {
        Self {
            form: None,
            groups: Vec::new(),
            since: Date::new(1, 1, 1),
            laws: Vec::new(),
            fell: false,
        }
    }
}

/// `GameWorld::governing`: by country; empty while the switch is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoverningState {
    pub countries: Vec<Government>,
}

impl HashState for GoverningState {
    fn hash_state(&self, h: &mut StateHasher) {
        let law =
            |h: &mut StateHasher, l: Option<u16>| h.write_u32(l.map_or(0, |l| u32::from(l) + 1));
        h.write_len(self.countries.len());
        for g in &self.countries {
            law(h, g.form);
            h.write_len(g.groups.len());
            for &x in &g.groups {
                h.write_u16(x);
            }
            g.since.hash_state(h);
            h.write_len(g.laws.len());
            for &l in &g.laws {
                law(h, l);
            }
            h.write_u8(u8::from(g.fell));
        }
    }
}

impl GoverningState {
    pub fn is_empty(&self) -> bool {
        self.countries.is_empty()
    }

    /// The interest groups that govern `country`.
    pub fn groups(&self, country: usize) -> &[u16] {
        self.countries.get(country).map_or(&[], |g| &g.groups)
    }

    /// The cabinet of `country` fell in a war with its form of government standing.
    pub fn cabinet_fell(&mut self, country: usize) {
        if let Some(g) = self.countries.get_mut(country) {
            g.fell = true;
        }
    }

    /// `country` begins again under another owner's laws: its old government is gone.
    pub fn forget(&mut self, country: usize) {
        if let Some(g) = self.countries.get_mut(country) {
            *g = Government::default();
        }
    }

    /// What the laws changed since the government of `country` was formed gave interest group
    /// `group`, from −1000 to 1000 in full stances: 0 on the day it was formed.
    pub fn satisfaction(
        &self,
        p: &Politics,
        s: &PoliticsState,
        country: usize,
        group: usize,
    ) -> i32 {
        let Some(g) = self.countries.get(country) else {
            return 0;
        };
        let moved: i64 = (g.laws.iter().zip(s.laws_in_force(country)))
            .filter_map(|(then, now)| Some(((*then)?, (*now)?)))
            .filter(|(then, now)| then != now)
            .map(|(then, now)| p.score(group, usize::from(now)) - p.score(group, usize::from(then)))
            .sum();
        (moved * 1000 / STANCE_UNIT).clamp(-1000, 1000) as i32
    }
}

impl GoverningFile {
    /// Checks every key and resolves it. Every form of government must be settled, by itself or
    /// by each law of the vote.
    pub fn resolve(&self, seated: &SeatedFile, p: &Politics) -> Result<GoverningSetup, String> {
        let group = |k: &str| p.group(k).ok_or_else(|| format!("no law group {k}"));
        let (government, franchise) = (group(GOVERNMENT_GROUP)?, group(FRANCHISE_GROUP)?);
        let law = |k: &String, g: usize| {
            p.law(k)
                .filter(|&l| usize::from(p.laws[l].group) == g)
                .map(|l| l as u16)
                .ok_or_else(|| format!("{k} is no law of {}", p.groups[g].key))
        };
        let groups = |ks: &[String]| -> Result<Vec<u16>, String> {
            let mut out = Vec::new();
            for k in ks {
                let g = p
                    .interest_group(k)
                    .ok_or_else(|| format!("unknown interest group {k}"))?;
                // Groups of one community have no clout until communities live in the pops.
                if p.interest_groups[g].community.is_some() || out.contains(&(g as u16)) {
                    return Err(format!("{k}: repeated, or a group of one community"));
                }
                out.push(g as u16);
            }
            if out.is_empty() {
                return Err("nobody governs".into());
            }
            out.sort_unstable();
            Ok(out)
        };
        let mut table: Vec<Option<Vec<u16>>> = vec![None; p.laws.len()];
        for (rows, g) in [(&self.by_form, government), (&self.by_vote, franchise)] {
            for r in rows {
                let who = groups(&r.groups)?;
                for k in &r.laws {
                    if table[usize::from(law(k, g)?)]
                        .replace(who.clone())
                        .is_some()
                    {
                        return Err(format!("{k}: two rows"));
                    }
                }
            }
        }
        if let Some(&l) =
            (p.groups[franchise].laws.iter()).find(|&&l| table[usize::from(l)].is_none())
        {
            return Err(format!("{}: no row", p.laws[usize::from(l)].key));
        }
        let mut fixed = Vec::new();
        for r in &self.fixed {
            let who = groups(&r.groups)?;
            for k in &r.laws {
                fixed.push((law(k, government)?, who.clone()));
            }
        }
        if self.outside > 1000 || self.discontent > 0 {
            return Err("`outside` over 1000, or a `discontent` over 0".into());
        }
        let mut tags: Vec<(String, Vec<u16>)> = Vec::new();
        for d in &seated.countries {
            if d.source.trim().is_empty() || tags.iter().any(|(t, _)| *t == d.tag) {
                return Err(format!("{}: no source, or two rows", d.tag));
            }
            tags.push((
                d.tag.clone(),
                groups(&d.groups).map_err(|m| format!("{}: {m}", d.tag))?,
            ));
        }
        Ok(GoverningSetup {
            government,
            franchise,
            groups: p.interest_groups.len(),
            table,
            no_vote: (self.no_vote.iter())
                .map(|k| law(k, franchise))
                .collect::<Result<_, _>>()?,
            fixed,
            seated: tags,
            outside: i64::from(self.outside),
            discontent: self.discontent,
        })
    }
}

impl GoverningSetup {
    /// Whether the laws of `country` are voted: it holds a franchise with some vote.
    pub fn votes(&self, s: &PoliticsState, country: usize) -> bool {
        (s.law_in_force(country, self.franchise)).is_some_and(|v| !self.no_vote.contains(&v))
    }

    /// The governments after today's events, or `None` when no country had one.
    pub fn step(&self, p: &Politics, world: &GameWorld, date: Date) -> Option<GoverningState> {
        let s = &world.politics;
        let old = &world.governing;
        let mut out: Option<GoverningState> = None;
        for (c, (_, country)) in world.countries.iter().enumerate().take(s.laws.len()) {
            let Some(form) = s.law_in_force(c, self.government) else {
                continue;
            };
            let vote = s.law_in_force(c, self.franchise);
            let now = old.countries.get(c).filter(|g| g.form == Some(form));
            let mut next = match now {
                Some(g) if !g.fell => continue,
                // The cabinet fell: with no vote the same groups stay.
                Some(g) if vote.is_none_or(|v| self.no_vote.contains(&v)) => {
                    let mut g = g.clone();
                    g.fell = false;
                    out.get_or_insert_with(|| old.clone()).countries[c] = g;
                    continue;
                }
                // With a vote the two sides change places.
                Some(g) => self.other_side(p, form, &g.groups),
                None => (self.seated.iter())
                    .find(|(tag, _)| {
                        old.is_empty() && *tag == country.tag && !self.form_changed(p, s, c)
                    })
                    .map(|(_, who)| who.clone())
                    .or_else(|| self.table[usize::from(form)].clone())
                    .or_else(|| self.table[usize::from(vote?)].clone())
                    .unwrap_or_default(),
            };
            next.sort_unstable();
            let rows = &mut out.get_or_insert_with(|| old.clone()).countries;
            if rows.len() < s.laws.len() {
                rows.resize(s.laws.len(), Government::default());
            }
            rows[c] = Government {
                form: Some(form),
                groups: next,
                since: date,
                laws: s.laws[c].clone(),
                fell: false,
            };
        }
        out
    }

    /// Whether `c` changed its form of government in the campaign: the government the scenario
    /// gives it is gone.
    fn form_changed(&self, p: &Politics, s: &PoliticsState, c: usize) -> bool {
        (s.changes.iter()).any(|r| {
            usize::from(r.country) == c
                && usize::from(p.laws[usize::from(r.to)].group) == self.government
        })
    }

    /// The groups that were out, and those the form of government always keeps.
    fn other_side(&self, p: &Politics, form: u16, were: &[u16]) -> Vec<u16> {
        let fixed = (self.fixed.iter())
            .find(|(f, _)| *f == form)
            .map_or(&[][..], |(_, who)| who);
        (0..self.groups as u16)
            .filter(|g| {
                p.interest_groups[usize::from(*g)].community.is_none()
                    && (fixed.contains(g) || !were.contains(g))
            })
            .collect()
    }

    /// The clout of `c` as its government weighs it: a group outside, or discontented, counts for
    /// less, and the total is the same.
    pub fn weigh(
        &self,
        p: &Politics,
        s: &PoliticsState,
        governing: &GoverningState,
        c: usize,
        clout: &[u16],
    ) -> Vec<u16> {
        let who = governing.groups(c);
        let weights: Vec<i64> = (clout.iter().enumerate())
            .map(|(g, &w)| {
                let content = who.contains(&(g as u16))
                    && governing.satisfaction(p, s, c, g) >= self.discontent;
                i64::from(w) * if content { 1000 } else { self.outside }
            })
            .collect();
        let total: i64 = clout.iter().map(|&w| i64::from(w)).sum();
        let sum: i64 = weights.iter().sum();
        if who.is_empty() || sum == 0 {
            return clout.to_vec();
        }
        weights.iter().map(|w| (w * total / sum) as u16).collect()
    }
}
