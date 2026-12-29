//! Files with names, one after the other: how the converters get and give their data (converters/parts.h), and how the payload is kept.
//! Each is the length of its name, its name, its size, its bytes; the two numbers have 32 bits.

use crate::words::{add_u32, u32_at};

pub struct Parts<'a>(Vec<(&'a str, &'a [u8])>);

impl<'a> Parts<'a> {
    /// `None` if it is anything else, or cut short.
    pub fn read(mut data: &'a [u8]) -> Option<Self> {
        fn take<'a>(data: &mut &'a [u8]) -> Option<&'a [u8]> {
            let size = u32_at(data.get(..4)?, 0) as usize;
            let part = data.get(4..)?.get(..size)?;
            *data = &data[4 + size..];
            Some(part)
        }
        let mut parts = Vec::new();
        while !data.is_empty() {
            let name = std::str::from_utf8(take(&mut data)?).ok()?;
            parts.push((name, take(&mut data)?));
        }
        Some(Self(parts))
    }

    pub fn get(&self, name: &str) -> Option<&'a [u8]> {
        self.0.iter().find(|part| part.0 == name).map(|part| part.1)
    }
}

pub fn write(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(parts.iter().map(|(name, data)| 8 + name.len() + data.len()).sum());
    for (name, data) in parts {
        for bytes in [name.as_bytes(), data] {
            add_u32(&mut out, bytes.len() as u32);
            out.extend(bytes);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read() {
        let data = write(&[("one", b"abc"), ("two", b"")]);
        let parts = Parts::read(&data).unwrap();
        assert_eq!((parts.get("one"), parts.get("two"), parts.get("three")), (Some(&b"abc"[..]), Some(&b""[..]), None));
        assert!(Parts::read(&data[..data.len() - 1]).is_none());
    }
}
