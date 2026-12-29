//! The stages UMVC2 adds (docs/STAGES.md), from the Capcom vs. SNK 2 ROM and UMVC2's own source.
//!
//! Each becomes two files at the end of the ROM. The first is loaded where the game loads a stage's models: the models as UMVC2 draws them
//! (converters/stage_image.c runs its stage_fill_*.c on them once, here), then the stage's code, UMVC2's src/stg_*.c compiled for that very
//! place. The second is the textures, as Capcom packed them; the game unpacks them behind the first.

mod camera;
mod crowd;
mod drawn;
mod file;
mod reduce;
mod seen;
mod simplify;
mod strips;

use crate::{
    Failure, Part,
    converters::Converter,
    lz,
    payload::{self, Payload},
    rom::Rom,
    words::{add_u32, pad, put, put_u32, u32_at},
    work::Work,
};

pub struct Stage {
    name: &'static str,
    /// The ROM's file of its models. The next one is its textures.
    file: usize,
    /// How many bytes those unpack to.
    textures: usize,
    /// By how many pixels making it simpler may move anything.
    pixels: f32,
    /// The models that stand still at the stage's middle.
    still: &'static [usize],
    /// Those that also stand there, but take turns: they are only cut to the picture.
    cut: &'static [usize],
    /// It has Kinderdijk's plain grass.
    meadow: bool,
    /// How long it takes to make, beside the others.
    pub weight: f64,
}

/// By their numbers in UMVC2, from 1 on.
pub const STAGES: [Stage; 11] = {
    const fn stage(name: &'static str, file: usize) -> Stage {
        Stage { name, file, textures: 0x14_0000, pixels: 0.5, still: &[0], cut: &[], meadow: false, weight: 0.1 }
    }
    const STORM: [usize; 29] = [
        14, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 54, 55, 56, 57, 58, 59,
        60,
    ];
    [
        stage("Aomori", 171),
        stage("Shanghai", 173),
        Stage { pixels: 3.0, weight: 7.0, ..stage("Nairobi", 176) },
        Stage { pixels: 1.5, meadow: true, weight: 1.0, ..stage("Kinderdijk", 179) },
        Stage { weight: 2.0, ..stage("London", 181) },
        stage("Barentsburg", 184),
        stage("New York", 187),
        stage("Osaka", 189),
        Stage { textures: 0x13_8000, cut: &STORM, ..stage("Osaka Storm", 192) },
        Stage { textures: 0x13_0000, pixels: 1.5, still: &[0, 36, 37], weight: 6.0, ..stage("Burning City", 194) },
        Stage { textures: 0x8000, ..stage("Training Grid", 196) },
    ]
};
const AOMORI: usize = 1;
const LONDON: usize = 5;

/// Where the memory of a stage ends: the effects' models follow.
const END: usize = 0x0DA0_0000;
pub const PLACE: usize = file::PLACE as usize;

/// A stage without its code.
pub struct Models {
    data: Vec<u8>,
    /// Where the list of the textures is.
    textures: usize,
    /// What the stage's code asks for besides: where London's other look is, and Aomori's crowd.
    look: Option<usize>,
    crowd: Option<usize>,
}

/// `number` is from 1 on, `share` how much of all the work this is.
pub fn models(number: usize, payload: &Payload, cvs2: &Rom, share: f64, work: &Work) -> Result<Models, Failure> {
    let stage = &STAGES[number - 1];
    let _running = work.begin(Part::Stages, Some(stage.name.to_owned()));
    let source = cvs2.file(stage.file)?;
    let list = texture_list(&source);
    let share = if number == LONDON { share / 2.0 } else { share };
    let draw = |look: usize| {
        let mut output = payload.converters.run(Converter::StageImage, [number, look], &[("models", &source)], work)?;
        let (mut models, cards) = drawn::read(&output.take("drawn")?);
        reduce::reduce(stage, &mut models, share, work)?;
        reduce::divide(&mut models);
        Ok((models, cards))
    };

    let (mut models, cards) = draw(0)?;
    let order = (number == AOMORI).then(|| crowd::add(&mut models, &cards));
    let (mut data, textures) = file::write(&models, &list);
    let (mut look, mut crowd) = (None, None);
    if let Some(order) = order {
        crowd = Some(data.len());
        let table = crowd::table(&data, &order);
        data.extend(table);
    }
    if number == LONDON {
        // its other look: the words that differ
        let (other, _) = file::write(&draw(1)?.0, &list);
        if other.len() != data.len() {
            return Err(Failure::Broken("London's looks are not of one size".into()));
        }
        look = Some(data.len());
        for at in (0..other.len()).step_by(4).filter(|&at| u32_at(&other, at) != u32_at(&data, at)).collect::<Vec<_>>()
        {
            add_u32(&mut data, (PLACE + at) as u32);
            add_u32(&mut data, u32_at(&other, at));
        }
        data.extend([0; 8]);
    }
    Ok(Models { data, textures, look, crowd })
}

/// The list of a model file's textures, their places counted from the first one.
fn texture_list(source: &[u8]) -> Vec<u8> {
    // the addresses they have in that game
    const MODELS: u32 = 0x0CEA_0000;
    const TEXTURES: u32 = 0x0CC0_0000;
    let start = (u32_at(source, 8) - MODELS) as usize;
    let mut list = Vec::new();
    for texture in source[start..].as_chunks::<16>().0.iter().take_while(|texture| u32_at(*texture, 0) != 0) {
        let at = list.len();
        list.extend(texture);
        put_u32(&mut list, at + 8, u32_at(texture, 8) - TEXTURES);
    }
    list
}

/// A stage as it goes into the ROM.
pub struct Files {
    pub models: Vec<u8>,
    /// The number of the file with the textures in Capcom vs. SNK 2, and its size. It goes in as it is.
    pub textures: usize,
    pub size: usize,
    /// Where the game loads the textures, and where it unpacks them to.
    pub came: usize,
    pub place: usize,
}

/// The models with the code behind them, which knows the places of what it asks for, and the textures behind that.
pub fn files(number: usize, made: Models, code: &payload::Stage, cvs2: &Rom) -> Result<Files, Failure> {
    let stage = &STAGES[number - 1];
    let broken = |what: &str| Failure::Broken(format!("{}: {what}", stage.name));
    let Models { data: mut models, textures: mut list, look, crowd } = made;
    pad(&mut models, 32);
    let start = models.len();
    let (code, first) = code.code_for(start as u32);
    models.extend(code);
    pad(&mut models, 32);

    let textures = cvs2.file(stage.file + 1)?;
    let unpacked = lz::unpack(&textures);
    if 2 * unpacked.words.len() != stage.textures {
        return Err(broken("textures of another size"));
    }
    // they are read to the end of that memory and unpacked to the front, over themselves in the end
    let place = PLACE + models.len();
    let came = (END - textures.len()) & !31;
    if (place + stage.textures).max(place + unpacked.room + END - came) > END {
        return Err(broken("too much for the memory of a stage"));
    }
    while u32_at(&models, list) != 0 {
        let from_first = u32_at(&models, list + 8);
        put_u32(&mut models, list + 8, from_first + place as u32);
        list += 16;
    }
    let address = |extra: Option<usize>| extra.map_or(0, |at| (PLACE + at) as u32);
    for (i, word) in [(PLACE + start) as u32 + first, address(look), address(crowd)].into_iter().enumerate() {
        put(&mut models, 12 + 4 * i, &word.to_le_bytes());
    }
    Ok(Files { models, textures: stage.file + 1, size: textures.len(), came, place })
}
