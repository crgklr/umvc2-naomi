//! C and assembly as text.

use super::{Trouble, unusable};
use regex_lite::Regex;
use std::{fs, path::Path, sync::LazyLock};

/// The letters that names are made of.
pub fn in_name(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
}

/// A few comments of the game's source are in Japanese. What of them is not UTF-8 does not matter.
pub fn read(path: &Path) -> Result<String, Trouble> {
    let bytes = fs::read(path).map_err(|_| missing(path))?;
    let text = String::from_utf8(bytes).unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned());
    Ok(if text.contains('\r') { text.replace("\r\n", "\n") } else { text })
}

pub fn missing(path: &Path) -> Trouble {
    unusable(format!("{} is not there", path.display()))
}

/// Puts this behind the line that takes in player.h, if there is one.
pub fn behind_player_h(text: &str, more: &str) -> String {
    static LINE: LazyLock<Regex> = LazyLock::new(|| regex(r#"(?m)^#include "player\.h".*$"#));
    match LINE.find(text) {
        Some(line) => format!("{}\n{more}{}", &text[..line.end()], &text[line.end()..]),
        None => text.to_owned(),
    }
}

/// Every whole name in `text` that `with` has something for is replaced by that.
pub fn replace_names<'a>(text: &str, with: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii() && in_name(c as u8)) {
        let name = &rest[start..];
        let end = name.bytes().position(|byte| !in_name(byte)).unwrap_or(name.len());
        let (name, behind) = name.split_at(end);
        out.push_str(&rest[..start]);
        out.push_str(with(name).unwrap_or(name));
        rest = behind;
    }
    out.push_str(rest);
    out
}

/// One of this program's own patterns.
pub fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("the pattern is right")
}

/// This is code from the internet: what it takes in has to be of its own.
pub fn check_includes(file: &Path) -> Result<(), Trouble> {
    let text = read(file)?;
    let mut paths = text.lines().filter_map(|line| {
        let line = line.trim_start().strip_prefix('#')?.trim_start().strip_prefix("include")?;
        Some(line.trim_start_matches("_next").trim_start())
    });
    let wrong = |path: &&str| {
        let path = path.trim_start_matches(['"', '<']);
        path.starts_with('/') || path.contains(['\\', ':']) && !path.contains(' ') || path.matches("..").count() > 1
    };
    match paths.find(wrong) {
        Some(path) => Err(unusable(format!("{}: it includes {path}", file.display()))),
        None if text.contains("incbin") => Err(unusable(format!("{}: incbin", file.display()))),
        None => Ok(()),
    }
}
