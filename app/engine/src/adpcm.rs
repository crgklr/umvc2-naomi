//! The 4-bit sound of the NAOMI's sound processor: each code moves the value by some eighths of a step, and changes the step.

/// Eighths of the step, by the code's lower three bits. The highest one is the sign.
pub const SCALE: [i32; 8] = [1, 3, 5, 7, 9, 11, 13, 15];
/// What the step becomes, in 256ths, between its smallest and its largest.
const STEP: [i32; 8] = [230, 230, 230, 230, 307, 409, 512, 614];
pub const SMALLEST: i32 = 127;
const LARGEST: i32 = 24576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decoder {
    pub at: i32,
    pub step: i32,
}

impl Decoder {
    /// As it is before the first sample.
    pub const START: Self = Self { at: 0, step: SMALLEST };

    /// After one more code.
    pub fn after(self, code: u8) -> Self {
        let size = usize::from(code & 7);
        let by = ((self.step * SCALE[size]) >> 3).min(32767);
        let at = if code & 8 != 0 { self.at - by } else { self.at + by };
        Self { at: at.clamp(-32768, 32767), step: ((self.step * STEP[size]) >> 8).clamp(SMALLEST, LARGEST) }
    }

    /// Two codes are in a byte, the lower half first.
    pub fn run(self, data: &[u8]) -> Self {
        data.iter().fold(self, |decoder, byte| decoder.after(byte & 15).after(byte >> 4))
    }
}
