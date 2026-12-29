//! The sounds Ultimate adds, from the Capcom vs. SNK 2 ROM, in the arcade's own formats (docs/MUSIC.md).

mod bank;
mod song;

use crate::{Failure, Part, converters::Converter, fighters::Fighter, payload::Payload, rom::Rom, work::Work};

/// Numbers in the new ROM's list of files, of those the game reads nothing under (board/arcade_sound.c has the same).
const BANKS: usize = 0x12C;
const SONGS: usize = 0x130;
/// The bank of the sounds that are always there: it keeps its number, and gets longer.
pub const COMMON: usize = 0x33F;

/// In a fight the banks of its six fighters lie one behind the other from 0DB00000 on, and packed animations begin at 0DD00000. The two largest
/// of the game's own fighters take 310,784 bytes of that (docs/MUSIC.md).
const BANKS_ROOM: usize = 0x20_0000 - 310_784;

/// The bank for all in Capcom vs. SNK 2.
const CVS2_COMMON: usize = 303;

/// A sound that has been made, or a song that is made when its turn comes: those are large.
pub enum Sound {
    Bank(Vec<u8>),
    Song { index: usize, size: usize },
}

impl Sound {
    pub fn size(&self) -> usize {
        match self {
            Self::Bank(data) => data.len(),
            Self::Song { size, .. } => *size,
        }
    }

    pub fn data(self, cvs2: &Rom, work: &Work) -> Result<Vec<u8>, Failure> {
        match self {
            Self::Bank(data) => Ok(data),
            Self::Song { index, size } => {
                let song = song::make(index, cvs2, work)?.filter(|song| song.len() == size);
                song.ok_or_else(|| Failure::Broken(format!("song {index} cannot be made")))
            }
        }
    }
}

pub fn count(payload: &Payload) -> usize {
    payload.fighters.len() + song::SONGS.len() + 1
}

/// One of all the added sounds, with its file's number in the new ROM.
pub fn file(index: usize, payload: &Payload, mvc2: &Rom, cvs2: &Rom, work: &Work) -> Result<(usize, Sound), Failure> {
    if let Some(who) = payload.fighters.get(index) {
        return Ok((BANKS + who.place(), Sound::Bank(fighter(who, payload, cvs2, work)?)));
    }
    let index = index - payload.fighters.len();
    if index < song::SONGS.len() {
        return Ok((SONGS + index, Sound::Song { index, size: song::size(index, cvs2)? }));
    }
    let _running = work.begin(Part::Sounds, None);
    let common = bank::with_stage_sounds(mvc2, cvs2)?;
    let common = common.ok_or_else(|| Failure::Broken("the common sounds cannot be made".into()))?;
    Ok((COMMON, Sound::Bank(common)))
}

/// All the added sounds, if a fight with every added fighter has room for their banks.
pub fn fitting(sounds: Vec<(usize, Sound)>) -> Result<Vec<(usize, Sound)>, Failure> {
    let banks = sounds.iter().filter(|(number, _)| (BANKS..SONGS).contains(number));
    let taken: usize = banks.map(|(_, bank)| bank.size().next_multiple_of(32)).sum();
    if taken > BANKS_ROOM {
        return Err(Failure::Broken(format!("the fighters' sounds take {taken} bytes, not at most {BANKS_ROOM}")));
    }
    Ok(sounds)
}

/// A fighter's own bank, with their key and level, and Maki's sounds of the common bank, as UMVC2 makes it (converters/fighters.c).
fn fighter(who: &Fighter, payload: &Payload, cvs2: &Rom, work: &Work) -> Result<Vec<u8>, Failure> {
    let name = &who.name;
    let _running = work.begin(Part::Sounds, Some(name.clone()));
    let own = bank::read(cvs2, who.bank)?;
    let own = own.ok_or_else(|| Failure::Broken(format!("{name}: no sound bank")))?;
    let input = [("bank", &*own), ("common", &*cvs2.file(CVS2_COMMON)?)];
    payload.converters.run(Converter::FighterSound, [who.id, 0], &input, work)?.take("bank")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_banks_have_to_fit_together() {
        let banks = |size| (0..4).map(|i| (BANKS + i, Sound::Bank(vec![0; size]))).collect();
        assert!(fitting(banks(BANKS_ROOM / 4 - 32)).is_ok());
        assert!(fitting(banks(BANKS_ROOM / 4 + 32)).is_err());
        // songs are played from the cartridge
        assert!(fitting(vec![(SONGS, Sound::Song { index: 0, size: 9_000_000 })]).is_ok());
    }
}
