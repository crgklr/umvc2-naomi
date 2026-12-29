//! Which of a stage's triangles any place of the camera sees behind the others: the stage is drawn from many of them.

use super::camera;
use crate::{Failure, work::Work};
use rayon::prelude::*;
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

const EYE_Z: f32 = camera::EYE_Z as f32;
const SIDE: f32 = camera::SIDE as f32;
const LOWER: f32 = camera::LOWER as f32;
const UPPER: f32 = camera::UPPER as f32;
/// Closer than this nothing is drawn.
const FRONT: f32 = 10.0;

/// The picture's size, half as fine again as the arcade's.
const WIDTH: usize = 960;
const HEIGHT: usize = 720;
/// The points of a row that are drawn, or left out, together.
const RUN: usize = 16;
const RUNS: usize = WIDTH / RUN;

/// The places of the camera: the first, the step, how many.
const ACROSS: (f32, f32, usize) = (-970.0, 48.5, 41);
const UP: (f32, f32, usize) = (80.0, 30.0, 30);
const VIEWS: usize = ACROSS.2 * UP.2;

/// What can be seen through is seen as long as it is not farther behind than this, as a part of the distance.
const BEHIND: f32 = 0.998;
/// More than that and than any rounding: how much closer something has to be to hide all of what is there for certain.
const CERTAIN: f32 = 1.003;

pub type Places = [[f32; 3]; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It is only there to hide others.
    Screen,
    Solid,
    /// It hides nothing.
    SeeThrough,
}

/// For each triangle whether it is seen. Of two at the same distance the first one hides the other. `share` is how much of all the work
/// this is.
pub fn seen(triangles: &[(Kind, Places)], share: f64, work: &Work) -> Result<Vec<bool>, Failure> {
    let shapes: Vec<_> = triangles.iter().map(|(_, places)| Shape::new(places)).collect();
    let seen: Vec<_> = triangles.iter().map(|(kind, _)| AtomicBool::new(*kind == Kind::Screen)).collect();
    // from front to back, for every view: the camera only moves across and up and down
    let mut hiding: Vec<_> = (0..triangles.len()).filter(|&number| triangles[number].0 != Kind::SeeThrough).collect();
    let depth = |number: &usize| triangles[*number].1.iter().map(|place| place[2]).sum::<f32>();
    hiding.sort_by(|a, b| depth(b).total_cmp(&depth(a)));
    let scene = Scene { triangles, shapes, hiding };
    // The order of the views is free. In this one they are all over the place, so that most of what can be seen is found soon: a view is
    // only drawn where something may be that has not been seen yet.
    let mut views: Vec<_> = (0..VIEWS).collect();
    views.sort_by_key(|view| view.reverse_bits());
    views.par_iter().try_for_each_init(Picture::new, |picture, &view| {
        work.check()?;
        let eye = [ACROSS.0 + ACROSS.1 * (view % ACROSS.2) as f32, UP.0 + UP.1 * (view / ACROSS.2) as f32];
        scene.look(eye, &seen, picture);
        work.advance(share / VIEWS as f64);
        Ok(())
    })?;
    Ok(triangles.iter().zip(seen).map(|((kind, _), seen)| *kind != Kind::Screen && seen.into_inner()).collect())
}

struct Scene<'a> {
    triangles: &'a [(Kind, Places)],
    shapes: Vec<Shape>,
    /// The numbers of those that hide others.
    hiding: Vec<usize>,
}

impl Scene<'_> {
    /// Marks what is seen from there.
    fn look(&self, eye: [f32; 2], seen: &[AtomicBool], picture: &mut Picture) {
        let new: Vec<_> = (0..seen.len()).filter(|&number| !seen[number].load(Ordering::Relaxed)).collect();
        picture.clear();
        new.iter().flat_map(|&number| self.shapes[number].from(eye)).for_each(|flat| picture.expect(&flat));
        if picture.rows.is_empty() {
            return;
        }
        for &number in &self.hiding {
            self.shapes[number].from(eye).for_each(|flat| picture.draw(&flat, number as u32));
        }
        picture.front().for_each(|number| seen[number as usize].store(true, Ordering::Relaxed));
        for number in new.into_iter().filter(|&number| self.triangles[number].0 == Kind::SeeThrough) {
            if self.shapes[number].from(eye).any(|flat| picture.shows(&flat)) {
                seen[number].store(true, Ordering::Relaxed);
            }
        }
    }
}

/// A triangle as it is in front of the camera: with 3 or 4 corners, or none.
struct Shape {
    corners: [[f32; 3]; 4],
    count: usize,
}

impl Shape {
    /// Cut at the front, after which 1 / distance is even over the picture.
    fn new(places: &Places) -> Self {
        let mut shape = Self { corners: [[0.0; 3]; 4], count: 0 };
        let mut add = |corner| {
            shape.corners[shape.count] = corner;
            shape.count += 1;
        };
        for i in 0..3 {
            let (a, b) = (places[i], places[(i + 1) % 3]);
            let (far_a, far_b) = (EYE_Z - a[2], EYE_Z - b[2]);
            if far_a >= FRONT {
                add(a);
            }
            if (far_a >= FRONT) != (far_b >= FRONT) {
                let k = (far_a - FRONT) / (far_a - far_b);
                add(std::array::from_fn(|j| a[j] + (b[j] - a[j]) * k));
            }
        }
        shape
    }

    /// The flat triangles it is in the picture from there.
    fn from(&self, [eye_x, eye_y]: [f32; 2]) -> impl Iterator<Item = Flat> {
        let mut points = [[0.0; 3]; 4];
        for (point, [x, y, z]) in points.iter_mut().zip(self.corners) {
            let far = EYE_Z - z;
            *point = [
                ((x - eye_x) / (far * SIDE) + 1.0) * (WIDTH / 2) as f32,
                (UPPER - (y - eye_y) / far) / (UPPER + LOWER) * HEIGHT as f32,
                1.0 / far,
            ];
        }
        (1..self.count.saturating_sub(1)).filter_map(move |i| Flat::new([points[0], points[i], points[i + 1]]))
    }
}

/// A triangle in the picture: across, down, and how near, which is 1 / distance.
struct Flat {
    points: [[f32; 3]; 3],
    area: f32,
    nearest: f32,
    rows: Range<usize>,
}

impl Flat {
    /// `None` if nothing of it can be in the picture.
    fn new(points: [[f32; 3]; 3]) -> Option<Self> {
        let [a, b, c] = points;
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        let low = |axis: usize| a[axis].min(b[axis].min(c[axis]));
        let high = |axis: usize| a[axis].max(b[axis].max(c[axis]));
        let inside = high(0) >= 0.0 && high(1) >= 0.0 && low(0) < WIDTH as f32 && low(1) < HEIGHT as f32;
        let rows = low(1) as usize..(high(1) as usize + 1).min(HEIGHT);
        (area != 0.0 && inside).then(|| Self { points, area, nearest: high(2), rows })
    }

    /// The runs that it can be in in a row.
    fn runs(&self, y: usize) -> Range<usize> {
        let y = y as f32 + 0.5;
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        for i in 0..3 {
            let (a, b) = (self.points[i], self.points[(i + 1) % 3]);
            if (a[1] <= y) != (b[1] <= y) {
                let x = a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]);
                (left, right) = (left.min(x), right.max(x));
            }
        }
        // a point more on both sides, for the rounding
        let end = ((right + 1.5) as usize).div_ceil(RUN).min(RUNS);
        ((left - 1.5) as usize / RUN).min(end)..end
    }

    /// For the points of a row: whether they are in the triangle, and how near.
    fn row(&self, y: usize) -> impl Fn(f32) -> (bool, f32) {
        let ([a, b, c], area) = (self.points, self.area);
        let y = y as f32 + 0.5;
        let (down_b, down_c) = (b[1] - a[1], c[1] - a[1]);
        let (across_b, across_c) = ((b[0] - a[0]) * (y - a[1]), (c[0] - a[0]) * (y - a[1]));
        let (near_b, near_c) = (b[2] - a[2], c[2] - a[2]);
        move |x| {
            let s = ((x - a[0]) * down_c - across_c) / area;
            let t = (across_b - (x - a[0]) * down_b) / area;
            ((s >= 0.0) & (t >= 0.0) & (s + t <= 1.0), a[2] + s * near_b + t * near_c)
        }
    }

    /// No point of a run is nearer than this. It is even over the picture, so one of the ends is the nearest.
    fn nearest_in(&self, run: usize, row: &impl Fn(f32) -> (bool, f32)) -> f32 {
        let (first, last) = (row(middle(run * RUN)).1, row(middle(run * RUN + RUN - 1)).1);
        self.nearest.min(first.max(last))
    }
}

fn middle(x: usize) -> f32 {
    x as f32 + 0.5
}

/// Row by row, in runs.
struct Picture {
    /// How near what is in front is, and its number.
    near: Vec<[f32; RUN]>,
    number: Vec<[u32; RUN]>,
    /// The farthest of what is in front.
    farthest: Vec<f32>,
    /// What has not been seen yet is not nearer than this. 0 where there is no such thing.
    expected: Vec<f32>,
    /// The rows where there is.
    rows: Range<usize>,
}

impl Picture {
    fn new() -> Self {
        let size = RUNS * HEIGHT;
        Self {
            near: vec![[0.0; RUN]; size],
            number: vec![[0; RUN]; size],
            farthest: vec![0.0; size],
            expected: vec![0.0; size],
            rows: 0..0,
        }
    }

    fn clear(&mut self) {
        self.expected.fill(0.0);
        self.rows = 0..0;
    }

    /// Something that has not been seen yet may be seen there.
    fn expect(&mut self, flat: &Flat) {
        self.rows = if self.rows.is_empty() {
            flat.rows.clone()
        } else {
            self.rows.start.min(flat.rows.start)..self.rows.end.max(flat.rows.end)
        };
        for y in flat.rows.clone() {
            let row = flat.row(y);
            for run in flat.runs(y) {
                let at = y * RUNS + run;
                if self.expected[at] == 0.0 {
                    self.near[at] = [0.0; RUN];
                    self.number[at] = [u32::MAX; RUN];
                    self.farthest[at] = 0.0;
                }
                self.expected[at] = self.expected[at].max(flat.nearest_in(run, &row) * CERTAIN);
            }
        }
    }

    fn draw(&mut self, flat: &Flat, number: u32) {
        for y in flat.rows.start.max(self.rows.start)..flat.rows.end.min(self.rows.end) {
            let row = flat.row(y);
            for run in flat.runs(y) {
                let at = y * RUNS + run;
                let farthest = self.farthest[at];
                // nothing new can be seen here any more, or this is behind all that is there
                if farthest >= self.expected[at] || flat.nearest_in(run, &row) * CERTAIN < farthest {
                    continue;
                }
                let (nears, numbers) = (&mut self.near[at], &mut self.number[at]);
                for i in 0..RUN {
                    let (inside, near) = row(middle(run * RUN) + i as f32);
                    let first = (near > nears[i]) | ((near == nears[i]) & (number < numbers[i]));
                    nears[i] = if inside & first { near } else { nears[i] };
                    numbers[i] = if inside & first { number } else { numbers[i] };
                }
                self.farthest[at] = nears.iter().copied().fold(f32::MAX, f32::min);
            }
        }
    }

    /// The numbers of what is in front where something new was expected.
    fn front(&self) -> impl Iterator<Item = u32> {
        let expected = self.expected.iter().zip(&self.number).filter(|(expected, _)| **expected > 0.0);
        expected.flat_map(|(_, numbers)| numbers).copied().filter(|&number| number != u32::MAX)
    }

    /// Whether any point of it is in front of all that is drawn. It has been expected.
    fn shows(&self, flat: &Flat) -> bool {
        flat.rows.clone().any(|y| {
            let row = flat.row(y);
            flat.runs(y).any(|run| {
                let nears = &self.near[y * RUNS + run];
                nears.iter().enumerate().any(|(i, there)| {
                    let (inside, near) = row(middle(run * RUN) + i as f32);
                    inside && near >= there * BEHIND
                })
            })
        })
    }
}
