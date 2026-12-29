//! The colors of UMVC2's title in the game's own textures.

use crate::{
    model_file::ModelFile,
    twiddled,
    words::{put, u16_at},
};
use std::collections::HashMap;

/// A texture's colors, 5, 6 and 5 bits for red, green and blue, and the orders of its texels: one picture, or the smaller ones before it.
const RGB565: u32 = 1;
const WITH_SMALLER: u32 = 2;

type Triangle = [[f32; 2]; 3];
type Color = [f64; 3];

/// A file of textures with the texels red that these models use. `None` if they are not as they should be.
pub fn red(models: &ModelFile, texels: Vec<u8>, logo: &[usize], water: &[usize]) -> Option<Vec<u8>> {
    let mut out = texels.clone();
    let others: Vec<_> = (0..models.count).filter(|model| !logo.contains(model) && !water.contains(model)).collect();
    for (number, texture) in models.textures.iter().enumerate() {
        let used = |by: &[usize]| -> Vec<Triangle> {
            let groups = by.iter().flat_map(|&model| models.groups(model));
            let with = groups.filter(|&group| models.textured(group) && models.texture_of(group) == number);
            with.flat_map(|group| models.triangles(group)).collect()
        };
        let marked = [(red_logo as fn(Color) -> Color, used(logo)), (red_water, used(water))];
        if marked.iter().all(|(_, triangles)| triangles.is_empty()) {
            continue;
        }
        if texture.form & 0xff != RGB565 {
            // the logo's shadow and the marks' white: nothing blue
            if !marked[1].1.is_empty() {
                return None;
            }
            continue;
        }
        let (width, height) = (texture.width, texture.height);
        let start = models.texture_at(number);
        let others = used(&others);
        let keep = (!others.is_empty()).then(|| covered(width, height, &others));
        for (color, triangles) in marked.iter().filter(|(_, triangles)| !triangles.is_empty()) {
            let mut known = HashMap::new();
            let mut change = |at: usize| {
                let texel = u16_at(&texels, at);
                let new = *known.entry(texel).or_insert_with(|| recolored(texel, color));
                put(&mut out, at, &new.to_le_bytes());
            };
            if texture.form >> 8 == WITH_SMALLER {
                if keep.is_some() {
                    return None;
                }
                // from 1 x 1 up, after three texels; the whole of every one
                let sizes = std::iter::successors(Some(1), |size| Some(2 * size)).take_while(|&size| size <= width);
                let all: usize = sizes.map(|size| size * size).sum();
                (3..3 + all).for_each(|texel| change(start + 2 * texel));
                continue;
            }
            // all of one that only they use: the glow slides over it
            let hit = keep.as_ref().map(|_| covered(width, height, triangles));
            for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
                let is = |covered: &Option<Vec<bool>>, or: bool| {
                    covered.as_ref().map_or(or, |covered| covered[y * width + x])
                };
                if is(&hit, true) && !is(&keep, false) {
                    change(start + 2 * twiddled::place(width, height, x, y));
                }
            }
        }
    }
    Some(out)
}

/// The texels these triangles take colors from, with one more all around for the filter.
fn covered(width: usize, height: usize, triangles: &[Triangle]) -> Vec<bool> {
    // from a float to a row or a column, but not past an edge
    let from = |at: f64| (at as i64 - 1).max(0) as usize;
    let to = |at: f64, size: usize| (at as i64 + 2).clamp(0, size as i64) as usize;
    let mut hit = vec![false; width * height];
    for triangle in triangles {
        let corners = triangle.map(|[u, v]| (f64::from(u) * width as f64, f64::from(v) * height as f64));
        let (top, bottom) = range(corners.iter().map(|corner| corner.1));
        for y in from(top)..to(bottom, height) {
            // how wide the triangle is within the rows y - 1 to y + 2
            let (above, below) = (y as f64 - 1.0, y as f64 + 2.0);
            let mut across = Vec::with_capacity(12);
            for side in 0..3 {
                let ((ax, ay), (bx, by)) = (corners[side], corners[(side + 1) % 3]);
                let (low, high) = (ay.min(by), ay.max(by));
                for cut in [low.max(above), high.min(below)].into_iter().filter(|cut| (low..=high).contains(cut)) {
                    if ay == by {
                        across.extend([ax, bx]);
                    } else {
                        across.push(ax + (bx - ax) * (cut - ay) / (by - ay));
                    }
                }
            }
            let (left, right) = range(across.into_iter());
            if left <= right {
                let row = &mut hit[y * width..][..width];
                (from(left)..to(right, width)).for_each(|x| row[x] = true);
            }
        }
    }
    hit
}

fn range(numbers: impl Iterator<Item = f64>) -> (f64, f64) {
    numbers.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), number| (low.min(number), high.max(number)))
}

fn recolored(texel: u16, color: &fn(Color) -> Color) -> u16 {
    let texel = u32::from(texel);
    let part = |bits: u32, most: u32| f64::from((texel >> bits & most) * 255 / most) / 255.0;
    let new = color([part(11, 31), part(5, 63), part(0, 31)]);
    let [red, green, blue] = new.map(|part| (255.0 * part.clamp(0.0, 1.0) + 0.5) as u32);
    let short = |part: u32, most: u32| (part * most + 127) / 255;
    (short(red, 31) << 11 | short(green, 63) << 5 | short(blue, 31)) as u16
}

fn red_water([_, green, blue]: Color) -> Color {
    let lit = (0.4 * blue + 0.6 * green).clamp(0.0, 1.0);
    [libm::pow(lit, 1.3), 0.01 + 0.22 * libm::pow(lit, 6.0), 0.015 + 0.17 * libm::pow(lit, 5.0)]
}

fn red_logo([red, green, blue]: Color) -> Color {
    let how_blue = ((blue - red.max(green * 0.9) - 0.04) / 0.25).clamp(0.0, 1.0);
    [red + how_blue * (blue - red), green + how_blue * (0.45 * green - green), blue + how_blue * (red - blue)]
}
