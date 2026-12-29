//! A small SH-4, the NAOMI's processor, on which UMVC2's converters run.
//!
//! They are C from the internet, written for 32-bit computers and for fixed places in memory. Here they are compiled for the NAOMI's processor
//! like the game's code, and run in a memory of their own: the same program with the same result on every computer, and nothing in it can reach
//! anything of the computer it runs on. All they can ask for is in `Machine::ask`.
//!
//! It has what GCC writes for a program without a system. What the converters never need stops them: other sizes and banks of the
//! floating-point registers, the global base register, and products and sums with one rounding.

use crate::{Failure, work::Work};
use std::collections::HashMap;

/// The memory, which is only taken from the computer where it is used: the program, what it asks for, and the stack down from the end.
const MEMORY: u32 = 0x0C00_0000;
const SIZE: usize = 0x0400_0000;
pub const PROGRAM: u32 = 0x0C01_0000;
/// UMVC2's own code wants a stage's models here (converters/stage_image.c), so everything of the program is before it.
pub const PROGRAM_END: u32 = 0x0CEA_0000;
const HEAP: u32 = 0x0D00_0000;
const HEAP_END: u32 = 0x0FF0_0000;
const STACK: u32 = 0x1000_0000 - 0x40;

/// After so many steps it is looked at whether something went wrong, or the work is to stop. That is a few milliseconds.
const STRETCH: usize = 1 << 20;
/// More than twenty times what any of them takes: it hangs.
const TOO_LONG: usize = 60_000;

/// A compiled program: its instructions, and its data that follows them in the memory.
#[derive(Clone, Copy)]
pub struct Program<'a> {
    pub code: &'a [u8],
    pub data: &'a [u8],
}

/// Runs the function there with these two numbers on these parts, and gives what it puts out.
pub fn run(
    program: Program,
    entry: u32,
    numbers: [u32; 2],
    input: &[(&str, &[u8])],
    work: &Work,
) -> Result<Vec<(String, Vec<u8>)>, Failure> {
    let mut machine = Machine::new(program, input);
    machine.r[4..6].copy_from_slice(&numbers);
    machine.run(entry, work)
}

/// An instruction, taken apart beforehand.
#[derive(Clone, Copy)]
struct Step {
    what: What,
    n: u8,
    m: u8,
    /// A number that is in it, or what it loads from between the instructions, or the number of the step it goes to.
    by: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum What {
    // those that go on elsewhere
    Bt,
    Bf,
    BtSlot,
    BfSlot,
    Bra,
    Bsr,
    Braf,
    Bsrf,
    Jmp,
    Jsr,
    Rts,
    Trap,
    End,
    Wrong,
    // the others
    Nop,
    Set,
    Mov,
    AddNumber,
    LoadB,
    LoadW,
    LoadL,
    LoadBUp,
    LoadWUp,
    LoadLUp,
    StoreB,
    StoreW,
    StoreL,
    StoreBDown,
    StoreWDown,
    StoreLDown,
    LoadBR0,
    LoadWR0,
    LoadLR0,
    StoreBR0,
    StoreWR0,
    StoreLR0,
    Add,
    AddC,
    AddV,
    Sub,
    SubC,
    SubV,
    Neg,
    NegC,
    Not,
    And,
    Or,
    Xor,
    Tst,
    AndNumber,
    OrNumber,
    XorNumber,
    TstNumber,
    CmpEq,
    CmpHs,
    CmpGe,
    CmpHi,
    CmpGt,
    CmpPl,
    CmpPz,
    CmpStr,
    CmpEqNumber,
    ClrT,
    SetT,
    MovT,
    Dt,
    Shl,
    Shr,
    Shll,
    Shlr,
    Shar,
    Rotl,
    Rotr,
    RotCl,
    RotCr,
    Shad,
    Shld,
    ExtUb,
    ExtUw,
    ExtSb,
    ExtSw,
    SwapB,
    SwapW,
    Xtrct,
    MulL,
    MulSw,
    MulUw,
    DMulS,
    DMulU,
    Div0u,
    Div0s,
    Div1,
    ClrMac,
    StsMach,
    StsMacl,
    StsPr,
    StsFpul,
    StsFpscr,
    LdsMach,
    LdsMacl,
    LdsPr,
    LdsFpul,
    LdsFpscr,
    PushMach,
    PushMacl,
    PushPr,
    PushFpul,
    PushFpscr,
    PopMach,
    PopMacl,
    PopPr,
    PopFpul,
    PopFpscr,
    FAdd,
    FSub,
    FMul,
    FDiv,
    FCmpEq,
    FCmpGt,
    FLoadR0,
    FStoreR0,
    FLoad,
    FLoadUp,
    FStore,
    FStoreDown,
    FMov,
    FSts,
    FLds,
    FLoat,
    FTrc,
    FNeg,
    FAbs,
    FSqrt,
    FZero,
    FOne,
    FCnvSd,
    FCnvDs,
}

/// The instruction at a place of the program. `at` is its address, `code` all of it from `PROGRAM` on.
fn step(code: &[u8], at: u32) -> Step {
    use What::*;
    let word = |at: u32| {
        let at = (at - PROGRAM) as usize;
        code.get(at..at + 2).map_or(0, |word| u16::from_le_bytes([word[0], word[1]]))
    };
    let w = word(at);
    let (n, m, low, byte) = ((w >> 8 & 15) as u8, (w >> 4 & 15) as u8, w & 15, w & 255);
    let signed = i32::from(byte as i8) as u32;
    let to = |address: u32| address.wrapping_sub(PROGRAM) / 2;
    let near = to(at.wrapping_add(4).wrapping_add(signed.wrapping_mul(2)));
    let far = to(at.wrapping_add(4).wrapping_add(((i32::from(w) << 20 >> 19) as u32) & !1));
    let between = (at & !3) + 4 + u32::from(byte) * 4;
    let (what, n, m, by) = match w >> 12 {
        0x0 => match (low, byte) {
            (_, 0x03) => (Bsrf, n, m, 0),
            (_, 0x23) => (Braf, n, m, 0),
            (4, _) => (StoreBR0, n, m, 0),
            (5, _) => (StoreWR0, n, m, 0),
            (6, _) => (StoreLR0, n, m, 0),
            (7, _) => (MulL, n, m, 0),
            (0xC, _) => (LoadBR0, n, m, 0),
            (0xD, _) => (LoadWR0, n, m, 0),
            (0xE, _) => (LoadLR0, n, m, 0),
            (_, 0x29) => (MovT, n, m, 0),
            (_, 0x0A) => (StsMach, n, m, 0),
            (_, 0x1A) => (StsMacl, n, m, 0),
            (_, 0x2A) => (StsPr, n, m, 0),
            (_, 0x5A) => (StsFpul, n, m, 0),
            (_, 0x6A) => (StsFpscr, n, m, 0),
            (_, 0x83) => (Nop, n, m, 0), // reads ahead, for speed
            _ => match w {
                0x0008 => (ClrT, n, m, 0),
                0x0018 => (SetT, n, m, 0),
                0x0028 => (ClrMac, n, m, 0),
                0x0009 => (Nop, n, m, 0),
                0x0019 => (Div0u, n, m, 0),
                0x000B => (Rts, n, m, 0),
                _ => (Wrong, n, m, 0),
            },
        },
        0x1 => (StoreL, n, m, u32::from(low) * 4),
        0x2 => {
            let all = [
                StoreB, StoreW, StoreL, Wrong, StoreBDown, StoreWDown, StoreLDown, Div0s, Tst, And, Xor, Or, CmpStr,
                Xtrct, MulUw, MulSw,
            ];
            (all[low as usize], n, m, 0)
        }
        0x3 => {
            let all =
                [CmpEq, Wrong, CmpHs, CmpGe, Div1, DMulU, CmpHi, CmpGt, Sub, Wrong, SubC, SubV, Add, DMulS, AddC, AddV];
            (all[low as usize], n, m, 0)
        }
        0x4 => match (low, byte) {
            (0xC, _) => (Shad, n, m, 0),
            (0xD, _) => (Shld, n, m, 0),
            (_, 0x00 | 0x20) => (Shll, n, m, 0),
            (_, 0x01) => (Shlr, n, m, 0),
            (_, 0x21) => (Shar, n, m, 0),
            (_, 0x04) => (Rotl, n, m, 0),
            (_, 0x05) => (Rotr, n, m, 0),
            (_, 0x24) => (RotCl, n, m, 0),
            (_, 0x25) => (RotCr, n, m, 0),
            (_, 0x08) => (Shl, n, m, 2),
            (_, 0x18) => (Shl, n, m, 8),
            (_, 0x28) => (Shl, n, m, 16),
            (_, 0x09) => (Shr, n, m, 2),
            (_, 0x19) => (Shr, n, m, 8),
            (_, 0x29) => (Shr, n, m, 16),
            (_, 0x10) => (Dt, n, m, 0),
            (_, 0x11) => (CmpPz, n, m, 0),
            (_, 0x15) => (CmpPl, n, m, 0),
            (_, 0x0B) => (Jsr, n, m, 0),
            (_, 0x2B) => (Jmp, n, m, 0),
            (_, 0x02) => (PushMach, n, m, 0),
            (_, 0x12) => (PushMacl, n, m, 0),
            (_, 0x22) => (PushPr, n, m, 0),
            (_, 0x52) => (PushFpul, n, m, 0),
            (_, 0x62) => (PushFpscr, n, m, 0),
            (_, 0x06) => (PopMach, n, m, 0),
            (_, 0x16) => (PopMacl, n, m, 0),
            (_, 0x26) => (PopPr, n, m, 0),
            (_, 0x56) => (PopFpul, n, m, 0),
            (_, 0x66) => (PopFpscr, n, m, 0),
            (_, 0x0A) => (LdsMach, n, m, 0),
            (_, 0x1A) => (LdsMacl, n, m, 0),
            (_, 0x2A) => (LdsPr, n, m, 0),
            (_, 0x5A) => (LdsFpul, n, m, 0),
            (_, 0x6A) => (LdsFpscr, n, m, 0),
            _ => (Wrong, n, m, 0),
        },
        0x5 => (LoadL, n, m, u32::from(low) * 4),
        0x6 => {
            let all = [
                LoadB, LoadW, LoadL, Mov, LoadBUp, LoadWUp, LoadLUp, Not, SwapB, SwapW, NegC, Neg, ExtUb, ExtUw, ExtSb,
                ExtSw,
            ];
            (all[low as usize], n, m, 0)
        }
        0x7 => (AddNumber, n, m, signed),
        0x8 => match n {
            0 => (StoreB, m, 0, u32::from(low)),
            1 => (StoreW, m, 0, u32::from(low) * 2),
            4 => (LoadB, 0, m, u32::from(low)),
            5 => (LoadW, 0, m, u32::from(low) * 2),
            8 => (CmpEqNumber, 0, m, signed),
            9 => (Bt, n, m, near),
            0xB => (Bf, n, m, near),
            0xD => (BtSlot, n, m, near),
            0xF => (BfSlot, n, m, near),
            _ => (Wrong, n, m, 0),
        },
        0x9 => (Set, n, m, i32::from(word(at + 4 + u32::from(byte) * 2) as i16) as u32),
        0xA => (Bra, n, m, far),
        0xB => (Bsr, n, m, far),
        0xC => match n {
            3 => (Trap, n, m, u32::from(byte)),
            7 => (Set, 0, m, between),
            8 => (TstNumber, 0, m, u32::from(byte)),
            9 => (AndNumber, 0, m, u32::from(byte)),
            0xA => (XorNumber, 0, m, u32::from(byte)),
            0xB => (OrNumber, 0, m, u32::from(byte)),
            _ => (Wrong, n, m, 0),
        },
        0xD => (Set, n, m, u32::from(word(between)) | u32::from(word(between + 2)) << 16),
        0xE => (Set, n, m, signed),
        _ => {
            let all = [
                FAdd, FSub, FMul, FDiv, FCmpEq, FCmpGt, FLoadR0, FStoreR0, FLoad, FLoadUp, FStore, FStoreDown, FMov,
                Wrong, Wrong, Wrong,
            ];
            let one = [
                FSts, FLds, FLoat, FTrc, FNeg, FAbs, FSqrt, Wrong, FZero, FOne, FCnvSd, FCnvDs, Wrong, Wrong, Wrong,
                Wrong,
            ];
            (if low == 0xD { one[m as usize] } else { all[low as usize] }, n, m, 0)
        }
    };
    Step { what, n, m, by }
}

struct Machine<'a> {
    memory: Vec<u8>,
    steps: Vec<Step>,
    r: [u32; 16],
    f: [u32; 16],
    pr: u32,
    /// The high half first.
    mac: [u32; 2],
    fpul: u32,
    fpscr: u32,
    t: bool,
    /// How a division stands.
    q: bool,
    minus: bool,
    /// What went wrong. It is looked at every `STRETCH`.
    wrong: Option<String>,
    said: String,
    heap: Heap,
    input: &'a [(&'a str, &'a [u8])],
    given: HashMap<String, (u32, u32)>,
    output: Vec<(String, Vec<u8>)>,
}

/// Whether the numbers with 64 bits are on. Two other bits would change what the registers are.
const DOUBLE: u32 = 1 << 19;
const OTHER: u32 = 3 << 20;

impl<'a> Machine<'a> {
    fn new(program: Program, input: &'a [(&'a str, &'a [u8])]) -> Self {
        let mut memory = vec![0; SIZE];
        let at = (PROGRAM - MEMORY) as usize;
        memory[at..at + program.code.len()].copy_from_slice(program.code);
        memory[at + program.code.len()..][..program.data.len()].copy_from_slice(program.data);
        let count = program.code.len() as u32 / 2;
        let mut steps: Vec<_> = (0..count).map(|number| step(program.code, PROGRAM + 2 * number)).collect();
        // where the function it starts with returns to
        steps.push(Step { what: What::End, n: 0, m: 0, by: 0 });
        let mut r = [0; 16];
        r[15] = STACK;
        Self {
            memory,
            steps,
            r,
            f: [0; 16],
            pr: PROGRAM + 2 * count,
            mac: [0; 2],
            fpul: 0,
            fpscr: 0,
            t: false,
            q: false,
            minus: false,
            wrong: None,
            said: String::new(),
            heap: Heap::default(),
            input,
            given: HashMap::new(),
            output: Vec::new(),
        }
    }

    fn run(mut self, entry: u32, work: &Work) -> Result<Vec<(String, Vec<u8>)>, Failure> {
        let mut now = (entry.wrapping_sub(PROGRAM) / 2) as usize;
        for _ in 0..TOO_LONG {
            work.check()?;
            let ended = self.stretch(&mut now);
            if let Some(wrong) = self.wrong {
                return Err(Failure::Broken(format!("{wrong}. {}", self.said).trim_end().to_owned()));
            }
            if ended {
                return Ok(self.output);
            }
        }
        Err(Failure::Broken("it does not come to an end".into()))
    }

    /// So many steps. Returns whether it is at the end.
    fn stretch(&mut self, now: &mut usize) -> bool {
        use What::*;
        // Behind a jump one more instruction is done before it.
        macro_rules! go {
            ($self:ident, $now:ident, $to:expr) => {{
                let to = $to;
                let Some(&slot) = $self.steps.get($now) else { break };
                $self.slot(slot);
                $now = to;
            }};
        }
        let mut at = *now;
        for _ in 0..STRETCH {
            let Some(&step) = self.steps.get(at) else { break };
            at += 1;
            match step.what {
                Bt if self.t => at = step.by as usize,
                Bf if !self.t => at = step.by as usize,
                Bt | Bf => {}
                BtSlot | BfSlot if self.t == (step.what == BtSlot) => go!(self, at, step.by as usize),
                BtSlot | BfSlot => {}
                Bra => go!(self, at, step.by as usize),
                Bsr => {
                    self.pr = address(at + 1);
                    go!(self, at, step.by as usize);
                }
                Braf => go!(self, at, number(address(at + 1).wrapping_add(self.r[step.n as usize]))),
                Bsrf => {
                    self.pr = address(at + 1);
                    go!(self, at, number(self.pr.wrapping_add(self.r[step.n as usize])));
                }
                Jmp => go!(self, at, number(self.r[step.n as usize])),
                Jsr => {
                    self.pr = address(at + 1);
                    go!(self, at, number(self.r[step.n as usize]));
                }
                Rts => go!(self, at, number(self.pr)),
                Trap => {
                    self.ask(step.by);
                    if self.wrong.is_some() {
                        return false;
                    }
                }
                End => return true,
                Wrong => {
                    self.fail(|| format!("no instruction at {:08X}", address(at - 1)));
                    return false;
                }
                _ => self.plain(step),
            }
        }
        if at >= self.steps.len() {
            self.fail(|| format!("it went to {:08X}", address(at)));
        }
        *now = at;
        false
    }

    #[inline(never)]
    fn slot(&mut self, step: Step) {
        self.plain(step);
    }

    #[inline(always)]
    #[allow(clippy::cognitive_complexity)]
    fn plain(&mut self, step: Step) {
        use What::*;
        let (n, m, by) = (step.n as usize & 15, step.m as usize & 15, step.by);
        match step.what {
            Nop => {}
            Set => self.r[n] = by,
            Mov => self.r[n] = self.r[m],
            AddNumber => self.r[n] = self.r[n].wrapping_add(by),
            LoadB => self.r[n] = self.byte(self.r[m].wrapping_add(by)),
            LoadW => self.r[n] = self.half(self.r[m].wrapping_add(by)),
            LoadL => self.r[n] = self.load(self.r[m].wrapping_add(by)),
            LoadBUp => (self.r[m], self.r[n]) = (self.r[m].wrapping_add(1), self.byte(self.r[m])),
            LoadWUp => (self.r[m], self.r[n]) = (self.r[m].wrapping_add(2), self.half(self.r[m])),
            LoadLUp => (self.r[m], self.r[n]) = (self.r[m].wrapping_add(4), self.load(self.r[m])),
            StoreB => self.store(self.r[n].wrapping_add(by), [self.r[m] as u8]),
            StoreW => self.store(self.r[n].wrapping_add(by), (self.r[m] as u16).to_le_bytes()),
            StoreL => self.store(self.r[n].wrapping_add(by), self.r[m].to_le_bytes()),
            StoreBDown => {
                let value = self.r[m] as u8;
                self.r[n] = self.r[n].wrapping_sub(1);
                self.store(self.r[n], [value]);
            }
            StoreWDown => {
                let value = self.r[m] as u16;
                self.r[n] = self.r[n].wrapping_sub(2);
                self.store(self.r[n], value.to_le_bytes());
            }
            StoreLDown => self.push(n, self.r[m]),
            LoadBR0 => self.r[n] = self.byte(self.r[m].wrapping_add(self.r[0])),
            LoadWR0 => self.r[n] = self.half(self.r[m].wrapping_add(self.r[0])),
            LoadLR0 => self.r[n] = self.load(self.r[m].wrapping_add(self.r[0])),
            StoreBR0 => self.store(self.r[n].wrapping_add(self.r[0]), [self.r[m] as u8]),
            StoreWR0 => self.store(self.r[n].wrapping_add(self.r[0]), (self.r[m] as u16).to_le_bytes()),
            StoreLR0 => self.store(self.r[n].wrapping_add(self.r[0]), self.r[m].to_le_bytes()),
            Add => self.r[n] = self.r[n].wrapping_add(self.r[m]),
            AddC => {
                let sum = u64::from(self.r[n]) + u64::from(self.r[m]) + u64::from(self.t);
                (self.r[n], self.t) = (sum as u32, sum >> 32 != 0);
            }
            AddV => {
                let (sum, over) = (self.r[n] as i32).overflowing_add(self.r[m] as i32);
                (self.r[n], self.t) = (sum as u32, over);
            }
            Sub => self.r[n] = self.r[n].wrapping_sub(self.r[m]),
            SubC => self.minus_with_borrow(n, self.r[n], self.r[m]),
            SubV => {
                let (left, over) = (self.r[n] as i32).overflowing_sub(self.r[m] as i32);
                (self.r[n], self.t) = (left as u32, over);
            }
            Neg => self.r[n] = self.r[m].wrapping_neg(),
            NegC => self.minus_with_borrow(n, 0, self.r[m]),
            Not => self.r[n] = !self.r[m],
            And => self.r[n] &= self.r[m],
            Or => self.r[n] |= self.r[m],
            Xor => self.r[n] ^= self.r[m],
            Tst => self.t = self.r[n] & self.r[m] == 0,
            AndNumber => self.r[0] &= by,
            OrNumber => self.r[0] |= by,
            XorNumber => self.r[0] ^= by,
            TstNumber => self.t = self.r[0] & by == 0,
            CmpEq => self.t = self.r[n] == self.r[m],
            CmpHs => self.t = self.r[n] >= self.r[m],
            CmpGe => self.t = self.r[n] as i32 >= self.r[m] as i32,
            CmpHi => self.t = self.r[n] > self.r[m],
            CmpGt => self.t = self.r[n] as i32 > self.r[m] as i32,
            CmpPl => self.t = self.r[n] as i32 > 0,
            CmpPz => self.t = self.r[n] as i32 >= 0,
            CmpStr => self.t = (self.r[n] ^ self.r[m]).to_le_bytes().contains(&0),
            CmpEqNumber => self.t = self.r[0] == by,
            ClrT => self.t = false,
            SetT => self.t = true,
            MovT => self.r[n] = u32::from(self.t),
            Dt => {
                self.r[n] = self.r[n].wrapping_sub(1);
                self.t = self.r[n] == 0;
            }
            Shl => self.r[n] <<= by,
            Shr => self.r[n] >>= by,
            Shll => (self.r[n], self.t) = (self.r[n] << 1, self.r[n] >> 31 != 0),
            Shlr => (self.r[n], self.t) = (self.r[n] >> 1, self.r[n] & 1 != 0),
            Shar => (self.r[n], self.t) = ((self.r[n] as i32 >> 1) as u32, self.r[n] & 1 != 0),
            Rotl => (self.r[n], self.t) = (self.r[n].rotate_left(1), self.r[n] >> 31 != 0),
            Rotr => (self.r[n], self.t) = (self.r[n].rotate_right(1), self.r[n] & 1 != 0),
            RotCl => (self.r[n], self.t) = (self.r[n] << 1 | u32::from(self.t), self.r[n] >> 31 != 0),
            RotCr => (self.r[n], self.t) = (self.r[n] >> 1 | u32::from(self.t) << 31, self.r[n] & 1 != 0),
            Shad => {
                let (value, by) = (self.r[n] as i32, self.r[m]);
                let right = || value >> (32 - (by & 31)).min(31);
                self.r[n] = if by as i32 >= 0 { value << (by & 31) } else { right() } as u32;
            }
            Shld => {
                let (value, by) = (self.r[n], self.r[m]);
                let right = || value.checked_shr(32 - (by & 31)).unwrap_or(0);
                self.r[n] = if by as i32 >= 0 { value << (by & 31) } else { right() };
            }
            ExtUb => self.r[n] = self.r[m] & 0xFF,
            ExtUw => self.r[n] = self.r[m] & 0xFFFF,
            ExtSb => self.r[n] = self.r[m] as i8 as u32,
            ExtSw => self.r[n] = self.r[m] as i16 as u32,
            SwapB => {
                let value = self.r[m];
                self.r[n] = value & 0xFFFF_0000 | value << 8 & 0xFF00 | value >> 8 & 0xFF;
            }
            SwapW => self.r[n] = self.r[m].rotate_left(16),
            Xtrct => self.r[n] = self.r[m] << 16 | self.r[n] >> 16,
            MulL => self.mac[1] = self.r[n].wrapping_mul(self.r[m]),
            MulSw => self.mac[1] = (i32::from(self.r[n] as i16) * i32::from(self.r[m] as i16)) as u32,
            MulUw => self.mac[1] = (self.r[n] & 0xFFFF) * (self.r[m] & 0xFFFF),
            DMulS => {
                let product = i64::from(self.r[n] as i32) * i64::from(self.r[m] as i32);
                self.mac = [(product >> 32) as u32, product as u32];
            }
            DMulU => {
                let product = u64::from(self.r[n]) * u64::from(self.r[m]);
                self.mac = [(product >> 32) as u32, product as u32];
            }
            Div0u => (self.q, self.minus, self.t) = (false, false, false),
            Div0s => {
                (self.q, self.minus) = (self.r[n] >> 31 != 0, self.r[m] >> 31 != 0);
                self.t = self.q != self.minus;
            }
            Div1 => {
                let (old, by) = (self.q, self.r[m]);
                let high = self.r[n] >> 31 != 0;
                let value = self.r[n] << 1 | u32::from(self.t);
                let (value, over) =
                    if old == self.minus { value.overflowing_sub(by) } else { value.overflowing_add(by) };
                self.r[n] = value;
                self.q = high ^ over ^ self.minus;
                self.t = self.q == self.minus;
            }
            ClrMac => self.mac = [0; 2],
            StsMach => self.r[n] = self.mac[0],
            StsMacl => self.r[n] = self.mac[1],
            StsPr => self.r[n] = self.pr,
            StsFpul => self.r[n] = self.fpul,
            StsFpscr => self.r[n] = self.fpscr,
            LdsMach => self.mac[0] = self.r[n],
            LdsMacl => self.mac[1] = self.r[n],
            LdsPr => self.pr = self.r[n],
            LdsFpul => self.fpul = self.r[n],
            LdsFpscr => self.set_fpscr(self.r[n]),
            PushMach => self.push(n, self.mac[0]),
            PushMacl => self.push(n, self.mac[1]),
            PushPr => self.push(n, self.pr),
            PushFpul => self.push(n, self.fpul),
            PushFpscr => self.push(n, self.fpscr),
            PopMach => self.mac[0] = self.pop(n),
            PopMacl => self.mac[1] = self.pop(n),
            PopPr => self.pr = self.pop(n),
            PopFpul => self.fpul = self.pop(n),
            PopFpscr => {
                let value = self.pop(n);
                self.set_fpscr(value);
            }
            FAdd => self.calculate(n, m, |a, b| a + b, |a, b| a + b),
            FSub => self.calculate(n, m, |a, b| a - b, |a, b| a - b),
            FMul => self.calculate(n, m, |a, b| a * b, |a, b| a * b),
            FDiv => self.calculate(n, m, |a, b| a / b, |a, b| a / b),
            FCmpEq if self.double() => self.t = self.f64(n) == self.f64(m),
            FCmpEq => self.t = self.f32(n) == self.f32(m),
            FCmpGt if self.double() => self.t = self.f64(n) > self.f64(m),
            FCmpGt => self.t = self.f32(n) > self.f32(m),
            FLoadR0 => self.f[n] = self.load(self.r[m].wrapping_add(self.r[0])),
            FStoreR0 => self.store(self.r[n].wrapping_add(self.r[0]), self.f[m].to_le_bytes()),
            FLoad => self.f[n] = self.load(self.r[m]),
            FLoadUp => self.f[n] = self.pop(m),
            FStore => self.store(self.r[n], self.f[m].to_le_bytes()),
            FStoreDown => self.push(n, self.f[m]),
            FMov => self.f[n] = self.f[m],
            FSts => self.f[n] = self.fpul,
            FLds => self.fpul = self.f[n],
            FLoat if self.double() => self.set_f64(n, f64::from(self.fpul as i32)),
            FLoat => self.f[n] = (self.fpul as i32 as f32).to_bits(),
            FTrc => {
                let value = if self.double() { self.f64(n) } else { f64::from(self.f32(n)) };
                self.fpul = if value.is_nan() { 1 << 31 } else { value as i32 as u32 };
            }
            FNeg => self.f[n] ^= 1 << 31,
            FAbs => self.f[n] &= !(1 << 31),
            FSqrt if self.double() => self.set_f64(n, self.f64(n).sqrt()),
            FSqrt => self.f[n] = self.f32(n).sqrt().to_bits(),
            FZero => self.f[n] = 0,
            FOne => self.f[n] = 1f32.to_bits(),
            FCnvSd => self.set_f64(n, f64::from(f32::from_bits(self.fpul))),
            FCnvDs => self.fpul = (self.f64(n) as f32).to_bits(),
            _ => self.fail(|| "a jump behind a jump".into()),
        }
    }

    fn minus_with_borrow(&mut self, n: usize, a: u32, b: u32) {
        let left = i64::from(a) - i64::from(b) - i64::from(self.t);
        (self.r[n], self.t) = (left as u32, left < 0);
    }

    fn double(&self) -> bool {
        self.fpscr & DOUBLE != 0
    }

    fn set_fpscr(&mut self, value: u32) {
        self.fpscr = value;
        if value & OTHER != 0 {
            self.fail(|| "another kind of floating-point registers".into());
        }
    }

    fn f32(&self, n: usize) -> f32 {
        f32::from_bits(self.f[n])
    }

    /// Two registers, the high half first.
    fn f64(&self, n: usize) -> f64 {
        f64::from_bits(u64::from(self.f[n & 14]) << 32 | u64::from(self.f[n | 1]))
    }

    fn set_f64(&mut self, n: usize, value: f64) {
        let bits = value.to_bits();
        (self.f[n & 14], self.f[n | 1]) = ((bits >> 32) as u32, bits as u32);
    }

    #[inline(always)]
    fn calculate(&mut self, n: usize, m: usize, short: impl Fn(f32, f32) -> f32, long: impl Fn(f64, f64) -> f64) {
        if self.double() {
            self.set_f64(n, long(self.f64(n), self.f64(m)));
        } else {
            self.f[n] = short(self.f32(n), self.f32(m)).to_bits();
        }
    }

    // ---- the memory

    #[cold]
    fn fail(&mut self, why: impl Fn() -> String) {
        self.wrong.get_or_insert_with(why);
    }

    fn get<const N: usize>(&mut self, address: u32) -> [u8; N] {
        let at = address.wrapping_sub(MEMORY) as usize;
        if let Some(bytes) = self.memory.get(at..at + N).and_then(|bytes| bytes.try_into().ok()) {
            return bytes;
        }
        self.fail(|| format!("it read at {address:08X}"));
        [0; N]
    }

    fn byte(&mut self, address: u32) -> u32 {
        self.get::<1>(address)[0] as i8 as u32
    }

    fn half(&mut self, address: u32) -> u32 {
        i16::from_le_bytes(self.get(address)) as u32
    }

    fn load(&mut self, address: u32) -> u32 {
        u32::from_le_bytes(self.get(address))
    }

    fn store<const N: usize>(&mut self, address: u32, bytes: [u8; N]) {
        let at = address.wrapping_sub(MEMORY) as usize;
        match self.memory.get_mut(at..at + N) {
            Some(place) => place.copy_from_slice(&bytes),
            None => self.fail(|| format!("it wrote at {address:08X}")),
        }
    }

    fn push(&mut self, n: usize, value: u32) {
        self.r[n] = self.r[n].wrapping_sub(4);
        self.store(self.r[n], value.to_le_bytes());
    }

    fn pop(&mut self, n: usize) -> u32 {
        let value = self.load(self.r[n]);
        self.r[n] = self.r[n].wrapping_add(4);
        value
    }

    /// A piece of the memory, or an empty one if it is not all there.
    fn piece(&mut self, address: u32, size: u32) -> &mut [u8] {
        let at = address.wrapping_sub(MEMORY) as usize;
        let end = at + size as usize;
        if size as usize > SIZE || end > self.memory.len() {
            self.fail(|| format!("a piece of {size} bytes at {address:08X}"));
            return &mut [];
        }
        &mut self.memory[at..end]
    }

    fn text(&mut self, address: u32) -> String {
        let size = self.length(address);
        String::from_utf8_lossy(self.piece(address, size)).into_owned()
    }

    fn length(&mut self, address: u32) -> u32 {
        let at = address.wrapping_sub(MEMORY) as usize;
        let size = self.memory.get(at..).and_then(|rest| rest.iter().position(|&byte| byte == 0));
        if size.is_none() {
            self.fail(|| format!("a text at {address:08X}"));
        }
        size.unwrap_or(0) as u32
    }

    /// What the converters can ask for (converters/host.s has the same numbers): with the values in r4 to r7, or fr4 and fr5, and the answer in
    /// r0, or fr0 and fr1.
    fn ask(&mut self, what: u32) {
        let [a, b, c] = [self.r[4], self.r[5], self.r[6]];
        match what {
            // const void *part_get( const char *name, size_t *size )
            0 => {
                let name = self.text(a);
                let input = self.input;
                let known = self.given.get(&name).copied();
                let given = known.or_else(|| {
                    let (_, data) = input.iter().find(|(other, _)| *other == name)?;
                    let at = self.heap.take(data.len() as u32);
                    self.piece(at, data.len() as u32).copy_from_slice(data);
                    self.given.insert(name, (at, data.len() as u32));
                    Some((at, data.len() as u32))
                });
                let (at, size) = given.unwrap_or_default();
                if at != 0 {
                    self.store(b, size.to_le_bytes());
                }
                self.r[0] = at;
            }
            // void part_put( const char *name, const void *data, size_t size )
            1 => {
                let part = (self.text(a), self.piece(b, c).to_vec());
                self.output.push(part);
            }
            // void die( const char *what, const char *name )
            2 => {
                let why = format!("{}: {}", self.text(b), self.text(a));
                self.fail(|| why.clone());
            }
            // void say( const char *text ), for what comes before that
            3 => self.said = self.text(a),
            // malloc, free, realloc; what malloc gives is zeroed too
            4 => self.r[0] = self.new_piece(a),
            5 => self.heap.give(a),
            6 => {
                let had = self.heap.room(a);
                if b > had || a == 0 {
                    let to = self.new_piece(b);
                    if to != 0 && a != 0 {
                        self.copy(to, a, had);
                        self.heap.give(a);
                    }
                    self.r[0] = to;
                } else {
                    self.r[0] = a;
                }
            }
            // memcpy and memmove
            7 => {
                self.copy(a, b, c);
                self.r[0] = a;
            }
            // memset
            8 => {
                self.piece(a, c).fill(b as u8);
                self.r[0] = a;
            }
            // memcmp
            9 => {
                let first = self.piece(a, c).to_vec();
                self.r[0] = (*first).cmp(self.piece(b, c)) as i32 as u32;
            }
            // strlen
            10 => self.r[0] = self.length(a),
            // floor, floorf, ldexp
            11 => self.set_f64(0, self.f64(4).floor()),
            // of numbers with 32 bits the second register of a pair has the first one
            12 => self.f[0] = self.f32(5).floor().to_bits(),
            13 => self.set_f64(0, libm::ldexp(self.f64(4), a as i32)),
            _ => self.fail(|| format!("it asks for {what}")),
        }
    }

    fn new_piece(&mut self, size: u32) -> u32 {
        let at = self.heap.take(size);
        if at != 0 {
            self.piece(at, size).fill(0);
        }
        at
    }

    fn copy(&mut self, to: u32, from: u32, size: u32) {
        if self.piece(to, size).len() == self.piece(from, size).len() {
            let from = from.wrapping_sub(MEMORY) as usize;
            let size = size as usize;
            if self.wrong.is_none() {
                self.memory.copy_within(from..from + size, to.wrapping_sub(MEMORY) as usize);
            }
        }
    }
}

/// The address behind so many steps.
fn address(step: usize) -> u32 {
    PROGRAM + 2 * step as u32
}

fn number(address: u32) -> usize {
    (address.wrapping_sub(PROGRAM) / 2) as usize
}

/// Pieces of memory, each as large as a power of two.
#[derive(Default)]
struct Heap {
    taken: u32,
    /// How large each piece in use is, as a power.
    pieces: HashMap<u32, u32>,
    free: HashMap<u32, Vec<u32>>,
}

impl Heap {
    /// 0 if there is not enough.
    fn take(&mut self, size: u32) -> u32 {
        let Some(room) = size.max(16).checked_next_power_of_two() else { return 0 };
        let power = room.ilog2();
        let at = match self.free.get_mut(&power).and_then(Vec::pop) {
            Some(at) => at,
            // a large one is not rounded up in what it takes of the end: nothing else would fit
            None if room <= HEAP_END - HEAP - self.taken => {
                self.taken += room;
                HEAP + self.taken - room
            }
            None => return 0,
        };
        self.pieces.insert(at, power);
        at
    }

    fn give(&mut self, at: u32) {
        if let Some(power) = self.pieces.remove(&at) {
            self.free.entry(power).or_default().push(at);
        }
    }

    fn room(&self, at: u32) -> u32 {
        self.pieces.get(&at).map_or(0, |power| 1 << power)
    }
}
