//! What the app says about files and about how it went.

use umvc2_naomi_engine::{Failure, Game, Made, NotIt, NotUsed, Part};

pub fn title(game: Game) -> [&'static str; 2] {
    match game {
        Game::Mvc2 => ["MARVEL VS.", "CAPCOM 2"],
        Game::Cvs2 => ["CAPCOM VS.", "SNK 2"],
    }
}

pub fn name(game: Game) -> &'static str {
    match game {
        Game::Mvc2 => "Marvel vs. Capcom 2",
        Game::Cvs2 => "Capcom vs. SNK 2",
    }
}

/// What is wrong with a file, in capitals and as a sentence.
pub fn wrong(why: &NotIt, file: &str, wanted: Game) -> (Vec<&'static str>, String) {
    match why {
        NotIt::Unreadable => (vec!["CAN'T", "READ IT"], format!("{file} did not open. It may be damaged.")),
        NotIt::Compressed => {
            (vec!["UNZIP IT", "FIRST"], format!("{file} is packed. Drop the .bin file that is inside."))
        }
        NotIt::NotNaomi => {
            (vec!["NOT A", "NAOMI ROM"], format!("It takes {} as a NAOMI netboot ROM, a .bin file.", name(wanted)))
        }
        NotIt::Dreamcast => (
            vec!["NEEDS THE", "ARCADE ROM"],
            format!("{file} is the Dreamcast version. Drop the NAOMI version, a .bin file."),
        ),
        NotIt::Disc => (
            vec!["NEEDS THE", "ARCADE ROM"],
            format!("{file} is for a disc version. Drop the NAOMI netboot ROM, a .bin file."),
        ),
        NotIt::Ultimate => {
            (vec!["ALREADY", "ULTIMATE"], "It takes the original Marvel vs. Capcom 2 to make another one.".to_owned())
        }
        NotIt::Other(title) => (vec!["ANOTHER", "GAME"], format!("{file} is {title}.")),
        NotIt::Size(game) => (
            vec!["WRONG", "VERSION"],
            format!("{file} is another version of {}, or part of it is missing.", name(*game)),
        ),
        NotIt::Changed(game) => (
            vec!["NOT THE", "ORIGINAL"],
            format!("{file} is {} with something changed. It takes an original copy.", name(*game)),
        ),
    }
}

/// What is going on now.
pub fn doing(part: Part, name: Option<&str>) -> String {
    match (part, name) {
        (Part::Asking, _) => "Looking for a newer UMVC2".to_owned(),
        (Part::Getting, name) => format!("Downloading UMVC2 {}", name.unwrap_or_default()),
        (Part::Compiling, name) => format!("Compiling UMVC2 {}", name.unwrap_or_default()),
        (Part::Reading, _) => "Checking your ROMs".to_owned(),
        (Part::Fighters, Some(name)) => format!("{name} joins the fight"),
        (Part::Fighters, None) => "Calling in the new fighters".to_owned(),
        (Part::Stages, Some(name)) => format!("Building {name}"),
        (Part::Stages, None) => "Building the new stages".to_owned(),
        (Part::Sounds, _) => "Adding the music and voices".to_owned(),
        (Part::Writing, _) => "Putting it all in the ROM".to_owned(),
    }
}

/// Goes on from the name of the new ROM.
pub fn made(folder: &str, made: &Made) -> String {
    let mut text =
        format!("is in {folder}, with UMVC2 {}. Load it on your cabinet like any other netboot ROM.", made.umvc2);
    if let Some(newer) = &made.newer {
        let why = match newer.why {
            NotUsed::Unusable => "does not fit the NAOMI yet",
            NotUsed::Download => "could not be downloaded",
            NotUsed::Computer => "could not be compiled on this computer",
        };
        text += &format!(" UMVC2 {} is out, but {why}.", newer.version);
    }
    text
}

/// Why there is no ROM. `Stopped` is no trouble, and a ROM that is not right goes back to its place.
pub fn trouble(failure: &Failure) -> (Vec<&'static str>, String) {
    match failure {
        Failure::Full => {
            (vec!["NO ROOM"], "The new ROM takes 180 MB. Free up some space on the disk, then try again.".to_owned())
        }
        Failure::Locked => (
            vec!["CAN'T", "SAVE IT"],
            "Neither the folder of your ROM nor your Downloads folder can be written to.".to_owned(),
        ),
        Failure::Broken(why) => {
            (vec!["THAT DIDN'T", "WORK"], format!("Your ROMs are as they were. For a report: {why}"))
        }
        Failure::Rom(..) | Failure::Stopped => (vec!["STOPPED"], String::new()),
    }
}

pub const ABOUT: &str = "The game is UMVC2 by djultra64: the fighters, the stages and the balance. It is built on \
    gibletto's decompilation of Marvel vs. Capcom 2. This app brings it to the arcade board, with UMVC2's own code and \
    the art and sound of the two ROMs you give it. Your ROMs are only read. No game comes with it. \
    Free software under the AGPL, version 3. Not connected with Capcom, Marvel, SNK or Sega.";
