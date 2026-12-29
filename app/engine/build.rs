//! Takes in what examples/maintain.rs and toolchain/build.sh have made: the payload, and what a newer UMVC2 is compiled with, packed.

use lzma_rust2::{FilterType, XzOptions, XzWriter};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

/// The files that src/payload.rs and src/kit.rs take in.
const TAKEN: [&str; 3] = ["payload.bin", "kit.xz", "programs.xz"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let out = PathBuf::from(set("OUT_DIR"));
    if env::var_os("CARGO_FEATURE_MAINTAIN").is_some() {
        // the one that makes them has none
        return TAKEN.iter().for_each(|name| fs::write(out.join(name), []).expect("OUT_DIR can be written"));
    }
    let build = Path::new("../../build");
    let (os, processor) = (set("CARGO_CFG_TARGET_OS"), set("CARGO_CFG_TARGET_ARCH"));
    let (system, filter) = match (&*os, &*processor) {
        ("linux", "x86_64") => ("linux", FilterType::BcjX86),
        ("windows", "x86_64") => ("windows", FilterType::BcjX86),
        ("macos", "x86_64") => ("macos-x86_64", FilterType::BcjX86),
        ("macos", "aarch64") => ("macos-arm64", FilterType::BcjArm64),
        _ => return println!("cargo::error=There is no compiler for the NAOMI that runs on {os} with {processor}."),
    };
    let (payload, kit, programs) =
        (build.join("payload/payload.bin"), build.join("kit"), build.join("compiler").join(system));
    let mut missing = false;
    for (path, how) in [
        (&payload, "examples/maintain.rs makes it"),
        (&kit, "examples/maintain.rs makes it"),
        (&programs, "toolchain/build.sh makes it"),
    ] {
        println!("cargo::rerun-if-changed={}", path.display());
        if !path.exists() {
            println!("cargo::error={} is missing: {how}. See docs/BUILDING.md.", path.display());
            missing = true;
        }
    }
    if missing {
        return;
    }
    fs::copy(payload, out.join(TAKEN[0])).expect("the payload can be copied");
    let mut files = Vec::new();
    list(&kit, "", &mut files);
    pack(&kit, &files, None, &out.join(TAKEN[1]));
    let ending = if os == "windows" { ".exe" } else { "" };
    let names = ["cc1", "as", "ld"].map(|name| format!("{name}{ending}"));
    pack(&programs, &names, Some(filter), &out.join(TAKEN[2]));
}

fn set(name: &str) -> String {
    env::var(name).expect("Cargo sets it")
}

/// All files of a folder and those in it, in the same order every time.
fn list(top: &Path, folder: &str, files: &mut Vec<String>) {
    let entries =
        fs::read_dir(top.join(folder)).expect("the folder can be read").map(|entry| entry.expect("it can be read"));
    let mut names: Vec<_> = entries.map(|entry| entry.file_name().into_string().expect("a plain name")).collect();
    names.sort();
    for name in names {
        let path = if folder.is_empty() { name } else { format!("{folder}/{name}") };
        if top.join(&path).is_dir() { list(top, &path, files) } else { files.push(path) }
    }
}

/// Each file is the length of its name, its name, its size, its bytes; the two numbers have 32 bits. All of it is one .xz.
fn pack(top: &Path, files: &[String], filter: Option<FilterType>, to: &Path) {
    let mut options = XzOptions::with_preset(9);
    if let Some(filter) = filter {
        options.prepend_pre_filter(filter, 0);
    }
    let mut out = XzWriter::new(Vec::new(), options).expect("a Vec can be written");
    for name in files {
        let data = fs::read(top.join(name)).unwrap_or_else(|error| panic!("{}: {error}", top.join(name).display()));
        for bytes in [name.as_bytes(), &data] {
            out.write_all(&(bytes.len() as u32).to_le_bytes()).expect("a Vec can be written");
            out.write_all(bytes).expect("a Vec can be written");
        }
    }
    fs::write(to, out.finish().expect("a Vec can be written")).expect("OUT_DIR can be written");
}
