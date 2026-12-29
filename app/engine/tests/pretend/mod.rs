//! Pretend releases of UMVC2, for tests: its source from upstream/ with something changed, and a GitHub on this computer that may behave badly.

// each of the two that use it uses a part
#![allow(dead_code)]

use flate2::{Compression, write::GzEncoder};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

pub fn umvc2() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/UMVC2")
}

/// The files of a release.
pub struct Release {
    version: String,
    files: BTreeMap<String, Vec<u8>>,
}

impl Release {
    /// As in upstream/, but with another version.
    pub fn new(version: &str) -> Self {
        let mut files = BTreeMap::new();
        let mut folders: Vec<_> = ["include", "src", "ports/port", "docs/design"].map(str::to_owned).into();
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(umvc2().join(&folder)).expect("UMVC2 is in upstream/") {
                let entry = entry.unwrap();
                let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
                if entry.file_type().unwrap().is_dir() {
                    folders.push(path);
                } else if entry.metadata().unwrap().len() < 1_000_000 {
                    files.insert(path, fs::read(entry.path()).unwrap());
                }
            }
        }
        let lists = "ports/CMakeLists.txt";
        files.insert(lists.into(), fs::read(umvc2().join(lists)).unwrap());
        Self { version: version.into(), files }
    }

    /// Changes a file. What is to be changed has to be there once.
    pub fn change(mut self, file: &str, was: &str, now: &str) -> Self {
        let text = String::from_utf8(self.files[file].clone()).unwrap();
        assert_eq!(text.matches(was).count(), 1, "{was} in {file}");
        self.files.insert(file.into(), text.replace(was, now).into_bytes());
        self
    }

    pub fn put(mut self, file: &str, data: Vec<u8>) -> Self {
        self.files.insert(file.into(), data);
        self
    }

    pub fn remove(mut self, file: &str) -> Self {
        self.files.remove(file).expect("it is there");
        self
    }

    fn pack(&self) -> Vec<u8> {
        let mut archive = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        for (path, data) in &self.files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            archive.append_data(&mut header, format!("UMVC2-{}/{path}", self.version), &**data).unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Whole,
    /// It breaks off in the middle.
    CutOff,
    /// In the middle nothing comes any more.
    Stalls,
    /// It is listed, but not there.
    Gone,
    /// It does not even answer.
    Silent,
}

/// What GitHub does, on this computer, as long as the tests run.
pub struct Server {
    pub address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

/// Shows why something was not used, beside what the tests say.
struct Log;

impl log::Log for Log {
    fn enabled(&self, about: &log::Metadata) -> bool {
        about.target().starts_with("umvc2")
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", record.args().to_string().chars().take(300).collect::<String>());
        }
    }
    fn flush(&self) {}
}

impl Server {
    pub fn start(release: &Release, way: Way) -> Self {
        log::set_logger(&Log).ok();
        log::set_max_level(log::LevelFilter::Info);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/UMVC2", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (version, archive, log, there) = (release.version.clone(), release.pack(), asked.clone(), address.clone());
        thread::spawn(move || {
            let (archive, version, there) = (Arc::new(archive), Arc::new(version), Arc::new(there));
            for stream in listener.incoming().flatten() {
                let (archive, version, there, log) = (archive.clone(), version.clone(), there.clone(), log.clone());
                // whoever hangs up in the middle is no matter
                thread::spawn(move || drop(answer(stream, &version, &archive, &there, way, &log)));
            }
        });
        Self { address, asked }
    }

    /// What has been asked for: "latest" and "archive".
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn answer(
    mut stream: TcpStream,
    version: &str,
    archive: &[u8],
    there: &str,
    way: Way,
    log: &Mutex<Vec<String>>,
) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let first = lines.next().unwrap_or_else(|| Ok(String::new()))?;
    let head: Vec<_> = lines.map_while(Result::ok).take_while(|line| !line.is_empty()).collect();
    // nothing of the person may go along
    let agent = head.iter().find_map(|line| line.to_ascii_lowercase().strip_prefix("user-agent: ").map(str::to_owned));
    assert_eq!(agent.as_deref(), Some(concat!("umvc2-naomi/", env!("CARGO_PKG_VERSION"))));
    let path = first.split(' ').nth(1).unwrap_or_default();
    if way == Way::Silent {
        thread::sleep(Duration::from_secs(60));
    } else if path.ends_with("/releases/latest") {
        log.lock().unwrap().push("latest".into());
        write!(stream, "HTTP/1.1 302 Found\r\nLocation: {there}/releases/tag/{version}\r\nContent-Length: 0\r\n\r\n")?;
    } else if way != Way::Gone && path.ends_with(&format!("/archive/refs/tags/{version}.tar.gz")) {
        log.lock().unwrap().push("archive".into());
        // without its size, as GitHub sends it
        write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n")?;
        let end = if way == Way::Whole { archive.len() } else { archive.len() / 2 };
        for piece in archive[..end].chunks(10_000) {
            write!(stream, "{:x}\r\n", piece.len())?;
            stream.write_all(piece)?;
            stream.write_all(b"\r\n")?;
        }
        if way == Way::Stalls {
            thread::sleep(Duration::from_secs(60));
        }
        if way == Way::Whole {
            stream.write_all(b"0\r\n\r\n")?;
        }
    } else {
        write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")?;
    }
    Ok(())
}
