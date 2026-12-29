//! What GitHub says and gives. It is asked for the page of the latest release, which only leads to another page with the version in its address,
//! and for the source of that version. No account and nothing of the person goes along.

use crate::{Failure, work::Work};
use rustls::crypto::ring;
use std::{
    io::{self, Read},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};
use ureq::{Agent, Body, http::Response, tls::TlsConfig};

/// How long the question for the latest version may take.
const ANSWER: Duration = Duration::from_secs(4);
/// How long there may come nothing of a download.
const SILENCE: Duration = Duration::from_secs(10);
/// How often it looks whether it is to stop.
const LOOK: Duration = Duration::from_millis(100);

/// How large the source is, about. GitHub does not say it beforehand.
const SIZE: f64 = 38.5e6;
/// A download that is larger is something else.
const LARGEST: usize = 400_000_000;
const PIECE: usize = 64 << 10;

pub struct Releases {
    address: String,
    agent: Agent,
}

impl Releases {
    #[expect(
        deprecated,
        reason = "aws-lc, which rustls prefers, is large and hard to build for Windows; GitHub takes ring's keys too"
    )]
    pub fn new(address: &str) -> Self {
        let here = ["http://127.0.0.1:", "http://localhost:"].iter().any(|here| address.starts_with(here));
        let tls = TlsConfig::builder().unversioned_rustls_crypto_provider(Arc::new(ring::default_provider()));
        let agent = Agent::config_builder()
            .tls_config(tls.build())
            .https_only(!here)
            .user_agent(concat!("umvc2-naomi/", env!("CARGO_PKG_VERSION")))
            .http_status_as_error(false)
            .max_redirects_will_error(false)
            .timeout_resolve(Some(ANSWER))
            .timeout_connect(Some(ANSWER))
            .timeout_recv_response(Some(SILENCE))
            .build();
        Self { address: address.trim_end_matches('/').to_owned(), agent: agent.into() }
    }

    /// The version of the latest release.
    pub fn latest(&self, work: &Work) -> Result<String, Failure> {
        let (agent, address) = (self.agent.clone(), format!("{}/releases/latest", self.address));
        let (give, answer) = sync_channel(1);
        thread::spawn(move || {
            let answer = agent.get(&address).config().max_redirects(0).build().call();
            let place = answer.map_err(|error| error.to_string()).and_then(|answer| {
                let place = answer.headers().get("location").and_then(|place| place.to_str().ok());
                place.map(str::to_owned).ok_or_else(|| format!("{} and no place", answer.status()))
            });
            give.send(place).ok();
        });
        let since = Instant::now();
        loop {
            work.check()?;
            match answer.recv_timeout(LOOK) {
                Ok(Ok(place)) => {
                    return version_in(&place).ok_or_else(|| Failure::Broken(format!("no version in {place}")));
                }
                Ok(Err(why)) => return Err(Failure::Broken(why)),
                Err(RecvTimeoutError::Timeout) if since.elapsed() < ANSWER => {}
                _ => return Err(Failure::Broken("no answer".into())),
            }
        }
    }

    /// Its source, as it comes. `share` is how much of the work this is.
    pub fn archive<'a>(&self, version: &str, share: f64, work: &'a Work<'a>) -> io::Result<Arrival<'a>> {
        let (agent, address) = (self.agent.clone(), format!("{}/archive/refs/tags/{version}.tar.gz", self.address));
        let (give, pieces) = sync_channel(16);
        thread::spawn(move || match agent.get(&address).call() {
            Ok(answer) if answer.status() == 200 => send(answer, &give),
            Ok(answer) => drop(give.send(Err(io::Error::other(format!("the server says {}", answer.status()))))),
            Err(error) => drop(give.send(Err(io::Error::other(error)))),
        });
        Ok(Arrival { pieces, piece: Vec::new(), read: 0, all: 0, left: share, share, work })
    }
}

/// In a thread of its own, as a read of the network cannot be interrupted. It ends when nobody listens any more, or with the silence.
fn send(answer: Response<Body>, give: &SyncSender<io::Result<Vec<u8>>>) {
    let mut body = answer.into_body().into_reader();
    loop {
        let mut piece = vec![0; PIECE];
        let read = body.read(&mut piece);
        let last = !matches!(read, Ok(1..));
        if give
            .send(read.map(|size| {
                piece.truncate(size);
                piece
            }))
            .is_err()
            || last
        {
            return;
        }
    }
}

/// The version at the end of a release's address, if it is one that can be part of an address, a file's name and a sentence.
fn version_in(place: &str) -> Option<String> {
    let (_, tag) = place.rsplit_once("/releases/tag/")?;
    let fine = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    let starts = tag.starts_with(|c: char| c.is_ascii_alphanumeric());
    (starts && tag.len() <= 32 && tag.chars().all(fine) && !tag.contains("..")).then(|| tag.to_owned())
}

/// A download while it comes.
pub struct Arrival<'a> {
    pieces: Receiver<io::Result<Vec<u8>>>,
    piece: Vec<u8>,
    read: usize,
    all: usize,
    left: f64,
    share: f64,
    work: &'a Work<'a>,
}

impl Read for Arrival<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.read == self.piece.len() {
            self.piece = self.next()?;
            self.read = 0;
            self.all += self.piece.len();
            if self.all > LARGEST {
                return Err(io::Error::other("too much"));
            }
            let share = (self.share * self.piece.len() as f64 / SIZE).min(self.left);
            self.left -= share;
            self.work.advance(share);
        }
        let size = (&self.piece[self.read..]).read(into)?;
        self.read += size;
        Ok(size)
    }
}

impl Arrival<'_> {
    fn next(&self) -> io::Result<Vec<u8>> {
        let since = Instant::now();
        loop {
            self.work.check().map_err(|_| io::Error::other("stopped"))?;
            match self.pieces.recv_timeout(LOOK) {
                Ok(piece) => return piece,
                Err(RecvTimeoutError::Timeout) if since.elapsed() < SILENCE => {}
                Err(RecvTimeoutError::Timeout) => return Err(io::Error::other("nothing comes any more")),
                Err(RecvTimeoutError::Disconnected) => return Ok(Vec::new()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_only_what_looks_like_one() {
        let version = |tag: &str| version_in(&format!("https://github.com/djultra64/UMVC2/releases/tag/{tag}"));
        assert_eq!(version("0.3.4").as_deref(), Some("0.3.4"));
        assert_eq!(version("v1.0-rc_2").as_deref(), Some("v1.0-rc_2"));
        for wrong in ["", "../../x", "a/b", "0.3 4", ".hidden", "1%2F2", &"1".repeat(33), "0..1"] {
            assert_eq!(version(wrong), None, "{wrong}");
        }
        assert_eq!(version_in("https://github.com/djultra64/UMVC2/releases"), None);
    }

    #[test]
    #[ignore = "needs the internet"]
    fn github_answers() {
        let (tell, stop) = (|_| {}, std::sync::atomic::AtomicBool::new(false));
        let work = Work::new(&tell, &stop);
        let releases = Releases::new(super::super::Updates::GITHUB);
        let version = releases.latest(&work).unwrap();
        let mut start = [0; 2];
        releases.archive(&version, 0.0, &work).unwrap().read_exact(&mut start).unwrap();
        println!("the latest is {version}");
        assert_eq!(start, [0x1F, 0x8B]);
    }
}
