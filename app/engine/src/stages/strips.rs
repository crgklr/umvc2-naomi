//! Triangles seen from both sides as strips, which need fewer corners.

use super::drawn::{Corner, Triangle};
use std::collections::HashMap;

/// Always the triangle with the fewest neighbors first, and the longest strip that can begin with it.
pub fn strips(triangles: &[Triangle]) -> Vec<Vec<Corner>> {
    let mut mesh = Mesh::new(triangles);
    let mut out = Vec::new();
    while let Some(first) = (0..triangles.len()).filter(|&i| mesh.left[i]).min_by_key(|&i| mesh.neighbors(i)) {
        let (mut corners, mut used) = mesh.run(first, 0);
        for side in 1..3 {
            let other = mesh.run(first, side);
            if other.1.len() > used.len() {
                (corners, used) = other;
            }
        }
        used.iter().for_each(|&i| mesh.left[i] = false);
        out.push(corners.iter().map(|&corner| mesh.corners[corner]).collect());
    }
    out
}

struct Mesh {
    corners: Vec<Corner>,
    /// By the numbers of their corners.
    triangles: Vec<[usize; 3]>,
    /// The triangles at each edge.
    edges: HashMap<[usize; 2], Vec<usize>>,
    /// Those that are in no strip yet.
    left: Vec<bool>,
}

fn edge(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

impl Mesh {
    fn new(triangles: &[Triangle]) -> Self {
        let mut numbers = HashMap::new();
        let mut corners = Vec::new();
        let mut number = |corner: Corner| {
            *numbers.entry(corner).or_insert_with(|| {
                corners.push(corner);
                corners.len() - 1
            })
        };
        let triangles: Vec<_> = triangles.iter().map(|triangle| triangle.map(&mut number)).collect();
        let mut edges: HashMap<_, Vec<_>> = HashMap::new();
        for (i, &[a, b, c]) in triangles.iter().enumerate() {
            for edge in [edge(a, c), edge(b, a), edge(c, b)] {
                edges.entry(edge).or_default().push(i);
            }
        }
        let left = vec![true; triangles.len()];
        Self { corners, triangles, edges, left }
    }

    /// The triangles left at an edge.
    fn at(&self, a: usize, b: usize) -> impl Iterator<Item = usize> {
        self.edges.get(&edge(a, b)).into_iter().flatten().copied().filter(|&i| self.left[i])
    }

    /// How many sides of a triangle have another one.
    fn neighbors(&self, i: usize) -> usize {
        let [a, b, c] = self.triangles[i];
        [(a, c), (b, a), (c, b)].into_iter().filter(|&(a, b)| self.at(a, b).any(|other| other != i)).count()
    }

    /// The strip that begins with this triangle and leaves it by this side: its corners and its triangles.
    fn run(&self, first: usize, side: usize) -> (Vec<usize>, Vec<usize>) {
        let triangle = self.triangles[first];
        let mut corners: Vec<_> = (0..3).map(|i| triangle[(side + i) % 3]).collect();
        let mut used = vec![first];
        loop {
            let last = [corners[corners.len() - 2], corners[corners.len() - 1]];
            let Some(next) = self.at(last[0], last[1]).find(|i| !used.contains(i)) else { return (corners, used) };
            let Some(corner) = self.triangles[next].into_iter().find(|corner| !last.contains(corner)) else {
                return (corners, used);
            };
            corners.push(corner);
            used.push(next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_of_triangles_is_one_strip() {
        let corner = |i: usize| Corner::colored([(i / 2) as f32, (i % 2) as f32, 0.0], 0, [0.0; 2]);
        let row: Vec<Triangle> = (0..6).map(|i| [corner(i), corner(i + 1), corner(i + 2)]).collect();
        let strips = strips(&row);
        assert_eq!(strips.len(), 1);
        assert_eq!(strips[0].len(), 8);
    }
}
