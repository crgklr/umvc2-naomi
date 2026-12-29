//! build/kit/: what comes with the app for compiling a newer UMVC2, as folders. build.rs packs them.
//!
//! kit/ has what is the same on every system: board/ and converters/, of the decompilation that UMVC2 is based on the files that UMVC2 could
//! change, what those come to when they are compiled (base.txt), and GCC's own headers and libraries.

use crate::{
    Failure,
    compile::{self, Trouble},
    work::Work,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub struct Places {
    /// The project.
    pub top: PathBuf,
    /// UMVC2's source, in place of the one in upstream/.
    pub umvc2: Option<PathBuf>,
}

impl Places {
    fn umvc2(&self) -> PathBuf {
        self.umvc2.clone().unwrap_or_else(|| self.top.join("upstream/UMVC2"))
    }

    fn build(&self) -> PathBuf {
        self.top.join("build")
    }

    /// The compilers of this computer's system (toolchain/build.sh).
    fn programs(&self) -> PathBuf {
        self.build().join("compiler").join(system())
    }

    fn work(&self) -> PathBuf {
        self.build().join("compile")
    }
}

/// The name of the folder with the compilers for this system.
pub fn system() -> String {
    match std::env::consts::OS {
        "macos" => format!("macos-{}", if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" }),
        other => other.to_owned(),
    }
}

/// A folder for compiling, with UMVC2's files and ours.
fn begin(places: &Places) -> io::Result<PathBuf> {
    let folder = places.work();
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    copy(&places.umvc2(), &folder.join("umvc2"), &compile::is_needed)?;
    Ok(folder)
}

/// Copies the files whose paths in the folder are wanted.
fn copy(from: &Path, to: &Path, wanted: &dyn Fn(&str) -> bool) -> io::Result<()> {
    let mut folders = vec![String::new()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(from.join(&folder))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if folder.is_empty() { name } else { format!("{folder}/{name}") };
            if entry.file_type()?.is_dir() {
                folders.push(path);
            } else if wanted(&path) {
                let to = to.join(&path);
                fs::create_dir_all(to.parent().unwrap_or(&to))?;
                fs::copy(entry.path(), to)?;
            }
        }
    }
    Ok(())
}

/// Makes build/kit/. UMVC2's own source is needed for its lists of corrections.
pub fn make(places: &Places) -> Result<(), Failure> {
    fill(places).map_err(|trouble| match trouble {
        Trouble::Version(why) => Failure::Broken(why),
        Trouble::Failed(failure) => failure,
    })
}

fn fill(places: &Places) -> Result<(), Trouble> {
    let folder = begin(places)?;
    let kit = folder.join("kit");
    let base = places.top.join("upstream/mvc2-naomi-dc");
    let needed = |path: &str| {
        path == "symbols.txt" || path.rsplit_once('/').is_some_and(|(folder, _)| folder == "src" || folder == "include")
    };
    copy(&base, &kit.join("base"), &needed)?;
    copy(&places.top.join("board"), &kit.join("board"), &|_| true)?;
    copy(&places.top.join("converters"), &kit.join("converters"), &|_| true)?;
    // these are the same for all systems, and only made with Linux's
    copy(&places.build().join("compiler/linux"), &kit.join("gcc"), &|path| {
        path.ends_with(".a") || path.ends_with(".h")
    })?;

    let never = AtomicBool::new(false);
    let (known, files) = compile::known(&folder, &places.programs(), &Work::new(&|_| {}, &never))?;
    for (name, text) in known {
        fs::write(kit.join(name), text)?;
    }
    for name in fs::read_dir(kit.join("base/src"))? {
        let name = name?.file_name().to_string_lossy().into_owned();
        if !files.iter().any(|file| name.strip_suffix(".c") == Some(file)) {
            fs::remove_file(kit.join("base/src").join(name))?;
        }
    }
    let to = places.build().join("kit");
    if to.exists() {
        fs::remove_dir_all(&to)?;
    }
    fs::rename(&kit, &to)?;
    fs::remove_dir_all(folder)?;
    Ok(())
}

/// Compiles UMVC2 with build/kit/, and gives what a payload has of it. The addresses of the new code come to build/payload/new.nm.
pub fn compile(places: &Places, version: &str) -> Result<Vec<u8>, Trouble> {
    let folder = begin(places)?;
    copy(&places.build().join("kit"), &folder.join("kit"), &|_| true)?;
    let never = AtomicBool::new(false);
    let compiled = compile::compile(&folder, &places.programs(), version, 1.0, &Work::new(&|_| {}, &never))?;
    fs::create_dir_all(places.build().join("payload"))?;
    fs::copy(folder.join("new.nm"), places.build().join("payload/new.nm"))?;
    fs::remove_dir_all(folder)?;
    Ok(compiled)
}
