//! UMVC2's ULTIMATE lettering, from its model of it (docs/design/ultimate.glb): the title's, and the badge of the fight. This is its
//! ports/port/tools/ultimate.py, which draws them when UMVC2 is built, with the numbers of its first and fourth view.

use super::{Trouble, unusable};
use crate::words::{add_f64, add_u32, u32_at};

/// The model's form is fixed: one mesh of triangles, each corner with a place and a color.
type Corner = ([f64; 3], [f64; 3]);

/// Samples along each side of a texel.
const FINE: usize = 4;
const FOCUS: f64 = 320.0;

struct View {
    place: [f64; 3],
    size: f64,
    /// Texels for each pixel.
    density: f64,
    width: usize,
    height: usize,
}

const TITLE: View = View { place: [-57.25, 79.5, 130.0], size: 18.35, density: 1.65, width: 512, height: 128 };
const BADGE: View = View { place: [0.0, 0.0, 160.0], size: 10.0, density: 2.0, width: 256, height: 64 };

/// The two parts of the payload: `lettering` and `badge` (payload.rs).
pub fn draw(model: &[u8]) -> Result<[Vec<u8>; 2], Trouble> {
    let corners = corners(model).ok_or_else(|| unusable("ultimate.glb is not as it was"))?;
    let mut lettering = Vec::new();
    let [x, y, distance] = TITLE.place;
    let unit = distance / (FOCUS * TITLE.density);
    let half = [TITLE.width as f64 * unit / 2.0, TITLE.height as f64 * unit / 2.0];
    [x, y, -distance, half[0], half[1]].iter().for_each(|&number| add_f64(&mut lettering, number));
    lettering.extend(TITLE.draw(&corners)?);
    Ok([lettering, BADGE.draw(&corners)?])
}

fn corners(model: &[u8]) -> Option<Vec<Corner>> {
    if !model.starts_with(b"glTF\x02\0\0\0") || model.len() < 28 || model.get(16..20)? != b"JSON" {
        return None;
    }
    let size = u32_at(model, 12) as usize;
    let scene = std::str::from_utf8(model.get(20..20 + size)?).ok()?;
    let bytes = model.get(28 + size..)?;
    let places = triples(scene, bytes, "POSITION")?;
    let colors = triples(scene, bytes, "COLOR_0")?;
    let whole = places.len() == colors.len() && places.len().is_multiple_of(3) && !places.is_empty();
    (whole && !scene.contains("\"indices\"")).then(|| places.into_iter().zip(colors).collect())
}

/// The three numbers of each corner under a name.
fn triples(scene: &str, bytes: &[u8], name: &str) -> Option<Vec<[f64; 3]>> {
    let scene: serde_json::Value = serde_json::from_str(scene).ok()?;
    let [mesh] = scene["meshes"].as_array()?.as_slice() else { return None };
    let [primitive] = mesh["primitives"].as_array()?.as_slice() else { return None };
    let number = |value: &serde_json::Value| value.as_u64().map(|number| number as usize);
    let list = &scene["accessors"][number(&primitive["attributes"][name])?];
    let view = &scene["bufferViews"][number(&list["bufferView"])?];
    let packed = view["byteStride"].is_null() || view["byteStride"] == 12;
    if list["componentType"] != 5126 || list["type"] != "VEC3" || !packed {
        return None;
    }
    let start = number(&view["byteOffset"]).unwrap_or(0) + number(&list["byteOffset"]).unwrap_or(0);
    let data = bytes.get(start..start + 12 * number(&list["count"])?)?;
    let single = |bytes: &[u8]| f64::from(f32::from_bits(u32_at(bytes, 0)));
    Some(data.as_chunks::<12>().0.iter().map(|b| [single(&b[..]), single(&b[4..]), single(&b[8..])]).collect())
}

/// A corner on the picture: its place in samples, how near it is, and its color.
type Point = ([f64; 3], [f64; 3]);

impl View {
    /// The width, the height and the texels.
    fn draw(&self, corners: &[Corner]) -> Result<Vec<u8>, Trouble> {
        let [x, y, distance] = self.place;
        let (width, height) = (self.width as f64, self.height as f64);
        let mut points = Vec::with_capacity(corners.len());
        for ([vx, vy, vz], color) in corners {
            let near = 1.0 / (distance - self.size * vz);
            let dx = FOCUS * ((x + self.size * vx) * near - x / distance);
            let dy = FOCUS * ((y + self.size * vy) * near - y / distance);
            let (u, v) = (width / 2.0 + dx * self.density, height / 2.0 - dy * self.density);
            if !((2.0..=width - 2.0).contains(&u) && (2.0..=height - 2.0).contains(&v)) {
                return Err(unusable("ULTIMATE is larger than its picture"));
            }
            points.push(([u * FINE as f64, v * FINE as f64, near], *color));
        }
        let texels = self.resolve(&self.raster(&points));
        let mut out = Vec::with_capacity(8 + 2 * texels.len());
        add_u32(&mut out, self.width as u32);
        add_u32(&mut out, self.height as u32);
        texels.iter().for_each(|texel| out.extend(texel.to_le_bytes()));
        Ok(out)
    }

    /// The color of the nearest face at each sample.
    fn raster(&self, points: &[Point]) -> Vec<Option<[f64; 3]>> {
        let (width, height) = (self.width * FINE, self.height * FINE);
        let mut depth = vec![0.0; width * height];
        let mut samples = vec![None; width * height];
        for triangle in points.as_chunks::<3>().0 {
            let [([ax, ay, az], a), ([bx, by, bz], b), ([cx, cy, cz], c)] = *triangle;
            let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
            if area.abs() < 1e-8 {
                continue;
            }
            let flat = a == b && b == c;
            let range = |a: f64, b: f64, c: f64| a.min(b).min(c) as usize..a.max(b).max(c).ceil() as usize;
            for y in range(ay, by, cy) {
                let dy = y as f64 + 0.5 - ay;
                for x in range(ax, bx, cx) {
                    let dx = x as f64 + 0.5 - ax;
                    let u = (dx * (cy - ay) - dy * (cx - ax)) / area;
                    let v = (dy * (bx - ax) - dx * (by - ay)) / area;
                    let t = 1.0 - u - v;
                    if u.min(v).min(t) < 0.0 {
                        continue;
                    }
                    let z = t * az + u * bz + v * cz;
                    let at = y * width + x;
                    if z > depth[at] {
                        depth[at] = z;
                        let mixed = |i: usize| (t * az * a[i] + u * bz * b[i] + v * cz * c[i]) / z;
                        samples[at] = Some(if flat { a } else { std::array::from_fn(mixed) });
                    }
                }
            }
        }
        samples
    }

    /// The texels, with 4 bits each for opacity, red, green and blue. Only covered samples count for the color, so that the empty border adds
    /// no black to the silver.
    fn resolve(&self, samples: &[Option<[f64; 3]>]) -> Vec<u16> {
        let (width, height) = (self.width, self.height);
        let mut sums = Vec::with_capacity(width * height);
        for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
            let rows = (0..FINE).map(|j| (y * FINE + j) * width * FINE + x * FINE);
            let covered: Vec<_> = rows.flat_map(|at| &samples[at..at + FINE]).flatten().collect();
            let sum = |i: usize| exact_sum(covered.iter().map(|color| color[i]));
            sums.push([covered.len() as f64, sum(0), sum(1), sum(2)]);
        }
        // a short filter, with most of its weight on the texel itself
        const WEIGHTS: [f64; 3] = [1.0, 5.0, 1.0];
        let all = (7.0 * FINE as f64).powi(2);
        let mut texels = vec![0; width * height];
        for (y, x) in (1..height - 1).flat_map(|y| (1..width - 1).map(move |x| (y, x))) {
            let mut sum = [0.0; 4];
            for (j, i) in (0..3).flat_map(|j| (0..3).map(move |i| (j, i))) {
                let near = &sums[(y + j - 1) * width + x + i - 1];
                sum.iter_mut().zip(near).for_each(|(sum, near)| *sum += WEIGHTS[i] * WEIGHTS[j] * near);
            }
            let [opacity, colors @ ..] = sum;
            if opacity == 0.0 {
                continue;
            }
            let mut texel = (15.0 * opacity / all).round_ties_even() as u16;
            // the steps between 16 levels are spread over neighbors, and the sky lifts the dark edges
            let spread = if (x + y) % 2 == 1 { 0.20 } else { -0.20 };
            for (color, light) in colors.into_iter().zip([10.0, 18.0, 28.0]) {
                let level = srgb(color / opacity) + light;
                texel = texel * 16 + ((level / 17.0 + spread).round_ties_even() as u16).min(15);
            }
            texels[y * width + x] = texel;
        }
        texels
    }
}

fn srgb(level: f64) -> f64 {
    255.0 * if level <= 0.003_130_8 { 12.92 * level } else { 1.055 * libm::pow(level, 1.0 / 2.4) - 0.055 }
}

/// A sum that keeps what each addition rounds off, as Python's does.
fn exact_sum(numbers: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut lost) = (0.0_f64, 0.0);
    for number in numbers {
        let next = sum + number;
        lost += if sum.abs() >= number.abs() { (sum - next) + number } else { (number - next) + sum };
        sum = next;
    }
    sum + lost
}
