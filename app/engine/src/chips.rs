//! Marvel vs. Capcom 2 as MAME has it: 17 chips of its cartridge instead of one file. Put together they are the netboot ROM.
//!
//! The cartridge unpacks six of the game's files itself, as Sega's "M1" boards do. The netboot ROM has them unpacked at its end, and what
//! else differs is that its program knows about that. How the board does it is known from MAME (src/mame/sega/naomim1.cpp, by Olivier
//! Galibert, BSD-3-Clause).

use crate::{
    source::Source,
    words::{put_u32, u32_at},
};
use std::{
    io::{self, ErrorKind},
    ops::Range,
    sync::OnceLock,
};

pub struct Chip {
    /// Its name in MAME, without what follows the dot.
    pub name: &'static str,
    pub crc: u32,
    pub size: usize,
}

const fn chip(name: &'static str, crc: u32, megabytes: usize) -> Chip {
    Chip { name, crc, size: megabytes << 20 }
}

pub const CHIPS: [Chip; 17] = [
    chip("epr-23085a", 0x5D5B_7AD1, 4),
    chip("mpr-23048", 0x93D7_A63A, 8),
    chip("mpr-23049", 0x003D_CCE0, 8),
    chip("mpr-23050", 0x1D6B_88A7, 8),
    chip("mpr-23051", 0x0122_6AAA, 8),
    chip("mpr-23052", 0x74BE_E120, 8),
    chip("mpr-23053", 0xD92D_4401, 8),
    chip("mpr-23054", 0x78BA_02E8, 8),
    chip("mpr-23055", 0x8431_9604, 8),
    chip("mpr-23056", 0xD738_6034, 8),
    chip("mpr-23057", 0xA3F0_87DB, 8),
    chip("mpr-23058", 0x61A6_CC5D, 8),
    chip("mpr-23059", 0x6480_8024, 8),
    chip("mpr-23060", 0x6751_9942, 8),
    chip("mpr-23061", 0xFB18_44C4, 8),
    chip("mpr-23083", 0xC61D_2DFE, 4),
    chip("mpr-23084", 0x4EBB_BDD9, 4),
];
const PROGRAM: usize = 0;
const SECOND: usize = 2;
/// The last two are read in turn, two bytes of each.
const PAIR: [usize; 2] = [15, 16];

const MB: usize = 1 << 20;

/// What is where in the netboot ROM.
enum Piece {
    /// A chip from a place on.
    Chip(usize, usize),
    Pair,
    /// Nothing: FF.
    Empty,
    /// The six files that the cartridge unpacks.
    Unpacked,
}

const PAIRED: usize = 128 * MB;
const UNPACKED: usize = 136 * MB;

fn piece(at: usize) -> (Piece, Range<usize>) {
    match at / MB {
        0..4 => (Piece::Chip(PROGRAM, 0), 0..4 * MB),
        4..8 => (Piece::Chip(SECOND, 2 * MB), 4 * MB..8 * MB),
        megabyte @ 8..120 => {
            let start = megabyte / 8 * 8 * MB;
            (Piece::Chip(megabyte / 8, 0), start..start + 8 * MB)
        }
        120..124 => (Piece::Chip(PAIR[0], 0), 120 * MB..124 * MB),
        124..128 => (Piece::Empty, 124 * MB..PAIRED),
        128..136 => (Piece::Pair, PAIRED..UNPACKED),
        _ => (Piece::Unpacked, UNPACKED..usize::MAX),
    }
}

struct Packed {
    /// Its number in the game's list of files.
    number: usize,
    /// Where it begins in what the two chips hold together.
    at: usize,
    /// Behind the end of each file the netboot ROM has a few bytes that say nothing, and that are in none of the chips.
    rest: &'static [u8],
}

const PACKED: [Packed; 6] = [
    Packed { number: 787, at: 0x0_0000, rest: b"\x3e\x59\xd0\xe5\x5d\x71\xef\x25\x81\x15\x0d\x99\x99\x98\x1d\x24\x20\x64\xac\x26\xec\xe8\xae\x88\x40\x0c\x02\x98\x95\x5a\x27\xec\x2b\x4c\xb7\x1d\x54\x6b\xe0\x63\xcd\xdd\x8b\x5b\x1d\x73\x3f\x7b" },
    Packed { number: 807, at: 0x2_6440, rest: b"\xfe\x37\x90\x6f\x52\x01\x10\x04\xd2\xc6\xd5\xc5\xd9\x91\x19\x53\xdb\xe5\x5a\x5a\x1c\xde\xe7\x6a\x73\xfc\xb3\x3c\x37\xe9\xe0\xdc\x2b\x6e\x13\xd0\x37\x88\xc9\xde\xfd\x88\x8f\xde\xc3\x88\xff\xf4\x43\x01\x9f\x6e\x43\x02\x0e\x7c" },
    Packed { number: 809, at: 0x3_BDA0, rest: b"\x7e\x7c\xbd\x3e\x41\xfb\x03\xf2\x8f\x7e\x51\x40\x41\x14\xc5\x98\x39\xd9\xcb\x8e\x5d\x1a\xf0\xdc\xfa\xd8\xbc\xe7\x8a\x9a\x5a\x26\x80\x1a\xff\xac\xdf\x38\x97\xc4\xff\x46\x97\xd2\xff\x54\x97\xe0\x5f\x9d\x97\x24\x77\x1c\x4f\x6d" },
    Packed { number: 813, at: 0x5_A560, rest: b"\x00\xfd\xc2\xed\x84\x86\x46\x0a\xbf\x9c\x41\x7b\x82\xff\x44\xc1\x41\xc6\x03\xc8\x11\xf2\xfe\xda\xcc\xb8\x5e\x50\x7e\xf2\x6b\xe0\x7f\xf2\x6b\xe0\x7f\xf2\x6b\x68\xf7\xf2\x4f\x28\xfb\x65\x4f\xdb\x7a\x65\x9f\xd3\x7b\x65\x9f\xf3" },
    Packed { number: 819, at: 0x5_B720, rest: b"\x3e\xff\xfb\x94\xbd\x74\x4f\x36\x4e\xc7\x10\x06\x0c\x62\xa7\xd3\x46\xd9\xd8\x11\x2b\x45\xc6\x07\xc3\x15\x5e\xd7\x5b\xe5\xf6\xa1\xd2\xe5\xf6\x69\xfb\xa0\xbb\xc3\xcc\x25\xbb\x2a\xe8\xea\xbb\xea" },
    Packed { number: 823, at: 0x8_B7E0, rest: b"\x7c\x7c\x0e\xb6\x4d\x3a\x8c\xc6\x1e\xbb\x9d\xc9\x1a\x5b\xdf\x2f\x71\xb3\x03\x37\x95\xf9\x27\x58\x19\x2c\xae\x35\xbc\xf5\x7e\x87" },
];
/// All six are in here.
const PACKED_ROOM: usize = MB;
/// Every file is this much longer in the netboot ROM than its entry says.
const LONGER: usize = 32;

/// The program's list of files.
const LIST: usize = 0x2085D4;
/// Eight bytes, 20 apart, at each of two places: 0 on the chip and 4 in the netboot ROM.
const FOURS: [usize; 2] = [0x2074C1, 0x3EDC61];

pub struct Chips {
    /// In the order of `CHIPS`.
    chips: Vec<Source>,
    unpacked: OnceLock<Unpacked>,
}

struct Unpacked {
    data: Vec<u8>,
    /// What the netboot ROM's list of files says about them.
    listed: Vec<(usize, [u8; 8])>,
}

impl Chips {
    pub fn new(chips: Vec<Source>) -> Self {
        Self { chips, unpacked: OnceLock::new() }
    }

    pub fn read_at(&self, mut at: usize, mut into: &mut [u8]) -> io::Result<()> {
        while !into.is_empty() {
            let (piece, range) = piece(at);
            let (now, later) = into.split_at_mut(into.len().min(range.end - at));
            let inside = at - range.start;
            match piece {
                Piece::Chip(chip, from) => self.chips[chip].read_at(from + inside, now)?,
                Piece::Empty => now.fill(0xFF),
                Piece::Pair => self.pair(inside, now)?,
                Piece::Unpacked => {
                    let data = self.unpacked()?.data.get(inside..inside + now.len());
                    now.copy_from_slice(data.ok_or(ErrorKind::UnexpectedEof)?);
                }
            }
            if at < 4 * MB {
                self.correct(at, now)?;
            }
            at += now.len();
            into = later;
        }
        Ok(())
    }

    fn pair(&self, at: usize, into: &mut [u8]) -> io::Result<()> {
        let groups = at / 4..(at + into.len()).div_ceil(4);
        for (half, chip) in PAIR.into_iter().enumerate() {
            let mut data = vec![0; 2 * groups.len()];
            self.chips[chip].read_at(2 * groups.start, &mut data)?;
            for (group, two) in groups.clone().zip(data.as_chunks::<2>().0) {
                for (i, byte) in two.iter().enumerate() {
                    if let Some(to) = (4 * group + 2 * half + i).checked_sub(at).and_then(|to| into.get_mut(to)) {
                        *to = *byte;
                    }
                }
            }
        }
        Ok(())
    }

    /// Makes the program that of the netboot ROM.
    fn correct(&self, at: usize, data: &mut [u8]) -> io::Result<()> {
        let mut set = |place: usize, byte| {
            if let Some(to) = place.checked_sub(at).and_then(|to| data.get_mut(to)) {
                *to = byte;
            }
        };
        FOURS.iter().for_each(|first| (0..8).for_each(|i| set(first + 20 * i, 4)));
        // the list is asked for only when it is needed, as all six files have to be unpacked for it
        if at < LIST + 8 * 1024 && at + data.len() > LIST {
            for (number, entry) in &self.unpacked()?.listed {
                entry.iter().enumerate().for_each(|(i, &byte)| {
                    if let Some(to) = (LIST + 8 * number + i).checked_sub(at).and_then(|to| data.get_mut(to)) {
                        *to = byte;
                    }
                });
            }
        }
        Ok(())
    }

    fn unpacked(&self) -> io::Result<&Unpacked> {
        if let Some(unpacked) = self.unpacked.get() {
            return Ok(unpacked);
        }
        let mut pair = vec![0; PACKED_ROOM];
        self.pair(0, &mut pair)?;
        let (mut data, mut listed) = (Vec::new(), Vec::new());
        for packed in &PACKED {
            let mut entry = [0; 8];
            self.chips[PROGRAM].read_at(LIST + 8 * packed.number, &mut entry)?;
            let size = u32_at(&entry, 4) as usize + LONGER;
            let place = UNPACKED + data.len();
            let start = data.len();
            let whole = size.checked_sub(packed.rest.len()).ok_or(ErrorKind::InvalidData)?;
            data.extend(unpack(pair.get(packed.at..).unwrap_or_default(), whole).ok_or(ErrorKind::InvalidData)?);
            data.extend(packed.rest);
            debug_assert_eq!(data.len() - start, size);
            put_u32(&mut entry, 0, place as u32);
            put_u32(&mut entry, 4, size as u32);
            listed.push((packed.number, entry));
        }
        Ok(self.unpacked.get_or_init(|| Unpacked { data, listed }))
    }
}

/// The key of this game's cartridge.
const KEY: u32 = 0x7C6E_8BC1;

/// What the cartridge does with a packed file: it takes the key off, and then reads codes of different lengths, which stand for the
/// 111 bytes at the start or for a byte of their own.
fn unpack(data: &[u8], size: usize) -> Option<Vec<u8>> {
    const COMMON: usize = 111;
    let mut bits = Bits { words: data.as_chunks().0.iter(), value: 0, count: 0 };
    let mut common = [0; COMMON];
    for byte in &mut common {
        *byte = bits.take(8)? as u8;
    }
    // bit 6 of the first: each byte is told by its difference from the one before the last
    let differences = common[0] & 0x40 != 0;
    let mut out: Vec<u8> = Vec::with_capacity(size);
    while out.len() < size {
        let byte = match bits.take(2)? {
            0 => match bits.take(2)? as usize {
                0 => bits.take(8)? as u8,
                index => common[index],
            },
            code => {
                let more = bits.take(1)?;
                match (code, more) {
                    (1, 0) => common[bits.take(2)? as usize + 4],
                    (1, _) => common[bits.take(3)? as usize + 8],
                    // the third bit belongs to the number
                    (2, high) => common[(high << 4 | bits.take(4)?) as usize + 16],
                    (_, high) => *common.get((high << 5 | bits.take(5)?) as usize + 48)?,
                }
            }
        };
        let before = if differences && out.len() >= 2 { Some(out[out.len() - 2]) } else { None };
        out.push(before.map_or(byte, |before| before.wrapping_sub(byte)));
    }
    Some(out)
}

struct Bits<'a> {
    words: std::slice::Iter<'a, [u8; 4]>,
    value: u64,
    count: u32,
}

impl Bits<'_> {
    fn take(&mut self, count: u32) -> Option<u32> {
        if self.count < count {
            let &[a, b, c, d] = self.words.next()?;
            let word = KEY ^ u32::from_be_bytes([b ^ d, a ^ c, b, a]);
            self.value = self.value << 32 | u64::from(word);
            self.count += 32;
        }
        self.count -= count;
        Some((self.value >> self.count) as u32 & ((1 << count) - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Puts the key on.
    fn scrambled(words: &[u32]) -> Vec<u8> {
        let word = |word: &u32| {
            let [high, middle, b, a] = (word ^ KEY).to_be_bytes();
            [a, b, a ^ middle, b ^ high]
        };
        words.iter().flat_map(word).collect()
    }

    fn packed(common: [u8; 111], codes: &[(u32, u32)]) -> Vec<u8> {
        let all = common.iter().map(|&byte| (u32::from(byte), 8)).chain(codes.iter().copied());
        let bits: Vec<bool> =
            all.flat_map(|(value, count)| (0..count).rev().map(move |bit| value >> bit & 1 == 1)).collect();
        let word = |bits: &[bool]| (0..32).fold(0, |word, i| word << 1 | u32::from(bits.get(i) == Some(&true)));
        scrambled(&bits.chunks(32).map(word).collect::<Vec<_>>())
    }

    #[test]
    #[allow(clippy::unusual_byte_groupings)] // the kind of code, and its number
    fn every_code_is_unpacked() {
        let mut common: [u8; 111] = std::array::from_fn(|i| i as u8);
        let codes = [
            (0b0001, 4), // number 1
            (0b0000, 4), // a byte of its own
            (0xAB, 8),
            (0b010_11, 5),    // 4 + 3
            (0b011_101, 6),   // 8 + 5
            (0b10_10001, 7),  // 16 + 17
            (0b11_111110, 8), // 48 + 62
            (0b11_111111, 8), // the end
        ];
        assert_eq!(unpack(&packed(common, &codes), 6), Some(vec![1, 0xAB, 7, 13, 33, 110]));
        assert_eq!(unpack(&packed(common, &codes), 7), None);
        assert_eq!(unpack(&[0; 40], 7), None);
        common[0] = 0x40;
        assert_eq!(unpack(&packed(common, &codes), 4), Some(vec![1, 0xAB, 250, 158]));
    }

    #[test]
    fn the_pieces_follow_one_another() {
        let mut at = 0;
        while at < UNPACKED {
            let (what, range) = piece(at);
            assert_eq!(range.start, at);
            if let Piece::Chip(chip, from) = what {
                assert!(from + range.len() <= CHIPS[chip].size);
            }
            at = range.end;
        }
        assert_eq!(at, UNPACKED);
    }
}
