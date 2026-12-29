//! The game's own model files, in the layout of Sega's library.

use crate::words::{f32_at, u32_at};

/// A group's head, in bytes. Its last word is how long the rest is.
pub const HEAD: usize = 80;
/// In a strip's first word: three corners for each triangle, no strip.
const SEPARATE: u32 = 8;

pub struct ModelFile<'a> {
    pub data: &'a [u8],
    /// What the addresses in it count from.
    pub base: u32,
    /// Where the list of the models is, and that of the textures.
    pub models: usize,
    pub list: usize,
    pub count: usize,
    pub textures: Vec<Texture>,
}

#[derive(Debug, Clone, Copy)]
pub struct Texture {
    pub width: usize,
    pub height: usize,
    /// The colors in the low byte, the order of the texels in the next.
    pub form: u32,
    pub address: u32,
}

impl<'a> ModelFile<'a> {
    pub fn read(data: &'a [u8]) -> Self {
        let base = u32_at(data, 0) - 16;
        let list = (u32_at(data, 8) - base) as usize;
        let texture = |at: &[u8; 16]| {
            let size = u32_at(at, 0);
            Texture {
                width: (size & 0xffff) as usize,
                height: (size >> 16) as usize,
                form: u32_at(at, 4),
                address: u32_at(at, 8),
            }
        };
        let textures =
            data[list..].as_chunks::<16>().0.iter().take_while(|at| u32_at(*at, 0) != 0).map(texture).collect();
        Self { data, base, models: (u32_at(data, 0) - base) as usize, list, count: u32_at(data, 4) as usize, textures }
    }

    /// The textures' list without its end.
    pub fn texture_list(&self) -> &'a [u8] {
        &self.data[self.list..][..16 * self.textures.len()]
    }

    /// Where a texture is in the file of the textures.
    pub fn texture_at(&self, number: usize) -> usize {
        (self.textures[number].address - self.textures[0].address) as usize
    }

    /// The address of a model, as it is in the list.
    pub fn address(&self, number: usize) -> u32 {
        u32_at(self.data, self.models + 4 * number)
    }

    pub fn at(&self, number: usize) -> usize {
        (self.address(number) - self.base) as usize
    }

    /// Where a model's groups are.
    pub fn groups(&self, number: usize) -> impl Iterator<Item = usize> {
        let some = |at: usize| (u32_at(self.data, at) != 0).then_some(at);
        std::iter::successors(some(self.at(number) + 24), move |&at| some(self.end(at)))
    }

    /// Where a group ends.
    pub fn end(&self, group: usize) -> usize {
        group + HEAD + u32_at(self.data, group + HEAD - 4) as usize
    }

    /// The number of a group's texture.
    pub fn texture_of(&self, group: usize) -> usize {
        u32_at(self.data, group + 32) as usize
    }

    /// Whether a group has a texture at all.
    pub fn textured(&self, group: usize) -> bool {
        u32_at(self.data, group) & 8 != 0
    }

    /// The places on the texture of a group's triangles. A corner is 32 bytes, its first bit set, or 8 that say how far back it was before.
    pub fn triangles(&self, group: usize) -> Vec<[[f32; 2]; 3]> {
        let word = |at: usize| u32_at(self.data, at);
        let (mut at, end) = (group + HEAD, self.end(group));
        let mut out = Vec::new();
        while at < end && (1..0x8000_0000).contains(&word(at)) {
            let separate = word(at) & SEPARATE != 0;
            let count = word(at + 4) as usize * if separate { 3 } else { 1 };
            at += 8;
            let corners: Vec<_> = (0..count)
                .map(|_| {
                    let mut here = at;
                    if word(at) & 1 != 0 {
                        at += 32;
                    } else {
                        at += 8;
                        here = at.wrapping_add_signed(word(at - 4) as i32 as isize);
                    }
                    [f32_at(self.data, here + 24), f32_at(self.data, here + 28)]
                })
                .collect();
            let step = if separate { 3 } else { 1 };
            out.extend(corners.windows(3).step_by(step).map(|c| [c[0], c[1], c[2]]));
        }
        out
    }
}
