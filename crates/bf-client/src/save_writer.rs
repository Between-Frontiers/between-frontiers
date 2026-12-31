//! Writes saves to disk, away from the simulation, which only copies the campaign: hashing a
//! century's world, writing it by names and compressing it take as long as simulating a third of a
//! month, and the disk takes what it takes. One thread writes them in the order they were asked
//! for, so the last one asked for is the one that stays.
//!
//! A save written in the format of before is copied aside before the first new one takes its
//! place ([`old_copy`]), and the copy goes when the new one has been read back
//! ([`read_back`]).
//!
//! The thread outlives the campaign it writes for: a player who leaves does not wait for the disk.
//! Whoever then reads the campaign's folder, or puts another world in it, waits in [`settle`] for
//! the saves of before ([`InFlight`]).

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use bf_sim::game::{CampaignCopy, Session};
use laplace_schelling::StateHash;
use laplace_schelling::save::MAGIC;

use crate::points::Point;
use crate::saves::Save;
use crate::watched::Watched;

/// A save to write, and who waits for it.
struct Job {
    campaign: CampaignCopy,
    watched: Watched,
    flight: InFlight,
    reply: Sender<Result<(), String>>,
}

static IN_FLIGHT: (Mutex<Vec<PathBuf>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());

/// The files a save was asked for and has not finished writing. It counts from when the save is
/// asked for, before the simulation even hears of it, until it is written, or dropped on the way.
#[derive(Debug)]
pub struct InFlight {
    paths: Vec<PathBuf>,
    /// The restore point among them, recorded once written, whoever is left to hear of it.
    point: Option<(Save, Point)>,
}

impl InFlight {
    pub fn to(paths: Vec<PathBuf>) -> Self {
        let mut all = IN_FLIGHT.0.lock().unwrap_or_else(|e| e.into_inner());
        all.extend(paths.iter().cloned());
        Self { paths, point: None }
    }

    /// The same, one of the files being the engine save of `point` of the campaign `save`.
    pub fn with_point(mut self, save: Save, point: Point) -> Self {
        self.point = Some((save, point));
        self
    }

    fn land(&self, bytes: &[u8], hash: StateHash, watched: Watched) -> std::io::Result<()> {
        (self.paths.iter()).try_for_each(|path| write(path, bytes))?;
        // The campaign is saved: without this file it opens with less of the past on the charts.
        let _ = watched.write(hash, &self.paths);
        if let Some((save, point)) = &self.point {
            crate::points::record(save, point.clone())?;
        }
        Ok(())
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        let mut all = IN_FLIGHT.0.lock().unwrap_or_else(|e| e.into_inner());
        for path in &self.paths {
            if let Some(at) = all.iter().position(|p| p == path) {
                all.swap_remove(at);
            }
        }
        IN_FLIGHT.1.notify_all();
    }
}

/// How long [`settle`] waits for a disk that does not answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// Waits for the saves in flight to the folder `dir`: after it, nothing asked for before lands
/// there. An error when one takes too long, and then the folder is not to be touched.
pub fn settle(dir: &Path) -> std::io::Result<()> {
    settle_within(dir, PATIENCE)
}

fn settle_within(dir: &Path, limit: Duration) -> std::io::Result<()> {
    let all = IN_FLIGHT.0.lock().unwrap_or_else(|e| e.into_inner());
    let (_all, waited) = IN_FLIGHT
        .1
        .wait_timeout_while(all, limit, |all| all.iter().any(|p| p.starts_with(dir)))
        .unwrap_or_else(|e| e.into_inner());
    if waited.timed_out() {
        let why = format!("{} is still being written", dir.display());
        return Err(Error::new(ErrorKind::TimedOut, why));
    }
    Ok(())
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
                    let file = (job.campaign.save_file())
                        .and_then(|file| Ok((file.encode()?, file.header.state_hash)))
                        .map_err(|e| e.to_string());
                    let done = file.and_then(|(bytes, hash)| {
                        (job.flight.land(&bytes, hash, job.watched)).map_err(|e| e.to_string())
                    });
                    drop(job.flight);
                    let _ = job.reply.send(done);
                }
            })
            .expect("spawn the thread that writes saves");
        Self(tx)
    }

    /// Copies the session as it is now and leaves the rest to the thread, which answers on `reply`.
    pub fn save(
        &self,
        session: &Session,
        watched: Watched,
        flight: InFlight,
        label: &str,
        reply: Sender<Result<(), String>>,
    ) {
        let campaign = session.copy(crate::saves::GAME_VERSION, label);
        // A thread that died drops the job, and the one who waits is told.
        let _ = self.0.send(Job {
            campaign,
            watched,
            flight,
            reply,
        });
    }
}

/// Puts `bytes` at `path`, whole or not at all: what was there stays until they are on the disk.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let new = crate::whole_file::aside(path, bytes)?;
    keep_old(path)?;
    new.put()
}

/// Where the save of before the format by names waits.
pub fn old_copy(path: &Path) -> PathBuf {
    path.with_extension("lss.old")
}

/// The format of the save at `path`: `None` when there is no file, 0 when it is not a save. A file
/// that is there and does not read is an error, not an absence.
fn format(path: &Path) -> std::io::Result<Option<u32>> {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        file => file?,
    };
    let mut start = Vec::new();
    file.take(MAGIC.len() as u64 + 4).read_to_end(&mut start)?;
    let version = (start.strip_prefix(&MAGIC)).and_then(|v| v.try_into().ok());
    Ok(Some(version.map_or(0, u32::from_le_bytes)))
}

/// Copies the save at `path` aside when it is of the format of before. The first copy stays: a
/// later one could only be of a point put back, which the points keep. What it cannot find out
/// stops the new save from taking the place.
fn keep_old(path: &Path) -> std::io::Result<()> {
    let old = old_copy(path);
    let new = |f| f >= bf_sim::save_format::NAMED_FORMAT;
    if format(path)?.is_none_or(new) || old.try_exists()? {
        return Ok(());
    }
    crate::whole_file::write(&old, &std::fs::read(path)?)
}

/// The save at `path` was read into `session`, its hash checked: the copy of the format of before
/// is no longer needed.
pub fn read_back(path: &Path, session: &Session) {
    let new = |f| f >= bf_sim::save_format::NAMED_FORMAT;
    // A world adapted to other types was not checked against its hash.
    if format(path).is_ok_and(|f| f.is_some_and(new)) && session.adapted().is_exact() {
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
            let flight = InFlight::to(vec![path.clone(), point.clone()]);
            writer.save(&session, Watched::default(), flight, "x", reply);
            answer.recv().unwrap().unwrap();
            assert_eq!(std::fs::read(old_copy(&path)).unwrap(), before);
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
        let mut left: Vec<_> = (std::fs::read_dir(&dir).unwrap())
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["points", "world.lss", "world.track"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A save that is there and cannot be looked at is not taken for none.
    #[test]
    fn a_save_that_does_not_read_is_not_replaced() {
        let dir = std::env::temp_dir().join(format!("bf-save-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A folder in its place opens or not, by the system, and never reads.
        let path = dir.join("world.lss");
        std::fs::create_dir(&path).unwrap();
        assert!(format(&path).is_err());
        assert!(keep_old(&path).is_err());
        assert!(write(&path, b"new").is_err());
        assert!(path.is_dir());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // None there, and something there that is not a save: kept aside, since nobody read it.
        std::fs::remove_dir(&path).unwrap();
        assert_eq!(format(&path).unwrap(), None);
        write(&path, b"short").unwrap();
        assert!(!old_copy(&path).exists());
        assert_eq!(format(&path).unwrap(), Some(0));
        write(&path, b"new").unwrap();
        assert_eq!(std::fs::read(old_copy(&path)).unwrap(), b"short");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Who opens a campaign waits for the saves asked for before, even those of a session that is
    /// gone, and for those of no other campaign.
    #[test]
    fn a_folder_settles_when_its_saves_are_written() {
        let dir = std::env::temp_dir().join(format!("bf-settle-{}", std::process::id()));
        let (here, other) = (dir.join("here"), dir.join("here too"));
        let soon = Duration::from_millis(20);
        settle_within(&here, soon).unwrap();
        let points = InFlight::to(vec![here.join("world.lss"), here.join("points/p1.lss")]);
        let world = InFlight::to(vec![here.join("world.lss")]);
        settle_within(&other, soon).unwrap();
        let late = settle_within(&here, soon).unwrap_err();
        assert_eq!(late.kind(), ErrorKind::TimedOut);
        drop(points);
        assert!(settle_within(&here, soon).is_err(), "the other one is left");
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(soon);
                drop(world);
            });
            settle_within(&here, Duration::from_secs(30)).unwrap();
        });
        settle_within(&here, soon).unwrap();
    }

    /// A point asked for by a session that left before the answer is in the campaign's list.
    #[test]
    fn a_point_is_recorded_with_nobody_waiting() {
        let start = Date::new(1925, 1, 1);
        let root = std::env::temp_dir().join(format!("bf-point-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let save = crate::saves::create(&root, "Left", 1, start).unwrap();
        let point = Point {
            id: "p1".into(),
            kind: crate::points::Kind::Manual,
            name: Some("Antes".into()),
            date: start,
            written: 1,
            bytes: 0,
        };
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = bf_sim::data::GameData::load(&data).unwrap();
        let session = Session::new(data.new_world(), 1, start, 1, None);
        let (reply, answer) = channel();
        drop(answer);
        let path = crate::points::save_path(&save, "p1");
        let flight = InFlight::to(vec![path]).with_point(save.clone(), point.clone());
        let writer = SaveWriter::start();
        writer.save(&session, Watched::default(), flight, "x", reply);
        drop(writer);
        settle(&save.dir).unwrap();
        let listed = crate::points::list(&save);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, point.name);
        assert!(listed[0].bytes > 0);
        let _ = std::fs::remove_dir_all(root);
    }
}
