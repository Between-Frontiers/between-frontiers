//! Reads the world of version 128, the last one written in postcard, into today's types.
//!
//! Postcard writes values one after the other and says nothing about them, so its bytes only read
//! with the types that wrote them. The schema of version 128 stands for those types: [`Saved`]
//! follows it over the bytes and hands serde the same values with their names, which
//! [`named`] writes and reads back into the world of now, under the same rules as any save
//! ([`super::CHANGES`]). A field added since needs no frozen copy of what it was added to.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use laplace_schelling::named::{self, Differences, NamedError};
use laplace_schelling::save::SaveError;
use serde::ser::{
    Error, Serialize, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleVariant, Serializer,
};

use super::schema::{Container, Format, Variant, parse};
use crate::game::GameWorld;

const SCHEMA: &str = include_str!("../../tests/schema/world-v128.txt");

type Types = BTreeMap<&'static str, &'static Container>;

/// The types of version 128. They live as long as the program: serde takes only static names.
fn types() -> &'static Types {
    static TYPES: OnceLock<Types> = OnceLock::new();
    TYPES.get_or_init(|| {
        let schema = Box::leak(Box::new(parse(SCHEMA).expect("the schema of version 128")));
        schema.iter().map(|(k, v)| (k.as_str(), v)).collect()
    })
}

/// Reads the world of version 128 in `body`.
pub(super) fn read(body: &[u8]) -> Result<(GameWorld, Differences), SaveError> {
    let malformed = |e: NamedError| SaveError::Malformed(format!("snapshot: {e}"));
    let left = Cell::new(body);
    let world = Saved {
        bytes: &left,
        shape: Shape::Type("GameWorld"),
    };
    let bytes = named::to_vec(&world).map_err(malformed)?;
    // What postcard always did: bytes after the value are not looked at.
    named::from_slice(&bytes, &super::CHANGES).map_err(malformed)
}

/// How many of the bytes are version 128's world: the fields that came after it follow them when
/// today's world is written in postcard.
pub(super) fn length(body: &[u8]) -> Result<usize, SaveError> {
    let left = Cell::new(body);
    let world = Saved {
        bytes: &left,
        shape: Shape::Type("GameWorld"),
    };
    named::to_vec(&world).map_err(|e| SaveError::Encode(e.to_string()))?;
    Ok(body.len() - left.get().len())
}

#[derive(Clone, Copy)]
enum Shape {
    Type(&'static str),
    Of(&'static Format),
}

/// The next value of the bytes, of a known shape. Serializing it takes it from them.
#[derive(Clone, Copy)]
struct Saved<'a> {
    bytes: &'a Cell<&'a [u8]>,
    shape: Shape,
}

impl<'a> Saved<'a> {
    fn of(&self, format: &'static Format) -> Self {
        Self {
            bytes: self.bytes,
            shape: Shape::Of(format),
        }
    }

    fn take<E: Error, const N: usize>(&self) -> Result<[u8; N], E> {
        let (head, rest) = (self.bytes.get().split_first_chunk())
            .ok_or_else(|| E::custom("the data ends in the middle of a value"))?;
        self.bytes.set(rest);
        Ok(*head)
    }

    fn flag<E: Error>(&self) -> Result<bool, E> {
        match self.take::<E, 1>()? {
            [0] => Ok(false),
            [1] => Ok(true),
            [b] => Err(E::custom(format!("{b} where 0 or 1 comes"))),
        }
    }

    fn varint<E: Error>(&self) -> Result<u64, E> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let [b] = self.take::<E, 1>()?;
            v |= u64::from(b & 0x7f) << shift;
            if b < 0x80 {
                return Ok(v);
            }
        }
        Err(E::custom("an integer longer than 64 bits"))
    }

    fn unsigned<E: Error, T: TryFrom<u64>>(&self) -> Result<T, E> {
        T::try_from(self.varint()?).map_err(|_| E::custom("an integer too large for its type"))
    }

    /// Zigzag: the sign in the last bit.
    fn signed<E: Error, T: TryFrom<i64>>(&self) -> Result<T, E> {
        let v = self.varint()?;
        let v = (v >> 1) as i64 ^ -((v & 1) as i64);
        T::try_from(v).map_err(|_| E::custom("an integer too large for its type"))
    }

    fn text<E: Error>(&self) -> Result<&'a str, E> {
        let n = self.unsigned()?;
        let (head, rest) = (self.bytes.get().split_at_checked(n))
            .ok_or_else(|| E::custom("the data ends in the middle of a text"))?;
        self.bytes.set(rest);
        core::str::from_utf8(head).map_err(E::custom)
    }

    fn tuple<S: Serializer>(
        &self,
        s: S,
        len: usize,
        items: impl Iterator<Item = &'static Format>,
    ) -> Result<S::Ok, S::Error> {
        let mut out = s.serialize_tuple(len)?;
        for item in items {
            out.serialize_element(&self.of(item))?;
        }
        out.end()
    }

    fn container<S: Serializer>(&self, s: S, name: &'static str) -> Result<S::Ok, S::Error> {
        match types().get(name) {
            Some(Container::New(inner)) => s.serialize_newtype_struct(name, &self.of(inner)),
            Some(Container::Struct(fields)) => {
                let mut out = s.serialize_struct(name, fields.len())?;
                for (field, format) in fields {
                    out.serialize_field(field, &self.of(format))?;
                }
                out.end()
            }
            Some(Container::Enum(variants)) => self.variant(s, name, variants),
            None => Err(S::Error::custom(format!("no type `{name}` in version 128"))),
        }
    }

    fn variant<S: Serializer>(
        &self,
        s: S,
        ty: &'static str,
        variants: &'static [(String, Variant)],
    ) -> Result<S::Ok, S::Error> {
        let index: u32 = self.unsigned()?;
        let Some((name, shape)) = variants.get(index as usize) else {
            return Err(S::Error::custom(format!(
                "`{ty}` has no variant {index} in version 128"
            )));
        };
        match shape {
            Variant::Unit => s.serialize_unit_variant(ty, index, name),
            Variant::New(inner) => s.serialize_newtype_variant(ty, index, name, &self.of(inner)),
            Variant::Tuple(items) => {
                let mut out = s.serialize_tuple_variant(ty, index, name, items.len())?;
                for item in items {
                    out.serialize_field(&self.of(item))?;
                }
                out.end()
            }
            Variant::Struct(fields) => {
                let mut out = s.serialize_struct_variant(ty, index, name, fields.len())?;
                for (field, format) in fields {
                    out.serialize_field(field, &self.of(format))?;
                }
                out.end()
            }
        }
    }
}

impl Serialize for Saved<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let format = match self.shape {
            Shape::Type(name) => return self.container(s, name),
            Shape::Of(format) => format,
        };
        match format {
            Format::Named(name) => self.container(s, name),
            Format::Bool => s.serialize_bool(self.flag()?),
            Format::I8 => s.serialize_i8(self.take::<_, 1>()?[0] as i8),
            Format::U8 => s.serialize_u8(self.take::<_, 1>()?[0]),
            Format::I16 => s.serialize_i16(self.signed()?),
            Format::I32 => s.serialize_i32(self.signed()?),
            Format::I64 => s.serialize_i64(self.signed()?),
            Format::U16 => s.serialize_u16(self.unsigned()?),
            Format::U32 => s.serialize_u32(self.unsigned()?),
            Format::U64 => s.serialize_u64(self.unsigned()?),
            Format::F32 => s.serialize_f32(f32::from_le_bytes(self.take()?)),
            Format::F64 => s.serialize_f64(f64::from_le_bytes(self.take()?)),
            Format::Str => s.serialize_str(self.text()?),
            Format::Option(inner) => {
                if self.flag()? {
                    s.serialize_some(&self.of(inner))
                } else {
                    s.serialize_none()
                }
            }
            Format::Seq(item) => {
                let n = self.unsigned()?;
                let mut out = s.serialize_seq(Some(n))?;
                for _ in 0..n {
                    out.serialize_element(&self.of(item))?;
                }
                out.end()
            }
            Format::Map(key, value) => {
                let n = self.unsigned()?;
                let mut out = s.serialize_map(Some(n))?;
                for _ in 0..n {
                    out.serialize_entry(&self.of(key), &self.of(value))?;
                }
                out.end()
            }
            Format::Tuple(items) => self.tuple(s, items.len(), items.iter()),
            Format::Array(item, n) => self.tuple(s, *n, std::iter::repeat_n(&**item, *n)),
        }
    }
}
