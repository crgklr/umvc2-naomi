//! The folder in which the newest version that has worked is kept.

use crate::{parts, payload::Payload};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{self, Path, PathBuf},
};

/// What compiled it. Another version of this program does it anew, as it may do it in another way.
const APP: &str = env!("CARGO_PKG_VERSION");
const SUM: usize = 32;

pub struct Kept {
    folder: PathBuf,
    /// Locked as long as this is there.
    _lock: File,
}

/// The folder everything is done in. It goes away with this.
pub struct Folder(pub PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

/// On Windows a program that has just ended, or been looked at by a virus scanner, may be in use for a moment longer.
fn remove(folder: &Path) {
    for _ in 0..20 {
        if fs::remove_dir_all(folder).is_ok() || !folder.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

impl Kept {
    /// An error if this program runs a second time and is at it, or the folder cannot be written.
    pub fn open(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let lock = File::options().write(true).create(true).truncate(false).open(folder.join("lock"))?;
        lock.try_lock()?;
        // the compiler runs in another folder
        let kept = Self { folder: path::absolute(folder)?, _lock: lock };
        let work = kept.work();
        if work.exists() {
            remove(&work);
        }
        fs::remove_file(kept.coming()).ok();
        Ok(kept)
    }

    fn work(&self) -> PathBuf {
        self.folder.join("work")
    }

    fn file(&self) -> PathBuf {
        self.folder.join("umvc2.bin")
    }

    fn coming(&self) -> PathBuf {
        self.folder.join("umvc2.new")
    }

    pub fn begin(&self) -> io::Result<Folder> {
        let folder = Folder(self.work());
        fs::create_dir_all(&folder.0)?;
        Ok(folder)
    }

    /// What was compiled, if it is whole, by this version of the program, and newer than the one that is built in. Otherwise it is of no use any
    /// more, and removed.
    pub fn read(folder: &Path, built_in: &str) -> Option<Vec<u8>> {
        let file = folder.join("umvc2.bin");
        let mut data = fs::read(&file).ok()?;
        let whole = data.len() > SUM && *Sha256::digest(&data[SUM..]) == data[..SUM];
        data.drain(..SUM.min(data.len()));
        let app = || parts::Parts::read(&data).is_some_and(|parts| parts.get("app") == Some(APP.as_bytes()));
        let newer = || Payload::read(&data).is_some_and(|payload| super::is_newer(payload.version, built_in));
        if whole && app() && newer() {
            return Some(data);
        }
        fs::remove_file(file).ok();
        None
    }

    /// In place of the one before, which is there until this one is wholly on the disk.
    pub fn replace(&self, compiled: &[u8]) -> io::Result<()> {
        let data = [&*parts::write(&[("app", APP.as_bytes())]), compiled].concat();
        let write = || {
            let mut file = File::create(self.coming())?;
            file.write_all(&Sha256::digest(&data))?;
            file.write_all(&data)?;
            file.sync_all()?;
            drop(file);
            fs::rename(self.coming(), self.file())
        };
        write().inspect_err(|_| drop(fs::remove_file(self.coming())))
    }

    /// Whether this version was found to be one that cannot be used.
    pub fn has_refused(&self, version: &str) -> bool {
        fs::read_to_string(self.folder.join("refused")).is_ok_and(|text| text.lines().next() == Some(&refused(version)))
    }

    /// `why` is only for somebody who looks into the file.
    pub fn refuse(&self, version: &str, why: &str) {
        fs::write(self.folder.join("refused"), format!("{}\n{why}\n", refused(version))).ok();
    }
}

fn refused(version: &str) -> String {
    format!("{version} by {APP}")
}
