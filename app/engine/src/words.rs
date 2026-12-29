//! Numbers in the games' files, which are all little-endian.

pub fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

pub fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

pub fn f32_at(data: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(data, at))
}

/// Writes over what is there.
pub fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
    data[at..at + bytes.len()].copy_from_slice(bytes);
}

pub fn put_u32(data: &mut [u8], at: usize, word: u32) {
    put(data, at, &word.to_le_bytes());
}

pub fn add_u32(data: &mut Vec<u8>, word: u32) {
    data.extend(word.to_le_bytes());
}

pub fn add_f64(data: &mut Vec<u8>, number: f64) {
    data.extend(number.to_le_bytes());
}

pub fn add_f32(data: &mut Vec<u8>, number: f32) {
    data.extend(number.to_le_bytes());
}

/// Zeros up to the next multiple.
pub fn pad(data: &mut Vec<u8>, multiple: usize) {
    data.resize(data.len().next_multiple_of(multiple), 0);
}

pub fn bytes(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

pub fn halves(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect()
}
