//! For whoever works on this program: makes what it is built with (build/kit/ and build/payload/).

pub mod kit;

use crate::{
    Failure, Order,
    make::{SIZE, run},
    output::Output,
    parts,
    payload::Payload,
    words::add_u32,
    work::Work,
};
use std::sync::atomic::AtomicBool;

/// Makes the ROM with what was compiled. Returns its size and its SHA-256.
pub fn make(order: &Order, compiled: &[u8]) -> Result<(usize, [u8; 32]), Failure> {
    let payload = Payload::read(compiled).ok_or_else(|| Failure::Broken("what was compiled is not whole".into()))?;
    let never = AtomicBool::new(false);
    run(order, Output::reserve(order, SIZE)?, &payload, &Work::new(&|_| {}, &never))
}

/// What the app is built with: what was compiled, and the ROM that has to come out of it.
pub fn payload(compiled: &[u8], size: usize, sum: &[u8; 32]) -> Vec<u8> {
    let mut rom = Vec::new();
    add_u32(&mut rom, size as u32);
    rom.extend(sum);
    [&parts::write(&[("rom", &rom)]), compiled].concat()
}
