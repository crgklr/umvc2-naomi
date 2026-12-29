//! The two ROMs: whether each is the very one this program was made for, and the files in it.

use crate::{Failure, Game, NotIt, output::Output, source::Source, what, words::u32_at, work::Work};
use sha2::{Digest, Sha256};
use std::{ops::Range, path::Path};

pub struct Known {
    pub game: Game,
    pub title: &'static str,
    pub serial: &'static [u8],
    pub size: u64,
    sha256: &'static str,
    /// Where it lists its files, and how many.
    list: usize,
    files: usize,
}

pub const KNOWN: [Known; 2] = [
    Known {
        game: Game::Mvc2,
        title: "MARVEL VS CAPCOM2",
        serial: b"BBG0",
        size: 143_242_752,
        sha256: "2d82c41a16f8fa872f5e03f208cb4cf7023d083ac5ab97c8f2da85dfe2e9d198",
        list: 0x2085D4,
        files: 884,
    },
    Known {
        game: Game::Cvs2,
        title: "CAPCOM VS SNK 2",
        serial: b"BDV0",
        size: 159_383_552,
        sha256: "38fdb297f3c11a780d851c3a0b409cd57cc3f83c0a784deae1e4211e3a6feff5",
        list: 0x149944,
        files: 369,
    },
];

/// The places in the ROMs' lists of files have other bits above these.
pub const PLACE: u32 = 0x1FFF_FFFF;

const CHUNK: usize = 1 << 20;

fn known(game: Game) -> &'static Known {
    &KNOWN[game as usize]
}

pub fn hex(sum: &[u8]) -> String {
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// See [`crate::identify`].
pub fn identify(path: &Path) -> Result<Game, NotIt> {
    let (game, source) = what::open(path)?;
    let known = known(game);
    let mut sum = Sha256::new();
    let mut chunk = vec![0; CHUNK];
    for at in (0..known.size as usize).step_by(CHUNK) {
        let chunk = &mut chunk[..CHUNK.min(known.size as usize - at)];
        source.read_at(at, chunk).map_err(|_| NotIt::Unreadable)?;
        sum.update(&*chunk);
    }
    if hex(&sum.finalize()) == known.sha256 { Ok(game) } else { Err(NotIt::Changed(game)) }
}

/// A ROM that has been checked. What is needed of it is read when it is needed.
pub struct Rom {
    game: Game,
    source: Source,
    /// Its list of files as it is there: of each its place and its size.
    files: Vec<u8>,
}

impl Rom {
    /// Reads and checks all of it. `copy` gets the same bytes. `share` is how much of all the work this is.
    pub fn check(
        game: Game,
        path: &Path,
        mut copy: Option<&mut Output>,
        share: f64,
        work: &Work,
    ) -> Result<Self, Failure> {
        let known = known(game);
        let not = |why| Failure::Rom(game, why);
        let (found, source) = what::open(path).map_err(not)?;
        if found != game {
            return Err(not(NotIt::Other(KNOWN[found as usize].title.to_owned())));
        }
        let size = known.size as usize;
        let mut sum = Sha256::new();
        let mut chunk = vec![0; CHUNK];
        for at in (0..size).step_by(CHUNK) {
            work.check()?;
            let chunk = &mut chunk[..CHUNK.min(size - at)];
            source.read_at(at, chunk).map_err(|_| not(NotIt::Unreadable))?;
            sum.update(&*chunk);
            if let Some(copy) = &mut copy {
                copy.append(chunk)?;
            }
            work.advance(share * chunk.len() as f64 / size as f64);
        }
        if hex(&sum.finalize()) != known.sha256 {
            return Err(not(NotIt::Changed(game)));
        }
        let mut rom = Self { game, source, files: Vec::new() };
        rom.files = rom.read(known.list..known.list + 8 * known.files)?;
        Ok(rom)
    }

    pub fn read(&self, range: Range<usize>) -> Result<Vec<u8>, Failure> {
        let mut data = vec![0; range.len()];
        let read = self.source.read_at(range.start, &mut data);
        read.map(|()| data).map_err(|_| Failure::Rom(self.game, NotIt::Unreadable))
    }

    /// Where the entry of a file is in the ROM: its place and its size.
    pub fn entry(&self, number: usize) -> usize {
        known(self.game).list + 8 * number
    }

    /// The entry itself.
    pub fn listed(&self, number: usize) -> (u32, usize) {
        (u32_at(&self.files, 8 * number), u32_at(&self.files, 8 * number + 4) as usize)
    }

    /// Where a file is.
    pub fn range(&self, number: usize) -> Range<usize> {
        let (at, size) = self.listed(number);
        let at = (at & PLACE) as usize;
        at..at + size
    }

    pub fn file(&self, number: usize) -> Result<Vec<u8>, Failure> {
        self.read(self.range(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::what::made::rom;

    #[test]
    fn a_change_is_found() {
        let made = rom("changed", b"MARVEL VS CAPCOM2", b"BBG0", KNOWN[0].size);
        assert_eq!(identify(&made.0), Err(NotIt::Changed(Game::Mvc2)));
        let made = rom("changed-short", b"MARVEL VS CAPCOM2", b"BBG0", 4096);
        assert_eq!(identify(&made.0), Err(NotIt::Size(Game::Mvc2)));
    }
}
