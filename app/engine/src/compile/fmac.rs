//! Capcom's compiler rounded, ordered arguments and left variables unset in ways that GCC does not. UMVC2 has lists of all such places, which its
//! build puts into its copy of the source: this does what the `rewrite` of its ports/port/tools/fmac.py does, on both versions of a file.
//!
//! The lists name a sum by its number among the sums with a product in its routine. So the routine's C has to be read, as far as expressions go.

use super::{
    Trouble,
    text::{in_name, read, regex, replace_names},
    unusable,
};
use regex_lite::Regex;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    rc::Rc,
    sync::LazyLock,
};

/// UMVC2's lists, and what the headers give.
pub struct Lists {
    /// By file: the routine, the sum's number, how many there are, and whether the product is on the right.
    sums: HashMap<String, HashSet<Sum>>,
    /// By file: the routine, what is there, what it becomes, how often it is there.
    edits: HashMap<String, Vec<[String; 4]>>,
}

type Sum = (String, usize, usize, bool);

/// The names of types, and the macros with parameters, that a file of the source can use.
pub struct Headers {
    types: HashSet<String>,
    macros: Macros,
}

type Macros = HashMap<String, (Vec<String>, String)>;

impl Lists {
    /// `data` is UMVC2's ports/port/data.
    pub fn read(data: &Path) -> Result<Self, Trouble> {
        let wrong = |name: &str, line: &str| unusable(format!("{name}: {line}"));
        let mut sums = HashMap::<_, HashSet<_>>::new();
        for line in read(&data.join("fmac_dc.tsv"))?.lines() {
            let parts: Vec<_> = line.split('\t').collect();
            let sum = parts.get(..4).and_then(|parts| {
                let (number, all) = parts[2].split_once('/')?;
                Some((parts[1].to_owned(), number.parse().ok()?, all.parse().ok()?, parts[3] == "r"))
            });
            sums.entry(parts[0].to_owned()).or_default().insert(sum.ok_or_else(|| wrong("fmac_dc.tsv", line))?);
        }
        let mut edits = HashMap::<_, Vec<_>>::new();
        for name in ["arg_order.tsv", "board_reads.tsv", UNSET] {
            for line in read(&data.join(name))?.lines() {
                let parts: Vec<_> = line.split('\t').collect();
                let [file, edit @ ..] = parts.as_slice() else { continue };
                let edit = <[&str; 4]>::try_from(edit).map_err(|_| wrong(name, line))?;
                edits.entry((*file).to_owned()).or_default().push(edit.map(str::to_owned));
            }
        }
        Ok(Self { sums, edits })
    }

    /// The routines whose variables Capcom left unset, with their files.
    pub fn unset(data: &Path) -> Result<Vec<(String, String)>, Trouble> {
        let text = read(&data.join(UNSET))?;
        let routine = |line: &str| {
            let mut parts = line.split('\t');
            Some((parts.next()?.to_owned(), parts.next()?.to_owned()))
        };
        Ok(text.lines().filter(|line| !line.trim().is_empty()).filter_map(routine).collect())
    }

    /// The text of a file with the places changed that the lists have of it. `address` gives a name's place in the ROM.
    pub fn correct(
        &self,
        file: &str,
        text: &str,
        headers: &Headers,
        address: impl Fn(&str) -> Option<u32>,
    ) -> Result<String, Trouble> {
        let text = self.edit(file, text, address).map_err(|why| unusable(format!("{file}: {why}")))?;
        let Some(sums) = self.sums.get(file) else { return Ok(text) };
        write_sums(&text, sums, headers).map_err(|why| unusable(format!("{file}: {why}")))
    }

    fn edit(&self, file: &str, text: &str, address: impl Fn(&str) -> Option<u32>) -> Result<String, String> {
        static PLACE: LazyLock<Regex> = LazyLock::new(|| regex(r"\bSH4\( *(\w+) *\)"));
        let mut text = text.to_owned();
        for [routine, was, now, times] in self.edits.get(file).into_iter().flatten() {
            let mut now = now.clone();
            while let Some(found) = PLACE.captures(&now) {
                let at = address(&found[1]).ok_or_else(|| format!("no place of {}", &found[1]))?;
                now = now.replacen(&found[0], &format!("0x{at:08X}"), 1);
            }
            // one, or one in each program's arm; - is the whole file
            let spans = match routine.as_str() {
                "-" => vec![(0, text.len())],
                _ => routines(&text)?.into_iter().filter(|r| r.name == *routine).map(|r| (r.start, r.end)).collect(),
            };
            let there: usize = spans.iter().map(|&(start, end)| text[start..end].matches(was.as_str()).count()).sum();
            if Ok(there) != times.parse() {
                return Err(format!("{routine} has {was:?} {there} times, not {times}"));
            }
            for (start, end) in spans.into_iter().rev() {
                text.replace_range(start..end, &text[start..end].replace(was.as_str(), &now));
            }
        }
        Ok(text)
    }
}

const UNSET: &str = "unset_locals.tsv";

impl Headers {
    pub fn read(texts: &[String]) -> Self {
        Self { types: type_names(texts), macros: macros(texts) }
    }

    /// With what the file itself has.
    fn with(&self, text: &str) -> Self {
        let own = [text.to_owned()];
        let mut both = Self { types: self.types.clone(), macros: self.macros.clone() };
        both.types.extend(type_names(&own));
        both.macros.extend(macros(&own));
        both
    }
}

/// The text with each of these sums as FMAC( a, b, c ).
fn write_sums(text: &str, sums: &HashSet<Sum>, headers: &Headers) -> Result<String, String> {
    let headers = Rc::new(headers.with(text));
    let text = expand(text, &headers.macros)?;
    let routines = routines(&text)?;
    let source = Source { tokens: tokens(&blank(&text))?, text, headers };
    let sites = source.sites()?;

    // the operators' numbers among their routine's
    let routine = |token: usize| {
        let at = source.tokens[token].start;
        routines.iter().find(|routine| (routine.start..routine.end).contains(&at)).map_or("-", |r| r.name.as_str())
    };
    let mut operators: Vec<_> = sites.iter().map(|site| site.operator).collect();
    operators.dedup();
    let mut all = HashMap::<&str, usize>::new();
    operators.iter().for_each(|&operator| *all.entry(routine(operator)).or_default() += 1);
    let mut numbers = HashMap::new();
    let mut seen = HashMap::<&str, usize>::new();
    for &operator in &operators {
        let name = routine(operator);
        let number = seen.entry(name).or_default();
        *number += 1;
        numbers.insert(operator, (name.to_owned(), *number, all[name]));
    }

    let mut found = HashSet::new();
    let mut edits = Vec::new();
    for site in &sites {
        let (name, number, all) = numbers[&site.operator].clone();
        let sum = (name, number, all, site.right);
        if sums.contains(&sum) {
            found.insert(sum);
            edits.push(site);
        }
    }
    if found != *sums {
        let missing: Vec<_> = sums.difference(&found).collect();
        return Err(format!("these sums are not where Capcom's compiler had them: {missing:?}"));
    }
    edits.sort_by_key(|site| {
        let (start, end) = source.span(&site.sum);
        (start, usize::MAX - end)
    });
    Ok(source.render(&edits, 0, source.text.len(), &mut Vec::new()))
}

// ---- reading C

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Number,
    Name,
    Text,
    Sign,
}

struct Token {
    kind: Kind,
    word: String,
    start: usize,
    end: usize,
}

/// The longest first.
const SIGNS: &[&str] = &[
    "<<=", ">>=", "...", "->", "++", "--", "<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "*=", "/=", "%=", "&=",
    "|=", "^=", "<<", ">>", "+", "-", "*", "/", "%", "&", "|", "^", "!", "~", "<", ">", "=", "?", ":", ";", ",", ".",
    "(", ")", "[", "]", "{", "}",
];
const TYPES: &[&str] = &[
    "void", "char", "short", "int", "long", "float", "double", "signed", "unsigned", "const", "volatile", "struct",
    "union", "enum", "register", "static", "extern",
];
const STOPS: &[&str] = &["return", "case", "default", "else", "do", "goto", "if", "while", "for", "switch", "sizeof"];
const CONTROLS: &[&str] = &["if", "while", "for", "switch"];
const ASSIGNMENTS: &[&str] = &["=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>="];

/// How strongly an operator binds.
fn level(word: &str) -> Option<u8> {
    Some(match word {
        "||" => 4,
        "&&" => 5,
        "|" => 6,
        "^" => 7,
        "&" => 8,
        "==" | "!=" => 9,
        "<" | ">" | "<=" | ">=" => 10,
        "<<" | ">>" => 11,
        "+" | "-" => 12,
        "*" | "/" | "%" => 13,
        _ => return None,
    })
}

/// The text with comments and the preprocessor's lines as spaces, so that every place stays.
fn blank(text: &str) -> String {
    let bytes = text.as_bytes();
    let line_end = |from: usize| bytes[from..].iter().position(|&byte| byte == b'\n').map_or(bytes.len(), |n| from + n);
    let mut out = bytes.to_vec();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let mut hide = true;
        let end = if rest.starts_with(b"/*") {
            text[at + 2..].find("*/").map(|end| at + 2 + end + 2)
        } else if rest.starts_with(b"//") {
            Some(line_end(at))
        } else if rest[0] == b'"' {
            hide = false;
            string_end(bytes, at)
        } else if at == 0 || bytes[at - 1] == b'\n' {
            let spaces = rest.iter().take_while(|&&byte| byte == b' ' || byte == b'\t').count();
            (rest.get(spaces) == Some(&b'#')).then(|| {
                let mut end = line_end(at);
                while end < bytes.len() && bytes[end - 1] == b'\\' {
                    end = line_end(end + 1);
                }
                end
            })
        } else {
            None
        };
        let Some(end) = end else {
            at += 1;
            continue;
        };
        if hide {
            out[at..end].iter_mut().filter(|byte| **byte != b'\n').for_each(|byte| *byte = b' ');
        }
        at = end;
    }
    String::from_utf8(out).expect("whole characters were replaced")
}

/// Behind a text constant that ends on its line.
fn string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 1;
    loop {
        match bytes.get(at)? {
            b'\n' => return None,
            b'\\' => at += 2,
            byte if *byte == bytes[start] => return Some(at + 1),
            _ => at += 1,
        }
    }
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let bytes = text.as_bytes();
    let run = |from: usize, test: &dyn Fn(u8) -> bool| {
        from + bytes[from.min(bytes.len())..].iter().take_while(|&&byte| test(byte)).count()
    };
    let digits = |from: usize| run(from, &|byte| byte.is_ascii_digit());
    let mut tokens = Vec::new();
    let mut at = 0;
    loop {
        at = run(at, &|byte| byte.is_ascii_whitespace() || byte == 0x0B);
        let Some(&first) = bytes.get(at) else { return Ok(tokens) };
        let number = first.is_ascii_digit() || first == b'.' && bytes.get(at + 1).is_some_and(u8::is_ascii_digit);
        let (kind, end) = if number {
            let hexadecimal = bytes[at..].starts_with(b"0x") || bytes[at..].starts_with(b"0X");
            let mut end = if hexadecimal { run(at + 2, &|byte| byte.is_ascii_hexdigit()) } else { digits(at) };
            if !hexadecimal {
                if bytes.get(end) == Some(&b'.') {
                    end = digits(end + 1);
                }
                if matches!(bytes.get(end), Some(b'e' | b'E')) {
                    let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
                    let power = digits(end + 1 + sign);
                    end = if power > end + 1 + sign { power } else { end };
                }
            }
            (Kind::Number, run(end, &|byte| b"fFuUlL".contains(&byte)))
        } else if in_name(first) {
            (Kind::Name, run(at, &in_name))
        } else if first == b'"' || first == b'\'' {
            (Kind::Text, string_end(bytes, at).ok_or_else(|| format!("a text without an end at {at}"))?)
        } else {
            let sign = SIGNS.iter().find(|sign| text[at..].starts_with(*sign));
            (Kind::Sign, at + sign.ok_or_else(|| format!("cannot read at {at}"))?.len())
        };
        tokens.push(Token { kind, word: text[at..end].to_owned(), start: at, end });
        at = end;
    }
}

struct Routine {
    name: String,
    start: usize,
    end: usize,
}

/// The bodies of the routines, with their braces.
fn routines(text: &str) -> Result<Vec<Routine>, String> {
    let tokens = tokens(&blank(&first_arms(text)))?;
    let mut out = Vec::new();
    let mut open = None;
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate() {
        if token.word == "{" {
            if depth == 0 && i > 0 && tokens[i - 1].word == ")" {
                let head = matching(&tokens, i - 1, false)?;
                let name = head.checked_sub(1).map(|before| tokens[before].word.clone());
                open = Some((token.start, name.unwrap_or_default()));
            }
            depth += 1;
        } else if token.word == "}" {
            depth -= 1;
            if depth == 0
                && let Some((start, name)) = open.take()
            {
                out.push(Routine { name, start, end: token.end });
            }
        }
    }
    Ok(out)
}

/// The text without the #else and #elif arms of a conditional whose arms' braces do not balance, so that they count as in one build. Arms that
/// balance, which are whole routines for each program, all stay.
fn first_arms(text: &str) -> String {
    static DIRECTIVE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?m)^[ \t]*#[ \t]*(if|ifdef|ifndef|elif|else|endif)\b[^\n]*"));
    let clean = blank(text);
    let balanced = |&(start, end): &(usize, usize)| {
        let count = |brace| clean[start..end].matches(brace).count();
        count('{') == count('}')
    };
    let mut out = text.as_bytes().to_vec();
    let mut open: Vec<Vec<(usize, usize)>> = Vec::new();
    for found in DIRECTIVE.captures_iter(text) {
        let (Some(line), word) = (found.get(0), &found[1]) else { continue };
        if word.starts_with("if") {
            open.push(vec![(line.end(), 0)]);
            continue;
        }
        let Some(arms) = open.last_mut() else { continue };
        if let Some(arm) = arms.last_mut() {
            arm.1 = line.start();
        }
        if word != "endif" {
            arms.push((line.end(), 0));
            continue;
        }
        let arms = open.pop().unwrap_or_default();
        if arms.len() > 1 && !arms.iter().all(balanced) {
            for &(start, end) in &arms[1..] {
                out[start..end].iter_mut().filter(|byte| **byte != b'\n').for_each(|byte| *byte = b' ');
            }
        }
    }
    String::from_utf8(out).expect("whole characters were replaced")
}

/// The number of the bracket that belongs to this one.
fn matching(tokens: &[Token], mut at: usize, forward: bool) -> Result<usize, String> {
    let open = tokens[at].word.as_str();
    let close = match open {
        "(" => ")",
        "[" => "]",
        "{" => "}",
        ")" => "(",
        "]" => "[",
        _ => "{",
    };
    let mut depth = 0;
    loop {
        let word = tokens[at].word.as_str();
        depth += i32::from(word == open) - i32::from(word == close);
        if depth == 0 {
            return Ok(at);
        }
        let next = if forward { at.checked_add(1).filter(|&next| next < tokens.len()) } else { at.checked_sub(1) };
        at = next.ok_or_else(|| format!("{open} without {close}"))?;
    }
}

/// The tokens of the expression statement or operand list around one.
fn region(tokens: &[Token], at: usize) -> Result<(usize, usize), String> {
    let word = |i: usize| tokens[i].word.as_str();
    let mut first = at;
    while first > 0 {
        let before = word(first - 1);
        if before == ")" || before == "]" {
            let open = matching(tokens, first - 1, false)?;
            if before == ")" && open > 0 && CONTROLS.contains(&word(open - 1)) {
                break;
            }
            first = open;
            continue;
        }
        if matches!(before, ";" | "{" | "}" | "," | "(" | "[" | ":") || STOPS.contains(&before) {
            break;
        }
        first -= 1;
    }
    let (mut end, mut asks) = (at, 0);
    while end < tokens.len() {
        match word(end) {
            "(" | "[" => {
                end = matching(tokens, end, true)? + 1;
                continue;
            }
            ":" if asks > 0 => asks -= 1,
            ";" | "}" | "," | ")" | "]" | ":" | "{" => break,
            "?" => asks += 1,
            _ => {}
        }
        end += 1;
    }
    Ok((first, end))
}

/// The macros with parameters. One that is defined twice, on each side of an #if, is left out, as it is not known here which one holds.
fn macros(texts: &[String]) -> Macros {
    static DEFINE: LazyLock<Regex> =
        LazyLock::new(|| regex(r"(?m)^[ \t]*#[ \t]*define[ \t]+(\w+)\(([^)]*)\)((?:[^\n]*\\\n)*[^\n]*)"));
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"/\*.*?\*/"));
    let (mut out, mut twice) = (Macros::new(), HashSet::new());
    for found in texts.iter().flat_map(|text| DEFINE.captures_iter(text)) {
        let name = found[1].to_owned();
        let body = COMMENT.replace_all(&found[3].replace("\\\n", " "), " ").trim().to_owned();
        if out.get(&name).is_some_and(|(_, other)| *other != body) {
            twice.insert(name.clone());
        }
        out.insert(name, (found[2].split(',').map(|name| name.trim().to_owned()).collect(), body));
    }
    out.retain(|name, _| !twice.contains(name));
    out
}

/// The names that typedefs give: each is read up to its ; and without what is in its braces.
fn type_names(texts: &[String]) -> HashSet<String> {
    static TYPEDEF: LazyLock<Regex> = LazyLock::new(|| regex(r"\btypedef\b"));
    static POINTER: LazyLock<Regex> = LazyLock::new(|| regex(r"\(\s*\*\s*(\w+)\s*\)"));
    static BRACKETS: LazyLock<Regex> = LazyLock::new(|| regex(r"\([^()]*\)"));
    static INDEX: LazyLock<Regex> = LazyLock::new(|| regex(r"\[[^\]]*\]"));
    static NAME: LazyLock<Regex> = LazyLock::new(|| regex(r"[A-Za-z_]\w*"));
    let mut names = HashSet::new();
    for text in texts.iter().map(|text| blank(text)) {
        for found in TYPEDEF.find_iter(&text) {
            let (mut depth, mut line) = (0, String::new());
            for c in text[found.end()..].chars() {
                match c {
                    ';' if depth == 0 => break,
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth == 0 && c != '}' {
                    line.push(c);
                }
            }
            names.extend(POINTER.captures_iter(&line).map(|found| found[1].to_owned()));
            for part in BRACKETS.replace_all(&line, "").split(',') {
                names.extend(NAME.find_iter(&INDEX.replace_all(part, "")).last().map(|name| name.as_str().to_owned()));
            }
        }
    }
    names
}

/// The text with each use of a macro that adds a product written out, as the preprocessor would. A line is added for each line that the use
/// took, so that the lines stay where they were.
fn expand(text: &str, macros: &Macros) -> Result<String, String> {
    let names = |body: &str, name: &str| {
        let words = body.split(|c: char| !(c.is_ascii() && in_name(c as u8)));
        words.into_iter().any(|word| word != name && macros.contains_key(word))
    };
    let adds = |name: &str| {
        macros.get(name).is_some_and(|(_, body)| {
            !body.contains('#') && body.contains('+') && (body.contains('*') || names(body, name))
        })
    };
    let mut text = text.to_owned();
    for _ in 0..8 {
        let tokens = tokens(&blank(&text))?;
        let mut uses = Vec::new();
        let mut end = 0;
        for (i, token) in tokens.iter().enumerate() {
            let called = tokens.get(i + 1).is_some_and(|next| next.word == "(");
            if token.kind != Kind::Name || !called || !adds(&token.word) {
                continue;
            }
            let close = matching(&tokens, i + 1, true)?;
            if token.start >= end {
                end = tokens[close].end;
                uses.push((token.start, end, token.word.clone(), arguments(&text, &tokens, i + 2, close)));
            }
        }
        if uses.is_empty() {
            break;
        }
        for (start, end, name, mut given) in uses.into_iter().rev() {
            let (parameters, body) = &macros[&name];
            let none = parameters.len() == 1 && parameters[0].is_empty();
            if none {
                given.clear();
            } else if given.len() != parameters.len() {
                continue;
            }
            let argument = |name: &str| parameters.iter().position(|p| p == name).map(|i| given[i].as_str());
            let mut new = if none { body.clone() } else { replace_names(body, argument) };
            new.push_str(&"\n".repeat(text[start..end].matches('\n').count()));
            text.replace_range(start..end, &new);
        }
    }
    Ok(text)
}

/// What stands between the commas from a token up to the closing bracket.
fn arguments(text: &str, tokens: &[Token], first: usize, close: usize) -> Vec<String> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0, first);
    for at in first..=close {
        let word = tokens[at].word.as_str();
        match word {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if at < close => depth -= 1,
            _ => {}
        }
        if word == "," && depth == 0 || at == close {
            out.push(if at > start { text[tokens[start].start..tokens[at - 1].end].to_owned() } else { String::new() });
            start = at + 1;
        }
    }
    out
}

/// An expression: from its first token to its last.
struct Node {
    what: What,
    first: usize,
    last: usize,
    parts: Vec<Node>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    /// With the number of its token.
    Operator(usize),
    Brackets,
    Call,
    Other,
}

impl Node {
    fn inside(&self) -> &Self {
        if self.what == What::Brackets { self.parts[0].inside() } else { self }
    }

    fn find(self, operator: usize) -> Option<Self> {
        if self.what == What::Operator(operator) {
            return Some(self);
        }
        self.parts.into_iter().filter(|p| (p.first..=p.last).contains(&operator)).find_map(|p| p.find(operator))
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    end: usize,
    types: &'a HashSet<String>,
}

type Read = Result<Node, String>;

impl Parser<'_> {
    fn peek(&self, further: usize) -> Option<&str> {
        self.tokens[..self.end].get(self.at + further).map(|token| token.word.as_str())
    }

    fn is_sign(&self) -> bool {
        self.at < self.end && self.tokens[self.at].kind == Kind::Sign
    }

    fn take(&mut self) -> Result<usize, String> {
        if self.at >= self.end {
            return Err("it ends too soon".into());
        }
        self.at += 1;
        Ok(self.at - 1)
    }

    fn take_only(&mut self, wanted: &str) -> Result<usize, String> {
        if self.peek(0) == Some(wanted) { self.take() } else { Err(format!("no {wanted}")) }
    }

    fn is_type(&self, further: usize) -> bool {
        self.peek(further).is_some_and(|word| TYPES.contains(&word) || self.types.contains(word))
    }

    fn all(&mut self) -> Read {
        let mut node = self.assignment()?;
        while self.peek(0) == Some(",") {
            node = self.with_operator(node, Self::assignment)?;
        }
        Ok(node)
    }

    fn with_operator(&mut self, left: Node, right: impl Fn(&mut Self) -> Read) -> Read {
        let operator = self.take()?;
        let right = right(self)?;
        Ok(Node { what: What::Operator(operator), first: left.first, last: right.last, parts: vec![left, right] })
    }

    fn assignment(&mut self) -> Read {
        let node = self.condition()?;
        if self.peek(0).is_some_and(|word| ASSIGNMENTS.contains(&word)) {
            return self.with_operator(node, Self::assignment);
        }
        Ok(node)
    }

    fn condition(&mut self) -> Read {
        let node = self.binary(4)?;
        if self.peek(0) != Some("?") {
            return Ok(node);
        }
        self.take()?;
        let yes = self.all()?;
        self.take_only(":")?;
        let no = self.condition()?;
        Ok(Node { what: What::Other, first: node.first, last: no.last, parts: vec![node, yes, no] })
    }

    fn binary(&mut self, lowest: u8) -> Read {
        let mut node = self.unary()?;
        while let Some(level) = self.peek(0).filter(|_| self.is_sign()).and_then(level).filter(|&l| l >= lowest) {
            node = self.with_operator(node, |parser| parser.binary(level + 1))?;
        }
        Ok(node)
    }

    fn unary(&mut self) -> Read {
        let before = |first: usize, node: Node| Node { what: What::Other, first, last: node.last, parts: vec![node] };
        match self.peek(0) {
            Some("-" | "+" | "!" | "~" | "*" | "&" | "++" | "--") => {
                let first = self.take()?;
                Ok(before(first, self.unary()?))
            }
            Some("sizeof") => {
                let first = self.take()?;
                if self.peek(0) == Some("(") && self.is_type(1) {
                    let last = self.skip_brackets()?;
                    return Ok(Node { what: What::Other, first, last, parts: Vec::new() });
                }
                Ok(before(first, self.unary()?))
            }
            Some("(") if self.is_type(1) => {
                let first = self.at;
                self.skip_brackets()?;
                Ok(before(first, self.unary()?))
            }
            _ => self.postfix(),
        }
    }

    /// Returns the last bracket.
    fn skip_brackets(&mut self) -> Result<usize, String> {
        self.take_only("(")?;
        let mut depth = 1;
        while depth > 0 {
            depth += match self.peek(0) {
                Some("(") => 1,
                Some(")") => -1,
                _ => 0,
            };
            self.take()?;
        }
        Ok(self.at - 1)
    }

    fn postfix(&mut self) -> Read {
        let first = self.at;
        let mut node = if self.at < self.end && !self.is_sign() {
            let text = self.tokens[self.at].kind == Kind::Text;
            let mut last = self.take()?;
            while text && self.at < self.end && self.tokens[self.at].kind == Kind::Text {
                last = self.take()?;
            }
            Node { what: What::Other, first, last, parts: Vec::new() }
        } else {
            self.take_only("(")?;
            let inside = self.all()?;
            Node { what: What::Brackets, first, last: self.take_only(")")?, parts: vec![inside] }
        };
        loop {
            let (what, more) = match self.peek(0) {
                Some("(") => {
                    self.take()?;
                    let mut given = Vec::new();
                    while self.peek(0) != Some(")") {
                        given.push(self.assignment()?);
                        if self.peek(0) == Some(",") {
                            self.take()?;
                        }
                    }
                    (What::Call, given)
                }
                Some("[") => {
                    self.take()?;
                    let index = self.all()?;
                    if self.peek(0) != Some("]") {
                        return Err("no ]".into());
                    }
                    (What::Other, vec![index])
                }
                Some("." | "->") => {
                    self.take()?;
                    (What::Other, Vec::new())
                }
                Some("++" | "--") => (What::Other, Vec::new()),
                _ => return Ok(node),
            };
            let last = self.take()?;
            let mut parts = vec![node];
            parts.extend(more);
            node = Node { what, first, last, parts };
        }
    }
}

struct Source {
    text: String,
    tokens: Vec<Token>,
    headers: Rc<Headers>,
}

/// A sum with a product on one of its sides.
struct Site {
    /// The number of its + or +=.
    operator: usize,
    right: bool,
    /// The product's two sides as text, for a macro, and the whole sum.
    product: [String; 2],
    sum: Rc<Node>,
}

impl Source {
    fn span(&self, node: &Node) -> (usize, usize) {
        (self.tokens[node.first].start, self.tokens[node.last].end)
    }

    fn of(&self, node: &Node) -> String {
        let (start, end) = self.span(node);
        self.text[start..end].to_owned()
    }

    fn is_product(&self, node: &Node) -> bool {
        matches!(node.what, What::Operator(sign) if self.tokens[sign].word == "*")
    }

    /// Its two sides, if it is a product, or a macro that is one.
    fn product(&self, node: &Node) -> Option<[String; 2]> {
        let node = node.inside();
        if self.is_product(node) {
            return Some([self.of(&node.parts[0]), self.of(&node.parts[1])]);
        }
        let called = (node.what == What::Call).then(|| &node.parts[0]).filter(|name| name.first == name.last)?;
        let (parameters, body) = self.headers.macros.get(&self.tokens[called.first].word)?;
        let given: Vec<_> = node.parts[1..].iter().map(|part| format!("( {} )", self.of(part))).collect();
        // a macro without parameters has one without a name
        if given.len() != parameters.len() {
            return None;
        }
        let argument = |name: &str| parameters.iter().position(|p| p == name).map(|i| given[i].as_str());
        let text = replace_names(body, argument);
        let inside = Self { tokens: tokens(&text).ok()?, text, headers: Rc::clone(&self.headers) };
        let all = inside.parser(0, inside.tokens.len()).all().ok()?;
        inside.product(&all)
    }

    fn parser(&self, first: usize, end: usize) -> Parser<'_> {
        Parser { tokens: &self.tokens, at: first, end, types: &self.headers.types }
    }

    fn sites(&self) -> Result<Vec<Site>, String> {
        let mut sites = Vec::new();
        for (operator, sign) in self.tokens.iter().enumerate() {
            if sign.kind != Kind::Sign || sign.word != "+" && sign.word != "+=" {
                continue;
            }
            let (mut first, end) = region(&self.tokens, operator)?;
            // what a variable begins with
            let is_type = |i: usize| {
                let word = self.tokens[i].word.as_str();
                word == "*" || TYPES.contains(&word) || self.headers.types.contains(word)
            };
            let name = (first..operator).find(|&i| !is_type(i)).unwrap_or(operator);
            if name > first
                && name < operator
                && self.tokens[name].kind == Kind::Name
                && self.tokens[name + 1].word == "="
            {
                first = name + 2;
            }
            let mut parser = self.parser(first, end);
            let whole = parser.all().ok().filter(|_| parser.at == end);
            let Some(sum) = whole.and_then(|node| node.find(operator)).map(Rc::new) else { continue };
            for right in [true, false] {
                if sign.word == "+=" && !right {
                    continue;
                }
                if let Some(product) = self.product(&sum.parts[usize::from(right)]) {
                    sites.push(Site { operator, right, product, sum: Rc::clone(&sum) });
                }
            }
        }
        Ok(sites)
    }

    /// The text from `start` to `end` with these sums, but for the ones it is within already, written anew. They are in the order of their
    /// starts, the longer first.
    fn render(&self, sites: &[&Site], start: usize, end: usize, within: &mut Vec<usize>) -> String {
        let mut out = String::new();
        let mut at = start;
        let mut done = start;
        for (number, site) in sites.iter().enumerate() {
            let (first, last) = self.span(&site.sum);
            if first < start || last > end || within.contains(&number) || first < done {
                continue;
            }
            done = last;
            out.push_str(&self.text[at..first]);
            at = last;
            within.push(number);
            let mut write = |node: &Node| {
                let (first, last) = self.span(node);
                self.render(sites, first, last, within)
            };
            let (product, other) =
                (site.sum.parts[usize::from(site.right)].inside(), &site.sum.parts[usize::from(!site.right)]);
            let [a, b] = if self.is_product(product) {
                [write(&product.parts[0]), write(&product.parts[1])]
            } else {
                site.product.clone()
            };
            let c = write(other);
            let adds = self.tokens[site.operator].word == "+=";
            let before = if adds { format!("{c} = ") } else { String::new() };
            out.push_str(&format!("{before}FMAC( {a}, {b}, {c} )"));
            within.pop();
        }
        out.push_str(&self.text[at..end]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(text: &str, sums: &[(&str, usize, usize, bool)]) -> Result<String, String> {
        let sums = sums.iter().map(|&(name, number, all, right)| (name.to_owned(), number, all, right)).collect();
        write_sums(text, &sums, &Headers::read(&["typedef float Float ;\n#define SQ( v ) ( (v) * (v) )\n".into()]))
    }

    #[test]
    fn a_sum_is_written_with_one_rounding() {
        let text = "void move( Float x )\n{\n\tFloat y = x + a[1] * 2.0f ;\t/* a + b * c */\n\ty += SQ( x ) ;\n\ty = b * c + d * e ;\n}\n";
        assert_eq!(
            written(text, &[("move", 1, 3, true), ("move", 2, 3, true), ("move", 3, 3, false)]).unwrap(),
            "void move( Float x )\n{\n\tFloat y = FMAC( a[1], 2.0f, x ) ;\t/* a + b * c */\n\ty = FMAC( (( x )), (( x )), y ) ;\n\ty = FMAC( b, c, d * e ) ;\n}\n"
        );
        assert!(written(text, &[("move", 1, 4, true)]).unwrap_err().contains("not where"));
        assert!(written(text, &[("turn", 1, 1, true)]).is_err());
    }

    #[test]
    fn one_sum_within_another() {
        assert_eq!(
            written("int f( void ){ return a + b * ( c + d * e ) ; }", &[("f", 1, 2, true), ("f", 2, 2, true)])
                .unwrap(),
            "int f( void ){ return FMAC( b, ( FMAC( d, e, c ) ), a ) ; }"
        );
    }

    #[test]
    fn an_edit_is_made_in_its_routine_only() {
        let edit = |times: &str| Lists {
            sums: HashMap::new(),
            edits: HashMap::from([(
                "a".into(),
                vec![["f".into(), "x = 1".into(), "x = SH4( y )".into(), times.into()]],
            )]),
        };
        let text = "void f( void ){ x = 1 ; }\nvoid g( void ){ x = 1 ; }\n";
        let correct = |times| edit(times).correct("a", text, &Headers::read(&[]), |_| Some(0x0C02_0000));
        assert_eq!(correct("1").unwrap(), "void f( void ){ x = 0x0C020000 ; }\nvoid g( void ){ x = 1 ; }\n");
        assert!(correct("2").is_err());
    }
}
