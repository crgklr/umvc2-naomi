//! The file that is made: it grows on the disk, under another name beside its place until it is whole, and is gone again if it never is.

use crate::{Failure, Order, disk, rom::hex, work::Work};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

/// Small enough for a slow USB stick to take one within a second.
const CHUNK: usize = 4 << 20;
/// What is read again at a time.
const READ: usize = 1 << 20;

pub struct Output {
    part: PathBuf,
    out: PathBuf,
    /// `None` once it is closed.
    file: Option<File>,
    /// How much has been written, and how much of that the system may still have in memory only.
    end: usize,
    waiting: usize,
}

impl Output {
    /// Takes the room for it on the disk, so that it is known at once whether there is enough and whether it may be written.
    pub fn reserve(order: &Order, size: u64) -> Result<Self, Failure> {
        let Some(name) = order.out.file_name() else { return Err(Failure::Locked) };
        let mut part = OsString::from(name);
        part.push(".part");
        let part = order.out.with_file_name(part);
        let same = |a: &Path, b: &Path| fs::canonicalize(a).is_ok_and(|a| fs::canonicalize(b).is_ok_and(|b| a == b));
        let is_rom = |path: &Path| same(path, &order.mvc2) || same(path, &order.cvs2);
        if order.out.is_dir() || is_rom(&order.out) || is_rom(&part) {
            return Err(Failure::Locked);
        }
        let file = File::options().read(true).write(true).create(true).truncate(true).open(&part).map_err(why)?;
        let taken = fs4::FileExt::allocate(&file, size).map_err(why);
        // from here on it is removed if anything goes wrong
        let output = Self { part, out: order.out.clone(), file: Some(file), end: 0, waiting: 0 };
        // some file systems cannot promise the room, but all can say how much there is
        let full = match taken {
            Ok(()) => false,
            Err(Failure::Full) => true,
            Err(_) => fs4::available_space(&output.part).map_err(why)? < size,
        };
        if full {
            return Err(Failure::Full);
        }
        Ok(output)
    }

    /// Adds to the end, to the disk itself each time: the progress is true, and it can be stopped.
    pub fn append(&mut self, data: &[u8]) -> Result<(), Failure> {
        for chunk in data.chunks(CHUNK) {
            disk::write_at(self.file()?, self.end, chunk).map_err(why)?;
            self.end += chunk.len();
            self.waiting += chunk.len();
            if self.waiting >= CHUNK {
                self.file()?.sync_data().map_err(why)?;
                self.waiting = 0;
            }
        }
        Ok(())
    }

    /// Zeros up to the next multiple of 32, where the board can read a file from. Returns the place.
    pub fn align(&mut self) -> Result<usize, Failure> {
        let zeros = [0; 32];
        self.append(&zeros[..self.end.next_multiple_of(32) - self.end])?;
        Ok(self.end)
    }

    /// Writes over what is there already.
    pub fn put(&mut self, at: usize, data: &[u8]) -> Result<(), Failure> {
        if at + data.len() > self.end {
            return Err(Failure::Broken(format!("a change at {at:#X} is behind the end")));
        }
        disk::write_at(self.file()?, at, data).map_err(why)
    }

    fn file(&self) -> Result<&File, Failure> {
        self.file.as_ref().ok_or(Failure::Locked)
    }

    /// Reads all of it again, compares its SHA-256 if it is known already, and gives it its name. Returns its size and SHA-256.
    /// `share` is how much of all the work this is.
    pub fn finish(mut self, sha256: Option<&[u8]>, share: f64, work: &Work) -> Result<(usize, [u8; 32]), Failure> {
        let file = self.file()?;
        file.set_len(self.end as u64).and_then(|()| file.sync_all()).map_err(why)?;
        let mut sum = Sha256::new();
        let mut chunk = vec![0; READ];
        for at in (0..self.end).step_by(READ) {
            work.check()?;
            let chunk = &mut chunk[..READ.min(self.end - at)];
            disk::read_at(file, at, chunk).map_err(why)?;
            sum.update(&*chunk);
            work.advance(share * chunk.len() as f64 / self.end as f64);
        }
        let sum: [u8; 32] = sum.finalize().into();
        if let Some(wanted) = sha256.filter(|wanted| **wanted != sum) {
            return Err(Failure::Broken(format!(
                "the file on the disk has the SHA-256 {}, not {}",
                hex(&sum),
                hex(wanted)
            )));
        }
        drop(self.file.take()); // Windows renames no open file
        fs::rename(&self.part, &self.out).map_err(why)?;
        Ok((self.end, sum))
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        drop(self.file.take());
        fs::remove_file(&self.part).ok();
    }
}

fn why(error: io::Error) -> Failure {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge => Failure::Full,
        _ => Failure::Locked,
    }
}
