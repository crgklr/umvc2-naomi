//! What a ROM is read from: a file, a file in a zip, or the chips of a cartridge.

use crate::{chips::Chips, disk, zipped::Zipped};
use std::{fs::File, io};

pub enum Source {
    File(File),
    Zipped(Zipped),
    Chips(Box<Chips>),
}

impl Source {
    pub fn read_at(&self, at: usize, into: &mut [u8]) -> io::Result<()> {
        match self {
            Self::File(file) => disk::read_at(file, at, into),
            Self::Zipped(file) => file.read_at(at, into),
            Self::Chips(chips) => chips.read_at(at, into),
        }
    }
}
