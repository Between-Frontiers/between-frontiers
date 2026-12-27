//! The theatres an army is stationed in (`data/map/theatres.ron`; `docs/war.pt-BR.md`,
//! "Contingentes e teatros"): each state of the map falls in one theatre, each theatre in one
//! continent. The saves keep a theatre by its place in the file, so the list only grows.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// What the screens group the theatres by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Continent {
    Europe,
    Asia,
    Africa,
    NorthAmerica,
    SouthAmerica,
    Oceania,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TheatreDef {
    pub key: String,
    pub continent: Continent,
    /// First three letters of the state keys that fall here.
    pub prefixes: Vec<String>,
    /// States that fall here though their prefix belongs to another theatre.
    #[serde(default)]
    pub states: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TheatresFile {
    pub theatres: Vec<TheatreDef>,
}

/// The theatres resolved against the map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Theatres {
    /// Key and continent of each theatre, by its number.
    pub list: Vec<(String, Continent)>,
    of: BTreeMap<u16, u8>,
}

impl Theatres {
    /// `states`: id and key of every state of the map. An unknown or repeated name, and a state
    /// without a theatre, are errors.
    pub fn resolve<'a>(
        file: &TheatresFile,
        states: impl IntoIterator<Item = (u16, &'a str)>,
    ) -> Result<Self, String> {
        let states: Vec<(u16, &str)> = states.into_iter().collect();
        let mut list = Vec::new();
        let mut by_prefix: BTreeMap<&str, u8> = BTreeMap::new();
        let mut by_state: BTreeMap<&str, u8> = BTreeMap::new();
        for (i, t) in file.theatres.iter().enumerate() {
            let n = u8::try_from(i).map_err(|_| "more than 256 theatres".to_string())?;
            if list.iter().any(|(k, _)| *k == t.key) {
                return Err(format!("theatre `{}` twice", t.key));
            }
            list.push((t.key.clone(), t.continent));
            for p in &t.prefixes {
                if by_prefix.insert(p, n).is_some() {
                    return Err(format!("prefix `{p}` in two theatres"));
                }
            }
            for s in &t.states {
                if by_state.insert(s, n).is_some() {
                    return Err(format!("state `{s}` in two theatres"));
                }
            }
        }
        let mut of = BTreeMap::new();
        let mut used: BTreeSet<&str> = BTreeSet::new();
        for &(id, key) in &states {
            let prefix = key.get(..3).unwrap_or(key);
            if let Some((p, _)) = by_prefix.get_key_value(prefix) {
                used.insert(p);
            }
            let n = match by_state.get_key_value(key) {
                Some((s, n)) => {
                    used.insert(s);
                    *n
                }
                None => *by_prefix
                    .get(prefix)
                    .ok_or_else(|| format!("state `{key}` has no theatre"))?,
            };
            of.insert(id, n);
        }
        if let Some(x) = by_prefix
            .keys()
            .chain(by_state.keys())
            .find(|k| !used.contains(*k))
        {
            return Err(format!("`{x}` matches no state of the map"));
        }
        Ok(Self { list, of })
    }

    /// The theatre of state `s`.
    pub fn of(&self, s: u16) -> Option<u8> {
        self.of.get(&s).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theatre(key: &str, prefixes: &[&str], states: &[&str]) -> TheatreDef {
        let own = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        TheatreDef {
            key: key.into(),
            continent: Continent::Europe,
            prefixes: own(prefixes),
            states: own(states),
        }
    }

    #[test]
    fn an_exception_beats_its_prefix() {
        let f = TheatresFile {
            theatres: vec![
                theatre("west", &["AAA"], &[]),
                theatre("east", &["BBB"], &["AAA-FAR"]),
            ],
        };
        let t = Theatres::resolve(&f, [(1, "AAA"), (2, "AAA-FAR"), (3, "BBB-X")]).unwrap();
        assert_eq!([t.of(1), t.of(2), t.of(3)], [Some(0), Some(1), Some(1)]);
    }

    #[test]
    fn what_does_not_match_the_map_is_an_error() {
        let f = |p: &[&str], s: &[&str]| TheatresFile {
            theatres: vec![theatre("west", p, s)],
        };
        let map = [(1, "AAA-X")];
        assert!(Theatres::resolve(&f(&["AAA"], &[]), map).is_ok());
        assert!(Theatres::resolve(&f(&[], &[]), map).is_err());
        assert!(Theatres::resolve(&f(&["AAA", "CCC"], &[]), map).is_err());
        assert!(Theatres::resolve(&f(&["AAA"], &["AAA-Y"]), map).is_err());
    }

    /// The saves keep a theatre by its number: the list only grows at its end.
    #[test]
    fn the_file_keeps_its_order() {
        let text = include_str!("../../../../data/map/theatres.ron");
        let f: TheatresFile = ron::from_str(text).unwrap();
        let keys: Vec<&str> = f.theatres.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "europe",
                "middle_east",
                "central_asia",
                "far_east",
                "south_asia",
                "southeast_asia",
                "north_africa",
                "sub_saharan_africa",
                "north_america",
                "caribbean",
                "south_america",
                "pacific",
            ]
        );
    }
}
