//! Compiles UMVC2's own source for the arcade, on whatever computer the app runs on. Nothing of UMVC2 is changed itself.
//!
//! It works in a folder of its own, which holds UMVC2's files in umvc2/ (only those that are needed, see `is_needed`), what comes with the app in
//! kit/ (board/, converters/, the decompilation UMVC2 is based on in base/, GCC's own files in gcc/) and the compilers. The result is the payload
//! (payload.rs), in which there is nothing of a ROM: how it fits the ROM is only found out when that is made (program.rs, stages.rs).

mod assembly;
mod changes;
mod compare;
mod converters;
mod cook;
mod elf;
mod fmac;
mod lettering;
mod source;
mod stages;
mod symbols;
mod text;
mod tools;

use crate::{Failure, Part, parts, program::RAM, work::Work};
use compare::{Plain, Replaced};
use cook::Cook;
use source::{Source, Sources};
use std::{collections::HashMap, fmt::Display, fs, path::Path};
use symbols::Symbols;
use tools::{BOARD, Job, Tools};

/// Why there is no result.
#[derive(Debug)]
pub enum Trouble {
    /// It is this version of UMVC2: it has something that this app does not know how to put on the arcade.
    Version(String),
    /// It is this computer, or the person has stopped it.
    Failed(Failure),
}

impl Trouble {
    fn here(what: impl Display) -> Self {
        Self::Failed(Failure::Broken(what.to_string()))
    }

    /// Of something that UMVC2's own code has done: it is only the computer's fault if that says so.
    fn of_version(failure: Failure) -> Self {
        match failure {
            Failure::Broken(why) => Self::Version(why),
            other => Self::Failed(other),
        }
    }
}

impl From<Failure> for Trouble {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

fn unusable(why: impl Display) -> Trouble {
    Trouble::Version(why.to_string())
}

/// How the time divides.
const CONVERTERS: f64 = 0.10;
const GAME: f64 = 0.78;
const LINKING: f64 = 0.12;

/// Whether a file of UMVC2's is needed here, by its path in there. That is about 3 MB of its 40.
pub fn is_needed(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let ends = |endings: &[&str]| endings.iter().any(|ending| name.ends_with(ending));
    match folder {
        "include" | "ports/port/include" | "ports/port/render" => ends(&[".h"]),
        "src" => ends(&[".c"]),
        "ports/port/game" | "ports/port/sdl" => ends(&[".c", ".h", ".inc"]),
        "ports/port/data" => ends(&[".tsv"]),
        "ports/port/tools" => ends(&["fmac.py", "ultimate.py"]),
        "ports" => name == "CMakeLists.txt",
        "docs/design" => name == "ultimate.glb",
        _ => false,
    }
}

/// UMVC2's own tools that are done over here (fmac.rs and lettering.rs), and what they were then.
const TOOLS: [&str; 2] = ["fmac.py", "ultimate.py"];

/// Compiles all of it. `name` is what is told about it, `share` how much of all the work this is.
pub fn compile(folder: &Path, programs: &Path, name: &str, share: f64, work: &Work) -> Result<Vec<u8>, Trouble> {
    let _running = work.begin(Part::Compiling, Some(name.into()));
    let tools = Tools { programs: programs.to_owned(), folder: folder.to_owned(), work };
    check_tools(folder)?;
    check_files(&folder.join("umvc2"))?;
    stages::check(&folder.join("umvc2"))?;

    let keys = converters::keys(&tools)?;
    let converters = converters::build(&tools, &keys, share * CONVERTERS)?;
    let (list, fighters) = converters::fighters(&tools, &converters)?;
    let keys: Vec<_> = fighters.iter().map(|fighter| fighter.key.clone()).collect();

    let symbols = Symbols::read(&folder.join("kit"))?;
    let source = Source::new(folder, &symbols)?;
    let cook = Cook::new(&keys);
    let headers = source.headers(&cook)?;
    let stage_code: Vec<_> = stages::STAGES.iter().flat_map(|stage| stage.code).map(|&file| file.to_owned()).collect();
    let sources = source.write(&cook, &headers, &keys, &stage_code)?;
    let plain = plain(&source, &tools, &headers, &sources.game, share)?;
    work.check()?;

    let files: Vec<_> = sources.game.iter().chain(&sources.ours).chain(&stage_code).collect();
    fs::create_dir_all(folder.join("s"))?;
    let job = |file: &&String| Job {
        source: format!("src/{file}.c"),
        out: format!("s/{file}.s"),
        options: format!(
            "{BOARD} -I include -I port -isystem kit/board/std -isystem kit/gcc/include -include port/arcade_prefix.h{}",
            if sources.small.contains(file) { " -Os" } else { "" }
        ),
        share: share * GAME / files.len() as f64,
    };
    tools.compile(files.iter().map(job).collect())?;

    let mut parts = link(&tools, &sources, &stage_code, &plain, &symbols)?;
    let [lettering, badge] = lettering::draw(&read_bytes(&folder.join("umvc2/docs/design/ultimate.glb"))?)?;
    parts.extend([("lettering".into(), lettering), ("badge".into(), badge)]);
    parts.extend([("converters".into(), converters), ("fighters".into(), list.into_bytes())]);
    work.advance(share * LINKING);
    parts.insert(0, ("version".into(), name.as_bytes().to_vec()));
    let parts: Vec<_> = parts.iter().map(|(name, data)| (&**name, &**data)).collect();
    Ok(parts::write(&parts))
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, Trouble> {
    fs::read(path).map_err(|_| text::missing(path))
}

/// If UMVC2 has changed one of its tools, what they do here may be something else.
fn check_tools(folder: &Path) -> Result<(), Trouble> {
    let known = text::read(&folder.join("kit/tools.txt"))?;
    for (tool, known) in TOOLS.iter().zip(known.lines()) {
        if sum(&read_bytes(&folder.join("umvc2/ports/port/tools").join(tool))?) != known {
            return Err(unusable(format!("{tool} is not as it was")));
        }
    }
    Ok(())
}

fn check_files(folder: &Path) -> Result<(), Trouble> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            check_files(&path)?;
        } else if path.extension().is_some_and(|ending| ["c", "h", "inc"].iter().any(|code| ending == *code)) {
            text::check_includes(&path)?;
        }
    }
    Ok(())
}

fn sum(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)[..12].iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What the plain game's version of each of these files comes to: from the list that comes with the app, or, if UMVC2's corrections of a file have
/// changed, compiled now.
fn plain(
    source: &Source,
    tools: &Tools,
    headers: &fmac::Headers,
    files: &[String],
    share: f64,
) -> Result<HashMap<String, Plain>, Trouble> {
    let known = tools.folder.join("kit/base.txt");
    let mut known = if known.exists() { compare::read_all(&text::read(&known)?) } else { HashMap::new() };
    let mut out = HashMap::new();
    let mut missing = Vec::new();
    for file in files {
        let text = source.base(file, headers)?;
        match known.remove(file).filter(|(of, _)| *of == sum(text.as_bytes())) {
            Some((_, plain)) => drop(out.insert(file.clone(), plain)),
            None => missing.push((file.clone(), text)),
        }
    }
    for (file, _, plain) in compile_plain(source, tools, missing, share)? {
        out.insert(file, plain);
    }
    Ok(out)
}

/// Gives each file, what its source came to, and what is in it.
fn compile_plain(
    source: &Source,
    tools: &Tools,
    files: Vec<(String, String)>,
    share: f64,
) -> Result<Vec<(String, String, Plain)>, Trouble> {
    if files.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(tools.folder.join("base"))?;
    let all = files.len() as f64;
    let mut jobs = Vec::new();
    for (file, text) in &files {
        fs::write(tools.folder.join(format!("base/{file}.c")), text)?;
        jobs.push(Job {
            source: format!("base/{file}.c"),
            out: format!("base/{file}.s"),
            options: format!("{BOARD} -I kit/base/include -isystem kit/board/std -isystem kit/gcc/include -include kit/board/arcade_prefix.h"),
            share: 0.0 * share / all,
        });
    }
    tools.compile(jobs)?;
    let mut out = Vec::new();
    for (file, text) in files {
        let assembly = text::read(&tools.folder.join(format!("base/{file}.s")))?;
        let plain = compare::plain(&assembly, &file, source.symbols);
        out.push((file, sum(text.as_bytes()), plain));
    }
    Ok(out)
}

/// Links what changed, and then the stages' code.
fn link(
    tools: &Tools,
    sources: &Sources,
    stage_code: &[String],
    plain: &HashMap<String, Plain>,
    symbols: &Symbols,
) -> Result<Vec<(String, Vec<u8>)>, Trouble> {
    use crate::words::add_u32;
    let folder = &tools.folder;
    fs::create_dir_all(folder.join("link"))?;
    let mut replaced: Vec<Replaced> = Vec::new();
    for file in &sources.game {
        let assembly = text::read(&folder.join(format!("s/{file}.s")))?;
        let (text, functions) = compare::replace(&assembly, file, &plain[file], &sources.open, symbols)?;
        fs::write(folder.join(format!("link/{file}.s")), text)?;
        replaced.extend(functions);
        tools.assemble(&format!("link/{file}.s"), &format!("link/{file}.o"))?;
    }
    if let Some((file, name)) =
        sources.open.iter().find(|(file, name)| !replaced.iter().any(|r| r.name == format!("hook.{file}.{name}")))
    {
        return Err(unusable(format!("{file}.c: {name} was not found")));
    }
    for file in sources.ours.iter().chain(stage_code) {
        tools.assemble(&format!("s/{file}.s"), &format!("link/{file}.o"))?;
    }

    fs::write(folder.join("game.ld"), symbols.script())?;
    let script = format!(
        "SECTIONS {{ . = 0x{:X}; .text : {{ *(.text .text.*) *(.rodata .rodata.*) *(.data .data.*) *(.bss .bss.* COMMON) . = ALIGN(32); }} \
         /DISCARD/ : {{ *(.comment) }} }}\n",
        RAM.start
    );
    fs::write(folder.join("new.ld"), script)?;
    let roots = replaced.iter().map(|function| function.name.as_str()).chain(stages::CALLED);
    let mut options: Vec<_> = roots.flat_map(|name| ["-u".to_owned(), name.to_owned()]).collect();
    options.push("game.ld".into());
    options.extend(sources.game.iter().chain(&sources.ours).map(|file| format!("link/{file}.o")));
    options.push("kit/gcc/libgcc.a".into());
    let elf = elf::Elf::read(tools.link("new.ld", &options, "new.elf")?)?;
    let (start, code) = elf.image();
    if start + code.len() as u32 > RAM.end {
        return Err(unusable(format!("the new code takes {} bytes, and there is room for {}", code.len(), RAM.len())));
    }
    let names = elf.symbols();
    #[cfg(feature = "maintain")]
    fs::write(
        folder.join("new.nm"),
        names.iter().map(|(name, at)| format!("{at:08x} T {name}\n")).collect::<String>(),
    )?;
    let at = |name: &str| names.get(name).copied().ok_or_else(|| Trouble::here(format!("{name} was not linked")));

    let mut place = Vec::new();
    add_u32(&mut place, start);
    add_u32(&mut place, at("_arcade_stage_tbl")? - start);
    let mut hooks = Vec::new();
    for function in &replaced {
        add_u32(&mut hooks, function.address);
        add_u32(&mut hooks, at(&function.name)?);
    }
    let addresses = symbols.addresses().iter().flat_map(|address| address.to_le_bytes()).collect();
    let mut parts = vec![
        ("code".to_owned(), code),
        ("place".into(), place),
        ("hooks".into(), hooks),
        ("symbols".into(), addresses),
    ];
    let stages = stages::link(tools, "new.elf")?;
    parts.extend(stages.into_iter().enumerate().map(|(i, stage)| (format!("stage {}", i + 1), stage)));
    Ok(parts)
}

/// Two files for the kit, and the names of the game's files that belong into it.
#[cfg(feature = "maintain")]
type Known = ([(&'static str, String); 2], Vec<String>);

/// For maintain/kit.rs: what every file of the plain game that UMVC2 could change comes to, and what its tools are now.
#[cfg(feature = "maintain")]
pub fn known(folder: &Path, programs: &Path, work: &Work) -> Result<Known, Trouble> {
    let tools = Tools { programs: programs.to_owned(), folder: folder.to_owned(), work };
    let symbols = Symbols::read(&folder.join("kit"))?;
    let source = Source::new(folder, &symbols)?;
    let headers = source.headers(&Cook::new(&converters::keys(&tools)?))?;
    let names = source.all_of_the_game()?;
    let files = names.iter().map(|file| Ok((file.clone(), source.base(file, &headers)?)));
    let files = files.collect::<Result<Vec<_>, Trouble>>()?;
    let base = compare::write_all(&compile_plain(&source, &tools, files, 0.0)?);
    let mut sums = String::new();
    for tool in TOOLS {
        sums += &(sum(&read_bytes(&folder.join("umvc2/ports/port/tools").join(tool))?) + "\n");
    }
    Ok(([("base.txt", base), ("tools.txt", sums)], names))
}
