//! The order of the texels in most of the NAOMI's textures: the bits of x and y take turns.

/// Where a texel is. The larger side is a multiple of the smaller one.
pub fn place(width: usize, height: usize, x: usize, y: usize) -> usize {
    let square = width.min(height);
    let before = (x / square + y / square) * square * square;
    before + 2 * spread(x % square) + spread(y % square)
}

/// From one row after the other, 4 bits each for opacity, red, green and blue, to that order.
pub fn twiddle(width: usize, height: usize, texels: &[u16]) -> Vec<u8> {
    let mut out = vec![0; texels.len()];
    for (i, &texel) in texels.iter().enumerate() {
        out[place(width, height, i % width, i / width)] = texel;
    }
    crate::words::bytes(&out)
}

fn spread(number: usize) -> usize {
    (0..10).map(|bit| (number >> bit & 1) << (2 * bit)).sum()
}
