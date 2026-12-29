//! Reading and writing at a place of a file, without a position that several threads would share.

use std::{fs::File, io};

pub fn read_at(file: &File, at: usize, mut into: &mut [u8]) -> io::Result<()> {
    let mut at = at as u64;
    while !into.is_empty() {
        #[cfg(unix)]
        let read = std::os::unix::fs::FileExt::read_at(file, into, at);
        #[cfg(windows)]
        let read = std::os::windows::fs::FileExt::seek_read(file, into, at);
        match read {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(read) => {
                into = &mut into[read..];
                at += read as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

pub fn write_at(file: &File, at: usize, mut from: &[u8]) -> io::Result<()> {
    let mut at = at as u64;
    while !from.is_empty() {
        #[cfg(unix)]
        let written = std::os::unix::fs::FileExt::write_at(file, from, at);
        #[cfg(windows)]
        let written = std::os::windows::fs::FileExt::seek_write(file, from, at);
        match written {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(written) => {
                from = &from[written..];
                at += written as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
