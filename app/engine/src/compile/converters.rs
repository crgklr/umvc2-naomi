//! UMVC2's converters, compiled for the small SH-4 in the app (../machine.rs), and the list of its added fighters, which they have.

use super::{
    Trouble,
    elf::Elf,
    source::stems,
    text::{read, regex},
    tools::{CONVERTERS, Job, Tools},
    unusable,
};
use crate::{
    converters::{Converter, Converters},
    fighters::Fighter,
    machine::{self, PROGRAM},
    words::add_u32,
};
use std::fs;

/// The keys of the fighters that UMVC2's own build takes in (docs/mods/fighters/README.md there).
pub fn keys(tools: &Tools) -> Result<Vec<String>, Trouble> {
    let text = read(&tools.folder.join("umvc2/ports/CMakeLists.txt"))?;
    let list = regex(r"(?m)^\s*set\(ULTIMATE_FIGHTERS([^)]*)\)").captures(&text).map(|found| found[1].to_owned());
    let list = list.ok_or_else(|| unusable("CMakeLists.txt: no ULTIMATE_FIGHTERS"))?;
    let keys: Vec<_> = list.split_whitespace().map(str::to_owned).collect();
    match keys.iter().find(|key| !regex("^[a-z][a-z0-9_]*$").is_match(key)) {
        Some(key) => Err(unusable(format!("a fighter's key: {key}"))),
        None => Ok(keys),
    }
}

/// Compiles and links them. `share` is how much of the work this is.
pub fn build(tools: &Tools, keys: &[String], share: f64) -> Result<Vec<u8>, Trouble> {
    let port = "umvc2/ports/port";
    fs::create_dir_all(tools.folder.join("converters"))?;
    let catalog: String = keys.iter().map(|key| format!("FIGHTER({key})\n")).collect();
    fs::write(tools.folder.join("converters/fighter_catalog.inc"), catalog)?;

    let mut files = vec![
        "kit/converters/fighters".to_owned(),
        "kit/converters/stage_image".into(),
        "kit/converters/std/std".into(),
        format!("{port}/sdl/fighter_audio"),
        format!("{port}/sdl/fighter_pack"),
        format!("{port}/sdl/stage_pack"),
        format!("{port}/game/stage_wide"),
    ];
    let fills = stems(&tools.folder.join(port).join("game"))?;
    files.extend(fills.iter().filter(|f| f.starts_with("stage_fill_")).map(|file| format!("{port}/game/{file}")));
    // a fighter's profile, and what else is only theirs
    let own = |file: &&String| {
        keys.iter().any(|key| file.strip_prefix(key.as_str()).is_some_and(|f| f.is_empty() || f.starts_with('_')))
    };
    let profiles = stems(&tools.folder.join(port).join("sdl"))?;
    let first_profile = files.len();
    files.extend(profiles.iter().filter(own).map(|file| format!("{port}/sdl/{file}")));

    let folders = format!(
        "-I converters -I kit/converters -I {port}/include -I {port}/render -I {port}/sdl -I {port}/game -isystem kit/converters/std -isystem kit/gcc/include"
    );
    let name = |file: &str| format!("converters/{}", file.rsplit('/').next().unwrap_or(file));
    let job = |(number, file): (usize, &String)| Job {
        source: format!("{file}.c"),
        out: format!("{}.s", name(file)),
        options: format!(
            "{CONVERTERS} {folders}{}",
            if number >= first_profile { " -D MVC2_SDL3 -D MVC2_DC" } else { "" }
        ),
        share: share / files.len() as f64,
    };
    tools.compile(files.iter().enumerate().map(job).collect())?;
    tools.assemble("kit/converters/std/host.s", "converters/host.o")?;
    files.iter().try_for_each(|file| tools.assemble(&format!("{}.s", name(file)), &format!("{}.o", name(file))))?;

    // what is only on the disc: a fighter's own code
    let absent: String =
        keys.iter().map(|key| format!("PROVIDE(_{key}_tbl_set = 0); PROVIDE(_{key}_cpu = 0);\n")).collect();
    let script = format!(
        "{absent}SECTIONS {{ . = 0x{PROGRAM:X}; .text : {{ *(.text .text.*) . = ALIGN(32); }} \
         .data : {{ *(.rodata .rodata.*) *(.data .data.*) . = ALIGN(32); }} .bss (NOLOAD) : {{ *(.bss .bss.* COMMON) }} /DISCARD/ : {{ *(.comment) }} }}\n"
    );
    fs::write(tools.folder.join("converters.ld"), script)?;
    let mut options: Vec<_> =
        Converter::ALL.iter().flat_map(|which| ["-u".to_owned(), which.symbol().into()]).collect();
    options.push("converters/host.o".into());
    options.extend(files.iter().map(|file| format!("{}.o", name(file))));
    options.push("kit/gcc/libgcc-converters.a".into());
    let elf = Elf::read(tools.link("converters.ld", &options, "converters.elf")?)?;
    if elf.end() > machine::PROGRAM_END {
        return Err(unusable("the converters are too large"));
    }

    let symbols = elf.symbols();
    let mut part = Vec::new();
    for which in Converter::ALL {
        let at = symbols.get(which.symbol()).ok_or_else(|| unusable(format!("{} is missing", which.symbol())))?;
        add_u32(&mut part, *at);
    }
    add_u32(&mut part, elf.section_size(".text").unwrap_or(0));
    part.extend(elf.image().1);
    Ok(part)
}

/// The added fighters in the order of their numbers, as the converters list them.
pub fn fighters(tools: &Tools, converters: &[u8]) -> Result<(String, Vec<Fighter>), Trouble> {
    let program = Converters::read(converters).ok_or_else(|| Trouble::here("the converters are not whole"))?;
    let made = program.run(Converter::FighterList, [0; 2], &[], tools.work).and_then(|mut made| made.take("fighters"));
    let made = String::from_utf8_lossy(&made.map_err(Trouble::of_version)?).into_owned();
    let mut lines: Vec<_> = made.lines().collect();
    lines.sort_by_key(|line| line.split('\t').next().and_then(|number| number.parse::<usize>().ok()));
    let list = lines.join("\n");
    let fighters = Fighter::list(&list).ok_or_else(|| unusable(format!("the list of the fighters: {list:?}")))?;
    Ok((list, fighters))
}
