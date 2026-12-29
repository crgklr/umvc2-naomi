//! What GCC has written for a file, taken apart into functions and tables, so that two versions of the file can be compared.

use super::text::in_name;
use sha2::{Digest, Sha256};
use std::{borrow::Cow, collections::HashMap};

/// One function or one object of a compiled file.
pub struct Piece<'a> {
    pub section: &'a str,
    pub name: Option<&'a str>,
    /// With their line ends.
    pub lines: Vec<&'a str>,
}

impl Piece<'_> {
    pub fn is_code(&self) -> bool {
        self.section.starts_with(".text")
    }

    /// Its name without the number GCC gives a private one.
    pub fn bare(&self) -> Option<&str> {
        self.name.map(bare)
    }
}

pub fn bare(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((name, number)) if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => name,
    }
}

/// What comes before the first section, and the pieces. What GCC writes for a symbol before its section (.global, .align) belongs to the next
/// piece; it does no harm where it is.
pub fn pieces(text: &str) -> (Vec<&str>, Vec<Piece<'_>>) {
    let (mut head, mut pieces) = (Vec::new(), Vec::<Piece>::new());
    for line in text.split_inclusive('\n') {
        if let Some(section) = section(line) {
            pieces.push(Piece { section, name: None, lines: vec![line] });
            continue;
        }
        let Some(piece) = pieces.last_mut() else {
            head.push(line);
            continue;
        };
        piece.lines.push(line);
        if piece.name.is_none() && line.starts_with('_') {
            piece.name = line.split_once(':').map(|(name, _)| name).filter(|name| {
                name.len() > 1 && name.bytes().all(|byte| in_name(byte) || byte == b'.') && !name.starts_with("_.")
            });
        }
    }
    (head, pieces)
}

/// The section a line begins.
fn section(line: &str) -> Option<&str> {
    let line = line.trim_start().strip_prefix('.')?;
    if let Some(name) = line.strip_prefix("section").filter(|rest| rest.starts_with([' ', '\t'])) {
        return name.trim_start().split([',', ' ', '\t', '\n']).next().filter(|name| !name.is_empty());
    }
    let name = line.split(|c: char| !in_name(c as u8)).next()?;
    match name {
        "text" => Some(".text"),
        "data" => Some(".data"),
        "bss" => Some(".bss"),
        _ => None,
    }
}

/// What is told of a name that is only in this file.
type Contents = HashMap<String, String>;

/// The contents of everything with a name, without what differs from one compile to the next.
pub struct File<'a> {
    pub head: Vec<&'a str>,
    pub pieces: Vec<Piece<'a>>,
    texts: Contents,
    tables: Contents,
}

impl<'a> File<'a> {
    /// `is_private` says of a name whether the ROM's place of it is unknown.
    pub fn read(text: &'a str, is_private: impl Fn(&str) -> bool) -> Self {
        let (head, pieces) = pieces(text);
        let mut file = Self { head, texts: texts(&pieces), pieces, tables: Contents::new() };
        // a private table counts by what is in it, and that can be other tables
        for _ in 0..3 {
            let tables = file.pieces.iter().filter(|piece| !piece.is_code() && piece.bare().is_some_and(&is_private));
            let tables = tables.map(|piece| {
                let name = piece.name.unwrap_or_default();
                (name.to_owned(), format!("table<{}>", file.print(piece, Some(name))))
            });
            file.tables = tables.collect();
        }
        file
    }

    /// A number that stands for all of a piece's contents.
    pub fn contents(&self, piece: &Piece) -> String {
        self.print(piece, None)
    }

    /// `itself` is a table that is not looked into, because it is the one asked about.
    fn print(&self, piece: &Piece, itself: Option<&str>) -> String {
        let mut sum = Sha256::new();
        let mut labels = HashMap::new();
        for line in piece.lines.iter().filter(|line| !is_mark(line)) {
            sum.update(self.plain(&number(line), itself, &mut labels));
        }
        sum.finalize()[..12].iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The line with a text's contents in place of its label, a table's in place of its name, no numbers behind private names, and the labels
    /// numbered from the piece's start.
    fn plain(&self, line: &str, itself: Option<&str>, labels: &mut HashMap<String, usize>) -> String {
        let bytes = line.as_bytes();
        let digits = |from: usize| from + bytes[from..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let word = |from: usize| from + bytes[from..].iter().take_while(|&&byte| in_name(byte)).count();
        let mut out = String::with_capacity(line.len());
        let (mut at, mut told) = (0, 0);
        while at < bytes.len() {
            let start = at;
            if bytes[at] == b'.' && bytes.get(at + 1) == Some(&b'L') {
                let letters = at + 1 + bytes[at + 1..].iter().take_while(|byte| byte.is_ascii_uppercase()).count();
                let end = digits(letters);
                if end > letters {
                    out.push_str(&line[told..start]);
                    let label = &line[start..end];
                    match self.texts.get(label) {
                        Some(text) => out.push_str(text),
                        None => {
                            let next = labels.len();
                            out.push_str(&format!(".L{}", labels.entry(label.to_owned()).or_insert(next)));
                        }
                    }
                    (at, told) = (end, end);
                    continue;
                }
            }
            if !in_name(bytes[at]) {
                at += 1;
                continue;
            }
            let name = word(at);
            // the number of a private name
            let mut end = name;
            if bytes.get(name) == Some(&b'.') && digits(name + 1) > name + 1 {
                let number = digits(name + 1);
                if word(number) == number {
                    end = number;
                }
            }
            at = end;
            if start > 0 && bytes[start - 1] == b'.' {
                // a section is named after what is in it
                if end > name {
                    out.push_str(&line[told..name]);
                    told = end;
                }
                continue;
            }
            if bytes[start] != b'_' {
                continue;
            }
            let table = self.tables.get(&line[start..end]);
            out.push_str(&line[told..start]);
            match table.filter(|_| itself != Some(&line[start..end]) && bytes.get(end) != Some(&b':')) {
                Some(contents) => out.push_str(contents),
                None => {
                    out.push_str(&line[start..name]);
                    if end > name {
                        out.push_str(".n");
                    }
                }
            }
            told = end;
        }
        out.push_str(&line[told..]);
        out
    }
}

/// Lines that are not part of what is compiled.
fn is_mark(line: &str) -> bool {
    let Some(line) = line.trim_start().strip_prefix('.') else { return false };
    let word = line.split(|c: char| !c.is_ascii_lowercase()).next();
    matches!(word, Some("file" | "loc" | "ident" | "global" | "size" | "type" | "align"))
}

/// A number without a sign: the same compiler writes some of them with one on Windows and without on Linux, as its own `long` is shorter there.
fn number(line: &str) -> Cow<'_, str> {
    let below_zero =
        line.trim().strip_prefix(".long\t").and_then(|number| number.strip_prefix('-')?.parse::<u32>().ok());
    below_zero.map_or(Cow::Borrowed(line), |number| Cow::Owned(format!("\t.long\t{}\n", number.wrapping_neg())))
}

/// The text constants of a file by their labels, so that a changed text counts as a change.
fn texts(pieces: &[Piece]) -> Contents {
    let mut texts = Contents::new();
    for piece in pieces.iter().filter(|piece| piece.name.is_none()) {
        let mut label = None;
        for line in &piece.lines {
            let found = line.strip_prefix(".LC").and_then(|rest| rest.split_once(':'));
            if let Some((number, _)) = found
                && !number.is_empty()
                && number.bytes().all(|byte| byte.is_ascii_digit())
            {
                label = Some(format!(".LC{number}"));
            }
            if let Some(label) = &label {
                let text = texts.entry(label.clone()).or_insert_with(|| "text<".into());
                match found {
                    Some(_) => {}
                    None => text.push_str(number(line).trim()),
                }
            }
        }
    }
    texts.values_mut().for_each(|text| text.push('>'));
    texts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contents(text: &str) -> Vec<String> {
        let file = File::read(text, |name| name == "_speeds");
        file.pieces.iter().filter(|piece| piece.is_code() && piece.name.is_some()).map(|p| file.contents(p)).collect()
    }

    const ONE: &str = "\t.file \"a.c\"\n\t.section .rodata.str\n.LC3:\n\t.string \"hit\"\n\t.section .rodata.speeds.12\n_speeds.12:\n\t.long 5\n\
                       \t.section .text.move\n\t.align 2\n_move:\n\tmov.l .L7,r1\n.L7:\n\t.long _speeds.12\n\t.long .LC3\n\t.long _other\n";

    #[test]
    fn numbers_do_not_count_but_contents_do() {
        let other = ONE.replace(".12", ".40").replace(".LC3", ".LC9").replace(".L7", ".L21").replace("a.c", "b.c");
        assert_eq!(contents(ONE), contents(&other));
        for (was, now) in [(".long 5", ".long 6"), ("\"hit\"", "\"hot\""), ("_other", "_another"), ("r1", "r2")] {
            assert_ne!(contents(ONE), contents(&ONE.replace(was, now)), "{was}");
        }
    }

    #[test]
    fn a_sign_does_not_count() {
        let with = |number: &str| {
            contents(
                &ONE.replace(".long 5", &format!(".long\t{number}"))
                    .replace(".long _other", &format!(".long\t{number}")),
            )
        };
        assert_eq!(with("-1025245184"), with("3269722112"));
        assert_ne!(with("-5"), with("5"));
    }

    #[test]
    fn a_name_without_its_number() {
        assert_eq!(["_a.12", "_a", "_a.n", "_a.b.3"].map(bare), ["_a", "_a", "_a.n", "_a.b"]);
    }
}
