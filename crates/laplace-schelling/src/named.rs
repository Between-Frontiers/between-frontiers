//! Named encoding: the bytes of a save say what each value is.
//!
//! Every struct field and enum variant is written with its name, so a type can gain, lose, rename
//! or reorder fields and still read what an earlier build wrote. The names are written once, in a
//! table at the front; the values refer to them by number, which keeps the size near a positional
//! encoding once compressed.
//!
//! ```text
//! | n variant names | name ... | n shapes | shape: struct name, n fields, field name ... | value |
//! ```
//!
//! A value starts with a one-byte tag. Lengths and integers are LEB128 varints; negative integers
//! are stored complemented.
//!
//! # What changed since the save was written
//!
//! Reading is strict: nothing is filled in or dropped unless [`Changes`] says so, one entry per
//! field, each with its reason.
//!
//! | In the save | In this build | Reads when |
//! |---|---|---|
//! | no field | field | [`Added`] lists it, and serde has a default for it |
//! | field | no field | [`Retired`] lists it; the value is skipped |
//! | `old` | `new` | [`Renamed`] lists it |
//! | variant | no variant | [`Renamed`] lists it |
//!
//! Anything else is a [`NamedError`] with the path of the value. [`from_slice`] also returns the
//! [`Differences`] it accepted: with none, the value read is exactly the value written.

use core::fmt;
use std::collections::{BTreeSet, HashMap, HashSet};

use serde::de::{self, DeserializeOwned, DeserializeSeed, Visitor};
use serde::ser::{self, Serialize};

/// Nesting accepted when reading. A save is a few levels deep; damaged bytes could ask for
/// millions, and each is a call on the stack.
const MAX_DEPTH: u32 = 128;

/// Names a table may hold, those of variants, structs and fields together. The types of the
/// program make the table, not what happens in it: a world has a few thousand.
const MAX_TABLE: usize = 1 << 16;

/// Memory the lists of a value may take, in bytes: an element can be written in one byte and take
/// hundreds when read, so the length of the bytes bounds nothing. Some ten times a world's.
pub const MAX_MEMORY: usize = 1 << 30;

const NONE: u8 = 0;
const SOME: u8 = 1;
const FALSE: u8 = 2;
const TRUE: u8 = 3;
const POSITIVE: u8 = 4;
const NEGATIVE: u8 = 5;
const F32: u8 = 6;
const F64: u8 = 7;
const STR: u8 = 8;
const SEQ: u8 = 9;
const MAP: u8 = 10;
const STRUCT: u8 = 11;
const UNIT_VARIANT: u8 = 12;
const VARIANT: u8 = 13;
/// The mark of no value: a type may not leave a field out (`skip_serializing_if`), since the save
/// could not tell it from one that was lost.
const UNUSED: u8 = 14;
const UNIT: u8 = 15;
/// The tags from here on are the integers 0 to 239 themselves.
const SMALL: u8 = 16;

/// A field that saves written before it do not have.
#[derive(Clone, Copy, Debug)]
pub struct Added {
    /// Struct name; for the fields of an enum's variant, `Enum::Variant`.
    pub ty: &'static str,
    /// Field name.
    pub field: &'static str,
    /// Why its serde default leaves the world as it was.
    pub why: &'static str,
}

/// A field that saves have and this build no longer does.
#[derive(Clone, Copy, Debug)]
pub struct Retired {
    /// Struct name; for the fields of an enum's variant, `Enum::Variant`.
    pub ty: &'static str,
    /// Field name in the save.
    pub field: &'static str,
    /// Why its value can be dropped.
    pub why: &'static str,
}

/// A field or a variant with another name in earlier saves.
#[derive(Clone, Copy, Debug)]
pub struct Renamed {
    /// Struct name (`Enum::Variant` for a variant's fields), or the enum's name for a variant.
    pub ty: &'static str,
    /// Name in the save.
    pub from: &'static str,
    /// Name now.
    pub to: &'static str,
}

/// Every accepted difference between the types of earlier saves and today's.
#[derive(Clone, Copy, Debug, Default)]
pub struct Changes {
    /// Fields that earlier saves lack.
    pub added: &'static [Added],
    /// Fields that only earlier saves have.
    pub retired: &'static [Retired],
    /// Fields and variants renamed since.
    pub renamed: &'static [Renamed],
}

impl Changes {
    /// No difference accepted.
    pub const NONE: Self = Self {
        added: &[],
        retired: &[],
        renamed: &[],
    };
}

/// The listed changes a read went through, as `Type.field`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Differences {
    /// Fields filled in with their default.
    pub added: BTreeSet<String>,
    /// Fields skipped.
    pub retired: BTreeSet<String>,
}

impl Differences {
    /// The value read is the value written, field by field.
    pub fn is_exact(&self) -> bool {
        self.added.is_empty() && self.retired.is_empty()
    }

    /// Adds those of another part of the same save.
    pub fn merge(&mut self, other: Self) {
        self.added.extend(other.added);
        self.retired.extend(other.retired);
    }
}

/// Why a value could not be written or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedError(Box<Inner>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Inner {
    /// From the value outwards.
    path: Vec<Step>,
    why: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Field(String),
    Item(usize),
    Variant(String),
}

impl NamedError {
    fn new(why: impl Into<String>) -> Self {
        Self(Box::new(Inner {
            path: Vec::new(),
            why: why.into(),
        }))
    }

    fn truncated() -> Self {
        Self::new("the data ends in the middle of a value")
    }

    fn at(mut self, step: Step) -> Self {
        self.0.path.push(step);
        self
    }
}

impl fmt::Display for NamedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, step) in self.0.path.iter().rev().enumerate() {
            match step {
                Step::Field(name) if i == 0 => write!(f, "{name}")?,
                Step::Field(name) => write!(f, ".{name}")?,
                Step::Item(n) => write!(f, "[{n}]")?,
                Step::Variant(name) => write!(f, "({name})")?,
            }
        }
        if !self.0.path.is_empty() {
            f.write_str(": ")?;
        }
        f.write_str(&self.0.why)
    }
}

impl std::error::Error for NamedError {}

impl ser::Error for NamedError {
    fn custom<T: fmt::Display>(why: T) -> Self {
        Self::new(why.to_string())
    }
}

impl de::Error for NamedError {
    fn custom<T: fmt::Display>(why: T) -> Self {
        Self::new(why.to_string())
    }
}

type Result<T> = core::result::Result<T, NamedError>;

// ------------------------------------------------------------------------------------- writing

/// Encodes a value.
pub fn to_vec<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>> {
    let mut writer = Writer::default();
    value.serialize(&mut writer)?;
    let fields = writer.shapes.iter().map(|s| s.fields.len());
    if writer.names.len() + writer.shapes.len() + fields.sum::<usize>() > MAX_TABLE {
        return Err(too_many_names());
    }
    let mut out = Vec::new();
    put(&mut out, writer.names.len() as u64);
    for name in &writer.names {
        put_str(&mut out, name);
    }
    put(&mut out, writer.shapes.len() as u64);
    for shape in &writer.shapes {
        put_str(&mut out, shape.name);
        put(&mut out, shape.fields.len() as u64);
        for field in &shape.fields {
            put_str(&mut out, field);
        }
    }
    out.extend_from_slice(&writer.out);
    Ok(out)
}

fn too_many_names() -> NamedError {
    NamedError::new(format!("a table of more than {MAX_TABLE} names"))
}

fn put(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    put(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

/// Where a static name lies: a quick key for it. Two copies of a name have two keys, so a miss
/// falls back to comparing the text; the numbers given never depend on the addresses.
type NameKey = (*const u8, usize);

fn key(name: &'static str) -> NameKey {
    (name.as_ptr(), name.len())
}

/// A struct as written: its name and its fields, in order.
struct Shape {
    name: &'static str,
    fields: Vec<&'static str>,
}

#[derive(Default)]
struct Writer {
    out: Vec<u8>,
    names: Vec<&'static str>,
    name_ids: HashMap<NameKey, u16>,
    shapes: Vec<Shape>,
    /// The last shape written under each struct name: the guess for the next one.
    last: HashMap<NameKey, u16>,
}

impl Writer {
    fn name(&mut self, name: &'static str) -> Result<u16> {
        if let Some(&id) = self.name_ids.get(&key(name)) {
            return Ok(id);
        }
        let at = self
            .names
            .iter()
            .position(|n| *n == name)
            .unwrap_or_else(|| {
                self.names.push(name);
                self.names.len() - 1
            });
        let id = u16::try_from(at).map_err(|_| NamedError::new("too many variant names"))?;
        self.name_ids.insert(key(name), id);
        Ok(id)
    }

    fn uint(&mut self, v: u64) {
        if v < u64::from(u8::MAX - SMALL) + 1 {
            self.out.push(SMALL + v as u8);
        } else {
            self.out.push(POSITIVE);
            put(&mut self.out, v);
        }
    }

    fn variant(&mut self, name: &'static str) -> Result<()> {
        let id = self.name(name)?;
        self.out.push(VARIANT);
        put(&mut self.out, id.into());
        Ok(())
    }

    fn open(&mut self, name: &'static str) -> StructWriter<'_> {
        self.out.push(STRUCT);
        let at = self.out.len();
        // The shape's number goes here once the fields are known.
        self.out.extend_from_slice(&[0, 0]);
        StructWriter {
            name,
            at,
            guess: self.last.get(&key(name)).copied(),
            written: 0,
            fields: Vec::new(),
            writer: self,
        }
    }
}

struct StructWriter<'a> {
    writer: &'a mut Writer,
    name: &'static str,
    at: usize,
    /// The shape the fields have followed so far.
    guess: Option<u16>,
    written: usize,
    /// The fields, once the guess failed.
    fields: Vec<&'static str>,
}

impl StructWriter<'_> {
    fn key(&mut self, field: &'static str) {
        if let Some(guess) = self.guess {
            let fields = &self.writer.shapes[usize::from(guess)].fields;
            if fields.get(self.written) == Some(&field) {
                self.written += 1;
                return;
            }
            self.fields = fields[..self.written].to_vec();
            self.guess = None;
        }
        self.fields.push(field);
        self.written += 1;
    }

    fn close(self) -> Result<()> {
        let shapes = &mut self.writer.shapes;
        let fields = match self.guess.map(usize::from) {
            Some(guess) if shapes[guess].fields.len() == self.written => {
                self.writer.out[self.at..self.at + 2]
                    .copy_from_slice(&(guess as u16).to_le_bytes());
                return Ok(());
            }
            Some(guess) => shapes[guess].fields[..self.written].to_vec(),
            None => self.fields,
        };
        let at = shapes
            .iter()
            .position(|s| s.name == self.name && s.fields == fields)
            .unwrap_or_else(|| {
                shapes.push(Shape {
                    name: self.name,
                    fields,
                });
                shapes.len() - 1
            });
        let id = u16::try_from(at).map_err(|_| NamedError::new("too many struct shapes"))?;
        self.writer.last.insert(key(self.name), id);
        self.writer.out[self.at..self.at + 2].copy_from_slice(&id.to_le_bytes());
        Ok(())
    }

    fn field<T: ?Sized + Serialize>(&mut self, name: &'static str, value: &T) -> Result<()> {
        self.key(name);
        value
            .serialize(&mut *self.writer)
            .map_err(|e| e.at(Step::Field(name.to_owned())))
    }
}

fn left_out(field: &'static str) -> NamedError {
    NamedError::new(format!("the field `{field}` would be left out of the save"))
}

fn no_value() -> NamedError {
    NamedError::new("a mark that no value has")
}

impl ser::SerializeStruct for StructWriter<'_> {
    type Ok = ();
    type Error = NamedError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, k: &'static str, v: &T) -> Result<()> {
        self.field(k, v)
    }

    fn skip_field(&mut self, k: &'static str) -> Result<()> {
        Err(left_out(k))
    }

    fn end(self) -> Result<()> {
        self.close()
    }
}

impl ser::SerializeStructVariant for StructWriter<'_> {
    type Ok = ();
    type Error = NamedError;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, k: &'static str, v: &T) -> Result<()> {
        self.field(k, v)
    }

    fn skip_field(&mut self, k: &'static str) -> Result<()> {
        Err(left_out(k))
    }

    fn end(self) -> Result<()> {
        self.close()
    }
}

macro_rules! write_unsigned {
    ($($f:ident $t:ty),*) => {$(
        fn $f(self, v: $t) -> Result<()> {
            self.uint(u64::from(v));
            Ok(())
        }
    )*};
}

macro_rules! write_signed {
    ($($f:ident $t:ty),*) => {$(
        fn $f(self, v: $t) -> Result<()> {
            self.serialize_i64(i64::from(v))
        }
    )*};
}

impl<'a> ser::Serializer for &'a mut Writer {
    type Ok = ();
    type Error = NamedError;
    type SerializeSeq = Self;
    type SerializeTuple = Self;
    type SerializeTupleStruct = Self;
    type SerializeTupleVariant = Self;
    type SerializeMap = Self;
    type SerializeStruct = StructWriter<'a>;
    type SerializeStructVariant = StructWriter<'a>;

    fn is_human_readable(&self) -> bool {
        false
    }

    write_unsigned!(serialize_u8 u8, serialize_u16 u16, serialize_u32 u32, serialize_u64 u64);
    write_signed!(serialize_i8 i8, serialize_i16 i16, serialize_i32 i32);

    fn serialize_bool(self, v: bool) -> Result<()> {
        self.out.push(if v { TRUE } else { FALSE });
        Ok(())
    }

    fn serialize_i64(self, v: i64) -> Result<()> {
        if v >= 0 {
            self.uint(v as u64);
        } else {
            self.out.push(NEGATIVE);
            put(&mut self.out, !(v as u64));
        }
        Ok(())
    }

    fn serialize_f32(self, v: f32) -> Result<()> {
        self.out.push(F32);
        self.out.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_f64(self, v: f64) -> Result<()> {
        self.out.push(F64);
        self.out.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }

    fn serialize_char(self, v: char) -> Result<()> {
        self.serialize_str(v.encode_utf8(&mut [0; 4]))
    }

    fn serialize_str(self, v: &str) -> Result<()> {
        self.out.push(STR);
        put_str(&mut self.out, v);
        Ok(())
    }

    fn serialize_bytes(self, _: &[u8]) -> Result<()> {
        Err(NamedError::new("raw bytes have no place in a save"))
    }

    fn serialize_none(self) -> Result<()> {
        self.out.push(NONE);
        Ok(())
    }

    fn serialize_some<T: ?Sized + Serialize>(self, v: &T) -> Result<()> {
        self.out.push(SOME);
        v.serialize(self)
    }

    fn serialize_unit(self) -> Result<()> {
        self.out.push(UNIT);
        Ok(())
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<()> {
        self.serialize_unit()
    }

    fn serialize_unit_variant(self, _: &'static str, _: u32, v: &'static str) -> Result<()> {
        let id = self.name(v)?;
        self.out.push(UNIT_VARIANT);
        put(&mut self.out, id.into());
        Ok(())
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _: &'static str, v: &T) -> Result<()> {
        v.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        v: &T,
    ) -> Result<()> {
        self.variant(variant)?;
        v.serialize(self)
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Self> {
        let len = len.ok_or_else(|| NamedError::new("a list of unknown length"))?;
        self.out.push(SEQ);
        put(&mut self.out, len as u64);
        Ok(self)
    }

    fn serialize_tuple(self, len: usize) -> Result<Self> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(self, _: &'static str, len: usize) -> Result<Self> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        len: usize,
    ) -> Result<Self> {
        self.variant(variant)?;
        self.serialize_seq(Some(len))
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Self> {
        let len = len.ok_or_else(|| NamedError::new("a map of unknown length"))?;
        self.out.push(MAP);
        put(&mut self.out, len as u64);
        Ok(self)
    }

    fn serialize_struct(self, name: &'static str, _: usize) -> Result<StructWriter<'a>> {
        Ok(self.open(name))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<StructWriter<'a>> {
        self.variant(variant)?;
        Ok(self.open(variant))
    }
}

macro_rules! write_items {
    ($($t:ident $f:ident),*) => {$(
        impl ser::$t for &mut Writer {
            type Ok = ();
            type Error = NamedError;

            fn $f<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<()> {
                v.serialize(&mut **self)
            }

            fn end(self) -> Result<()> {
                Ok(())
            }
        }
    )*};
}

write_items!(
    SerializeSeq serialize_element,
    SerializeTuple serialize_element,
    SerializeTupleStruct serialize_field,
    SerializeTupleVariant serialize_field
);

impl ser::SerializeMap for &mut Writer {
    type Ok = ();
    type Error = NamedError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<()> {
        v.serialize(&mut **self)
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<()> {
        v.serialize(&mut **self)
    }

    fn end(self) -> Result<()> {
        Ok(())
    }
}

// ------------------------------------------------------------------------------------- reading

/// Decodes a value written by [`to_vec`], accepting only the differences `changes` lists.
pub fn from_slice<T: DeserializeOwned>(
    bytes: &[u8],
    changes: &Changes,
) -> Result<(T, Differences)> {
    from_slice_within(bytes, changes, MAX_MEMORY)
}

/// [`from_slice`] with at most `memory` bytes for the elements of the lists.
pub fn from_slice_within<T: DeserializeOwned>(
    bytes: &[u8],
    changes: &Changes,
    memory: usize,
) -> Result<(T, Differences)> {
    let mut rest = bytes;
    let table = Table::read(&mut rest)?;
    let mut reader = Reader {
        bytes: rest,
        plans: vec![Vec::new(); table.shapes.len()],
        table: &table,
        changes,
        differences: Differences::default(),
        depth: 0,
        memory,
    };
    let value = T::deserialize(&mut reader)?;
    if !reader.bytes.is_empty() {
        return Err(NamedError::new(format!(
            "{} bytes left over after the value",
            reader.bytes.len()
        )));
    }
    Ok((value, reader.differences))
}

fn byte(bytes: &mut &[u8]) -> Result<u8> {
    let (&first, rest) = bytes.split_first().ok_or_else(NamedError::truncated)?;
    *bytes = rest;
    Ok(first)
}

fn array<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N]> {
    let (head, rest) = bytes
        .split_first_chunk()
        .ok_or_else(NamedError::truncated)?;
    *bytes = rest;
    Ok(*head)
}

fn varint(bytes: &mut &[u8]) -> Result<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let b = byte(bytes)?;
        let part = u64::from(b & 0x7f);
        if shift == 63 && part > 1 {
            break;
        }
        v |= part << shift;
        if b < 0x80 {
            return Ok(v);
        }
    }
    Err(NamedError::new("an integer longer than 64 bits"))
}

fn length(bytes: &mut &[u8]) -> Result<usize> {
    usize::try_from(varint(bytes)?).map_err(|_| NamedError::truncated())
}

fn string<'de>(bytes: &mut &'de [u8]) -> Result<&'de str> {
    let n = length(bytes)?;
    let (head, rest) = bytes
        .split_at_checked(n)
        .ok_or_else(NamedError::truncated)?;
    *bytes = rest;
    core::str::from_utf8(head).map_err(|_| NamedError::new("text that is not UTF-8"))
}

/// How many names come next, out of those the table may still hold.
fn count(bytes: &mut &[u8], room: &mut usize) -> Result<usize> {
    let n = length(bytes)?;
    *room = room.checked_sub(n).ok_or_else(too_many_names)?;
    Ok(n)
}

/// A list of distinct names.
fn names<'de>(bytes: &mut &'de [u8], room: &mut usize, what: &str) -> Result<Vec<&'de str>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for _ in 0..count(bytes, room)? {
        let name = string(bytes)?;
        if !seen.insert(name) {
            return Err(NamedError::new(format!("{what} `{name}` twice")));
        }
        out.push(name);
    }
    Ok(out)
}

struct Table<'de> {
    names: Vec<&'de str>,
    shapes: Vec<(&'de str, Vec<&'de str>)>,
}

impl<'de> Table<'de> {
    fn read(bytes: &mut &'de [u8]) -> Result<Self> {
        let mut room = MAX_TABLE;
        let variants = names(bytes, &mut room, "the table has the variant")?;
        let mut shapes = Vec::new();
        for _ in 0..count(bytes, &mut room)? {
            let name = string(bytes)?;
            let fields = names(bytes, &mut room, &format!("`{name}` has the field"))?;
            shapes.push((name, fields));
        }
        Ok(Self {
            names: variants,
            shapes,
        })
    }
}

/// What to do with each field of a shape, for one of today's types.
#[derive(Clone)]
struct Plan {
    /// The type, by its list of fields.
    of: *const &'static str,
    /// The field's name today; `None` for a retired one.
    keys: std::rc::Rc<[Option<&'static str>]>,
}

struct Reader<'de, 't> {
    bytes: &'de [u8],
    table: &'t Table<'de>,
    changes: &'t Changes,
    /// By shape: a plan for each type read from it (one, but for types that share a name).
    plans: Vec<Vec<Plan>>,
    differences: Differences,
    depth: u32,
    /// Bytes the lists still to come may take.
    memory: usize,
}

impl<'de> Reader<'de, '_> {
    /// Counts one more `T` of a list.
    fn hold<T>(&mut self) -> Result<()> {
        let left = self.memory.checked_sub(size_of::<T>());
        self.memory = left.ok_or_else(|| NamedError::new("lists longer than a save may hold"))?;
        Ok(())
    }

    fn variant_name(&mut self) -> Result<&'de str> {
        let at = length(&mut self.bytes)?;
        let name = self.table.names.get(at).copied();
        name.ok_or_else(|| NamedError::new(format!("variant name {at} is not in the table")))
    }

    fn shape(&mut self) -> Result<usize> {
        let at = usize::from(u16::from_le_bytes(array(&mut self.bytes)?));
        if at >= self.table.shapes.len() {
            return Err(NamedError::new(format!(
                "struct shape {at} is not in the table"
            )));
        }
        Ok(at)
    }

    /// The keys to hand to the type `ty`, whose fields today are `fields`, from shape `shape`.
    fn plan(
        &mut self,
        shape: usize,
        ty: impl FnOnce() -> String,
        fields: &'static [&'static str],
    ) -> Result<std::rc::Rc<[Option<&'static str>]>> {
        let of = fields.as_ptr();
        if let Some(plan) = self.plans[shape].iter().find(|p| p.of == of) {
            return Ok(std::rc::Rc::clone(&plan.keys));
        }
        let ty = ty();
        let saved = &self.table.shapes[shape].1;
        let mut keys = Vec::with_capacity(saved.len());
        for &name in saved {
            let renamed = self.changes.renamed.iter();
            let now = renamed
                .clone()
                .find(|r| r.ty == ty && r.from == name)
                .map_or(name, |r| r.to);
            if let Some(&field) = fields.iter().find(|f| **f == now) {
                keys.push(Some(field));
            } else if (self.changes.retired.iter()).any(|r| r.ty == ty && r.field == name) {
                self.differences.retired.insert(format!("{ty}.{name}"));
                keys.push(None);
            } else {
                return Err(NamedError::new(format!(
                    "the save has the field `{ty}.{name}`, which this version does not know"
                )));
            }
        }
        for &field in fields {
            if keys.contains(&Some(field)) {
                continue;
            }
            if !(self.changes.added.iter()).any(|a| a.ty == ty && a.field == field) {
                return Err(NamedError::new(format!(
                    "the save lacks the field `{ty}.{field}`, and no value stands for its absence"
                )));
            }
            self.differences.added.insert(format!("{ty}.{field}"));
        }
        let keys: std::rc::Rc<[_]> = keys.into();
        self.plans[shape].push(Plan {
            of,
            keys: std::rc::Rc::clone(&keys),
        });
        Ok(keys)
    }

    /// Passes over one value, whatever it is, without recursion.
    fn skip(&mut self) -> Result<()> {
        let mut left = 1usize;
        while left > 0 {
            left -= 1;
            let more = match byte(&mut self.bytes)? {
                SOME => 1,
                POSITIVE | NEGATIVE => {
                    varint(&mut self.bytes)?;
                    0
                }
                F32 => {
                    array::<4>(&mut self.bytes)?;
                    0
                }
                F64 => {
                    array::<8>(&mut self.bytes)?;
                    0
                }
                STR => {
                    string(&mut self.bytes)?;
                    0
                }
                SEQ => length(&mut self.bytes)?,
                MAP => length(&mut self.bytes)?.saturating_mul(2),
                STRUCT => {
                    let shape = self.shape()?;
                    self.table.shapes[shape].1.len()
                }
                UNIT_VARIANT => {
                    self.variant_name()?;
                    0
                }
                VARIANT => {
                    self.variant_name()?;
                    1
                }
                UNUSED => return Err(no_value()),
                _ => 0,
            };
            left = left.saturating_add(more);
        }
        Ok(())
    }

    /// Counts a level of nesting; the caller takes it off when the value is read.
    fn enter(&mut self) -> Result<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(NamedError::new("values nested too deeply"));
        }
        Ok(())
    }

    /// Reads a value of a type that is neither a struct nor an enum.
    fn value<V: Visitor<'de>>(&mut self, v: V) -> Result<V::Value> {
        self.enter()?;
        let out = match byte(&mut self.bytes)? {
            NONE => v.visit_none(),
            SOME => v.visit_some(&mut *self),
            FALSE => v.visit_bool(false),
            TRUE => v.visit_bool(true),
            POSITIVE => {
                let x = varint(&mut self.bytes)?;
                match i64::try_from(x) {
                    Ok(x) => v.visit_i64(x),
                    Err(_) => v.visit_u64(x),
                }
            }
            NEGATIVE => match i64::try_from(varint(&mut self.bytes)?) {
                Ok(x) => v.visit_i64(!x),
                Err(_) => Err(NamedError::new("a negative integer longer than 64 bits")),
            },
            F32 => v.visit_f32(f32::from_le_bytes(array(&mut self.bytes)?)),
            F64 => v.visit_f64(f64::from_le_bytes(array(&mut self.bytes)?)),
            STR => v.visit_borrowed_str(string(&mut self.bytes)?),
            SEQ => {
                let mut items = Items::read(self)?;
                let out = v.visit_seq(&mut items)?;
                items.finish()?;
                Ok(out)
            }
            MAP => {
                let mut items = Items::read(self)?;
                let out = v.visit_map(&mut items)?;
                items.finish()?;
                Ok(out)
            }
            UNIT => v.visit_unit(),
            STRUCT => Err(NamedError::new("a struct where this version has none")),
            UNIT_VARIANT | VARIANT => Err(NamedError::new(
                "an enum variant where this version has none",
            )),
            UNUSED => Err(no_value()),
            small => v.visit_i64(i64::from(small - SMALL)),
        }?;
        self.depth -= 1;
        Ok(out)
    }

    fn structure<V: Visitor<'de>>(
        &mut self,
        ty: impl FnOnce() -> String,
        fields: &'static [&'static str],
        v: V,
    ) -> Result<V::Value> {
        self.enter()?;
        if byte(&mut self.bytes)? != STRUCT {
            return Err(NamedError::new(format!(
                "a plain value where this version has the struct `{}`",
                ty()
            )));
        }
        let shape = self.shape()?;
        let keys = self.plan(shape, ty, fields)?;
        let out = v.visit_map(Fields {
            reader: &mut *self,
            keys: &keys,
            at: 0,
        })?;
        self.depth -= 1;
        Ok(out)
    }
}

/// The elements of a list, or the keys and values of a map.
struct Items<'a, 'de, 't> {
    reader: &'a mut Reader<'de, 't>,
    len: usize,
    left: usize,
}

impl<'a, 'de, 't> Items<'a, 'de, 't> {
    fn read(reader: &'a mut Reader<'de, 't>) -> Result<Self> {
        let len = length(&mut reader.bytes)?;
        Ok(Self {
            reader,
            len,
            left: len,
        })
    }

    /// A fixed-size type stops at its own size: more than that in the save is not its value.
    fn finish(&self) -> Result<()> {
        if self.left == 0 {
            return Ok(());
        }
        Err(NamedError::new(format!(
            "a list of {} where this version has {}",
            self.len,
            self.len - self.left
        )))
    }
}

impl<'de> de::SeqAccess<'de> for Items<'_, 'de, '_> {
    type Error = NamedError;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>> {
        if self.left == 0 {
            return Ok(None);
        }
        let at = self.len - self.left;
        self.left -= 1;
        self.reader
            .hold::<T::Value>()
            .map_err(|e| e.at(Step::Item(at)))?;
        seed.deserialize(&mut *self.reader)
            .map(Some)
            .map_err(|e| e.at(Step::Item(at)))
    }

    fn size_hint(&self) -> Option<usize> {
        // Each element takes a byte or more.
        Some(self.left.min(self.reader.bytes.len()))
    }
}

impl<'de> de::MapAccess<'de> for Items<'_, 'de, '_> {
    type Error = NamedError;

    fn next_key_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>> {
        de::SeqAccess::next_element_seed(self, seed)
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value> {
        let at = self.len - self.left - 1;
        self.reader
            .hold::<T::Value>()
            .map_err(|e| e.at(Step::Item(at)))?;
        seed.deserialize(&mut *self.reader)
            .map_err(|e| e.at(Step::Item(at)))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.left.min(self.reader.bytes.len()))
    }
}

struct Fields<'a, 'de, 't> {
    reader: &'a mut Reader<'de, 't>,
    keys: &'a [Option<&'static str>],
    at: usize,
}

impl<'de> de::MapAccess<'de> for Fields<'_, 'de, '_> {
    type Error = NamedError;

    fn next_key_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>> {
        while let Some(key) = self.keys.get(self.at) {
            self.at += 1;
            match key {
                Some(name) => {
                    return seed
                        .deserialize(de::value::BorrowedStrDeserializer::new(name))
                        .map(Some);
                }
                None => self.reader.skip()?,
            }
        }
        Ok(None)
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value> {
        seed.deserialize(&mut *self.reader).map_err(|e| {
            let name = self.keys[self.at - 1].unwrap_or_default();
            e.at(Step::Field(name.to_owned()))
        })
    }
}

struct Variant<'a, 'de, 't> {
    reader: &'a mut Reader<'de, 't>,
    ty: &'static str,
    name: &'de str,
    unit: bool,
}

impl Variant<'_, '_, '_> {
    /// The variant's content, which it must have.
    fn content(&self) -> Result<()> {
        if self.unit {
            return Err(NamedError::new(format!(
                "`{}::{}` has no content in the save",
                self.ty, self.name
            )));
        }
        Ok(())
    }

    fn step(&self) -> Step {
        Step::Variant(self.name.to_owned())
    }
}

impl<'de> de::EnumAccess<'de> for Variant<'_, 'de, '_> {
    type Error = NamedError;
    type Variant = Self;

    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self)> {
        let name: de::value::BorrowedStrDeserializer<'_, NamedError> =
            de::value::BorrowedStrDeserializer::new(self.name);
        Ok((seed.deserialize(name)?, self))
    }
}

impl<'de> de::VariantAccess<'de> for Variant<'_, 'de, '_> {
    type Error = NamedError;

    fn unit_variant(self) -> Result<()> {
        if self.unit {
            return Ok(());
        }
        Err(NamedError::new(format!(
            "`{}::{}` has content in the save and none in this version",
            self.ty, self.name
        )))
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value> {
        self.content()?;
        let step = self.step();
        seed.deserialize(self.reader).map_err(|e| e.at(step))
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, v: V) -> Result<V::Value> {
        self.content()?;
        let step = self.step();
        self.reader.value(v).map_err(|e| e.at(step))
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        v: V,
    ) -> Result<V::Value> {
        self.content()?;
        let step = self.step();
        let (ty, name) = (self.ty, self.name);
        self.reader
            .structure(|| format!("{ty}::{name}"), fields, v)
            .map_err(|e| e.at(step))
    }
}

impl<'de> de::Deserializer<'de> for &mut Reader<'de, '_> {
    type Error = NamedError;

    fn is_human_readable(&self) -> bool {
        false
    }

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
        self.value(v)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
        self.skip()?;
        v.visit_unit()
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        v: V,
    ) -> Result<V::Value> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        fields: &'static [&'static str],
        v: V,
    ) -> Result<V::Value> {
        self.structure(|| name.to_owned(), fields, v)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        ty: &'static str,
        _: &'static [&'static str],
        v: V,
    ) -> Result<V::Value> {
        self.enter()?;
        let tag = byte(&mut self.bytes)?;
        if tag != UNIT_VARIANT && tag != VARIANT {
            return Err(NamedError::new(format!(
                "a plain value where this version has the enum `{ty}`"
            )));
        }
        let saved = self.variant_name()?;
        let renamed = self.changes.renamed.iter();
        let name = renamed
            .clone()
            .find(|r| r.ty == ty && r.from == saved)
            .map_or(saved, |r| r.to);
        let out = v.visit_enum(Variant {
            reader: &mut *self,
            ty,
            name,
            unit: tag == UNIT_VARIANT,
        })?;
        self.depth -= 1;
        Ok(out)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct seq tuple tuple_struct map identifier
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    use super::{Added, Changes, Differences, Renamed, Retired, from_slice, to_vec};

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    enum Move {
        Stay,
        Go(u16),
        Between(u8, u8),
        Attack { at: String, strength: i64 },
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Army {
        name: String,
        men: i64,
        orders: Vec<Move>,
        leader: Option<Box<Army>>,
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct State {
        armies: Vec<Army>,
        by_year: BTreeMap<i32, [u32; 3]>,
        seed: u64,
        extremes: (i64, i64, bool, char, f64),
        nothing: (),
    }

    fn army(name: &str, leader: Option<Army>) -> Army {
        Army {
            name: name.to_owned(),
            men: -1500,
            orders: vec![
                Move::Stay,
                Move::Go(300),
                Move::Between(1, 239),
                Move::Attack {
                    at: "São Borja".to_owned(),
                    strength: 240,
                },
            ],
            leader: leader.map(Box::new),
        }
    }

    fn state() -> State {
        State {
            armies: vec![
                army("North", None),
                army("South", Some(army("Staff", None))),
            ],
            by_year: [(-44, [0, 1, 2]), (1925, [239, 240, u32::MAX])].into(),
            seed: u64::MAX,
            extremes: (i64::MIN, i64::MAX, true, 'ç', -0.5),
            nothing: (),
        }
    }

    fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
        from_slice(bytes, &Changes::NONE)
            .map(|(v, _)| v)
            .map_err(|e| e.to_string())
    }

    #[test]
    fn round_trips() {
        let bytes = to_vec(&state()).unwrap();
        let (back, differences) = from_slice::<State>(&bytes, &Changes::NONE).unwrap();
        assert_eq!(back, state());
        assert!(differences.is_exact());
        assert_eq!(to_vec(&back).unwrap(), bytes);
    }

    /// The same bytes on every system: the numbers of names and shapes follow the order of
    /// writing, never where the names lie in memory.
    #[test]
    fn the_bytes_are_fixed() {
        let bytes = to_vec(&vec![Move::Go(7), Move::Stay, Move::Go(1000)]).unwrap();
        let expected = b"\x02\x02Go\x04Stay\x00\x09\x03\x0d\x00\x17\x0c\x01\x0d\x00\x04\xe8\x07";
        assert_eq!(bytes, expected);
    }

    #[test]
    fn every_cut_and_every_changed_byte_is_an_error_or_a_value() {
        let bytes = to_vec(&state()).unwrap();
        for n in 0..bytes.len() {
            assert!(read::<State>(&bytes[..n]).is_err(), "cut at {n}");
        }
        for at in 0..bytes.len() {
            for flip in [0x01, 0x10, 0x80, 0xff] {
                let mut changed = bytes.clone();
                changed[at] ^= flip;
                // No panic and no huge allocation; a changed number may well read.
                let _ = read::<State>(&changed);
            }
        }
        let mut longer = bytes;
        longer.push(0);
        assert!(read::<State>(&longer).unwrap_err().contains("left over"));
    }

    #[test]
    fn absurd_tables_and_lengths_are_refused() {
        // 2^63 names, then 2^63 elements, with nothing behind them.
        let huge = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
        assert!(read::<Vec<u64>>(&huge).is_err());
        let list = [&[0, 0, super::SEQ][..], &huge].concat();
        assert!(read::<Vec<u64>>(&list).unwrap_err().contains("ends in"));
        let too_long = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
        assert!(
            read::<Vec<u64>>(&too_long)
                .unwrap_err()
                .contains("longer than 64 bits")
        );
        // Variant name 5 of a table of one; struct shape 9 of a table of none.
        let name = [1, 4, b'S', b't', b'a', b'y', 0, super::UNIT_VARIANT, 5];
        assert!(read::<Move>(&name).unwrap_err().contains("variant name 5"));
        let shape = [0, 0, super::STRUCT, 9, 0];
        assert!(read::<Army>(&shape).unwrap_err().contains("struct shape 9"));
        // The same name twice, in the variants and in the fields of a struct.
        let twice = [2, 1, b'a', 1, b'a', 0, super::UNIT];
        assert!(read::<()>(&twice).unwrap_err().contains("`a` twice"));
        let fields = [0, 1, 1, b'S', 2, 1, b'x', 1, b'x', super::UNIT];
        assert!(read::<()>(&fields).unwrap_err().contains("`x` twice"));
    }

    /// Bytes enough behind them do not make a table larger than any writer's, nor a list that
    /// takes more memory than a save may.
    #[test]
    fn tables_and_lists_that_grow_in_memory_are_refused() {
        // A million empty structs, two bytes each.
        let mut table = vec![0, 0xc0, 0x84, 0x3d];
        table.resize(table.len() + 2_000_000, 0);
        table.push(super::UNIT);
        assert!(read::<()>(&table).unwrap_err().contains("a table of more"));
        // A hundred structs of a thousand fields each: the fields count in the same total.
        let field = |i: u32| [vec![3], format!("{i:03}").into_bytes()].concat();
        let fields: Vec<u8> = (0..1000).flat_map(field).collect();
        let shape = [&[1, b'S', 0xe8, 0x07][..], &fields].concat();
        let many = |n: u8| [&[0, n][..], &shape.repeat(n as usize), &[super::UNIT]].concat();
        assert!(
            read::<()>(&many(100))
                .unwrap_err()
                .contains("a table of more")
        );
        read::<()>(&many(60)).unwrap();

        // An absent array takes one byte and holds 256.
        let none = to_vec(&vec![None::<[u64; 32]>; 1000]).unwrap();
        type Lists = Vec<Option<[u64; 32]>>;
        let within = |memory| super::from_slice_within::<Lists>(&none, &Changes::NONE, memory);
        assert_eq!(within(264 * 1000).unwrap().0.len(), 1000);
        let e = within(264 * 1000 - 1).unwrap_err().to_string();
        assert!(e.contains("lists longer") && e.contains("999"), "{e}");
        let map: BTreeMap<u64, u64> = (0..10).map(|i| (i, i)).collect();
        let map = to_vec(&map).unwrap();
        type Map = BTreeMap<u64, u64>;
        assert!(super::from_slice_within::<Map>(&map, &Changes::NONE, 160).is_ok());
        assert!(super::from_slice_within::<Map>(&map, &Changes::NONE, 159).is_err());
    }

    #[test]
    fn deep_nesting_is_refused() {
        let mut deep = army("0", None);
        for _ in 0..200 {
            deep = army("n", Some(deep));
        }
        let bytes = to_vec(&deep).unwrap();
        assert!(read::<Army>(&bytes).unwrap_err().contains("too deeply"));
    }

    mod later {
        use serde::{Deserialize, Serialize};

        /// `Army` after some changes: `men` is `soldiers`, `leader` went, `morale` came.
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        pub struct Army {
            #[serde(default)]
            pub morale: Option<u8>,
            pub soldiers: i64,
            pub orders: Vec<Move>,
            pub name: String,
        }

        /// `Move` after some changes: `Stay` is `Hold`, `Attack` lost `strength`.
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        pub enum Move {
            Attack { at: String },
            Between(u8, u8),
            Hold,
            Go(u16),
        }
    }

    const LATER: Changes = Changes {
        added: &[Added {
            ty: "Army",
            field: "morale",
            why: "nobody measured it",
        }],
        retired: &[
            Retired {
                ty: "Army",
                field: "leader",
                why: "armies lead themselves",
            },
            Retired {
                ty: "Move::Attack",
                field: "strength",
                why: "counted from the men",
            },
        ],
        renamed: &[
            Renamed {
                ty: "Army",
                from: "men",
                to: "soldiers",
            },
            Renamed {
                ty: "Move",
                from: "Stay",
                to: "Hold",
            },
        ],
    };

    #[test]
    fn listed_changes_read_and_are_reported() {
        let bytes = to_vec(&army("South", Some(army("Staff", None)))).unwrap();
        let (read, differences) = from_slice::<later::Army>(&bytes, &LATER).unwrap();
        assert_eq!(read.soldiers, -1500);
        assert_eq!(read.name, "South");
        assert_eq!(read.morale, None);
        assert_eq!(read.orders[0], later::Move::Hold);
        let expected = Differences {
            added: ["Army.morale".to_owned()].into(),
            retired: ["Army.leader".to_owned(), "Move::Attack.strength".to_owned()].into(),
        };
        assert_eq!(differences, expected);
        assert!(!differences.is_exact());
    }

    #[test]
    fn a_change_that_is_not_listed_is_refused_by_name() {
        let bytes = to_vec(&vec![army("South", None)]).unwrap();
        let why = |changes: &Changes| {
            from_slice::<Vec<later::Army>>(&bytes, changes)
                .unwrap_err()
                .to_string()
        };
        assert!(why(&Changes::NONE).contains("the field `Army.men`"));
        // An `Option` too: serde alone would read its absence as `None`.
        let silent = Changes {
            added: &[],
            ..LATER
        };
        assert!(why(&silent).contains("lacks the field `Army.morale`"));
        let unknown = Changes {
            retired: &LATER.retired[..1],
            ..LATER
        };
        assert_eq!(
            why(&unknown),
            "[0].orders[3](Attack): the save has the field `Move::Attack.strength`, which this \
             version does not know"
        );
        let variant = Changes {
            renamed: &LATER.renamed[..1],
            ..LATER
        };
        assert!(why(&variant).starts_with("[0].orders[0]: unknown variant `Stay`"));
    }

    /// A field may not be missing without saying so: not written, and not read from bytes that
    /// say it, in a struct, in a variant or in a field that is passed over.
    #[test]
    fn a_field_left_out_is_refused() {
        #[derive(Debug, Serialize, Deserialize)]
        struct Shy {
            #[serde(default, skip_serializing_if = "Option::is_none")]
            choice: Option<u8>,
        }
        assert!(to_vec(&Shy { choice: Some(1) }).is_ok());
        let why = to_vec(&Shy { choice: None }).unwrap_err().to_string();
        assert!(why.contains("`choice` would be left out"), "{why}");

        #[derive(Debug, Serialize, Deserialize)]
        struct Army {
            leader: Option<u8>,
        }
        let mut bytes = to_vec(&Army { leader: None }).unwrap();
        // The value of the only field comes last.
        assert_eq!(bytes.pop(), Some(super::NONE));
        bytes.push(super::UNUSED);
        let refused = |r: Result<(), String>| assert!(r.unwrap_err().contains("no value has"));
        refused(read::<Army>(&bytes).map(drop));
        #[derive(Debug, Serialize, Deserialize)]
        #[serde(rename = "Army")]
        struct Headless {}
        refused(
            from_slice::<Headless>(&bytes, &LATER)
                .map(drop)
                .map_err(|e| e.to_string()),
        );
    }

    #[test]
    fn a_value_of_another_kind_is_refused_with_its_path() {
        #[derive(Debug, Serialize, Deserialize)]
        struct Wide {
            a: (i64, i64, i64),
            b: i64,
        }
        #[derive(Debug, Serialize, Deserialize)]
        #[serde(rename = "Wide")]
        struct Narrow {
            a: (i64, i64),
            b: u8,
        }
        let read_narrow = |b: i64, short: bool| {
            let bytes = if short {
                to_vec(&Narrow { a: (1, 2), b: 1 }).unwrap()
            } else {
                to_vec(&Wide { a: (1, 2, 3), b }).unwrap()
            };
            read::<Narrow>(&bytes)
        };
        assert!(read_narrow(1, true).is_ok());
        assert_eq!(
            read_narrow(1, false).unwrap_err(),
            "a: a list of 3 where this version has 2"
        );
        #[derive(Debug, Serialize, Deserialize)]
        struct Level {
            of: i64,
        }
        #[derive(Debug, Serialize, Deserialize)]
        #[serde(rename = "Level")]
        struct SmallLevel {
            of: u8,
        }
        let small = |of: i64| read::<SmallLevel>(&to_vec(&Level { of }).unwrap());
        assert_eq!(small(255).unwrap().of, 255);
        assert!(small(256).unwrap_err().starts_with("of: invalid value"));
        assert!(small(-1).unwrap_err().starts_with("of: invalid value"));
        // A unit variant that gained content, and the reverse.
        #[derive(Debug, Serialize, Deserialize)]
        #[serde(rename = "Move")]
        enum Moved {
            Stay(Option<u8>),
            Go,
        }
        let stay = to_vec(&Move::Stay).unwrap();
        assert!(read::<Moved>(&stay).unwrap_err().contains("no content"));
        let go = to_vec(&Move::Go(1)).unwrap();
        assert!(read::<Moved>(&go).unwrap_err().contains("has content"));
    }
}
