//! The shape of what a save holds, as `tests/world_schema.rs` writes it (the `Debug` of
//! `serde_reflection`): read back to compare two of them, and to follow the positional bytes of
//! the saves of world version 128 ([`super::postcard_128`]).

use std::collections::BTreeMap;

/// The shape of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Format {
    Bool,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    Str,
    Option(Box<Format>),
    Seq(Box<Format>),
    Map(Box<Format>, Box<Format>),
    Tuple(Vec<Format>),
    Array(Box<Format>, usize),
    /// A type of its own, by name.
    Named(String),
}

/// The shape of an enum's variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Variant {
    Unit,
    New(Format),
    Tuple(Vec<Format>),
    Struct(Vec<(String, Format)>),
}

/// The shape of a type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Container {
    New(Format),
    Struct(Vec<(String, Format)>),
    /// In the order of their indices.
    Enum(Vec<(String, Variant)>),
}

/// Every type a value reaches, by name.
pub type Schema = BTreeMap<String, Container>;

/// Reads a schema, one `Name: Shape` per line.
pub fn parse(text: &str) -> Result<Schema, String> {
    let mut out = Schema::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut p = Parser(line);
        let read = |p: &mut Parser<'_>| {
            let name = p.word()?;
            p.eat(":")?;
            let shape = p.container()?;
            match p.0.trim() {
                "" => Ok((name, shape)),
                rest => Err(format!("`{rest}` left over")),
            }
        };
        let (name, shape) = read(&mut p).map_err(|e| {
            let name = line.split(':').next().unwrap_or_default();
            format!("{name}: {e}")
        })?;
        out.insert(name, shape);
    }
    Ok(out)
}

struct Parser<'a>(&'a str);

impl Parser<'_> {
    fn next_is(&mut self, token: &str) -> bool {
        self.0 = self.0.trim_start();
        match self.0.strip_prefix(token) {
            Some(rest) => {
                self.0 = rest;
                true
            }
            None => false,
        }
    }

    fn eat(&mut self, token: &str) -> Result<(), String> {
        if self.next_is(token) {
            return Ok(());
        }
        let here: String = self.0.chars().take(20).collect();
        Err(format!("`{token}` expected at `{here}`"))
    }

    fn word(&mut self) -> Result<String, String> {
        self.0 = self.0.trim_start();
        let end = (self.0)
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(self.0.len());
        if end == 0 {
            return Err("a word expected".into());
        }
        let (word, rest) = self.0.split_at(end);
        self.0 = rest;
        Ok(word.to_owned())
    }

    fn number(&mut self) -> Result<usize, String> {
        self.word()?.parse().map_err(|e| format!("{e}"))
    }

    fn quoted(&mut self) -> Result<String, String> {
        self.eat("\"")?;
        let word = self.word()?;
        self.eat("\"")?;
        Ok(word)
    }

    /// Items up to `close`, separated by commas.
    fn list<T>(
        &mut self,
        close: &str,
        mut item: impl FnMut(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<T>, String> {
        let mut out = Vec::new();
        while !self.next_is(close) {
            if !out.is_empty() {
                self.eat(",")?;
            }
            out.push(item(self)?);
        }
        Ok(out)
    }

    /// `Named { name: "x", value: ... }`
    fn named<T>(
        &mut self,
        value: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<(String, T), String> {
        for token in ["Named", "{", "name", ":"] {
            self.eat(token)?;
        }
        let name = self.quoted()?;
        for token in [",", "value", ":"] {
            self.eat(token)?;
        }
        let value = value(self)?;
        self.eat("}")?;
        Ok((name, value))
    }

    fn fields(&mut self) -> Result<Vec<(String, Format)>, String> {
        self.eat("[")?;
        self.list("]", |p| p.named(Self::format))
    }

    fn formats(&mut self) -> Result<Vec<Format>, String> {
        self.eat("[")?;
        self.list("]", Self::format)
    }

    fn container(&mut self) -> Result<Container, String> {
        let word = self.word()?;
        self.eat("(")?;
        let out = match word.as_str() {
            "NewTypeStruct" => Container::New(self.format()?),
            "Struct" => Container::Struct(self.fields()?),
            "Enum" => {
                self.eat("{")?;
                let mut at = 0;
                Container::Enum(self.list("}", |p| {
                    let index = p.number()?;
                    if index != at {
                        return Err(format!("variant {index} where {at} comes"));
                    }
                    at += 1;
                    p.eat(":")?;
                    p.named(Self::variant)
                })?)
            }
            other => return Err(format!("no `{other}` in a save")),
        };
        self.eat(")")?;
        Ok(out)
    }

    fn variant(&mut self) -> Result<Variant, String> {
        let word = self.word()?;
        if word == "Unit" {
            return Ok(Variant::Unit);
        }
        self.eat("(")?;
        let out = match word.as_str() {
            "NewType" => Variant::New(self.format()?),
            "Tuple" => Variant::Tuple(self.formats()?),
            "Struct" => Variant::Struct(self.fields()?),
            other => return Err(format!("no variant `{other}` in a save")),
        };
        self.eat(")")?;
        Ok(out)
    }

    fn format(&mut self) -> Result<Format, String> {
        let word = self.word()?;
        Ok(match word.as_str() {
            "Bool" => Format::Bool,
            "I8" => Format::I8,
            "I16" => Format::I16,
            "I32" => Format::I32,
            "I64" => Format::I64,
            "U8" => Format::U8,
            "U16" => Format::U16,
            "U32" => Format::U32,
            "U64" => Format::U64,
            "F32" => Format::F32,
            "F64" => Format::F64,
            "Str" => Format::Str,
            "Map" => {
                self.eat("{")?;
                let key = self.labelled("key")?;
                self.eat(",")?;
                let value = self.labelled("value")?;
                self.eat("}")?;
                Format::Map(Box::new(key), Box::new(value))
            }
            "TupleArray" => {
                self.eat("{")?;
                let content = self.labelled("content")?;
                for token in [",", "size", ":"] {
                    self.eat(token)?;
                }
                let size = self.number()?;
                self.eat("}")?;
                Format::Array(Box::new(content), size)
            }
            _ => {
                self.eat("(")?;
                let out = match word.as_str() {
                    "Option" => Format::Option(Box::new(self.format()?)),
                    "Seq" => Format::Seq(Box::new(self.format()?)),
                    "Tuple" => Format::Tuple(self.formats()?),
                    "TypeName" => Format::Named(self.quoted()?),
                    other => return Err(format!("no `{other}` in a save")),
                };
                self.eat(")")?;
                out
            }
        })
    }

    fn labelled(&mut self, label: &str) -> Result<Format, String> {
        self.eat(label)?;
        self.eat(":")?;
        self.format()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_schema_reads_back() {
        let text = "A: Struct([Named { name: \"x\", value: Seq(Tuple([U16, TypeName(\"B\")])) }, \
                    Named { name: \"m\", value: Map { key: Str, value: TupleArray { content: I64, \
                    size: 5 } } }])\r\nB: Enum({0: Named { name: \"P\", value: Unit }, 1: Named { \
                    name: \"Q\", value: Struct([Named { name: \"y\", value: Option(U8) }]) }})\n";
        let schema = parse(text).unwrap();
        let b = Format::Named("B".into());
        let pair = Format::Tuple(vec![Format::U16, b]);
        let five = Format::Array(Box::new(Format::I64), 5);
        assert_eq!(
            schema["A"],
            Container::Struct(vec![
                ("x".into(), Format::Seq(Box::new(pair))),
                (
                    "m".into(),
                    Format::Map(Box::new(Format::Str), Box::new(five))
                ),
            ])
        );
        let y = ("y".into(), Format::Option(Box::new(Format::U8)));
        assert_eq!(
            schema["B"],
            Container::Enum(vec![
                ("P".into(), Variant::Unit),
                ("Q".into(), Variant::Struct(vec![y])),
            ])
        );
        assert!(parse("A: Struct([Named { name: \"x\", value: Char }])").is_err());
        assert!(parse("A: Enum({1: Named { name: \"P\", value: Unit }})").is_err());
    }
}
