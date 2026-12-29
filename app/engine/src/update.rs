//! A newer UMVC2, if there is one: it is downloaded and compiled as the first step of making a ROM, and at no other time.
//!
//! What was compiled is only kept once a whole ROM has been made with it (make.rs), and takes the place of the one before. Whatever goes wrong
//! before that, the ROM is made with the newest version that has worked, and `Newer` says why. In the folder there are never more than:
//!
//! ```text
//! umvc2.bin   what was compiled of the newest version that has worked, if it is newer than the one built in (kept.rs)
//! refused     the version that could not be used, so that it is not downloaded every time
//! lock        so that two of this program do not get in each other's way
//! work/       everything else, gone again when it is done, or at the next start
//! ```

mod archive;
mod kept;
mod releases;
#[cfg(test)]
mod tests;

use crate::{
    Failure, Part,
    compile::{self, Trouble},
    kit,
    work::Work,
};
pub(crate) use kept::Kept;
use std::{path::PathBuf, sync::atomic::AtomicBool};

/// Where newer versions come from, and where they are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Updates {
    /// A folder of this program's own. It does not have to be there.
    pub folder: PathBuf,
    /// UMVC2's page on GitHub, `Updates::GITHUB`. It has to be `https://`, or this very computer, for tests.
    pub releases: String,
}

impl Updates {
    pub const GITHUB: &str = "https://github.com/djultra64/UMVC2";

    /// The latest version at an address like `releases`, if it is newer than `have`. This takes a few seconds at most.
    pub fn newest(releases: &str, have: &str) -> Option<String> {
        let never = AtomicBool::new(false);
        let latest = releases::Releases::new(releases).latest(&Work::new(&|_| {}, &never)).ok()?;
        is_newer(&latest, have).then_some(latest)
    }

    /// Removes what a crash has left behind. For when the program starts.
    pub fn tidy(&self) {
        if self.folder.exists() {
            drop(Kept::open(&self.folder));
        }
    }
}

/// A newer version that the ROM was not made with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newer {
    pub version: String,
    pub why: NotUsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotUsed {
    /// It has something that this program cannot put on the arcade.
    Unusable,
    /// It could not be downloaded, or not in one piece.
    Download,
    /// It could not be compiled on this computer: the disk is full, or something keeps the compiler from running.
    Computer,
}

/// How much of all the work it is to get a newer version, and of that, how much the download is. As measured, with 50 Mbit/s.
const SHARE: f64 = 0.6;
const DOWNLOAD: f64 = 0.25;

/// Compiles the newest version if it is newer than `have`. Without internet there is nothing newer.
pub fn compile(updates: &Updates, have: &str, work: &Work) -> Result<Option<Compiled>, Problem> {
    let releases = releases::Releases::new(&updates.releases);
    let running = work.begin(Part::Asking, None);
    let version = match releases.latest(work) {
        Ok(version) if is_newer(&version, have) => version,
        Err(Failure::Stopped) => return Err(Problem::Stopped),
        Ok(_) => return Ok(None),
        Err(why) => {
            log::info!("the latest UMVC2 is not known: {why:?}");
            return Ok(None);
        }
    };
    let not = |why| Problem::Not(Newer { version: version.clone(), why });
    let of = |trouble: Trouble| match trouble {
        Trouble::Version(_) => not(NotUsed::Unusable),
        Trouble::Failed(Failure::Stopped) => Problem::Stopped,
        Trouble::Failed(failure) => {
            log(&version, &format!("{failure:?}"));
            not(NotUsed::Computer)
        }
    };
    let kept = Kept::open(&updates.folder).map_err(|error| of(error.into()))?;
    if kept.has_refused(&version) {
        return Err(not(NotUsed::Unusable));
    }
    let folder = kept.begin().map_err(|error| of(error.into()))?;
    work.next(SHARE);

    let getting = work.begin(Part::Getting, Some(version.clone()));
    drop(running);
    let archive = releases.archive(&version, DOWNLOAD, work);
    let unpacked = archive.and_then(|archive| archive::unpack(archive, &folder.0.join("umvc2")));
    work.check().map_err(|_| Problem::Stopped)?;
    unpacked.map_err(|error| match error.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => of(error.into()),
        _ => {
            log(&version, &error.to_string());
            not(NotUsed::Download)
        }
    })?;
    kit::unpack(&folder.0).map_err(|error| of(error.into()))?;
    drop(getting);

    let programs = folder.0.join("programs");
    match compile::compile(&folder.0, &programs, &version, 1.0 - DOWNLOAD, work) {
        Ok(payload) => Ok(Some(Compiled { payload, kept, version })),
        Err(Trouble::Version(why)) => Err(Problem::Not(refuse(&kept, version, &why))),
        Err(trouble) => Err(of(trouble)),
    }
}

/// What was compiled of a newer version. Whether it fits the ROMs is only known once one has been made with it.
pub struct Compiled {
    pub payload: Vec<u8>,
    kept: Kept,
    version: String,
}

impl Compiled {
    /// It has worked. If it cannot be written, it is compiled again the next time.
    pub fn keep(self) {
        if let Err(error) = self.kept.replace(&self.payload) {
            log(&self.version, &format!("it is not kept: {error}"));
        }
    }

    pub fn refuse(self, why: &str) -> Newer {
        refuse(&self.kept, self.version, why)
    }
}

fn refuse(kept: &Kept, version: String, why: &str) -> Newer {
    log(&version, why);
    kept.refuse(&version, why);
    Newer { version, why: NotUsed::Unusable }
}

pub enum Problem {
    Stopped,
    Not(Newer),
}

fn log(version: &str, why: &str) {
    log::warn!("UMVC2 {version}: {why}");
}

/// `0.10.0` is newer than `0.9.1`. One that is not made of numbers is newer if it is another one.
fn is_newer(offered: &str, have: &str) -> bool {
    let numbers = |version: &str| -> Option<Vec<u32>> {
        let mut numbers = version.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<_>>>()?;
        while numbers.last() == Some(&0) {
            numbers.pop();
        }
        Some(numbers)
    };
    match (numbers(offered), numbers(have)) {
        (Some(offered), Some(have)) => offered > have,
        _ => offered != have,
    }
}

#[cfg(test)]
mod versions {
    use super::*;

    #[test]
    fn versions_are_compared_by_their_numbers() {
        for (offered, have, newer) in [
            ("0.3.4", "0.3.3", true),
            ("0.10.0", "0.9.1", true),
            ("1.0", "0.3.3", true),
            ("0.3.3", "0.3.3", false),
            ("0.3.3.0", "0.3.3", false),
            ("0.3.2", "0.3.3", false),
            ("0.4-beta", "0.3.3", true),
            ("0.4-beta", "0.4-beta", false),
        ] {
            assert_eq!(is_newer(offered, have), newer, "{offered} {have}");
        }
    }
}
