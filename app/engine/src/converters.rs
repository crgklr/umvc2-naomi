//! UMVC2's converters (converters/), which make the games' data into what its own code expects. They are compiled for a small SH-4 that is in this
//! program (machine.rs), so they do the same on every computer and can reach nothing of it.

use crate::{
    Failure,
    machine::{self, Program},
    words::u32_at,
    work::Work,
};

/// By their names in C.
#[derive(Debug, Clone, Copy)]
pub enum Converter {
    FighterList,
    FighterImage,
    FighterSound,
    SelectArt,
    StageImage,
}

impl Converter {
    pub const ALL: [Self; 5] =
        [Self::FighterList, Self::FighterImage, Self::FighterSound, Self::SelectArt, Self::StageImage];

    pub fn symbol(self) -> &'static str {
        match self {
            Self::FighterList => "_fighter_list",
            Self::FighterImage => "_fighter_image",
            Self::FighterSound => "_fighter_sound",
            Self::SelectArt => "_select_art",
            Self::StageImage => "_stage_image",
        }
    }
}

pub struct Converters<'a> {
    starts: [u32; Converter::ALL.len()],
    program: Program<'a>,
}

impl<'a> Converters<'a> {
    /// The address of each one's first instruction, how many bytes of the program are instructions, and the program.
    pub fn read(part: &'a [u8]) -> Option<Self> {
        let head = 4 * Converter::ALL.len();
        let (code, data) = part.get(head + 4..)?.split_at_checked(u32_at(part, head) as usize)?;
        Some(Self { starts: std::array::from_fn(|i| u32_at(part, 4 * i)), program: Program { code, data } })
    }

    /// Runs one on these parts, and gives the parts it makes.
    pub fn run(
        &self,
        converter: Converter,
        numbers: [usize; 2],
        input: &[(&str, &[u8])],
        work: &Work,
    ) -> Result<Output, Failure> {
        let start = self.starts[converter as usize];
        let output = machine::run(self.program, start, numbers.map(|number| number as u32), input, work);
        output.map(Output).map_err(|failure| match failure {
            Failure::Broken(why) => Failure::Broken(format!("{} {numbers:?}: {why}", &converter.symbol()[1..])),
            other => other,
        })
    }
}

/// Parts with names.
pub struct Output(Vec<(String, Vec<u8>)>);

impl Output {
    pub fn take(&mut self, name: &str) -> Result<Vec<u8>, Failure> {
        let at = self.0.iter().position(|(other, _)| other == name);
        at.map(|at| self.0.swap_remove(at).1).ok_or_else(|| Failure::Broken(format!("{name} is missing")))
    }
}
