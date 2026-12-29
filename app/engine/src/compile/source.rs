//! Turns UMVC2's own source into arcade code: which of its files and changes apply to the cabinet (cook.rs), and what our own code in board/ needs
//! of the rest. UMVC2's own corrections (fmac.rs) are made to both versions of a file, the decompilation's and the new one.
//! What is compiled comes to src/, include/ and port/ in the work folder.

use super::{
    Trouble, changes,
    cook::Cook,
    fmac::{Headers, Lists},
    symbols::Symbols,
    text::{behind_player_h, missing, read, regex},
    unusable,
};
use regex_lite::Regex;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

/// The fight's files. UMVC2's changes to them are its balance.
static FIGHT: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"^(hit|hit_work|pl_act|pl_char|pl_com|pl_dm|pl_dmg|pl_main|pl_sub|shadow|sprite|pl_team|cpu_level|vs_sys|em_play|em_cmd|pls0e_04|pls20_00|pls2d_00|s_pl[0-9a-f]{2}|shl[0-9a-f]{2}_\d\d)$",
    )
});
/// Of these files only the blocks that have something of this: of the title the red haze (the water, the logo, the lettering and the badge's
/// models are in title.rs), and of the other the badge under the clock and the size of an added fighter's pixels.
const ONLY: [(&str, &[&str]); 2] = [
    ("sys_mode", &["fog_work.r = 84"]),
    (
        "disp",
        &[
            "vital_w",
            "vital_disp_ck",
            "host_fighter_source",
            "STAGE_KIND_OSAKA )",
            "stage_mods.h",
            "storm_shadows",
            "host_sprite_shadow",
        ],
    ),
];
/// Where Capcom's code takes a value nobody set, it gets what is left on the stack or in a register, and that depends on the functions around
/// it: ours leave other things there. UMVC2 gives all of these a value, so they are replaced too: the three with their own block in the source,
/// and the functions of its unset_locals.tsv. hit_data_set writes a byte through such a pointer, into the frame of hit_ck_side.
const OPEN: [(&str, &str, &str, &str); 3] = [
    ("hit", "hit_data_set", "#elif !defined( HOST_PORT )\n\t\tdh->hit_stop", "#elif 0\n\t\tdh->hit_stop"),
    (
        "s_pl0c",
        "maximum_turn",
        "#ifdef HOST_PORT\n#ifdef TARGET_DC\n\t/* the board's stack pointer",
        "#if 1\n#ifdef TARGET_DC\n\t/* the board's stack pointer",
    ),
    (
        "shl14_02",
        "shl14_02_catch",
        "#ifdef HOST_PORT\n\t/* the board's pl_w is the stack pointer",
        "#if 1\n\t/* the board's pl_w is the stack pointer",
    ),
];
/// UMVC2's files for a place other than Capcom's and an added fighter's.
const COMBAT: [&str; 5] =
    ["ultimate_combat", "ultimate_landing", "ultimate_powers", "ultimate_projectiles", "ultimate_routes"];
/// Our own code that is always there, in this order.
const BOARD: [&str; 8] = [
    "arcade_sound",
    "arcade_stage_sound",
    "arcade_session",
    "arcade_badge",
    "arcade_fighters",
    "arcade_select",
    "arcade_stages",
    "arcade_stage_draw",
];
/// What Capcom's own files with a change need besides.
const ARCADE: &str = "#include \"fighter_mods.h\"\nextern void arcade_fighter_set( PLAYER_WORK *pl_w, int no, int col_no );\n\
     extern int arcade_file( const Uint16 *tbl, int id );\nextern int host_fighter_cry( PLAYER_WORK *pl_w, int what );\n#include \"arcade_sound.h\"";
/// UMVC2 has everything it adds for a fighter or a stage in a block of this condition.
const DISC: &str = "#if defined(HOST_PORT) && defined(TARGET_DC)";

/// What is compiled.
pub struct Sources {
    /// The game's files that differ, in order.
    pub game: Vec<String>,
    /// UMVC2's own and ours, in order.
    pub ours: Vec<String>,
    /// Those of them that are small rather than fast.
    pub small: Vec<String>,
    /// The functions that are replaced in any case, with their files.
    pub open: Vec<(String, String)>,
}

pub struct Source<'a> {
    /// The work folder, with UMVC2's files in umvc2/ and ours in kit/.
    pub folder: &'a Path,
    pub symbols: &'a Symbols,
    lists: Lists,
    open: Vec<(String, String)>,
}

impl<'a> Source<'a> {
    pub fn new(folder: &'a Path, symbols: &'a Symbols) -> Result<Self, Trouble> {
        let data = folder.join("umvc2/ports/port/data");
        let mut open: Vec<_> = OPEN.iter().map(|(file, name, ..)| (file.to_string(), name.to_string())).collect();
        open.extend(Lists::unset(&data)?);
        Ok(Self { folder, symbols, lists: Lists::read(&data)?, open })
    }

    fn umvc2(&self, path: &str) -> PathBuf {
        self.folder.join("umvc2").join(path)
    }

    fn port(&self, path: &str) -> PathBuf {
        self.umvc2("ports/port").join(path)
    }

    fn kit(&self, path: &str) -> PathBuf {
        self.folder.join("kit").join(path)
    }

    fn change(&self, file: &str, text: String) -> Result<String, Trouble> {
        changes::apply(&self.kit("board/changes"), file, text)
    }

    /// The decompilation's version of a file, corrected.
    pub fn base(&self, file: &str, headers: &Headers) -> Result<String, Trouble> {
        let text = read(&self.kit("base/src").join(format!("{file}.c")))?;
        let text = if self.is_ours(file) { text } else { self.opened(file, text)? };
        self.correct(file, &text, headers)
    }

    fn correct(&self, file: &str, text: &str, headers: &Headers) -> Result<String, Trouble> {
        self.lists.correct(file, text, headers, |name| self.symbols.place(&format!("_{name}"), ""))
    }

    /// With what makes the functions of `OPEN` whole. The header of shl23_00 leaves its parameters out, as its callers do: UMVC2 has a file of
    /// its own for that.
    fn opened(&self, file: &str, text: String) -> Result<String, Trouble> {
        if file == "shl23_00" {
            let line = "#include \"player.h\"";
            let around = format!("#define shl23_00_set shl23_00_set_unprototyped\n{line}\n#undef shl23_00_set");
            return Ok(text.replacen(line, &around, 1));
        }
        match OPEN.iter().find(|(open, ..)| *open == file) {
            Some((_, _, was, now)) if text.matches(was).count() == 1 => Ok(text.replace(was, now)),
            Some((_, name, ..)) => Err(unusable(format!("{file}.c: the block of {name} is not there once"))),
            None => Ok(text),
        }
    }

    /// Writes include/, which the lists' corrections need too.
    pub fn headers(&self, cook: &Cook) -> Result<Headers, Trouble> {
        let out = self.folder.join("include");
        fs::create_dir_all(&out)?;
        let mut texts = Vec::new();
        for name in names(&self.umvc2("include"), "h")? {
            let base = self.kit("base/include").join(&name);
            // board/changes go by Capcom's own select.h
            let text = if name == "select.h" {
                read(&base)?
            } else {
                let base = if base.exists() { read(&base)? } else { String::new() };
                cook.cook(&read(&self.umvc2("include").join(&name))?, &base, None)
            };
            fs::write(out.join(&name), &text)?;
            texts.push(text);
        }
        Ok(Headers::read(&texts))
    }

    /// The files of the game that may be compiled: with a change of ours, of the fight, or in one of the lists above.
    fn is_wanted(&self, file: &str) -> bool {
        FIGHT.is_match(file) || ONLY.iter().any(|(name, _)| *name == file) || self.is_ours(file) || self.is_open(file)
    }

    /// Whether it is Capcom's text with a change of ours, because UMVC2 does not use it on a PC or has it in another way.
    fn is_ours(&self, file: &str) -> bool {
        self.kit("board/changes").join(format!("{file}.c.txt")).exists() && !file.starts_with("stg_") && file != "disp"
    }

    fn is_open(&self, file: &str) -> bool {
        self.open.iter().any(|(open, _)| open == file)
    }

    /// All files of the game that a version of UMVC2 could change.
    #[cfg(feature = "maintain")]
    pub fn all_of_the_game(&self) -> Result<Vec<String>, Trouble> {
        Ok(stems(&self.kit("base/src"))?.into_iter().filter(|file| self.is_wanted(file)).collect())
    }

    /// Writes src/ and port/. `fighters` are the keys of the added fighters in the order of their numbers, `stages` the files of the stages'
    /// code.
    pub fn write(
        &self,
        cook: &Cook,
        headers: &Headers,
        fighters: &[String],
        stages: &[String],
    ) -> Result<Sources, Trouble> {
        let src = self.folder.join("src");
        let port = self.folder.join("port");
        fs::create_dir_all(&src)?;
        fs::create_dir_all(&port)?;
        let write = |file: &str, text: String| fs::write(src.join(format!("{file}.c")), text);

        let mut game = Vec::new();
        for file in stems(&self.umvc2("src"))? {
            if !self.is_wanted(&file) {
                continue;
            }
            let base = read(&self.kit("base/src").join(format!("{file}.c")))?;
            let text = if self.is_ours(&file) {
                behind_player_h(&self.change(&format!("{file}.c"), base)?, ARCADE)
            } else {
                let new = read(&self.umvc2("src").join(format!("{file}.c")))?;
                if new == base && !self.is_open(&file) {
                    continue;
                }
                let (new, base) = (self.opened(&file, new)?, self.opened(&file, base)?);
                let only = ONLY.iter().find(|(name, _)| *name == file).map(|(_, only)| *only);
                let text = behind_player_h(&cook.cook(&new, &base, only), "#include \"team_player.h\"");
                self.change(&format!("{file}.c"), text)?
            };
            write(&file, self.correct(&file, &text, headers)?)?;
            game.push(file);
        }

        for name in names(&self.port("include"), "h")? {
            fs::write(port.join(&name), self.change(&name, read(&self.port("include").join(&name))?)?)?;
        }
        for file in COMBAT {
            write(file, read(&self.port("game").join(format!("{file}.c")))?)?;
        }
        let mut small = Vec::new();
        for key in fighters {
            small.extend(self.moves(key)?);
        }
        for file in &small {
            write(file, self.whole(file)?)?;
        }
        for key in fighters {
            let text = read(&self.port("sdl").join(format!("{key}.c")))?;
            let text = text.replace("#if defined(MVC2_SDL3) && defined(MVC2_DC)", "#if 1");
            fs::write(port.join(format!("{key}_profile.h")), text)?;
        }
        write("fighter_cpu", read(&self.port("game/fighter_cpu.c"))?)?;
        // what each move says; the rest is in arcade_sound.c
        let audio = read(&self.port("sdl/fighter_audio.c"))?;
        let own = audio.split_once("/* ---- loading ---- */").ok_or_else(|| unusable("fighter_audio.c: no loading"))?.0;
        write("fighter_audio", format!("#define FIGHTER_AUDIO_NO_NLSND\n{own}"))?;

        for name in names(&self.kit("board"), "h")? {
            fs::copy(self.kit("board").join(&name), port.join(&name))?;
        }
        for file in stems(&self.kit("board"))? {
            write(&file, read(&self.kit("board").join(format!("{file}.c")))?)?;
        }
        for file in stages.iter().filter(|file| !file.starts_with("arcade_")) {
            write(file, self.change(&format!("{file}.c"), self.whole(file)?)?)?;
        }

        let mut ours: Vec<String> = COMBAT.map(str::to_owned).to_vec();
        ours.extend(small.iter().cloned());
        ours.extend(["fighter_cpu", "fighter_audio"].map(str::to_owned));
        ours.extend(BOARD.map(str::to_owned));
        Ok(Sources { game, ours, small, open: self.open.clone() })
    }

    /// The files of a fighter's own moves: s_KEY.c and s_KEY_*.c.
    fn moves(&self, key: &str) -> Result<Vec<String>, Trouble> {
        let own = format!("s_{key}");
        let more = format!("s_{key}_");
        let mut files: Vec<_> =
            stems(&self.umvc2("src"))?.into_iter().filter(|file| *file == own || file.starts_with(&more)).collect();
        if files.first() != Some(&own) {
            return Err(missing(&self.umvc2("src").join(own)));
        }
        // the order of the ROM that was tested first
        if key == "kyosuke" {
            files[1..].reverse();
        }
        Ok(files)
    }

    /// A file of UMVC2 that is only for the disc's data, all of it.
    fn whole(&self, file: &str) -> Result<String, Trouble> {
        let text = read(&self.umvc2("src").join(format!("{file}.c")))?;
        match text.matches(DISC).count() {
            1 => Ok(text.replace(DISC, "#if 1")),
            blocks => Err(unusable(format!("{file}.c: {blocks} blocks"))),
        }
    }
}

/// The files with this ending in a folder, in order.
pub fn names(folder: &Path, ending: &str) -> Result<Vec<String>, Trouble> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).map_err(|_| missing(folder))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if Path::new(&name).extension().is_some_and(|other| other == ending) {
            names.push(name);
        }
    }
    names.sort_unstable();
    Ok(names)
}

/// The names of the C files in a folder, without their ending. They have the order of the whole names.
pub fn stems(folder: &Path) -> Result<Vec<String>, Trouble> {
    Ok(names(folder, "c")?.into_iter().map(|name| name[..name.len() - 2].to_owned()).collect())
}
