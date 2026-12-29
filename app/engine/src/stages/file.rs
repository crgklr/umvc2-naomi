//! A stage's model file, as Sega's library reads it: the models' places, the models, and the list of the textures.

use super::drawn::{Corner, Group, Model, Origin, Piece, SEPARATE};
use crate::words::{add_f32, add_u32, pad, put, put_u32};
use std::collections::HashMap;

/// The game's place for a stage's models. What follows them is up to the ROM's makers: here the stage's code, then its textures.
pub const PLACE: u32 = 0x0D82_D000;

/// The file, and where the list of its textures is.
pub fn write(models: &[Model], textures: &[u8]) -> (Vec<u8>, usize) {
    let mut out = vec![0; 32 + 4 * models.len()];
    pad(&mut out, 32);
    let nothing = nothing(models);
    for (number, model) in models.iter().enumerate() {
        let here = PLACE + out.len() as u32;
        put_u32(&mut out, 32 + 4 * number, here);
        model.head.iter().for_each(|&word| add_u32(&mut out, word));
        let groups = if model.groups.is_empty() { nothing.as_slice() } else { &model.groups };
        groups.iter().for_each(|group| add_group(&mut out, group));
        out.extend([0; 8]); // the end of the model; the next begins at a multiple of 8
    }
    let list = out.len();
    out.extend(textures);
    out.extend([0; 16]);
    put_u32(&mut out, 0, PLACE + 32);
    put_u32(&mut out, 4, models.len() as u32);
    put_u32(&mut out, 8, PLACE + list as u32);
    (out, list)
}

/// Sega's library reads a model's first group without a look at whether there is one: a model with nothing left gets a speck far behind
/// the camera.
fn nothing(models: &[Model]) -> Option<Group> {
    let some = models.iter().find_map(|model| model.groups.first())?;
    let corner = |x: usize| Corner([(x as f32).to_bits(), 0, 1e6f32.to_bits(), 0, 0, 1f32.to_bits(), 0, 0]);
    let speck = Piece { word: some.pieces[0].word & !0x9b | 0x11, corners: (0..3).map(corner).collect() };
    Some(Group { origin: Origin::Capcom, head: some.head, pieces: vec![speck] })
}

/// One group: with a new sphere around it, and a corner that has been there before as a reference to it, but for the crowd's.
/// The lowest bit of a corner's first and last word says that all of it is here: Sega's drawing also walks a strip backward when it cuts it.
fn add_group(out: &mut Vec<u8>, group: &Group) {
    let at = out.len();
    group.head.iter().for_each(|&word| add_u32(out, word));
    let first = out.len();
    let mut known = HashMap::new();
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut before = None;
    for piece in &group.pieces {
        // 0x80: like the one before it, without a head of its own
        let word = piece.word & 0x7f;
        let like = before == Some(word) && word & SEPARATE == 0;
        before = Some(word);
        add_u32(out, if like { word | 0x80 } else { word });
        add_u32(out, if word & SEPARATE != 0 { piece.corners.len() / 3 } else { piece.corners.len() } as u32);
        for corner in &piece.corners {
            for (axis, along) in corner.place().into_iter().enumerate() {
                low[axis] = low[axis].min(along);
                high[axis] = high[axis].max(along);
            }
            let mut words = corner.0;
            words[0] |= 1;
            words[7] |= 1;
            match known.get(&words).filter(|_| group.origin != Origin::Crowd) {
                Some(&there) => {
                    let back = (there as i32 - (out.len() + 8) as i32) as u32;
                    add_u32(out, back.wrapping_add(0x6000_0000));
                    add_u32(out, back);
                }
                None => {
                    known.insert(words, out.len());
                    words.into_iter().for_each(|word| add_u32(out, word));
                }
            }
        }
    }
    let size = (out.len() - first) as u32;
    put_u32(out, at + 76, size);
    let (low, high) = (low.map(f64::from), high.map(f64::from));
    let across: [f64; 3] = std::array::from_fn(|axis| high[axis] - low[axis]);
    let around = across.iter().map(|side| side * side).sum::<f64>().sqrt() / 2.0 + 1.0;
    let mut sphere = Vec::with_capacity(16);
    (0..3).for_each(|axis| add_f32(&mut sphere, ((low[axis] + high[axis]) / 2.0) as f32));
    add_f32(&mut sphere, around as f32);
    put(out, at + 16, &sphere);
}
