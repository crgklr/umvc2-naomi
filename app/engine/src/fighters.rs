//! The fighters UMVC2 adds, out of the Capcom vs. SNK 2 ROM, and their pictures. Which they are is in the payload; what is made of them is made
//! by UMVC2's own code (converters/fighters.c), which knows the games' files under their names on the Dreamcast discs.

use crate::{
    Failure, Part,
    converters::Converter,
    lz,
    model_file::ModelFile,
    payload::Payload,
    rom::Rom,
    twiddled,
    words::{add_u32, bytes, halves, put_u32, u16_at, u32_at},
    work::Work,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fighter {
    /// Their number in UMVC2, from `FIRST` on.
    pub id: usize,
    /// What UMVC2's code calls them.
    pub key: String,
    pub name: String,
    /// Their number in Capcom vs. SNK 2.
    number: usize,
    /// Their files on that disc with their exact sizes, for the ROM's have something behind them: the drawings, the moves, the hits.
    files: [(String, usize); 3],
    faces: String,
    /// The number of their sound bank there, and how many sounds of the common one they bring with them.
    pub bank: usize,
    pub commons: usize,
}

/// The numbers UMVC2 has for added fighters. There are as many free places on the select screen.
pub const FIRST: usize = 59;
pub const PLACES: usize = 8;

/// Who there is, by their numbers.
const ROSTER: [(usize, &str); 4] = [(59, "kyosuke"), (61, "yun"), (63, "maki"), (65, "vega")];

impl Fighter {
    /// The list of them that UMVC2's code gives (converters/fighters.c), in the order of their numbers. `None` if one of them is something else
    /// than this program knows: every fighter of Capcom vs. SNK 2 has the same kinds of files there, and the arcade's code (board/) has these
    /// four fighters' places in the memory, on the select screen and among the files' numbers, and no more.
    pub fn list(text: &str) -> Option<Vec<Self>> {
        let fighters = text.lines().map(Self::read).collect::<Option<Vec<_>>>()?;
        fighters.iter().map(|who| (who.id, &*who.key)).eq(ROSTER).then_some(fighters)
    }

    fn read(line: &str) -> Option<Self> {
        let parts: Vec<_> = line.split('\t').collect();
        let &[id, key, name, pak, pak_size, tbl, tbl_size, hit, hit_size, faces, bank, commons] = parts.as_slice()
        else {
            return None;
        };
        let code = pak.strip_prefix("PL")?.strip_suffix("PAK.BIN")?;
        let file = |name: &str, what: &str, size: &str| {
            (name == format!("PL{code}{what}.BIN")).then_some((name.to_owned(), size.parse().ok()?))
        };
        let files = [file(pak, "PAK", pak_size)?, file(tbl, "_TBL", tbl_size)?, file(hit, "_HIT", hit_size)?];
        let id = id.parse().ok().filter(|id| (FIRST..FIRST + PLACES).contains(id))?;
        let bank = bank.strip_prefix("SND_PL")?.strip_suffix(".BIN")?;
        let number = |code: &str| usize::from_str_radix(code, 16).ok().filter(|number| *number < COUNT);
        (faces == format!("PL{code}_FAC.BIN")).then_some(Self {
            id,
            key: key.to_owned(),
            name: capitalized(name),
            number: number(code)?,
            files,
            faces: faces.to_owned(),
            bank: BANKS + number(bank)?,
            commons: commons.parse().ok()?,
        })
    }

    /// Which of the numbers for added fighters' files is theirs. The first four fighters have every other number of UMVC2's.
    pub fn place(&self) -> usize {
        (self.id - FIRST) / 2
    }
}

/// How many fighters there are in Capcom vs. SNK 2, and its files of the first one: the drawings, the faces, the sounds.
const COUNT: usize = 0x30;
const DRAWINGS: usize = 123;
const FACES: usize = 15;
const BANKS: usize = 321;

/// "MAKI" as "Maki".
fn capitalized(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for letter in name.chars() {
        let first = !out.ends_with(char::is_alphabetic);
        out.push(if first { letter.to_ascii_uppercase() } else { letter.to_ascii_lowercase() });
    }
    out
}

/// The first of the files' numbers in the new ROM, and of the pictures: four numbers for each fighter, of which three are used.
/// The game reads nothing under any of them (board/arcade_fighters.c).
const FILES: usize = 0x100;
const PICTURES: usize = 0x300;

/// The large picture's sides.
const PORTRAIT: usize = 256;
/// The room for the pictures of a fight, up to the next player's data.
const FIGHT_ROOM: usize = 0x8000;

/// The files of the game that all the fighters' pictures are made with.
pub struct Shared {
    /// The first picture of five fighters, whose letters UMVC2 takes for the new names in the life bars.
    letters: Vec<(String, Vec<u8>)>,
    /// The names on the select screen.
    names: Vec<u8>,
    /// The first texel of its globe.
    globe: [u8; 2],
}

impl Shared {
    pub fn read(mvc2: &Rom) -> Result<Self, Failure> {
        /// The numbers of the fighters' pictures, by fighter.
        const PICTURE_FILES: usize = 0x20_A174;
        const NAMES: (usize, std::ops::Range<usize>) = (0x08A, 0x1E_0000..0x2E_0000);
        const GLOBE: (usize, usize) = (0x329, 11);
        let letters = [0x17, 0x00, 0x22, 0x15, 0x0E].into_iter().map(|who: usize| {
            let at = PICTURE_FILES + 2 * who;
            let file = mvc2.file(usize::from(u16_at(&mvc2.read(at..at + 2)?, 0)))?;
            let first = &file[u32_at(&file, 0) as usize..u32_at(&file, 4) as usize];
            let mut out = Vec::with_capacity(12 + first.len());
            [12, 12 + first.len(), 12 + first.len()].iter().for_each(|&at| add_u32(&mut out, at as u32));
            out.extend(first);
            Ok((format!("PL{who:02X}_FAC.BIN"), out))
        });
        let letters = letters.collect::<Result<_, _>>()?;
        let names = lz::unpack(&mvc2.file(NAMES.0)?).words;
        let names = bytes(&names[NAMES.1.start / 2..NAMES.1.end / 2]);
        let at = ModelFile::read(&mvc2.file(GLOBE.0)?).texture_at(GLOBE.1);
        let texels = mvc2.file(GLOBE.0 + 1)?;
        Ok(Self { letters, names, globe: [texels[at], texels[at + 1]] })
    }
}

/// One fighter's files with their numbers in the new ROM. `index` is which one it is, `share` how much of all the work this is.
pub fn files(
    index: usize,
    payload: &Payload,
    cvs2: &Rom,
    shared: &Shared,
    share: f64,
    work: &Work,
) -> Result<Vec<(usize, Vec<u8>)>, Failure> {
    let fighter = &payload.fighters[index];
    let Fighter { name, number, files, .. } = fighter;
    let _running = work.begin(Part::Fighters, Some(name.clone()));
    let broken = |what: &str| Failure::Broken(format!("{name}: {what}"));
    let mut drawings = cvs2.file(DRAWINGS + number)?;
    if drawings.len() < files[0].1 {
        return Err(broken("the drawings are too short"));
    }
    drawings.truncate(files[0].1);
    let faces = cvs2.file(FACES + number)?;
    let packed = moves(cvs2, *number)?;
    let part = |at: usize, size: usize| {
        let start = u32_at(&packed, at) as usize;
        packed.get(start..start + size).ok_or_else(|| broken("the moves are too short"))
    };
    let (moves, hits) = (part(0, files[1].1)?, part(4, files[2].1)?);
    let input = [(&*files[0].0, &*drawings), (&*files[1].0, moves), (&*files[2].0, hits), (&*fighter.faces, &*faces)];
    let id = fighter.id;
    let place = fighter.place();

    let image = || {
        let mut made = payload.converters.run(Converter::FighterImage, [id, 0], &input[..3], work)?;
        Ok((FILES + place, made.take("image")?))
    };
    let mut art_input = input.to_vec();
    art_input.extend(shared.letters.iter().map(|(name, data)| (&**name, &**data)));
    art_input.extend([("names", &*shared.names), ("edge", &shared.globe)]);
    let pictures = || {
        let mut made = payload.converters.run(Converter::SelectArt, [id, 0], &art_input, work)?;
        let win = made.take("win")?;
        work.portrait(index, portrait(&win));
        work.advance(share / 2.0);
        let mut fight = vec![0; 12];
        for (i, name) in ["hud", "cut_in", "versus"].into_iter().enumerate() {
            let at = fight.len();
            put_u32(&mut fight, 4 * i, at as u32);
            fight.extend(lz::pack(&halves(&made.take(name)?)));
        }
        if fight.len() > FIGHT_ROOM {
            return Err(broken("the fight's pictures do not fit"));
        }
        let first = PICTURES + 4 * place;
        Ok([(first, fight), (first + 1, lz::pack(&halves(&win))), (first + 2, made.take("select")?)])
    };
    let (image, pictures) = rayon::join(image, pictures);
    let mut out = vec![image?];
    out.extend(pictures?);
    work.advance(share / 2.0);
    Ok(out)
}

/// The moves and the hits: they are packed, all fighters' in one block that begins with their places.
fn moves(cvs2: &Rom, number: usize) -> Result<Vec<u8>, Failure> {
    const BLOCK: usize = 0x24_0000;
    let block = cvs2.read(BLOCK..BLOCK + 0xD_0000)?;
    Ok(bytes(&lz::unpack(&block[u32_at(&block, 4 * number) as usize..]).words))
}

/// The ranking's picture as red, green, blue and opacity, 8 bits each. The game keeps its bottom row first.
fn portrait(texels: &[u8]) -> ((u32, u32), Vec<u8>) {
    let mut out = Vec::with_capacity(4 * PORTRAIT * PORTRAIT);
    for (y, x) in (0..PORTRAIT).rev().flat_map(|y| (0..PORTRAIT).map(move |x| (y, x))) {
        let at = 2 * twiddled::place(PORTRAIT, PORTRAIT, x, y);
        let texel = u16::from_le_bytes([texels[at], texels[at + 1]]);
        out.extend([8, 4, 0, 12].map(|bit| (texel >> bit & 15) as u8 * 17));
    }
    ((PORTRAIT as u32, PORTRAIT as u32), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAKI: &str =
        "63\tmaki\tMAKI\tPL24PAK.BIN\t817280\tPL24_TBL.BIN\t28168\tPL24_HIT.BIN\t26886\tPL24_FAC.BIN\tSND_PL24.BIN\t9";

    #[test]
    fn a_fighter_is_what_the_list_says() {
        let maki = Fighter::read(MAKI).unwrap();
        assert_eq!((maki.id, &*maki.name, maki.number, maki.bank, maki.commons), (63, "Maki", 0x24, 357, 9));
        for (was, now) in [("63", "58"), ("PL24PAK", "PL99PAK"), ("PL24_TBL", "PL25_TBL"), ("SND_PL24.BIN", "-")] {
            assert_eq!(Fighter::read(&MAKI.replace(was, now)), None, "{now}");
        }
        assert_eq!(capitalized("M. BISON"), "M. Bison");
    }

    #[test]
    fn there_is_room_for_these_four() {
        let list = |who: &[(usize, &str)]| {
            let line = |(id, key): &(usize, &str)| MAKI.replacen("63\tmaki", &format!("{id}\t{key}"), 1);
            Fighter::list(&who.iter().map(line).collect::<Vec<_>>().join("\n"))
        };
        assert_eq!(list(&ROSTER).unwrap().iter().map(Fighter::place).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!(list(&ROSTER[..3]), None);
        assert_eq!(list(&[&ROSTER[..], &[(66, "eagle")]].concat()), None);
        assert_eq!(list(&[(60, "kyosuke"), ROSTER[1], ROSTER[2], ROSTER[3]]), None);
    }
}
