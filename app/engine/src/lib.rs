//! Makes Ultimate Marvel vs. Capcom 2 for the NAOMI out of two ROMs that the person has. Those are only read.
//!
//! The code for the NAOMI is UMVC2's, and so are the converters that make the games' own data into what it expects. Both are compiled from its
//! source (`compile`): beforehand for the version that is built in, and here for a newer one.

mod adpcm;
mod chips;
mod compile;
mod converters;
mod disk;
mod fighters;
mod kit;
mod lz;
mod machine;
#[cfg(feature = "maintain")]
pub mod maintain;
mod make;
mod memory;
mod model_file;
mod output;
mod parts;
mod payload;
#[cfg(test)]
#[path = "../tests/pretend/mod.rs"]
mod pretend;
mod program;
mod rom;
mod sounds;
mod source;
mod stages;
mod title;
mod twiddled;
mod update;
mod what;
mod words;
mod work;
mod zipped;

pub use update::{Newer, NotUsed, Updates};

use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// The two ROMs that are needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Game {
    Mvc2,
    Cvs2,
}

/// Why a file is not one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotIt {
    /// It cannot be read.
    Unreadable,
    /// Packed in a way that cannot be read here, such as 7z. The ROM may be in it.
    Compressed,
    NotNaomi,
    /// A copy of a Dreamcast disc, or a part of one.
    Dreamcast,
    /// Of another kind of disc, or what goes with one: MAME has Capcom vs. SNK 2 as such.
    Disc,
    /// What this program makes.
    Ultimate,
    /// Another NAOMI game, with its title.
    Other(String),
    /// The right game, but another version, or not all of it.
    Size(Game),
    /// The right game and size, but with changes in it.
    Changed(Game),
}

impl NotIt {
    /// How much it says about what someone has brought, to choose from several.
    pub fn says(&self) -> usize {
        match self {
            Self::NotNaomi => 0,
            Self::Unreadable => 1,
            Self::Compressed => 2,
            Self::Disc => 3,
            Self::Dreamcast => 4,
            Self::Other(_) => 5,
            Self::Ultimate => 6,
            Self::Size(_) | Self::Changed(_) => 7,
        }
    }
}

/// Which of the two a file is, by its header and size. This takes no time. It can be a zip with the ROM in it, and Marvel vs. Capcom 2 can
/// also be MAME's zip of the cartridge's chips, or a folder with them.
pub fn glance(file: &Path) -> Result<Game, NotIt> {
    what::open(file).map(|(game, _)| game)
}

/// The same, and then the whole file is checked, to the last byte.
pub fn identify(file: &Path) -> Result<Game, NotIt> {
    rom::identify(file)
}

/// What is needed to make the ROM.
#[derive(Debug, Clone)]
pub struct Order {
    pub mvc2: PathBuf,
    pub cvs2: PathBuf,
    /// The file to make. It is there only once it is whole, and takes the place of one that was there.
    pub out: PathBuf,
    /// Whether to look for a newer UMVC2, and where. Without this it is the one that is built in.
    pub updates: Option<Updates>,
}

/// The ROM is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The version of UMVC2 that is in it.
    pub umvc2: String,
    /// There is a newer one, and why it is not that.
    pub newer: Option<Newer>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// It looks whether there is a newer UMVC2.
    Asking,
    /// There is one, and it is downloaded. Its name is the version.
    Getting,
    /// It is compiled for the NAOMI. Its name is the version.
    Compiling,
    /// The two ROMs are read and checked to the last byte.
    Reading,
    Fighters,
    Stages,
    Sounds,
    /// The result is written, and checked to the last byte.
    Writing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// Of all the work, 0 to 1. It never goes back. `name` is what is being made, such as "Yun" or "Osaka", if it has one.
    Progress { part: Part, name: Option<String>, share: f32 },
    /// An added fighter's large picture, as soon as it is made: 0 Kyosuke, 1 Yun, 2 Maki, 3 Vega, and on. Red, green, blue, opacity.
    Portrait { fighter: usize, width: u32, height: u32, rgba: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// One of the ROMs is not what it has to be.
    Rom(Game, NotIt),
    /// There is no room for the new ROM.
    Full,
    /// It cannot be written there.
    Locked,
    /// `stop` was set.
    Stopped,
    /// Something that should never happen, for a report.
    Broken(String),
}

/// Makes the ROM. `tell` is called from more than one thread. A second or less after `stop` is set, it comes back with
/// nothing left behind.
///
/// It takes the room for the new ROM on the disk before anything else, so that `Full` and `Locked` come at once. Then, if the order says so, it
/// gets a newer UMVC2 if there is one. Whatever goes wrong with that, the ROM is made with the newest one that works.
pub fn make(order: &Order, tell: &(dyn Fn(News) + Sync), stop: &AtomicBool) -> Result<Made, Failure> {
    make::make(order, tell, stop)
}
