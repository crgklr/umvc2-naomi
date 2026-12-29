//! What is written over the game's program: a jump at the start of each function that UMVC2 replaces, and a few settings.
//!
//! The new code goes to the end of the ROM, and is loaded by a second entry of the header's load list to memory that the game leaves free.
//! A jump takes 8 to 12 bytes, and some routines are shorter than that, or have numbers behind them that others use. So before anything is
//! written, it is found out what the jumps would destroy.

use crate::{
    Failure,
    payload::Payload,
    rom::Rom,
    words::{put, u16_at, u32_at},
};
use std::{collections::HashSet, ops::Range};

/// The address of the file's first byte, for the program.
const PROGRAM: u32 = 0x0C02_0000;
/// Where its code ends in the file.
const CODE: usize = 0x23_0000;
/// Free memory: behind the game's data, before the block under its stack.
pub const RAM: Range<u32> = 0x0C3B_7000..0x0C3F_B000;

const GAME_TITLE: &[u8] = b"MARVEL VS CAPCOM2";
const TITLE: &[u8] = b"ULTIMATE MARVEL VS. CAPCOM 2";
const MAKER: &[u8] = b"CAPCOM / DJULTRA64 / CRGKLR";
const SERIAL: &[u8] = b"BUM2";

/// What a cabinet at home wants set: the place, what is there now, and what comes there.
const SETTINGS: [(usize, &[u8], &[u8]); 9] = {
    const LIBRARY: (&[u8], &[u8]) = (&[0x0B, 0, 9, 0, 9, 0], &[0x01, 0xE1, 0x12, 0x20, 0x0B, 0]);
    [
        // free play
        (0x1D_8138, &[0x42, 0x84], &[0x1A, 0xE0]),
        // everybody is there from the start, one bit each
        (0xAA30, &[0xFF, 0xFA, 0xFC, 0xC0], &[0xFF, 0xFF, 0xFF, 0xF8]),
        (0xAA34, &[0x00, 0x33, 0x80, 0x01], &[0xFF, 0xFF, 0xFF, 0x07]),
        // the USA, in Sega's library: the game's and the test program's
        (0x1D_8392, LIBRARY.0, LIBRARY.1),
        (0x1D_8764, &[0xC3, 0x66], &[0x01, 0xE6]),
        (0x1D_88F4, &[0xB3, 0x66], &[0x01, 0xE6]),
        (0x3C_C022, LIBRARY.0, LIBRARY.1),
        (0x3C_C3F4, &[0xC3, 0x66], &[0x01, 0xE6]),
        (0x3C_C584, &[0xB3, 0x66], &[0x01, 0xE6]),
    ]
};

type Writes = Vec<(usize, Vec<u8>)>;

/// All of it: the place in the ROM and the bytes. An error if a jump does not fit.
pub fn writes(rom: &Rom, payload: &Payload) -> Result<Writes, Failure> {
    let old = rom.read(0..CODE + 0x1000)?;
    let mut writes = Writes::new();
    for (at, was, now) in SETTINGS {
        if rom.read(at..at + was.len())? != was {
            return Err(Failure::Broken(format!("another program at {at:X}")));
        }
        writes.push((at, now.to_vec()));
    }
    let padded = |text: &[u8]| {
        let mut text = text.to_vec();
        text.resize(32, b' ');
        text
    };
    // the title, for each region
    let titles = (0x30..0x130).step_by(32).filter(|&at| old[at..].starts_with(GAME_TITLE));
    writes.extend(titles.map(|at| (at, padded(TITLE))));
    writes.push((0x134, SERIAL.to_vec()));
    writes.push((0x10, padded(MAKER)));

    let mut new = old.clone();
    writes
        .iter()
        .filter(|(at, _)| *at < new.len())
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .for_each(|(at, data)| put(&mut new, *at, data));
    let jumps = jumps(&new, payload)?;
    jumps.iter().for_each(|(at, data)| put(&mut new, *at, data));
    check(&old, &new, &jumps, &payload.symbols)?;
    writes.extend(jumps);
    Ok(writes)
}

/// mov.l to,r0; jmp @r0; nop; (nop;) to. The load reads the next multiple of 4 but one, wherever the function starts.
fn jump(at: usize, to: u32) -> Vec<u8> {
    let mut code = vec![0x01, 0xD0, 0x2B, 0x40, 0x09, 0];
    if at.is_multiple_of(4) {
        code.extend([0x09, 0]);
    }
    code.extend(to.to_le_bytes());
    code
}

fn jumps(program: &[u8], payload: &Payload) -> Result<Writes, Failure> {
    let place = |address: u32| (address - PROGRAM) as usize;
    let starts: Vec<_> = payload.symbols.iter().filter(|&&a| a >= PROGRAM).map(|&address| place(address)).collect();
    let next = |at: usize| starts.get(starts.partition_point(|&start| start <= at)).copied().unwrap_or(usize::MAX);
    let too_short = |at: usize| Failure::Broken(format!("no room for a jump at {:08X}", at + PROGRAM as usize));

    let hooks = payload.hooks.iter().map(|&(from, to)| (place(from), to)).collect::<Vec<_>>();
    if hooks.iter().any(|&(at, _)| at + 12 > CODE) {
        return Err(Failure::Broken("a jump outside of the program".into()));
    }
    let (mut short, mut used) = (HashSet::new(), HashSet::new());
    let mut out = Writes::new();
    for &(mut at, to) in &hooks {
        // A routine that is nothing but a jump to its neighbor has 4 bytes, and what follows it belongs to others. It jumps to our jump,
        // which lies in what is left of a routine nearby that has been replaced and so never runs.
        if u16_at(program, at) >> 12 == 0xA && u16_at(program, at + 2) == 9 {
            let left =
                hooks.iter().filter(|(other, _)| *other != at && !short.contains(other) && other.abs_diff(at) < 3800);
            let left = left.map(|(other, _)| (other + 12).next_multiple_of(4));
            let left = left.filter(|spare| !used.contains(spare) && next(spare - 12) >= spare + 44);
            let spare = left.min_by_key(|spare| spare.abs_diff(at)).ok_or_else(|| too_short(at))?;
            used.insert(spare);
            short.insert(at);
            let distance = (spare as i32 - at as i32 - 4) / 2;
            out.push((
                at,
                [0xA000 | (distance & 0xFFF) as u16, 9].iter().flat_map(|half| half.to_le_bytes()).collect(),
            ));
            at = spare;
        }
        let code = jump(at, to);
        if at + code.len() > next(at) {
            return Err(too_short(at));
        }
        out.push((at, code));
    }
    Ok(out)
}

/// What an instruction reads or jumps to near itself: its place, that of the other, and how many bytes.
type Use = (usize, usize, usize);

/// All of them in the original program. Its instructions are followed from every routine's start, so that data is not taken for code.
fn uses(program: &[u8], starts: &[usize]) -> Vec<Use> {
    let mut seen = vec![false; CODE / 2 + 2];
    let mut out = Vec::new();
    // the numbers that an instruction loads: with 16 bits, with 32, and a table's address
    let loads = |at: usize, code: u16| {
        let far = usize::from(code & 0xFF);
        match code >> 12 {
            0x9 => Some((at, at + 4 + 2 * far, 2)),
            0xD => Some((at, (at & !3) + 4 + 4 * far, 4)),
            0xC if code >> 8 == 0xC7 => Some((at, (at & !3) + 4 + 4 * far, 4)),
            _ => None,
        }
    };
    for &start in starts {
        let mut todo = vec![start];
        while let Some(mut at) = todo.pop() {
            while at < CODE && !seen[at / 2] {
                seen[at / 2] = true;
                let code = u16_at(program, at);
                out.extend(loads(at, code));
                let mut ends = false;
                let to = |distance: i32| (at as i32 + 4 + 2 * distance) as usize;
                match code >> 12 {
                    0x8 if matches!(code >> 8, 0x89 | 0x8B | 0x8D | 0x8F) => {
                        let target = to(i32::from(code as i8));
                        out.push((at, target, 2));
                        todo.push(target);
                    }
                    0xA | 0xB => {
                        let target = to(i32::from((code << 4) as i16 >> 4));
                        out.push((at, target, 2));
                        todo.push(target);
                        ends = code >> 12 == 0xA;
                    }
                    _ => ends = matches!(code, 0x000B | 0x002B) || matches!(code & 0xF0FF, 0x402B | 0x0023),
                }
                if code & 0xF0FF == 0x0023 {
                    // a jump by a table: what follows is reached through it
                    todo.push(at + 4);
                }
                if ends {
                    // one more instruction is done before the jump
                    seen[at / 2 + 1] = true;
                    out.extend(loads(at + 2, u16_at(program, at + 2)).filter(|_| u16_at(program, at + 2) >> 12 != 0xC));
                    break;
                }
                at += 2;
            }
        }
    }
    out
}

/// An error if a jump is written over something that a routine uses which still runs.
fn check(old: &[u8], new: &[u8], jumps: &[(usize, Vec<u8>)], symbols: &[u32]) -> Result<(), Failure> {
    let places = symbols.iter().filter_map(|&address| address.checked_sub(PROGRAM));
    let starts: Vec<_> = places.map(|at| at as usize).filter(|&at| at < CODE).collect();
    let owner = |at: usize| starts.partition_point(|&start| start <= at);
    let gone: HashSet<_> =
        jumps.iter().filter(|(at, _)| starts.binary_search(at).is_ok()).map(|(at, _)| owner(*at)).collect();
    let uses = uses(old, &starts);
    for (at, code) in jumps {
        let changed = code.iter().enumerate().rposition(|(i, _)| new[at + i] != old[at + i]).map_or(0, |last| last + 1);
        let end = at + changed.next_multiple_of(2);
        let of_others = |&&(place, target, size): &&Use| {
            let itself = target == *at && starts.binary_search(at).is_ok();
            *at < target + size && target < end && !itself && !gone.contains(&owner(place))
        };
        if let Some((place, target, _)) = uses.iter().find(of_others) {
            let [at, place, target] = [*at, *place, *target].map(|place| place + PROGRAM as usize);
            return Err(Failure::Broken(format!("the jump at {at:08X} destroys {target:08X}, which {place:08X} uses")));
        }
    }
    Ok(())
}

/// Whether a list of addresses is one that can be in the program.
pub fn read_symbols(part: &[u8]) -> Vec<u32> {
    part.as_chunks::<4>().0.iter().map(|word| u32_at(word, 0)).collect()
}
