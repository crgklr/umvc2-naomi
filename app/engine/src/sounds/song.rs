//! The added stages' songs: the ROM's own bytes, but for an end that meets the beginning, because the arcade's player plays them in a loop.

use crate::{
    Failure,
    adpcm::{Decoder, SCALE, SMALLEST},
    rom::Rom,
    words::{put_u32, u16_at, u32_at},
    work::Work,
};

/// How loud each is, in hundredths of a LUFS, in the order of the ROM's files.
pub const SONGS: [i32; 11] = [
    -720, // Aomori
    -680, // Shanghai
    -800, // Nairobi
    -970, // Kinderdijk
    -770, // London
    -920, // Barentsburg
    -830, // New York
    -650, // Osaka
    -710, // Osaka Storm
    -780, // Burning City
    -730, // Burning City's second one
];
const FILE: usize = 292;

/// UMVC2 brings each song to the level of the arcade's own stage songs, which is this on average, at this gain. A step of gain is 3 dB.
const LEVEL: i32 = -1420;
const GAIN: i32 = 12;
const GAIN_STEP: i32 = 300;

// a stream's head: its size, the samples at its end that are not played, each channel's gain
const HEAD: usize = 64;
const SIZE: usize = 12;
const TAIL: usize = 0x2E;
const CHANNEL_GAIN: usize = 0x30;
/// The fourth channel's volume, which a stereo song does not have: board/arcade_sound.c finds this song's own there.
const VOLUME: usize = 0x3D;
/// The channels take turns, this many bytes each.
const HALF: usize = 0x2000;

// What is written again at the end, in samples: down to nothing, then quiet, in which the decoder's step gets small again, then to the very
// value the beginning expects.
const FADE: usize = 96;
const QUIET: usize = 40;
const SETTLE: usize = 24;
const END: usize = FADE + QUIET + SETTLE;

/// How long the file will be.
pub fn size(index: usize, cvs2: &Rom) -> Result<usize, Failure> {
    let start = cvs2.range(FILE + index).start;
    Ok(HEAD + 2 * (played(&cvs2.read(start..start + HEAD)?) + HALF))
}

/// How many bytes of a channel are played, by the head.
fn played(head: &[u8]) -> usize {
    (u32_at(head, SIZE) as usize / 2 - usize::from(u16_at(head, TAIL))) / 32 * 32
}

/// The file: the head, then each channel with its first part again behind its end, so that a read over the end goes on at the beginning.
/// `None` if the song is not as it should be.
pub fn make(index: usize, cvs2: &Rom, work: &Work) -> Result<Option<Vec<u8>>, Failure> {
    let file = cvs2.file(FILE + index)?;
    if !file.starts_with(b"SPSD") || !matches!(file[8], 2 | 3) || file[9] != 1 {
        return Ok(None);
    }
    let size = u32_at(&file, SIZE) as usize / 2;
    let mut channels = [Vec::with_capacity(size), Vec::with_capacity(size)];
    let mut at = HEAD;
    while channels[1].len() < size {
        let part = HALF.min(size - channels[1].len());
        for channel in &mut channels {
            channel.extend(&file[at..at + part]);
            at += part;
        }
    }
    let played = played(&file);
    let mut out = Vec::with_capacity(HEAD + 2 * (played + HALF));
    out.extend(&file[..HEAD]);
    drop(file);
    for mut channel in channels {
        work.check()?;
        channel.truncate(played);
        if !close(&mut channel) {
            return Ok(None);
        }
        out.extend(&channel);
        out.extend(&channel[..HALF]);
    }
    let louder = SONGS[index] - LEVEL;
    let bytes = (out.len() - HEAD) as u32;
    put_u32(&mut out, SIZE, bytes);
    out[TAIL..TAIL + 2].fill(0);
    [0, 4].iter().for_each(|channel| out[CHANNEL_GAIN + channel] = (GAIN - louder / GAIN_STEP) as u8);
    out[VOLUME] = volume(f64::from(louder % GAIN_STEP) / 100.0);
    Ok(Some(out))
}

/// The player's volume that is so many dB quieter than the full one, 127, between those measured in a recording.
fn volume(quieter: f64) -> u8 {
    const MEASURED: [(f64, f64); 7] =
        [(0.0, 126.0), (0.38, 122.5), (0.76, 120.5), (1.13, 118.5), (2.26, 114.0), (3.02, 110.0), (5.27, 100.0)];
    let next = MEASURED.iter().position(|(db, _)| *db > quieter).unwrap_or(MEASURED.len() - 1);
    let ((db, volume), (next_db, next_volume)) = (MEASURED[next - 1], MEASURED[next]);
    (volume + (quieter - db) * (next_volume - volume) / (next_db - db)).round_ties_even() as u8
}

/// Writes the last samples of a channel again: the sound falls to nothing, and the decoder ends as it was before the first one.
fn close(data: &mut Vec<u8>) -> bool {
    let keep = data.len() - END / 2;
    let start = Decoder::START.run(&data[..keep]);
    let mut decoder = start;
    let mut wanted = [0.0; FADE + QUIET];
    let codes = data[keep..].iter().flat_map(|byte| [byte & 15, byte >> 4]);
    for (i, (wanted, code)) in wanted.iter_mut().zip(codes).enumerate().take(FADE) {
        decoder = decoder.after(code);
        *wanted = f64::from(decoder.at) * (1.0 - i as f64 / (FADE - 1) as f64);
    }
    // The nearest code each time. If the decoder then stands where no codes lead to 0, a bigger step is taken at one place.
    for other in (1..=wanted.len()).rev() {
        let mut decoder = start;
        let mut codes = Vec::with_capacity(END);
        for (i, wanted) in wanted.iter().enumerate() {
            let mut best = (f64::INFINITY, 0);
            for code in (0..16u8).filter(|code| i != other || code & 7 > 3) {
                let away = (f64::from(decoder.after(code).at) - wanted).abs();
                if away < best.0 {
                    best = (away, code);
                }
            }
            decoder = decoder.after(best.1);
            codes.push(best.1);
        }
        let Some(last) = (decoder.step == SMALLEST).then(|| settle(decoder.at)).flatten() else { continue };
        codes.extend(last);
        data.truncate(keep);
        data.extend(codes.as_chunks().0.iter().map(|[low, high]| low | high << 4));
        return start.run(&data[keep..]) == Decoder::START;
    }
    false
}

/// The codes that bring a decoder with the smallest step from this value to exactly 0, never far from it.
fn settle(from: i32) -> Option<Vec<u8>> {
    let limit = 300.max(from.abs() + 120);
    let index = |value: i32| (value + limit) as usize;
    // Backward: the values from which the end can be reached, and by which code to which next value. Of several ways the one through the
    // smallest value; of two such the first found, so the order in which the values are found counts.
    let mut found = vec![0];
    let mut ways = Vec::with_capacity(SETTLE);
    for _ in 0..SETTLE {
        let mut way: Vec<Option<(u8, i32)>> = vec![None; index(limit) + 1];
        let mut new = Vec::new();
        for &to in &found {
            for code in 0..4u8 {
                // the codes that keep the step at its smallest
                let by = (SMALLEST * SCALE[usize::from(code)]) >> 3;
                for (code, value) in [(code, to - by), (code | 8, to + by)] {
                    if value.abs() > limit {
                        continue;
                    }
                    let slot = &mut way[index(value)];
                    match slot {
                        None => new.push(value),
                        Some((_, other)) if to.abs() >= other.abs() => continue,
                        Some(_) => {}
                    }
                    *slot = Some((code, to));
                }
            }
        }
        found = new;
        ways.push(way);
    }
    let mut at = from;
    let mut codes = Vec::with_capacity(SETTLE);
    for way in ways.iter().rev() {
        let (code, next) = way[index(at)]?;
        codes.push(code);
        at = next;
    }
    Some(codes)
}
