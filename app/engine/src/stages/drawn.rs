//! A stage's models as UMVC2 draws them, in the layout of Sega's library, as converters/stage_image.c writes them down.

use crate::words::u32_at;

/// A corner of a triangle, 32 bytes in the file: its place, then its normal, or 0, a color and 0, then its place on the texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Corner(pub [u32; 8]);

impl Corner {
    pub fn colored(place: [f32; 3], color: u32, texture: [f32; 2]) -> Self {
        let [x, y, z] = place.map(f32::to_bits);
        let [u, v] = texture.map(f32::to_bits);
        Self([x, y, z, 0, color, 0, u, v])
    }

    pub fn place(&self) -> [f32; 3] {
        [self.0[0], self.0[1], self.0[2]].map(f32::from_bits)
    }

    pub fn color(&self) -> u32 {
        self.0[4]
    }

    pub fn texture(&self) -> [f32; 2] {
        [self.0[6], self.0[7]].map(f32::from_bits)
    }
}

pub type Triangle = [Corner; 3];

/// Corners in a row, either three for each triangle, or a strip: each with the two before it makes one.
#[derive(Debug, Clone)]
pub struct Piece {
    /// The library's word for how it is drawn.
    pub word: u32,
    pub corners: Vec<Corner>,
}

/// In a piece's word: three corners for each triangle, no strip.
pub const SEPARATE: u32 = 8;

impl Piece {
    pub fn triangles(&self) -> Vec<Triangle> {
        let c = &self.corners;
        if self.word & SEPARATE != 0 {
            return c.as_chunks().0.to_vec();
        }
        // every other one the other way round, so that all are seen from the same side
        let turned = |(i, t): (usize, &[Corner])| if i % 2 == 0 { [t[0], t[1], t[2]] } else { [t[1], t[0], t[2]] };
        c.windows(3).enumerate().map(turned).collect()
    }

    pub fn count(&self) -> usize {
        if self.word & SEPARATE != 0 { self.corners.len() / 3 } else { self.corners.len().saturating_sub(2) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Capcom,
    Umvc2,
    /// Aomori's added crowd, whose corners the arcade's code changes one by one.
    Crowd,
}

/// What is drawn with one texture in one way.
#[derive(Debug, Clone)]
pub struct Group {
    pub origin: Origin,
    pub head: [u32; 20],
    pub pieces: Vec<Piece>,
}

impl Group {
    pub fn see_through(&self) -> bool {
        self.head[0] >> 24 & 7 != 0
    }

    /// Lit by the colors of its corners.
    pub fn colored(&self) -> bool {
        self.head[9] & 0xff == 0xfd
    }

    pub fn count(&self) -> usize {
        self.pieces.iter().map(Piece::count).sum()
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    pub head: [u32; 6],
    pub groups: Vec<Group>,
}

/// One picture of Aomori's crowd: a rectangle, and which of the 19 rows of people it belongs to.
#[derive(Debug, Clone)]
pub struct Card {
    pub row: usize,
    pub corners: [Corner; 4],
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn word(&mut self) -> u32 {
        let word = u32_at(self.0, 0);
        self.0 = &self.0[4..];
        word
    }

    fn words<const N: usize>(&mut self) -> [u32; N] {
        std::array::from_fn(|_| self.word())
    }
}

pub fn read(data: &[u8]) -> (Vec<Model>, Vec<Card>) {
    let mut from = Reader(data);
    let mut models = Vec::new();
    while from.word() != u32::MAX {
        let head = from.words();
        let groups = (0..from.word()).map(|_| group(&mut from)).collect();
        models.push(Model { head, groups });
    }
    let cards = (0..from.word()).map(|_| card(&mut from)).collect();
    (models, cards)
}

fn group(from: &mut Reader) -> Group {
    let origin = if from.word() == 0 { Origin::Capcom } else { Origin::Umvc2 };
    let head = from.words();
    let pieces = (0..from.word()).map(|_| {
        let (word, count) = (from.word(), from.word());
        // What UMVC2 adds is seen from both sides, as there: much of it is a piece of the stage turned over.
        let word = if origin == Origin::Umvc2 { word & !3 | 1 } else { word };
        Piece { word, corners: (0..count).map(|_| Corner(from.words())).collect() }
    });
    let pieces = pieces.collect();
    Group { origin, head, pieces }
}

fn card(from: &mut Reader) -> Card {
    let row = from.word() as usize;
    let corners = std::array::from_fn(|_| {
        let [x, y, z, u, v] = from.words().map(f32::from_bits);
        Corner::colored([x, y, z], from.word(), [u, v])
    });
    Card { row, corners }
}
