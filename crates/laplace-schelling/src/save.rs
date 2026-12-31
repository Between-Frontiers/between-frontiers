//! Save container.
//!
//! A save is a snapshot of the world plus the commands applied since, so loading it and
//! replaying the log reproduces the game exactly. The engine owns the container; the game owns
//! what the snapshot means. No I/O happens here: the container is encoded to and decoded from
//! bytes, and the caller decides where they go.
//!
//! # Layout (format version 4)
//!
//! All integers little-endian.
//!
//! | Field | Size |
//! |---|---|
//! | magic `\x89LSV\r\n\x1a\n` | 8 |
//! | format version | `u32` |
//! | header length, header ([`SaveHeader`], [`named`]) | `u32` + n |
//! | length of the content once expanded | `u64` |
//! | content, compressed (zstd) | the rest |
//! | BLAKE3 of every preceding byte | 32 |
//!
//! The content is three sections, each a `u64` length and its bytes, and a number: the snapshot,
//! the command log ([`named`]), the applied sequence numbers ([`named`]) and the next sequence
//! number (`u64`).
//!
//! The header stays out of the compression so that a list of saves reads it alone
//! ([`read_header`]). Two systems write the same content for the same world; the compressed bytes
//! may differ with the version of zstd, so nothing compares them.
//!
//! Formats 1 to 3 had no compression and used postcard for the header, the log and the numbers.
//! They still read.
//!
//! The magic follows PNG's: a high byte catches 7-bit transfers, `\r\n` and `\n` catch newline
//! conversion, `\x1a` stops `type` on Windows. Decoding checks magic, then version, then the
//! checksum, and only then parses, so a foreign, newer or damaged file is rejected with a
//! typed [`SaveError`] before any of its bytes are trusted. No length written in the file sizes
//! an allocation, and the content expands to [`MAX_CONTENT`] at most.

use core::fmt;
use std::io::Read;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize as SerializeDerive};

use crate::command::{CommandLog, Stamped};
use crate::hash::StateHash;
use crate::named::{self, Changes, Differences};
use crate::schedule::Clock;

/// File signature.
pub const MAGIC: [u8; 8] = *b"\x89LSV\r\n\x1a\n";

/// Container format version written by this engine.
pub const FORMAT_VERSION: u32 = 4;

/// Bytes a save's content may expand to: some fifty times a campaign of a century.
pub const MAX_CONTENT: usize = 512 << 20;

/// Bytes a file may have to be read as a save. The content never takes more on the disk than
/// expanded, but the formats of before had it as it is.
pub const MAX_FILE: u64 = MAX_CONTENT as u64;

/// The fastest level: the next ones take longer for a few per cent less.
const COMPRESSION: i32 = 1;

/// Memory zstd may take for its window when reading, as a power of two. Ours need 2^19.
const WINDOW_LOG_MAX: u32 = 23;

/// Command numbers a save may hold: more than any campaign gives out, and far enough from the end
/// of `u64` for the numbers to go on after it.
const MAX_SEQ: u64 = u64::MAX / 2;

const CHECKSUM_LEN: usize = 32;

/// Readable metadata, decoded before the snapshot.
#[derive(Clone, Debug, PartialEq, Eq, SerializeDerive, Deserialize)]
pub struct SaveHeader {
    /// Game identifier; [`SaveFile::decode`] refuses another game's save.
    pub game: String,
    /// Game version that wrote the save.
    pub game_version: String,
    /// Engine version that wrote the save.
    pub engine_version: String,
    /// World seed.
    pub seed: u64,
    /// Clock at the snapshot.
    pub clock: Clock,
    /// State hash of the snapshot, to verify after the game decodes it.
    pub state_hash: StateHash,
    /// Free text for the load screen (player name, country). Not interpreted.
    pub label: String,
}

impl SaveHeader {
    /// A header with this engine's version and an empty label.
    pub fn new(
        game: &str,
        game_version: &str,
        seed: u64,
        clock: Clock,
        state_hash: StateHash,
    ) -> Self {
        Self {
            game: game.to_owned(),
            game_version: game_version.to_owned(),
            engine_version: env!("CARGO_PKG_VERSION").to_owned(),
            seed,
            clock,
            state_hash,
            label: String::new(),
        }
    }
}

/// A decoded save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveFile<C> {
    /// Metadata.
    pub header: SaveHeader,
    /// Opaque world snapshot (see [`encode_snapshot`]).
    pub snapshot: Vec<u8>,
    /// Commands applied from the snapshot's tick on.
    pub log: CommandLog<C>,
    /// Sequence numbers of the commands stamped for the snapshot's tick that the snapshot
    /// already holds: applied as they were issued, between two ticks
    /// ([`Simulation::apply_due`](crate::simulation::Simulation::apply_due)). A load logs them
    /// without applying them again. Empty in format 1, where every command waited for its tick.
    pub applied: Vec<u64>,
    /// Number the next command takes ([`Simulation::next_seq`]). The log alone does not tell it:
    /// a command taken back before its tick leaves no trace there. A save of before format 3
    /// reads as one past the highest number of its log.
    ///
    /// [`Simulation::next_seq`]: crate::simulation::Simulation::next_seq
    pub next_seq: u64,
    /// The accepted changes the commands went through when they were read. Not written.
    pub differences: Differences,
}

/// Why bytes are not a usable save.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SaveError {
    /// The magic is missing: not a save of this engine.
    NotASave,
    /// Written by a container format this engine does not read.
    UnsupportedVersion {
        /// Version in the file.
        found: u32,
        /// Version this engine reads.
        supported: u32,
    },
    /// Shorter than its own section lengths say.
    Truncated,
    /// The checksum does not match: the file is damaged.
    ChecksumMismatch,
    /// A save of another game.
    WrongGame {
        /// Game the caller expected.
        expected: String,
        /// Game in the file.
        found: String,
    },
    /// The checksum matched but a section does not decode: a bug in the writer, or a save whose
    /// types differ from this build's in a way it does not know.
    Malformed(String),
    /// A value could not be encoded.
    Encode(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotASave => f.write_str("not a Laplace-Schelling save file"),
            Self::UnsupportedVersion { found, supported } => {
                write!(
                    f,
                    "save format version {found} is not supported (this build reads {supported})"
                )
            }
            Self::Truncated => f.write_str("save file is truncated"),
            Self::ChecksumMismatch => f.write_str("save file is corrupted (checksum mismatch)"),
            Self::WrongGame { expected, found } => {
                write!(f, "save belongs to {found:?}, expected {expected:?}")
            }
            Self::Malformed(why) => write!(f, "save file is malformed: {why}"),
            Self::Encode(why) => write!(f, "could not encode save: {why}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Encodes a world snapshot with postcard.
pub fn encode_snapshot<T: Serialize>(state: &T) -> Result<Vec<u8>, SaveError> {
    postcard::to_allocvec(state).map_err(|e| SaveError::Encode(e.to_string()))
}

/// Decodes a world snapshot written by [`encode_snapshot`].
pub fn decode_snapshot<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, SaveError> {
    postcard::from_bytes(bytes).map_err(|e| SaveError::Malformed(format!("snapshot: {e}")))
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], SaveError> {
        if self.bytes.len() < n {
            return Err(SaveError::Truncated);
        }
        let (head, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(head)
    }

    fn u32(&mut self) -> Result<u32, SaveError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("4 bytes"),
        ))
    }

    fn u64(&mut self) -> Result<u64, SaveError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("8 bytes"),
        ))
    }

    fn section_u64(&mut self) -> Result<&'a [u8], SaveError> {
        let len = usize::try_from(self.u64()?).map_err(|_| SaveError::Truncated)?;
        self.take(len)
    }
}

/// The parts of a container whose magic, version and checksum hold.
struct Container<'a> {
    version: u32,
    header: SaveHeader,
    rest: Reader<'a>,
}

fn open<'a>(bytes: &'a [u8], expected_game: &str) -> Result<Container<'a>, SaveError> {
    if bytes.len() < MAGIC.len() || bytes[..MAGIC.len()] != MAGIC {
        return Err(SaveError::NotASave);
    }
    let mut reader = Reader {
        bytes: &bytes[MAGIC.len()..],
    };
    let version = reader.u32()?;
    if version == 0 || version > FORMAT_VERSION {
        return Err(SaveError::UnsupportedVersion {
            found: version,
            supported: FORMAT_VERSION,
        });
    }
    if bytes.len() < MAGIC.len() + 4 + CHECKSUM_LEN {
        return Err(SaveError::Truncated);
    }
    let (body, checksum) = bytes.split_at(bytes.len() - CHECKSUM_LEN);
    if blake3::hash(body).as_bytes() != checksum {
        return Err(SaveError::ChecksumMismatch);
    }
    let mut rest = Reader {
        bytes: &body[MAGIC.len() + 4..],
    };
    let header_len = rest.u32()? as usize;
    let header = rest.take(header_len)?;
    let header: SaveHeader = if version >= 4 {
        named::from_slice(header, &Changes::NONE)
            .map(|(header, _)| header)
            .map_err(|e| SaveError::Malformed(format!("header: {e}")))?
    } else {
        postcard::from_bytes(header).map_err(|e| SaveError::Malformed(format!("header: {e}")))?
    };
    if header.game != expected_game {
        return Err(SaveError::WrongGame {
            expected: expected_game.to_owned(),
            found: header.game,
        });
    }
    Ok(Container {
        version,
        header,
        rest,
    })
}

/// The bytes of the save at `path`. A file longer than any save is an error before its content is
/// in memory.
pub fn read_file(path: &std::path::Path) -> std::io::Result<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let mut bytes = Vec::new();
    if len <= MAX_FILE {
        bytes.reserve_exact(len as usize);
        // It may grow while it is read.
        file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    }
    if len > MAX_FILE || bytes.len() as u64 > MAX_FILE {
        let why = format!("{} is longer than a save may be", path.display());
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, why));
    }
    Ok(bytes)
}

/// Checks a save and reads its container's version and its header, without its content.
pub fn read_header(bytes: &[u8], expected_game: &str) -> Result<(u32, SaveHeader), SaveError> {
    open(bytes, expected_game).map(|c| (c.version, c.header))
}

/// Expands a save's content, `len` bytes of it by the save's own word.
fn expand(packed: &[u8], len: u64) -> Result<Vec<u8>, SaveError> {
    let malformed = |why: String| SaveError::Malformed(format!("content: {why}"));
    let len = usize::try_from(len)
        .ok()
        .filter(|&n| n <= MAX_CONTENT)
        .ok_or_else(|| malformed(format!("{len} bytes, more than a save may hold")))?;
    let mut decoder =
        zstd::stream::read::Decoder::with_buffer(packed).map_err(|e| malformed(e.to_string()))?;
    decoder
        .window_log_max(WINDOW_LOG_MAX)
        .map_err(|e| malformed(e.to_string()))?;
    // The buffer grows with what comes out, not with what the save says will.
    let mut out = Vec::new();
    let limit = len as u64 + 1;
    decoder
        .take(limit)
        .read_to_end(&mut out)
        .map_err(|e| malformed(e.to_string()))?;
    if out.len() != len {
        let more = if out.len() > len { "more" } else { "less" };
        return Err(malformed(format!(
            "it expands to {more} than its {len} bytes"
        )));
    }
    Ok(out)
}

impl<C: Serialize + DeserializeOwned> SaveFile<C> {
    /// The content before its compression: the same bytes for the same save on every system.
    pub fn content(&self) -> Result<Vec<u8>, SaveError> {
        let encode = |e: named::NamedError| SaveError::Encode(e.to_string());
        let log = named::to_vec(&self.log).map_err(encode)?;
        let applied = named::to_vec(&self.applied).map_err(encode)?;
        let len = self.snapshot.len() + log.len() + applied.len() + 4 * 8;
        let mut out = Vec::with_capacity(len);
        for section in [&self.snapshot, &log, &applied] {
            out.extend_from_slice(&(section.len() as u64).to_le_bytes());
            out.extend_from_slice(section);
        }
        out.extend_from_slice(&self.next_seq.to_le_bytes());
        Ok(out)
    }

    /// Encodes the container.
    pub fn encode(&self) -> Result<Vec<u8>, SaveError> {
        let header = named::to_vec(&self.header).map_err(|e| SaveError::Encode(e.to_string()))?;
        let header_len = u32::try_from(header.len())
            .map_err(|_| SaveError::Encode("header too large".into()))?;
        let content = self.content()?;
        if content.len() > MAX_CONTENT {
            return Err(SaveError::Encode("the world is too large to save".into()));
        }
        let packed = zstd::bulk::compress(&content, COMPRESSION)
            .map_err(|e| SaveError::Encode(e.to_string()))?;
        let mut out =
            Vec::with_capacity(8 + 4 + 4 + header.len() + 8 + packed.len() + CHECKSUM_LEN);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&header_len.to_le_bytes());
        out.extend_from_slice(&header);
        out.extend_from_slice(&(content.len() as u64).to_le_bytes());
        out.extend_from_slice(&packed);
        let checksum = blake3::hash(&out);
        out.extend_from_slice(checksum.as_bytes());
        Ok(out)
    }

    /// Decodes and verifies a container written for `expected_game`. `changes` are the accepted
    /// differences between the game's types and those of earlier saves.
    pub fn decode(bytes: &[u8], expected_game: &str, changes: &Changes) -> Result<Self, SaveError> {
        let Container {
            version,
            header,
            mut rest,
        } = open(bytes, expected_game)?;
        if version < 4 {
            return Self::decode_postcard(version, header, rest);
        }
        let len = rest.u64()?;
        let content = expand(rest.bytes, len)?;
        let mut reader = Reader { bytes: &content };
        let snapshot = reader.section_u64()?.to_vec();
        let written_by = |what: &str, e: named::NamedError| {
            SaveError::Malformed(format!(
                "{what} written by version {}: {e}",
                header.game_version
            ))
        };
        let (log, mut differences) = named::from_slice(reader.section_u64()?, changes)
            .map_err(|e| written_by("command log", e))?;
        let (applied, more) = named::from_slice(reader.section_u64()?, changes)
            .map_err(|e| written_by("applied commands", e))?;
        differences.merge(more);
        let next_seq = reader.u64()?;
        if !reader.bytes.is_empty() {
            return Err(SaveError::Malformed("trailing bytes in the content".into()));
        }
        let file = Self {
            header,
            snapshot,
            log,
            applied,
            next_seq,
            differences,
        };
        file.check_commands()?;
        Ok(file)
    }

    /// What the simulation takes for granted of the commands, and bytes with a good checksum may
    /// still not keep: their order and their numbers.
    fn check_commands(&self) -> Result<(), SaveError> {
        let malformed = |why: String| {
            let version = &self.header.game_version;
            Err(SaveError::Malformed(format!(
                "command log written by version {version}: {why}"
            )))
        };
        let entries = self.log.entries();
        if let Some(at) = entries.windows(2).position(|w| w[0].key() >= w[1].key()) {
            return malformed(format!("[{}] comes after a later command", at + 1));
        }
        if let Some(at) = entries.iter().position(|e| e.seq >= MAX_SEQ) {
            return malformed(format!("[{at}] has the number {}", entries[at].seq));
        }
        if self.next_seq > MAX_SEQ {
            return malformed(format!("the next number is {}", self.next_seq));
        }
        // Those of the snapshot's tick apply in order: the ones it holds come before the others.
        let now = self.log.at_tick(self.header.clock.tick);
        let holds = |e: &Stamped<C>| self.applied.contains(&e.seq);
        if let Some(w) = now.windows(2).find(|w| !holds(&w[0]) && holds(&w[1])) {
            return malformed(format!(
                "number {} was applied before number {}, which comes first",
                w[1].seq, w[0].seq
            ));
        }
        Ok(())
    }

    /// The sections of formats 1 to 3.
    fn decode_postcard(
        version: u32,
        header: SaveHeader,
        mut reader: Reader<'_>,
    ) -> Result<Self, SaveError> {
        let snapshot = reader.section_u64()?.to_vec();
        let log: CommandLog<C> = postcard::from_bytes(reader.section_u64()?)
            .map_err(|e| SaveError::Malformed(format!("command log: {e}")))?;
        let applied = if version >= 2 {
            postcard::from_bytes(reader.section_u64()?)
                .map_err(|e| SaveError::Malformed(format!("applied commands: {e}")))?
        } else {
            Vec::new()
        };
        let next_seq = if version >= 3 {
            reader.u64()?
        } else {
            let numbers = log.entries().iter().map(|e| e.seq.saturating_add(1));
            numbers.max().unwrap_or(0)
        };
        if !reader.bytes.is_empty() {
            return Err(SaveError::Malformed(
                "trailing bytes after the command log".into(),
            ));
        }
        let file = Self {
            header,
            snapshot,
            log,
            applied,
            next_seq,
            differences: Differences::default(),
        };
        file.check_commands()?;
        Ok(file)
    }

    /// Encodes in format 3, as builds before the named format wrote it. For the tests that read
    /// their saves; it goes when those saves no longer read.
    #[doc(hidden)]
    pub fn encode_postcard(&self) -> Result<Vec<u8>, SaveError> {
        let encode = |e: postcard::Error| SaveError::Encode(e.to_string());
        let header = postcard::to_allocvec(&self.header).map_err(encode)?;
        let log = postcard::to_allocvec(&self.log).map_err(encode)?;
        let applied = postcard::to_allocvec(&self.applied).map_err(encode)?;
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&(header.len() as u32).to_le_bytes());
        out.extend_from_slice(&header);
        for section in [&self.snapshot, &log, &applied] {
            out.extend_from_slice(&(section.len() as u64).to_le_bytes());
            out.extend_from_slice(section);
        }
        out.extend_from_slice(&self.next_seq.to_le_bytes());
        let checksum = blake3::hash(&out);
        out.extend_from_slice(checksum.as_bytes());
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CHECKSUM_LEN, FORMAT_VERSION, MAGIC, MAX_CONTENT, SaveError, SaveFile, SaveHeader,
        read_header,
    };
    use crate::calendar::Date;
    use crate::command::{CommandLog, Stamped};
    use crate::hash::hash_of;
    use crate::named::{Added, Changes, Differences};
    use crate::schedule::Clock;

    fn sample() -> SaveFile<String> {
        let mut log = CommandLog::new();
        log.push(Stamped {
            tick: 3,
            issuer: 1,
            seq: 0,
            command: "raise taxes".to_owned(),
        });
        let mut header = SaveHeader::new(
            "between-frontiers",
            "0.0.1",
            1925,
            Clock {
                tick: 3,
                date: Date::new(1925, 1, 4),
            },
            hash_of(&7u64),
        );
        header.label = "Brasil".into();
        SaveFile {
            header,
            snapshot: vec![1, 2, 3, 4, 5],
            log,
            applied: vec![0],
            next_seq: 4,
            differences: Differences::default(),
        }
    }

    fn reseal(mut bytes: Vec<u8>) -> Vec<u8> {
        let body_len = bytes.len() - 32;
        let checksum = blake3::hash(&bytes[..body_len]);
        bytes[body_len..].copy_from_slice(checksum.as_bytes());
        bytes
    }

    fn decode(bytes: &[u8]) -> Result<SaveFile<String>, SaveError> {
        SaveFile::decode(bytes, "between-frontiers", &Changes::NONE)
    }

    #[test]
    fn round_trips() {
        let save = sample();
        let bytes = save.encode().unwrap();
        assert_eq!(&bytes[..8], &MAGIC);
        assert_eq!(decode(&bytes), Ok(save.clone()));
        let read = read_header(&bytes, "between-frontiers");
        assert_eq!(read, Ok((FORMAT_VERSION, save.header.clone())));
        // Format 3, of the builds before.
        let before = save.encode_postcard().unwrap();
        assert_eq!(decode(&before), Ok(save.clone()));
        let read = read_header(&before, "between-frontiers");
        assert_eq!(read, Ok((3, save.header)));
    }

    #[test]
    fn rejects_foreign_corrupted_and_newer_files() {
        let bytes = sample().encode().unwrap();
        assert_eq!(decode(b""), Err(SaveError::NotASave));
        assert_eq!(decode(b"PK\x03\x04 a zip file"), Err(SaveError::NotASave));
        let mut text_mangled = bytes.clone();
        text_mangled.remove(4); // "\r\n" -> "\n"
        assert_eq!(decode(&text_mangled), Err(SaveError::NotASave));

        let mut newer = bytes.clone();
        newer[8..12].copy_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
        assert_eq!(
            decode(&newer),
            Err(SaveError::UnsupportedVersion {
                found: FORMAT_VERSION + 1,
                supported: FORMAT_VERSION
            })
        );

        for at in [12, 20, bytes.len() / 2, bytes.len() - 40, bytes.len() - 1] {
            let mut flipped = bytes.clone();
            flipped[at] ^= 0x40;
            assert_eq!(
                decode(&flipped),
                Err(SaveError::ChecksumMismatch),
                "byte {at}"
            );
        }
        assert_eq!(
            decode(&bytes[..bytes.len() - 1]),
            Err(SaveError::ChecksumMismatch)
        );
        assert_eq!(decode(&bytes[..13]), Err(SaveError::Truncated));

        assert_eq!(
            SaveFile::<String>::decode(&bytes, "another-game", &Changes::NONE),
            Err(SaveError::WrongGame {
                expected: "another-game".into(),
                found: "between-frontiers".into()
            })
        );

        // A consistent checksum over inconsistent lengths is still refused.
        let mut lying = bytes.clone();
        lying[12] = lying[12].wrapping_add(200);
        assert!(matches!(
            decode(&reseal(lying)),
            Err(SaveError::Truncated | SaveError::Malformed(_))
        ));
        for bytes in [bytes, sample().encode_postcard().unwrap()] {
            let mut trailing = bytes[..bytes.len() - 32].to_vec();
            trailing.push(0);
            trailing.extend_from_slice(&[0; 32]);
            assert!(matches!(
                decode(&reseal(trailing)),
                Err(SaveError::Malformed(_))
            ));
        }
    }

    /// A container around `content` as it is, saying it expands to `len`.
    fn container(packed: &[u8], len: u64) -> Vec<u8> {
        let mut bytes = sample().encode().unwrap();
        let header_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        bytes.truncate(16 + header_len);
        bytes.extend_from_slice(&len.to_le_bytes());
        bytes.extend_from_slice(packed);
        bytes.extend_from_slice(&[0; CHECKSUM_LEN]);
        reseal(bytes)
    }

    /// Bytes whose checksum holds and whose content lies: an error with its reason, and never
    /// the memory they ask for.
    #[test]
    fn a_content_that_lies_is_refused() {
        let why = |packed: &[u8], len: u64| match decode(&container(packed, len)) {
            Err(SaveError::Malformed(why)) => why,
            other => panic!("{other:?}"),
        };
        let content = sample().content().unwrap();
        let len = content.len() as u64;
        let packed = zstd::bulk::compress(&content, 1).unwrap();
        assert_eq!(decode(&container(&packed, len)), Ok(sample()));

        assert!(why(&packed, u64::MAX).contains("more than a save may hold"));
        assert!(why(&packed, MAX_CONTENT as u64 + 1).contains("more than a save may hold"));
        // Within the ceiling and still absurd: nothing is set aside for it.
        assert!(why(&packed, MAX_CONTENT as u64).contains("expands to less"));
        assert!(why(&packed, len + 1).contains("expands to less"));
        assert!(why(&packed, len - 1).contains("expands to more"));
        // 64 MB of zeros in a few kB: the reading stops one byte past what was declared.
        let bomb = zstd::bulk::compress(&vec![0; 64 << 20], 1).unwrap();
        assert!(bomb.len() < 100_000);
        assert!(why(&bomb, 1000).contains("expands to more than its 1000 bytes"));
        // Cut, not compressed at all, and empty.
        assert!(why(&packed[..packed.len() / 2], len).starts_with("content: "));
        assert!(why(&content, len).starts_with("content: "));
        assert!(why(&[], len).starts_with("content: "));
        // The content's own lengths.
        let mut short = content.clone();
        short[0] = 0xff;
        let packed = zstd::bulk::compress(&short, 1).unwrap();
        assert_eq!(decode(&container(&packed, len)), Err(SaveError::Truncated));
    }

    #[test]
    fn a_file_longer_than_any_save_is_not_read() {
        let path = std::env::temp_dir().join(format!("ls-long-{}", std::process::id()));
        std::fs::write(&path, b"short").unwrap();
        assert_eq!(super::read_file(&path).unwrap(), b"short");
        // It says its length and holds nothing.
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(super::MAX_FILE + 1).unwrap();
        let e = super::read_file(&path).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
        drop(file);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_log_that_does_not_read_says_who_wrote_it() {
        let bytes = sample().encode().unwrap();
        let read = SaveFile::<u8>::decode(&bytes, "between-frontiers", &Changes::NONE);
        let why = read.unwrap_err().to_string();
        assert!(
            why.contains("command log written by version 0.0.1"),
            "{why}"
        );
        assert!(why.contains("[0].command: invalid type"), "{why}");
    }

    /// A good checksum over commands no session could have logged: refused when read, in both
    /// formats, and not a panic there or at the next tick.
    #[test]
    fn commands_out_of_order_are_refused() {
        // `sample` is at tick 3. Entries are (tick, issuer, number).
        let why = |entries: &[(u64, u32, u64)], applied: &[u64], next_seq: u64| {
            let entries: Vec<_> = (entries.iter())
                .map(|&(tick, issuer, seq)| Stamped {
                    tick,
                    issuer,
                    seq,
                    command: "x".to_owned(),
                })
                .collect();
            // `push` would not take them out of order; bytes do.
            let log = postcard::from_bytes(&postcard::to_allocvec(&entries).unwrap()).unwrap();
            let file = SaveFile {
                log,
                applied: applied.to_vec(),
                next_seq,
                ..sample()
            };
            let read = decode(&file.encode().unwrap());
            assert_eq!(read, decode(&file.encode_postcard().unwrap()));
            match read {
                Ok(read) => {
                    assert_eq!(read, file);
                    String::new()
                }
                Err(SaveError::Malformed(why)) => why,
                Err(e) => panic!("{e:?}"),
            }
        };
        assert_eq!(why(&[(2, 1, 0), (3, 1, 1), (3, 1, 2)], &[1], 3), "");
        assert_eq!(why(&[], &[], 0), "");
        let late = "[1] comes after a later command";
        assert!(why(&[(3, 1, 1), (3, 1, 0)], &[], 2).contains(late));
        assert!(why(&[(3, 1, 1), (2, 1, 2)], &[], 3).contains(late));
        assert!(why(&[(3, 1, 1), (3, 1, 1)], &[], 2).contains(late));
        assert!(why(&[(3, 1, u64::MAX)], &[], 1).contains("[0] has the number"));
        assert!(why(&[], &[], u64::MAX).contains("the next number is"));
        assert!(why(&[(3, 1, 1), (3, 1, 2)], &[2], 3).contains("number 2 was applied before"));
        // A format without the next number works it out from the log's.
        let mut file = sample();
        file.log = postcard::from_bytes(
            &postcard::to_allocvec(
                &[Stamped {
                    tick: 3,
                    issuer: 1,
                    seq: u64::MAX,
                    command: "x".to_owned(),
                }]
                .to_vec(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut bytes = file.encode_postcard().unwrap();
        bytes.truncate(bytes.len() - CHECKSUM_LEN - 8);
        bytes[8..12].copy_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&[0; CHECKSUM_LEN]);
        let read = decode(&reseal(bytes));
        assert!(matches!(read, Err(SaveError::Malformed(_))), "{read:?}");
    }

    /// The world's hash says nothing of the commands: what changed in them has to be told.
    #[test]
    fn what_changed_in_the_commands_is_told() {
        #[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        #[serde(rename = "Tax")]
        struct Before {
            rate: u8,
        }
        #[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
        #[serde(rename = "Tax")]
        struct Now {
            rate: u8,
            #[serde(default)]
            region: Option<u8>,
        }
        const CHANGES: Changes = Changes {
            added: &[Added {
                ty: "Tax",
                field: "region",
                why: "every tax was national",
            }],
            ..Changes::NONE
        };
        let mut log = CommandLog::new();
        log.push(Stamped {
            tick: 3,
            issuer: 1,
            seq: 0,
            command: Before { rate: 10 },
        });
        let s = sample();
        let file = SaveFile {
            header: s.header,
            snapshot: s.snapshot,
            log,
            applied: s.applied,
            next_seq: s.next_seq,
            differences: Differences::default(),
        };
        let bytes = file.encode().unwrap();
        let same = SaveFile::<Before>::decode(&bytes, "between-frontiers", &CHANGES).unwrap();
        assert!(same.differences.is_exact());
        let read = SaveFile::<Now>::decode(&bytes, "between-frontiers", &CHANGES).unwrap();
        assert_eq!(read.log.entries()[0].command.region, None);
        assert_eq!(read.differences.added, ["Tax.region".to_owned()].into());
    }

    /// Saves of before the commands applied as issued (format 1) and of before the numbering
    /// (format 2) still read: nothing applied, and the numbers go on from the log's.
    #[test]
    fn older_formats_read() {
        let old = |file: &SaveFile<String>, version: u32, cut: usize| {
            let mut bytes = file.encode_postcard().unwrap();
            bytes.truncate(bytes.len() - 32 - cut);
            bytes[8..12].copy_from_slice(&version.to_le_bytes());
            bytes.extend_from_slice(&[0; 32]);
            decode(&reseal(bytes)).unwrap()
        };
        let mut file = sample();
        file.next_seq = 1;
        // Format 2 is format 3 without the next number.
        assert_eq!(old(&file, 2, 8), file);
        // Format 1 lacks the section of the applied ones too, empty here: its length and a byte.
        file.applied.clear();
        assert_eq!(old(&file, 1, 8 + 8 + 1), file);
    }
}
