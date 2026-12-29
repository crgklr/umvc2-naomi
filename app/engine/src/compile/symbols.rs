//! Where the game's functions and variables are in the ROM: the decompilation's symbols.txt, and board/symbols.txt.

use super::{
    Trouble,
    text::{in_name, read},
};
use std::{collections::HashMap, fmt::Write, path::Path};

pub struct Symbols {
    /// Every place of a name, with the file it is private to, if that is known.
    all: HashMap<String, Vec<(u32, String)>>,
    /// The variables that are private to a file, which the first list lacks: by file and name.
    private: HashMap<(String, String), u32>,
}

impl Symbols {
    /// `kit` is what `kit.rs` has unpacked.
    pub fn read(kit: &Path) -> Result<Self, Trouble> {
        let mut all: HashMap<_, Vec<_>> = HashMap::new();
        let mut private = HashMap::new();
        for (ours, file) in [(true, "board/symbols.txt"), (false, "base/symbols.txt")] {
            for line in read(&kit.join(file))?.lines() {
                let mut words = line.split_whitespace();
                let (Some(address), Some(name)) = (words.next(), words.next()) else { continue };
                let Some(address) = (address.len() == 8).then(|| u32::from_str_radix(address, 16).ok()).flatten()
                else {
                    continue;
                };
                match words.next() {
                    Some(file) if ours => {
                        private.insert((file.to_owned(), name.to_owned()), address);
                    }
                    file => all.entry(name.to_owned()).or_default().push((address, file.unwrap_or("").to_owned())),
                }
            }
        }
        Ok(Self { all, private })
    }

    /// Where the ROM has a name of a file. The compiler puts an underscore before it.
    pub fn place(&self, name: &str, file: &str) -> Option<u32> {
        let bare = name.strip_prefix('_').unwrap_or(name);
        if let Some(&address) = self.private.get(&(file.to_owned(), bare.to_owned())) {
            return Some(address);
        }
        let found = self.all.get(bare).or_else(|| self.all.get(name.trim_start_matches('_')))?;
        let own = found.iter().filter(|(_, other)| other == file).map(|(address, _)| *address);
        only(own).or_else(|| only(found.iter().map(|(address, _)| *address)))
    }

    /// Every address with a name, in order.
    pub fn addresses(&self) -> Vec<u32> {
        let mut addresses: Vec<_> = self.all.values().flatten().map(|(address, _)| *address).collect();
        addresses.sort_unstable();
        addresses.dedup();
        addresses
    }

    /// For the linker: the names that are in one place.
    pub fn script(&self) -> String {
        let mut names: Vec<_> = self.all.iter().collect();
        names.sort_unstable_by_key(|(name, _)| *name);
        let mut out = String::new();
        for (name, places) in names {
            if let Some(address) = only(places.iter().map(|(address, _)| *address))
                && name.bytes().all(in_name)
            {
                writeln!(out, "PROVIDE(_{name} = 0x{address:08X});").expect("a String can be written");
            }
        }
        out
    }
}

/// The address, if all of them are the same.
fn only(mut addresses: impl Iterator<Item = u32>) -> Option<u32> {
    let first = addresses.next()?;
    addresses.all(|address| address == first).then_some(first)
}
