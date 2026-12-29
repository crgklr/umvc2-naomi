//! What was compiled for the NAOMI out of UMVC2's source (compile/), and what of UMVC2 the rest needs to know. Nothing in it comes from a ROM. One
//! is built into the program; a newer UMVC2 gives another one.
//!
//! It is one file of named parts (parts.rs). All numbers are little-endian, with 32 bits where nothing else is said:
//!
//! ```text
//! version     UMVC2's, such as 0.3.3
//! rom         the size of the ROM that has to come out, and its SHA-256: only in the one that is built in (maintain.rs)
//! code        the new code, which stays in the memory
//! place       the address it runs at, and where in it the list of the added stages is (arcade_stage_tbl), which is filled in when a ROM is made
//! hooks       the functions of the game that are replaced: the address of each, and that of its replacement
//! symbols     the addresses of all the game's functions, in order (program.rs)
//! stage 1     and so on to 11: where its first function is, how many addresses are in its code, where they are, and the code, all counted from
//!             the start of the models before it
//! lettering   the title's ULTIMATE: x, y, z, half its width and height as 64-bit floats, then a picture
//! badge       the one for the fight, a picture: width, height, and its texels, 4 bits each for opacity, red, green and blue
//! converters  UMVC2's own converters (converters.rs)
//! fighters    the fighters it adds (fighters.rs)
//! ```

use crate::{
    converters::Converters,
    fighters::Fighter,
    parts::Parts,
    program,
    words::{halves, u32_at},
};

/// The one the program is built with. Empty in the one that makes it (maintain.rs).
pub static BUILT_IN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

pub struct Payload<'a> {
    pub version: &'a str,
    /// The size of the ROM, and its SHA-256.
    pub rom: Option<(usize, &'a [u8])>,
    pub code: &'a [u8],
    pub address: u32,
    pub stage_list: usize,
    pub hooks: Vec<(u32, u32)>,
    pub symbols: Vec<u32>,
    pub stages: Vec<Stage<'a>>,
    pub lettering: Lettering,
    pub badge: Picture,
    pub converters: Converters<'a>,
    pub fighters: Vec<Fighter>,
}

pub struct Stage<'a> {
    start: u32,
    addresses: &'a [u8],
    code: &'a [u8],
}

pub struct Lettering {
    pub place: [f64; 3],
    /// Half its width and its height.
    pub half: [f64; 2],
    pub picture: Picture,
}

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub texels: Vec<u16>,
}

impl<'a> Payload<'a> {
    /// `None` if something is missing.
    pub fn read(bytes: &'a [u8]) -> Option<Self> {
        let parts = Parts::read(bytes)?;
        let place = parts.get("place").filter(|place| place.len() == 8)?;
        let lettering = parts.get("lettering").filter(|part| part.len() > 40)?;
        let number = |i: usize| f64::from_le_bytes(std::array::from_fn(|byte| lettering[8 * i + byte]));
        let hooks = parts.get("hooks")?.as_chunks::<8>().0;
        Some(Self {
            version: std::str::from_utf8(parts.get("version")?).ok()?,
            rom: parts.get("rom").filter(|rom| rom.len() == 36).map(|rom| (u32_at(rom, 0) as usize, &rom[4..])),
            code: parts.get("code")?,
            address: u32_at(place, 0),
            stage_list: u32_at(place, 4) as usize,
            hooks: hooks.iter().map(|hook| (u32_at(hook, 0), u32_at(hook, 4))).collect(),
            symbols: program::read_symbols(parts.get("symbols")?),
            stages: (1..=crate::stages::STAGES.len())
                .map(|number| Stage::read(parts.get(&format!("stage {number}"))?))
                .collect::<Option<_>>()?,
            lettering: Lettering {
                place: [number(0), number(1), number(2)],
                half: [number(3), number(4)],
                picture: picture(&lettering[40..])?,
            },
            badge: picture(parts.get("badge")?)?,
            converters: Converters::read(parts.get("converters")?)?,
            fighters: Fighter::list(std::str::from_utf8(parts.get("fighters")?).ok()?)?,
        })
    }
}

impl<'a> Stage<'a> {
    fn read(part: &'a [u8]) -> Option<Self> {
        let head = part.get(..8)?;
        let (addresses, code) = part[8..].split_at_checked(4 * u32_at(head, 4) as usize)?;
        let fit = addresses.as_chunks::<4>().0.iter().all(|at| u32_at(at, 0) as usize + 4 <= code.len());
        fit.then_some(Self { start: u32_at(head, 0), addresses, code })
    }

    /// Its code for so many bytes behind the place it was linked for, and where its first function is behind the code's start.
    pub fn code_for(&self, behind: u32) -> (Vec<u8>, u32) {
        let mut code = self.code.to_vec();
        for at in self.addresses.as_chunks::<4>().0 {
            let at = u32_at(at, 0) as usize;
            let address = u32_at(&code, at) + behind;
            crate::words::put_u32(&mut code, at, address);
        }
        (code, self.start)
    }
}

fn picture(data: &[u8]) -> Option<Picture> {
    let [width, height] = [0, 4].map(|at| data.get(at..at + 4).map_or(0, |word| u32_at(word, 0) as usize));
    let texels = data.get(8..8 + 2 * width * height)?;
    Some(Picture { width, height, texels: halves(texels) })
}
