//! Reading at any place of a file in a zip. Nothing is unpacked to the disk or held in memory as a whole: every few megabytes the state
//! of the unpacking is kept, and reading goes on from the nearest one.

use crate::{
    disk,
    words::{u16_at, u32_at},
};
use miniz_oxide::inflate::{
    TINFLStatus,
    core::{DecompressorOxide, decompress_with_limit, inflate_flags::TINFL_FLAG_HAS_MORE_INPUT},
};
use std::{
    fs::File,
    io::{self, ErrorKind},
    sync::{Arc, Mutex, PoisonError},
};

/// How far back packed data can point, which is as much as has to be kept of what came before.
const WINDOW: usize = 0x8000;
/// How far apart the states are. Each takes 43 KB.
const SPAN: usize = 64 * WINDOW;
const INPUT: usize = 0x1_0000;
/// Larger lists of files are not read.
const LIST: usize = 16 << 20;

pub struct Entry {
    pub name: String,
    pub crc: u32,
    pub size: usize,
    /// It can be read: without a password, and packed in the usual way or not at all.
    pub open: bool,
    stored: bool,
    packed: usize,
    header: usize,
}

/// What is in a zip. `None` if it is damaged, or none.
pub fn entries(file: &File) -> Option<Vec<Entry>> {
    const END: usize = 22;
    let size = usize::try_from(file.metadata().ok()?.len()).ok()?;
    // its end is found from behind, as a comment of any length up to 64 KB can follow
    let from = size.saturating_sub(END + 0xFFFF);
    let mut tail = vec![0; size - from];
    disk::read_at(file, from, &mut tail).ok()?;
    let end = (0..=tail.len().checked_sub(END)?).rev().find(|&at| tail[at..].starts_with(b"PK\x05\x06"))?;
    let (count, length, at) = (u16_at(&tail, end + 10), u32_at(&tail, end + 12), u32_at(&tail, end + 16));
    let (length, at) = (length as usize, at as usize);
    if length > LIST || at.checked_add(length)? > size {
        return None;
    }
    let mut list = vec![0; length];
    disk::read_at(file, at, &mut list).ok()?;
    let mut rest = list.as_slice();
    let mut entries = Vec::new();
    for _ in 0..count {
        const HEAD: usize = 46;
        if rest.len() < HEAD || !rest.starts_with(b"PK\x01\x02") {
            return None;
        }
        let [name, extra, comment] = [28, 30, 32].map(|at| usize::from(u16_at(rest, at)));
        let whole = HEAD + name + extra + comment;
        if rest.len() < whole {
            return None;
        }
        let (flags, method) = (u16_at(rest, 8), u16_at(rest, 10));
        entries.push(Entry {
            name: String::from_utf8_lossy(&rest[HEAD..HEAD + name]).into_owned(),
            crc: u32_at(rest, 16),
            packed: u32_at(rest, 20) as usize,
            size: u32_at(rest, 24) as usize,
            open: flags & 1 == 0 && matches!(method, 0 | 8),
            stored: method == 0,
            header: u32_at(rest, 42) as usize,
        });
        rest = &rest[whole..];
    }
    Some(entries)
}

/// One file in a zip.
pub struct Zipped {
    file: Arc<File>,
    at: usize,
    packed: usize,
    size: usize,
    stored: bool,
    marks: Mutex<Marks>,
}

struct Marks {
    /// The state at every multiple of `SPAN`, as far as has been read.
    every: Vec<State>,
    /// Where the last reading ended. The next one mostly goes on from there.
    last: Option<State>,
}

#[derive(Clone)]
struct State {
    inflate: Box<DecompressorOxide>,
    window: Box<[u8]>,
    /// How much of the packed data has been read, and how much came out.
    read: usize,
    written: usize,
}

impl Zipped {
    pub fn open(file: &Arc<File>, entry: &Entry) -> io::Result<Self> {
        const HEAD: usize = 30;
        let mut head = [0; HEAD];
        disk::read_at(file, entry.header, &mut head)?;
        if !entry.open || !head.starts_with(b"PK\x03\x04") || (entry.stored && entry.packed != entry.size) {
            return Err(ErrorKind::InvalidData.into());
        }
        let at = entry.header + HEAD + usize::from(u16_at(&head, 26)) + usize::from(u16_at(&head, 28));
        let first = State { inflate: Box::default(), window: vec![0; WINDOW].into(), read: 0, written: 0 };
        Ok(Self {
            file: file.clone(),
            at,
            packed: entry.packed,
            size: entry.size,
            stored: entry.stored,
            marks: Mutex::new(Marks { every: vec![first], last: None }),
        })
    }

    pub fn read_at(&self, at: usize, into: &mut [u8]) -> io::Result<()> {
        let end = at.checked_add(into.len()).filter(|&end| end <= self.size).ok_or(ErrorKind::UnexpectedEof)?;
        if self.stored {
            return disk::read_at(&self.file, self.at + at, into);
        }
        let mut state = self.nearest(at);
        let mut input = vec![0; INPUT];
        let mut waiting = 0..0;
        while state.written < end {
            if waiting.is_empty() {
                waiting = 0..INPUT.min(self.packed - state.read);
                disk::read_at(&self.file, self.at + state.read, &mut input[waiting.clone()])?;
            }
            let more = state.read + waiting.len() < self.packed;
            let flags = if more { TINFL_FLAG_HAS_MORE_INPUT } else { 0 };
            let place = state.written % WINDOW;
            let limit = end - state.written;
            let (status, read, written) = decompress_with_limit(
                &mut state.inflate,
                &input[waiting.clone()],
                &mut state.window,
                place,
                limit,
                flags,
            );
            // what of it was asked for
            let (from, to) = (state.written.max(at), state.written + written);
            if from < to {
                let start = place + from - state.written;
                into[from - at..to - at].copy_from_slice(&state.window[start..start + to - from]);
            }
            state.read += read;
            state.written = to;
            waiting.start += read;
            let going = matches!(status, TINFLStatus::HasMoreOutput | TINFLStatus::NeedsMoreInput);
            if state.written < end && (!going || read + written == 0) {
                return Err(ErrorKind::InvalidData.into());
            }
            self.keep(&state);
        }
        self.marks().last = Some(state);
        Ok(())
    }

    /// The state from which it is the shortest way to a place.
    fn nearest(&self, at: usize) -> State {
        let mut marks = self.marks();
        let Marks { every, last } = &mut *marks;
        let mark = &every[(at / SPAN).min(every.len() - 1)];
        last.take_if(|last| (mark.written..=at).contains(&last.written)).unwrap_or_else(|| mark.clone())
    }

    fn keep(&self, state: &State) {
        if state.written.is_multiple_of(SPAN) {
            let mut marks = self.marks();
            if marks.every.len() == state.written / SPAN {
                marks.every.push(state.clone());
            }
        }
    }

    fn marks(&self) -> std::sync::MutexGuard<'_, Marks> {
        self.marks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// For the tests.
#[cfg(test)]
pub mod made {
    use miniz_oxide::deflate::compress_to_vec;

    /// A zip with these files, the ones with `true` packed. Their checksums are left out.
    pub fn zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for &(name, data, packed) in files {
            let inside = if packed { compress_to_vec(data, 1) } else { data.to_vec() };
            let at = out.len() as u32;
            let method = if packed { 8_u16 } else { 0 };
            let mut middle = [20_u16, 0, method, 0, 0].map(u16::to_le_bytes).concat();
            middle.extend([0, inside.len() as u32, data.len() as u32].map(u32::to_le_bytes).concat());
            middle.extend((name.len() as u16).to_le_bytes());
            out.extend([b"PK\x03\x04", middle.as_slice(), &[3, 0], name.as_bytes(), b"abc", &inside].concat());
            list.extend(
                [b"PK\x01\x02\x14\x00", middle.as_slice(), &[0; 12], &at.to_le_bytes(), name.as_bytes()].concat(),
            );
        }
        let count = (files.len() as u16).to_le_bytes();
        let (length, at) = ((list.len() as u32).to_le_bytes(), (out.len() as u32).to_le_bytes());
        [out, list, [b"PK\x05\x06\0\0\0\0", &count[..], &count, &length, &at, &[2, 0], b"hi"].concat()].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, process};

    fn file(name: &str, data: &[u8]) -> Arc<File> {
        let path = env::temp_dir().join(format!("umvc2-naomi-{}-{name}.zip", process::id()));
        fs::write(&path, data).unwrap();
        let file = File::open(&path).unwrap();
        fs::remove_file(path).unwrap();
        Arc::new(file)
    }

    /// Partly the same again and again, and partly not to be packed at all.
    fn data(size: usize) -> Vec<u8> {
        let mut seed = 1_u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        (0..size).map(|i| if i / 9000 % 3 == 0 { next() } else { (i / 7 % 61) as u8 }).collect()
    }

    #[test]
    fn every_place_can_be_read_in_any_order() {
        let data = data(3 * SPAN + 12_345);
        let file = file("any-order", &made::zip(&[("a", b"first", false), ("b", &data, true), ("c", &data, false)]));
        let entries = entries(&file).unwrap();
        assert_eq!(entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        for entry in &entries[1..] {
            assert_eq!((entry.size, entry.open), (data.len(), true));
            let zipped = Zipped::open(&file, entry).unwrap();
            let read = |at: usize, size: usize| {
                let mut into = vec![0; size];
                zipped.read_at(at, &mut into).map(|()| into)
            };
            let end = data.len();
            let ranges = [
                (end - 5, 5),
                (0, 1),
                (SPAN - 3, 6),
                (2 * SPAN, 40_000),
                (17, WINDOW),
                (17 + WINDOW, 90_001),
                (end, 0),
            ];
            for (at, size) in ranges {
                assert!(read(at, size).unwrap() == data[at..at + size], "{size} bytes at {at} of {}", entry.name);
            }
            // all of it in a row, as a ROM is checked
            let whole: Vec<u8> =
                (0..end).step_by(77_777).flat_map(|at| read(at, 77_777.min(end - at)).unwrap()).collect();
            assert!(whole == data);
            assert_eq!(read(end - 4, 5).unwrap_err().kind(), ErrorKind::UnexpectedEof);
            assert!(read(usize::MAX, 5).is_err());
            // from several threads at once
            std::thread::scope(|scope| {
                for thread in 0..4 {
                    let (read, data) = (&read, &data);
                    scope.spawn(move || {
                        for i in 0..20 {
                            let at = (i * 7 + thread * 13) * 60_000 % (end - 100_000);
                            assert!(read(at, 100_000).unwrap() == data[at..at + 100_000]);
                        }
                    });
                }
            });
        }
    }

    #[test]
    fn a_damaged_zip_is_an_error() {
        let data = data(300_000);
        let good = made::zip(&[("a", &data, true)]);
        assert!(entries(&file("cut", &good[..good.len() / 2])).is_none());
        assert!(entries(&file("empty", b"")).is_none());
        assert!(entries(&file("tiny", b"PK\x03\x04")).is_none());
        for at in (40..good.len()).step_by(997) {
            let mut bad = good.clone();
            bad[at] ^= 0x55;
            // whatever it is that is changed, nothing hangs or panics
            let file = file("bad", &bad);
            if let Some(entries) = entries(&file)
                && let Ok(zipped) = Zipped::open(&file, &entries[0])
            {
                zipped.read_at(0, &mut vec![0; data.len()]).ok();
            }
        }
    }
}
