//! What a newer UMVC2 is compiled with. It comes with the program, packed by build.rs, and is only on the disk while that is done: the compiler
//! for the NAOMI (GCC's cc1, and as and ld of binutils) in programs/, and what else is needed in kit/, see compile.rs.

use lzma_rust2::XzReader;
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Read},
    path::Path,
};

static KIT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/kit.xz"));
static PROGRAMS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/programs.xz"));

pub fn unpack(folder: &Path) -> io::Result<()> {
    unpack_to(KIT, &folder.join("kit"))?;
    let programs = folder.join("programs");
    unpack_to(PROGRAMS, &programs)?;
    #[cfg(unix)]
    for program in fs::read_dir(&programs)? {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(program?.path(), fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

fn unpack_to(packed: &[u8], to: &Path) -> io::Result<()> {
    let mut data = XzReader::new(packed, false);
    while let Some(size) = number(&mut data)? {
        let mut name = String::new();
        data.by_ref().take(size).read_to_string(&mut name)?;
        let size = number(&mut data)?.ok_or(ErrorKind::UnexpectedEof)?;
        let file = to.join(&name);
        fs::create_dir_all(file.parent().unwrap_or(to))?;
        if io::copy(&mut data.by_ref().take(size), &mut File::create(file)?)? != size {
            return Err(ErrorKind::UnexpectedEof.into());
        }
    }
    Ok(())
}

/// `None` at the end.
fn number(data: &mut impl Read) -> io::Result<Option<u64>> {
    let mut bytes = Vec::with_capacity(4);
    data.take(4).read_to_end(&mut bytes)?;
    match bytes.first_chunk() {
        Some(bytes) => Ok(Some(u32::from_le_bytes(*bytes).into())),
        None if bytes.is_empty() => Ok(None),
        None => Err(ErrorKind::UnexpectedEof.into()),
    }
}
