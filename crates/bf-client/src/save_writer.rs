//! Writes saves to disk, away from the simulation: compressing a century's world takes as long as
//! simulating a third of a month, and the disk takes what it takes. One thread writes them in the
//! order they were asked for, so the last one asked for is the one that stays.
//!
//! A save written in the format of before is copied aside before the first new one takes its
//! place ([`old_copy`]), and the copy goes when the new one has been read back
//! ([`read_back`]).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};

use bf_sim::game::{GameCommand, Session};
use laplace_schelling::save::{MAGIC, SaveFile};

/// A save to write, and who waits for it.
struct Job {
    file: SaveFile<GameCommand>,
    paths: Vec<PathBuf>,
    reply: Sender<Result<(), String>>,
}

/// The writing thread. It ends when this is dropped and the saves asked for are written.
pub struct SaveWriter(Sender<Job>);

impl SaveWriter {
    pub fn start() -> Self {
        let (tx, rx) = channel::<Job>();
        std::thread::Builder::new()
            .name("saves".into())
            .spawn(move || {
                for job in rx {
                    let bytes = job.file.encode().map_err(|e| e.to_string());
                    let done = bytes.and_then(|bytes| {
                        (job.paths.iter())
                            .try_for_each(|path| write(path, &bytes))
                            .map_err(|e| e.to_string())
                    });
                    let _ = job.reply.send(done);
                }
            })
            .expect("spawn the thread that writes saves");
        Self(tx)
    }

    /// Takes the session as it is now and leaves the rest to the thread, which answers on `reply`.
    pub fn save(
        &self,
        session: &Session,
        paths: Vec<PathBuf>,
        label: &str,
        reply: Sender<Result<(), String>>,
    ) {
        match session.save_file(crate::saves::GAME_VERSION, label) {
            // A thread that died drops the job, and the one who waits is told.
            Ok(file) => drop(self.0.send(Job { file, paths, reply })),
            Err(e) => drop(reply.send(Err(e.to_string()))),
        }
    }
}

/// Puts `bytes` at `path`, whole or not at all: what was there stays until they are on the disk.
fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    keep_old(path)?;
    std::fs::rename(tmp, path)
}

/// Where the save of before the format by names waits.
pub fn old_copy(path: &Path) -> PathBuf {
    path.with_extension("lss.old")
}

/// The format of the save at `path`, if there is one.
fn format(path: &Path) -> Option<u32> {
    use std::io::Read;
    let mut start = [0; 12];
    let mut file = std::fs::File::open(path).ok()?;
    file.read_exact(&mut start).ok()?;
    let version = start.strip_prefix(&MAGIC)?;
    Some(u32::from_le_bytes(version.try_into().ok()?))
}

/// Copies the save at `path` aside when it is of the format of before. The first copy stays: a
/// later one could only be of a point put back, which the points keep.
fn keep_old(path: &Path) -> std::io::Result<()> {
    let old = old_copy(path);
    if old.exists() || format(path).is_none_or(|f| f >= bf_sim::save_format::NAMED_FORMAT) {
        return Ok(());
    }
    let tmp = path.with_extension("old.tmp");
    std::fs::copy(path, &tmp)?;
    std::fs::File::options()
        .write(true)
        .open(&tmp)?
        .sync_all()?;
    std::fs::rename(tmp, old)
}

/// The save at `path` was read into `session`, its hash checked: the copy of the format of before
/// is no longer needed.
pub fn read_back(path: &Path, session: &Session) {
    let new = format(path).is_some_and(|f| f >= bf_sim::save_format::NAMED_FORMAT);
    // A world adapted to other types was not checked against its hash.
    if new && session.adapted().is_exact() {
        let _ = std::fs::remove_file(old_copy(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laplace_schelling::calendar::Date;

    #[test]
    fn a_save_of_before_waits_aside_until_the_new_one_reads() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = bf_sim::data::GameData::load(&root).unwrap();
        let start = Date::new(1925, 1, 1);
        let session = Session::new(data.new_world(), 1, start, 1, Some(data.rules()));
        let dir = std::env::temp_dir().join(format!("bf-save-writer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("world.lss");
        let mut before = session.save_file("old", "x").unwrap();
        before.snapshot =
            bf_sim::save_format::encode_world_postcard(session.world(), None).unwrap();
        let before = before.encode_postcard().unwrap();
        std::fs::write(&path, &before).unwrap();

        let load = || Session::load(&std::fs::read(&path).unwrap(), 1, Some(data.rules()));
        // Read, and not yet written again: nothing to keep or to remove.
        read_back(&path, &load().unwrap());
        assert!(!old_copy(&path).exists());

        let writer = SaveWriter::start();
        for n in 0..2 {
            let (reply, answer) = channel();
            let point = dir.join(format!("points/p{n}.lss"));
            writer.save(&session, vec![path.clone(), point.clone()], "x", reply);
            answer.recv().unwrap().unwrap();
            assert_eq!(std::fs::read(&old_copy(&path)).unwrap(), before);
            assert_eq!(
                std::fs::read(&path).unwrap(),
                std::fs::read(&point).unwrap()
            );
            assert!(!old_copy(&point).exists());
        }
        let back = load().unwrap();
        assert_eq!(back.state_hash(), session.state_hash());
        read_back(&path, &back);
        assert!(!old_copy(&path).exists());
        assert!(!path.with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
