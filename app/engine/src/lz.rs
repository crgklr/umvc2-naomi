//! Capcom's packing for both games, in 16-bit words: a word of 16 flags, then for each flag a word as it is, or a copy. A copy is one word
//! (5 bits how long, 11 bits from how far back) or two (from how far back, how long). From 0 back means zeros, and 0 long the end.

use crate::words::{bytes, halves};

/// The longest copy that is one word, and the farthest that any can go back.
const SHORT: usize = 31;
const FAR: usize = 0x7ff;

pub struct Unpacked {
    pub words: Vec<u16>,
    /// The game may unpack into the very memory that the packed data is in, if that starts at least this many bytes behind the
    /// place it unpacks to.
    pub room: usize,
}

pub fn unpack(data: &[u8]) -> Unpacked {
    let from = halves(data);
    let mut words: Vec<u16> = Vec::new();
    let (mut read, mut ahead) = (0, 0);
    let (mut flags, mut bit) = (0, 0);
    loop {
        ahead = ahead.max(words.len().saturating_sub(read));
        if bit == 0 {
            flags = from[read];
            bit = 0x8000;
            read += 1;
        }
        let word = from[read];
        read += 1;
        if flags & bit == 0 {
            words.push(word);
        } else {
            let (mut long, mut back) = (word as usize >> 11, word as usize & FAR);
            if long == 0 {
                (long, back) = (from[read] as usize, word as usize);
                read += 1;
            }
            match (long, back) {
                (0, 0) => return Unpacked { words, room: 2 * ahead + 64 },
                (_, 0) => words.resize(words.len() + long, 0),
                _ => (0..long).for_each(|_| words.push(words[words.len() - back])),
            }
        }
        bit >>= 1;
    }
}

/// Packs as small as it gets: of all ways to write it the one with the fewest bits.
pub fn pack(words: &[u16]) -> Vec<u8> {
    let count = words.len();
    let mut cost = vec![0u32; count + 1];
    let mut copies = vec![(0usize, 0usize); count]; // how long, from how far back
    let mut zeros = 0;
    for i in (0..count).rev() {
        zeros = if words[i] == 0 { zeros + 1 } else { 0 };
        let (mut longest, mut back) = (zeros, 0);
        for far in 1..=FAR.min(i) {
            if i + longest == count {
                break;
            }
            if longest > 0 && words[i + longest] != words[i + longest - far] {
                continue;
            }
            let long = words[i..].iter().zip(&words[i - far..]).take(0xffff).take_while(|(a, b)| a == b).count();
            if long > longest {
                (longest, back) = (long, far);
            }
        }
        longest = longest.min(0xffff);
        cost[i] = 17 + cost[i + 1];
        for long in 2..=longest.min(SHORT) {
            if 17 + cost[i + long] < cost[i] {
                cost[i] = 17 + cost[i + long];
                copies[i] = (long, back);
            }
        }
        // a longer copy costs the same at any length
        if longest > SHORT && 33 + cost[i + longest] < cost[i] {
            cost[i] = 33 + cost[i + longest];
            copies[i] = (longest, back);
        }
    }

    let mut out: Vec<u16> = Vec::new();
    let (mut flags, mut bit) = (0, 0);
    let mut flag = |out: &mut Vec<u16>, copy: bool| {
        if bit == 0 {
            flags = out.len();
            out.push(0);
            bit = 0x8000;
        }
        if copy {
            out[flags] |= bit;
        }
        bit >>= 1;
    };
    let mut i = 0;
    while i < count {
        let (long, back) = copies[i];
        flag(&mut out, long > 0);
        match long {
            0 => out.push(words[i]),
            1..=SHORT => out.push((long << 11 | back) as u16),
            _ => out.extend([back as u16, long as u16]),
        }
        i += long.max(1);
    }
    flag(&mut out, true);
    out.extend([0, 0]);
    bytes(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_unpacks_to_itself() {
        let mut seed = 1u32;
        let mut random = || {
            seed = seed.wrapping_mul(0x41c64e6d).wrapping_add(12345);
            seed >> 16
        };
        // plain words, short and long copies, near and far ones, and zeros
        let mut words: Vec<u16> = Vec::new();
        for i in 0..200 {
            match i % 4 {
                0 => (0..random() % 40).for_each(|_| words.push(random() as u16)),
                1 => words.resize(words.len() + random() as usize % 300, 0),
                _ => {
                    let back = 1 + random() as usize % words.len().clamp(1, FAR);
                    (0..random() % 90).for_each(|_| words.push(words[words.len() - back]));
                }
            }
        }
        for some in [&words[..], &words[..1], &[], &[0; 100]] {
            assert_eq!(unpack(&pack(some)).words, some);
        }
        assert!(pack(&words).len() < words.len());
    }
}
