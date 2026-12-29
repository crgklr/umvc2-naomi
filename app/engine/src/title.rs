//! UMVC2's pictures in the arcade ROM: the title's red water and logo, the ULTIMATE lettering above MARVEL, and the badge under the fight's
//! clock.
//!
//! UMVC2 recolors while it draws (ports/port/render/rd.c: the marks of host_red_obj and host_red_logo) and draws the lettering itself
//! (ports/port/sdl/ultimate.c). The board has neither, so the title's own files are changed instead, with the same formulas:
//!   - the texels each marked model uses are recolored in the texture file, in place
//!   - the lettering becomes a second part of the MARVEL model, so that it moves, fades and brightens with it as in UMVC2. The model file
//!     grows and moves to the end of the ROM; in memory nothing follows it for 700 KB
//!   - the badge is two more models of the fight's own file, the shadow and the lettering, which board/arcade_badge.c draws. That file has
//!     2.7 KB to grow in, so the badge's texture is kept after the title's

mod recolor;

use crate::{
    Failure,
    model_file::{HEAD, ModelFile},
    payload::{Lettering, Payload, Picture},
    rom::Rom,
    twiddled::twiddle,
    words::{add_f32, add_u32, f32_at, pad, put, put_u32, u32_at},
};

/// A model file (its texture file is the next one), and which of its models UMVC2 marks: the logo's, and the water's.
struct Marked {
    file: usize,
    logo: &'static [usize],
    water: &'static [usize],
}

/// Where the title's models are in memory, and where the memory for them ends; its textures; the same for the fight's models.
const TITLE: u32 = 0x0DA2_8000;
const TITLE_END: u32 = 0x0DB0_0000;
const TITLE_TEXTURES: u32 = 0x0D3C_E000;
const FIGHT: u32 = 0x0D08_2000;
const FIGHT_END: u32 = 0x0D09_9000;

const TITLE_FILE: usize = 0x333;
const FIGHT_FILE: usize = 0x327;
const MARKED: [Marked; 3] = [
    // The title: at03_ef0 (1, 3, 30, 31; not CAPCOM's, 2), at03_ef4 (0, 32, 33) and at03_ef8 (0); at03_ef1 (5), at03_ef5 (7), at03_ef7 (9).
    // 6 and 8 are 5 and 7 as they stand still.
    Marked { file: TITLE_FILE, logo: &[0, 1, 3, 30, 31, 32, 33], water: &[5, 6, 7, 8, 9] },
    // the staff roll: its own file with the same water
    Marked { file: 0x32F, logo: &[], water: &[5, 6, 7, 8, 9] },
    // the opening: at02_scene.c's ball of water it bursts into
    Marked { file: 0x335, logo: &[], water: &[45] },
];

/// The title's models: the logo's MARVEL, and one of its small white marks, whose way of drawing the new pictures have.
const MARVEL: usize = 1;
const MARK: usize = 30;
/// One of the fight's models that stand on the screen: the badge's have its first words.
const SCREEN: usize = 61;

/// A texture's form: 4 bits each for opacity, red, green and blue, in the twiddled order, wider than high.
const PICTURE: u32 = 0x0D << 8 | 2;

/// What is written over a texture file: its number, and its new bytes. One after the other, because they are large.
pub fn textures(mvc2: &Rom) -> impl Iterator<Item = Result<(usize, Vec<u8>), Failure>> {
    MARKED.iter().map(|marked| {
        let (models, texels) = (mvc2.file(marked.file)?, mvc2.file(marked.file + 1)?);
        let texels = recolor::red(&ModelFile::read(&models), texels, marked.logo, marked.water);
        Ok((marked.file + 1, texels.ok_or_else(|| broken("the title's textures are not as they should be"))?))
    })
}

fn broken(what: &str) -> Failure {
    Failure::Broken(what.to_owned())
}

/// The two model files that grow, with their numbers.
pub fn models(mvc2: &Rom, payload: &Payload) -> Result<[(usize, Vec<u8>); 2], Failure> {
    let title = mvc2.file(TITLE_FILE)?;
    let title = ModelFile::read(&title);
    let mark = title.groups(MARK).next().ok_or_else(|| broken("the title's mark is missing"))?;
    let mark = &title.data[mark..mark + HEAD + 8];
    let (title, badge_at) = with_lettering(&title, mark, &payload.lettering, &payload.badge);
    if TITLE as usize + title.len() > TITLE_END as usize {
        return Err(broken("the title's models are too big"));
    }
    let fight = with_badge(&ModelFile::read(&mvc2.file(FIGHT_FILE)?), mark, &payload.badge, badge_at);
    if FIGHT as usize + fight.len() > FIGHT_END as usize {
        return Err(broken("the badge does not fit the fight's models"));
    }
    Ok([(TITLE_FILE, title), (FIGHT_FILE, fight)])
}

/// A group of one rectangle that faces the screen, with a picture on all of it. `mark` is the start of the group it is like.
fn rectangle(mark: &[u8], texture: usize, picture: &Picture, [x, y, z]: [f64; 3], [wide, high]: [f64; 2]) -> Vec<u8> {
    let size = |side: usize| side.ilog2() - 3;
    let mut group = mark.to_vec();
    put_u32(&mut group, 8, u32_at(mark, 8) & !0x3F | size(picture.width) << 3 | size(picture.height));
    put(&mut group, 16, &sphere([x, y, z], radius(&[wide, high])));
    put_u32(&mut group, 32, texture as u32);
    for (right, up) in [(1.0, -1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let at = group.len();
        let corner = [x + right * wide, y + up * high, z, 0.0, 0.0, 1.0, (right + 1.0) / 2.0, (1.0 - up) / 2.0];
        corner.iter().for_each(|&number| add_f32(&mut group, number as f32));
        group[at] |= 1; // the mark of a whole corner
    }
    let rest = (group.len() - HEAD) as u32;
    put_u32(&mut group, HEAD - 4, rest);
    group
}

fn radius(sides: &[f64]) -> f64 {
    sides.iter().map(|side| side * side).sum::<f64>().sqrt()
}

fn sphere(middle: [f64; 3], radius: f64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    middle.into_iter().chain([radius]).for_each(|number| add_f32(&mut out, number as f32));
    out
}

fn texture(picture: &Picture, address: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    [(picture.height << 16 | picture.width) as u32, PICTURE, address, 0]
        .iter()
        .for_each(|&word| add_u32(&mut out, word));
    out
}

/// The title's models with the lettering as a second part of MARVEL, and behind them its texture and the badge's. Also where in memory the
/// badge's is.
fn with_lettering(models: &ModelFile, mark: &[u8], lettering: &Lettering, badge: &Picture) -> (Vec<u8>, u32) {
    let picture = &lettering.picture;
    let start = models.at(MARVEL);
    let end = models.groups(MARVEL).last().map_or(start, |last| models.end(last));
    let mut marvel = models.data[start..end].to_vec();
    // its own sphere has to hold the new part
    let middle = [8, 12, 16].map(|at| f64::from(f32_at(&marvel, at)));
    let away: [f64; 3] = std::array::from_fn(|axis| lettering.place[axis] - middle[axis]);
    let needed = radius(&away) + radius(&lettering.half);
    let whole = f64::from(f32_at(&marvel, 20)).max(needed);
    put(&mut marvel, 20, &(whole as f32).to_le_bytes());
    marvel.extend(rectangle(mark, models.textures.len(), picture, lettering.place, lettering.half));
    marvel.extend([0; 8]);

    let mut out = models.data.to_vec();
    pad(&mut out, 32);
    let place = models.base + out.len() as u32;
    put_u32(&mut out, models.models + 4 * MARVEL, place);
    out.extend(marvel);
    pad(&mut out, 32);
    let list = models.base + out.len() as u32;
    put_u32(&mut out, 8, list);
    out.extend(models.texture_list());
    let texels = (out.len() + 48).next_multiple_of(32);
    // the game finds a texture by how far its address is from the textures' place, so this one is far behind them
    out.extend(texture(picture, models.textures[0].address - TITLE_TEXTURES + TITLE + texels as u32));
    out.resize(texels, 0);
    out.extend(twiddle(picture.width, picture.height, &picture.texels));
    pad(&mut out, 32);
    let badge_at = TITLE + out.len() as u32;
    out.extend(twiddle(badge.width, badge.height, &badge.texels));
    (out, badge_at)
}

/// The fight's models with the badge's shadow and lettering as the last two: UMVC2's rectangle in host_ultimate_fight_draw, 96 x 24 pixels
/// around (320, 81), the shadow 2 lower and half a unit behind. This camera is 90 degrees wide, so at depth z a pixel is z / 320.
fn with_badge(models: &ModelFile, mark: &[u8], badge: &Picture, badge_at: u32) -> Vec<u8> {
    let mut out = models.data.to_vec();
    let mut places: Vec<_> = (0..models.count).map(|number| models.address(number)).collect();
    for (z, y) in [(130.5, 83.0), (130.0, 81.0)] {
        let pixel = z / 320.0;
        let half = [48.0 * pixel, 12.0 * pixel];
        let middle = [0.0, (240.0 - y) * pixel, -z];
        pad(&mut out, 8);
        places.push(models.base + out.len() as u32);
        out.extend(&models.data[models.at(SCREEN)..][..8]);
        out.extend(sphere(middle, radius(&half)));
        out.extend(rectangle(mark, models.textures.len(), badge, middle, half));
        out.extend([0; 8]);
    }
    pad(&mut out, 8);
    let list = models.base + out.len() as u32;
    places.iter().for_each(|&place| add_u32(&mut out, place));
    pad(&mut out, 8);
    let textures = models.base + out.len() as u32;
    out.extend(models.texture_list());
    out.extend(texture(badge, badge_at));
    out.extend([0; 16]);
    [list, places.len() as u32, textures].iter().enumerate().for_each(|(i, &word)| put_u32(&mut out, 4 * i, word));
    out
}
