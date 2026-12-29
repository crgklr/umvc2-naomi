//! What the linker has written: an ELF file with 32 bits, little-endian.

use super::Trouble;
use std::collections::HashMap;

pub struct Elf {
    data: Vec<u8>,
    sections: Vec<Section>,
}

struct Section {
    name: u32,
    kind: u32,
    flags: u32,
    address: u32,
    at: usize,
    size: usize,
    link: usize,
}

const SYMBOLS: u32 = 2;
const RELOCATIONS: u32 = 4;
/// It takes room in the memory, but none in the file.
const EMPTY: u32 = 8;
const IN_MEMORY: u32 = 2;
/// A symbol that is no place of this file, but a fixed address.
const FIXED: u16 = 0xFFF1;
/// Relocations: a whole address, and one that counts from its own place.
const WHOLE: u8 = 1;
const FROM_HERE: u8 = 2;

impl Elf {
    pub fn read(data: Vec<u8>) -> Result<Self, Trouble> {
        let sections = sections(&data).ok_or_else(|| Trouble::here("the linker's file is not as it should be"))?;
        Ok(Self { data, sections })
    }

    /// What goes into the memory, from the first address on, up to the last byte that is not left empty.
    pub fn image(&self) -> (u32, Vec<u8>) {
        let used = || self.sections.iter().filter(|s| s.flags & IN_MEMORY != 0 && s.kind != EMPTY && s.size > 0);
        let start = used().map(|section| section.address).min().unwrap_or(0);
        let end = used().map(|section| section.address + section.size as u32).max().unwrap_or(0);
        let mut image = vec![0; (end - start) as usize];
        for section in used() {
            let at = (section.address - start) as usize;
            image[at..at + section.size].copy_from_slice(&self.data[section.at..section.at + section.size]);
        }
        (start, image)
    }

    /// Where the memory ends that it takes, with what is left empty.
    pub fn end(&self) -> u32 {
        let used = self.sections.iter().filter(|section| section.flags & IN_MEMORY != 0);
        used.map(|section| section.address + section.size as u32).max().unwrap_or(0)
    }

    pub fn section_size(&self, name: &str) -> Option<u32> {
        let names = &self.sections[u16_at(&self.data, 50)? as usize];
        let named = |section: &&Section| self.text(names.at + section.name as usize).as_deref() == Some(name);
        self.sections.iter().find(named).map(|section| section.size as u32)
    }

    /// Every symbol that is defined, by its name.
    pub fn symbols(&self) -> HashMap<String, u32> {
        let Some(table) = self.sections.iter().find(|section| section.kind == SYMBOLS) else { return HashMap::new() };
        let names = &self.sections[table.link];
        let entries = self.data[table.at..table.at + table.size].as_chunks::<16>().0;
        let defined = entries.iter().filter(|entry| u16_at(*entry, 14) != Some(0));
        let named = defined.filter_map(|entry| {
            let name = self.text(names.at + u32_at(entry, 0)? as usize)?;
            Some((name, u32_at(entry, 4)?))
        });
        named.filter(|(name, _)| !name.is_empty()).collect()
    }

    /// The places, counted from the start of the image, that hold an address within it: they change when it goes elsewhere. The linker has
    /// kept its list of all addresses for that (--emit-relocs).
    pub fn addresses(&self) -> Result<Vec<u32>, Trouble> {
        let (start, _) = self.image();
        let mut places = Vec::new();
        for list in self.sections.iter().filter(|section| section.kind == RELOCATIONS) {
            let symbols = &self.sections[list.link];
            for entry in self.data[list.at..list.at + list.size].as_chunks::<12>().0 {
                let (Some(place), Some(what)) = (u32_at(entry, 0), u32_at(entry, 4)) else { continue };
                let symbol = symbols.at + 16 * (what >> 8) as usize;
                let fixed = u16_at(&self.data, symbol + 14) == Some(FIXED);
                match (what as u8, fixed) {
                    (WHOLE, false) => places.push(place - start),
                    (WHOLE, true) | (0, _) => {}
                    (FROM_HERE, true) => return Err(Trouble::here("a distance to a fixed address")),
                    // the others are distances within the code
                    _ => {}
                }
            }
        }
        places.sort_unstable();
        places.dedup();
        Ok(places)
    }

    fn text(&self, at: usize) -> Option<String> {
        let text = self.data.get(at..)?;
        let end = text.iter().position(|&byte| byte == 0)?;
        String::from_utf8(text[..end].to_vec()).ok()
    }
}

fn sections(data: &[u8]) -> Option<Vec<Section>> {
    if !data.starts_with(b"\x7fELF\x01\x01") {
        return None;
    }
    let (table, size, count) = (u32_at(data, 32)? as usize, u16_at(data, 46)? as usize, u16_at(data, 48)? as usize);
    let section = |number: usize| {
        let head = data.get(table + number * size..)?;
        let word = |i: usize| u32_at(head, 4 * i);
        let section = Section {
            name: word(0)?,
            kind: word(1)?,
            flags: word(2)?,
            address: word(3)?,
            at: word(4)? as usize,
            size: word(5)? as usize,
            link: word(6)? as usize,
        };
        let there = section.kind == EMPTY || section.at + section.size <= data.len();
        (there && section.link < count).then_some(section)
    };
    (0..count).map(section).collect()
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}
