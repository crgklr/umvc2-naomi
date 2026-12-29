//! Aomori's added crowd: pictures of people that follow the camera in three different ways, so three more models. The arcade's code moves
//! each row's pictures on the texture (board/arcade_stage_aomori.c), and finds their corners in a table behind the models.

use super::{
    camera::{EYE_X, EYE_Z, SIDE},
    drawn::{Card, Group, Model, Origin, Piece},
    file::PLACE,
};
use crate::words::{add_u32, u32_at};

const ROWS: usize = 19;
/// By how much each kind follows the camera, in hundredths.
const FOLLOWS: [f32; 3] = [0.0, 42.0, 80.0];
/// Capcom's model of the crowd, whose way of drawing the added ones have.
const LIKE: usize = 6;
/// UMVC2's NL_UV_CLAMP: both of a texture's directions stop at its edge.
const CLAMP: u32 = 3;

/// The rows of the cards in each added model, in the order of their corners.
pub type Order = Vec<(usize, Vec<usize>)>;

/// `cards` is the crowd as seen from two places, 100 apart.
pub fn add(models: &mut Vec<Model>, cards: &[Card]) -> Order {
    let (here, there) = cards.split_at(cards.len() / 2);
    let mut head = models[LIKE].groups[0].head;
    head[2] = head[2] & !(15 << 15) | CLAMP << 15;
    head[9] = head[9] & !0xff | 0xfd; // lit by the colors of its corners
    let mut order = Vec::new();
    for follows in FOLLOWS {
        let still = 1.0 - f64::from(follows) / 100.0;
        let in_picture = |card: &Card| {
            card.corners.iter().any(|corner| {
                let [x, _, z] = corner.place().map(f64::from);
                x.abs() < EYE_X * still + SIDE * (EYE_Z * still - z)
            })
        };
        let moved = |(a, b): &(&Card, &Card)| (b.corners[0].place()[1] - a.corners[0].place()[1]).round() == follows;
        let mut kept: Vec<_> =
            here.iter().zip(there).filter(moved).map(|(card, _)| card).filter(|card| in_picture(card)).collect();
        // from the bottom to the top, then from left to right
        kept.sort_by(|a, b| {
            let [[ax, ay, _], [bx, by, _]] = [a, b].map(|card| card.corners[0].place());
            ay.total_cmp(&by).then(ax.total_cmp(&bx))
        });
        order.push((models.len(), kept.iter().map(|card| card.row).collect()));
        let groups = kept.chunks(24).map(|cards| {
            let pieces = cards.iter().map(|card| Piece { word: 0x71, corners: card.corners.to_vec() }).collect();
            Group { origin: Origin::Crowd, head, pieces }
        });
        models.push(Model { head: models[LIKE].head, groups: groups.collect() });
    }
    order
}

/// For each row: how many corners it has, then of each the place of its v and that v.
pub fn table(data: &[u8], order: &Order) -> Vec<u8> {
    const GROUP: usize = 80;
    const CARD: usize = 8 + 4 * 32;
    let mut rows = vec![Vec::new(); ROWS];
    for (model, cards) in order {
        let mut at = (u32_at(data, 32 + 4 * model) - PLACE) as usize + 24;
        let mut end = at;
        for &row in cards {
            if at == end {
                // the next group
                end = at + GROUP + u32_at(data, at + 76) as usize;
                at += GROUP;
            }
            for corner in 0..4 {
                let v = at + 8 + 32 * corner + 28;
                rows[row].push((PLACE + v as u32, u32_at(data, v)));
            }
            at += CARD;
        }
    }
    let mut out = Vec::new();
    for corners in rows {
        add_u32(&mut out, corners.len() as u32);
        corners.into_iter().flat_map(|(place, v)| [place, v]).for_each(|word| add_u32(&mut out, word));
    }
    out
}
