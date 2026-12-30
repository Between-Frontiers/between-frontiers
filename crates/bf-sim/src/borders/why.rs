//! Why a border operation or a treaty was not carried out.
//!
//! In the save a reason is the sentence it was before it had a type: [`Why`] writes itself as that
//! sentence and reads it back, so the format and the hash of a world with refusals stay as they
//! were. The sentences are therefore frozen: a changed one no longer reads what is already saved.
//! They are English of the file; the screen says each reason in its own language.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::scenario::Tag;

/// The reasons, each with its sentence; from one list the type, the writing, the reading and an
/// example of each. The fields are declared in the order the sentence names them.
macro_rules! reasons {
    ($($(#[$doc:meta])* $name:ident $({ $($field:ident: $ty:ty),+ })? = $text:literal,)+) => {
        /// Why a border operation or a treaty was not carried out, with tags and state keys.
        #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(from = "String", into = "String")]
        pub enum Why {
            $($(#[$doc])* $name $({ $($field: $ty),+ })?,)+
            /// An error of whoever wrote the rule or the data (a bad tag, a debt with no term), or
            /// a sentence no other reason reads.
            Other(String),
        }

        impl fmt::Display for Why {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$name $({ $($field),+ })? => write!(f, $text),)+
                    Self::Other(s) => f.write_str(s),
                }
            }
        }

        impl Why {
            /// Every reading of `s` that writes `s` again.
            fn readings(s: &str) -> Vec<Self> {
                let mut out = Vec::new();
                $({
                    #[allow(unused_mut, unused_variables)]
                    let read = |mut v: std::vec::IntoIter<&str>| -> Option<Self> {
                        Some(Self::$name $({ $($field: v.next()?.parse().ok()?),+ })?)
                    };
                    out.extend(values(s, $text).and_then(|v| read(v.into_iter())));
                })+
                out.retain(|w| w.to_string() == s);
                out
            }

            /// One of each reason but [`Why::Other`], about `state` and `country`: for the tests
            /// that must go through all of them.
            pub fn examples(state: &str, country: &str) -> Vec<Self> {
                vec![$(Self::$name $({
                    $($field: example(stringify!($field), state, country).parse().expect("an example")),+
                })?),+]
            }
        }
    };
}

reasons! {
    /// No country ever had this tag.
    Unknown { country: Tag } = "unknown tag {country}",
    /// The country ended, or was not born.
    Gone { country: Tag } = "{country} holds no state",
    /// The country that would be born is alive.
    Exists { country: Tag } = "{country} already holds states",
    NoState = "no state listed",
    StateTwice { state: String } = "state {state} listed twice",
    UnknownState { state: String } = "unknown state {state}",
    NotHeld { state: String, country: Tag } = "state {state} is not held by {country}",
    /// A cession of every state is an annexation, and is asked as one.
    CedesAll { country: Tag } = "{country} would give every state: annex it instead",
    FreesAll { country: Tag } = "{country} would free every state it holds",
    /// The heirs of a dissolution must share all the country holds.
    HeirsMiss { taken: usize, of: usize, country: Tag }
        = "the heirs take {taken} of the {of} states of {country}",
    CannotPay { country: Tag } = "{country} cannot pay it at sight",
    /// `clause` by its place in the proposal, from 0.
    OutsideLimits { clause: usize, param: String } = "clause {clause}: {param} outside its limits",
    /// A customs union already took the tariff between them to zero.
    UnionHolds { clause: usize } = "clause {clause} lowers a tariff a customs union took to zero",
    TariffAsLow { clause: usize } = "clause {clause} does not lower the tariff in force",
    /// An agreement in force, or another clause, already says it.
    AlreadyAgreed { clause: usize } = "clause {clause} is already agreed for as long",
}

impl Why {
    pub(crate) fn other(s: impl Into<String>) -> Self {
        Self::Other(s.into())
    }
}

impl From<String> for Why {
    /// The reason `s` says; [`Why::Other`] when none does, or when it can be read in two ways.
    fn from(s: String) -> Self {
        let mut read = Self::readings(&s);
        match read.pop() {
            Some(w) if read.is_empty() => w,
            _ => Self::Other(s),
        }
    }
}

impl From<Why> for String {
    fn from(w: Why) -> Self {
        w.to_string()
    }
}

/// What stands in `s` for each `{field}` of `text`, in order. `None` when `s` is not that sentence
/// or when it could be cut in more than one way.
fn values<'a>(s: &'a str, text: &str) -> Option<Vec<&'a str>> {
    let mut parts = text.split('{');
    let mut rest = s.strip_prefix(parts.next()?)?;
    let after: Vec<&str> = parts.filter_map(|p| Some(p.split_once('}')?.1)).collect();
    let Some((end, between)) = after.split_last() else {
        return rest.is_empty().then(Vec::new);
    };
    rest = rest.strip_suffix(end)?;
    let mut out = Vec::with_capacity(after.len());
    for sep in between {
        let (value, tail) = rest.split_once(sep)?;
        // Searched from the second byte of the first match on, so that two that overlap count.
        let next = rest.len() - tail.len() - sep.len() + sep.chars().next()?.len_utf8();
        if rest[next..].contains(sep) {
            return None;
        }
        out.push(value);
        rest = tail;
    }
    out.push(rest);
    Some(out)
}

fn example<'a>(field: &str, state: &'a str, country: &'a str) -> &'a str {
    match field {
        "state" => state,
        "country" => country,
        "param" => "amount",
        "taken" => "2",
        "of" => "3",
        "clause" => "1",
        other => panic!("no example for the field {other}"),
    }
}

#[cfg(test)]
mod tests {
    use laplace_schelling::save::{decode_snapshot, encode_snapshot};

    use super::*;

    /// What a save of before the type holds: the sentences as they were written then. A new reason
    /// needs no line here; one of these that changes breaks the saves.
    const SAVED: &[&str] = &[
        "unknown tag ZZZ",
        "ZZZ holds no state",
        "ZZZ already holds states",
        "no state listed",
        "state A listed twice",
        "unknown state A",
        "state A is not held by ZZZ",
        "ZZZ would give every state: annex it instead",
        "ZZZ would free every state it holds",
        "the heirs take 2 of the 3 states of ZZZ",
        "ZZZ cannot pay it at sight",
        "clause 1: amount outside its limits",
    ];

    #[test]
    fn every_reason_reads_back_as_itself() {
        for state in ["DEU-SL", "L’Aquila", "a \"b\", c", "São Tomé", "x: y"] {
            let all = Why::examples(state, "URY");
            for w in &all {
                let s = w.to_string();
                assert!(!s.contains(['{', '}']), "{s}");
                assert_eq!(&Why::from(s.clone()), w, "{s}");
                // Through the file too, quotes and all.
                let ron = ron::to_string(w).unwrap();
                assert_eq!(ron, ron::to_string(&s).unwrap());
                assert_eq!(&ron::from_str::<Why>(&ron).unwrap(), w);
                let save = encode_snapshot(w).unwrap();
                assert_eq!(save, encode_snapshot(&s).unwrap());
                assert_eq!(&decode_snapshot::<Why>(&save).unwrap(), w);
            }
        }
    }

    #[test]
    fn the_sentences_of_the_saves_stand() {
        let said: Vec<String> = Why::examples("A", "ZZZ")
            .iter()
            .map(Why::to_string)
            .collect();
        for s in SAVED {
            assert!(said.iter().any(|x| x == s), "{s}");
        }
    }

    /// Never a wrong reason: the sentence stays, whole.
    #[test]
    fn a_sentence_of_two_readings_is_none_of_them() {
        for s in [
            "state A is not held by B is not held by C",
            "unknown tag A holds no state",
            "the heirs take 02 of the 3 states of URY",
            "the heirs take many of the 3 states of URY",
            "bad tag 1",
            "",
        ] {
            let w = Why::from(s.to_owned());
            assert_eq!(w, Why::Other(s.into()));
            assert_eq!(w.to_string(), s);
        }
    }
}
