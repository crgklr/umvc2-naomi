//! Leaves out what a cabinet's picture never shows, and makes what UMVC2 adds for wide screens simpler where it is too much for the board.

use super::{
    Stage,
    camera::{EYE_Z, in_picture},
    drawn::{Corner, Group, Model, Origin, Piece, Triangle},
    seen::{Kind, seen},
    simplify::{Face, Point, simplify},
    strips::strips,
};
use crate::{Failure, work::Work};

/// What makes groups of the added geometry one material: their model, and how they are drawn.
type Material = (usize, [u32; 4], [u32; 11]);

/// `share` is how much of all the work this is.
pub fn reduce(stage: &Stage, models: &mut [Model], share: f64, work: &Work) -> Result<(), Failure> {
    let mut materials: Vec<(Material, [u32; 20])> = Vec::new();
    let mut faces = Vec::new();
    let mut screens = Vec::new();
    let mut meadow = Meadow::default();
    for (number, model) in models.iter_mut().enumerate() {
        let still = stage.still.contains(&number);
        let cut = stage.cut.contains(&number);
        if !still && !cut {
            continue;
        }
        let mut groups = Vec::new();
        for mut group in std::mem::take(&mut model.groups) {
            let triangles: Vec<_> = group.pieces.iter().flat_map(Piece::triangles).filter(in_picture).collect();
            let added = group.origin != Origin::Capcom;
            if still && added && group.colored() {
                let (see_through, key) = (group.see_through(), material(number, &group.head));
                let material = materials.iter().position(|(other, _)| *other == key).unwrap_or_else(|| {
                    materials.push((key, group.head));
                    materials.len() - 1
                });
                faces.extend(triangles.into_iter().map(|triangle| {
                    let (triangle, plain) =
                        if stage.meadow && number == 0 { meadow.even(triangle) } else { (triangle, false) };
                    Face { material, see_through, plain, corners: triangle.map(point) }
                }));
                continue;
            }
            if still && !group.see_through() {
                screens.extend(triangles.iter().map(|triangle| (Kind::Screen, triangle.map(|corner| corner.place()))));
            }
            let Some(word) = group.pieces.first().map(|piece| piece.word) else { continue };
            let both_sides = added || word & 3 == 1;
            if (added || cut) && both_sides && triangles.len() < group.count() {
                group.pieces = pieces(word & !0x98 | 0x10, &triangles);
            }
            if !group.pieces.is_empty() {
                groups.push(group);
            }
        }
        model.groups = groups;
    }
    if materials.is_empty() {
        work.advance(share);
        return Ok(());
    }

    let faces = simplify(&faces, stage.pixels, work)?;
    let kind = |face: &Face| if face.see_through { Kind::SeeThrough } else { Kind::Solid };
    let hidden = screens.len();
    screens.extend(faces.iter().map(|face| (kind(face), face.corners.map(|corner| corner.place))));
    let seen = seen(&screens, share, work)?;
    let mut left = vec![Vec::new(); materials.len()];
    for (face, _) in faces.iter().zip(&seen[hidden..]).filter(|(_, seen)| **seen) {
        left[face.material]
            .push(face.corners.map(|corner| Corner::colored(corner.place, corner.color, corner.texture)));
    }
    for (((model, ..), head), triangles) in materials.into_iter().zip(left) {
        if triangles.is_empty() {
            continue;
        }
        for triangles in cells(triangles, &|triangle| triangle, 480) {
            models[model].groups.push(Group { origin: Origin::Umvc2, head, pieces: pieces(0x71, &triangles) });
        }
    }
    Ok(())
}

fn pieces(word: u32, triangles: &[Triangle]) -> Vec<Piece> {
    strips(triangles).into_iter().map(|corners| Piece { word, corners }).collect()
}

fn material(model: usize, head: &[u32; 20]) -> Material {
    (model, std::array::from_fn(|i| head[i]), std::array::from_fn(|i| head[8 + i]))
}

fn point(corner: Corner) -> Point {
    Point { place: corner.place(), texture: corner.texture(), color: corner.color() }
}

/// Kinderdijk's added meadow has one small piece of plain grass on every square, turned over from one to the next: each place gets one
/// corner of that piece, so that squares can be joined.
#[derive(Default)]
struct Meadow {
    /// The rows of squares, by how far away they are.
    rows: Vec<f32>,
}

impl Meadow {
    /// The triangle, and whether it is one of the meadow's.
    fn even(&mut self, triangle: Triangle) -> (Triangle, bool) {
        let grass = |corner: &Corner| {
            let [u, v] = corner.texture().map(f64::from);
            0.26 < u && u < 0.33 && 0.67 < v && v < 0.74
        };
        if !triangle.iter().all(grass) {
            return (triangle, false);
        }
        let even = triangle.map(|mut corner| {
            let [x, _, z] = corner.place();
            let row = self.rows.iter().position(|&other| other == z).unwrap_or_else(|| {
                self.rows.push(z);
                self.rows.len() - 1
            });
            let column = (f64::from(x) / 82.5).round_ties_even() as i64;
            corner.0[6] = if column & 1 == 0 { 0.27f32 } else { 0.32 }.to_bits();
            corner.0[7] = if row & 1 == 0 { 0.68f32 } else { 0.73 }.to_bits();
            corner
        });
        (even, true)
    }
}

/// A large group in parts, near and far, left and right: the library leaves out a group that is not in the picture, and only what is close
/// to the camera takes its slow way with a cut.
fn cells<T: Clone>(parts: Vec<T>, corners: &impl Fn(&T) -> &[Corner], most: usize) -> Vec<Vec<T>> {
    if parts.len() == 1 || parts.iter().map(|part| corners(part).len()).sum::<usize>() <= most {
        return vec![parts];
    }
    // how far to the side in the picture, and how far away
    let middle = |part: &T| {
        let corners = corners(part);
        let mean = |axis: usize| corners.iter().map(|c| f64::from(c.place()[axis])).sum::<f64>() / corners.len() as f64;
        let far = (EYE_Z - mean(2)).max(200.0);
        [mean(0) / far, libm::log(far)]
    };
    let middles: Vec<_> = parts.iter().map(middle).collect();
    let spread = |axis: usize| {
        let along = || middles.iter().map(|middle| middle[axis]);
        along().fold(f64::MIN, f64::max) - along().fold(f64::MAX, f64::min)
    };
    let axis = if spread(1) > spread(0) { 1 } else { 0 };
    let mut order: Vec<_> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| middles[a][axis].total_cmp(&middles[b][axis]));
    let (near, far) = order.split_at(order.len() / 2);
    let half = |half: &[usize]| cells(half.iter().map(|&i| parts[i].clone()).collect(), corners, most);
    [half(near), half(far)].concat()
}

/// Capcom's own large groups, their strips as they are, one kind after the other. What can be seen through stays in its order.
pub fn divide(models: &mut [Model]) {
    for model in models {
        model.groups = std::mem::take(&mut model.groups)
            .into_iter()
            .flat_map(|group| {
                if group.see_through() {
                    return vec![group];
                }
                let whole = group.pieces.len();
                let parts = cells(group.pieces, &|piece| &piece.corners, 240);
                let divided = parts.into_iter().map(|mut pieces| {
                    if pieces.len() < whole {
                        pieces.sort_by_key(|piece| piece.word & 0x7f);
                    }
                    Group { pieces, ..group }
                });
                divided.collect()
            })
            .collect();
    }
}
