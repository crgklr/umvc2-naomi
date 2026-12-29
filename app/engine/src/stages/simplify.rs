//! Makes a stage's fixed geometry small enough for the arcade: corners are taken out as long as nothing in the picture moves by more than
//! so many pixels of 640 x 480 (a texture's shift and a color's change count too).

use super::camera;
use crate::{Failure, work::Work};
use std::collections::HashMap;

const EYE_Z: f32 = camera::EYE_Z as f32;
const FOCAL: f32 = 320.0 / camera::SIDE as f32;
/// A corner between more triangles than this stays.
const CROWDED: usize = 128;
/// The cost of what cannot be done.
const NEVER: f32 = 1e9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub place: [f32; 3],
    pub texture: [f32; 2],
    pub color: u32,
}

/// A triangle with its material, a number: only what has the same one is joined.
#[derive(Debug, Clone, Copy)]
pub struct Face {
    pub material: usize,
    pub see_through: bool,
    /// A plain piece of texture, whose shift nobody sees.
    pub plain: bool,
    pub corners: [Point; 3],
}

/// The faces that are left, in their order.
pub fn simplify(faces: &[Face], pixels: f32, work: &Work) -> Result<Vec<Face>, Failure> {
    let mut mesh = Mesh::new(faces);
    let mut moves: Vec<_> = (0..mesh.around.len()).map(|from| mesh.best_move(from, pixels)).collect();
    loop {
        work.check()?;
        let mut next = None;
        let mut least = pixels;
        for (from, &(cost, to)) in moves.iter().enumerate() {
            if cost <= least {
                (least, next) = (cost, Some((from, to)));
            }
        }
        let Some((from, to)) = next else { break };
        let near = mesh.join(from, to);
        moves[from].0 = NEVER;
        for place in near {
            moves[place] = mesh.best_move(place, pixels);
        }
    }
    let left = mesh.sides.iter().filter(|side| !side.gone);
    Ok(left
        .map(|side| Face { corners: side.corners.map(|corner| mesh.corners[corner].point), ..faces[side.face] })
        .collect())
}

/// A point of a material. Several can be at one place.
struct Corner {
    point: Point,
    material: usize,
    place: usize,
}

struct Side {
    corners: [usize; 3],
    gone: bool,
    /// What of the original faces it has to show, by numbers.
    samples: Vec<u32>,
    /// The face it was in the beginning.
    face: usize,
}

/// A point of the original.
#[derive(Clone, Copy)]
struct Sample {
    point: Point,
    material: u32,
    /// How many pixels a unit of the stage is there, and a unit of the texture.
    unit: f32,
    texture_unit: f32,
}

struct Mesh {
    corners: Vec<Corner>,
    sides: Vec<Side>,
    samples: Vec<Sample>,
    /// The sides around each place.
    around: Vec<Vec<usize>>,
}

impl Mesh {
    fn new(faces: &[Face]) -> Self {
        let mut places = HashMap::new();
        let mut known = HashMap::new();
        let mut corners = Vec::new();
        let mut sides = Vec::new();
        let mut samples = Vec::new();
        for (number, face) in faces.iter().enumerate() {
            let numbers = face.corners.map(|point| {
                let count = places.len();
                let place = *places.entry(point.place.map(f32::to_bits)).or_insert(count);
                *known.entry((place, point.texture.map(f32::to_bits), point.color, face.material)).or_insert_with(
                    || {
                        corners.push(Corner { point, material: face.material, place });
                        corners.len() - 1
                    },
                )
            });
            let [a, b, c] = numbers.map(|corner| corners[corner].place);
            if a != b && b != c && a != c {
                let first = samples.len() as u32;
                samples.extend(samples_of(face));
                sides.push(Side {
                    corners: numbers,
                    gone: false,
                    samples: (first..samples.len() as u32).collect(),
                    face: number,
                });
            }
        }
        let mut around = vec![Vec::new(); places.len()];
        for (number, side) in sides.iter().enumerate() {
            side.corners.iter().for_each(|&corner| around[corners[corner].place].push(number));
        }
        Self { corners, sides, samples, around }
    }

    fn material(&self, side: usize) -> usize {
        self.corners[self.sides[side].corners[0]].material
    }

    /// Which corner of a side is at a place.
    fn corner_at(&self, side: usize, place: usize) -> Option<usize> {
        self.sides[side].corners.iter().position(|&corner| self.corners[corner].place == place)
    }

    fn places(&self, side: usize) -> [usize; 3] {
        self.sides[side].corners.map(|corner| self.corners[corner].place)
    }

    /// How many sides of this material have the edge between two places.
    fn sides_at_edge(&self, a: usize, b: usize, material: usize) -> usize {
        let has = |&&side: &&usize| self.material(side) == material && self.corner_at(side, b).is_some();
        self.around[a].iter().filter(has).count()
    }

    /// Whether a place is at the border of what is there of this material.
    fn at_border(&self, place: usize, material: usize) -> bool {
        let sides = self.around[place].iter().filter(|&&side| self.material(side) == material);
        sides
            .flat_map(|&side| self.places(side))
            .any(|other| other != place && self.sides_at_edge(place, other, material) == 1)
    }

    /// With one place moved onto another: the sides that stay, and their new corners. `None` if it cannot be.
    fn moved(&self, from: usize, to: usize) -> Option<Vec<(usize, [usize; 3])>> {
        let around = &self.around[from];
        if around.len() > CROWDED {
            return None;
        }
        let mut stay = Vec::new();
        for &side in around {
            if self.corner_at(side, to).is_some() {
                continue;
            }
            let at = self.corner_at(side, from)?;
            let old = self.sides[side].corners;
            // what this corner is at the other place: there is a side with both
            let same = |&other: &usize| {
                let corner = self.corner_at(other, to)?;
                (self.sides[other].corners[self.corner_at(other, from)?] == old[at])
                    .then(|| self.sides[other].corners[corner])
            };
            let mut new = old;
            new[at] = around.iter().find_map(same)?;
            let material = self.material(side);
            if self.at_border(from, material) && self.sides_at_edge(from, to, material) != 1 {
                return None;
            }
            let (a, b) = (self.normal(old), self.normal(new));
            if dot(a, b) <= 0.1 * (dot(a, a) * dot(b, b)).sqrt() {
                return None;
            }
            stay.push((side, new));
        }
        Some(stay)
    }

    fn normal(&self, corners: [usize; 3]) -> [f32; 3] {
        normal(corners.map(|corner| self.corners[corner].point.place))
    }

    /// By how many pixels a move changes the picture. `NEVER` if that is more than the limit, or it cannot be.
    fn cost(&self, from: usize, to: usize, limit: f32) -> f32 {
        let Some(stay) = self.moved(from, to).filter(|stay| !stay.is_empty()) else { return NEVER };
        let mut worst = 0.0;
        for &sample in self.around[from].iter().flat_map(|&side| &self.sides[side].samples) {
            let sample = &self.samples[sample as usize];
            let mut best = NEVER;
            for &(_, corners) in &stay {
                if best <= worst {
                    break;
                }
                if self.corners[corners[0]].material == sample.material as usize {
                    best = less(self.shift(sample, corners), best);
                }
            }
            if best > worst {
                worst = best;
            }
            if worst > limit {
                return NEVER;
            }
        }
        worst
    }

    /// Where it is best to move a place, with what that costs.
    fn best_move(&self, from: usize, limit: f32) -> (f32, usize) {
        let mut best = (NEVER, 0);
        for &side in &self.around[from] {
            for to in self.places(side) {
                if to != from {
                    let cost = self.cost(from, to, less(best.0, limit));
                    if cost < best.0 {
                        best = (cost, to);
                    }
                }
            }
        }
        best
    }

    /// Moves a place onto another. Returns the places near it, whose own best move may be another one now.
    fn join(&mut self, from: usize, to: usize) -> Vec<usize> {
        let stay = self.moved(from, to).unwrap_or_default();
        let around = std::mem::take(&mut self.around[from]);
        let mut near = Vec::new();
        let mut samples = Vec::new();
        for &side in &around {
            samples.append(&mut std::mem::take(&mut self.sides[side].samples));
            if self.corner_at(side, to).is_some() {
                self.sides[side].gone = true;
                for place in self.places(side) {
                    if place != from {
                        if let Some(at) = self.around[place].iter().position(|&other| other == side) {
                            self.around[place].swap_remove(at);
                        }
                        near.push(place);
                    }
                }
            }
        }
        for &(side, corners) in &stay {
            self.sides[side].corners = corners;
            self.around[to].push(side);
        }
        for number in samples {
            let sample = &self.samples[number as usize];
            let mut best = (f32::INFINITY, stay[0].0);
            for &(side, corners) in &stay {
                if self.corners[corners[0]].material == sample.material as usize {
                    let shift = self.shift(sample, corners);
                    if shift < best.0 {
                        best = (shift, side);
                    }
                }
            }
            self.sides[best.1].samples.push(number);
        }
        for &side in &self.around[to] {
            for place in self.places(side) {
                if !near.contains(&place) {
                    near.push(place);
                }
            }
        }
        near
    }

    /// How far a sample is moved by being on this triangle instead, in pixels. Depth counts less: the camera looks along it.
    fn shift(&self, sample: &Sample, corners: [usize; 3]) -> f32 {
        const DEPTH: f32 = 0.4;
        let points = corners.map(|corner| &self.corners[corner].point);
        let flat = |[x, y, z]: [f32; 3]| [x, y, z * DEPTH];
        let [a, b, c] = points.map(|point| flat(point.place));
        let place = flat(sample.point.place);
        let (s, t) = nearest(place, a, b, c);
        let r = 1.0 - s - t;
        let mut sum = 0.0;
        for k in 0..3 {
            let away = place[k] - (a[k] * r + b[k] * s + c[k] * t);
            sum += away * away;
        }
        let mut shift = sum.sqrt() * sample.unit;
        sum = 0.0;
        for k in 0..2 {
            let [a, b, c] = points.map(|point| point.texture[k]);
            let away = sample.point.texture[k] - (a * r + b * s + c * t);
            sum += away * away;
        }
        shift += sum.sqrt() * sample.texture_unit;
        let mut most = 0.0;
        for bits in [0, 8, 16, 24] {
            let channel = |color: u32| (color >> bits & 255) as f32;
            let [a, b, c] = points.map(|point| channel(point.color));
            let away = (channel(sample.point.color) - (a * r + b * s + c * t)).abs();
            if away > most {
                most = away;
            }
        }
        shift + most / 16.0
    }
}

/// A face's corners and the middles of its sides.
fn samples_of(face: &Face) -> [Sample; 6] {
    let [a, b, c] = face.corners;
    let across = normal(face.corners.map(|corner| corner.place));
    let texture = (b.texture[0] - a.texture[0]) * (c.texture[1] - a.texture[1])
        - (c.texture[0] - a.texture[0]) * (b.texture[1] - a.texture[1]);
    let texture = texture.abs();
    let points = [a, b, c, middle(a, b), middle(b, c), middle(c, a)];
    let sample = |point: Point| {
        let unit = FOCAL / (EYE_Z - point.place[2]).max(200.0);
        let texture_unit = if texture > 1e-9 && !face.plain {
            let [x, y, z] = across;
            unit * ((y * y * 0.16 + x * x * 0.16 + z * z).sqrt() / texture).sqrt()
        } else {
            0.0
        };
        Sample { point, material: face.material as u32, unit, texture_unit }
    };
    points.map(sample)
}

fn middle(a: Point, b: Point) -> Point {
    let mix = |bits: u32| (((a.color >> bits & 255) + (b.color >> bits & 255)) / 2) << bits;
    Point {
        place: std::array::from_fn(|k| (a.place[k] + b.place[k]) / 2.0),
        texture: std::array::from_fn(|k| (a.texture[k] + b.texture[k]) / 2.0),
        color: mix(0) | mix(8) | mix(16) | mix(24),
    }
}

fn less(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn from_to(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
}

fn normal([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
    let (s, t) = (from_to(a, b), from_to(a, c));
    [s[1] * t[2] - s[2] * t[1], s[2] * t[0] - s[0] * t[2], s[0] * t[1] - s[1] * t[0]]
}

/// The place on the triangle a, b, c nearest to p: how much of b and of c is in it (Ericson, Real-Time Collision Detection, 5.1.5).
fn nearest(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> (f32, f32) {
    let (ab, ac) = (from_to(a, b), from_to(a, c));
    let from_a = from_to(a, p);
    let (d1, d2) = (dot(ab, from_a), dot(ac, from_a));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (0.0, 0.0);
    }
    let from_b = from_to(b, p);
    let (d3, d4) = (dot(ab, from_b), dot(ac, from_b));
    if d3 >= 0.0 && d4 <= d3 {
        return (1.0, 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return (d1 / (d1 - d3), 0.0);
    }
    let from_c = from_to(c, p);
    let (d5, d6) = (dot(ab, from_c), dot(ac, from_c));
    if d6 >= 0.0 && d5 <= d6 {
        return (0.0, 1.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return (0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let k = (d4 - d3) / (d4 - d3 + d5 - d6);
        return (1.0 - k, k);
    }
    let all = va + vb + vc;
    if all == 0.0 { (0.0, 0.0) } else { (vb / all, vc / all) }
}
