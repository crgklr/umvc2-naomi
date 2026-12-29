//! The camera of a fight looks straight ahead from the same distance, and only moves across and up and down. So what the picture can
//! show, and by how much a change of a stage moves anything in it, can be told beforehand.

use super::drawn::Triangle;

pub const EYE_Z: f64 = 812.36;
/// Its places, with a little more on every side.
pub const EYE_X: f64 = 1000.0;
const EYE_LOW: f64 = 80.0;
const EYE_HIGH: f64 = 950.0;
/// Half the width of a 4:3 picture at distance 1, then its lower and its upper edge.
pub const SIDE: f64 = 0.394;
pub const LOWER: f64 = 0.174;
pub const UPPER: f64 = 0.4165;

/// Whether a triangle can be in the picture: not when all of it is past one side of it for every place of the camera.
pub fn in_picture(triangle: &Triangle) -> bool {
    let [a, b, c] = triangle;
    let corners = triangle.map(|corner| {
        let [x, y, z] = corner.place().map(f64::from);
        (x, y, EYE_Z - z)
    });
    let all = |past: fn(f64, f64, f64) -> bool| corners.iter().all(|&(x, y, far)| past(x, y, far));
    a != b
        && b != c
        && a != c
        && !(all(|_, _, far| far < 5.0)
            || all(|x, _, far| x > EYE_X + SIDE * far)
            || all(|x, _, far| x < -EYE_X - SIDE * far)
            || all(|_, y, far| y < EYE_LOW - LOWER * far)
            || all(|_, y, far| y > EYE_HIGH + UPPER * far))
}
