//! Files put in their place whole or not at all: written beside it under a name no other writing
//! has, and moved there once on the disk. Until then what was in the place stays.

use std::fs::File;
use std::io::{ErrorKind, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Bytes on the disk beside the file they are for. Dropped before [`Self::put`], they go.
pub struct Aside {
    tmp: PathBuf,
    path: PathBuf,
}

/// Writes `bytes` beside `path`, making its folder if need be.
pub fn aside(path: &Path, bytes: &[u8]) -> Result<Aside> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let (tmp, mut file) = temporary(path)?;
    let aside = Aside {
        tmp,
        path: path.to_owned(),
    };
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(aside)
}

/// [`aside`], and then in its place.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    aside(path, bytes)?.put()
}

/// A new file named after the whole of `path`, extension and all (`quick.lss` and `quick.ron` are
/// two files), after this run of the game, and after this writing.
fn temporary(path: &Path) -> Result<(PathBuf, File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(format!(".{}-{n}.tmp", std::process::id()));
        let tmp = path.with_file_name(name);
        match File::options().write(true).create_new(true).open(&tmp) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            file => return Ok((tmp, file?)),
        }
    }
}

impl Aside {
    pub fn put(self) -> Result<()> {
        std::fs::rename(&self.tmp, &self.path)
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        // Gone already when it was put in its place.
        let _ = std::fs::remove_file(&self.tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bf-whole-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn files(dir: &Path) -> Vec<String> {
        let name = |e: Result<std::fs::DirEntry>| e.unwrap().file_name().into_string().unwrap();
        let mut all: Vec<_> = std::fs::read_dir(dir).unwrap().map(name).collect();
        all.sort();
        all
    }

    /// Two files of one stem, and two writings of one file, at the same time: none takes another's
    /// temporary, and each file ends as one of the writings, whole.
    #[test]
    fn writings_at_the_same_time_do_not_meet() {
        let dir = folder("same-time");
        let (a, b) = (dir.join("quick.lss"), dir.join("quick.ron"));
        let first = aside(&a, b"world").unwrap();
        let second = aside(&b, b"point").unwrap();
        let third = aside(&a, b"later").unwrap();
        assert_eq!(files(&dir).len(), 3);
        first.put().unwrap();
        second.put().unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), b"world");
        assert_eq!(std::fs::read(&b).unwrap(), b"point");
        third.put().unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), b"later");

        std::thread::scope(|s| {
            for (path, byte) in [(&a, b'a'), (&b, b'b')] {
                s.spawn(move || {
                    for _ in 0..20 {
                        write(path, &vec![byte; 50_000]).unwrap();
                    }
                });
            }
        });
        assert!(std::fs::read(&a).unwrap() == vec![b'a'; 50_000]);
        assert!(std::fs::read(&b).unwrap() == vec![b'b'; 50_000]);
        assert_eq!(files(&dir), ["quick.lss", "quick.ron"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_writing_that_fails_leaves_the_file_and_no_other() {
        let dir = folder("fails");
        let path = dir.join("world.lss");
        write(&path, b"before").unwrap();
        drop(aside(&path, b"given up").unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), b"before");
        // Nothing can be put in the place of a folder.
        let taken = dir.join("taken");
        std::fs::create_dir(&taken).unwrap();
        assert!(write(&taken, b"x").is_err());
        assert_eq!(files(&dir), ["taken", "world.lss"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
