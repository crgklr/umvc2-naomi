//! What a file is that someone brings: one of the two ROMs, by itself, in a zip or as MAME's chips, or else why it is not one.

use crate::{
    Game, NotIt,
    chips::{CHIPS, Chip, Chips},
    rom::{KNOWN, Known},
    source::Source,
    zipped::{self, Entry, Zipped},
};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
    sync::Arc,
};

/// The serial number in the header of what this program makes.
const ULTIMATE: &[u8] = b"BUM2";

/// A ROM's header: how it begins, its title in Japan, its serial number.
const HEADER: usize = 0x138;
const TITLE: std::ops::Range<usize> = 0x30..0x50;
const SERIAL: std::ops::Range<usize> = 0x134..0x138;

/// How many files of a zip or a folder are looked at.
const MOST: usize = 2000;

/// Tells what it is by its header and size, and opens it.
pub fn open(path: &Path) -> Result<(Game, Source), NotIt> {
    if path.is_dir() {
        return folder(path);
    }
    let file = File::open(path).map_err(|_| NotIt::Unreadable)?;
    let size = file.metadata().map_err(|_| NotIt::Unreadable)?.len();
    let mut start = Vec::with_capacity(HEADER);
    (&file).take(HEADER as u64).read_to_end(&mut start).map_err(|_| NotIt::Unreadable)?;
    if start.starts_with(b"PK\x03\x04") {
        return zip(file);
    }
    let game = tell(&path.to_string_lossy(), &start, size)?;
    Ok((game, Source::File(file)))
}

/// By its name, how it starts and its size.
fn tell(name: &str, start: &[u8], size: u64) -> Result<Game, NotIt> {
    const PACKED: [&[u8]; 4] = [b"PK\x03\x04", b"7z\xBC\xAF\x27\x1C", b"Rar!\x1A\x07", b"\x1F\x8B"];
    const DREAMCAST: &[u8] = b"SEGA SEGAKATANA";
    /// How every sector of a disc begins, if a copy has all of it.
    const SECTOR: &[u8] = b"\x00\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\x00";
    const SECTOR_HEAD: usize = 16;
    let ending = name.rsplit_once('.').map(|(_, ending)| ending.to_ascii_lowercase()).unwrap_or_default();
    if PACKED.iter().any(|packed| start.starts_with(packed)) {
        return Err(NotIt::Compressed);
    }
    if start.starts_with(DREAMCAST) || start.get(SECTOR_HEAD..).is_some_and(|start| start.starts_with(DREAMCAST)) {
        return Err(NotIt::Dreamcast);
    }
    if start.starts_with(b"NAOMI") && start.len() >= HEADER {
        return header(start, size);
    }
    // the lists of a disc's tracks are text, and one kind of copy has no mark of its own
    if ["gdi", "cdi", "cue"].contains(&ending.as_str()) {
        return Err(NotIt::Dreamcast);
    }
    if start.starts_with(b"MComprHD") || start.starts_with(SECTOR) || ["chd", "pic"].contains(&ending.as_str()) {
        return Err(NotIt::Disc);
    }
    Err(NotIt::NotNaomi)
}

fn header(start: &[u8], size: u64) -> Result<Game, NotIt> {
    if &start[SERIAL] == ULTIMATE {
        return Err(NotIt::Ultimate);
    }
    let title = String::from_utf8_lossy(&start[TITLE]);
    let title = title.trim_matches(|c: char| c.is_whitespace() || c.is_control());
    let is = |known: &&Known| &start[SERIAL] == known.serial || title == known.title;
    let Some(known) = KNOWN.iter().find(is) else {
        return Err(NotIt::Other(title.to_owned()));
    };
    if size == known.size { Ok(known.game) } else { Err(NotIt::Size(known.game)) }
}

fn zip(file: File) -> Result<(Game, Source), NotIt> {
    let entries = zipped::entries(&file).ok_or(NotIt::Unreadable)?;
    let file = Arc::new(file);
    let is = |chip: &Chip, entry: &Entry| entry.crc == chip.crc && entry.size == chip.size && entry.open;
    let chip = |chip| entries.iter().find(|entry| is(chip, entry));
    if let Some(chips) = CHIPS.iter().map(chip).collect::<Option<Vec<_>>>() {
        let open = |entry| Zipped::open(&file, entry).map(Source::Zipped);
        let chips = chips.into_iter().map(open).collect::<io::Result<_>>().map_err(|_| NotIt::Unreadable)?;
        return Ok((Game::Mvc2, Source::Chips(Box::new(Chips::new(chips)))));
    }
    best(entries.iter().filter(|entry| entry.size > 0).take(MOST).map(|entry| {
        if !entry.open {
            return Err(NotIt::Compressed);
        }
        let inside = Zipped::open(&file, entry).map_err(|_| NotIt::Unreadable)?;
        let mut start = vec![0; HEADER.min(entry.size)];
        inside.read_at(0, &mut start).map_err(|_| NotIt::Unreadable)?;
        Ok((tell(&entry.name, &start, entry.size as u64)?, Source::Zipped(inside)))
    }))
}

/// A folder is one of the ROMs if it has the chips in it.
fn folder(path: &Path) -> Result<(Game, Source), NotIt> {
    let files: Vec<_> = fs::read_dir(path).map_err(|_| NotIt::Unreadable)?.flatten().take(MOST).collect();
    let chip = |chip: &Chip| {
        let named = |file: &&fs::DirEntry| {
            let name = file.file_name().to_string_lossy().to_ascii_lowercase();
            name.split('.').next() == Some(chip.name)
        };
        let file = File::open(files.iter().find(named)?.path()).ok()?;
        (file.metadata().ok()?.len() == chip.size as u64).then_some(Source::File(file))
    };
    let chips = CHIPS.iter().map(chip).collect::<Option<Vec<_>>>().ok_or(NotIt::Unreadable)?;
    Ok((Game::Mvc2, Source::Chips(Box::new(Chips::new(chips)))))
}

/// The first that is a ROM, or else the reason that says the most.
fn best<T>(found: impl Iterator<Item = Result<T, NotIt>>) -> Result<T, NotIt> {
    let mut most = NotIt::NotNaomi;
    for one in found {
        match one {
            Err(why) if why.says() > most.says() => most = why,
            Err(_) => {}
            ok => return ok,
        }
    }
    Err(most)
}

/// For the tests.
#[cfg(test)]
pub mod made {
    use super::*;
    use std::{env, path::PathBuf, process};

    /// A file or folder that goes away again.
    pub struct Made(pub PathBuf);

    impl Drop for Made {
        fn drop(&mut self) {
            fs::remove_file(&self.0).or_else(|_| fs::remove_dir_all(&self.0)).ok();
        }
    }

    pub fn file(name: &str, data: &[u8]) -> Made {
        let path = env::temp_dir().join(format!("umvc2-naomi-{}-{name}", process::id()));
        fs::write(&path, data).unwrap();
        Made(path)
    }

    pub fn start(title: &[u8], serial: &[u8]) -> Vec<u8> {
        let mut header = vec![0; 0x140];
        header[..5].copy_from_slice(b"NAOMI");
        header[TITLE].fill(b' ');
        header[TITLE.start..TITLE.start + title.len()].copy_from_slice(title);
        header[SERIAL].copy_from_slice(serial);
        header
    }

    /// A file with such a header, and as long as it is said to be without taking the room on the disk.
    pub fn rom(name: &str, title: &[u8], serial: &[u8], size: u64) -> Made {
        let made = file(name, &start(title, serial));
        File::options().write(true).open(&made.0).unwrap().set_len(size).unwrap();
        made
    }
}

#[cfg(test)]
mod tests {
    use super::made::{file, rom, start};
    use crate::{Game, NotIt, glance, rom::KNOWN, zipped::made::zip};
    use std::{env, fs, path::Path};

    const MVC2: &[u8] = b"MARVEL VS CAPCOM2";
    const CVS2: &[u8] = b"CAPCOM VS SNK 2";

    #[test]
    fn a_rom_is_told_by_its_header_and_size() {
        let is = |name, title, serial, size| glance(&rom(name, title, serial, size).0);
        assert_eq!(is("mvc2", MVC2, b"BBG0", KNOWN[0].size), Ok(Game::Mvc2));
        assert_eq!(is("cvs2", CVS2, b"BDV0", KNOWN[1].size), Ok(Game::Cvs2));
        assert_eq!(is("short", MVC2, b"BBG0", 4096), Err(NotIt::Size(Game::Mvc2)));
        assert_eq!(is("other-serial", CVS2, b"XXXX", 4096), Err(NotIt::Size(Game::Cvs2)));
        assert_eq!(is("ours", b"ULTIMATE MARVEL VS. CAPCOM 2", b"BUM2", 4096), Err(NotIt::Ultimate));
        assert_eq!(is("other", b"CRAZY TAXI", b"BAK0", 4096), Err(NotIt::Other("CRAZY TAXI".into())));
        // the name says nothing about a file with a header
        assert_eq!(is("mvc2.gdi", MVC2, b"BBG0", KNOWN[0].size), Ok(Game::Mvc2));
        assert_eq!(is("cvs2.chd", CVS2, b"BDV0", KNOWN[1].size), Ok(Game::Cvs2));
    }

    #[test]
    fn other_files_are_told_apart() {
        let is = |name, start: &[u8]| glance(&file(name, start).0);
        for packed in [&b"7z\xBC\xAF\x27\x1C\0\x04"[..], b"Rar!\x1A\x07\x01\0", b"\x1F\x8B\x08"] {
            assert_eq!(is("packed", packed), Err(NotIt::Compressed));
        }
        assert_eq!(is("text", b"Hello"), Err(NotIt::NotNaomi));
        assert_eq!(is("tiny", b"NAOMI"), Err(NotIt::NotNaomi));
        assert_eq!(is("empty", b""), Err(NotIt::NotNaomi));
        assert_eq!(is("broken.zip", b"PK\x03\x04 and no more"), Err(NotIt::Unreadable));
        assert_eq!(glance(&env::temp_dir()), Err(NotIt::Unreadable));
        assert_eq!(glance(Path::new("/no such/file.bin")), Err(NotIt::Unreadable));

        let iso = b"SEGA SEGAKATANA SEGA ENTERPRISES";
        let sector = [&b"\0\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\xFF\0\0\x02\0\x01"[..], iso].concat();
        assert_eq!(is("track03.iso", iso), Err(NotIt::Dreamcast));
        assert_eq!(is("track03.bin", &sector), Err(NotIt::Dreamcast));
        assert_eq!(is("renamed.zip", &sector), Err(NotIt::Dreamcast));
        assert_eq!(is("disc.GDI", b"3\n1 0 4 2352 track01.bin 0\n"), Err(NotIt::Dreamcast));
        assert_eq!(is("disc.cue", b"FILE \"track01.bin\" BINARY"), Err(NotIt::Dreamcast));
        assert_eq!(is("disc.cdi", b"anything"), Err(NotIt::Dreamcast));
        assert_eq!(is("track01.bin", &sector[..16]), Err(NotIt::Disc));
        assert_eq!(is("gdl-0008.chd", b"MComprHD\0\0\0\x7C"), Err(NotIt::Disc));
        assert_eq!(is("317-5078-com.pic", b"\x01\x02"), Err(NotIt::Disc));
    }

    #[test]
    fn a_zip_is_what_is_in_it() {
        let is = |name, files: &[(&str, &[u8], bool)]| glance(&file(name, &zip(files)).0);
        let whole = |title, serial, size: u64| {
            let mut data = start(title, serial);
            data.resize(size as usize, 0);
            data
        };
        let cvs2 = whole(CVS2, b"BDV0", KNOWN[1].size);
        assert_eq!(is("a.zip", &[("read me.txt", b"Hello", true), ("folder/cvs2.bin", &cvs2, true)]), Ok(Game::Cvs2));
        let part = &cvs2[..5_000_000];
        assert_eq!(
            is("b.zip", &[("cvs2.bin", part, true), ("read me.txt", b"Hello", false)]),
            Err(NotIt::Size(Game::Cvs2))
        );
        // a set of MAME's that is not whole has the program in it, which begins like a ROM
        let program = &whole(MVC2, b"BBG0", 4 << 20)[..];
        assert_eq!(
            is("c.zip", &[("mpr-23048.ic1", b"any", true), ("epr.ic22", program, true)]),
            Err(NotIt::Size(Game::Mvc2))
        );
        assert_eq!(is("d.zip", &[("317-5078-com.pic", b"\x01\x02\x03", true)]), Err(NotIt::Disc));
        let track = b"SEGA SEGAKATANA ";
        assert_eq!(
            is("e.zip", &[("t/track01.bin", b"?", true), ("t/track03.bin", track, true)]),
            Err(NotIt::Dreamcast)
        );
        assert_eq!(is("f.zip", &[("cvs2.7z", b"7z\xBC\xAF\x27\x1C", false)]), Err(NotIt::Compressed));
        assert_eq!(is("g.zip", &[("read me.txt", b"Hello", true)]), Err(NotIt::NotNaomi));
        assert_eq!(is("h.zip", &[]), Err(NotIt::NotNaomi));
        // with a password
        let mut locked = zip(&[("cvs2.bin", part, true)]);
        let list = locked.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        locked[list + 8] |= 1;
        assert_eq!(glance(&file("i.zip", &locked).0), Err(NotIt::Compressed));
    }

    #[test]
    fn a_folder_without_all_chips_is_no_rom() {
        let folder = super::made::Made(env::temp_dir().join(format!("umvc2-naomi-{}-chips", std::process::id())));
        fs::create_dir(&folder.0).unwrap();
        for chip in &super::CHIPS[1..] {
            let file = fs::File::create(folder.0.join(format!("{}.ic1", chip.name))).unwrap();
            file.set_len(chip.size as u64).unwrap();
        }
        assert_eq!(glance(&folder.0), Err(NotIt::Unreadable));
        let last = fs::File::create(folder.0.join("EPR-23085A.IC11")).unwrap();
        last.set_len(super::CHIPS[0].size as u64).unwrap();
        assert_eq!(glance(&folder.0), Ok(Game::Mvc2));
    }
}
