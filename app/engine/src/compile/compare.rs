//! Which functions of the ROM UMVC2's changes replace.
//!
//! Every file of the game is compiled twice, as the plain arcade game and with Ultimate. Functions that come out the same stay in the ROM and are
//! used at their address there; the others are kept and get a jump. What the plain side comes to is known beforehand (base.txt, see
//! `Plain`), so it is only compiled again for a file that UMVC2's lists correct in another way than before.

use super::{
    Trouble,
    assembly::{File, bare},
    symbols::Symbols,
    unusable,
};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

/// The ROM's own stays: the arcade returns nothing there.
const LATER: &str = "_pl_dash_ck";

/// What the functions and tables of a file of the plain game come to, by their names.
pub type Plain = HashMap<String, String>;

pub fn plain(assembly: &str, file: &str, symbols: &Symbols) -> Plain {
    let compiled = File::read(assembly, |name| symbols.place(name, file).is_none());
    let named = compiled.pieces.iter().filter_map(|piece| Some((piece.bare()?.to_owned(), compiled.contents(piece))));
    named.collect()
}

/// A function of the ROM that is replaced: its address there, and the name of its replacement.
pub struct Replaced {
    pub address: u32,
    pub name: String,
}

/// The assembly to link of a compiled file: what is new in it, with the names of everything else as addresses in the ROM.
pub fn replace(
    assembly: &str,
    file: &str,
    plain: &Plain,
    open: &[(String, String)],
    symbols: &Symbols,
) -> Result<(String, Vec<Replaced>), Trouble> {
    let place = |name: &str| symbols.place(name, file);
    let compiled = File::read(assembly, |name| place(name).is_none());
    let is_open = |name: &str| open.iter().any(|(other, open)| other == file && *open == name[1..]);

    let mut changed = HashSet::new();
    let mut written = Vec::new();
    for piece in &compiled.pieces {
        let (Some(whole), Some(name)) = (piece.name, piece.bare()) else { continue };
        let Some(was) = plain.get(name) else { continue };
        let address = place(name);
        if !piece.is_code() && address.is_none() {
            // a private table is linked if something that changed uses it. A variable is another matter: the game has its own
            if piece.section.starts_with(".bss") {
                written.push(whole);
            }
        } else if is_open(name) || *was != compiled.contents(piece) && name != LATER {
            match address {
                None => return Err(unusable(format!("{file}.c: {name} changed and has no address in the ROM"))),
                Some(at) if !piece.is_code() => {
                    return Err(unusable(format!("{file}.c: the table {name} at {at:08X} changed")));
                }
                Some(_) => changed.insert(name.to_owned()),
            };
        }
    }
    let of_changed = || {
        let changed = compiled.pieces.iter().filter(|piece| piece.bare().is_some_and(|name| changed.contains(name)));
        changed.flat_map(|piece| &piece.lines)
    };
    if let Some(name) = written.into_iter().find(|name| of_changed().any(|line| has_name(line, name))) {
        return Err(unusable(format!("{file}.c: {name} is written and has no address")));
    }

    let mut replaced = Vec::new();
    let mut in_rom = Vec::new();
    let mut lines = compiled.head.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
    for piece in &compiled.pieces {
        let known = piece.bare().filter(|name| plain.contains_key(*name)).and_then(place);
        let name = piece.name.unwrap_or_default();
        if let Some(address) = known {
            in_rom.push((name, address));
        }
        if changed.contains(bare(name)) {
            // its own name stays the address in the ROM, so that a pointer to it is the same everywhere
            let new = format!("hook.{file}.{}", &bare(name)[1..]);
            let label = format!("{name}:");
            lines.extend(piece.lines.iter().map(|line| match line.strip_prefix(&label) {
                Some(rest) => format!("\t.global {new}\n{new}:{rest}"),
                None => (*line).to_owned(),
            }));
            replaced.push(Replaced { address: known.unwrap_or_default(), name: new });
        } else if known.is_none() {
            lines.extend(piece.lines.iter().map(|line| (*line).to_owned()));
        }
    }
    let mut out = String::new();
    for (name, address) in &in_rom {
        writeln!(out, "\t.set {name}, 0x{address:08X}").expect("a String can be written");
    }
    let names: HashSet<_> = in_rom.iter().map(|(name, _)| *name).collect();
    out.extend(lines.into_iter().filter(|line| !of_symbol(line).is_some_and(|name| names.contains(name))));
    Ok((out, replaced))
}

fn has_name(line: &str, name: &str) -> bool {
    let end = |at: usize| line[at..].chars().next().is_none_or(|c| !(c == '_' || c.is_ascii_alphanumeric()));
    line.match_indices(name).any(|(at, _)| end(at + name.len()))
}

/// The symbol that a line only says something about.
fn of_symbol(line: &str) -> Option<&str> {
    let line = line.trim_start().strip_prefix('.')?;
    let rest = ["global", "type", "size"].iter().find_map(|word| line.strip_prefix(word))?;
    let name = rest.strip_prefix([' ', '\t'])?.trim_start();
    name.split(|c: char| !(c == '_' || c == '.' || c.is_ascii_alphanumeric())).next()
}

/// The list of what every file of the plain game comes to: a line with a file and what its source came to, then one for each name.
#[cfg(any(test, feature = "maintain"))]
pub fn write_all(all: &[(String, String, Plain)]) -> String {
    let mut out = String::new();
    for (file, source, plain) in all {
        writeln!(out, "{file} {source}").expect("a String can be written");
        let mut names: Vec<_> = plain.iter().collect();
        names.sort_unstable();
        names.iter().for_each(|(name, sum)| writeln!(out, " {name} {sum}").expect("a String can be written"));
    }
    out
}

pub fn read_all(text: &str) -> HashMap<String, (String, Plain)> {
    let mut out = HashMap::new();
    let mut now = String::new();
    for line in text.lines() {
        let Some((name, sum)) = line.trim_start().split_once(' ') else { continue };
        if !line.starts_with(' ') {
            now = name.to_owned();
            out.insert(now.clone(), (sum.to_owned(), Plain::new()));
        } else if let Some((_, plain)) = out.get_mut(&now) {
            plain.insert(name.to_owned(), sum.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_read_as_it_was_written() {
        let plain = Plain::from([("_a".into(), "12".into()), ("_b".into(), "34".into())]);
        let read = read_all(&write_all(&[("hit".into(), "ff".into(), plain.clone())]));
        assert_eq!(read["hit"], ("ff".into(), plain));
    }
}
