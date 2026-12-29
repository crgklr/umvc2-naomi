//! The source as GitHub packs it, a .tar.gz: of its 38 MB only the files that are needed get to the disk, while it comes.

use crate::compile::is_needed;
use flate2::read::GzDecoder;
use std::{
    fs,
    io::{self, Read, copy, sink},
    path::Path,
};

/// More than all the needed files are together, and than everything is.
const NEEDED: u64 = 20_000_000;
const ALL: u64 = 1_000_000_000;

pub fn unpack(archive: impl Read, to: &Path) -> io::Result<()> {
    let mut archive = tar::Archive::new(GzDecoder::new(archive).take(ALL));
    let mut room = NEEDED;
    for entry in archive.entries()? {
        let entry = entry?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path_bytes();
        // the first folder is named after the version
        let Some(path) = std::str::from_utf8(&path).ok().and_then(|path| path.split_once('/')).map(|(_, path)| path)
        else {
            continue;
        };
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
        if !is_needed(path) || !path.split('/').all(|part| part.chars().all(plain) && part != "..") {
            continue;
        }
        room = room.checked_sub(entry.size()).ok_or_else(|| io::Error::other("too large"))?;
        let file = to.join(path);
        fs::create_dir_all(file.parent().unwrap_or(to))?;
        copy(&mut { entry }, &mut fs::File::create(file)?)?;
    }
    // the sum of all of it is at the very end
    copy(&mut archive.into_inner(), &mut sink())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::path::PathBuf;

    fn packed(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (path, data) in files {
            let mut header = tar::Header::new_gnu();
            // as it is written, however wrong
            header.as_gnu_mut().unwrap().name[..path.len()].copy_from_slice(path.as_bytes());
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            archive.append(&header, *data).unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("umvc2-naomi-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        folder
    }

    #[test]
    fn only_what_is_needed_is_unpacked() {
        let to = folder("needed");
        let wrong = "UMVC2-1/src/../../../out.c";
        let files: [(&str, &[u8]); 4] =
            [("UMVC2-1/src/hit.c", b"int a;"), ("UMVC2-1/README.md", b"#"), (wrong, b"!"), ("UMVC2-1/src/C:x.c", b"!")];
        unpack(&*packed(&files), &to).unwrap();
        let there: Vec<_> = fs::read_dir(to.join("src")).unwrap().map(|file| file.unwrap().file_name()).collect();
        assert_eq!(there, ["hit.c"]);
        assert_eq!(fs::read_dir(&to).unwrap().count(), 1);
        fs::remove_dir_all(to).unwrap();
    }

    #[test]
    fn a_damaged_one_is_noticed() {
        let to = folder("damaged");
        let whole = packed(&[("UMVC2-1/src/hit.c", &[7; 9000])]);
        assert!(unpack(&whole[..whole.len() - 9], &to).is_err());
        let mut changed = whole.clone();
        let sum = whole.len() - 6;
        changed[sum] ^= 1;
        assert!(unpack(&*changed, &to).is_err());
        assert!(unpack(&b"<html>"[..], &to).is_err());
        assert!(unpack(&*whole, &to).is_ok());
        fs::remove_dir_all(to).unwrap();
    }
}
