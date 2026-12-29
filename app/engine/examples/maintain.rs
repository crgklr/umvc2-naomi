//! Makes what the app is built with. toolchain/build.sh has to be done before. The steps:
//!
//! - `kit`: what comes with the app for compiling UMVC2 (build/kit/)
//! - `compile`: compiles UMVC2 with it (build/payload/compiled.bin)
//! - `app`: both, and what the app has of them (build/payload/payload.bin). This needs no ROM
//! - `make MVC2 CVS2 ROM`: the same, but the ROM is made first, and it has to be the one below: whatever the app makes later has to be that very file
//!
//! `rom MVC2 CVS2 ROM` is the last part of `make`.

use std::{env, error::Error, fs, path::Path, process::ExitCode, time::Instant};
use umvc2_naomi_engine::{
    Order,
    maintain::{
        self,
        kit::{self, Places},
    },
};

/// The version of UMVC2 in upstream/.
const VERSION: &str = "0.3.3";
/// The ROM that has to come out. After a change that is meant to make another one: test that one, then put its size and its SHA-256 here.
const SIZE: usize = 178_940_912;
const EXPECTED: &str = "3855009483b252b4735a8c4f2e4a0dc1b399d78e9914fd43e2957433afe65bce";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[&str]) -> Result<(), Box<dyn Error>> {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
    let out = top.join("build/payload");
    let places = Places { top, umvc2: env::var_os("UMVC2").map(Into::into) };
    let (step, rest) = arguments.split_first().ok_or("kit, compile, app, or make MVC2 CVS2 ROM")?;
    let start = Instant::now();
    let done = |what: &str| println!("{:5.1} s  {what}", start.elapsed().as_secs_f32());
    fs::create_dir_all(&out)?;
    if ["kit", "app", "make"].contains(step) {
        kit::make(&places).map_err(|failure| format!("{failure:?}"))?;
        done("the kit is made");
    }
    if ["compile", "app", "make"].contains(step) {
        let compiled = kit::compile(&places, VERSION).map_err(|trouble| format!("{trouble:?}"))?;
        fs::write(out.join("compiled.bin"), compiled)?;
        done("UMVC2 is compiled");
    }
    if ["rom", "make"].contains(step) {
        let [mvc2, cvs2, rom] = rest else { return Err("the two ROMs and the one to make are needed".into()) };
        let order = Order { mvc2: mvc2.into(), cvs2: cvs2.into(), out: rom.into(), updates: None };
        let compiled = fs::read(out.join("compiled.bin"))?;
        let (size, sum) = maintain::make(&order, &compiled).map_err(|failure| format!("{failure:?}"))?;
        done(&format!("the ROM is made. It has {size} bytes, and its SHA-256 is {}", hex(&sum)));
        if (size, &*hex(&sum)) != (SIZE, EXPECTED) {
            return Err(format!("It has to be another one: {EXPECTED}. See EXPECTED in {}", file!()).into());
        }
        done("It is the one it has to be");
    }
    if ["rom", "make", "app"].contains(step) {
        let sum = std::array::from_fn(|i| u8::from_str_radix(&EXPECTED[2 * i..2 * i + 2], 16).expect("it is a number"));
        fs::write(out.join("payload.bin"), maintain::payload(&fs::read(out.join("compiled.bin"))?, SIZE, &sum))?;
        done("The app can be built");
    }
    Ok(())
}

fn hex(sum: &[u8]) -> String {
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}
