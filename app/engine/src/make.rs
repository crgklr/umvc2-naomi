//! Makes everything, and puts it into a copy of the Marvel vs. Capcom 2 ROM. The new files go to its end.
//!
//! None of the three ROMs is ever in memory as a whole. The two that are read are checked piece by piece, and the first one is copied in the
//! same go; after that only the files that are needed are read. The new one grows on the disk.

use crate::{
    Failure, Game, Made, News, Order, Part, fighters, memory,
    output::Output,
    payload::{self, Payload},
    program,
    rom::{PLACE, Rom},
    sounds,
    stages::{self, STAGES},
    title,
    update::{self, Kept, Problem},
    words::put_u32,
    work::Work,
};
use rayon::prelude::*;
use std::{cmp::Reverse, sync::atomic::AtomicBool};

/// How the time divides, as measured. The smaller sounds and the title are made beside the stages.
const READING: f64 = 0.14;
const FIGHTING: f64 = 0.08;
const STAGING: f64 = 0.70;
const WRITING: f64 = 0.04;
const CHECKING: f64 = 0.04;
/// The room that is taken for the ROM. It gets about this large, or a little less.
pub const SIZE: u64 = 180_000_000;
/// About how many bytes come to its end.
const ADDED: f64 = 36e6;

/// How much is made at the same time. More would hardly be faster, as two of the stages take most of the time, and each takes memory.
const THREADS: usize = 4;

/// The second entry of the header's list of what is loaded into the memory: a place in the ROM, an address, a size. The game's own is
/// the first, and a place of -1 ends the list.
const LOAD: usize = 0x36C;

pub fn make(order: &Order, tell: &(dyn Fn(News) + Sync), stop: &AtomicBool) -> Result<Made, Failure> {
    memory::sparing();
    let done = newest(order, &Work::new(tell, stop));
    memory::give_back();
    done
}

/// With the newest UMVC2 there is. One that turns out not to fit the ROMs is as good as none, and the one before is taken.
fn newest(order: &Order, work: &Work) -> Result<Made, Failure> {
    let built_in = read(payload::BUILT_IN)?;
    // whether there is room for the ROM is known before anything is downloaded
    let mut output = Some(Output::reserve(order, SIZE)?);
    let mut run = |payload: &Payload| {
        let output = output.take().map_or_else(|| Output::reserve(order, SIZE), Ok)?;
        work.next(1.0);
        run(order, output, payload, work)
    };
    let made = |payload: &Payload, newer| Made { umvc2: payload.version.to_owned(), newer };

    let kept = order.updates.as_ref().and_then(|updates| Kept::read(&updates.folder, built_in.version));
    let kept = kept.as_deref().map(read).transpose()?;
    let have = kept.as_ref().unwrap_or(&built_in);
    let mut newer = None;
    match order.updates.as_ref().map(|updates| update::compile(updates, have.version, work)) {
        None | Some(Ok(None)) => {}
        Some(Err(Problem::Stopped)) => return Err(Failure::Stopped),
        Some(Err(Problem::Not(version))) => newer = Some(version),
        Some(Ok(Some(compiled))) => {
            match read(&compiled.payload).and_then(|payload| run(&payload).map(|_| made(&payload, None))) {
                Ok(made) => {
                    compiled.keep();
                    return Ok(made);
                }
                Err(Failure::Broken(why)) => newer = Some(compiled.refuse(&why)),
                Err(failure) => return Err(failure),
            }
        }
    }
    if let Some(kept) = &kept {
        match run(kept) {
            Err(Failure::Broken(why)) => log::warn!("UMVC2 {}, which has worked before: {why}", kept.version),
            done => return done.map(|_| made(kept, newer)),
        }
    }
    run(&built_in).map(|_| made(&built_in, newer))
}

fn read(compiled: &[u8]) -> Result<Payload<'_>, Failure> {
    Payload::read(compiled).ok_or_else(|| Failure::Broken("the payload is not whole".into()))
}

/// Returns the size of the new ROM and its SHA-256.
pub fn run(order: &Order, mut output: Output, payload: &Payload, work: &Work) -> Result<(usize, [u8; 32]), Failure> {
    // Threads of its own, which end with it and give their memory back.
    let threads = rayon::ThreadPoolBuilder::new().num_threads(THREADS).build();
    let threads = threads.map_err(|error| Failure::Broken(error.to_string()))?;
    let (mvc2, cvs2, made) = threads.install(|| {
        let reading = work.begin(Part::Reading, None);
        let (mvc2, cvs2) = rayon::join(
            || Rom::check(Game::Mvc2, &order.mvc2, Some(&mut output), READING * 0.6, work),
            || Rom::check(Game::Cvs2, &order.cvs2, None, READING * 0.4, work),
        );
        let (mvc2, cvs2) = (mvc2?, cvs2?);
        drop(reading);
        let made = convert(&mvc2, &cvs2, payload, work)?;
        Ok((mvc2, cvs2, made))
    })?;
    let _running = work.begin(Part::Writing, None);
    let mut new = New { rom: &mvc2, output, work };
    assemble(&mut new, &cvs2, made, payload)?;
    new.output.finish(payload.rom.map(|(_, sum)| sum), CHECKING, work)
}

/// What is made of the two ROMs' data before anything is written: all but the songs and the title's textures, which are large. The files
/// have their numbers in the new ROM.
struct Parts {
    program: Vec<(usize, Vec<u8>)>,
    stages: Vec<stages::Files>,
    fighters: Vec<(usize, Vec<u8>)>,
    sounds: Vec<(usize, sounds::Sound)>,
    title: [(usize, Vec<u8>); 2],
}

fn convert(mvc2: &Rom, cvs2: &Rom, payload: &Payload, work: &Work) -> Result<Parts, Failure> {
    // the fighters first: their pictures are shown while the rest is made
    let shared = fighters::Shared::read(mvc2)?;
    let program = program::writes(mvc2, payload)?;
    let share = FIGHTING / payload.fighters.len() as f64;
    let fighter = |index| fighters::files(index, payload, cvs2, &shared, share, work);
    let fighters: Vec<_> = (0..payload.fighters.len()).into_par_iter().map(fighter).collect::<Result<_, _>>()?;
    drop(shared);

    let weights: f64 = STAGES.iter().map(|stage| stage.weight).sum();
    let stage = |number: usize| {
        let share = STAGING * STAGES[number - 1].weight / weights;
        let models = stages::models(number, payload, cvs2, share, work)?;
        stages::files(number, models, &payload.stages[number - 1], cvs2)
    };
    let sound = |index| sounds::file(index, payload, mvc2, cvs2, work);
    let stages = || (1..=STAGES.len()).into_par_iter().map(stage).collect::<Result<_, _>>();
    let sounds = || (0..sounds::count(payload)).into_par_iter().map(sound).collect::<Result<Vec<_>, _>>();
    let (stages, (sounds, title)) = rayon::join(stages, || rayon::join(sounds, || title::models(mvc2, payload)));
    Ok(Parts {
        program,
        stages: stages?,
        fighters: fighters.into_iter().flatten().collect(),
        sounds: sounds::fitting(sounds?)?,
        title: title?,
    })
}

/// The order of the files does not matter to the game, but the result has to be the same file every time.
fn assemble(new: &mut New, cvs2: &Rom, mut made: Parts, payload: &Payload) -> Result<(), Failure> {
    for (at, bytes) in &made.program {
        new.output.put(*at, bytes)?;
    }
    let mut code = payload.code.to_vec();
    for (i, stage) in made.stages.iter().enumerate() {
        whole_steps("a stage", &[stages::PLACE, stage.came])?;
        let models = new.append(&stage.models)?;
        let textures = new.append(&cvs2.file(stage.textures)?)?;
        let entry = [models, stage.models.len(), textures, stage.came, stage.size, stage.place];
        let at = payload.stage_list + 4 * entry.len() * i;
        entry.iter().enumerate().for_each(|(i, &word)| put_u32(&mut code, at + 4 * i, word as u32));
    }
    whole_steps("the code", &[payload.address as usize])?;
    let at = new.append(&code)?;
    new.words(LOAD, &[at as u32, payload.address, code.len() as u32, u32::MAX])?;

    made.fighters.sort_by_key(|(number, _)| *number);
    for (number, data) in &made.fighters {
        new.add(*number, data)?;
    }

    // the common sounds get longer: others go where they were
    let (mut free, mut left) = new.rom.listed(sounds::COMMON);
    made.sounds.sort_by_key(|(_, sound)| Reverse(sound.size()));
    for (number, sound) in made.sounds {
        let data = sound.data(cvs2, new.work)?;
        if data.len() > left {
            new.add(number, &data)?;
            continue;
        }
        new.output.put((free & PLACE) as usize, &data)?;
        new.name(number, free, data.len())?;
        let taken = data.len().next_multiple_of(32);
        free += taken as u32;
        left = left.saturating_sub(taken);
    }

    for texture in title::textures(new.rom) {
        let (number, texels) = texture?;
        new.output.put(new.rom.range(number).start, &texels)?;
    }
    made.title.iter().try_for_each(|(number, data)| new.add(*number, data))
}

/// The cabinet reads the cartridge in steps of 32 bytes. From or to a place between them it reads nothing and stands still, which emulators do
/// not show.
fn whole_steps(what: &str, places: &[usize]) -> Result<(), Failure> {
    match places.iter().find(|place| !place.is_multiple_of(32)) {
        Some(place) => Err(Failure::Broken(format!("{what} at {place:X}"))),
        None => Ok(()),
    }
}

/// The ROM that grows.
struct New<'a, 'b> {
    /// What it began as.
    rom: &'a Rom,
    output: Output,
    work: &'a Work<'b>,
}

impl New<'_, '_> {
    /// Every file begins at a multiple of 32. Returns where it is.
    fn append(&mut self, data: &[u8]) -> Result<usize, Failure> {
        self.work.check()?;
        let at = self.output.align()?;
        self.output.append(data)?;
        self.work.advance(WRITING / ADDED * data.len() as f64);
        Ok(at)
    }

    /// Appends a file, and gives it a number.
    fn add(&mut self, number: usize, data: &[u8]) -> Result<(), Failure> {
        let at = self.append(data)?;
        self.name(number, at as u32, data.len())
    }

    fn name(&mut self, number: usize, at: u32, size: usize) -> Result<(), Failure> {
        whole_steps(&format!("file {number:03X}"), &[(at & PLACE) as usize])?;
        self.words(self.rom.entry(number), &[at, size as u32])
    }

    fn words(&mut self, at: usize, words: &[u32]) -> Result<(), Failure> {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.output.put(at, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_between_two_steps_is_refused() {
        assert_eq!(whole_steps("", &[0, 0x0C3B_7000, 32]), Ok(()));
        assert_eq!(whole_steps("a file", &[64, 0x90]), Err(Failure::Broken("a file at 90".into())));
    }
}
