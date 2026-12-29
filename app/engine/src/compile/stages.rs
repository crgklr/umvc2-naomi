//! The code of the stages UMVC2 adds (docs/STAGES.md): its src/stg_*.c, for the place behind the models of each. How large those get is only known
//! when the app has made them (../stages.rs), so the code is linked for the place's start, with a list of the addresses in it.

use super::{Trouble, elf::Elf, text::read, tools::Tools, unusable};
use crate::words::add_u32;
use std::path::Path;

/// A stage: its name in UMVC2's list, its code, and the function that sets it up. In the order of UMVC2's numbers, from 1 on.
pub struct Stage {
    pub name: &'static str,
    pub code: &'static [&'static str],
    start: &'static str,
}

pub const STAGES: [Stage; 11] = {
    const fn stage(name: &'static str, code: &'static [&'static str], start: &'static str) -> Stage {
        Stage { name, code, start }
    }
    [
        stage("AOMORI", &["stg_aomori", "arcade_stage_aomori"], "_arcade_aomori_set"),
        stage("SHANGHAI", &["stg_shanghai"], "_stage_shanghai_set"),
        stage("NAIROBI", &["stg_nairobi"], "_stage_nairobi_set"),
        stage("KINDERDIJK", &["stg_kinderdijk"], "_stage_kinderdijk_set"),
        stage("LONDON", &["stg_london"], "_stage_london_set"),
        stage("BARENTSBURG", &["stg_barentsburg"], "_stage_barentsburg_set"),
        stage("NEW YORK", &["stg_newyork"], "_stage_newyork_set"),
        stage("OSAKA", &["stg_osaka"], "_stage_osaka_set"),
        stage("OSAKA STORM", &["stg_osakastorm"], "_stage_osakastorm_set"),
        stage("BURNING CITY", &["stg_fire", "arcade_stage_fire"], "_stage_fire_set"),
        stage("TRAINING GRID", &["stg_cvs2training"], "_stage_cvs2training_set"),
    ]
};

/// What the stages' own code calls of the new code that is always there.
pub const CALLED: [&str; 14] = [
    "_arcade_stage_tbl",
    "_arcade_stage_force",
    "_atan2f",
    "_host_stage_warn",
    "_host_stage_se",
    "_host_stage_se_pan",
    "_host_stage_se_vol",
    "_host_stage_se_off",
    "_host_stage_audio",
    "_host_stage_kind",
    "_host_stage_spread",
    "_host_stage_osaka_look",
    "_host_stage_london_look",
    "_host_stage_layout_x",
];

/// The game's place for a stage: its models, then its code, then its textures.
const PLACE: u32 = 0x0D82_D000;

/// UMVC2's list has to be the one this app knows: a stage's models, pictures and music take work of their own on the arcade.
pub fn check(umvc2: &Path) -> Result<(), Trouble> {
    let text = read(&umvc2.join("ports/port/sdl/stage_mods.c"))?;
    let list = text.split_once("CvsStage cvs[] = {").and_then(|(_, rest)| rest.split_once("};"));
    let (list, _) = list.ok_or_else(|| unusable("stage_mods.c: no list of the stages"))?;
    let names: Vec<_> = list.lines().filter_map(|line| line.split('"').nth(1)).collect();
    if names.iter().copied().eq(STAGES.iter().map(|stage| stage.name)) {
        return Ok(());
    }
    let new = names.iter().find(|name| STAGES.iter().all(|stage| stage.name != **name));
    Err(unusable(format!("the stages are others: {}", new.unwrap_or(&"fewer"))))
}

/// The part of the payload for each: where its first function is, how many addresses are in it and where, then the code. All are counted from the
/// start of the code. `linked` is the new code that is always there.
pub fn link(tools: &Tools, linked: &str) -> Result<Vec<Vec<u8>>, Trouble> {
    let script = format!(
        "SECTIONS {{ . = 0x{PLACE:X}; .text : {{ *(.text .text.*) *(.rodata .rodata.*) *(.data .data.*) *(.bss .bss.* COMMON) . = ALIGN(32); }} \
         /DISCARD/ : {{ *(.comment) }} }}\n"
    );
    std::fs::write(tools.folder.join("stage.ld"), script)?;
    let stage = |stage: &Stage| {
        let mut options = vec!["-u".to_owned(), stage.start.to_owned(), "--emit-relocs".into(), "game.ld".into()];
        options.extend(["-R".to_owned(), linked.to_owned()]);
        options.extend(stage.code.iter().map(|file| format!("link/{file}.o")));
        options.push("kit/gcc/libgcc.a".into());
        let out = format!("link/{}.elf", stage.code[0]);
        let elf = Elf::read(tools.link("stage.ld", &options, &out)?)?;
        let start = elf.symbols().get(stage.start).copied();
        let start = start.ok_or_else(|| unusable(format!("{} is not there", stage.start)))?;
        let addresses = elf.addresses()?;
        let mut part = Vec::new();
        add_u32(&mut part, start - PLACE);
        add_u32(&mut part, addresses.len() as u32);
        addresses.iter().for_each(|&at| add_u32(&mut part, at));
        part.extend(elf.image().1);
        Ok(part)
    };
    STAGES.iter().map(stage).collect()
}
