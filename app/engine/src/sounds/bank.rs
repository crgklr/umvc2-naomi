//! The game's common sound bank with the added stages' sounds in it, under a key of their own.

use super::COMMON;
use crate::{
    Failure,
    rom::Rom,
    words::{add_u32, pad, put_u32, u16_at, u32_at},
};
use std::collections::BTreeSet;

/// The key UMVC2 plays them by here, and the byte that follows a key in the list.
const KEY: [u8; 2] = [0x50, 0xA9];
/// By how much UMVC2 lowers these banks, in the units of the bank's curve (3/16 dB).
const DOWN: i32 = 53;

/// Of each added stage, the sounds its code asks for, from number 8 on: their sequence and their channel in its own bank (UMVC2's
/// stage_audio.c; Barentsburg's 11 to 13 play on 15 although that table says 16, in Capcom's game too).
const STAGE_SOUNDS: [(usize, &[(usize, u8)]); 8] = [
    (1, &[(3, 16)]),
    (3, &[(3, 15), (4, 16), (5, 15), (6, 16)]),
    (5, &[(3, 16)]),
    (6, &[(3, 16), (4, 16), (5, 16), (6, 15), (7, 15), (8, 15)]),
    (7, &[(3, 16)]),
    (8, &[(4, 16), (5, 16), (6, 16)]),
    (9, &[(4, 16), (5, 16), (6, 16), (7, 16)]),
    (10, &[(4, 14), (5, 15), (6, 16), (7, 16)]),
];
/// The file of the first stage's bank in Capcom vs. SNK 2.
const STAGE_BANKS: usize = 311;

// where a bank has the places of its parts, and the size of what is in them
const SIZE: usize = 8;
const CHANNELS: usize = 0x20;
const AFTER_CHANNELS: usize = 0x24;
const CURVE: usize = 0x28;
const SEQUENCES: usize = 0x2C;
const PROGRAMS: usize = 0x30;
const WAVES: usize = 0x3C;
const CHANNEL: usize = 32;
const PROGRAM: usize = 64;
const WAVE: usize = 16;
/// The programs' own head, and that of the waves.
const PROGRAMS_HEAD: usize = 0x50;
const WAVES_HEAD: usize = 4;

struct Sound<'a> {
    channel: u8,
    velocity: u8,
    program: &'a [u8],
    wave: &'a [u8],
    samples: &'a [u8],
}

/// A sound bank of a ROM, without what is behind it in its file.
pub fn read(rom: &Rom, number: usize) -> Result<Option<Vec<u8>>, Failure> {
    let mut file = rom.file(number)?;
    let whole = file.starts_with(b"DTPK") && u32_at(&file, SIZE) as usize <= file.len();
    file.truncate(if whole { u32_at(&file, SIZE) as usize } else { 0 });
    Ok(whole.then_some(file))
}

fn place(bank: &[u8], part: usize) -> usize {
    u32_at(bank, part) as usize
}

/// `banks` are those of the stages in `STAGE_SOUNDS`.
fn stage_sounds(banks: &[Vec<u8>]) -> Option<Vec<Sound<'_>>> {
    let mut out = Vec::new();
    for ((stage, sounds), bank) in STAGE_SOUNDS.into_iter().zip(banks) {
        let sequences = &bank[place(bank, SEQUENCES)..];
        if sequences[0] != 0 || sequences[6..8] != [0x3C + stage as u8 - 1, KEY[1]] {
            return None;
        }
        let list = usize::from(u16_at(sequences, 4));
        for &(sequence, channel) in sounds {
            let note = &sequences[u32_at(sequences, list + 4 + 4 * sequence) as usize..][..6];
            let &[0xC0, on, program, velocity, 0x80, 0xFF] = note else { return None };
            if on != 0xCF + channel {
                return None;
            }
            let program = &bank[place(bank, PROGRAMS) + PROGRAMS_HEAD + PROGRAM * usize::from(program)..][..PROGRAM];
            let wave = &bank[place(bank, WAVES) + WAVES_HEAD + WAVE * usize::from(program[2])..][..WAVE];
            let samples = &bank[(u32_at(wave, 0) & 0x7F_FFFF) as usize..][..u32_at(wave, 12) as usize];
            // the channels that the common bank does not use
            let channel = channel - 14 + 11;
            out.push(Sound { channel, velocity, program, wave, samples });
        }
    }
    Some(out)
}

/// `None` if a bank is not as it should be.
pub fn with_stage_sounds(mvc2: &Rom, cvs2: &Rom) -> Result<Option<Vec<u8>>, Failure> {
    let common = read(mvc2, COMMON)?;
    let banks = STAGE_SOUNDS.iter().map(|(stage, _)| read(cvs2, STAGE_BANKS + stage - 1));
    let banks = banks.collect::<Result<Option<Vec<_>>, _>>()?;
    Ok(common.zip(banks).and_then(|(common, banks)| grown(&common, &banks)))
}

fn grown(bank: &[u8], banks: &[Vec<u8>]) -> Option<Vec<u8>> {
    let sounds = stage_sounds(banks)?;
    let [channels, sequences, programs, waves] = [CHANNELS, SEQUENCES, PROGRAMS, WAVES].map(|part| place(bank, part));
    let wave_count = place(bank, waves) + 1;
    let waves_end = waves + WAVES_HEAD + WAVE * wave_count;
    let program_count = (waves - programs - PROGRAMS_HEAD) / PROGRAM;
    let channels_end = channels + 12 + CHANNEL;
    if program_count + sounds.len() > 256 || place(bank, AFTER_CHANNELS) != channels_end {
        return None;
    }

    // the channels: a record for each one used, like the one there
    let used: BTreeSet<u8> = sounds.iter().map(|sound| sound.channel).collect();
    let mut out = bank[..channels_end].to_vec();
    out[channels + 4] += used.len() as u8;
    for channel in &used {
        let at = out.len();
        out.extend(&bank[channels + 12..channels_end]);
        out[at + 1] = channel - 1;
    }
    let grown = (CHANNEL * used.len()) as u32;
    out.extend(&bank[channels_end..sequences]);
    for part in [AFTER_CHANNELS, CURVE, SEQUENCES] {
        put_u32(&mut out, part, u32_at(bank, part) + grown);
    }

    // The sequences: the list of keys grows over the first key's list of sounds, which moves behind the rest. Then the new key's list and
    // its notes.
    let mut list = bank[sequences..programs].to_vec();
    let keys = usize::from(list[0]) + 1;
    let first = usize::from(u16_at(&list, 4));
    if first != 4 + 4 * keys {
        return None;
    }
    let moved = list.len();
    list.extend_from_within(first..first + 4 + 4 * (usize::from(list[first]) + 1));
    list[4..6].copy_from_slice(&(moved as u16).to_le_bytes());
    list[0] += 1;
    let new_list = list.len() as u16;
    list[first..first + 2].copy_from_slice(&new_list.to_le_bytes());
    list[first + 2..first + 4].copy_from_slice(&KEY);
    list.extend([sounds.len() as u8 - 1, 0, 0, 0]);
    let notes = list.len() + 4 * sounds.len();
    (0..sounds.len()).for_each(|i| add_u32(&mut list, (notes + 6 * i) as u32));

    let mut program_part = bank[programs..waves].to_vec();
    let mut entries = bank[waves..waves_end].to_vec();
    let mut samples = bank[waves_end..].to_vec();
    pad(&mut samples, 4);
    let curve = &bank[place(bank, CURVE) + 4..][..128];
    let mut known: Vec<(&[u8], &[u8])> = Vec::new();
    for (i, sound) in sounds.iter().enumerate() {
        let number = program_count + i;
        let same = (sound.samples, &sound.wave[3..12]);
        let wave = known.iter().position(|other| *other == same).unwrap_or_else(|| {
            known.push(same);
            add_u32(&mut entries, u32_at(sound.wave, 0) & 0xFF80_0000 | samples.len() as u32);
            entries.extend(&sound.wave[4..]);
            samples.extend(sound.samples);
            pad(&mut samples, 4);
            known.len() - 1
        });
        // UMVC2 lowers these banks' curve; the common bank's has to stay, so the note is that much softer
        let wanted = i32::from(curve[usize::from(sound.velocity)]) - DOWN;
        let soft = (1..128u8).min_by_key(|&soft| (i32::from(curve[usize::from(soft)]) - wanted).abs())?;
        let (low, high) = ((number & 127) as u8, (number >> 7) as u8);
        list.extend([0xC0, 0xCF + sound.channel, low, soft, 0x80 | high, 0xFF]);
        let at = program_part.len();
        program_part.extend(sound.program);
        program_part[at] = number as u8;
        program_part[at + 2] = (wave_count + wave) as u8;
    }
    pad(&mut list, 4);
    let last_program = (program_count + sounds.len() - 1) as u16;
    program_part[0x10..0x12].copy_from_slice(&last_program.to_le_bytes());
    let all_waves = wave_count + known.len();
    put_u32(&mut entries, 0, all_waves as u32 - 1);

    out.extend(list);
    let place = out.len() as u32;
    put_u32(&mut out, PROGRAMS, place);
    out.extend(program_part);
    let place = out.len() as u32;
    put_u32(&mut out, WAVES, place);
    // the waves' places in the bank: all of the samples have moved
    let samples_at = place + entries.len() as u32;
    for wave in 0..all_waves {
        let at = WAVES_HEAD + WAVE * wave;
        let before = if wave < wave_count { waves_end as u32 } else { 0 };
        let moved = u32_at(&entries, at) + samples_at - before;
        put_u32(&mut entries, at, moved);
    }
    out.extend(entries);
    out.extend(samples);
    let size = out.len() as u32;
    put_u32(&mut out, SIZE, size);
    Some(out)
}
