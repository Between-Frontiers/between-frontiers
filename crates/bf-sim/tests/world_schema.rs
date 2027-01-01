//! What a save holds may change only as [`CHANGES`] says. `tests/schema/world.txt` keeps the shape
//! of every type in it: this test compares it, and the shape of world version 128, with the types
//! of now, and names the line that is missing in `save_format/changes.rs` for each difference.
//!
//! With the lines in place, `BF_BLESS=1 cargo test -p bf-sim --test world_schema` writes the new
//! shape. It refuses while a line is missing. See `docs/saves.pt-BR.md`.

use std::path::PathBuf;

use bf_sim::game::{GameCommand, GameWorld};
use bf_sim::save_format::CHANGES;
use bf_sim::save_format::schema::{Container, Format, Schema, Variant, parse};
use laplace_schelling::command::Stamped;
use serde_reflection::{Tracer, TracerConfig};

#[path = "world_schema/type_names.rs"]
mod type_names;
use type_names::{Watched, shared_names};

fn schema() -> String {
    let mut tracer = Tracer::new(TracerConfig::default());
    // Each enum is traced once per variant; the world reaches them only through their first
    // variant. A new enum in the world shows up as missing variants: add it here.
    macro_rules! trace {
        ($($t:ty),* $(,)?) => {$(
            tracer
                .trace_simple_type::<Watched<$t>>()
                .unwrap_or_else(|e| panic!("tracing {}: {e}", stringify!($t)));
        )*};
    }
    trace!(
        GameWorld,
        bf_sim::save_format::CatalogKeys,
        Stamped<GameCommand>,
        GameCommand,
        bf_sim::war::moves::Destination,
        bf_sim::war::sea::FleetOrder,
        bf_sim::war::doctrine::Generation,
        bf_sim::econ::money::CentralBank,
        bf_sim::econ::bank::Door,
        bf_sim::treaty::Currency,
        bf_sim::borders::op::DebtTerm,
        bf_sim::polity::Enactor,
        bf_sim::house::Ask,
        bf_sim::house::Concession,
        bf_sim::house::Works,
        bf_sim::econ::migration::MigrationLaw,
        bf_sim::borders::op::Operation,
        bf_sim::treaty::Pledge,
        bf_sim::demography::Push,
        bf_sim::research::Stage,
        bf_sim::scenario::SubjectKind,
        bf_sim::demography::WaveEnd,
        bf_sim::foreign_capital::Handover,
        bf_sim::treaty::Side,
        bf_sim::treaty::ClauseKind,
        bf_sim::treaty::ArmsCategory,
        bf_sim::treaty::SupplyMode,
        bf_sim::treaty::SupplyPrice,
        bf_sim::treaty::Obligation,
        bf_sim::treaty::AgreementStatus,
        bf_sim::treaty::BreachCause,
        bf_sim::treaty_table::Outcome,
        bf_sim::treaty_table::ProposalAnswer,
        bf_sim::treaty::ValueTerm,
        bf_sim::borders::independence::Answer,
        bf_sim::borders::independence::How,
        bf_sim::econ::levers::SurplusUse,
        bf_sim::war::Stage,
        bf_sim::war::third::CallSide,
        bf_sim::war::fronts::Place,
        bf_sim::war::support::Fall,
        bf_sim::war::nuclear_use::Mode,
        bf_sim::econ::gold::Regime,
        bf_sim::econ::gold::Posture,
        bf_sim::econ::gold::GoldChoice,
        bf_sim::econ::gold::Change,
        bf_sim::war::sea::FleetMission,
        bf_sim::war::casus_belli::Source,
        bf_sim::econ::mood::MoodCause,
        bf_sim::slump::Held,
        bf_sim::delegation::Lever,
        bf_sim::delegation::Motive,
        bf_sim::delegation::RareAct,
        bf_sim::records::WarEnd,
        bf_sim::records::TransferKind,
        bf_sim::decisions::Decision,
        bf_sim::decisions::Ordered,
        bf_sim::econ::confidence::ContagionSource,
        bf_sim::strikes::StrikeAnswer,
        bf_sim::war::battles::BattleKind,
        bf_sim::war::battles::BattleEnd,
        bf_sim::war::contingents::Stand,
        bf_sim::war::refit::Pace,
        bf_sim::war::refit::Block,
    );
    let registry = tracer
        .registry()
        .unwrap_or_else(|e| panic!("add the enums to trace!: {e}"));
    let mut out = String::new();
    for (name, format) in &registry {
        out.push_str(&format!("{name}: {format:?}\n"));
    }
    out
}

type Fields = [(String, Format)];

/// The differences between a shape of before and the one of now that no line accounts for.
struct Compare<'a> {
    before: &'a Schema,
    now: &'a Schema,
    missing: Vec<String>,
}

impl Compare<'_> {
    fn all(mut self) -> Vec<String> {
        for (ty, before) in self.before {
            if let Some(now) = self.now.get(ty) {
                self.container(ty, before, now);
            }
        }
        self.missing.sort();
        self.missing.dedup();
        self.missing
    }

    fn container(&mut self, ty: &str, before: &Container, now: &Container) {
        match (before, now) {
            (Container::New(a), Container::New(b)) => {
                if !self.reads(a, b) {
                    self.missing.push(format!("{ty}: {a:?} became {b:?}"));
                }
            }
            (Container::Struct(a), Container::Struct(b)) => self.fields(ty, a, b),
            (Container::Enum(a), Container::Enum(b)) => {
                for (name, before) in a {
                    let name = renamed(ty, name);
                    match b.iter().find(|(n, _)| n == name) {
                        Some((_, now)) => self.variant(&format!("{ty}::{name}"), before, now),
                        None => self.missing.push(format!(
                            "{ty}::{name} is gone: keep the variant, or say in RENAMED which one \
                             stands for it"
                        )),
                    }
                }
            }
            _ => self.missing.push(format!("{ty} is another kind of type")),
        }
    }

    fn variant(&mut self, at: &str, before: &Variant, now: &Variant) {
        let same = match (before, now) {
            (Variant::Unit, Variant::Unit) => true,
            (Variant::New(a), Variant::New(b)) => self.reads(a, b),
            (Variant::Tuple(a), Variant::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| self.reads(a, b))
            }
            (Variant::Struct(a), Variant::Struct(b)) => {
                self.fields(at, a, b);
                true
            }
            _ => false,
        };
        if !same {
            self.missing.push(format!(
                "{at} holds something else now: make it a new variant and keep this one"
            ));
        }
    }

    fn fields(&mut self, ty: &str, before: &Fields, now: &Fields) {
        let named = |fields: &Fields, name: &str| fields.iter().any(|(n, _)| n == name);
        for (name, a) in before {
            let to = renamed(ty, name);
            match now.iter().find(|(n, _)| n == to) {
                Some((_, b)) if self.reads(a, b) => {}
                Some((_, b)) => self.missing.push(format!(
                    "{ty}.{to}: {a:?} became {b:?}. Give the new field another name, and list \
                     this one in RETIRED and the new one in ADDED"
                )),
                None if (CHANGES.retired.iter()).any(|r| r.ty == ty && r.field == name) => {}
                None => self.missing.push(format!(
                    "{ty}.{name} is gone: list it in RETIRED or RENAMED"
                )),
            }
        }
        for (name, _) in now {
            let new = !named(before, name) && !before.iter().any(|(n, _)| renamed(ty, n) == name);
            if new && !(CHANGES.added.iter()).any(|a| a.ty == ty && a.field == name) {
                self.missing.push(format!(
                    "{ty}.{name} is new: give it a serde default and list it in ADDED"
                ));
            }
        }
    }

    /// A value written as `a` reads as `b`.
    fn reads(&mut self, a: &Format, b: &Format) -> bool {
        match (a, b) {
            (Format::Named(x), Format::Named(y)) if x != y => {
                // The names of types are not looked at when reading: one may change its own.
                let (Some(before), Some(now)) = (self.before.get(x), self.now.get(y)) else {
                    return false;
                };
                if self.now.contains_key(x) || self.before.contains_key(y) {
                    return false;
                }
                self.container(y, before, now);
                true
            }
            (Format::Option(a), Format::Option(b)) | (Format::Seq(a), Format::Seq(b)) => {
                self.reads(a, b)
            }
            (Format::Map(k, v), Format::Map(l, w)) => self.reads(k, l) && self.reads(v, w),
            (Format::Array(a, n), Format::Array(b, m)) => n == m && self.reads(a, b),
            (Format::Tuple(a), Format::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| self.reads(a, b))
            }
            _ => a == b || widens(a, b),
        }
    }
}

/// Every integer `a` holds, `b` holds.
fn widens(a: &Format, b: &Format) -> bool {
    // The bits of the value, and whether there is one for the sign.
    let size = |f: &Format| match f {
        Format::U8 => Some((8, false)),
        Format::U16 => Some((16, false)),
        Format::U32 => Some((32, false)),
        Format::U64 => Some((64, false)),
        Format::I8 => Some((7, true)),
        Format::I16 => Some((15, true)),
        Format::I32 => Some((31, true)),
        Format::I64 => Some((63, true)),
        _ => None,
    };
    matches!((size(a), size(b)), (Some((n, s)), Some((m, t))) if n <= m && (t || !s))
}

fn renamed<'a>(ty: &str, name: &'a str) -> &'a str {
    (CHANGES.renamed.iter())
        .find(|r| r.ty == ty && r.from == name)
        .map_or(name, |r| r.to)
}

fn missing(before: &Schema, now: &Schema) -> Vec<String> {
    Compare {
        before,
        now,
        missing: Vec::new(),
    }
    .all()
}

/// The names of the fields (or variants) of `ty`, written `Enum::Variant` for a variant's fields.
fn names(schema: &Schema, ty: &str) -> Vec<String> {
    let first = |fields: &Fields| fields.iter().map(|(n, _)| n.clone()).collect();
    match ty.split_once("::") {
        Some((ty, variant)) => match schema.get(ty) {
            Some(Container::Enum(v)) => match v.iter().find(|(n, _)| n == variant) {
                Some((_, Variant::Struct(fields))) => first(fields),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        },
        None => match schema.get(ty) {
            Some(Container::Struct(fields)) => first(fields),
            Some(Container::Enum(v)) => v.iter().map(|(n, _)| n.clone()).collect(),
            _ => Vec::new(),
        },
    }
}

/// The lines of `now` that are not in `before`, and what `before` had that `now` does not.
fn changed(before: &str, now: &str) -> String {
    let not_in = |a: &str, b: &str, mark: &str| -> String {
        let has: std::collections::BTreeSet<&str> = b.lines().collect();
        (a.lines().filter(|l| !has.contains(l)))
            .map(|l| format!("{mark} {l}\n"))
            .collect()
    };
    not_in(now, before, "+") + &not_in(before, now, "-")
}

#[test]
fn every_change_to_what_a_save_holds_is_listed() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/schema");
    let text = schema();
    let now = parse(&text).unwrap();
    // A line about a type or a field that is not there says nothing: a slip in the name.
    let there = |ty: &str, field: &str| names(&now, ty).iter().any(|n| n == field);
    for a in CHANGES.added {
        assert!(there(a.ty, a.field), "ADDED: no {}.{}", a.ty, a.field);
    }
    for r in CHANGES.renamed {
        assert!(there(r.ty, r.to), "RENAMED: no {}.{}", r.ty, r.to);
    }
    for r in CHANGES.retired {
        assert!(
            !there(r.ty, r.field),
            "RETIRED: {}.{} is there",
            r.ty,
            r.field
        );
    }

    let blessed = dir.join("world.txt");
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    let mut lines = Vec::new();
    for file in ["world-v128.txt", "world.txt"] {
        lines.extend(missing(&parse(&read(file)).unwrap(), &now));
    }
    lines.sort();
    lines.dedup();
    assert!(
        lines.is_empty(),
        "the saves of before would no longer read. In crates/bf-sim/src/save_format/changes.rs:\n{}",
        lines.join("\n")
    );
    // A checkout on Windows may turn the file's line ends into CRLF.
    if read("world.txt").replace("\r\n", "\n") != text {
        assert!(
            std::env::var_os("BF_BLESS").is_some(),
            "every change is listed; write the new shape with BF_BLESS=1 cargo test -p bf-sim \
             --test world_schema\n{}",
            changed(&read("world.txt"), &text)
        );
        std::fs::write(&blessed, text).unwrap();
    }
}

/// The schema knows a type by the name serde gives it, and two enums of one name come out as one,
/// with the variants of whichever was met first: a save of version 128 read a crisis's stage as a
/// technology's. Give one of them another with `#[serde(rename = "...")]`.
#[test]
fn no_two_types_a_save_holds_share_a_name() {
    schema();
    let shared = shared_names();
    assert!(
        shared.is_empty(),
        "types saved under one name:\n{shared:#?}"
    );
}

#[test]
fn two_types_of_one_name_are_told() {
    mod other {
        #[derive(serde::Serialize, serde::Deserialize)]
        pub enum Stage {
            Waiting,
            Refused,
        }
    }
    #[derive(serde::Serialize, serde::Deserialize)]
    enum Stage {
        Unknown,
        Science,
    }
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Holds {
        of: Option<Vec<(u8, Stage)>>,
        again: Stage,
        by_year: std::collections::BTreeMap<i32, Option<other::Stage>>,
    }
    let trace = || {
        let mut tracer = Tracer::new(TracerConfig::default());
        tracer.trace_simple_type::<Watched<Stage>>().unwrap();
        shared_names().is_empty().then_some(()).unwrap();
        tracer.trace_simple_type::<Watched<Holds>>().unwrap();
    };
    trace();
    let shared = shared_names();
    assert_eq!(shared.keys().collect::<Vec<_>>(), [&"Stage"]);
    assert_eq!(shared["Stage"].len(), 2, "{shared:#?}");
}

#[test]
fn a_difference_without_its_line_is_named() {
    let of = |fields: &str| parse(&format!("A: Struct([{fields}])\n")).unwrap();
    let field = |name: &str, shape: &str| format!("Named {{ name: \"{name}\", value: {shape} }}");
    let before = of(&field("x", "U16"));
    assert!(missing(&before, &before).is_empty());
    assert!(missing(&before, &of(&field("x", "U32"))).is_empty());
    assert!(missing(&before, &of(&field("x", "I32"))).is_empty());
    for shape in ["U8", "I16", "Str", "Option(U16)"] {
        let lines = missing(&before, &of(&field("x", shape)));
        assert!(lines[0].starts_with("A.x: U16 became"), "{lines:?}");
    }
    let lines = missing(&before, &of(&field("y", "U16")));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with("A.x is gone") && lines[1].starts_with("A.y is new"));

    let of = |variants: &str| parse(&format!("E: Enum({{{variants}}})\n")).unwrap();
    let before = of("0: Named { name: \"P\", value: Unit }");
    // One more, even before the others: they are read by name.
    let more = "0: Named { name: \"Q\", value: Unit }, 1: Named { name: \"P\", value: Unit }";
    assert!(missing(&before, &of(more)).is_empty());
    for other in [
        "{ name: \"Q\", value: Unit }",
        "{ name: \"P\", value: NewType(U8) }",
    ] {
        assert_eq!(missing(&before, &of(&format!("0: Named {other}"))).len(), 1);
    }
}
