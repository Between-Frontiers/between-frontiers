//! The countries history did not make. When no country of the catalogue has the land, the
//! simulation gives a plain tag, `X00` to `X99`, and nothing else; here the country gets its name,
//! capital, colour and flag from the most peopled state it was born with. All of it comes from what
//! the save already holds (the record of the border changes) and from the data of 1925, so it is
//! the same in every session and does not change when the country wins or loses land.

use std::collections::HashMap;

use bf_i18n::{Arg, I18n, Locale};
use bf_sim::borders::Operation;
use bf_sim::borders::op::ChangeRecord;
use bf_ui_kit::palette;

use crate::text::{country_article, country_name, state_name};
use crate::world::World;

/// One birth, in the order of the campaign: a tag may come back with other land.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newborn {
    pub tag: String,
    pub states: Vec<String>,
}

/// What the names need of a state in 1925.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub people: u64,
    pub seat: Option<Seat>,
}

/// The largest city of a state.
#[derive(Clone, Debug)]
pub struct Seat {
    pub en: String,
    pub pt: String,
    pub at: (f64, f64),
    pub share: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Name {
    pub name: String,
    pub article: String,
    pub capital: String,
}

/// Whether the simulation made the tag up.
pub fn is_plain(tag: &str) -> bool {
    matches!(tag.as_bytes(), [b'X', a, b] if a.is_ascii_digit() && b.is_ascii_digit())
}

/// The births with a made-up tag, oldest first.
pub fn births(changes: &[ChangeRecord]) -> Vec<Newborn> {
    let mut out = Vec::new();
    let mut push = |tag: &String, states: &Vec<String>| {
        if is_plain(tag) {
            out.push(Newborn {
                tag: tag.clone(),
                states: states.clone(),
            });
        }
    };
    for c in changes {
        match &c.op {
            Operation::Secede { tag, states, .. } => push(tag, states),
            Operation::Dissolve { heirs, .. } => {
                heirs.iter().for_each(|h| push(&h.tag, &h.states));
            }
            _ => {}
        }
    }
    out
}

/// Stable in every machine and version, unlike the standard hasher.
fn seed(key: &str) -> usize {
    let h = key.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    (h ^ (h >> 15)) as usize
}

/// "Punjab (Lahore e Rawalpindi)" is the Punjab.
fn plain(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

impl World {
    /// The state that names a country born with `states`.
    fn root_state(&self, states: &[String]) -> Option<usize> {
        let people = |i: &usize| {
            let place = self.places.get(&self.states[*i].def.key);
            place.map_or(0, |p| p.people)
        };
        (0..self.states.len())
            .filter(|&i| states.contains(&self.states[i].def.key))
            .max_by_key(|i| (people(i), std::cmp::Reverse(*i)))
    }

    /// The name of a country born with `states`: the state's; "Republic of…" when a country of
    /// history, or an earlier one in `taken`, has it; and the republic of its largest city when
    /// the state's name says nothing alone ("Norte" is of Portugal, of Chile and of Peru).
    pub fn newborn_name(&self, i18n: &I18n, states: &[String], taken: &[String]) -> Option<Name> {
        let def = &self.states[self.root_state(states)?].def;
        let full = state_name(i18n, def);
        let state = plain(&full).to_owned();
        let seat = self.places.get(&def.key).and_then(|p| p.seat.as_ref());
        let city = seat.map(|s| match i18n.locale() {
            Locale::PtBr => s.pt.clone(),
            Locale::En => s.en.clone(),
        });
        let same = |s: &&crate::world::State| state_name(i18n, &s.def) == full;
        let vague = self.states.iter().filter(same).count() > 1;
        let known = (self.countries.iter().map(|c| c.tag()))
            .chain(self.candidates.iter().map(|c| c.tag.as_str()))
            .any(|t| !is_plain(t) && country_name(i18n, t) == state);
        let capital = city.clone().unwrap_or_else(|| state.clone());
        let republic = |of: &str| Name {
            name: i18n.tr_args("newborn-republic", &[("name", Arg::Str(of))]),
            article: i18n.tr("newborn-republic-article"),
            capital: capital.clone(),
        };
        Some(match city {
            Some(city) if vague => republic(&city),
            _ if vague || known || taken.contains(&state) => republic(&state),
            _ => Name {
                article: i18n
                    .attr(&format!("state-{}", def.key), "article")
                    .unwrap_or_else(|| country_article(i18n, &def.key)),
                name: state,
                capital,
            },
        })
    }

    /// The name of every newborn country, by its tag.
    pub fn newborn_names(&self, i18n: &I18n) -> Vec<(String, Name)> {
        let mut out: Vec<(String, Name)> = Vec::new();
        for b in &self.newborn {
            out.retain(|(tag, _)| *tag != b.tag);
            let taken: Vec<String> = out.iter().map(|(_, n)| n.name.clone()).collect();
            if let Some(name) = self.newborn_name(i18n, &b.states, &taken) {
                out.push((b.tag.clone(), name));
            }
        }
        out
    }

    /// The name of the country the simulation would call `tag`, born now with `states`.
    pub fn name_at_birth(&self, i18n: &I18n, tag: &str, states: &[String]) -> String {
        if !is_plain(tag) {
            return country_name(i18n, tag);
        }
        let mut taken = self.newborn_names(i18n);
        taken.retain(|(t, _)| t != tag);
        let taken: Vec<String> = taken.into_iter().map(|(_, n)| n.name).collect();
        self.newborn_name(i18n, states, &taken)
            .map_or_else(|| i18n.tr("newborn-unnamed"), |n| n.name)
    }

    /// The colour and the capital of the newborn countries.
    pub(crate) fn dress_newborn(&mut self) {
        for b in self.newborn.clone() {
            let Some(root) = self.root_state(&b.states) else {
                continue;
            };
            let key = self.states[root].def.key.clone();
            let color = self.newborn_color(root);
            let at = (self.places.get(&key).and_then(|p| p.seat.as_ref())).map(|s| s.at);
            if let Some(c) = self.countries.iter_mut().find(|c| c.def.tag == b.tag) {
                c.def.color = color;
                c.def.capital_lon_lat = at.unwrap_or_default();
            }
        }
    }

    /// A colour of its own, away from those the scenario paints the state and its neighbours.
    fn newborn_color(&self, state: usize) -> (u8, u8, u8) {
        let def = &self.states[state].def;
        let around: Vec<(u8, u8, u8)> = (self.map.states.iter())
            .filter(|s| s.id == def.id || def.neighbours.contains(&s.id))
            .filter_map(|s| self.countries.iter().find(|c| c.def.tag == s.owner))
            .map(|c| c.def.color)
            .collect();
        let far = |c: (u8, u8, u8)| {
            let gap = |a: u8, b: u8| i32::from(a.abs_diff(b)).pow(2);
            (around.iter())
                .map(|o| gap(c.0, o.0) + gap(c.1, o.1) + gap(c.2, o.2))
                .min()
                .unwrap_or(i32::MAX)
        };
        let all = palette::map::NEWBORN;
        let turn = seed(&def.key) % all.len();
        let mut ours = all.to_vec();
        ours.rotate_left(turn);
        (ours.iter().copied().find(|c| far(*c) > 60 * 60))
            .or_else(|| ours.iter().copied().max_by_key(|c| far(*c)))
            .unwrap_or(palette::map::NEW_COUNTRY)
    }

    /// Three bands, chosen by the state that names the country.
    pub fn newborn_flag(&self, tag: &str) -> Option<egui::ColorImage> {
        const SIZE: [usize; 2] = [90, 60];
        let birth = self.newborn.iter().rev().find(|b| b.tag == tag)?;
        let n = seed(&self.states[self.root_state(&birth.states)?].def.key);
        let (dark, light) = (palette::flag::DARK, palette::flag::LIGHT);
        let first = n % dark.len();
        let last = (first + 1 + n / 8 % (dark.len() - 1)) % dark.len();
        let bands = [dark[first], light[n / 64 % light.len()], dark[last]];
        let upright = (n / 256).is_multiple_of(2);
        let pixels = (0..SIZE[0] * SIZE[1])
            .map(|i| {
                let (x, y) = (i % SIZE[0], i / SIZE[0]);
                let band = if upright {
                    x * 3 / SIZE[0]
                } else {
                    y * 3 / SIZE[1]
                };
                palette::fill(bands[band])
            })
            .collect();
        Some(egui::ColorImage::new(SIZE, pixels))
    }
}

/// The people of the states and their largest cities, from the data of 1925.
pub fn places(
    people: Option<&bf_sim::initial::PopulationFile>,
    cities: &[crate::map::cities::CityDef],
) -> HashMap<String, Place> {
    let mut out: HashMap<String, Place> = HashMap::new();
    for s in people.iter().flat_map(|f| &f.states) {
        out.entry(s.state.clone()).or_default().people = s.population;
    }
    for c in cities {
        let place = out.entry(c.state.clone()).or_default();
        if place.seat.as_ref().is_none_or(|s| c.share > s.share) {
            place.seat = Some(Seat {
                en: c.en.clone(),
                pt: c.pt.clone(),
                at: c.at,
                share: c.share,
            });
        }
    }
    out
}
